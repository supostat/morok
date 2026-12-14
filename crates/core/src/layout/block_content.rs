use morok_style::Display;

use crate::element_arena::ElementArena;
use crate::element_id::ElementId;

/// What the children of an element in flow are, which decides how it lays them out. Children
/// without a box take no part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BlockContent {
    /// No inline-level child: Taffy lays the children out as blocks, or as items of a flex or
    /// grid container.
    #[default]
    Blocks,
    /// Inline-level children only: their lines are one paragraph, and the element is a leaf
    /// measured through it.
    Paragraph,
    /// Inline-level children among block-level ones: every run of inline-level children is
    /// wrapped in an anonymous block, as CSS has it.
    Mixed,
}

impl BlockContent {
    /// Only a block container holds inline-level children: those of a flex or a grid container
    /// are blockified when they are styled.
    pub(crate) fn of(elements: &ElementArena, id: ElementId) -> Self {
        let element = &elements[id];
        if element.style.layout.display != Display::Block || !element.role.is_container() {
            return Self::Blocks;
        }
        let mut holds_inline = false;
        let mut holds_blocks = false;
        for child in &element.children {
            match elements[*child].style.layout.display {
                Display::None => {}
                Display::Inline => holds_inline = true,
                Display::Block | Display::Flex | Display::Grid => holds_blocks = true,
            }
        }
        match (holds_inline, holds_blocks) {
            (false, _) => Self::Blocks,
            (true, false) => Self::Paragraph,
            (true, true) => Self::Mixed,
        }
    }
}
