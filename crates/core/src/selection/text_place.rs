use crate::element_id::ElementId;

/// A place in the text of a [`Role::Text`](crate::Role::Text) element: the byte of its text a
/// caret would stand before, at the edge of a grapheme cluster.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextPlace {
    pub text: ElementId,
    pub offset: usize,
}
