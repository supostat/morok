use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::LazyLock;

use morok_core::{LineRuns, TextExtent, TextRequest, TextRun, WidthConstraint};
use morok_style::OverflowWrap;
use objc2_core_foundation::{
    CFAttributedString, CFDictionary, CFIndex, CFMutableAttributedString, CFNumber, CFRange, CFRetained, CFString,
    CFStringTokenizer, CFType, CGFloat, kCFStringTokenizerUnitLineBreak,
};
use objc2_core_text::{
    CTFont, CTLine, CTRunDelegate, CTRunDelegateCallbacks, CTTypesetter, kCTFontAttributeName, kCTKernAttributeName,
    kCTLigatureAttributeName, kCTRunDelegateAttributeName, kCTRunDelegateCurrentVersion,
};
use unicode_segmentation::UnicodeSegmentation;

/// A line as wide as its constraint must fit it; widths come out of sums of floats.
const FIT_TOLERANCE: f64 = 0.01;
/// Wider than any line: a constraint that breaks lines only where the text does.
const UNBOUNDED_WIDTH: f64 = 1.0e9;
const ELLIPSIS: &str = "\u{2026}";
/// The character that holds the room at an edge of a run in the set text.
const PLACEHOLDER: char = '\u{FFFC}';
/// The attribute that tells the glyphs of an ellipsis from those of the text it cuts.
const ELLIPSIS_MARK: &str = "MorokEllipsis";

/// A placeholder is as wide as the room it holds, which its delegate carries as the bits of
/// its width in place of a pointer, and reaches neither above nor below the baseline.
static PLACEHOLDER_CALLBACKS: LazyLock<CTRunDelegateCallbacks> = LazyLock::new(|| CTRunDelegateCallbacks {
    version: CFIndex::try_from(kCTRunDelegateCurrentVersion).expect("the version of run delegates is a small number"),
    dealloc: None,
    getAscent: None,
    getDescent: None,
    getWidth: Some(placeholder_width),
});

unsafe extern "C-unwind" fn placeholder_width(width_bits: NonNull<c_void>) -> CGFloat {
    CGFloat::from(f32::from_bits(width_bits.as_ptr() as usize as u32))
}

/// The UTF-16 code units of a text a scratch has room for from the start: more than a row of a
/// table or a list shows, so that a collection scrolled through rows it never showed sets their
/// texts without growing it.
const CODE_UNITS_ROOM: usize = 256;
/// The runs of a text a scratch has room for from the start.
const RUNS_ROOM: usize = 16;
/// The code units of the set text of such a text: a placeholder before and after every run.
const SET_CODE_UNITS_ROOM: usize = CODE_UNITS_ROOM + 2 * RUNS_ROOM;
/// A UTF-16 code unit holds a character of at most three UTF-8 bytes; a character of four
/// takes two units.
const UTF8_BYTES_PER_CODE_UNIT: usize = 3;

/// What a text is typeset with from one text to the next, kept for its capacity: a shaper that
/// sets one text after another allocates nothing for them while they fit the room it starts
/// with, and grows once for a longer one.
///
/// Core Text sets the text with a placeholder for the room before and after a run, so the set
/// text holds more code units than the request text. Offsets into the set text are its UTF-16
/// offsets; the request text is mapped onto it.
#[derive(Debug)]
pub(crate) struct TypesetScratch {
    set_text: String,
    code_units: Vec<u16>,
    /// For every UTF-16 offset of the request text, its end included, the offset of the set
    /// text a line breaking there ends at: behind the placeholder after the run that ends
    /// there, before the placeholder before the run that starts there.
    break_positions: Vec<CFIndex>,
    /// The offsets of the placeholders, in rising order.
    placeholders: Vec<CFIndex>,
    /// Where every run starts in the set text, its placeholder before it included.
    run_starts: Vec<CFIndex>,
    /// The characters of every run in the set text, its placeholders left out.
    run_characters: Vec<CFRange>,
    /// The offsets, in the set text, a line may end at, in rising order; the end of the text
    /// is the last.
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
    ellipsis_mark: CFRetained<CFString>,
    ellipsis_attributes: CFRetained<CFDictionary<CFString, CFType>>,
    styled_text: CFRetained<CFMutableAttributedString>,
    typesetter: CFRetained<CTTypesetter>,
}

