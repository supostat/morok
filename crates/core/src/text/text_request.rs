use morok_style::OverflowWrap;

use crate::text::text_run::TextRun;
use crate::text::width_constraint::WidthConstraint;

/// One question to a [`TextShaper`](crate::TextShaper): a text, the runs it is set in and the
/// width its lines may take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextRequest<'a> {
    /// The text after white space processing: a line break in it always ends a line.
    pub text: &'a str,
    /// The runs the text is set in; they cover it end to end, in its order.
    pub runs: &'a [TextRun<'a>],
    /// Where a line breaks under a constraint no ordinary place to break fits.
    pub overflow_wrap: OverflowWrap,
    pub width: WidthConstraint,
}
