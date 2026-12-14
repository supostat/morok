use crate::view::ScrollArea;

/// The row an application asked a [`RowStack`](crate::RowStack) to scroll to, and the scroll
/// of the viewport that met the request: the window stands around the row while the viewport
/// stays at that scroll, until the frame that brought the row into view moved it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RowGoal<Key> {
    pub(crate) key: Key,
    pub(crate) asked_at: ScrollArea,
}
