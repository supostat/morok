/// An inline box of a paragraph being collected, between its first and its last child.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenBox {
    /// The number of the box among the boxes of the paragraph.
    pub(crate) index: usize,
    /// The room of the boxes opened before it that waited for a run when it opened.
    pub(crate) room_before: f32,
    /// Whether no character came since the box opened.
    pub(crate) awaits_run: bool,
}
