use crate::paint::item_range::ItemRange;
use crate::text::font_request::FontRequest;

/// A stretch of the text of a [`TextRequest`](crate::TextRequest) set in one font and spacing.
/// The runs of a request cover its text end to end, in the order of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextRun<'a> {
    /// The bytes of the text the run covers.
    pub text: ItemRange,
    pub font: FontRequest<'a>,
    /// The space added after every character of the run, in CSS pixels.
    pub letter_spacing: f32,
    /// The room left before the first character of the run, in CSS pixels: the margin, the
    /// border and the padding of the inline boxes that open at it. It widens the line the
    /// character is set on and moves the glyphs after it.
    pub space_before: f32,
    /// The room left after the last character of the run, as [`Self::space_before`] is before
    /// its first.
    pub space_after: f32,
}

impl<'a> TextRun<'a> {
    /// The one run of a whole text set in one font, with no room at its edges.
    pub fn covering(text: &str, font: FontRequest<'a>, letter_spacing: f32) -> Self {
        Self {
            text: ItemRange {
                start: 0,
                end: u32::try_from(text.len()).expect("a text is shorter than 4 GiB"),
            },
            font,
            letter_spacing,
            space_before: 0.0,
            space_after: 0.0,
        }
    }
}
