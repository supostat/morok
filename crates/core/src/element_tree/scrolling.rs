use std::mem;

use accesskit::{Action, ActionData, ActionRequest, ScrollUnit};
use morok_style::{Declaration, LengthPercentage, LengthPercentageAuto, Pixels};

use super::ElementTree;
use crate::dirty::Dirty;
use crate::element_id::ElementId;
use crate::geometry::offset::Offset;
use crate::geometry::point::Point;
use crate::geometry::rect::Rect;
use crate::geometry::sides::Sides;
use crate::geometry::size::Size;
use crate::geometry::transform::Transform;
use crate::input::key::Key;
use crate::input::key_event::KeyEvent;
use crate::input::key_phase::KeyPhase;
use crate::input::modifiers::Modifiers;
use crate::motion::spring::Spring;
use crate::paint::group_transform::local_transform;
use crate::scroll::picked_row::PickedRow;
use crate::scroll::scroll_anchor::ScrollAnchor;
use crate::scroll::scroll_bars::ScrollBars;
use crate::scroll::scroll_input::ScrollInput;
use crate::scroll::scroll_phase::ScrollPhase;
use crate::scroll::scroll_state::ScrollState;
use crate::scroll::sticky_shift::StickyPlace;
use crate::style::positioning::Positioning;

/// How far an arrow key, or an assistive technology asking for an item, scrolls.
const LINE_LENGTH: f64 = 40.0;
/// The share of the viewport a page key, or an assistive technology asking for a page, scrolls.
const PAGE_SHARE: f64 = 0.875;
/// The shortest a thumb gets however long the content is.
const SHORTEST_THUMB: f32 = 24.0;
/// The spring that takes content pulled past a limit back to it.
const RETURN_SPRING: Spring = Spring {
    stiffness: 180.0,
    precision: 0.5,
};

/// The content of an element of the `Scroll` role moves by its offset as a picture: a scroll
/// runs no layout. The offset stays within limits the last layout found — the extent of the
/// content past the padding box on the axes whose overflow scrolls — except while a trackpad
/// gesture pulls it past them, against the resistance of the edge, after which a spring takes it
/// back.
impl ElementTree {
    /// How far the content of a `Scroll` element is scrolled now: what the next frame shows.
    ///
    /// # Panics
    ///
    /// When the element is not of the `Scroll` role.
    pub fn scroll_offset(&self, element: ElementId) -> Offset {
        self.scroll_state(element).offset
    }

    /// The largest offset of each axis of a `Scroll` element as the last layout found it: zero
    /// on an axis that does not scroll or whose content fits.
    ///
    /// # Panics
    ///
    /// When the element is not of the `Scroll` role.
    pub fn scroll_limit(&self, element: ElementId) -> Offset {
        self.scroll_state(element).limit
    }

    /// Scrolls the content of a `Scroll` element to `offset`, kept within the limits the next
    /// layout finds; what moved the content before stops.
    ///
    /// # Panics
    ///
    /// When the element is not of the `Scroll` role.
    pub fn scroll_to(&mut self, element: ElementId, offset: Offset) {
        self.stop_returns(element);
        let state = self.scroll_state_mut(element);
        state.is_in_gesture = false;
        state.requested = Some(offset);
        self.request_frame();
    }

    /// Holds what the content of a `Scroll` element shows when layout moves it: before every
    /// layout the first row of `anchor.rows` that reaches into the viewport is picked, and after
    /// it the offset moves as far as layout moved that row, so the row stands where it stood.
    /// With `follows_end`, content scrolled to its end, with no gesture under way and no spring
    /// taking it back, stays at its end instead. An offset asked for by
    /// [`scroll_to`](Self::scroll_to), then one asked for by
    /// [`scroll_to_element`](Self::scroll_to_element), wins over both. None holds nothing.
    ///
    /// # Panics
    ///
    /// When the element is not of the `Scroll` role.
    pub fn set_scroll_anchor(&mut self, element: ElementId, anchor: Option<ScrollAnchor>) {
        let state = self.scroll_state_mut(element);
        state.anchor = anchor;
        state.picked_row = None;
        state.is_held_at_end = false;
    }

