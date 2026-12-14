use std::ops::Range;
use std::ptr;

use crate::element::Element;
use crate::element_arena::ElementArena;
use crate::element_id::ElementId;
use crate::geometry::point::Point;
use crate::geometry::rect::Rect;
use crate::text::caret_stop::CaretStop;
use crate::text::paragraph_builder::is_collapsible;
use crate::text::text_layout::TextLayout;
use crate::text::text_layout_pass::paragraph_block;

/// The characters of a `Text` in the paragraph they are set in, on lines that can be selected.
/// Places of the paragraph text are bytes of the text of the paragraph, white space processed;
/// places of the text are bytes of the text the `Text` holds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextLines<'a> {
    pub(crate) text: ElementId,
    element: &'a Element,
    /// The element in whose box the paragraph lies: the text itself, its paragraph root or the
    /// block around its anonymous block.
    pub(crate) holder: ElementId,
    /// The top left corner of the box the lines of the paragraph are placed in, in the
    /// coordinates of layout.
    corner: Point,
    pub(crate) layout: &'a TextLayout,
    /// The number of the run of the text in the paragraph.
    run: usize,
}

/// The characters of a `Text` on one line of its paragraph.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineSegment {
    pub(crate) line: usize,
    /// The bytes of the text of the paragraph.
    pub(crate) characters: Range<usize>,
    /// From the caret before the characters to the caret after them, as high as the line box,
    /// in the coordinates of layout.
    pub(crate) rect: Rect,
}

impl<'a> TextLines<'a> {
    /// None for a text with no characters on lines that can be selected.
    pub(crate) fn of(elements: &'a ElementArena, text: ElementId) -> Option<Self> {
        let holder = paragraph_block(elements, text);
        elements[holder].paragraphs().find_map(|(corner, layout)| {
            if layout.carets.lines.is_empty() {
                return None;
            }
            let run = layout.run_sources.iter().position(|source| source.text == text)?;
            Some(Self {
                text,
                element: &elements[text],
                holder,
                corner,
                layout,
                run,
            })
        })
    }

    /// The bytes of the text of the paragraph the characters of the `Text` are set as.
    pub(crate) fn characters(&self) -> Range<usize> {
        self.layout.run_sources[self.run].characters.as_range()
    }

    /// Whether both are set in one paragraph.
    pub(crate) fn shares_paragraph(&self, other: &TextLines<'_>) -> bool {
        ptr::eq(self.layout, other.layout)
    }

    /// The place of the paragraph text a place of the text stands at. White space that
    /// collapsed stands at the space it collapsed into.
    pub(crate) fn paragraph_offset(&self, offset: usize) -> usize {
        let characters = self.characters();
        let collapses = self.element.style.text.white_space.collapses();
        let mut placed = characters.start;
        let mut follows_collapsible_space = self.layout.run_sources[self.run].follows_collapsible_space;
        for (position, character) in self.element.text.char_indices() {
            if position >= offset {
                break;
            }
            if collapses && is_collapsible(character) {
                if !follows_collapsible_space {
                    placed += 1;
                    follows_collapsible_space = true;
                }
            } else {
                placed += character.len_utf8();
                follows_collapsible_space = false;
            }
        }
        placed.min(characters.end)
    }

    /// The place of the text a place of the paragraph text stands at, past the white space that
    /// collapsed there.
    pub(crate) fn text_offset(&self, paragraph_offset: usize) -> usize {
        let white_space_collapses = self.element.style.text.white_space.collapses();
        let mut placed = self.characters().start;
        let mut follows_collapsible_space = self.layout.run_sources[self.run].follows_collapsible_space;
        for (position, character) in self.element.text.char_indices() {
            let collapsible = white_space_collapses && is_collapsible(character);
            let collapsed = collapsible && follows_collapsible_space;
            if placed >= paragraph_offset && !collapsed {
                return position;
            }
            if collapsed {
                continue;
            }
            if collapsible {
                placed += 1;
                follows_collapsible_space = true;
            } else {
                placed += character.len_utf8();
                follows_collapsible_space = false;
            }
        }
        self.element.text.len()
    }

    /// The characters of the text on every line it reaches, top to bottom.
    pub(crate) fn segments(self) -> impl Iterator<Item = LineSegment> + 'a {
        let characters = self.characters();
        let carets = &self.layout.carets;
        carets
            .lines
            .iter()
            .zip(&self.layout.lines)
            .enumerate()
            .filter_map(move |(line, (caret_line, line_box))| {
                let line_text = caret_line.text.as_range();
                let start = characters.start.max(line_text.start);
                let end = characters.end.min(line_text.end);
                (start < end).then(|| {
                    let (left, right) = (self.x_of(line, start), self.x_of(line, end));
                    LineSegment {
                        line,
                        characters: start..end,
                        rect: Rect::new(
                            self.corner.x + line_box.rect.x + left,
                            self.corner.y + line_box.rect.y,
                            right - left,
                            line_box.rect.height,
                        ),
                    }
                })
            })
    }

    /// Where a caret before a place of the paragraph text stands, halfway down its line, in the
    /// coordinates of layout.
    pub(crate) fn caret_at(&self, offset: usize) -> Point {
        let carets = &self.layout.carets.lines;
        let line = carets
            .iter()
            .position(|caret_line| offset < caret_line.text.end as usize)
            .unwrap_or(carets.len() - 1);
        let line_box = self.layout.lines[line].rect;
        Point {
            x: self.corner.x + line_box.x + self.x_of(line, offset),
            y: self.corner.y + line_box.y + line_box.height / 2.0,
        }
    }

    /// From the start of a line to the caret before a place of the paragraph text on it.
    pub(crate) fn x_of(&self, line: usize, offset: usize) -> f32 {
        let stops = self.stops(line);
        stops
            .iter()
            .take_while(|stop| stop.offset as usize <= offset)
            .last()
            .or(stops.first())
            .map_or(0.0, |stop| stop.x)
    }

    /// The place of the characters of a segment, or the place after them, nearest to a point
    /// in the coordinates of layout.
    pub(crate) fn offset_nearest(&self, segment: &LineSegment, point: Point) -> usize {
        let line_start = self.corner.x + self.layout.lines[segment.line].rect.x;
        let x = point.x - line_start;
        self.stops(segment.line)
            .iter()
            .filter(|stop| {
                let offset = stop.offset as usize;
                segment.characters.contains(&offset) || offset == segment.characters.end
            })
            .min_by(|first, second| (first.x - x).abs().total_cmp(&(second.x - x).abs()))
            .map_or(segment.characters.start, |stop| stop.offset as usize)
    }

    fn stops(&self, line: usize) -> &'a [CaretStop] {
        let carets = &self.layout.carets;
        carets.stops_of(&carets.lines[line])
    }
}
