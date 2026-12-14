use std::mem;

use morok_style::{Color, UserSelect};

use super::ElementTree;
use crate::dirty::Dirty;
use crate::editing::editable_painter::SELECTION_BACKGROUND;
use crate::editing::selection_drag::DragUnit;
use crate::editing::text_boundaries::{
    floor_boundary, next_grapheme, previous_grapheme, word_around, word_end_after, word_start_before,
};
use crate::editing::text_command::TextCommand;
use crate::element_id::ElementId;
use crate::geometry::point::Point;
use crate::input::key::Key;
use crate::input::key_event::KeyEvent;
use crate::input::modifiers::Modifiers;
use crate::input::pointer_button::PointerButton;
use crate::input::pointer_input::PointerInput;
use crate::input::pointer_input_kind::PointerInputKind;
use crate::paint::group_transform::surface_transform;
use crate::selection::place_drag::PlaceDrag;
use crate::selection::selected_run::SelectedRun;
use crate::selection::selection_region::{region_texts, selection_region};
use crate::selection::selection_state::SelectionState;
use crate::selection::static_selection::StaticSelection;
use crate::selection::text_lines::TextLines;
use crate::selection::text_place::TextPlace;
use crate::text::text_layout_pass::paragraph_block;
use crate::transfer::payload::Payload;

const SHIFT_OPTION: Modifiers = Modifiers::SHIFT.union(Modifiers::OPTION);

/// The selection of static text: the `Text`s of a region whose `user-select` is `text`,
/// selected with the pointer and the keys as the text of a document is, and copied as plain
/// text. The region is the outermost element around the anchor whose text may be selected, and
/// the selection never leaves it. Places in the text of a `Text` are bytes of its text; the
/// lines are those the last layout stage laid out.
impl ElementTree {
    /// The selected part of the static text of the tree; none while nothing is selected.
    pub fn static_selection(&self) -> Option<StaticSelection> {
        self.static_selection.map(|state| state.selection)
    }

    /// Selects static text from the anchor of `selection` to its head. The frame that paints
    /// it clears it when the text of the anchor may not be selected or the head lies outside
    /// the region of the anchor, as it does when the texts change so.
    pub fn set_static_selection(&mut self, selection: StaticSelection) {
        self.select_static(SelectionState {
            selection,
            drag: None,
            goal_x: None,
        });
    }

    /// Selects no static text.
    pub fn clear_static_selection(&mut self) {
        if self.static_selection.take().is_some() {
            self.static_selection_changed();
        }
    }

    /// Lets the pointer select static text: a press of the primary button on a text that may
    /// be selected collapses the selection there, two presses select a word and three the
    /// paragraph, Shift with a press extends it, and it follows the pointer until the button
    /// is released. A press anywhere else selects nothing.
    pub(super) fn select_static_text_with_pointer(&mut self, input: &PointerInput, hit: Option<ElementId>) {
        match input.kind {
            PointerInputKind::Pressed {
                button: PointerButton::Primary,
                click_count,
            } => self.press_static_text(input, hit, click_count),
            PointerInputKind::Moved => self.drag_static_selection(input.position),
            PointerInputKind::Released {
                button: PointerButton::Primary,
                ..
            } => {
                if let Some(state) = &mut self.static_selection {
                    state.drag = None;
                }
            }
            PointerInputKind::Pressed { .. } | PointerInputKind::Released { .. } | PointerInputKind::Exited => {}
        }
    }

    /// Lets the static selection take a key: Shift with Left or Right extends it by a
    /// character, Shift-Option by a word, Shift with Up or Down by a line in the column of the
    /// head; ⌘A selects the whole region and ⌘C copies. Returns whether it took the key.
    pub(super) fn select_static_text_by_key(&mut self, event: &KeyEvent) -> bool {
        if self.selection_with_region().is_none() || !event.is_press() {
            return false;
        }
        let modifiers = event.modifiers;
        match event.key {
            Key::Character('a') if modifiers == Modifiers::COMMAND => self.select_whole_region(),
            Key::Character('c') if modifiers == Modifiers::COMMAND => self.copy_static_selection(),
            Key::ArrowLeft | Key::ArrowRight if modifiers == Modifiers::SHIFT || modifiers == SHIFT_OPTION => {
                self.step_head(event.key == Key::ArrowRight, modifiers == SHIFT_OPTION);
                true
            }
            Key::ArrowUp | Key::ArrowDown if modifiers == Modifiers::SHIFT => {
                self.step_head_by_line(event.key == Key::ArrowDown);
                true
            }
            _ => false,
        }
    }

