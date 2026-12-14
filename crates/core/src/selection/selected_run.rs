use std::ops::Range;

use morok_style::Color;

use crate::element_id::ElementId;

/// The selected characters of one `Text`, as its paragraph paints their highlight.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SelectedRun {
    pub(crate) text: ElementId,
    /// The bytes of the text of the paragraph.
    pub(crate) characters: Range<usize>,
    pub(crate) color: Color,
    /// Whether the selection runs on past these characters into a later text.
    pub(crate) runs_on: bool,
}
