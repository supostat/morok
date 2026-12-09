use std::fmt::{self, Debug, Formatter};
use std::ptr::NonNull;
use std::sync::Arc;
#[cfg(feature = "frame-capture")]
use std::time::Instant;

use morok_core::DisplayList;
use morok_style::Theme;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTL4CommandBuffer, MTL4CommandQueue, MTL4RenderPassDescriptor, MTLAllocation, MTLClearColor, MTLDevice,
    MTLDrawable, MTLLoadAction, MTLResidencySet, MTLResidencySetDescriptor, MTLStoreAction, MTLTexture,
};

use crate::canvas::canvas_painter::CanvasPainter;
use crate::render::atlas_kind::AtlasKind;
#[cfg(feature = "frame-capture")]
use crate::render::captured_frame::CapturedFrame;
use crate::render::display_list_encoder::{DisplayListEncoder, MediaSources};
#[cfg(feature = "frame-capture")]
use crate::render::draw_times::DrawTimes;
use crate::render::frame_clock::FrameClock;
use crate::render::frame_execution::{FrameExecution, OpenGroup, Target};
use crate::render::frame_resources::FrameResources;
use crate::render::renderer::Renderer;
use crate::render::screen_target::ScreenTarget;
use crate::render::target_geometry::TargetGeometry;
#[cfg(feature = "frame-capture")]
use crate::render::uncaptured_frame::UncapturedFrame;

const TRANSPARENT: MTLClearColor = MTLClearColor {
    red: 0.0,
    green: 0.0,
    blue: 0.0,
    alpha: 0.0,
};
/// Draws display lists into the textures of one surface.
///
/// The GPU reads the buffers of a frame after the frame was handed over, so the renderer
/// rotates through as many sets of buffers as the surface may have frames in flight.
pub(crate) struct FrameRenderer {
    renderer: Renderer,
    encoder: DisplayListEncoder,
    frames: Vec<FrameResources>,
    next_frame_resources: usize,
    command_buffer: Retained<ProtocolObject<dyn MTL4CommandBuffer>>,
    render_pass: Retained<MTL4RenderPassDescriptor>,
    /// Holds the buffers of the frames and the textures this renderer was told to keep. Every
    /// command buffer names the sets it uses itself: the list of sets of the queue is shared
    /// by every surface and is not safe to change from two threads.
    residency_set: Retained<ProtocolObject<dyn MTLResidencySet>>,
    /// How many pages of each atlas the residency set already holds.
    resident_mask_pages: usize,
    resident_color_pages: usize,
    /// How far the GPU has come with the frames of this renderer; the renderer it draws with
    /// knows it too, to let a texture go only once these frames finished.
    clock: Arc<FrameClock>,
    /// Scratch space of the execution of a frame.
    targets: Vec<Target>,
    open_groups: Vec<OpenGroup>,
    /// Draws the canvases of the surface; none draws nothing into them.
    canvas_painter: Option<Box<dyn CanvasPainter>>,
    /// None until the first draw.
    #[cfg(feature = "frame-capture")]
    last_draw: Option<DrawTimes>,
}

impl FrameRenderer {
    /// # Panics
    ///
    /// When `frames_in_flight` is zero.
    pub(crate) fn new(renderer: &Renderer, frames_in_flight: usize) -> Self {
        assert!(frames_in_flight > 0, "a surface draws at least one frame at a time");
        let device = renderer.device();
        let residency_set = device
            .newResidencySetWithDescriptor_error(&MTLResidencySetDescriptor::new())
            .unwrap_or_else(|error| panic!("Metal creates a residency set: {}", error.localizedDescription()));
        let frames = (0..frames_in_flight)
            .map(|_| FrameResources::new(device, &residency_set))
            .collect();
        let render_pass = MTL4RenderPassDescriptor::new();
        // SAFETY: a render pass has a color attachment at index 0.
        let attachment = unsafe { render_pass.colorAttachments().objectAtIndexedSubscript(0) };
        attachment.setLoadAction(MTLLoadAction::Clear);
        attachment.setStoreAction(MTLStoreAction::Store);
        attachment.setClearColor(TRANSPARENT);
        let clock = Arc::new(FrameClock::new(device));
        renderer.frame_clocks().register(&clock);
        Self {
            renderer: renderer.clone(),
            encoder: DisplayListEncoder::default(),
            frames,
            next_frame_resources: 0,
            command_buffer: device.newCommandBuffer().expect("Metal creates a command buffer"),
            render_pass,
            residency_set,
            resident_mask_pages: 0,
            resident_color_pages: 0,
            clock,
            targets: Vec::new(),
            open_groups: Vec::new(),
            canvas_painter: None,
            #[cfg(feature = "frame-capture")]
            last_draw: None,
        }
    }

    /// Names who draws the canvases of the surface.
    pub(crate) fn set_canvas_painter(&mut self, painter: Box<dyn CanvasPainter>) {
        self.canvas_painter = Some(painter);
    }

    /// Makes a texture this renderer draws into available to its command buffers.
    pub(crate) fn keep_resident(&self, target: &ProtocolObject<dyn MTLTexture>) {
        self.residency_set
            .addAllocation(ProtocolObject::<dyn MTLAllocation>::from_ref(target));
        self.residency_set.commit();
    }

