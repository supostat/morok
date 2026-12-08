use std::fmt::{self, Debug, Formatter};
use std::ptr::{self, NonNull};

use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetHeight, CVPixelBufferGetIOSurface, CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferMetalCompatibilityKey, kCVPixelFormatType_32BGRA,
    kCVReturnSuccess,
};

use crate::media::bgra_pixels::BgraPixels;
use crate::media::unsupported_frame::UnsupportedFrame;

/// A frame of a video: pixels of premultiplied 32-bit BGRA in sRGB on an `IOSurface`, which the
/// GPU reads where they lie. A player of `AVFoundation` gives such buffers when its video output
/// asks for `kCVPixelFormatType_32BGRA`.
pub struct VideoFrame {
    buffer: CFRetained<CVPixelBuffer>,
}

// SAFETY: Core Video lets any thread retain and release a pixel buffer, and the kit only reads
// the pixels of a frame.
unsafe impl Send for VideoFrame {}

impl VideoFrame {
    /// The frame `buffer` holds.
    ///
    /// # Errors
    ///
    /// When the pixels of the buffer are not 32-bit BGRA, or no `IOSurface` backs it.
    pub fn new(buffer: CFRetained<CVPixelBuffer>) -> Result<Self, UnsupportedFrame> {
        let pixel_format = CVPixelBufferGetPixelFormatType(&buffer);
        if pixel_format != kCVPixelFormatType_32BGRA {
            return Err(UnsupportedFrame::PixelFormat(pixel_format));
        }
        if CVPixelBufferGetIOSurface(Some(&buffer)).is_none() {
            return Err(UnsupportedFrame::NoSurface);
        }
        Ok(Self { buffer })
    }

    /// A frame of the pixels, copied onto an `IOSurface` of their size.
    ///
    /// # Panics
    ///
    /// When Core Video makes no buffer of that size.
    pub fn from_pixels(pixels: &BgraPixels) -> Self {
        let (width, height) = (pixels.width(), pixels.height());
        // SAFETY: the keys are constants of Core Video.
        let keys: [&CFString; 2] = unsafe {
            [
                kCVPixelBufferIOSurfacePropertiesKey,
                kCVPixelBufferMetalCompatibilityKey,
            ]
        };
        let default_surface = CFDictionary::<CFString, CFType>::empty();
        let values: [&CFType; 2] = [default_surface.as_ref(), CFBoolean::new(true).as_ref()];
        let attributes = CFDictionary::<CFString, CFType>::from_slices(&keys, &values);
        let mut created: *mut CVPixelBuffer = ptr::null_mut();
        // SAFETY: the attributes map keys of pixel buffers to values of their types, and the
        // buffer is written to a local pointer.
        let result = unsafe {
            CVPixelBufferCreate(
                None,
                width as usize,
                height as usize,
                kCVPixelFormatType_32BGRA,
                Some(attributes.as_opaque()),
                NonNull::from(&mut created),
            )
        };
        assert!(
            result == kCVReturnSuccess,
            "Core Video makes a buffer of {width} by {height} pixels: error {result}"
        );
        let created = NonNull::new(created).expect("Core Video returns the buffer it made");
        // SAFETY: a buffer Core Video creates is handed over with one reference, which is ours.
        let buffer = unsafe { CFRetained::from_raw(created) };
        copy_rows(&buffer, pixels);
        Self { buffer }
    }

    /// The pixels of a row.
    pub fn width(&self) -> u32 {
        CVPixelBufferGetWidth(&self.buffer) as u32
    }

    /// The rows.
    pub fn height(&self) -> u32 {
        CVPixelBufferGetHeight(&self.buffer) as u32
    }

    pub(crate) fn buffer(&self) -> &CVPixelBuffer {
        &self.buffer
    }
}

impl Debug for VideoFrame {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VideoFrame")
            .field("width", &self.width())
            .field("height", &self.height())
            .finish_non_exhaustive()
    }
}

/// Copies the pixels into the buffer row by row: a row of the surface may be longer than a row
/// of the pixels.
fn copy_rows(buffer: &CVPixelBuffer, pixels: &BgraPixels) {
    let lock = CVPixelBufferLockFlags::empty();
    // SAFETY: the buffer is unlocked again below.
    let locked = unsafe { CVPixelBufferLockBaseAddress(buffer, lock) };
    assert!(
        locked == kCVReturnSuccess,
        "Core Video locks a buffer it made: error {locked}"
    );
    let base = CVPixelBufferGetBaseAddress(buffer).cast::<u8>();
    let bytes_per_row = CVPixelBufferGetBytesPerRow(buffer);
    let row_length = pixels.bytes_per_row();
    assert!(
        !base.is_null() && bytes_per_row >= row_length,
        "a locked buffer of {} pixels a row has rows of {bytes_per_row} bytes",
        pixels.width()
    );
    for (position, row) in pixels.bytes().chunks_exact(row_length).enumerate() {
        // SAFETY: the buffer is locked, its base points at `height` rows of `bytes_per_row`
        // bytes, and a row of the pixels fits in one of them.
        unsafe {
            ptr::copy_nonoverlapping(row.as_ptr(), base.add(position * bytes_per_row), row_length);
        }
    }
    // SAFETY: the buffer was locked above with the same flags.
    let unlocked = unsafe { CVPixelBufferUnlockBaseAddress(buffer, lock) };
    assert!(
        unlocked == kCVReturnSuccess,
        "Core Video unlocks a buffer it locked: error {unlocked}"
    );
}