    /// Scrolls the content of a `Scroll` element so that the top of `element`, an element of
    /// that content, stands at the top of the viewport after the next layout, kept within the
    /// limits the layout finds; what moved the content before stops. An element that leaves the
    /// tree before that layout is not scrolled to.
    ///
    /// # Panics
    ///
    /// When `scroller` is not of the `Scroll` role.
    pub fn scroll_to_element(&mut self, scroller: ElementId, element: ElementId) {
        self.stop_returns(scroller);
        let state = self.scroll_state_mut(scroller);
        state.is_in_gesture = false;
        state.element_goal = Some(element);
        self.request_frame();
    }

    /// Settles, before layout, what every anchored `Scroll` element holds through it: the row
    /// picked where the last frame left the content, picked again when the content moved since,
    /// and whether the content stands at its end.
    pub(crate) fn pick_scroll_anchors(&mut self) {
        for position in 0..self.scrollers.len() {
            let scroller = self.scrollers[position];
            if !self.elements[scroller].is_attached {
                continue;
            }
            let state = self.scroll_state(scroller);
            let Some(anchor) = state.anchor else {
                continue;
            };
            let has_moved_since_pick = state
                .picked_row
                .is_none_or(|picked| !picked.is_picked_at(state.offset.y));
            if has_moved_since_pick {
                self.pick_anchored_row(scroller);
            }
            let state = self.scroll_state_mut(scroller);
            state.is_held_at_end =
                anchor.follows_end && !state.is_in_gesture && !state.has_return() && state.offset.y >= state.limit.y;
        }
    }

    /// Names the thumbs of the overlay scroll bars of a `Scroll` element, in place of those it
    /// had: from the next frame on the tree sizes them by the share of the content the viewport
    /// shows, moves them along their bars as the content scrolls and gives them their `showing`
    /// class while it moves.
    ///
    /// # Panics
    ///
    /// When the element is not of the `Scroll` role.
    pub fn set_scroll_bars(&mut self, element: ElementId, bars: ScrollBars) {
        if let Some(previous) = self.scroll_state(element).bars {
            for thumb in [previous.vertical, previous.horizontal].into_iter().flatten() {
                self.elements[thumb].is_scroll_thumb = false;
                self.elements[thumb].shift = Offset::default();
            }
        }
        for thumb in [bars.vertical, bars.horizontal].into_iter().flatten() {
            self.elements[thumb].is_scroll_thumb = true;
            self.elements[thumb].dirty.insert(Dirty::PAINT);
        }
        self.scroll_state_mut(element).bars = Some(bars);
        self.paint_order_is_stale = true;
        self.has_unpainted_changes = true;
        self.elements.invalidate_layout(element);
        self.request_frame();
    }

    /// The size of the padding box of a `Scroll` element, which its content scrolls in, as the
    /// last layout found it.
    ///
    /// # Panics
    ///
    /// When the element is not of the `Scroll` role.
    pub fn scroll_viewport(&self, element: ElementId) -> Size {
        self.scroll_state(element).viewport
    }

    /// The overlay scroll bars of a `Scroll` element, if it was given any.
    ///
    /// # Panics
    ///
    /// When the element is not of the `Scroll` role.
    pub fn scroll_bars(&self, element: ElementId) -> Option<ScrollBars> {
        self.scroll_state(element).bars
    }

    /// How far the last frame moved a scroll thumb along its bar; none for an element that is
    /// no thumb.
    pub fn scroll_thumb_travel(&self, element: ElementId) -> Option<Offset> {
        let element = &self.elements[element];
        element.is_scroll_thumb.then_some(element.shift)
    }

    /// Takes a scroll of the wheel or the trackpad over the surface. A scroll goes to the
    /// innermost `Scroll` element under the pointer that has room to move that way; a gesture
    /// stays with the element it began over until it and its momentum end.
    pub fn scroll_input(&mut self, input: &ScrollInput) {
        let latched = self
            .input
            .scroll_latch
            .filter(|latched| self.elements.contains(*latched));
        let target = match input.phase {
            ScrollPhase::Discrete => self.scroller_at(input.position, input.delta),
            ScrollPhase::GestureBegan => {
                let target = self.scroller_at(input.position, input.delta);
                self.input.scroll_latch = target;
                target
            }
            ScrollPhase::GestureChanged
            | ScrollPhase::GestureEnded
            | ScrollPhase::Momentum
            | ScrollPhase::MomentumEnded => latched,
        };
        if input.phase == ScrollPhase::MomentumEnded {
            self.input.scroll_latch = None;
        }
        let Some(scroller) = target else {
            return;
        };
        if input.phase.is_of_gesture() && self.scroll_state(scroller).has_return() {
            self.stop_returns(scroller);
            self.scroll_state_mut(scroller).resume_gesture();
        }
        let layout = self.elements[scroller].style.layout;
        let state = self.scroll_state_mut(scroller);
        state.scroll(
            input.delta,
            input.phase,
            layout.scrolls_horizontally(),
            layout.scrolls_vertically(),
        );
        state.is_in_gesture = input.phase.is_of_gesture() && !input.phase.ends_motion();
        if input.phase.ends_motion() {
            self.start_returns(scroller);
        }
        self.request_frame();
    }

