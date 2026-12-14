use cssparser::{Parser, Token};
use morok_style::{
    ColorValue, Declaration, FontStyle, FontVariantNumeric, FontWeight, FontWeightValue, Length, LetterSpacing,
    LineHeight, OverflowWrap, Pixels, TextAlign, TextDecoration, TextOverflow, UserSelect, WhiteSpace,
};
use std::borrow::Cow;

use crate::compiled_tokens::CompiledTokens;
use crate::problem::Problem;
use crate::property::Property;
use crate::property_syntax::{accepts_keyword, color, keyword, length, peek};
use crate::span::Span;
use crate::token_id::TokenId;
use crate::token_reference;
use crate::value_error::{ValueError, ValueResult};

const NORMAL: &str = "normal";
const EM: &str = "em";
const AUTO: &str = "auto";

const FONT_WEIGHT_KEYWORDS: [(&str, FontWeight); 2] = [("normal", FontWeight(400)), ("bold", FontWeight(700))];
const FONT_STYLES: [(&str, FontStyle); 2] = [("normal", FontStyle::Normal), ("italic", FontStyle::Italic)];
const TEXT_ALIGNMENTS: [(&str, TextAlign); 5] = [
    ("start", TextAlign::Start),
    ("end", TextAlign::End),
    ("left", TextAlign::Left),
    ("right", TextAlign::Right),
    ("center", TextAlign::Center),
];
const TEXT_DECORATIONS: [(&str, TextDecoration); 3] = [
    ("none", TextDecoration::None),
    ("underline", TextDecoration::Underline),
    ("line-through", TextDecoration::LineThrough),
];
const TEXT_OVERFLOWS: [(&str, TextOverflow); 2] = [("clip", TextOverflow::Clip), ("ellipsis", TextOverflow::Ellipsis)];
const WHITE_SPACES: [(&str, WhiteSpace); 4] = [
    ("normal", WhiteSpace::Normal),
    ("nowrap", WhiteSpace::Nowrap),
    ("pre", WhiteSpace::Pre),
    ("pre-wrap", WhiteSpace::PreWrap),
];
const OVERFLOW_WRAPS: [(&str, OverflowWrap); 2] =
    [("normal", OverflowWrap::Normal), ("anywhere", OverflowWrap::Anywhere)];
const USER_SELECTS: [(&str, UserSelect); 2] = [("none", UserSelect::None), ("text", UserSelect::Text)];
const NUMERIC_VARIANTS: [(&str, FontVariantNumeric); 2] = [
    ("normal", FontVariantNumeric::Normal),
    ("tabular-nums", FontVariantNumeric::TabularNums),
];

pub(crate) const PROPERTIES: &[Property] = &[
    Property {
        name: "caret-color",
        expectation: "`auto`, a color token, `transparent` or `currentColor`",
        parse: |context, input| Ok(vec![Declaration::CaretColor(caret_color(context.tokens, input)?)]),
    },
    Property {
        name: "font-family",
        expectation: "a `font-` token",
        parse: |context, input| Ok(vec![Declaration::FontFamily(font_family(context.tokens, input)?)]),
    },
    Property {
        name: "font-size",
        expectation: "a `text-` size token or a `calc()` over one, not negative",
        parse: |context, input| Ok(vec![Declaration::FontSize(font_size(context.tokens, input)?)]),
    },
    Property {
        name: "font-weight",
        expectation: "`normal`, `bold` or a `text-weight-` token",
        parse: |context, input| Ok(vec![Declaration::FontWeight(font_weight(context.tokens, input)?)]),
    },
    Property {
        name: "font-style",
        expectation: "`normal` or `italic`",
        parse: |_, input| Ok(vec![Declaration::FontStyle(keyword(input, &FONT_STYLES)?)]),
    },
    Property {
        name: "line-height",
        expectation: "`normal` or a `text-leading` token",
        parse: |context, input| Ok(vec![Declaration::LineHeight(line_height(context.tokens, input)?)]),
    },
    Property {
        name: "letter-spacing",
        expectation: "`normal`, a length in px or em, or a `text-tracking` token",
        parse: |context, input| Ok(vec![Declaration::LetterSpacing(letter_spacing(context.tokens, input)?)]),
    },
    Property {
        name: "text-align",
        expectation: "`start`, `end`, `left`, `right` or `center`",
        parse: |_, input| Ok(vec![Declaration::TextAlign(keyword(input, &TEXT_ALIGNMENTS)?)]),
    },
    Property {
        name: "text-decoration",
        expectation: "`none`, `underline` or `line-through`",
        parse: |_, input| Ok(vec![Declaration::TextDecoration(keyword(input, &TEXT_DECORATIONS)?)]),
    },
    Property {
        name: "text-overflow",
        expectation: "`clip` or `ellipsis`",
        parse: |_, input| Ok(vec![Declaration::TextOverflow(keyword(input, &TEXT_OVERFLOWS)?)]),
    },
    Property {
        name: "white-space",
        expectation: "`normal`, `nowrap`, `pre` or `pre-wrap`",
        parse: |_, input| Ok(vec![Declaration::WhiteSpace(keyword(input, &WHITE_SPACES)?)]),
    },
    Property {
        name: "overflow-wrap",
        expectation: "`normal` or `anywhere`",
        parse: |_, input| Ok(vec![Declaration::OverflowWrap(keyword(input, &OVERFLOW_WRAPS)?)]),
    },
    Property {
        name: "font-variant-numeric",
        expectation: "`normal` or `tabular-nums`",
        parse: |_, input| {
            Ok(vec![Declaration::FontVariantNumeric(keyword(
                input,
                &NUMERIC_VARIANTS,
            )?)])
        },
    },
    Property {
        name: "user-select",
        expectation: "`none` or `text`",
        parse: |_, input| Ok(vec![Declaration::UserSelect(keyword(input, &USER_SELECTS)?)]),
    },
];

