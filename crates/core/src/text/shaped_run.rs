use crate::paint::item_range::ItemRange;
use crate::text::font_id::FontId;

/// Consecutive glyphs of a line set in one font.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedRun {
    pub font: FontId,
    /// The glyphs of the run in the glyph buffer it was shaped into.
    pub glyphs: ItemRange,
    /// The number of the run of the request its glyphs come from. A run of the request may be
    /// set in several, for a fallback font or a change of direction.
    pub source: u32,
    /// From the origin of the first glyph to the end of the last: the advances of the glyphs,
    /// without the room at the edges of the run of the request.
    pub advance: f32,
}