    /// Scrolls the `Scroll` element around focus by a key nothing else used: an arrow by a
    /// line, Page Up and Page Down, Space and Shift-Space by most of the viewport, Home and End
    /// to the ends. Returns whether the content moved.
    pub(crate) fn scroll_by_key(&mut self, event: &KeyEvent) -> bool {
        if event.phase != KeyPhase::Pressed {
            return false;
        }
        let Some(focused) = self.input.focused else {
            return false;
        };
        let Some(scroller) = self.scroller_around(focused) else {
            return false;
        };
        let state = self.scroll_state(scroller);
        let page = f64::from(state.viewport.height) * PAGE_SHARE;
        let now = state.offset;
        let by = |x: f64, y: f64| Offset {
            x: now.x + x,
            y: now.y + y,
        };
        let target = match (event.key, event.modifiers) {
            (Key::ArrowDown, Modifiers::NONE) => by(0.0, LINE_LENGTH),
            (Key::ArrowUp, Modifiers::NONE) => by(0.0, -LINE_LENGTH),
            (Key::ArrowRight, Modifiers::NONE) => by(LINE_LENGTH, 0.0),
            (Key::ArrowLeft, Modifiers::NONE) => by(-LINE_LENGTH, 0.0),
            (Key::PageDown | Key::Space, Modifiers::NONE) => by(0.0, page),
            (Key::PageUp, Modifiers::NONE) | (Key::Space, Modifiers::SHIFT) => by(0.0, -page),
            (Key::Home, Modifiers::NONE) => Offset { x: now.x, y: 0.0 },
            (Key::End, Modifiers::NONE) => Offset {
                x: now.x,
                y: state.limit.y,
            },
            _ => return false,
        };
        self.move_scroll(scroller, target)
    }

    /// Does what an assistive technology asks of the scroll of an element: a `Scroll` element
    /// scrolls by a page or an item or to an offset, and any element is scrolled into view.
    /// Returns whether the request was one of these.
    pub(crate) fn scroll_by_request(&mut self, target: ElementId, request: &ActionRequest) -> bool {
        if request.action == Action::ScrollIntoView {
            self.reveal(target);
            self.request_frame();
            return true;
        }
        if self.elements[target].scroll.is_none() {
            return false;
        }
        let state = self.scroll_state(target);
        let now = state.offset;
        let unit = |length: f32| match request.data {
            Some(ActionData::ScrollUnit(ScrollUnit::Item)) => LINE_LENGTH,
            _ => f64::from(length) * PAGE_SHARE,
        };
        let goal = match (request.action, &request.data) {
            (Action::ScrollDown, _) => Offset {
                x: now.x,
                y: now.y + unit(state.viewport.height),
            },
            (Action::ScrollUp, _) => Offset {
                x: now.x,
                y: now.y - unit(state.viewport.height),
            },
            (Action::ScrollRight, _) => Offset {
                x: now.x + unit(state.viewport.width),
                y: now.y,
            },
            (Action::ScrollLeft, _) => Offset {
                x: now.x - unit(state.viewport.width),
                y: now.y,
            },
            (Action::SetScrollOffset, Some(ActionData::SetScrollOffset(offset))) => Offset {
                x: offset.x,
                y: offset.y,
            },
            _ => return false,
        };
        self.move_scroll(target, goal);
        true
    }

