/// The line `text-decoration: underline` draws under a run, as browsers on the Mac draw it: a
/// tenth of the font size thick and half as far below the baseline, whatever the font says of
/// its own underline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Underline {
    /// From the baseline down to the top edge of the line.
    pub(crate) top: f32,
    pub(crate) thickness: f32,
}

/// The thickness of an underline is this part of the font size.
const THICKNESS_PER_FONT_SIZE: f32 = 0.1;

impl Underline {
    /// The underline of a font of `font_size` CSS pixels on a surface that shows a CSS pixel
    /// with `scale` device pixels. On device pixels its thickness is rounded down and its
    /// distance from the baseline rounded up, and neither is less than one.
    pub(crate) fn of(font_size: f32, scale: f32) -> Self {
        let thickness = font_size * scale * THICKNESS_PER_FONT_SIZE;
        Self {
            top: (thickness / 2.0).ceil().max(1.0) / scale,
            thickness: thickness.floor().max(1.0) / scale,
        }
    }
}
