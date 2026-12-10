/// Where a line may break when no ordinary place to break fits it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OverflowWrap {
    /// Nowhere: a word wider than its line overflows it.
    Normal,
    /// Between any two characters, and the text can be as narrow as its widest character.
    Anywhere,
}
