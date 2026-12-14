use morok_style::TextDecoration;

use crate::element_arena::ElementArena;
use crate::element_id::ElementId;
use crate::geometry::corners::Corners;
use crate::geometry::point::Point;
use crate::geometry::rect::Rect;
use crate::geometry::sides::Sides;
use crate::paint::box_frame::{BoxFrame, fitted_radii};
use crate::paint::box_painter::BoxPainter;
use crate::paint::display_item::DisplayItem;
use crate::paint::display_list::DisplayList;
use crate::paint::item_range::ItemRange;
use crate::paint::underline::Underline;
use crate::selection::selected_line::SelectedLine;
use crate::selection::selected_run::SelectedRun;
use crate::text::inline_fragment::InlineFragment;
use crate::text::shaped_run::ShapedRun;
use crate::text::text_layout::TextLayout;

/// Writes the display items of the paragraphs an element holds, as CSS 2.1 Appendix E paints
/// line boxes: the backgrounds and borders of the inline boxes in tree order, the highlight of
/// the selected characters, then the runs, each in the color of its text, with its underline
/// below the glyphs and its line through above them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ParagraphPainter<'a> {
    pub(crate) elements: &'a ElementArena,
    pub(crate) painter: BoxPainter<'a>,
    /// The device pixels the surface shows a CSS pixel with.
    pub(crate) scale: f32,
    /// The selected characters of the static texts.
    pub(crate) highlights: &'a [SelectedRun],
}