    /// Settles the scroll of every `Scroll` element after layout: the limits the layout found,
    /// the offset asked for or what the anchor holds, the springs, an element scrolled to, focus
    /// the keyboard moved, then sticky elements, the row the anchor holds through the next layout
    /// and scroll thumbs placed for the offset the frame shows. `laid_out` tells that layout moved
    /// boxes. Returns whether a thumb changed its length, so that it is styled and laid out
    /// again.
    pub(crate) fn update_scrolling(&mut self, laid_out: bool) -> bool {
        for position in 0..self.scrollers.len() {
            let scroller = self.scrollers[position];
            if self.elements[scroller].is_attached {
                self.settle_scroll(scroller);
                self.reach_element_goal(scroller);
            }
        }
        if let Some(focused) = self.input.focus_to_reveal.take()
            && self.elements.contains(focused)
            && self.elements[focused].is_attached
        {
            self.reveal(focused);
        }
        let mut lengthens_thumbs = false;
        for position in 0..self.scrollers.len() {
            let scroller = self.scrollers[position];
            if !self.elements[scroller].is_attached {
                continue;
            }
            let state = self.scroll_state_mut(scroller);
            let moved = state.offset != state.shown;
            state.moved_in_last_frame = moved;
            if moved {
                state.shown = state.offset;
                self.elements[scroller].dirty.insert(Dirty::PAINT);
                self.has_unpainted_changes = true;
                self.request_frame();
            }
            if moved || laid_out {
                self.place_sticky_descendants(scroller);
            }
            self.pick_anchored_row(scroller);
            lengthens_thumbs |= self.place_thumbs(scroller);
        }
        lengthens_thumbs
    }

    /// Gives the thumbs of a `Scroll` element their `showing` class while its content moves
    /// and takes it away in the frame after the content comes to rest.
    pub(crate) fn show_moving_scroll_bars(&mut self) {
        for position in 0..self.scrollers.len() {
            let scroller = self.scrollers[position];
            if !self.elements[scroller].is_attached {
                continue;
            }
            let state = self.scroll_state(scroller);
            let Some(bars) = state.bars else {
                continue;
            };
            let shows = state.offset != state.shown || state.moved_in_last_frame || state.has_return();
            for thumb in [bars.vertical, bars.horizontal].into_iter().flatten() {
                let has_class = self.elements[thumb].classes.contains(&bars.showing);
                if shows && !has_class {
                    self.add_class(thumb, bars.showing);
                } else if !shows && has_class {
                    self.remove_class(thumb, bars.showing);
                }
            }
        }
    }

    fn scroll_state(&self, element: ElementId) -> &ScrollState {
        self.elements[element]
            .scroll
            .as_deref()
            .expect("the element is of the `Scroll` role")
    }

    fn scroll_state_mut(&mut self, element: ElementId) -> &mut ScrollState {
        self.elements[element]
            .scroll
            .as_deref_mut()
            .expect("the element is of the `Scroll` role")
    }

    /// Moves the content of the `Scroll` element to `goal` within its limits at once. Returns
    /// whether it moved.
    fn move_scroll(&mut self, scroller: ElementId, goal: Offset) -> bool {
        self.stop_returns(scroller);
        let state = self.scroll_state_mut(scroller);
        let before = state.offset;
        state.is_in_gesture = false;
        state.move_to(goal);
        let moved = state.offset != before;
        if moved {
            self.request_frame();
        }
        moved
    }

    /// The innermost `Scroll` element at or around the element, if any.
    fn scroller_around(&self, element: ElementId) -> Option<ElementId> {
        let mut current = Some(element);
        while let Some(id) = current {
            if self.elements[id].scroll.is_some() {
                return Some(id);
            }
            current = self.elements[id].parent;
        }
        None
    }

    /// The innermost `Scroll` element under a point of the surface with room to move by
    /// `delta`, or with room to move at all when the delta is none.
    fn scroller_at(&mut self, position: Point, delta: Point) -> Option<ElementId> {
        let mut current = self.element_at(position);
        while let Some(id) = current {
            let element = &self.elements[id];
            if let Some(state) = element.scroll.as_deref() {
                let layout = &element.style.layout;
                let room_x = layout.scrolls_horizontally() && state.limit.x > 0.0;
                let room_y = layout.scrolls_vertically() && state.limit.y > 0.0;
                let has_no_delta = delta == Point::default();
                if (room_x && (delta.x != 0.0 || has_no_delta)) || (room_y && (delta.y != 0.0 || has_no_delta)) {
                    return Some(id);
                }
            }
            current = element.parent;
        }
        None
    }