    /// Does Copy and Select All of the Edit menu to the static selection. Returns whether it
    /// took the command.
    pub(super) fn perform_static_command(&mut self, command: TextCommand) -> bool {
        if self.selection_with_region().is_none() {
            return false;
        }
        match command {
            TextCommand::Copy => self.copy_static_selection(),
            TextCommand::SelectAll => self.select_whole_region(),
            TextCommand::Cut | TextCommand::Paste | TextCommand::Undo | TextCommand::Redo => false,
        }
    }

    /// Brings the static selection to the texts as they are before they are painted: an end
    /// in a text that changed is clamped to its text; an end in a removed text, or in one that
    /// may no longer be selected or has left the region of the anchor, clears it. The
    /// paragraphs whose highlight changed are painted again.
    pub(super) fn resolve_static_selection(&mut self) {
        let region = self.selection_with_region().map(|(_, region)| region);
        match (&mut self.static_selection, region) {
            (Some(state), Some(_)) => {
                for place in [&mut state.selection.anchor, &mut state.selection.head] {
                    place.offset = floor_boundary(&self.elements[place.text].text, place.offset);
                }
            }
            (Some(_), None) => self.static_selection = None,
            (None, _) => {}
        }
        let mut highlights = mem::take(&mut self.previous_highlights);
        highlights.clear();
        if let Some((state, region)) = self.selection_with_region() {
            self.with_region_texts(region, |tree, texts| {
                tree.for_each_selected(texts, state.selection, |lines, characters| {
                    if let Some(previous) = highlights.last_mut() {
                        previous.runs_on = true;
                    }
                    highlights.push(SelectedRun {
                        text: lines.text,
                        characters,
                        color: tree.selection_color(lines.text),
                        runs_on: false,
                    });
                });
            });
        }
        if highlights != self.selection_highlights {
            for run in self.selection_highlights.iter().chain(&highlights) {
                if self.elements.contains(run.text) {
                    let holder = paragraph_block(&self.elements, run.text);
                    self.elements[holder].dirty.insert(Dirty::PAINT);
                }
            }
            self.has_unpainted_changes = true;
        }
        self.previous_highlights = mem::replace(&mut self.selection_highlights, highlights);
    }

    fn press_static_text(&mut self, input: &PointerInput, hit: Option<ElementId>, click_count: u32) {
        let region = hit
            .filter(|hit| self.elements[*hit].editable.is_none())
            .and_then(|hit| selection_region(&self.elements, hit));
        let Some((region, place)) = region.and_then(|region| Some((region, self.place_at(region, input.position)?)))
        else {
            self.clear_static_selection();
            return;
        };
        if self.focused_text_input().is_some() {
            self.focus_manager().blur();
        }
        let unit = DragUnit::of_click_count(click_count);
        let kept_anchor = self
            .selection_with_region()
            .filter(|(_, selected_region)| input.modifiers.contains(Modifiers::SHIFT) && *selected_region == region)
            .map(|(state, _)| state.selection.anchor);
        let origin = match unit {
            DragUnit::Character => {
                let start = kept_anchor.unwrap_or(place);
                (start, start)
            }
            DragUnit::Word => self.word_at(place),
            DragUnit::Paragraph => self.paragraph_at(place),
        };
        let head = match unit {
            DragUnit::Character => place,
            DragUnit::Word | DragUnit::Paragraph => origin.1,
        };
        self.select_static(SelectionState {
            selection: StaticSelection { anchor: origin.0, head },
            drag: Some(PlaceDrag { origin, unit }),
            goal_x: None,
        });
    }

    /// The selection reaches from what the press selected to the place under the pointer.
    fn drag_static_selection(&mut self, position: Point) {
        let Some((state, region)) = self.selection_with_region() else {
            return;
        };
        let Some(PlaceDrag { origin, unit }) = state.drag else {
            return;
        };
        let Some(place) = self.place_at(region, position) else {
            return;
        };
        let reached = match unit {
            DragUnit::Character => (place, place),
            DragUnit::Word => self.word_at(place),
            DragUnit::Paragraph => self.paragraph_at(place),
        };
        let selection = self.with_region_texts(region, |_, texts| {
            if order_of(texts, reached.0) < order_of(texts, origin.0) {
                StaticSelection {
                    anchor: origin.1,
                    head: reached.0,
                }
            } else {
                let later = if order_of(texts, reached.1) < order_of(texts, origin.1) {
                    origin.1
                } else {
                    reached.1
                };
                StaticSelection {
                    anchor: origin.0,
                    head: later,
                }
            }
        });
        self.select_static(SelectionState { selection, ..state });
    }

