use crate::element_id::ElementId;
use crate::paint::item_range::ItemRange;
use crate::text::line_metrics::LineMetrics;

/// An inline-level element of a paragraph, an inline `Text` or `Element`, and what its runs and
/// its lines take from it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InlineBox {
    pub(crate) element: ElementId,
    /// The runs inside the box; none for a box without characters, which has no fragment.
    pub(crate) runs: ItemRange,
    /// The room the box takes before its first character: its left margin, border and padding.
    pub(crate) left_room: f32,
    /// The part of [`Self::left_room`] inside its border box: its left border and padding.
    pub(crate) left_edge: f32,
    pub(crate) right_room: f32,
    pub(crate) right_edge: f32,
    /// From the left edge of its first fragment to the glyph of its first character: its left
    /// border and padding and the room of the boxes inside it that open where it opens.
    pub(crate) left_inset: f32,
    /// From the end of the glyph of its last character to the right edge of its last fragment.
    pub(crate) right_inset: f32,
    /// Its own line box, by its font and its line height: every line it is on reaches as far.
    pub(crate) line: LineMetrics,
    /// Its border and padding above the content area of its font.
    pub(crate) top_edge: f32,
    /// Its border and padding below the content area of its font.
    pub(crate) bottom_edge: f32,
}

impl InlineBox {
    pub(crate) fn holds_characters(&self) -> bool {
        self.runs.start < self.runs.end
    }

    pub(crate) fn holds_run(&self, run: u32) -> bool {
        (self.runs.start..self.runs.end).contains(&run)
    }

    /// Whether a run from `first` to `last`, both included, is inside the box.
    pub(crate) fn meets(&self, first: u32, last: u32) -> bool {
        self.holds_characters() && self.runs.start <= last && first < self.runs.end
    }
}
