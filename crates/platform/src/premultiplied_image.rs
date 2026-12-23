use std::ffi::c_void;

use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGImage, CGImageAlphaInfo, kCGColorSpaceSRGB,
};

const BITS_PER_CHANNEL: usize = 8;
const BYTES_PER_PIXEL: usize = 4;

/// An image of Core Graphics holding `pixels`: `height` rows from the top of `width` pixels of
/// red, green, blue and alpha, premultiplied, in sRGB. None when Core Graphics refuses them.
pub(crate) fn premultiplied_image(pixels: &mut [u8], width: usize, height: usize) -> Option<CFRetained<CGImage>> {
    assert_eq!(
        pixels.len(),
        width * height * BYTES_PER_PIXEL,
        "the pixels fill the rows of the image"
    );
    // SAFETY: the name is a constant of Core Graphics.
    let color_space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }));
    // SAFETY: the buffer holds `height` rows of `width` pixels of red, green, blue and alpha,
    // premultiplied, and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast::<c_void>(),
            width,
            height,
            BITS_PER_CHANNEL,
            width * BYTES_PER_PIXEL,
            color_space.as_deref(),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    CGBitmapContextCreateImage(Some(&context))
}