impl<'a> TypesetText<'a> {
    /// Sets every run in its font, one for every run in `fonts`. CSS letter spacing follows
    /// every character and takes ligatures apart; without it the font keeps its own kerning and
    /// ligatures. A text set at its max-content width breaks only where it holds a line break,
    /// which Core Text finds by itself, so the places a line may break are looked for under the
    /// other constraints alone.
    ///
    /// # Panics
    ///
    /// When the runs do not cover the text end to end.
    pub(crate) fn new(
        request: &TextRequest<'_>,
        fonts: &[CFRetained<CTFont>],
        scratch: &'a mut TypesetScratch,
    ) -> Self {
        let TextRequest {
            text,
            runs,
            overflow_wrap,
            width,
        } = *request;
        scratch.lay_out_runs(text, runs);
        let styled_text =
            CFMutableAttributedString::new(None, 0).expect("Core Foundation creates an attributed string");
        let set_string = CFString::from_str(&scratch.set_text);
        let whole = CFRange { location: 0, length: 0 };
        // SAFETY: the range is empty and lies at the start of the empty string.
        unsafe { CFMutableAttributedString::replace_string(Some(&styled_text), whole, Some(&set_string)) };
        CFMutableAttributedString::begin_editing(Some(&styled_text));
        for ((run, font), characters) in runs.iter().zip(fonts).zip(&scratch.run_characters) {
            if characters.length > 0 {
                set_attributes(
                    &styled_text,
                    *characters,
                    &text_attributes(font, run.letter_spacing, None),
                );
            }
            if run.space_before != 0.0 {
                let before = CFRange {
                    location: characters.location - 1,
                    length: 1,
                };
                set_attributes(&styled_text, before, &placeholder_attributes(font, run.space_before));
            }
            if run.space_after != 0.0 {
                let after = CFRange {
                    location: characters.location + characters.length,
                    length: 1,
                };
                set_attributes(&styled_text, after, &placeholder_attributes(font, run.space_after));
            }
        }
        let ellipsis_mark = CFString::from_static_str(ELLIPSIS_MARK);
        let ellipsis_attributes = text_attributes(&fonts[0], runs[0].letter_spacing, Some(&ellipsis_mark));
        CFMutableAttributedString::end_editing(Some(&styled_text));
        // SAFETY: the attributed string is valid.
        let typesetter = unsafe { CTTypesetter::with_attributed_string(&styled_text) };
        scratch.break_opportunities.clear();
        scratch.character_ends.clear();
        if width != WidthConstraint::MaxContent {
            find_break_opportunities(&CFString::from_str(text), &mut scratch.break_opportunities);
            if overflow_wrap == OverflowWrap::Anywhere {
                find_character_ends(text, &scratch.break_opportunities, &mut scratch.character_ends);
            }
            for offset in scratch
                .break_opportunities
                .iter_mut()
                .chain(&mut scratch.character_ends)
            {
                *offset = scratch.break_positions[*offset as usize];
            }
        }
        Self {
            width,
            overflow_wrap,
            scratch,
            ellipsis_mark,
            ellipsis_attributes,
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
    /// the text at its min-content width. Replaces what `lines` holds with the runs of every
    /// stretch.
    pub(crate) fn unbreakable_extent(&self, lines: &mut Vec<LineRuns>) -> TextExtent {
        // SAFETY: the attributed string is valid.
        let line = unsafe { CTLine::with_attributed_string(&self.styled_text) };
        // SAFETY: the offsets lie inside the string of the line.
        let offset = |index: CFIndex| unsafe { line.offset_for_string_index(index, ptr::null_mut()) };
        let mut extent = TextExtent::default();
        lines.clear();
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
            lines.push(self.runs_of(string_index(start), stretch_end));
            start = end;
        }
        extent
    }

    /// The runs a line holds: those of the set text from `start` to `end`.
    pub(crate) fn runs_of(&self, start: CFIndex, end: CFIndex) -> LineRuns {
        LineRuns {
            first: self.source_at(start),
            last: self.source_at(end - 1),
        }
    }

    /// The runs a line Core Text set holds.
    pub(crate) fn runs_of_line(&self, line: &CTLine) -> LineRuns {
        // SAFETY: the line is valid.
        let range = unsafe { line.string_range() };
        self.runs_of(range.location, range.location + range.length)
    }

    /// The number of the run the code unit at an offset of the set text belongs to; a
    /// placeholder belongs to the run whose edge it holds.
    pub(crate) fn source_at(&self, offset: CFIndex) -> u32 {
        let following = self.scratch.run_starts.partition_point(|start| *start <= offset);
        u32::try_from(following.saturating_sub(1)).expect("a text has fewer than 2^32 runs")
    }

    /// The offset of the request text a set offset that is no placeholder stands for.
    pub(crate) fn request_offset(&self, offset: CFIndex) -> usize {
        let placeholders_before = self
            .scratch
            .placeholders
            .partition_point(|placeholder| *placeholder < offset);
        offset as usize - placeholders_before
    }

    /// The offset of the set text the character at a UTF-16 offset of the request text stands at.
    pub(crate) fn set_offset(&self, request_offset: usize) -> CFIndex {
        let mut offset = self.scratch.break_positions[request_offset];
        while self.scratch.placeholders.binary_search(&offset).is_ok() {
            offset += 1;
        }
        offset
    }

    /// Whether a run of a line holds the ellipsis that cuts it, by the attributes of the run.
    pub(crate) fn is_ellipsis(&self, attributes: &CFDictionary<CFString, CFType>) -> bool {
        attributes.contains_key(&self.ellipsis_mark)
    }

    /// The line an ellipsis is set in, in the font and spacing of the first run.
    pub(crate) fn ellipsis_line(&self) -> CFRetained<CTLine> {
        let ellipsis = styled(&CFString::from_str(ELLIPSIS), &self.ellipsis_attributes);
        // SAFETY: the attributed string is valid.
        unsafe { CTLine::with_attributed_string(&ellipsis) }
    }

    /// Where a line from `start` ends when Core Text suggests a place that is no break
    /// opportunity: at the last opportunity before the place, or, when there is none, at the
    /// next opportunity, or behind the last character that fits when that one does not fit and
    /// the text may break anywhere.
    fn line_end_near(&self, start: CFIndex, suggested: CFIndex) -> CFIndex {
        let opportunities = &self.scratch.break_opportunities;
        let past_start = count_up_to(opportunities, start);
        let fitting = count_up_to(opportunities, suggested);
        if fitting > past_start {
            return opportunities[fitting - 1];
        }
        let opportunity = opportunities[past_start];
        if self.overflow_wrap == OverflowWrap::Normal {
            return opportunity;
        }
        let character_ends = &self.scratch.character_ends;
        let first = count_up_to(character_ends, start);
        let last_that_fits = count_up_to(character_ends, suggested).saturating_sub(1);
        character_ends[last_that_fits.max(first)]
    }
}

impl Default for TypesetScratch {
    fn default() -> Self {
        Self {
            set_text: String::with_capacity(UTF8_BYTES_PER_CODE_UNIT * SET_CODE_UNITS_ROOM),
            code_units: Vec::with_capacity(SET_CODE_UNITS_ROOM),
            break_positions: Vec::with_capacity(CODE_UNITS_ROOM + 1),
            placeholders: Vec::with_capacity(2 * RUNS_ROOM),
            run_starts: Vec::with_capacity(RUNS_ROOM),
            run_characters: Vec::with_capacity(RUNS_ROOM),
            break_opportunities: Vec::with_capacity(CODE_UNITS_ROOM + 1),
            character_ends: Vec::with_capacity(CODE_UNITS_ROOM + 1),
        }
    }
}

impl TypesetScratch {
    /// Lays the runs out in the set text: every run's characters, a placeholder before them
    /// when the run leaves room before its first character and one after them when it leaves
    /// room after its last.
    fn lay_out_runs(&mut self, text: &str, runs: &[TextRun<'_>]) {
        self.set_text.clear();
        self.code_units.clear();
        self.break_positions.clear();
        self.placeholders.clear();
        self.run_starts.clear();
        self.run_characters.clear();
        let mut covered = 0;
        for run in runs {
            assert_eq!(
                run.text.start as usize, covered,
                "the runs of a text cover it end to end"
            );
            covered = run.text.end as usize;
            self.run_starts.push(string_index(self.code_units.len()));
            if run.space_before != 0.0 {
                self.mark_break_position();
                self.push_placeholder();
            }
            let characters_start = self.code_units.len();
            for character in text[run.text.as_range()].chars() {
                self.set_text.push(character);
                let mut units = [0; 2];
                for unit in character.encode_utf16(&mut units) {
                    self.mark_break_position();
                    self.code_units.push(*unit);
                }
            }
            self.run_characters.push(CFRange {
                location: string_index(characters_start),
                length: string_index(self.code_units.len() - characters_start),
            });
            if run.space_after != 0.0 {
                self.push_placeholder();
            }
        }
        assert_eq!(covered, text.len(), "the runs of a text cover it end to end");
        self.mark_break_position();
    }

    fn push_placeholder(&mut self) {
        self.placeholders.push(string_index(self.code_units.len()));
        self.set_text.push(PLACEHOLDER);
        self.code_units.push(PLACEHOLDER as u16);
    }

    /// Notes where a line breaking at the next offset of the request text ends, unless it is
    /// noted: before the placeholder of the run that starts there, behind that of the run that
    /// ends there.
    fn mark_break_position(&mut self) {
        let request_offset = self.code_units.len() - self.placeholders.len();
        if self.break_positions.len() == request_offset {
            self.break_positions.push(string_index(self.code_units.len()));
        }
    }
}

/// The attributes of characters set in a font and a letter spacing, marked when `mark` names
/// a key.
fn text_attributes(
    font: &CTFont,
    letter_spacing: f32,
    mark: Option<&CFString>,
) -> CFRetained<CFDictionary<CFString, CFType>> {
    // SAFETY: the keys are constants of Core Text.
    let (font_key, kern_key, ligature_key) =
        unsafe { (kCTFontAttributeName, kCTKernAttributeName, kCTLigatureAttributeName) };
    let spacing = CFNumber::new_f64(f64::from(letter_spacing));
    let no_ligatures = CFNumber::new_i32(0);
    let marked = CFNumber::new_i32(1);
    let mut keys = [font_key; 4];
    let mut values: [&CFType; 4] = [font.as_ref(); 4];
    let mut count = 1;
    if letter_spacing != 0.0 {
        keys[1..3].copy_from_slice(&[kern_key, ligature_key]);
        values[1..3].copy_from_slice(&[spacing.as_ref(), no_ligatures.as_ref()]);
        count = 3;
    }
    if let Some(mark) = mark {
        keys[count] = mark;
        values[count] = marked.as_ref();
        count += 1;
    }
    CFDictionary::from_slices(&keys[..count], &values[..count])
}

/// The attributes of a placeholder as wide as `width`, in the font of its run.
fn placeholder_attributes(font: &CTFont, width: f32) -> CFRetained<CFDictionary<CFString, CFType>> {
    // SAFETY: the callbacks live as long as the program; a width that is not zero has bits that
    // are not zero, so the reference constant is no null pointer.
    let delegate = unsafe {
        CTRunDelegate::new(
            NonNull::from(&*PLACEHOLDER_CALLBACKS),
            width.to_bits() as usize as *mut c_void,
        )
    }
    .expect("Core Text creates a run delegate");
    // SAFETY: the keys are constants of Core Text.
    let (font_key, delegate_key) = unsafe { (kCTFontAttributeName, kCTRunDelegateAttributeName) };
    CFDictionary::from_slices(&[font_key, delegate_key], &[font.as_ref(), delegate.as_ref()])
}

fn set_attributes(
    styled_text: &CFMutableAttributedString,
    range: CFRange,
    attributes: &CFDictionary<CFString, CFType>,
) {
    // SAFETY: the range lies inside the string and the attributes are string attributes of
    // Core Text.
    unsafe {
        CFMutableAttributedString::set_attributes(Some(styled_text), range, Some(attributes.as_opaque()), true);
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
