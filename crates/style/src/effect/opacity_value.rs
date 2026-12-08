use crate::opacity::Opacity;
use crate::token::Token;

/// An `opacity`: a number written in the stylesheet, or an `opacity-` token.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OpacityValue {
    Number(f32),
    Token(Token<Opacity>),
}
