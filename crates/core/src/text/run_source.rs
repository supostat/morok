use crate::element_id::ElementId;
use crate::paint::item_range::ItemRange;
use crate::text::font_metrics::FontMetrics;

/// Where a run of a paragraph comes from: the `Text` that holds its characters, whose color and
/// decoration it is painted in, and the metrics of its font, which place its decorations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RunSource {
    pub(crate) text: ElementId,
    pub(crate) font_metrics: FontMetrics,
    /// The bytes of the text of the paragraph the run covers.
    pub(crate) characters: ItemRange,
    /// Whether a collapsible space the text of the `Text` begins with is removed: one came
    /// right before it, or nothing did since the start of the paragraph.
    pub(crate) follows_collapsible_space: bool,
}
