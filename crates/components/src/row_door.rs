use morok_core::ElementId;
use morok_reactive::Memo;

/// An element the content of a row slot made the door of the menu of the row the slot shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowDoor {
    pub(crate) element: ElementId,
    /// The index of the row the slot shows, which changes as the slot moves.
    pub(crate) row: Memo<usize>,
}
