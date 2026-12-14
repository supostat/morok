use morok_core::{ElementId, Size};
use morok_reactive::Signal;

/// A row of a [`RowStack`](crate::RowStack) that has an element: the element, and the signal
/// that follows its size from frame to frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BuiltRow {
    pub(crate) element: ElementId,
    pub(crate) size: Signal<Size>,
}
