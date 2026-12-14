/// The runs of a [`TextRequest`](crate::TextRequest) one measured line holds characters of:
/// from the first to the last, both included, by their numbers in the request. The height of a
/// line depends on them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineRuns {
    pub first: u32,
    pub last: u32,
}
