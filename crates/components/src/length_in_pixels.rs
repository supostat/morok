use std::borrow::Cow;

use morok_style::{LengthPercentage, LengthPercentageAuto, Pixels};

/// A length of `length` CSS pixels.
pub(crate) fn pixels(length: f32) -> LengthPercentageAuto {
    LengthPercentageAuto::LengthPercentage(pixel_length(length))
}

/// A length of `length` CSS pixels, for a property that takes no `auto`.
pub(crate) fn pixel_length(length: f32) -> LengthPercentage {
    LengthPercentage {
        pixels: Pixels(length),
        fraction: None,
        tokens: Cow::Borrowed(&[]),
    }
}
