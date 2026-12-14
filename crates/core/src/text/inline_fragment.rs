use crate::element_id::ElementId;
use crate::geometry::rect::Rect;

/// The part of an inline element on one line of its paragraph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InlineFragment {
    pub(crate) element: ElementId,
    /// Relative to the box the lines of the paragraph are placed in, as its line boxes are.
    pub(crate) rect: Rect,
}