    fn select_whole_region(&mut self) -> bool {
        let Some((_, region)) = self.selection_with_region() else {
            return false;
        };
        let whole = self.with_region_texts(region, |tree, texts| {
            let mut laid_out = texts.iter().filter_map(|text| TextLines::of(&tree.elements, *text));
            let first = laid_out.next()?;
            let last = laid_out.next_back().unwrap_or(first);
            Some(StaticSelection {
                anchor: start_of(&first),
                head: end_of(&last),
            })
        });
        if let Some(selection) = whole {
            self.select_static(SelectionState {
                selection,
                drag: None,
                goal_x: None,
            });
        }
        true
    }

    /// Puts the selected text on the clipboard as plain text. Returns whether there was a
    /// clipboard to put it on.
    fn copy_static_selection(&mut self) -> bool {
        let Some((state, region)) = self.selection_with_region() else {
            return false;
        };
        let copied = self.with_region_texts(region, |tree, texts| {
            let mut copied = String::new();
            let mut previous: Option<TextLines<'_>> = None;
            tree.for_each_selected(texts, state.selection, |lines, characters| {
                if previous.is_some_and(|previous| !previous.shares_paragraph(&lines)) {
                    copied.push('\n');
                }
                copied.push_str(&lines.layout.text[characters]);
                previous = Some(lines);
            });
            copied
        });
        let Some(clipboard) = self.clipboard.as_deref_mut() else {
            return false;
        };
        clipboard.write(&Payload::of_text(copied));
        true
    }

    /// Moves the head by a character or a word, through the texts of its paragraph and on to
    /// the next paragraph of the region at its end.
    fn step_head(&mut self, forward: bool, by_word: bool) {
        let Some((state, region)) = self.selection_with_region() else {
            return;
        };
        let head = self.with_region_texts(region, |tree, texts| {
            tree.stepped(texts, state.selection.head, forward, by_word)
        });
        self.select_static(SelectionState {
            selection: StaticSelection {
                head,
                ..state.selection
            },
            drag: None,
            goal_x: None,
        });
    }

    fn stepped(&self, texts: &[ElementId], head: TextPlace, forward: bool, by_word: bool) -> TextPlace {
        let Some(lines) = TextLines::of(&self.elements, head.text) else {
            return head;
        };
        let Some(index) = texts.iter().position(|text| *text == head.text) else {
            return head;
        };
        let laid_out = |text: &ElementId| TextLines::of(&self.elements, *text);
        let mut of_paragraph = texts
            .iter()
            .filter_map(laid_out)
            .filter(|other| other.shares_paragraph(&lines));
        let first = of_paragraph.next().unwrap_or(lines);
        let last = of_paragraph.next_back().unwrap_or(first);
        let (start, end) = (first.characters().start, last.characters().end);
        let paragraph_text = &lines.layout.text;
        let at = lines.paragraph_offset(head.offset);
        if forward {
            if at >= end {
                return texts[index + 1..]
                    .iter()
                    .filter_map(laid_out)
                    .find(|next| !next.shares_paragraph(&lines))
                    .map_or(head, |next| start_of(&next));
            }
            let to = if by_word {
                word_end_after(paragraph_text, at)
            } else {
                next_grapheme(paragraph_text, at)
            };
            self.place_in_paragraph(&lines, to.min(end), false)
        } else {
            if at <= start {
                return texts[..index]
                    .iter()
                    .rev()
                    .filter_map(laid_out)
                    .find(|previous| !previous.shares_paragraph(&lines))
                    .map_or(head, |previous| end_of(&previous));
            }
            let to = if by_word {
                word_start_before(paragraph_text, at)
            } else {
                previous_grapheme(paragraph_text, at)
            };
            self.place_in_paragraph(&lines, to.max(start), true)
        }
    }

