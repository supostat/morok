use crate::selection::text_place::TextPlace;

/// The selected part of the static text of a tree: from the place it was begun at, its anchor,
/// to the place the pointer and the keys move, its head. It runs through the texts of one
/// region in tree order, whichever way it was drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StaticSelection {
    pub anchor: TextPlace,
    pub head: TextPlace,
}

impl StaticSelection {
    /// A selection of nothing at a place.
    pub const fn collapsed(place: TextPlace) -> Self {
        Self {
            anchor: place,
            head: place,
        }
    }
}
