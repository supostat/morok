/// How an element lays out its children, or that it takes no part in layout at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Display {
    Block,
    /// The element lies on the lines of the paragraph of the block around it, as a `span` does.
    /// Only a text and a plain element can; any other element, the root, a child of a flex or
    /// grid container and an absolutely positioned element lay out as a block instead.
    Inline,
    Flex,
    Grid,
    None,
}
