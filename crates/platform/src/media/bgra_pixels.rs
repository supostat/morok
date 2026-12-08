use std::fmt::{self, Debug, Formatter};

const BYTES_PER_PIXEL: usize = 4;

/// The pixels of a picture as the GPU takes them: rows from the top with no padding between
/// them, four bytes to a pixel of premultiplied blue, green, red and alpha in sRGB.
#[derive(Clone, PartialEq, Eq)]
pub struct BgraPixels {
    width: u32,
    height: u32,
    bytes: Vec<u8>,
}

impl BgraPixels {
    /// Pixels `width` wide and `height` high, whose `bytes` hold every row in turn.
    ///
    /// # Panics
    ///
    /// When a side is zero, or when `bytes` is not `width × height × 4` bytes long.
    pub fn new(width: u32, height: u32, bytes: Vec<u8>) -> Self {
        assert!(width > 0 && height > 0, "pixels of {width} by {height} have no pixel");
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL));
        assert!(
            expected == Some(bytes.len()),
            "pixels of {width} by {height} take {width} × {height} × {BYTES_PER_PIXEL} bytes, not {}",
            bytes.len()
        );
        Self { width, height, bytes }
    }

    /// The pixels of a row.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The rows.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Every row in turn, four bytes to a pixel.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes of one row.
    pub(crate) fn bytes_per_row(&self) -> usize {
        self.width as usize * BYTES_PER_PIXEL
    }
}

impl Debug for BgraPixels {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BgraPixels")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}
