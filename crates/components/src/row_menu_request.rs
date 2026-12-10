use morok_core::Point;

/// How the user asked for the menu of a row, when not by its door.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RowMenuRequest {
    /// The secondary button went down on the row, at a point of the surface.
    AtPoint { row: usize, at: Point },
    /// ⌃Return on the row the keyboard is on.
    ByKeyboard { row: usize },
}

impl RowMenuRequest {
    pub(crate) fn row(self) -> usize {
        match self {
            Self::AtPoint { row, .. } | Self::ByKeyboard { row } => row,
        }
    }
}
