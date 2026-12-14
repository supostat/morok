use std::ops::Range;

use crate::selection::selected_run::SelectedRun;
use crate::text::caret_line::CaretLine;
use crate::text::caret_stop::CaretStop;
use crate::text::paragraph_builder::is_collapsible;
use crate::text::text_layout::TextLayout;

/// A line of a paragraph as the highlight of a selection covers it: where its carets stand and
/// where its glyphs end. Places are bytes of the text of the paragraph; positions run along the
/// line from its start.
pub(crate) struct SelectedLine<'a> {
    stops: &'a [CaretStop],
    /// The bytes the line holds.
    text: Range<usize>,
    /// The place after the last glyph of the line, before the white space it ends with.
    glyphs_end: usize,
}

impl<'a> SelectedLine<'a> {
    pub(crate) fn of(text_layout: &'a TextLayout, caret_line: &CaretLine) -> Self {
        let text = caret_line.text.as_range();
        let glyphs = text_layout.text[text.clone()].trim_end_matches(is_collapsible);
        Self {
            stops: text_layout.carets.stops_of(caret_line),
            glyphs_end: text.start + glyphs.len(),
            text,
        }
    }

    /// From where the highlight of the selected characters of a text begins on the line to
    /// where it ends; none when it covers nothing there. `characters` are those of the text,
    /// `ink` the extent of their glyphs on the line. Inside the characters the highlight runs
    /// from caret to caret; at their edges it ends with their glyphs, so the room of the inline
    /// boxes around them stays out. `line_break` is the width of the line break after the
    /// characters when they end the line: a selection that runs on past their last glyph covers
    /// it, as browsers show a selected line break.
    pub(crate) fn extent(
        &self,
        selected: &SelectedRun,
        characters: Range<usize>,
        ink: (f32, f32),
        line_break: Option<f32>,
    ) -> Option<(f32, f32)> {
        let (ink_left, ink_right) = ink;
        let shown_start = characters.start.max(self.text.start);
        let shown_end = characters.end.min(match line_break {
            Some(_) => self.glyphs_end,
            None => self.text.end,
        });
        let start = selected.characters.start.max(shown_start);
        let end = selected.characters.end.min(shown_end);
        let glyphs = (start < end).then(|| {
            let left = if start == shown_start {
                ink_left
            } else {
                self.x_of(start)
            };
            let right = if end == shown_end { ink_right } else { self.x_of(end) };
            (left, right)
        });
        let selects_line_break = selected.characters.start <= self.glyphs_end
            && (selected.characters.end > self.glyphs_end || selected.runs_on);
        match (glyphs, line_break.filter(|_| selects_line_break)) {
            (Some((left, right)), Some(width)) => Some((left, right + width)),
            (Some(glyphs), None) => Some(glyphs).filter(|(left, right)| right > left),
            (None, Some(width)) => Some((ink_right, ink_right + width)),
            (None, None) => None,
        }
    }

    /// Where the caret before the character at `offset` stands.
    fn x_of(&self, offset: usize) -> f32 {
        self.stops
            .iter()
            .take_while(|stop| stop.offset as usize <= offset)
            .last()
            .map_or(0.0, |stop| stop.x)
    }
}
