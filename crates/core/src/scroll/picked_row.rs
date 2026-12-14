use crate::element_id::ElementId;

/// The row an anchored `Scroll` element holds through the next layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PickedRow {
    pub(crate) row: ElementId,
    /// How far below the top of the padding box of the scroller layout placed the top of the
    /// row, the offset left out.
    pub(crate) top: f64,
    /// The vertical offset the row was picked at: content moved since then shows another row
    /// first.
    pub(crate) offset: f64,
}

impl PickedRow {
    pub(crate) fn is_picked_at(&self, offset: f64) -> bool {
        self.offset.to_bits() == offset.to_bits()
    }
}
