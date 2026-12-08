use crate::length::Length;
use crate::token::Token;
use crate::tracking::Tracking;

/// A `letter-spacing`: the space added after every character.
#[derive(Clone, Debug, PartialEq)]
pub enum LetterSpacing {
    /// A length in px; `normal` is a length of zero.
    Length(Length),
    /// A multiple of the font size of the element.
    Em(f32),
    Token(Token<Tracking>),
}
