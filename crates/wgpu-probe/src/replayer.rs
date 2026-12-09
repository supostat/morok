use std::borrow::Cow;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use futures::executor::block_on;
use morok_bench::CountingAllocator;
use morok_platform::{CapturedAtlasPage, CapturedFrame, CapturedPipeline, FrameImage};
use wgpu::{
    Backends, BindGroupLayout, BlendComponent, BlendFactor, BlendOperation, BlendState, Color, ColorTargetState,
    ColorWrites, CommandEncoder, CommandEncoderDescriptor, Device, DeviceDescriptor, FragmentState, Instance,
    InstanceDescriptor, LoadOp, MultisampleState, Operations, PipelineCompilationOptions, PipelineLayoutDescriptor,
    PollType, PrimitiveState, PrimitiveTopology, Queue, RenderPass, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, RequestAdapterOptions, ShaderModuleDescriptor, ShaderSource, StoreOp,
    VertexState,
};

use crate::atlas_page_texture::AtlasPageTexture;
use crate::frame_bindings::FrameBindings;
use crate::replay_draw::ReplayDraw;
use crate::replay_target::{ReplayTarget, TARGET_FORMAT};
use crate::replayer_error::ReplayerError;
use crate::scissor_in_target::ScissorInTarget;
use crate::shader_sources;
use crate::wgsl_struct_sizes::WgslStructSizes;

/// Draws a frame the kit captured through wgpu on its Metal backend, with the rectangle and
/// glyph shaders of the kit carried over to WGSL.
#[derive(Debug)]
pub struct Replayer {
    device: Device,
    queue: Queue,
    frame_layout: BindGroupLayout,
    atlas_layout: BindGroupLayout,
    rect_pipeline: RenderPipeline,
    glyph_pipeline: RenderPipeline,
    frame_bindings: FrameBindings,
    pages: Vec<AtlasPageTexture>,
    target: Option<ReplayTarget>,
    /// Read on the first replay, so the making of the replayer parses each shader once.
    struct_sizes: OnceLock<WgslStructSizes>,
    pipeline_making_time: Duration,
}

impl Replayer {
    pub fn new() -> Result<Self, ReplayerError> {
        let mut instance_descriptor = InstanceDescriptor::new_without_display_handle();
        instance_descriptor.backends = Backends::METAL;
        let instance = Instance::new(instance_descriptor);
        let adapter = block_on(instance.request_adapter(&RequestAdapterOptions::default()))
            .map_err(ReplayerError::NoMetalAdapter)?;
        let (device, queue) = block_on(adapter.request_device(&DeviceDescriptor {
            label: Some("replayer"),
            ..DeviceDescriptor::default()
        }))
        .map_err(ReplayerError::DeviceRefused)?;
        let frame_layout = FrameBindings::layout(&device);
        let atlas_layout = AtlasPageTexture::layout(&device);
        let pipelines_began = Instant::now();
        let rect_pipeline = pipeline(&device, "rect", shader_sources::RECT, &[&frame_layout]);
        let glyph_pipeline = pipeline(&device, "glyph", shader_sources::GLYPH, &[&frame_layout, &atlas_layout]);
        let pipeline_making_time = pipelines_began.elapsed();
        let frame_bindings = FrameBindings::new(&device, &frame_layout);
        Ok(Self {
            device,
            queue,
            frame_layout,
            atlas_layout,
            rect_pipeline,
            glyph_pipeline,
            frame_bindings,
            pages: Vec::new(),
            target: None,
            struct_sizes: OnceLock::new(),
            pipeline_making_time,
        })
    }

    /// How long the making of the two shader modules and the two pipelines took.
    pub fn pipeline_making_time(&self) -> Duration {
        self.pipeline_making_time
    }

    /// Draws the frame on a transparent target of its size and reads it back as
    /// `OffscreenTarget::render` reads the frame of Metal.
    ///
    /// # Panics
    ///
    /// When a structure of the shaders is not as large as one entry of its captured buffer: the
    /// WGSL and the kit lay the entry out differently.
    pub fn replay(&mut self, frame: &CapturedFrame) -> FrameImage {
        let target = self.take_target(frame.width, frame.height);
        self.draw_into(&target, frame, ReplayTarget::copy_to_read_back);
        let image = target.read(&self.device);
        self.target = Some(target);
        image
    }

    /// Draws the frame as `replay` does, without reading it back and without waiting for the
    /// GPU.
    ///
    /// # Panics
    ///
    /// As `replay`.
    pub fn draw(&mut self, frame: &CapturedFrame) -> ReplayDraw {
        let target = self.take_target(frame.width, frame.height);
        let draw = self.draw_into(&target, frame, |_, _| {});
        self.target = Some(target);
        draw
    }

    /// Waits until the GPU has drawn every frame submitted.
    pub fn wait_until_drawn(&self) {
        self.device
            .poll(PollType::wait_indefinitely())
            .expect("the device finishes what was submitted");
    }

