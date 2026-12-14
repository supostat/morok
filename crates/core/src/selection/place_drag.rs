use crate::editing::selection_drag::DragUnit;
use crate::selection::text_place::TextPlace;

/// A static selection being drawn with the pointer held down: what the press selected stays
/// selected, and the selection grows from it to where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlaceDrag {
    /// The start and the end of what the press selected: a place, a word or a paragraph.
    pub(crate) origin: (TextPlace, TextPlace),
    pub(crate) unit: DragUnit,
}
