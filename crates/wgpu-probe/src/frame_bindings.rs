use morok_platform::{CapturedBuffer, CapturedFrame};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry,
    BindingType, BufferBindingType, BufferUsages, Device, Queue, ShaderStages,
};

use crate::replay_buffer::ReplayBuffer;

/// The buffers a captured frame is written into and the bind group both pipelines read them
/// through.
#[derive(Debug)]
pub(crate) struct FrameBindings {
    buffers: [ReplayBuffer; BINDINGS.len()],
    bind_group: BindGroup,
}

impl FrameBindings {
    pub(crate) fn layout(device: &Device) -> BindGroupLayout {
        let entries: Vec<BindGroupLayoutEntry> = (0..)
            .zip(BINDINGS)
            .map(|(binding, (_, kind))| BindGroupLayoutEntry {
                binding,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer {
                    ty: kind,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("frame bindings"),
            entries: &entries,
        })
    }

    pub(crate) fn new(device: &Device, layout: &BindGroupLayout) -> Self {
        let buffers = BINDINGS.map(|(label, kind)| ReplayBuffer::new(device, label, usage_of(kind)));
        let bind_group = bind_group_over(device, layout, &buffers);
        Self { buffers, bind_group }
    }

    pub(crate) fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }

    /// Writes every buffer of the frame; when one grew, the bind group is made again over the
    /// buffers as they are now.
    pub(crate) fn write(&mut self, device: &Device, queue: &Queue, layout: &BindGroupLayout, frame: &CapturedFrame) {
        let mut grew = false;
        for (buffer, captured) in self.buffers.iter_mut().zip(in_binding_order(frame)) {
            grew |= buffer.write(device, queue, &captured.bytes);
        }
        if grew {
            self.bind_group = bind_group_over(device, layout, &self.buffers);
        }
    }
}

/// The captured buffers in the order of their bindings.
fn in_binding_order(frame: &CapturedFrame) -> [&CapturedBuffer; BINDINGS.len()] {
    [
        &frame.rect_instances,
        &frame.uniforms,
        &frame.gradient_stops,
        &frame.clips,
        &frame.glyph_instances,
        &frame.transforms,
    ]
}

fn bind_group_over(device: &Device, layout: &BindGroupLayout, buffers: &[ReplayBuffer]) -> BindGroup {
    let entries: Vec<BindGroupEntry<'_>> = (0..)
        .zip(buffers)
        .map(|(binding, buffer)| BindGroupEntry {
            binding,
            resource: buffer.buffer().as_entire_binding(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("frame bindings"),
        layout,
        entries: &entries,
    })
}

fn usage_of(kind: BufferBindingType) -> BufferUsages {
    match kind {
        BufferBindingType::Uniform => BufferUsages::UNIFORM,
        BufferBindingType::Storage { .. } => BufferUsages::STORAGE,
    }
}

const READ_ONLY_STORAGE: BufferBindingType = BufferBindingType::Storage { read_only: true };

/// The buffers by binding. A binding is the index of the buffer in the Metal argument table.
const BINDINGS: [(&str, BufferBindingType); 6] = [
    ("rect instances", READ_ONLY_STORAGE),
    ("uniforms", BufferBindingType::Uniform),
    ("gradient stops", READ_ONLY_STORAGE),
    ("clips", READ_ONLY_STORAGE),
    ("glyph instances", READ_ONLY_STORAGE),
    ("transforms", READ_ONLY_STORAGE),
];
