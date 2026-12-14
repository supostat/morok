use std::collections::HashMap;

use morok_core::{FontId, LineRuns, TextExtent, TextRequest, TextRun, WidthConstraint};
use morok_style::OverflowWrap;

/// Past this many answers the cache starts over: texts that are no longer shown must not
/// stay for good.
const MAXIMUM_ANSWERS: usize = 4096;

/// How a text is set, apart from the text itself: the width it is set in and its runs. A
/// shaper fills one key for every question, so asking allocates nothing; only a key the cache
/// keeps is copied.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MeasureKey {
    overflow_wrap: OverflowWrap,
    /// The kind of the width constraint and, for a definite one, its width.
    width: (u8, u32),
    runs: Vec<RunKey>,
}

/// A run of a text as the cache tells it from another: its bytes, the font it resolved to and
/// its spacing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct RunKey {
    text: (u32, u32),
    font: FontId,
    letter_spacing: u32,
    space_before: u32,
    space_after: u32,
}

impl Default for MeasureKey {
    /// A key of no text yet, filled before it is asked about.
    fn default() -> Self {
        Self {
            overflow_wrap: OverflowWrap::Normal,
            width: (0, 0),
            runs: Vec::new(),
        }
    }
}

impl MeasureKey {
    /// Makes the key that of the request, its runs set in `fonts`, one for every run.
    pub(crate) fn fill(&mut self, request: &TextRequest<'_>, fonts: impl IntoIterator<Item = FontId>) {
        self.overflow_wrap = request.overflow_wrap;
        self.width = match request.width {
            WidthConstraint::MinContent => (0, 0),
            WidthConstraint::MaxContent => (1, 0),
            WidthConstraint::Definite(width) => (2, width.to_bits()),
        };
        self.runs.clear();
        self.runs
            .extend(request.runs.iter().zip(fonts).map(|(run, font)| RunKey::new(run, font)));
    }
}

impl RunKey {
    fn new(run: &TextRun<'_>, font: FontId) -> Self {
        Self {
            text: (run.text.start, run.text.end),
            font,
            letter_spacing: run.letter_spacing.to_bits(),
            space_before: run.space_before.to_bits(),
            space_after: run.space_after.to_bits(),
        }
    }
}

/// What measuring a text answered: its extent and the runs of every line.
#[derive(Debug)]
struct Answer {
    extent: TextExtent,
    lines: Box<[LineRuns]>,
}

/// The measurements a shaper already made, by string, runs and width. Layout asks about the
/// same text several times in one frame and again in every frame that lays it out.
#[derive(Debug, Default)]
pub(crate) struct MeasureCache {
    answers: HashMap<MeasureKey, HashMap<Box<str>, Answer>>,
    answer_count: usize,
}

impl MeasureCache {
    /// The extent of the text set as the key has it, and the runs of its lines in place of what
    /// `lines` holds; none when the text was not measured so.
    pub(crate) fn get(&self, key: &MeasureKey, text: &str, lines: &mut Vec<LineRuns>) -> Option<TextExtent> {
        let answer = self.answers.get(key)?.get(text)?;
        lines.clear();
        lines.extend_from_slice(&answer.lines);
        Some(answer.extent)
    }

    pub(crate) fn insert(&mut self, key: &MeasureKey, text: &str, extent: TextExtent, lines: &[LineRuns]) {
        if self.answer_count == MAXIMUM_ANSWERS {
            self.answers.clear();
            self.answer_count = 0;
        }
        let answer = Answer {
            extent,
            lines: lines.into(),
        };
        let texts = match self.answers.get_mut(key) {
            Some(texts) => texts,
            None => self.answers.entry(key.clone()).or_default(),
        };
        if texts.insert(text.into(), answer).is_none() {
            self.answer_count += 1;
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.answer_count
    }
}
