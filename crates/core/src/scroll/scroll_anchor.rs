use crate::element_id::ElementId;

/// What a `Scroll` element holds in place when layout moves its content: the row the user reads,
/// and, when asked, the end of the content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollAnchor {
    /// An element of the content whose children are the rows: before each layout the first of
    /// them that reaches into the viewport is held where it stands.
    pub rows: ElementId,
    /// Whether content scrolled to its end stays at its end as it grows or shrinks.
    pub follows_end: bool,
}
