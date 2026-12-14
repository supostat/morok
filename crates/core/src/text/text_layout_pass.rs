use std::mem;

use morok_style::{Display, Overflow, TextAlign, TextOverflow, Theme};
use taffy::Layout;

use crate::dirty::Dirty;
use crate::editing::editable_layout_pass;
use crate::element_arena::ElementArena;
use crate::element_id::ElementId;
use crate::geometry::rect::Rect;
use crate::layout::block_content::BlockContent;
use crate::role::Role;
use crate::text::paragraph::Paragraph;
use crate::text::paragraph_content::ParagraphContent;
use crate::text::text_layout::TextLayout;
use crate::text::text_request::TextRequest;
use crate::text::text_shaper::TextShaper;
use crate::text::width_constraint::WidthConstraint;

/// The end of the layout stage for text: every paragraph whose text, style or width changed has
/// its lines shaped in the width layout gave its block and placed as CSS places line boxes. A
/// paragraph is that of a text, of a block whose children are all inline-level, or of a run of
/// inline-level children wrapped in an anonymous block. The lines of an edited text are laid
/// out here too, inside the box layout gave its element.
pub(crate) struct TextLayoutPass<'a> {
    pub(crate) elements: &'a mut ElementArena,
    pub(crate) theme: &'a Theme,
    pub(crate) text_shaper: &'a mut dyn TextShaper,
    /// Device pixels to a CSS pixel on the surface.
    pub(crate) scale: f32,
    /// Scratch space for the paragraph being laid out.
    pub(crate) paragraph: &'a mut Paragraph,
}