    /// Draws the display list over a cleared `target` and, when the target is the texture of
    /// a drawable, shows it on `screen`; its canvases are drawn under `theme`. Returns without
    /// waiting for the GPU.
    pub(crate) fn render(
        &mut self,
        display_list: &DisplayList,
        theme: &Theme,
        geometry: &TargetGeometry,
        target: &ProtocolObject<dyn MTLTexture>,
        screen: Option<ScreenTarget<'_>>,
    ) {
        #[cfg(feature = "frame-capture")]
        let began = Instant::now();
        let position = self.next_frame_resources;
        self.next_frame_resources = (position + 1) % self.frames.len();
        self.clock.wait_for(self.frames[position].last_frame);
        let resources = &mut self.frames[position];
        let mut glyph_atlases = self.renderer.glyph_atlases();
        glyph_atlases.begin_frame();
        let icons = self.renderer.icons();
        let images = self.renderer.images();
        let mut video_textures = self.renderer.video_textures();
        self.encoder.encode(
            display_list,
            geometry,
            resources,
            &mut glyph_atlases,
            MediaSources {
                icons: &icons,
                images: &images,
                videos: &video_textures,
            },
        );
        #[cfg(feature = "frame-capture")]
        let encoded = Instant::now();
        drop(icons);
        resources.bind_buffers();
        for (kind, resident_pages) in [
            (AtlasKind::Mask, &mut self.resident_mask_pages),
            (AtlasKind::Color, &mut self.resident_color_pages),
        ] {
            let atlas = glyph_atlases.atlas(kind);
            for page in *resident_pages..atlas.page_count() {
                self.residency_set
                    .addAllocation(ProtocolObject::<dyn MTLAllocation>::from_ref(atlas.texture(page)));
            }
            *resident_pages = atlas.page_count();
        }
        self.residency_set.commit();

        self.command_buffer
            .beginCommandBufferWithAllocator(&resources.allocator);
        self.command_buffer.useResidencySet(&self.residency_set);
        if let Some(screen) = screen {
            self.command_buffer.useResidencySet(screen.residency_set);
        }
        let mut image_textures = self.renderer.image_textures();
        image_textures.begin_frame();
        self.command_buffer.useResidencySet(image_textures.residency_set());
        video_textures.begin_frame();
        self.command_buffer.useResidencySet(video_textures.residency_set());
        FrameExecution {
            renderer: &self.renderer,
            resources,
            glyph_atlases: &glyph_atlases,
            images: &images,
            image_textures: &mut image_textures,
            video_textures: &video_textures,
            canvas_painter: self.canvas_painter.as_deref_mut(),
            theme,
            command_buffer: &self.command_buffer,
            render_pass: &self.render_pass,
            residency_set: &self.residency_set,
            geometry,
            targets: &mut self.targets,
            open_groups: &mut self.open_groups,
            pass: None,
        }
        .run(target);
        self.command_buffer.endCommandBuffer();

        let queue = self.renderer.queue();
        if let Some(screen) = screen {
            queue.waitForDrawable(screen.drawable);
        }
        let mut command_buffers = [NonNull::from(&*self.command_buffer)];
        // SAFETY: the pointer is to an array of one live command buffer.
        unsafe { queue.commit_count(NonNull::from(&mut command_buffers).cast(), command_buffers.len()) };
        if let Some(screen) = screen {
            queue.signalDrawable(screen.drawable);
            screen.drawable.present();
        }
        let frame = self.clock.submit();
        queue.signalEvent_value(self.clock.finished_frames(), frame);
        self.frames[position].last_frame = frame;
        // A texture let go from here on counts this frame among those that may read it.
        drop(image_textures);
        drop(video_textures);
        #[cfg(feature = "frame-capture")]
        {
            self.last_draw = Some(DrawTimes {
                instance_writing: encoded - began,
                command_encoding: encoded.elapsed(),
            });
        }
    }

    /// Blocks until the GPU has drawn every frame handed to it.
    pub(crate) fn wait_until_rendered(&self) {
        self.clock.wait_for(self.clock.submitted_frames());
    }

    /// What the last draw into a target of `geometry` handed the GPU.
    #[cfg(feature = "frame-capture")]
    pub(crate) fn capture(&self, geometry: &TargetGeometry) -> Result<CapturedFrame, UncapturedFrame> {
        let times = self.last_draw.ok_or(UncapturedFrame::NothingDrawn)?;
        let last_drawn = (self.next_frame_resources + self.frames.len() - 1) % self.frames.len();
        CapturedFrame::read(
            &self.frames[last_drawn],
            &self.renderer.glyph_atlases(),
            geometry,
            times,
        )
    }
}

impl Debug for FrameRenderer {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FrameRenderer")
            .field("frames_in_flight", &self.frames.len())
            .field("submitted_frames", &self.clock.submitted_frames())
            .field("has_canvas_painter", &self.canvas_painter.is_some())
            .finish_non_exhaustive()
    }
}

impl Drop for FrameRenderer {
    /// The GPU may still read the buffers of the last frames.
    fn drop(&mut self) {
        self.wait_until_rendered();
    }
}
