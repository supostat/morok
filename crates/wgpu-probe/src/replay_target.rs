use futures::channel::oneshot;
use futures::executor::block_on;
use morok_platform::FrameImage;
use wgpu::{
    Buffer, BufferAddress, BufferDescriptor, BufferUsages, COPY_BYTES_PER_ROW_ALIGNMENT, CommandEncoder, Device,
    Extent3d, MapMode, Origin3d, PollType, TexelCopyBufferInfo, TexelCopyBufferLayout, TexelCopyTextureInfo, Texture,
    TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor,
};

/// The texture a frame is replayed into, `Bgra8Unorm` as the target of the kit, and the buffer
/// it is read back through.
#[derive(Debug)]
pub(crate) struct ReplayTarget {
    width: usize,
    height: usize,
    texture: Texture,
    view: TextureView,
    read_back: Buffer,
    /// The bytes of a row in the read-back buffer: a row of pixels padded to the alignment a
    /// copy from a texture asks.
    padded_row: usize,
}

impl ReplayTarget {
    pub(crate) fn new(device: &Device, width: usize, height: usize) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("replay target"),
            size: extent(width, height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        let padded_row = (width * BYTES_PER_PIXEL).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let read_back = device.create_buffer(&BufferDescriptor {
            label: Some("replay read-back"),
            size: (padded_row * height) as BufferAddress,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            width,
            height,
            texture,
            view,
            read_back,
            padded_row,
        }
    }

    pub(crate) fn has_size(&self, width: usize, height: usize) -> bool {
        self.width == width && self.height == height
    }

    pub(crate) fn view(&self) -> &TextureView {
        &self.view
    }

    pub(crate) fn copy_to_read_back(&self, encoder: &mut CommandEncoder) {
        encoder.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            TexelCopyBufferInfo {
                buffer: &self.read_back,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row as u32),
                    rows_per_image: Some(self.height as u32),
                },
            },
            extent(self.width, self.height),
        );
    }

    /// Waits for the GPU and reads the frame back as `OffscreenTarget::render` reads it: RGBA,
    /// rows from the top.
    pub(crate) fn read(&self, device: &Device) -> FrameImage {
        let slice = self.read_back.slice(..);
        let (mapped_sender, mapped) = oneshot::channel();
        slice.map_async(MapMode::Read, move |result| {
            mapped_sender.send(result).expect("the replay waits for its read-back");
        });
        device
            .poll(PollType::wait_indefinitely())
            .expect("the device finishes the replay");
        block_on(mapped)
            .expect("wgpu answers the mapping of the read-back")
            .expect("the read-back maps");
        let row_bytes = self.width * BYTES_PER_PIXEL;
        let mut pixels = Vec::with_capacity(row_bytes * self.height);
        {
            let padded_rows = slice.get_mapped_range().expect("the mapped read-back is readable");
            for row in padded_rows.chunks_exact(self.padded_row) {
                pixels.extend_from_slice(&row[..row_bytes]);
            }
        }
        self.read_back.unmap();
        for pixel in pixels.chunks_exact_mut(BYTES_PER_PIXEL) {
            pixel.swap(BLUE, RED);
        }
        FrameImage {
            width: self.width,
            height: self.height,
            pixels,
        }
    }
}

fn extent(width: usize, height: usize) -> Extent3d {
    Extent3d {
        width: width as u32,
        height: height as u32,
        depth_or_array_layers: 1,
    }
}

pub(crate) const TARGET_FORMAT: TextureFormat = TextureFormat::Bgra8Unorm;
const BYTES_PER_PIXEL: usize = 4;
const BLUE: usize = 0;
const RED: usize = 2;