impl TextLayoutPass<'_> {
    /// Returns whether a text was laid out, and so must be painted again.
    pub(crate) fn run(mut self) -> bool {
        if !self.elements.text_is_stale() {
            return false;
        }
        let mut laid_out = self.hand_marks_to_blocks();
        for slot in 0..self.elements.slot_count() {
            let id = self.elements.id_at(slot);
            if !self.elements.contains(id) || !self.elements[id].dirty.contains(Dirty::TEXT) {
                continue;
            }
            self.elements[id].dirty.remove(Dirty::TEXT);
            if self.shows_text(id) && self.lay_out(id) {
                self.elements[id].dirty.insert(Dirty::PAINT);
                laid_out = true;
            }
        }
        self.elements.text_is_laid_out();
        laid_out
    }

    /// The lines of an inline-level element are those of the block it lies in: a mark on the
    /// element moves to that block. Lines the element kept from when it was a block of its own
    /// are dropped. Returns whether any were.
    fn hand_marks_to_blocks(&mut self) -> bool {
        let mut dropped_lines = false;
        for slot in 0..self.elements.slot_count() {
            let id = self.elements.id_at(slot);
            if !self.elements.contains(id) {
                continue;
            }
            let element = &mut self.elements[id];
            if !element.dirty.contains(Dirty::TEXT) || element.style.layout.display != Display::Inline {
                continue;
            }
            element.dirty.remove(Dirty::TEXT);
            if element.text_layout.holds_lines() {
                element.text_layout.clear();
                element.dirty.insert(Dirty::PAINT);
                dropped_lines = true;
            }
            let block = paragraph_block(self.elements, id);
            self.elements[block].dirty.insert(Dirty::TEXT);
        }
        dropped_lines
    }

    /// An element outside the tree or without a box is laid out when it gets one: its box
    /// changes then.
    fn shows_text(&self, id: ElementId) -> bool {
        let element = &self.elements[id];
        (element.role.sets_lines() || element.role.is_container())
            && element.is_attached
            && element.style.layout.generates_box()
    }

    /// Returns whether lines were laid out or dropped.
    fn lay_out(&mut self, id: ElementId) -> bool {
        let element = &self.elements[id];
        if element.editable.is_some() {
            self.lay_out_edited(id);
            return true;
        }
        if element.role == Role::Text {
            let cuts_overflowing_lines = element.parent.is_some_and(|parent| self.cuts_overflowing_lines(parent));
            self.lay_out_element_paragraph(id, ParagraphContent::Text(id), cuts_overflowing_lines);
            return true;
        }
        match element.flow.content {
            BlockContent::Paragraph => {
                let cuts_overflowing_lines = self.cuts_overflowing_lines(id);
                self.lay_out_element_paragraph(
                    id,
                    ParagraphContent::Children { block: id, first: 0 },
                    cuts_overflowing_lines,
                );
                true
            }
            BlockContent::Mixed => {
                self.elements[id].text_layout.clear();
                self.lay_out_anonymous_blocks(id);
                true
            }
            BlockContent::Blocks => {
                let text_layout = &mut self.elements[id].text_layout;
                let held_lines = text_layout.holds_lines();
                text_layout.clear();
                held_lines
            }
        }
    }

    /// The lines of an edited text are what an assistive technology reads of it: the node of
    /// the element tells of them again.
    fn lay_out_edited(&mut self, id: ElementId) {
        let element = &mut self.elements[id];
        editable_layout_pass::lay_out(element, self.theme, self.text_shaper, self.scale);
        if let Some(semantics) = &mut element.semantics {
            semantics.text_changed();
        }
    }

    /// A line that does not fit is cut with an ellipsis when the block asks for one and clips
    /// what overflows it sideways, as CSS requires of `text-overflow`. The block of a text is its
    /// parent.
    fn cuts_overflowing_lines(&self, block: ElementId) -> bool {
        let style = &self.elements[block].style;
        style.text.text_overflow == TextOverflow::Ellipsis && style.layout.overflow_x != Overflow::Visible
    }

    fn lay_out_element_paragraph(&mut self, id: ElementId, content: ParagraphContent, cuts_overflowing_lines: bool) {
        let mut text_layout = mem::take(&mut self.elements[id].text_layout);
        let box_layout = self.elements[id].layout;
        self.lay_out_paragraph(content, &box_layout, cuts_overflowing_lines, &mut text_layout);
        self.elements[id].text_layout = text_layout;
    }

    /// Every run of inline-level children among block-level ones is a paragraph of its own, in
    /// the box of its anonymous block.
    fn lay_out_anonymous_blocks(&mut self, block: ElementId) {
        let cuts_overflowing_lines = self.cuts_overflowing_lines(block);
        let mut anonymous_blocks = mem::take(&mut self.elements[block].flow.anonymous_blocks);
        for anonymous_block in &mut anonymous_blocks {
            let first = self.elements[block]
                .children
                .iter()
                .position(|child| *child == anonymous_block.first_child)
                .expect("the first child of a run is a child of its block");
            self.lay_out_paragraph(
                ParagraphContent::Children { block, first },
                &anonymous_block.layout,
                cuts_overflowing_lines,
                &mut anonymous_block.text_layout,
            );
        }
        self.elements[block].flow.anonymous_blocks = anonymous_blocks;
    }

    /// Shapes the paragraph in the content box of `box_layout` and stacks its lines there.
    fn lay_out_paragraph(
        &mut self,
        content: ParagraphContent,
        box_layout: &Layout,
        cuts_overflowing_lines: bool,
        text_layout: &mut TextLayout,
    ) {
        let style = self.elements[content.block()].style.text;
        let content_left = box_layout.border.left + box_layout.padding.left;
        let content_top = box_layout.border.top + box_layout.padding.top;
        let content_width =
            (box_layout.size.width - content_left - box_layout.border.right - box_layout.padding.right).max(0.0);
        let runs = self.paragraph.collect(
            content,
            self.elements,
            self.theme,
            self.text_shaper,
            self.scale,
            content_width,
        );
        if self.paragraph.text.is_empty() {
            text_layout.clear();
        } else {
            let request = TextRequest {
                text: &self.paragraph.text,
                runs: &runs,
                overflow_wrap: style.overflow_wrap,
                width: if style.white_space.wraps() {
                    WidthConstraint::Definite(content_width)
                } else {
                    WidthConstraint::MaxContent
                },
            };
            self.text_shaper.measure(&request, &mut self.paragraph.line_runs);
            text_layout.text.clear();
            if self.paragraph.is_selectable && !cuts_overflowing_lines {
                self.text_shaper
                    .shape_editable(&request, &mut text_layout.shaped, &mut text_layout.carets);
                text_layout.text.push_str(&self.paragraph.text);
            } else {
                text_layout.carets.clear();
                self.text_shaper.shape(
                    &request,
                    cuts_overflowing_lines.then_some(content_width),
                    &mut text_layout.shaped,
                );
            }
            text_layout.run_sources.clear();
            text_layout.run_sources.extend_from_slice(&self.paragraph.run_sources);
            let content_box = Rect::new(content_left, content_top, content_width, 0.0);
            self.paragraph.place_lines(
                &text_layout.shaped,
                content_box,
                style.text_align,
                &mut text_layout.lines,
            );
            self.paragraph.place_fragments(
                &runs,
                &text_layout.shaped,
                &text_layout.lines,
                &mut text_layout.fragments,
            );
        }
        self.paragraph.give_back(runs);
    }
}

/// The block whose paragraph holds the lines of an element: the element itself unless it is
/// inline-level, the nearest ancestor that is not otherwise.
pub(crate) fn paragraph_block(elements: &ElementArena, id: ElementId) -> ElementId {
    let mut block = id;
    while elements[block].style.layout.display == Display::Inline {
        match elements[block].parent {
            Some(parent) => block = parent,
            None => break,
        }
    }
    block
}

/// How far a line starts from the left edge of the content box. The kit lays text out left to
/// right, so `start` is the left. A line wider than the box starts at its edge whatever the
/// alignment: CSS never pushes the start of a line out of reach.
pub(crate) fn aligned_offset(text_align: TextAlign, content_width: f32, line_width: f32) -> f32 {
    let free_space = (content_width - line_width).max(0.0);
    match text_align {
        TextAlign::Start | TextAlign::Left => 0.0,
        TextAlign::End | TextAlign::Right => free_space,
        TextAlign::Center => free_space / 2.0,
    }
}
