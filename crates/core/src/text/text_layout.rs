use crate::geometry::rect::Rect;
use crate::text::caret_lines::CaretLines;
use crate::text::inline_fragment::InlineFragment;
use crate::text::line_box::LineBox;
use crate::text::run_source::RunSource;
use crate::text::shaped_text::ShapedText;

/// The lines of a paragraph as they were last laid out, relative to the box they are placed in.
#[derive(Debug, Default)]
pub(crate) struct TextLayout {
    pub(crate) shaped: ShapedText,
    /// The box of every shaped line.
    pub(crate) lines: Vec<LineBox>,
    /// Where every run of the request the lines were shaped from comes from.
    pub(crate) run_sources: Vec<RunSource>,
    /// The fragments of the inline elements of the paragraph, those of each element together
    /// and top to bottom.
    pub(crate) fragments: Vec<InlineFragment>,
    /// The text of a paragraph that may be selected, its white space processed; empty for
    /// another.
    pub(crate) text: String,
    /// The lines of a paragraph that may be selected as a caret moves through them, one for
    /// every shaped line; none for another.
    pub(crate) carets: CaretLines,
}

impl TextLayout {
    /// The area the line boxes and the fragments cover, relative to the box they are placed
    /// in; none without lines.
    pub(crate) fn bounds(&self) -> Option<Rect> {
        let (first, rest) = self.lines.split_first()?;
        let lines = rest.iter().fold(first.rect, |bounds, line| bounds.union(&line.rect));
        Some(
            self.fragments
                .iter()
                .fold(lines, |bounds, fragment| bounds.union(&fragment.rect)),
        )
    }

    /// Whether a line or a fragment is laid out.
    pub(crate) fn holds_lines(&self) -> bool {
        !self.lines.is_empty() || !self.fragments.is_empty()
    }

    /// Forgets the lines and keeps the buffers.
    pub(crate) fn clear(&mut self) {
        self.shaped.clear();
        self.run_sources.clear();
        self.lines.clear();
        self.fragments.clear();
        self.text.clear();
        self.carets.clear();
    }
}
