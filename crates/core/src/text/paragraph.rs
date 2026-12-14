use morok_style::{TextAlign, Theme};

use crate::element_arena::ElementArena;
use crate::geometry::rect::Rect;
use crate::text::font_metrics::FontMetrics;
use crate::text::inline_box::InlineBox;
use crate::text::inline_fragment::InlineFragment;
use crate::text::line_box::LineBox;
use crate::text::line_metrics::LineMetrics;
use crate::text::line_runs::LineRuns;
use crate::text::open_box::OpenBox;
use crate::text::paragraph_builder::ParagraphBuilder;
use crate::text::paragraph_content::ParagraphContent;
use crate::text::run_buffer::RunBuffer;
use crate::text::run_lines::RunLines;
use crate::text::run_source::RunSource;
use crate::text::shaped_text::ShapedText;
use crate::text::text_layout_pass::aligned_offset;
use crate::text::text_run::TextRun;
use crate::text::text_shaper::TextShaper;

/// The paragraph of one block at a time, as layout measures it and lays its lines out. A plain
/// text is a paragraph of one run. The buffers keep their capacity from one paragraph to the
/// next.
#[derive(Debug, Default)]
pub(crate) struct Paragraph {
    /// The text of the paragraph, its white space processed.
    pub(crate) text: String,
    runs: RunBuffer,
    /// Where every run of the paragraph comes from.
    pub(crate) run_sources: Vec<RunSource>,
    /// The inline boxes of the paragraph in tree order.
    pub(crate) boxes: Vec<InlineBox>,
    /// The boxes open while the paragraph is collected, innermost last.
    pub(crate) open_boxes: Vec<OpenBox>,
    /// The runs of every line, as the shaper measured them last.
    pub(crate) line_runs: Vec<LineRuns>,
    run_lines: Vec<RunLines>,
    /// The line box of the font and line height of the block, which every line reaches.
    pub(crate) strut: LineMetrics,
    /// The metrics of the font of the block.
    pub(crate) strut_font: FontMetrics,
    /// Whether the text of one of its `Text`s may be selected.
    pub(crate) is_selectable: bool,
}

impl Paragraph {
    /// Collects the paragraph of the content and lends its runs out, to be handed back with
    /// [`Self::give_back`]. Percentages of the margins, borders and paddings of its inline
    /// boxes resolve against `percentage_basis`, the width of the block.
    pub(crate) fn collect<'a>(
        &mut self,
        content: ParagraphContent,
        elements: &ElementArena,
        theme: &'a Theme,
        text_shaper: &mut dyn TextShaper,
        scale: f32,
        percentage_basis: f32,
    ) -> Vec<TextRun<'a>> {
        let mut runs = self.runs.lend();
        ParagraphBuilder {
            paragraph: self,
            runs: &mut runs,
            elements,
            theme,
            text_shaper,
            scale,
            percentage_basis,
            pending_room: 0.0,
            follows_collapsible_space: true,
            ends_with_collapsible_space: false,
        }
        .collect(content);
        runs
    }

    pub(crate) fn give_back(&mut self, runs: Vec<TextRun<'_>>) {
        self.runs.take_back(runs);
    }

    /// How far a line reaches above and below its baseline, as CSS 2.1 §10.8 has it: the strut
    /// and every box with a run on the line stand on the baseline, each reaching its own line
    /// box, and the line box runs from the highest top to the lowest bottom.
    fn line_extent(&self, line: LineRuns) -> (f32, f32) {
        let reach = |metrics: &LineMetrics| (metrics.baseline, metrics.line_height - metrics.baseline);
        let (mut above, mut below) = reach(&self.strut);
        for inline_box in self
            .boxes
            .iter()
            .filter(|inline_box| inline_box.meets(line.first, line.last))
        {
            let (box_above, box_below) = reach(&inline_box.line);
            above = above.max(box_above);
            below = below.max(box_below);
        }
        (above, below)
    }

    /// The height of the lines the shaper measured last, stacked.
    pub(crate) fn height(&self) -> f32 {
        self.line_runs
            .iter()
            .map(|line| {
                let (above, below) = self.line_extent(*line);
                above + below
            })
            .sum()
    }

    /// Stacks the shaped lines in the content box, each as high as it reaches and placed
    /// sideways by `text-align`.
    pub(crate) fn place_lines(
        &self,
        shaped: &ShapedText,
        content_box: Rect,
        text_align: TextAlign,
        lines: &mut Vec<LineBox>,
    ) {
        lines.clear();
        let mut top = content_box.y;
        for (shaped_line, line_runs) in shaped.lines.iter().zip(&self.line_runs) {
            let (above, below) = self.line_extent(*line_runs);
            let left = content_box.x + aligned_offset(text_align, content_box.width, shaped_line.width);
            lines.push(LineBox {
                rect: Rect::new(left, top, shaped_line.width, above + below),
                baseline: top + above,
            });
            top += above + below;
        }
    }

    /// Replaces the fragments with those of every inline box: one on every line its glyphs are
    /// on. Sideways a fragment runs from its first glyph to the end of its last, and takes the
    /// room inside the box where a run begins or ends on the line; the left border and padding
    /// of the box only on its first fragment, the right ones only on its last. Upright it covers
    /// the content area of the font of the box with its vertical border and padding.
    pub(crate) fn place_fragments(
        &mut self,
        runs: &[TextRun<'_>],
        shaped: &ShapedText,
        lines: &[LineBox],
        fragments: &mut Vec<InlineFragment>,
    ) {
        fragments.clear();
        self.run_lines.clear();
        self.run_lines.resize(runs.len(), RunLines::NONE);
        for (line_number, shaped_line) in shaped.lines.iter().enumerate() {
            for run in shaped.runs_of(shaped_line) {
                self.run_lines[run.source as usize].include(line_number);
            }
        }
        for inline_box in self.boxes.iter().filter(|inline_box| inline_box.holds_characters()) {
            for (line_number, (shaped_line, line_box)) in shaped.lines.iter().zip(lines).enumerate() {
                let mut left = f32::INFINITY;
                let mut right = f32::NEG_INFINITY;
                let mut first_run = u32::MAX;
                let mut last_run = 0;
                for run in shaped.runs_of(shaped_line) {
                    if !inline_box.holds_run(run.source) {
                        continue;
                    }
                    let Some(glyph) = shaped.glyphs_of(run).first() else {
                        continue;
                    };
                    left = left.min(glyph.x);
                    right = right.max(glyph.x + run.advance);
                    first_run = first_run.min(run.source);
                    last_run = last_run.max(run.source);
                }
                if first_run == u32::MAX {
                    continue;
                }
                right = right.min(shaped_line.width).max(left);
                if self.run_lines[first_run as usize].first == line_number {
                    left -= if first_run == inline_box.runs.start {
                        inline_box.left_inset
                    } else {
                        runs[first_run as usize].space_before
                    };
                }
                if self.run_lines[last_run as usize].last == line_number {
                    right += if last_run + 1 == inline_box.runs.end {
                        inline_box.right_inset
                    } else {
                        runs[last_run as usize].space_after
                    };
                }
                let top = line_box.baseline - inline_box.line.ascent - inline_box.top_edge;
                let height = inline_box.line.content_height + inline_box.top_edge + inline_box.bottom_edge;
                fragments.push(InlineFragment {
                    element: inline_box.element,
                    rect: Rect::new(line_box.rect.x + left, top, right - left, height),
                });
            }
        }
    }
}
