use morok_platform::{CapturedAtlasPage, CapturedTexelFormat};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry,
    BindingResource, BindingType, Device, Extent3d, Origin3d, Queue, ShaderStages, TexelCopyBufferLayout,
    TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat,
    TextureSampleType, TextureUsages, TextureViewDescriptor, TextureViewDimension,
};

/// The texture a captured page of a glyph atlas is written into, and the bind group the glyph
/// pipeline reads it through.
#[derive(Debug)]
pub(crate) struct AtlasPageTexture {
    format: CapturedTexelFormat,
    side: usize,
    texture: Texture,
    bind_group: BindGroup,
}

impl AtlasPageTexture {
    pub(crate) fn layout(device: &Device) -> BindGroupLayout {
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("atlas page"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Float { filterable: false },
                    view_dimension: TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        })
    }

    pub(crate) fn new(device: &Device, layout: &BindGroupLayout, page: &CapturedAtlasPage) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("atlas page"),
            size: extent_of(page),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: texture_format(page.format),
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("atlas page"),
            layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&view),
            }],
        });
        Self {
            format: page.format,
            side: page.side,
            texture,
            bind_group,
        }
    }

    /// Whether the page fits this texture: the same format and the same side.
    pub(crate) fn holds(&self, page: &CapturedAtlasPage) -> bool {
        self.format == page.format && self.side == page.side
    }

    pub(crate) fn write(&self, queue: &Queue, page: &CapturedAtlasPage) {
        let bytes_per_texel = texture_format(page.format)
            .block_copy_size(None)
            .expect("an atlas format is copied texel by texel");
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &page.pixels,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(page.side as u32 * bytes_per_texel),
                rows_per_image: Some(page.side as u32),
            },
            extent_of(page),
        );
    }

    pub(crate) fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }
}

fn texture_format(format: CapturedTexelFormat) -> TextureFormat {
    match format {
        CapturedTexelFormat::R8Unorm => TextureFormat::R8Unorm,
        CapturedTexelFormat::Bgra8Unorm => TextureFormat::Bgra8Unorm,
    }
}

fn extent_of(page: &CapturedAtlasPage) -> Extent3d {
    Extent3d {
        width: page.side as u32,
        height: page.side as u32,
        depth_or_array_layers: 1,
    }
}
