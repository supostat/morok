use std::fmt::{self, Debug, Formatter};
use std::ptr::{self, NonNull};

use objc2::runtime::ProtocolObject;
use objc2_core_foundation::CFRetained;
use objc2_core_video::{CVMetalTexture, CVMetalTextureCache, CVMetalTextureGetTexture, kCVReturnSuccess};
use objc2_metal::{MTLPixelFormat, MTLTexture};

use crate::media::video_frame::VideoFrame;
use crate::render::resident_texture::ResidentTexture;
use crate::render::shared_texture::SharedTexture;

const BYTES_PER_PIXEL: usize = 4;

/// The texture Core Video maps over the surface of a frame. Core Video keeps neither the
/// mapping nor the frame for the GPU, so both live as long as the texture is resident.
pub(crate) struct FrameTexture {
    texture: SharedTexture,
    mapping: CFRetained<CVMetalTexture>,
    frame: VideoFrame,
}

// SAFETY: Core Video lets any thread retain and release a texture of its cache, and the kit
// only reads the texture, under the lock around the video textures that own it.
unsafe impl Send for FrameTexture {}

impl FrameTexture {
    /// Maps the pixels of the frame to a texture of the cache, texel for pixel.
    ///
    /// # Panics
    ///
    /// When Core Video maps no texture over the frame.
    pub(crate) fn map(cache: &CVMetalTextureCache, frame: VideoFrame) -> Self {
        let (width, height) = (frame.width(), frame.height());
        let mut mapped: *mut CVMetalTexture = ptr::null_mut();
        // SAFETY: the frame is one plane of BGRA pixels on an IOSurface, which the format and
        // the size of the texture match, and the mapping is written to a local pointer.
        let result = unsafe {
            CVMetalTextureCache::create_texture_from_image(
                None,
                cache,
                frame.buffer(),
                None,
                MTLPixelFormat::BGRA8Unorm,
                width as usize,
                height as usize,
                0,
                NonNull::from(&mut mapped),
            )
        };
        assert!(
            result == kCVReturnSuccess,
            "Core Video maps a frame of {width} by {height} pixels to a texture: error {result}"
        );
        let mapped = NonNull::new(mapped).expect("Core Video returns the texture it mapped");
        // SAFETY: a texture Core Video creates is handed over with one reference, which is ours.
        let mapping = unsafe { CFRetained::from_raw(mapped) };
        let texture = CVMetalTextureGetTexture(&mapping).expect("a texture Core Video maps is a Metal texture");
        Self {
            texture: SharedTexture(texture),
            mapping,
            frame,
        }
    }

    /// The pixels of a row of the frame.
    pub(crate) fn width(&self) -> u32 {
        self.frame.width()
    }

    /// The rows of the frame.
    pub(crate) fn height(&self) -> u32 {
        self.frame.height()
    }

    /// What the texels of the frame take.
    pub(crate) fn bytes(&self) -> usize {
        self.width() as usize * self.height() as usize * BYTES_PER_PIXEL
    }
}

impl ResidentTexture for FrameTexture {
    fn texture(&self) -> &ProtocolObject<dyn MTLTexture> {
        &self.texture.0
    }
}

impl Debug for FrameTexture {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FrameTexture")
            .field("frame", &self.frame)
            .field("mapping", &self.mapping)
            .finish_non_exhaustive()
    }
}
