use crate::element_id::ElementId;

/// An element of the `Video` role, in or out of the tree, and the frame of its stream it was
/// last given.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VideoElement {
    pub(crate) element: ElementId,
    /// The serial of the frame the element was given; none before its first frame.
    pub(crate) serial: Option<u64>,
}