    /// Moves the head to the line above or below, as near the column it keeps as that line
    /// allows.
    fn step_head_by_line(&mut self, down: bool) {
        let Some((state, region)) = self.selection_with_region() else {
            return;
        };
        let moved = self.with_region_texts(region, |tree, texts| {
            let head = state.selection.head;
            let lines = TextLines::of(&tree.elements, head.text)?;
            let caret = surface_transform(&tree.elements, lines.holder)
                .apply(lines.caret_at(lines.paragraph_offset(head.offset)));
            let goal_x = state.goal_x.unwrap_or(caret.x);
            let next_line_y = tree.line_centers(texts).filter(|y| {
                if down {
                    *y > caret.y + LINE_TOLERANCE
                } else {
                    *y < caret.y - LINE_TOLERANCE
                }
            });
            let target_y = if down {
                next_line_y.min_by(f32::total_cmp)
            } else {
                next_line_y.max_by(f32::total_cmp)
            }?;
            let place = tree.place_among(texts, Point { x: goal_x, y: target_y })?;
            Some((place, goal_x))
        });
        if let Some((head, goal_x)) = moved {
            self.select_static(SelectionState {
                selection: StaticSelection {
                    head,
                    ..state.selection
                },
                drag: None,
                goal_x: Some(goal_x),
            });
        }
    }

    /// The middle of every line a text of the region has characters on, on the surface.
    fn line_centers<'t>(&'t self, texts: &'t [ElementId]) -> impl Iterator<Item = f32> + 't {
        texts
            .iter()
            .filter_map(|text| TextLines::of(&self.elements, *text))
            .flat_map(move |lines| {
                let to_surface = surface_transform(&self.elements, lines.holder);
                lines.segments().map(move |segment| {
                    let on_surface = to_surface.bounds_of(&segment.rect);
                    on_surface.y + on_surface.height / 2.0
                })
            })
    }

    /// The word around a place, or the white space or punctuation between two words.
    fn word_at(&self, place: TextPlace) -> (TextPlace, TextPlace) {
        let Some(lines) = TextLines::of(&self.elements, place.text) else {
            return (place, place);
        };
        let word = word_around(&lines.layout.text, lines.paragraph_offset(place.offset));
        (
            self.place_in_paragraph(&lines, word.start, true),
            self.place_in_paragraph(&lines, word.end, false),
        )
    }

    /// The text of the paragraph a place is in, from its first text that may be selected to
    /// its last.
    fn paragraph_at(&self, place: TextPlace) -> (TextPlace, TextPlace) {
        let Some(lines) = TextLines::of(&self.elements, place.text) else {
            return (place, place);
        };
        let mut selectable = lines
            .layout
            .run_sources
            .iter()
            .filter(|source| self.elements[source.text].style.text.user_select == UserSelect::Text)
            .filter_map(|source| TextLines::of(&self.elements, source.text));
        let first = selectable.next().unwrap_or(lines);
        let last = selectable.next_back().unwrap_or(first);
        (start_of(&first), end_of(&last))
    }

    /// The place of a `Text` of the paragraph of `lines` a place of the paragraph text stands
    /// at: in the text it begins, or with `begins` false the one it ends. A place in a text that
    /// may not be selected stands in the text of `lines`, at its nearest end.
    fn place_in_paragraph(&self, lines: &TextLines<'_>, offset: usize, begins: bool) -> TextPlace {
        let holding = lines
            .layout
            .run_sources
            .iter()
            .filter(|source| self.elements[source.text].style.text.user_select == UserSelect::Text)
            .find(|source| {
                let characters = source.characters.as_range();
                if begins {
                    characters.start <= offset && offset < characters.end
                } else {
                    characters.start < offset && offset <= characters.end
                }
            })
            .and_then(|source| TextLines::of(&self.elements, source.text));
        let holding = holding.unwrap_or(*lines);
        let characters = holding.characters();
        TextPlace {
            text: holding.text,
            offset: holding.text_offset(offset.clamp(characters.start, characters.end)),
        }
    }

    /// The place of the region nearest to a point of the surface: on the line nearest to it,
    /// the caret nearest to it.
    fn place_at(&mut self, region: ElementId, point: Point) -> Option<TextPlace> {
        self.with_region_texts(region, |tree, texts| tree.place_among(texts, point))
    }

    fn place_among(&self, texts: &[ElementId], point: Point) -> Option<TextPlace> {
        let mut nearest: Option<((f32, f32), TextPlace)> = None;
        for text in texts {
            let Some(lines) = TextLines::of(&self.elements, *text) else {
                continue;
            };
            let to_surface = surface_transform(&self.elements, lines.holder);
            let in_layout = to_surface.inverse().map_or(point, |to_layout| to_layout.apply(point));
            for segment in lines.segments() {
                let on_surface = to_surface.bounds_of(&segment.rect);
                let distance = (
                    distance_outside(point.y, on_surface.y, on_surface.bottom()),
                    distance_outside(point.x, on_surface.x, on_surface.right()),
                );
                if nearest.is_none_or(|(nearest_distance, _)| distance < nearest_distance) {
                    let offset = lines.text_offset(lines.offset_nearest(&segment, in_layout));
                    nearest = Some((distance, TextPlace { text: *text, offset }));
                }
            }
        }
        nearest.map(|(_, place)| place)
    }

