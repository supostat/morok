use crate::render::pixel_rect::PixelRect;

/// The device pixels of the target a batch may draw into, as the frame names them: they may
/// reach past the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapturedScissor {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl CapturedScissor {
    pub(crate) fn of(pixels: PixelRect) -> Self {
        Self {
            x: pixels.x,
            y: pixels.y,
            width: pixels.width,
            height: pixels.height,
        }
    }
}