    /// The limits from the last layout, the offset asked for or else, unless an element is to be
    /// scrolled to, the end or the row the anchor holds, the springs taking the content back,
    /// and, while nothing pulls it, the offset kept within the limits.
    fn settle_scroll(&mut self, scroller: ElementId) {
        let element = &self.elements[scroller];
        let layout = &element.layout;
        let style = &element.style.layout;
        let viewport = Size {
            width: layout.size.width - layout.border.left - layout.border.right,
            height: layout.size.height - layout.border.top - layout.border.bottom,
        };
        let limit = Offset {
            x: if style.scrolls_horizontally() {
                f64::from(layout.scroll_width())
            } else {
                0.0
            },
            y: if style.scrolls_vertically() {
                f64::from(layout.scroll_height())
            } else {
                0.0
            },
        };
        let anchor_shift = self.anchor_shift(scroller);
        let (return_x, return_y) = {
            let state = self.scroll_state_mut(scroller);
            state.viewport = viewport;
            state.limit = limit;
            let is_held_at_end = mem::take(&mut state.is_held_at_end);
            if let Some(requested) = state.requested.take() {
                state.move_to(requested);
                state.element_goal = None;
            } else if state.element_goal.is_none() {
                state.hold_through_layout(is_held_at_end, anchor_shift);
            }
            (state.return_x, state.return_y)
        };
        let returned_x = return_x.map(|spring| self.spring_sample(spring));
        let returned_y = return_y.map(|spring| self.spring_sample(spring));
        let state = self.scroll_state_mut(scroller);
        if let Some(sample) = returned_x {
            state.offset.x = state.returns_to.x + f64::from(sample.value);
        }
        if let Some(sample) = returned_y {
            state.offset.y = state.returns_to.y + f64::from(sample.value);
        }
        let settled_x = returned_x.filter(|sample| sample.is_settled).and(return_x);
        let settled_y = returned_y.filter(|sample| sample.is_settled).and(return_y);
        if settled_x.is_some() {
            state.return_x = None;
        }
        if settled_y.is_some() {
            state.return_y = None;
        }
        if !state.is_in_gesture && !state.has_return() {
            let kept = state.clamped(state.offset);
            state.move_to(kept);
        }
        for spring in [settled_x, settled_y].into_iter().flatten() {
            self.stop_spring(spring);
        }
    }

    /// Picks the row the anchor of a `Scroll` element holds through the next layout: the first
    /// of its rows whose box reaches below the top of the viewport at the offset the content
    /// stands at, by the boxes of the last layout. A row layout has not placed yet, with no
    /// height, is passed over.
    fn pick_anchored_row(&mut self, scroller: ElementId) {
        let state = self.scroll_state(scroller);
        let Some(anchor) = state.anchor else {
            return;
        };
        let offset = state.offset.y;
        let port_top = f64::from(padding_box(&self.elements[scroller]).y);
        let picked_row = self
            .elements
            .contains(anchor.rows)
            .then(|| &self.elements[anchor.rows].children)
            .into_iter()
            .flatten()
            .find_map(|&row| {
                let border_box = self.elements[row].border_box;
                let top = f64::from(border_box.y) - port_top;
                let reaches_into_view = top + f64::from(border_box.height) > offset;
                (border_box.height > 0.0 && reaches_into_view).then_some(PickedRow { row, top, offset })
            });
        self.scroll_state_mut(scroller).picked_row = picked_row;
    }

    /// How far layout moved the row the anchor of a `Scroll` element picked before it; none when
    /// it picked no row, or the row has left its rows since.
    fn anchor_shift(&self, scroller: ElementId) -> Option<f64> {
        let state = self.scroll_state(scroller);
        let picked = state.picked_row?;
        let rows = state.anchor?.rows;
        let is_still_a_row = self.elements.contains(picked.row) && self.elements[picked.row].parent == Some(rows);
        if !is_still_a_row {
            return None;
        }
        let port_top = f64::from(padding_box(&self.elements[scroller]).y);
        let top = f64::from(self.elements[picked.row].border_box.y) - port_top;
        Some(top - picked.top)
    }