    /// Calls `visit` with the selected characters of every text of the region that has some,
    /// in tree order, as bytes of the text of its paragraph.
    fn for_each_selected<'t>(
        &'t self,
        texts: &[ElementId],
        selection: StaticSelection,
        mut visit: impl FnMut(TextLines<'t>, std::ops::Range<usize>),
    ) {
        let (start, end) = if order_of(texts, selection.head) < order_of(texts, selection.anchor) {
            (selection.head, selection.anchor)
        } else {
            (selection.anchor, selection.head)
        };
        let (Some(first), Some(last)) = (
            texts.iter().position(|text| *text == start.text),
            texts.iter().position(|text| *text == end.text),
        ) else {
            return;
        };
        for (index, text) in texts.iter().enumerate().take(last + 1).skip(first) {
            let Some(lines) = TextLines::of(&self.elements, *text) else {
                continue;
            };
            let characters = lines.characters();
            let from = if index == first {
                lines.paragraph_offset(start.offset)
            } else {
                characters.start
            };
            let to = if index == last {
                lines.paragraph_offset(end.offset)
            } else {
                characters.end
            };
            if from < to {
                visit(lines, from..to);
            }
        }
    }

    /// The `::selection` background of the text, else of its nearest ancestor that has one.
    fn selection_color(&self, text: ElementId) -> Color {
        let mut current = Some(text);
        while let Some(id) = current {
            if let Some(color) = self.elements[id].style.paint.selection_background {
                return color;
            }
            current = self.elements[id].parent;
        }
        SELECTION_BACKGROUND
    }

    /// Runs `work` with the texts of the region in tree order, collected into the scratch space
    /// of the tree.
    fn with_region_texts<R>(&mut self, region: ElementId, work: impl FnOnce(&Self, &[ElementId]) -> R) -> R {
        let mut texts = mem::take(&mut self.selection_texts);
        region_texts(&self.elements, region, &mut texts);
        let result = work(self, &texts);
        self.selection_texts = texts;
        result
    }

    /// The static selection with its region, while both its ends lie in texts of the tree in
    /// the region of the anchor.
    fn selection_with_region(&self) -> Option<(SelectionState, ElementId)> {
        let state = self.static_selection?;
        let region = self.region_of(state.selection.anchor.text)?;
        (self.region_of(state.selection.head.text) == Some(region)).then_some((state, region))
    }

    /// The region of a text that may be selected; none for one removed from the tree.
    fn region_of(&self, text: ElementId) -> Option<ElementId> {
        let is_in_tree = self.elements.contains(text) && self.elements[text].is_attached;
        is_in_tree.then(|| selection_region(&self.elements, text)).flatten()
    }

    fn select_static(&mut self, state: SelectionState) {
        if self.static_selection == Some(state) {
            return;
        }
        self.static_selection = Some(state);
        self.static_selection_changed();
    }

    fn static_selection_changed(&mut self) {
        self.has_unpainted_changes = true;
        self.request_frame();
    }
}

/// How far apart two lines must lie for Up and Down to move from one to the other.
const LINE_TOLERANCE: f32 = 0.5;

/// The place before the first character of a text.
fn start_of(lines: &TextLines<'_>) -> TextPlace {
    TextPlace {
        text: lines.text,
        offset: lines.text_offset(lines.characters().start),
    }
}

/// The place after the last character of a text.
fn end_of(lines: &TextLines<'_>) -> TextPlace {
    TextPlace {
        text: lines.text,
        offset: lines.text_offset(lines.characters().end),
    }
}

/// Where a place stands among the texts of its region: the number of its text in tree order,
/// then its byte.
fn order_of(texts: &[ElementId], place: TextPlace) -> (usize, usize) {
    let index = texts.iter().position(|text| *text == place.text).unwrap_or(usize::MAX);
    (index, place.offset)
}

/// How far a coordinate lies outside the span from `start` to `end`; zero inside it.
fn distance_outside(coordinate: f32, start: f32, end: f32) -> f32 {
    (start - coordinate).max(coordinate - end).max(0.0)
}
