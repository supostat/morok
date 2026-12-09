use wgpu::{Buffer, BufferAddress, BufferDescriptor, BufferUsages, Device, Queue};

/// A buffer of the GPU that one kind of captured entries is written into, frame after frame. It
/// grows when a frame holds more than it can, and is never empty: a binding of no bytes is
/// invalid.
#[derive(Debug)]
pub(crate) struct ReplayBuffer {
    label: &'static str,
    usage: BufferUsages,
    buffer: Buffer,
}

impl ReplayBuffer {
    pub(crate) fn new(device: &Device, label: &'static str, usage: BufferUsages) -> Self {
        Self {
            label,
            usage,
            buffer: create(device, label, usage, INITIAL_SIZE),
        }
    }

    pub(crate) fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    /// Writes the bytes from the start of the buffer, growing it first when they do not fit.
    /// Tells whether it grew: a bind group made before holds the buffer it replaced.
    pub(crate) fn write(&mut self, device: &Device, queue: &Queue, bytes: &[u8]) -> bool {
        let needed = bytes.len() as BufferAddress;
        let grows = needed > self.buffer.size();
        if grows {
            self.buffer = create(device, self.label, self.usage, needed.next_power_of_two());
        }
        queue.write_buffer(&self.buffer, 0, bytes);
        grows
    }
}

fn create(device: &Device, label: &str, usage: BufferUsages, size: BufferAddress) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

const INITIAL_SIZE: BufferAddress = 4096;