    /// Brings the top of the element a `Scroll` element was asked to scroll to to the top of its
    /// viewport, within the limits the layout found.
    fn reach_element_goal(&mut self, scroller: ElementId) {
        let Some(goal) = self.scroll_state_mut(scroller).element_goal.take() else {
            return;
        };
        if !self.elements.contains(goal) || !self.elements[goal].is_attached {
            return;
        }
        let port_top = f64::from(padding_box(&self.elements[scroller]).y);
        let top = f64::from(self.elements[goal].border_box.y) - port_top;
        let state = self.scroll_state_mut(scroller);
        state.move_to(Offset {
            x: state.offset.x,
            y: top,
        });
    }

    /// Starts the springs that take content left past a limit back to it.
    fn start_returns(&mut self, scroller: ElementId) {
        let state = self.scroll_state(scroller);
        let offset = state.offset;
        let goal = state.clamped(offset);
        let is_past = |offset: f64, limit: f64| offset < 0.0 || offset > limit;
        let (is_past_x, is_past_y) = (is_past(offset.x, state.limit.x), is_past(offset.y, state.limit.y));
        let return_x = is_past_x.then(|| self.start_spring(RETURN_SPRING, distance_past(offset.x, goal.x), 0.0, 0.0));
        let return_y = is_past_y.then(|| self.start_spring(RETURN_SPRING, distance_past(offset.y, goal.y), 0.0, 0.0));
        let state = self.scroll_state_mut(scroller);
        state.return_x = return_x;
        state.return_y = return_y;
        state.returns_to = goal;
    }

    fn stop_returns(&mut self, scroller: ElementId) {
        let state = self.scroll_state_mut(scroller);
        let springs = [state.return_x.take(), state.return_y.take()];
        for spring in springs.into_iter().flatten() {
            self.stop_spring(spring);
        }
    }

    /// Scrolls every `Scroll` element around the element as little as brings the element into
    /// its viewport, the innermost first; an element longer than a viewport shows its start. The
    /// element is where its transform and those of the elements around it put it.
    fn reveal(&mut self, target: ElementId) {
        let mut shown = local_transform(&self.elements[target]).bounds_of(&self.elements[target].border_box);
        let mut ancestor = self.elements[target].parent;
        while let Some(current) = ancestor {
            if self.elements[current].scroll.is_some() {
                let port = padding_box(&self.elements[current]);
                let state = self.scroll_state_mut(current);
                let goal = Offset {
                    x: revealing_offset(shown.x, shown.right(), port.x, port.width, state.offset.x),
                    y: revealing_offset(shown.y, shown.bottom(), port.y, port.height, state.offset.y),
                };
                state.is_in_gesture = false;
                state.move_to(goal);
                let offset = state.offset;
                shown = Transform::translation(-offset.x, -offset.y).bounds_of(&shown);
                self.stop_returns(current);
            }
            shown = local_transform(&self.elements[current]).bounds_of(&shown);
            ancestor = self.elements[current].parent;
        }
    }

    /// Shifts the sticky elements whose nearest `Scroll` ancestor is `scroller` for the offset
    /// it shows; an element that is sticky no more goes back to where layout placed it.
    fn place_sticky_descendants(&mut self, scroller: ElementId) {
        let port = padding_box(&self.elements[scroller]);
        let shown = self.scroll_state(scroller).shown;
        self.pending.clear();
        self.pending.extend(&self.elements[scroller].children);
        while let Some(id) = self.pending.pop() {
            let element = &self.elements[id];
            let shift = if element.style.layout.positioning == Positioning::Sticky {
                let parent = &self.elements[element.parent.expect("a descendant has a parent")];
                StickyPlace {
                    border_box: element.border_box,
                    margin: Sides {
                        top: element.layout.margin.top,
                        right: element.layout.margin.right,
                        bottom: element.layout.margin.bottom,
                        left: element.layout.margin.left,
                    },
                    containing_block: content_box(parent),
                    port,
                    offset: shown,
                }
                .shift(&element.style.layout.inset)
            } else {
                Offset::default()
            };
            if element.scroll.is_none() {
                self.pending.extend(&element.children);
            }
            if !element.is_scroll_thumb && element.shift != shift {
                self.elements[id].shift = shift;
                self.elements[id].dirty.insert(Dirty::PAINT);
                self.has_unpainted_changes = true;
            }
        }
    }

