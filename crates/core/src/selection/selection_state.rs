use crate::selection::place_drag::PlaceDrag;
use crate::selection::static_selection::StaticSelection;

/// The static selection of a tree with what moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SelectionState {
    pub(crate) selection: StaticSelection,
    /// What the press held down selected; none once the button is released.
    pub(crate) drag: Option<PlaceDrag>,
    /// The column on the surface Up and Down keep the head in; none until one of them moves it.
    pub(crate) goal_x: Option<f32>,
}
