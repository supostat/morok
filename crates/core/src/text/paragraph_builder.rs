use std::mem;

use morok_style::{Display, Theme, UserSelect};

use crate::element_arena::ElementArena;
use crate::element_id::ElementId;
use crate::paint::item_range::ItemRange;
use crate::role::Role;
use crate::style::resolved_length_or_auto::ResolvedLengthOrAuto;
use crate::text::font_metrics::FontMetrics;
use crate::text::font_request::FontRequest;
use crate::text::inline_box::InlineBox;
use crate::text::line_metrics::LineMetrics;
use crate::text::open_box::OpenBox;
use crate::text::paragraph::Paragraph;
use crate::text::paragraph_content::ParagraphContent;
use crate::text::run_source::RunSource;
use crate::text::text_run::TextRun;
use crate::text::text_shaper::TextShaper;

/// Collects a paragraph from its elements in tree order: the text of every `Text`, its white
/// space processed by its own `white-space` across the whole paragraph, a run for every text
/// with characters, and the inline boxes around the runs with their room.
pub(crate) struct ParagraphBuilder<'p, 'a> {
    pub(crate) paragraph: &'p mut Paragraph,
    pub(crate) runs: &'p mut Vec<TextRun<'a>>,
    pub(crate) elements: &'p ElementArena,
    pub(crate) theme: &'a Theme,
    pub(crate) text_shaper: &'p mut dyn TextShaper,
    /// Device pixels to a CSS pixel on the surface.
    pub(crate) scale: f32,
    /// The width percentages of margins, borders and paddings resolve against.
    pub(crate) percentage_basis: f32,
    /// The room of the boxes opened since the last run, which the next run takes before it.
    pub(crate) pending_room: f32,
    /// A collapsible space right after another is removed, even in the next run; so is one at
    /// the start of the paragraph.
    pub(crate) follows_collapsible_space: bool,
    /// A collapsible space at the end of the paragraph is removed.
    pub(crate) ends_with_collapsible_space: bool,
}