    /// Sizes the thumbs of a `Scroll` element by the share of its content the viewport shows
    /// and moves them along their bars by the offset it shows. Returns whether a thumb changed
    /// its length.
    fn place_thumbs(&mut self, scroller: ElementId) -> bool {
        let state = self.scroll_state(scroller);
        let Some(bars) = state.bars else {
            return false;
        };
        let (viewport, limit, offset) = (state.viewport, state.limit, state.shown);
        let mut lengthens = false;
        if let Some(thumb) = bars.vertical {
            lengthens |= self.place_thumb(thumb, ThumbAxis::Vertical, viewport.height, limit.y, offset.y);
        }
        if let Some(thumb) = bars.horizontal {
            lengthens |= self.place_thumb(thumb, ThumbAxis::Horizontal, viewport.width, limit.x, offset.x);
        }
        lengthens
    }

    fn place_thumb(&mut self, thumb: ElementId, axis: ThumbAxis, viewport: f32, limit: f64, offset: f64) -> bool {
        let bar = self.elements[thumb].parent.expect("a thumb lies on its bar");
        let track = content_box(&self.elements[bar]);
        let track_length = match axis {
            ThumbAxis::Vertical => track.height,
            ThumbAxis::Horizontal => track.width,
        };
        let content_length = f64::from(viewport) + limit;
        let (length, travel) = if limit > 0.0 && content_length > 0.0 {
            let shown_share = f64::from(viewport) / content_length;
            let length = ((f64::from(track_length) * shown_share) as f32)
                .max(SHORTEST_THUMB)
                .min(track_length);
            (
                length,
                f64::from(track_length - length) * (offset / limit).clamp(0.0, 1.0),
            )
        } else {
            (0.0, 0.0)
        };
        let shift = match axis {
            ThumbAxis::Vertical => Offset { x: 0.0, y: travel },
            ThumbAxis::Horizontal => Offset { x: travel, y: 0.0 },
        };
        if self.elements[thumb].shift != shift {
            self.elements[thumb].shift = shift;
            self.elements[thumb].dirty.insert(Dirty::PAINT);
            self.has_unpainted_changes = true;
        }
        let size = LengthPercentageAuto::LengthPercentage(LengthPercentage {
            pixels: Pixels(length),
            fraction: None,
            tokens: std::borrow::Cow::Borrowed(&[]),
        });
        let declaration = match axis {
            ThumbAxis::Vertical => Declaration::Height(size),
            ThumbAxis::Horizontal => Declaration::Width(size),
        };
        if self.elements[thumb].inline_style.declarations().contains(&declaration) {
            return false;
        }
        self.set_inline(thumb, declaration);
        true
    }
}

/// The axis a thumb moves along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThumbAxis {
    Vertical,
    Horizontal,
}

/// The offset of one axis that brings the extent from `start` to `end` into a viewport of
/// `length` from `port_start` with as little a scroll as it takes.
fn revealing_offset(start: f32, end: f32, port_start: f32, length: f32, offset: f64) -> f64 {
    let (start, end) = (f64::from(start), f64::from(end));
    let visible_start = f64::from(port_start) + offset;
    let visible_end = visible_start + f64::from(length);
    if start < visible_start {
        offset - (visible_start - start)
    } else if end > visible_end {
        offset + (end - visible_end).min(start - visible_start)
    } else {
        offset
    }
}

/// How far an offset lies past the edge a spring takes it back to: the rubber band never pulls
/// content a viewport past its limit, so single precision holds the distance.
fn distance_past(offset: f64, edge: f64) -> f32 {
    (offset - edge) as f32
}

/// The padding box of an element as layout placed it.
fn padding_box(element: &crate::element::Element) -> Rect {
    let border = &element.layout.border;
    let border_box = element.border_box;
    Rect::new(
        border_box.x + border.left,
        border_box.y + border.top,
        border_box.width - border.left - border.right,
        border_box.height - border.top - border.bottom,
    )
}

/// The content box of an element as layout placed it.
fn content_box(element: &crate::element::Element) -> Rect {
    let padding = &element.layout.padding;
    let port = padding_box(element);
    Rect::new(
        port.x + padding.left,
        port.y + padding.top,
        port.width - padding.left - padding.right,
        port.height - padding.top - padding.bottom,
    )
}
