use cssparser::Parser;
use morok_style::{Color, Easing, FontFamilies, FontWeight, Leading, Milliseconds, Opacity, Pixels, Shadow, Tracking};

use crate::token_kind::TokenKind;
use crate::value_kind::ValueKind;
use crate::value_syntax::{Parsed, color, font_families, length, motion, number, shadow, tracking};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TokenValue {
    Color(Color),
    Length(Pixels),
    FontFamilies(FontFamilies),
    Leading(Leading),
    Tracking(Tracking),
    FontWeight(FontWeight),
    Shadow(Shadow),
    Duration(Milliseconds),
    Easing(Easing),
    Opacity(Opacity),
}

impl TokenValue {
    pub(crate) fn parse(kind: TokenKind, input: &mut Parser<'_>) -> Parsed<Self> {
        match kind {
            TokenKind::Color => color::parse(input).map(Self::Color),
            TokenKind::Length => length::parse(input).map(Self::Length),
            TokenKind::FontFamilies => font_families::parse(input).map(Self::FontFamilies),
            TokenKind::Leading => number::leading(input).map(Self::Leading),
            TokenKind::Tracking => tracking::parse(input).map(Self::Tracking),
            TokenKind::FontWeight => number::font_weight(input).map(Self::FontWeight),
            TokenKind::Shadow => shadow::parse(input).map(Self::Shadow),
            TokenKind::Motion => match input.try_parse(motion::duration) {
                Ok(duration) => Ok(Self::Duration(duration)),
                Err(_) => motion::easing(input).map(Self::Easing),
            },
            TokenKind::Opacity => number::unit_interval(input).map(|amount| Self::Opacity(Opacity(amount))),
        }
    }

    pub(crate) fn kind(&self) -> ValueKind {
        match self {
            Self::Color(_) => ValueKind::Color,
            Self::Length(_) => ValueKind::Length,
            Self::FontFamilies(_) => ValueKind::FontFamilies,
            Self::Leading(_) => ValueKind::Leading,
            Self::Tracking(_) => ValueKind::Tracking,
            Self::FontWeight(_) => ValueKind::FontWeight,
            Self::Shadow(_) => ValueKind::Shadow,
            Self::Duration(_) => ValueKind::Duration,
            Self::Easing(_) => ValueKind::Easing,
            Self::Opacity(_) => ValueKind::Opacity,
        }
    }
}
