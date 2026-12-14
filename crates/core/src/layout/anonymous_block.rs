use taffy::Layout;

use crate::element_id::ElementId;
use crate::text::text_layout::TextLayout;

/// The block CSS wraps around a run of inline-level children that stand among block-level
/// ones. It has no element: its container keeps its box and its lines.
#[derive(Debug)]
pub(crate) struct AnonymousBlock {
    /// The first child of the run, which names the block.
    pub(crate) first_child: ElementId,
    /// The box layout gave the block, relative to the border box of its container.
    pub(crate) layout: Layout,
    /// The lines of the run, relative to the box of the block.
    pub(crate) text_layout: TextLayout,
}