    /// Submits a pass that clears a target of the size and draws nothing: the first frame of a
    /// renderer that has not drawn yet.
    pub fn clear(&mut self, width: usize, height: usize) {
        let target = self.take_target(width, height);
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor { label: Some("clear") });
        drop(begin_pass(&mut encoder, &target));
        self.queue.submit([encoder.finish()]);
        self.target = Some(target);
    }

    /// The target of the size: the one drawn into last when it has the size, a new one
    /// otherwise. The caller puts it back once drawn into.
    fn take_target(&mut self, width: usize, height: usize) -> ReplayTarget {
        match self.target.take() {
            Some(target) if target.has_size(width, height) => target,
            _ => ReplayTarget::new(&self.device, width, height),
        }
    }

    /// Writes the frame and encodes its batches into the target; `finish` adds the commands
    /// that follow the pass before the submit. The pages of the atlases are written before the
    /// clock starts: a renderer writes a page when a glyph joins it, not every frame.
    fn draw_into(
        &mut self,
        target: &ReplayTarget,
        frame: &CapturedFrame,
        finish: impl FnOnce(&ReplayTarget, &mut CommandEncoder),
    ) -> ReplayDraw {
        self.assert_layouts_match(frame);
        self.write_pages(&frame.pages);
        let began = Instant::now();
        let allocations_before = CountingAllocator::allocations_so_far();
        self.frame_bindings
            .write(&self.device, &self.queue, &self.frame_layout, frame);
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor { label: Some("replay") });
        let instances = self.encode_batches(&mut encoder, target, frame);
        finish(target, &mut encoder);
        self.queue.submit([encoder.finish()]);
        ReplayDraw {
            cpu_time: began.elapsed(),
            allocations: CountingAllocator::allocations_so_far() - allocations_before,
            instances,
        }
    }

    fn assert_layouts_match(&self, frame: &CapturedFrame) {
        let struct_sizes = self.struct_sizes.get_or_init(WgslStructSizes::of_shaders);
        for (name, captured) in [
            ("FrameUniforms", &frame.uniforms),
            ("RectInstance", &frame.rect_instances),
            ("GlyphInstance", &frame.glyph_instances),
            ("GradientStop", &frame.gradient_stops),
            ("ClipShape", &frame.clips),
            ("TransformEntry", &frame.transforms),
        ] {
            assert_eq!(
                struct_sizes.of(name),
                captured.stride,
                "the WGSL structure {name} is as large as one entry of its captured buffer"
            );
        }
    }

    fn write_pages(&mut self, pages: &[CapturedAtlasPage]) {
        self.pages.truncate(pages.len());
        for (index, page) in pages.iter().enumerate() {
            match self.pages.get(index) {
                Some(texture) if texture.holds(page) => {}
                Some(_) => self.pages[index] = AtlasPageTexture::new(&self.device, &self.atlas_layout, page),
                None => self
                    .pages
                    .push(AtlasPageTexture::new(&self.device, &self.atlas_layout, page)),
            }
            self.pages[index].write(&self.queue, page);
        }
    }

    /// Encodes every batch whose scissor lies on the target; gives the instances drawn.
    fn encode_batches(&self, encoder: &mut CommandEncoder, target: &ReplayTarget, frame: &CapturedFrame) -> usize {
        let mut pass = begin_pass(encoder, target);
        pass.set_bind_group(FRAME_GROUP, self.frame_bindings.bind_group(), &[]);
        let mut instances = 0;
        for batch in &frame.batches {
            let Some(scissor) = ScissorInTarget::of(batch.scissor, frame.width, frame.height) else {
                continue;
            };
            match batch.pipeline {
                CapturedPipeline::Rects => pass.set_pipeline(&self.rect_pipeline),
                CapturedPipeline::Glyphs { page } => {
                    pass.set_pipeline(&self.glyph_pipeline);
                    pass.set_bind_group(ATLAS_GROUP, self.pages[page].bind_group(), &[]);
                }
            }
            pass.set_scissor_rect(scissor.x, scissor.y, scissor.width, scissor.height);
            let first_instance = batch.first_instance as u32;
            pass.draw(
                0..QUAD_VERTICES,
                first_instance..first_instance + batch.instance_count as u32,
            );
            instances += batch.instance_count;
        }
        instances
    }
}

/// A pass over the whole target, cleared transparent first.
fn begin_pass<'encoder>(encoder: &'encoder mut CommandEncoder, target: &ReplayTarget) -> RenderPass<'encoder> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("replay"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target.view(),
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(Color::TRANSPARENT),
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// A pipeline of the kit over its WGSL module, which names its entry points `<name>_vertex`
/// and `<name>_fragment`.
fn pipeline(device: &Device, name: &str, source: &str, layouts: &[&BindGroupLayout]) -> RenderPipeline {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some(name),
        source: ShaderSource::Wgsl(Cow::Borrowed(source)),
    });
    let bind_group_layouts: Vec<Option<&BindGroupLayout>> = layouts.iter().copied().map(Some).collect();
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some(name),
        bind_group_layouts: &bind_group_layouts,
        immediate_size: 0,
    });
    let vertex_entry = format!("{name}_vertex");
    let fragment_entry = format!("{name}_fragment");
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(name),
        layout: Some(&layout),
        vertex: VertexState {
            module: &module,
            entry_point: Some(&vertex_entry),
            compilation_options: PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleStrip,
            ..PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some(&fragment_entry),
            compilation_options: PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format: TARGET_FORMAT,
                blend: Some(BlendState {
                    color: OVER,
                    alpha: OVER,
                }),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Premultiplied source over the target, as the pipelines of the kit blend.
const OVER: BlendComponent = BlendComponent {
    src_factor: BlendFactor::One,
    dst_factor: BlendFactor::OneMinusSrcAlpha,
    operation: BlendOperation::Add,
};
const FRAME_GROUP: u32 = 0;
const ATLAS_GROUP: u32 = 1;
const QUAD_VERTICES: u32 = 4;