impl ParagraphPainter<'_> {
    pub(crate) fn paint(self, holder: ElementId, display_list: &mut DisplayList) {
        for (corner, text_layout) in self.elements[holder].paragraphs() {
            self.paint_fragments(corner, &text_layout.fragments, display_list);
            if !self.highlights.is_empty() && !text_layout.carets.lines.is_empty() {
                self.paint_highlights(corner, text_layout, display_list);
            }
            self.paint_runs(corner, text_layout, display_list);
        }
    }

    /// The highlight of the selected characters of every text, line by line, as high as the
    /// line box. A line break after them is as wide as a space of the font of the text that
    /// ends the line, with the spacing of its letters, as browsers measure it.
    fn paint_highlights(self, corner: Point, text_layout: &TextLayout, display_list: &mut DisplayList) {
        let shaped = &text_layout.shaped;
        let carets = &text_layout.carets;
        for ((line_box, shaped_line), caret_line) in text_layout.lines.iter().zip(&shaped.lines).zip(&carets.lines) {
            let line = SelectedLine::of(text_layout, caret_line);
            let mut runs = shaped.runs_of(shaped_line);
            while let Some(first) = runs.first() {
                let length = runs.iter().take_while(|run| run.source == first.source).count();
                let (of_one_text, following) = runs.split_at(length);
                runs = following;
                let source = text_layout.run_sources[first.source as usize];
                let Some(selected) = self.highlights.iter().find(|selected| selected.text == source.text) else {
                    continue;
                };
                let Some(ink) = ink_extent(text_layout, of_one_text, shaped_line.width) else {
                    continue;
                };
                let line_break = runs
                    .is_empty()
                    .then(|| source.font_metrics.space_width + self.elements[source.text].style.text.letter_spacing);
                let Some((left, right)) = line.extent(selected, source.characters.as_range(), ink, line_break) else {
                    continue;
                };
                let rect = self.on_device_pixels(Rect::new(
                    corner.x + line_box.rect.x + left,
                    corner.y + line_box.rect.y,
                    right - left,
                    line_box.rect.height,
                ));
                display_list.items.push(DisplayItem::Fill {
                    rect,
                    color: selected.color,
                });
            }
        }
    }

    /// The rectangle with its edges on whole device pixels, as browsers fill the box of a
    /// selection.
    fn on_device_pixels(self, rect: Rect) -> Rect {
        let snapped = |edge: f32| (edge * self.scale).round() / self.scale;
        let (left, top) = (snapped(rect.x), snapped(rect.y));
        Rect::new(left, top, snapped(rect.right()) - left, snapped(rect.bottom()) - top)
    }

    /// Every fragment is decorated as a box of its own, sliced as `box-decoration-break: slice`
    /// slices a box broken across lines: its left border and corners on its first fragment
    /// only, its right ones on its last.
    fn paint_fragments(self, corner: Point, fragments: &[InlineFragment], display_list: &mut DisplayList) {
        for (position, fragment) in fragments.iter().enumerate() {
            let opens = position == 0 || fragments[position - 1].element != fragment.element;
            let closes = fragments
                .get(position + 1)
                .is_none_or(|next| next.element != fragment.element);
            let element = &self.elements[fragment.element];
            let border_box = Rect::new(
                corner.x + fragment.rect.x,
                corner.y + fragment.rect.y,
                fragment.rect.width,
                fragment.rect.height,
            );
            let widths = element.style.layout.used_border_width();
            let radii = fitted_radii(element.style.paint.border_radius, &border_box);
            let frame = BoxFrame {
                border_box,
                border_widths: Sides {
                    left: if opens { widths.left } else { 0.0 },
                    right: if closes { widths.right } else { 0.0 },
                    ..widths
                },
                radii: Corners {
                    top_left: if opens { radii.top_left } else { 0.0 },
                    bottom_left: if opens { radii.bottom_left } else { 0.0 },
                    top_right: if closes { radii.top_right } else { 0.0 },
                    bottom_right: if closes { radii.bottom_right } else { 0.0 },
                },
            };
            self.painter.paint_decorations(element, frame, display_list);
        }
    }

    /// The runs of every line, a text at a time: a text may be set in several runs of a line,
    /// for a fallback font.
    fn paint_runs(self, corner: Point, text_layout: &TextLayout, display_list: &mut DisplayList) {
        let shaped = &text_layout.shaped;
        for (line_box, shaped_line) in text_layout.lines.iter().zip(&shaped.lines) {
            let origin = Point {
                x: corner.x + line_box.rect.x,
                y: corner.y + line_box.baseline,
            };
            let mut runs = shaped.runs_of(shaped_line);
            while let Some(first) = runs.first() {
                let length = runs.iter().take_while(|run| run.source == first.source).count();
                let (of_one_text, rest) = runs.split_at(length);
                self.paint_text_runs(origin, shaped_line.width, of_one_text, text_layout, display_list);
                runs = rest;
            }
        }
    }

    /// Paints runs of one text on a line whose start on its baseline is `origin`: its
    /// underline, its glyphs, its line through.
    fn paint_text_runs(
        self,
        origin: Point,
        line_width: f32,
        runs: &[ShapedRun],
        text_layout: &TextLayout,
        display_list: &mut DisplayList,
    ) {
        let source = text_layout.run_sources[runs[0].source as usize];
        let text = &self.elements[source.text];
        let color = text.style.paint.color;
        if color.alpha <= 0.0 {
            return;
        }
        let decoration = text.style.text.text_decoration;
        let metrics = source.font_metrics;
        let extent = ink_extent(text_layout, runs, line_width);
        let decoration_line = |top: f32, thickness: f32| {
            extent.map(|(left, right)| DisplayItem::TextDecoration {
                rect: Rect::new(origin.x + left, origin.y + top, right - left, thickness),
                color,
            })
        };
        if decoration == TextDecoration::Underline {
            let underline = Underline::of(text.style.text.font_size, self.scale);
            display_list
                .items
                .extend(decoration_line(underline.top, underline.thickness));
        }
        for run in runs {
            let start = display_list.glyphs.len();
            display_list.glyphs.extend_from_slice(text_layout.shaped.glyphs_of(run));
            display_list.items.push(DisplayItem::GlyphRun {
                origin,
                font: run.font,
                glyphs: ItemRange {
                    start: start as u32,
                    end: display_list.glyphs.len() as u32,
                },
                color,
            });
        }
        if decoration == TextDecoration::LineThrough {
            display_list
                .items
                .extend(decoration_line(metrics.line_through_top, metrics.decoration_thickness));
        }
    }
}

/// From the first glyph of the runs to the end of their last, along their line and no farther
/// than its end; none for runs without glyphs.
fn ink_extent(text_layout: &TextLayout, runs: &[ShapedRun], line_width: f32) -> Option<(f32, f32)> {
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    for run in runs {
        if let Some(glyph) = text_layout.shaped.glyphs_of(run).first() {
            left = left.min(glyph.x);
            right = right.max(glyph.x + run.advance);
        }
    }
    (left <= right).then(|| (left, right.min(line_width).max(left)))
}
