use std::ptr;

use morok_core::{TextExtent, TextRequest, WidthConstraint};
use morok_style::OverflowWrap;
use objc2_core_foundation::{
    CFAttributedString, CFDictionary, CFIndex, CFNumber, CFRange, CFRetained, CFString, CFStringTokenizer, CFType,
    kCFStringTokenizerUnitLineBreak,
};
use objc2_core_text::{
    CTFont, CTLine, CTTypesetter, kCTFontAttributeName, kCTKernAttributeName, kCTLigatureAttributeName,
};
use unicode_segmentation::UnicodeSegmentation;

/// A line as wide as its constraint must fit it; widths come out of sums of floats.
const FIT_TOLERANCE: f64 = 0.01;
/// Wider than any line: a constraint that breaks lines only where the text does.
const UNBOUNDED_WIDTH: f64 = 1.0e9;
const ELLIPSIS: &str = "\u{2026}";

/// What a text is typeset with from one text to the next, kept for its capacity: a shaper that
/// sets one text after another allocates nothing for them.
#[derive(Debug, Default)]
pub(crate) struct TypesetScratch {
    code_units: Vec<u16>,
    /// The offsets, in UTF-16 code units, a line may end at, in rising order; the end of the
    /// text is the last.
    break_opportunities: Vec<CFIndex>,
    /// The offsets a line of a text that breaks anywhere may end at: the break opportunities and
    /// the end of every character no white space follows.
    character_ends: Vec<CFIndex>,
}

/// A text ready to be broken into lines under a width constraint: its attributed string, the
/// typesetter of Core Text over it, and the places a line may break.
pub(crate) struct TypesetText<'a> {
    width: WidthConstraint,
    overflow_wrap: OverflowWrap,
    scratch: &'a mut TypesetScratch,
    attributes: CFRetained<CFDictionary<CFString, CFType>>,
    styled_text: CFRetained<CFAttributedString>,
    typesetter: CFRetained<CTTypesetter>,
}

impl<'a> TypesetText<'a> {
    /// CSS letter spacing follows every character and takes ligatures apart; without it the
    /// font keeps its own kerning and ligatures. A text set at its max-content width breaks
    /// only where it holds a line break, which Core Text finds by itself, so the places a line
    /// may break are looked for under the other constraints alone.
    pub(crate) fn new(request: &TextRequest<'_>, font: &CTFont, scratch: &'a mut TypesetScratch) -> Self {
        let TextRequest {
            text,
            letter_spacing,
            overflow_wrap,
            width,
            ..
        } = *request;
        // SAFETY: the keys are constants of Core Text.
        let (font_key, kern_key, ligature_key) =
            unsafe { (kCTFontAttributeName, kCTKernAttributeName, kCTLigatureAttributeName) };
        let spacing = CFNumber::new_f64(f64::from(letter_spacing));
        let no_ligatures = CFNumber::new_i32(0);
        let (font, spacing, no_ligatures): (&CFType, &CFType, &CFType) =
            (font.as_ref(), spacing.as_ref(), no_ligatures.as_ref());
        let (keys, values): (&[&CFString], &[&CFType]) = if letter_spacing == 0.0 {
            (&[font_key], &[font])
        } else {
            (&[font_key, kern_key, ligature_key], &[font, spacing, no_ligatures])
        };
        let attributes = CFDictionary::<CFString, CFType>::from_slices(keys, values);
        let string = CFString::from_str(text);
        let styled_text = styled(&string, &attributes);
        // SAFETY: the attributed string is valid.
        let typesetter = unsafe { CTTypesetter::with_attributed_string(&styled_text) };
        scratch.code_units.clear();
        scratch.code_units.extend(text.encode_utf16());
        scratch.break_opportunities.clear();
        scratch.character_ends.clear();
        if width != WidthConstraint::MaxContent {
            find_break_opportunities(&string, &mut scratch.break_opportunities);
            if overflow_wrap == OverflowWrap::Anywhere {
                find_character_ends(text, &scratch.break_opportunities, &mut scratch.character_ends);
            }
        }
        Self {
            width,
            overflow_wrap,
            scratch,
            attributes,
            styled_text,
            typesetter,
        }
    }

    /// Calls `each` with every line of the text, top to bottom. Lines break where the text
    /// has a line break and, under a definite width, where a line is full; a word wider than
    /// the constraint breaks between its characters when the text may break anywhere, and
    /// otherwise stays whole and overflows, as CSS has it.
    ///
    /// # Panics
    ///
    /// Under the min-content constraint: its lines are measured, never set.
    pub(crate) fn for_each_line(&self, mut each: impl FnMut(&CTLine)) {
        let breaks_where_the_text_does = self.width == WidthConstraint::MaxContent;
        let width = match self.width {
            WidthConstraint::Definite(width) => f64::from(width) + FIT_TOLERANCE,
            WidthConstraint::MaxContent => UNBOUNDED_WIDTH,
            WidthConstraint::MinContent => panic!("the lines of a text are not set at its min-content width"),
        };
        let length = string_index(self.scratch.code_units.len());
        let mut start = 0;
        while start < length {
            // SAFETY: `start` lies inside the string of the typesetter.
            let suggested = start + unsafe { self.typesetter.suggest_line_break(start, width) };
            let end =
                if breaks_where_the_text_does || self.scratch.break_opportunities.binary_search(&suggested).is_ok() {
                    suggested
                } else {
                    self.line_end_near(start, suggested)
                };
            // SAFETY: the range lies inside the string of the typesetter.
            let line = unsafe {
                self.typesetter.line(CFRange {
                    location: start,
                    length: end - start,
                })
            };
            each(&line);
            start = end;
        }
    }

