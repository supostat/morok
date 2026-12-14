/// Whether the user may select the text of an element with the pointer and the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UserSelect {
    /// The text is not selected; a press on it selects nothing.
    None,
    /// The text is selected and copied as the text of a document is.
    Text,
}
