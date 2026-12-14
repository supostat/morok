use crate::element_id::ElementId;

/// The elements a paragraph is collected from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParagraphContent {
    /// A block-level text: its own text alone, set in its style.
    Text(ElementId),
    /// The inline-level children of a block from the one at `first` to the first block-level
    /// one, set in the style of the block: all of them for a paragraph root, one run of them
    /// for an anonymous block.
    Children { block: ElementId, first: usize },
}

impl ParagraphContent {
    /// The element whose style the paragraph is set in: its strut, how it wraps, how its lines
    /// are aligned.
    pub(crate) fn block(self) -> ElementId {
        match self {
            Self::Text(text) => text,
            Self::Children { block, .. } => block,
        }
    }
}