impl<'a> ParagraphBuilder<'_, 'a> {
    pub(crate) fn collect(mut self, content: ParagraphContent) {
        self.paragraph.text.clear();
        self.paragraph.boxes.clear();
        self.paragraph.open_boxes.clear();
        self.paragraph.run_sources.clear();
        self.paragraph.is_selectable = false;
        self.runs.clear();
        let block_style = &self.elements[content.block()].style.text;
        self.paragraph.strut_font = self.text_shaper.font_metrics(&block_style.font_request(self.theme));
        self.paragraph.strut = LineMetrics::of(block_style, &self.paragraph.strut_font, self.scale);
        match content {
            ParagraphContent::Text(text) => self.add_text(text, self.paragraph.strut_font),
            ParagraphContent::Children { block, first } => self.add_children(block, first),
        }
        self.trim_end();
    }

    /// The inline-level children from `first` on, up to the first block-level one, which begins
    /// the next block of an anonymous run; a paragraph root has none.
    fn add_children(&mut self, block: ElementId, first: usize) {
        let elements = self.elements;
        for child in &elements[block].children[first..] {
            match elements[*child].style.layout.display {
                Display::None => {}
                Display::Inline => self.add_inline(*child),
                Display::Block | Display::Flex | Display::Grid => break,
            }
        }
    }

    /// # Panics
    ///
    /// When an inline element holds a block-level child: CSS would split the element around
    /// the block, which the kit does not do.
    fn add_inline(&mut self, id: ElementId) {
        let elements = self.elements;
        let element = &elements[id];
        let font_metrics = self.open(id);
        if element.role == Role::Text {
            self.add_text(id, font_metrics);
        } else {
            for child in &element.children {
                let held = &elements[*child];
                match held.style.layout.display {
                    Display::None => {}
                    Display::Inline => self.add_inline(*child),
                    Display::Block | Display::Flex | Display::Grid => panic!(
                        "the inline element {id:?} holds the block-level {:?} {child:?}: an inline element holds \
                         texts and inline elements only",
                        held.role
                    ),
                }
            }
        }
        self.close();
    }

    /// Returns the metrics of the font of the element.
    fn open(&mut self, id: ElementId) -> FontMetrics {
        let style = &self.elements[id].style;
        let layout = &style.layout;
        let basis = self.percentage_basis;
        let border = layout.used_border_width();
        let padding = layout.padding.map(|padding| padding.against(basis));
        let margin = layout.margin.map(|margin| match margin {
            ResolvedLengthOrAuto::Length(length) => length.against(basis),
            ResolvedLengthOrAuto::Auto => 0.0,
        });
        let font_metrics = self.text_shaper.font_metrics(&style.text.font_request(self.theme));
        let left_edge = border.left + padding.left;
        let right_edge = border.right + padding.right;
        self.paragraph.boxes.push(InlineBox {
            element: id,
            runs: ItemRange::default(),
            left_room: margin.left + left_edge,
            left_edge,
            right_room: margin.right + right_edge,
            right_edge,
            left_inset: 0.0,
            right_inset: 0.0,
            line: LineMetrics::of(&style.text, &font_metrics, self.scale),
            top_edge: border.top + padding.top,
            bottom_edge: border.bottom + padding.bottom,
        });
        self.paragraph.open_boxes.push(OpenBox {
            index: self.paragraph.boxes.len() - 1,
            room_before: self.pending_room,
            awaits_run: true,
        });
        self.pending_room += margin.left + left_edge;
        font_metrics
    }

    /// A box without characters takes no room: the next run does not start behind it.
    fn close(&mut self) {
        let open = self
            .paragraph
            .open_boxes
            .pop()
            .expect("a box is closed after it opened");
        let inline_box = &mut self.paragraph.boxes[open.index];
        let run_count = run_number(self.runs.len());
        if open.awaits_run {
            self.pending_room = open.room_before;
            inline_box.runs = ItemRange {
                start: run_count,
                end: run_count,
            };
            return;
        }
        inline_box.runs.end = run_count;
        let last_run = self.runs.last_mut().expect("a box with characters holds a run");
        inline_box.right_inset = last_run.space_after + inline_box.right_edge;
        last_run.space_after += inline_box.right_room;
    }

    /// `font_metrics` are those of the font of the text.
    fn add_text(&mut self, id: ElementId, font_metrics: FontMetrics) {
        let elements = self.elements;
        let element = &elements[id];
        let style = &element.style.text;
        let font = style.font_request(self.theme);
        let source = RunSource {
            text: id,
            font_metrics,
            characters: ItemRange::default(),
            follows_collapsible_space: self.follows_collapsible_space,
        };
        if style.user_select == UserSelect::Text {
            self.paragraph.is_selectable = true;
        }
        let collapses = style.white_space.collapses();
        let mut has_run = false;
        for character in element.text.chars() {
            if collapses && is_collapsible(character) {
                if self.follows_collapsible_space {
                    continue;
                }
                self.push(' ', &mut has_run, font, style.letter_spacing, source);
                self.follows_collapsible_space = true;
                self.ends_with_collapsible_space = true;
            } else {
                self.push(character, &mut has_run, font, style.letter_spacing, source);
                self.follows_collapsible_space = false;
                self.ends_with_collapsible_space = false;
            }
        }
    }

    fn push(
        &mut self,
        character: char,
        has_run: &mut bool,
        font: FontRequest<'a>,
        letter_spacing: f32,
        source: RunSource,
    ) {
        if !*has_run {
            self.start_run(font, letter_spacing, source);
            *has_run = true;
        }
        self.paragraph.text.push(character);
        let end = text_offset(self.paragraph.text.len());
        self.runs.last_mut().expect("a run was started").text.end = end;
        self.paragraph
            .run_sources
            .last_mut()
            .expect("a run was started")
            .characters
            .end = end;
    }

    /// The new run takes the room of the boxes opened before it, and those boxes begin at it.
    fn start_run(&mut self, font: FontRequest<'a>, letter_spacing: f32, source: RunSource) {
        let start = text_offset(self.paragraph.text.len());
        let space_before = mem::take(&mut self.pending_room);
        let run = run_number(self.runs.len());
        self.runs.push(TextRun {
            text: ItemRange { start, end: start },
            font,
            letter_spacing,
            space_before,
            space_after: 0.0,
        });
        self.paragraph.run_sources.push(RunSource {
            characters: ItemRange { start, end: start },
            ..source
        });
        for open in self.paragraph.open_boxes.iter_mut().rev() {
            if !open.awaits_run {
                break;
            }
            open.awaits_run = false;
            let inline_box = &mut self.paragraph.boxes[open.index];
            let margin = inline_box.left_room - inline_box.left_edge;
            inline_box.runs.start = run;
            inline_box.left_inset = space_before - open.room_before - margin;
        }
    }

    /// Removes the collapsible space the paragraph ends with. A run left without characters is
    /// dropped: the boxes that held it alone hold nothing now, and those that held runs before
    /// it close at the run before it, innermost first.
    fn trim_end(&mut self) {
        if !self.ends_with_collapsible_space {
            return;
        }
        self.paragraph.text.pop();
        let last = self.runs.len() - 1;
        let last_run = &mut self.runs[last];
        last_run.text.end -= 1;
        self.paragraph.run_sources[last].characters.end -= 1;
        if last_run.text.start < last_run.text.end {
            return;
        }
        self.runs.pop();
        self.paragraph.run_sources.pop();
        let last = run_number(last);
        for inline_box in self.paragraph.boxes.iter_mut().rev() {
            if !inline_box.holds_characters() || inline_box.runs.end != last + 1 {
                continue;
            }
            if inline_box.runs.start == last {
                inline_box.runs = ItemRange { start: last, end: last };
                continue;
            }
            inline_box.runs.end = last;
            let previous = &mut self.runs[last as usize - 1];
            inline_box.right_inset = previous.space_after + inline_box.right_edge;
            previous.space_after += inline_box.right_room;
        }
    }
}

pub(crate) fn is_collapsible(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{C}')
}

fn text_offset(length: usize) -> u32 {
    u32::try_from(length).expect("a paragraph is shorter than 4 GiB")
}

fn run_number(count: usize) -> u32 {
    u32::try_from(count).expect("a paragraph has fewer than 2^32 runs")
}
