use cssparser::{Parser, Token};
use morok_style::{Pixels, Tracking};

use super::{Parsed, rejected};

const EM: &str = "em";

/// A letter spacing in px or em, of either sign; a unitless zero is no spacing, as in CSS.
pub(crate) fn parse(input: &mut Parser<'_>) -> Parsed<Tracking> {
    match input.next()?.clone() {
        Token::Dimension { value, unit, .. } if unit.eq_ignore_ascii_case("px") && value.is_finite() => {
            Ok(Tracking::Pixels(Pixels(value)))
        }
        Token::Dimension { value, unit, .. } if unit.eq_ignore_ascii_case(EM) && value.is_finite() => {
            Ok(Tracking::Em(value))
        }
        Token::Number { value: 0.0, .. } => Ok(Tracking::Pixels(Pixels(0.0))),
        _ => rejected(),
    }
}
