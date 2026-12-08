use crate::pixels::Pixels;

/// A letter spacing a `text-tracking` token holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tracking {
    Pixels(Pixels),
    /// A multiple of the font size of the element the spacing applies to.
    Em(f32),
}