/// Typography comes from tokens: a value written out in a stylesheet is reported with the
/// token family it belongs to.
fn raw_typography(input: &mut Parser<'_>, what: &str, token_family: &str) -> ValueError {
    input.skip_whitespace();
    let start = input.position();
    while input.next().is_ok() {}
    Problem {
        span: Span::between(start, input.position()),
        message: format!("raw {what} are not supported"),
        hint: format!("it comes from a `{token_family}` token: `var(--{token_family}…)`"),
    }
    .into()
}

/// `auto` gives the caret the color of the text, which is what `currentColor` gives it.
fn caret_color(tokens: &CompiledTokens, input: &mut Parser<'_>) -> ValueResult<ColorValue> {
    if accepts_keyword(input, AUTO) {
        return Ok(ColorValue::CurrentColor);
    }
    color::parse(tokens, input)
}

fn font_family(
    tokens: &CompiledTokens,
    input: &mut Parser<'_>,
) -> ValueResult<morok_style::Token<morok_style::FontFamilies>> {
    if token_reference::is_ahead(input) {
        return token_reference::parse(tokens, input)?.font_families();
    }
    match peek(input) {
        Some(Token::Ident(_) | Token::QuotedString(_)) => Err(raw_typography(input, "font families", "font-")),
        _ => Err(ValueError::Mismatch),
    }
}

fn font_size(tokens: &CompiledTokens, input: &mut Parser<'_>) -> ValueResult<Length> {
    let before = input.state();
    let size = length::non_negative_length(tokens, input)?;
    if size.tokens.is_empty() {
        input.reset(&before);
        return Err(raw_typography(input, "font sizes", "text-"));
    }
    Ok(size)
}

fn font_weight(tokens: &CompiledTokens, input: &mut Parser<'_>) -> ValueResult<FontWeightValue> {
    if token_reference::is_ahead(input) {
        return Ok(FontWeightValue::Token(
            token_reference::parse(tokens, input)?.font_weight()?,
        ));
    }
    if matches!(peek(input), Some(Token::Number { .. })) {
        return Err(raw_typography(input, "font weights", "text-weight-"));
    }
    Ok(FontWeightValue::Keyword(keyword(input, &FONT_WEIGHT_KEYWORDS)?))
}

fn line_height(tokens: &CompiledTokens, input: &mut Parser<'_>) -> ValueResult<LineHeight> {
    if token_reference::is_ahead(input) {
        return Ok(LineHeight::Token(token_reference::parse(tokens, input)?.leading()?));
    }
    if accepts_keyword(input, NORMAL) {
        return Ok(LineHeight::Normal);
    }
    match peek(input) {
        Some(Token::Number { .. } | Token::Dimension { .. } | Token::Percentage { .. }) => {
            Err(raw_typography(input, "line heights", "text-leading"))
        }
        _ => Err(ValueError::Mismatch),
    }
}

/// A spacing in em stays a multiple: the font size it multiplies is that of the element the
/// spacing applies to, known only when its style is resolved.
fn letter_spacing(tokens: &CompiledTokens, input: &mut Parser<'_>) -> ValueResult<LetterSpacing> {
    if accepts_keyword(input, NORMAL) {
        return Ok(LetterSpacing::Length(Length {
            pixels: Pixels(0.0),
            tokens: Cow::Borrowed(&[]),
        }));
    }
    match token_reference::id_ahead(tokens, input)? {
        Some(TokenId::Length(_)) | None => {}
        Some(_) => return Ok(LetterSpacing::Token(token_reference::parse(tokens, input)?.tracking()?)),
    }
    if let Ok(multiplier) = input.try_parse(em_multiplier) {
        return Ok(LetterSpacing::Em(multiplier));
    }
    Ok(LetterSpacing::Length(length::length(tokens, input)?))
}

fn em_multiplier(input: &mut Parser<'_>) -> Result<f32, ()> {
    match input.next() {
        Ok(Token::Dimension { value, unit, .. }) if unit.eq_ignore_ascii_case(EM) && value.is_finite() => Ok(*value),
        _ => Err(()),
    }
}