    /// The widest stretch of the text no line break may split, and the number of stretches:
    /// the text at its min-content width.
    pub(crate) fn unbreakable_extent(&self) -> TextExtent {
        // SAFETY: the attributed string is valid.
        let line = unsafe { CTLine::with_attributed_string(&self.styled_text) };
        // SAFETY: the offsets lie inside the string of the line.
        let offset = |index: CFIndex| unsafe { line.offset_for_string_index(index, ptr::null_mut()) };
        let mut extent = TextExtent::default();
        let mut start = 0;
        let stretch_ends = match self.overflow_wrap {
            OverflowWrap::Normal => &self.scratch.break_opportunities,
            OverflowWrap::Anywhere => &self.scratch.character_ends,
        };
        for &stretch_end in stretch_ends {
            let end = stretch_end as usize;
            let visible_end = self.scratch.code_units[start..end]
                .iter()
                .rposition(|unit| !is_white_space(*unit))
                .map_or(start, |last| start + last + 1);
            let advance = offset(string_index(visible_end)) - offset(string_index(start));
            extent.width = extent.width.max(advance.abs() as f32);
            extent.line_count += 1;
            start = end;
        }
        extent
    }

    /// The line an ellipsis is set in, in the font and spacing of the text.
    pub(crate) fn ellipsis_line(&self) -> CFRetained<CTLine> {
        let ellipsis = styled(&CFString::from_str(ELLIPSIS), &self.attributes);
        // SAFETY: the attributed string is valid.
        unsafe { CTLine::with_attributed_string(&ellipsis) }
    }

    /// Where a line from `start` ends when Core Text suggests a place that is no break
    /// opportunity: at the next opportunity, or, when that one does not fit and the text may
    /// break anywhere, behind the last character that does.
    fn line_end_near(&self, start: CFIndex, suggested: CFIndex) -> CFIndex {
        let opportunities = &self.scratch.break_opportunities;
        let opportunity = opportunities[count_up_to(opportunities, start)];
        if self.overflow_wrap == OverflowWrap::Normal || opportunity <= suggested {
            return opportunity;
        }
        let character_ends = &self.scratch.character_ends;
        let first = count_up_to(character_ends, start);
        let last_that_fits = count_up_to(character_ends, suggested).saturating_sub(1);
        character_ends[last_that_fits.max(first)]
    }
}

/// How many of the rising offsets are not past `limit`.
fn count_up_to(offsets: &[CFIndex], limit: CFIndex) -> usize {
    offsets.partition_point(|offset| *offset <= limit)
}

fn styled(string: &CFString, attributes: &CFDictionary<CFString, CFType>) -> CFRetained<CFAttributedString> {
    // SAFETY: the attributes are string attributes of Core Text.
    unsafe { CFAttributedString::new(None, Some(string), Some(attributes.as_opaque())) }
        .expect("Core Foundation creates an attributed string")
}

/// Adds the places Unicode line breaking lets a line end.
fn find_break_opportunities(string: &CFString, opportunities: &mut Vec<CFIndex>) {
    let whole = CFRange {
        location: 0,
        length: string.length(),
    };
    // SAFETY: the range is that of the string.
    let tokenizer = unsafe { CFStringTokenizer::new(None, Some(string), whole, kCFStringTokenizerUnitLineBreak, None) }
        .expect("Core Foundation creates a tokenizer");
    while !tokenizer.advance_to_next_token().is_empty() {
        let token = tokenizer.current_token_range();
        opportunities.push(token.location + token.length);
    }
    if opportunities.last() != Some(&whole.length) {
        opportunities.push(whole.length);
    }
}

/// Adds the places a line may end when the text may break anywhere. White space stays on the
/// line of the character before it, so no line starts with the space that parted two words.
fn find_character_ends(text: &str, opportunities: &[CFIndex], ends: &mut Vec<CFIndex>) {
    let mut end = 0;
    let mut characters = text.graphemes(true).peekable();
    while let Some(character) = characters.next() {
        end += string_index(character.encode_utf16().count());
        let white_space_follows = characters
            .peek()
            .is_some_and(|next| next.starts_with([' ', '\t', '\n', '\r']));
        if !white_space_follows || opportunities.binary_search(&end).is_ok() {
            ends.push(end);
        }
    }
}

/// An offset into a text as Core Foundation counts it.
fn string_index(offset: usize) -> CFIndex {
    CFIndex::try_from(offset).expect("a text is shorter than the largest index of Core Foundation")
}

fn is_white_space(code_unit: u16) -> bool {
    char::from_u32(u32::from(code_unit)).is_some_and(char::is_whitespace)
}
