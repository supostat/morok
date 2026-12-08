use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;

use morok_core::ImageId;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLAllocation, MTLDevice, MTLOrigin, MTLRegion, MTLResidencySet, MTLResidencySetDescriptor, MTLSize,
    MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};

use crate::media::bgra_pixels::BgraPixels;
use crate::render::frame_clocks::FrameClocks;
use crate::render::renderer::PIXEL_FORMAT;
use crate::render::retired_textures::RetiredTextures;
use crate::render::shared_residency_set::SharedResidencySet;
use crate::render::shared_texture::SharedTexture;

#[derive(Debug)]
struct ImageTexture {
    texture: SharedTexture,
    bytes: usize,
    /// The last frame that drew the image.
    last_used: u64,
}

/// The textures of the images too large for the color atlas, kept under a byte budget: when
/// a new one does not fit, the images no frame has drawn for the longest are evicted and are
/// uploaded again when next drawn. The textures live in a residency set of their own that
/// every command buffer of the renderer uses; one evicted or released leaves it once the frames
/// that may read it have finished.
#[derive(Debug)]
pub(crate) struct ImageTextures {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    residency_set: SharedResidencySet,
    budget: usize,
    textures: HashMap<ImageId, ImageTexture>,
    retired: RetiredTextures<SharedTexture>,
    bytes: usize,
    frame: u64,
    uploads: u64,
    evictions: u64,
}

impl ImageTextures {
    pub(crate) fn new(
        device: &Retained<ProtocolObject<dyn MTLDevice>>,
        budget: usize,
        frame_clocks: FrameClocks,
    ) -> Self {
        let residency_set = device
            .newResidencySetWithDescriptor_error(&MTLResidencySetDescriptor::new())
            .unwrap_or_else(|error| panic!("Metal creates a residency set: {}", error.localizedDescription()));
        Self {
            device: device.clone(),
            residency_set: SharedResidencySet(residency_set),
            budget,
            textures: HashMap::new(),
            retired: RetiredTextures::new(frame_clocks),
            bytes: 0,
            frame: 0,
            uploads: 0,
            evictions: 0,
        }
    }

    /// From here on the textures a frame draws are in use: they are not evicted before the
    /// next frame begins. Textures let go whose frames have finished leave the GPU now.
    pub(crate) fn begin_frame(&mut self) {
        self.frame += 1;
        self.retired.release_finished(&self.residency_set.0);
    }

    /// The set every command buffer that may draw an image uses.
    pub(crate) fn residency_set(&self) -> &ProtocolObject<dyn MTLResidencySet> {
        &self.residency_set.0
    }

    /// The texture of the image, uploaded now when no frame holds it; what the budget cannot
    /// hold is evicted first.
    pub(crate) fn texture(&mut self, image: ImageId, pixels: &BgraPixels) -> &ProtocolObject<dyn MTLTexture> {
        if !self.textures.contains_key(&image) {
            self.make_room(pixels.bytes().len());
            self.upload(image, pixels);
        }
        let held = self.textures.get_mut(&image).expect("the image was uploaded");
        held.last_used = self.frame;
        &held.texture.0
    }

    /// Lets the texture of a released image go.
    pub(crate) fn release(&mut self, image: ImageId) {
        if let Some(released) = self.textures.remove(&image) {
            self.bytes -= released.bytes;
            self.retired.retire(released.texture, released.bytes);
        }
        self.retired.release_finished(&self.residency_set.0);
    }

    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    pub(crate) fn retired_bytes(&self) -> usize {
        self.retired.bytes()
    }

    pub(crate) fn uploads(&self) -> u64 {
        self.uploads
    }

    pub(crate) fn evictions(&self) -> u64 {
        self.evictions
    }

    fn make_room(&mut self, bytes: usize) {
        while self.bytes + bytes > self.budget {
            let stale = self
                .textures
                .iter()
                .filter(|(_, texture)| texture.last_used < self.frame)
                .min_by_key(|(_, texture)| texture.last_used)
                .map(|(image, _)| *image);
            let Some(image) = stale else {
                return;
            };
            let evicted = self.textures.remove(&image).expect("the image was found");
            self.bytes -= evicted.bytes;
            self.evictions += 1;
            self.retired.retire(evicted.texture, evicted.bytes);
        }
    }

    fn upload(&mut self, image: ImageId, pixels: &BgraPixels) {
        let width = pixels.width() as usize;
        let height = pixels.height() as usize;
        // SAFETY: the format is a color format and the size is not zero.
        let descriptor = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                PIXEL_FORMAT,
                width,
                height,
                false,
            )
        };
        descriptor.setStorageMode(MTLStorageMode::Shared);
        descriptor.setUsage(MTLTextureUsage::ShaderRead);
        let texture = self
            .device
            .newTextureWithDescriptor(&descriptor)
            .expect("Metal creates a texture for an image");
        let region = MTLRegion {
            origin: MTLOrigin { x: 0, y: 0, z: 0 },
            size: MTLSize {
                width,
                height,
                depth: 1,
            },
        };
        // SAFETY: the pixels are `height` rows of `width` four-byte texels and the region is
        // the whole texture.
        unsafe {
            texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
                region,
                0,
                NonNull::new(pixels.bytes().as_ptr().cast_mut().cast::<c_void>()).expect("a slice is not null"),
                pixels.bytes_per_row(),
            );
        }
        self.residency_set
            .0
            .addAllocation(ProtocolObject::<dyn MTLAllocation>::from_ref(&*texture));
        self.residency_set.0.commit();
        let bytes = pixels.bytes().len();
        self.bytes += bytes;
        self.uploads += 1;
        self.textures.insert(
            image,
            ImageTexture {
                texture: SharedTexture(texture),
                bytes,
                last_used: self.frame,
            },
        );
    }
}
