use std::fmt::{Debug, Formatter, Result};

use morok_core::ElementId;

use crate::view::Mount;

/// The state of a split view once it has the pane that takes the room the others leave: it
/// mounts, and it takes no second such pane.
pub struct WithFlexiblePane {
    pub(crate) content: Box<dyn FnOnce(&mut Mount<'_>) -> ElementId>,
    /// How many panes of a length of their own lie before it.
    pub(crate) panes_before: usize,
}

impl Debug for WithFlexiblePane {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("WithFlexiblePane")
            .field("panes_before", &self.panes_before)
            .finish_non_exhaustive()
    }
}
