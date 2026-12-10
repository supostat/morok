use std::cell::RefCell;
use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;

use morok_core::accesskit::Role as AccessibleRole;
use morok_core::{
    AccessibilityAction, AccessibleActions, AccessibleItem, ElementId, Focusability, Key, KeyEvent, KeyPhase,
    Modifiers, PointerEventKind, Propagation,
};
use morok_reactive::{Memo, Runtime, Signal};
use morok_style::States;

use crate::context_menu::opens_menu;
use crate::row_menu::RowMenu;
use crate::scroll_frame::ScrollFrame;
use crate::view::{ElementEvent, Mount, Property, ScrollArea, Surfaces};
use crate::virtual_rows::VirtualRows;

/// Builds the content of a row slot, given the index of the row the slot shows.
type RowContent = dyn Fn(&mut Mount<'_>, Memo<usize>) -> ElementId;
/// Opens the row of the index.
type OpenHandler = Rc<RefCell<dyn FnMut(&mut Runtime<Surfaces>, usize)>>;

/// Rows the application composes, as many as there may be: only the rows the viewport shows
/// have elements, each slot built once and moved from row to row as the list scrolls. A press
/// or Return opens a row; no row is ever selected. The list is one tab stop, and the keys move
/// the row the keyboard is on: ↑ and ↓ by a row, Home and End to the ends, Page Up and Page Down
/// by the rows the viewport holds less one, the list scrolling to keep that row in view.
///
/// The row the keyboard is on carries `:focus-visible` while the list has the focus of the
/// keyboard, so the stylesheet of the application draws the ring on its row. A press of the
/// pointer gives the list the focus without the ring, and the next key brings the ring back.
///
/// A list with a [`row_menu`](Self::row_menu) opens the menu of a row by the right button and
/// by ⌃Return, besides the door the content of its slot shows.
pub struct RowList {
    count: Property<usize>,
    row_height: f32,
    row: Box<RowContent>,
    on_open: OpenHandler,
    label: Property<String>,
    row_menu: Option<RowMenu>,
}

impl RowList {
    /// A list of `count` rows `row_height` pixels high: the application keeps the height equal
    /// to the row token of its stylesheet. `row` builds the content of a row slot once, given
    /// the index of the row the slot shows, and reads the index as the slot moves to another
    /// row. The element it returns takes the presses of the row and its role: a handler of its
    /// own on that element gives way to the list's, while an element inside it handles its own
    /// presses first.
    pub fn new(
        count: impl Into<Property<usize>>,
        row_height: f32,
        row: impl Fn(&mut Mount<'_>, Memo<usize>) -> ElementId + 'static,
    ) -> Self {
        Self {
            count: count.into(),
            row_height,
            row: Box::new(row),
            on_open: Rc::new(RefCell::new(|_: &mut Runtime<Surfaces>, _: usize| {})),
            label: Property::Fixed(String::new()),
            row_menu: None,
        }
    }

    /// Names what runs when the user opens a row, with its index: a press of the row, Return
    /// on the row the keyboard is on, or the default action an assistive technology asks of it.
    #[must_use]
    pub fn on_open(mut self, handler: impl FnMut(&mut Runtime<Surfaces>, usize) + 'static) -> Self {
        self.on_open = Rc::new(RefCell::new(handler));
        self
    }

    /// What an assistive technology calls the list.
    #[must_use]
    pub fn label(mut self, label: impl Into<Property<String>>) -> Self {
        self.label = label.into();
        self
    }

    /// Gives the rows the menu of `menu`: the right button on a row opens the menu of that row
    /// with its top left corner at the pointer, and ⌃Return opens the menu of the row the
    /// keyboard is on under its door. The content of a slot names the door of its row with
    /// [`RowMenu::door`].
    #[must_use]
    pub fn row_menu(mut self, menu: RowMenu) -> Self {
        self.row_menu = Some(menu);
        self
    }

    /// Builds the list: a view whose content scrolls, with a row slot for each row in view.
    pub fn mount(self, mount: &mut Mount<'_>) -> ElementId {
        let Self {
            count,
            row_height,
            row,
            on_open,
            label,
            row_menu,
        } = self;
        let runtime = mount.runtime();
        let count = runtime.memo(move |runtime| count.get(runtime));
        let traveled_row = runtime.signal(0);
        let keyboard_row = runtime.memo(move |runtime| {
            let last = runtime.get(count).saturating_sub(1);
            runtime.get(traveled_row).min(last)
        });
        let rows = mount.element().id();
        let frame = ScrollFrame::mount(mount, rows);
        let list_states = mount.follow_states(frame.viewport);
        let view = VirtualRows::of_frame(mount, frame, row_height, 0.0);
        if let Some(menu) = &row_menu {
            menu.attach(mount, frame.view);
        }
        let row_opener = Rc::clone(&on_open);
        let slot_menu = row_menu.clone();
        view.fill(mount, rows, count.into(), move |mount, index| {
            let content = row(mount, index);
            let runtime = mount.runtime();
            let item = runtime.memo(move |runtime| AccessibleItem {
                position_in_set: Some(runtime.get(index) + 1),
                size_of_set: Some(runtime.get(count)),
                ..AccessibleItem::default()
            });
            let shows_ring = runtime.memo(move |runtime| {
                runtime.get(list_states).contains(States::FOCUS_VISIBLE)
                    && runtime.get(index) == runtime.get(keyboard_row)
            });
            let on_open = Rc::clone(&row_opener);
            let row_menu = slot_menu.clone();
            mount
                .build(content)
                .state(States::FOCUS_VISIBLE, shows_ring)
                .accessible_role(AccessibleRole::ListItem)
                .accessible_item(item)
                .accessible_actions(AccessibleActions::CLICK)
                .on_event(move |runtime, event| {
                    if let (ElementEvent::Pointer(pointer), Some(menu)) = (event, &row_menu)
                        && opens_menu(pointer.kind)
                    {
                        let index = runtime.get(index);
                        menu.open_at(runtime, index, pointer.position);
                        return Propagation::Stop;
                    }
                    let opens = match event {
                        ElementEvent::Pointer(pointer) => is_single_click(pointer.kind),
                        ElementEvent::Accessibility(AccessibilityAction::Click) => true,
                        _ => false,
                    };
                    if !opens {
                        return Propagation::Continue;
                    }
                    let index = runtime.get(index);
                    runtime.set(traveled_row, index);
                    (on_open.borrow_mut())(runtime, index);
                    Propagation::Stop
                });
            content
        });
        let travel = Travel {
            count,
            row_height,
            traveled_row,
            keyboard_row,
            area: view.area,
            on_open,
            row_menu,
        };
        mount
            .build(frame.viewport)
            .focusable(Focusability::TabStop)
            .accessible_role(AccessibleRole::List)
            .accessible_name(label)
            .on_event(move |runtime, event| match event {
                ElementEvent::Key(key) => travel.key(runtime, key),
                _ => Propagation::Continue,
            });
        view.keep_in_view(mount, keyboard_row);
        frame.view
    }
}

/// What the keys of a list do to the row the keyboard is on.
struct Travel {
    count: Memo<usize>,
    row_height: f32,
    /// The row the keys and the presses moved to last.
    traveled_row: Signal<usize>,
    /// That row, kept among the rows the list has.
    keyboard_row: Memo<usize>,
    area: Signal<ScrollArea>,
    on_open: OpenHandler,
    row_menu: Option<RowMenu>,
}

impl Travel {
    fn key(&self, runtime: &mut Runtime<Surfaces>, key: &KeyEvent) -> Propagation {
        let count = runtime.get(self.count);
        if key.phase != KeyPhase::Pressed || count == 0 {
            return Propagation::Continue;
        }
        let now = runtime.get(self.keyboard_row);
        if let Some(menu) = &self.row_menu
            && opens_row_menu(key)
        {
            menu.open_by_keyboard(runtime, now);
            return Propagation::Stop;
        }
        if key.modifiers != Modifiers::NONE {
            return Propagation::Continue;
        }
        let last = count - 1;
        let moved_to = match key.key {
            Key::ArrowDown => (now + 1).min(last),
            Key::ArrowUp => now.saturating_sub(1),
            Key::Home => 0,
            Key::End => last,
            Key::PageDown => (now + self.page(runtime)).min(last),
            Key::PageUp => now.saturating_sub(self.page(runtime)),
            Key::Enter if !key.is_repeat => {
                (self.on_open.borrow_mut())(runtime, now);
                return Propagation::Stop;
            }
            _ => return Propagation::Continue,
        };
        runtime.set(self.traveled_row, moved_to);
        Propagation::Stop
    }

    /// How many rows Page Up and Page Down move by: the rows the viewport holds whole, less the
    /// one that stays in view, and one at the least.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a viewport is far below the largest count of rows and not negative"
    )]
    fn page(&self, runtime: &mut Runtime<Surfaces>) -> usize {
        let height = runtime.get(self.area).viewport.height;
        let whole_rows = (height / self.row_height).floor() as usize;
        whole_rows.saturating_sub(1).max(1)
    }
}

/// Whether the key is ⌃Return, which opens the menu of the row the keyboard is on.
fn opens_row_menu(key: &KeyEvent) -> bool {
    key.key == Key::Enter && key.modifiers == Modifiers::CONTROL && !key.is_repeat
}

/// Whether the primary button went down and up over the element once: the second click of a
/// double click opens nothing again.
fn is_single_click(kind: PointerEventKind) -> bool {
    matches!(kind, PointerEventKind::Clicked { click_count: 1 })
}

impl Debug for RowList {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("RowList")
            .field("count", &self.count)
            .field("row_height", &self.row_height)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}
