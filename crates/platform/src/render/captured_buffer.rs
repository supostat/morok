use bytemuck::Pod;

use crate::render::gpu_buffer::GpuBuffer;

/// The entries of a buffer of a frame, byte for byte as the shaders read them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedBuffer {
    /// The size of one entry in bytes.
    pub stride: usize,
    pub bytes: Vec<u8>,
}

impl CapturedBuffer {
    pub(crate) fn of<Entry: Pod>(buffer: &GpuBuffer<Entry>) -> Self {
        Self {
            stride: size_of::<Entry>(),
            bytes: bytemuck::cast_slice(buffer.entries()).to_vec(),
        }
    }
}
