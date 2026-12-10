use std::cell::{Cell, RefCell};
use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;

use morok_core::accesskit::Role as AccessibleRole;
use morok_core::{
    AccessibilityAction, AccessibleActions, ElementId, ElementTree, OverlayAlignment, OverlayPlacement, Point,
    PointerEventKind, Propagation,
};
use morok_reactive::{Memo, Runtime, Signal};

use crate::context_menu::AT_POINTER;
use crate::menu::UNDER_ANCHOR;
use crate::menu_closer::MenuCloser;
use crate::menu_item::MenuItem;
use crate::menu_panel::MenuPanel;
use crate::overlay_presence::show_overlay_for;
use crate::row_door::RowDoor;
use crate::row_menu_request::RowMenuRequest;
use crate::view::{ElementBuilder, ElementEvent, Mount, Overlay, OverlayAnchor, OverlayInteraction, Surfaces};

/// Builds the lines of the menu of the row of the index.
type RowCommands = dyn Fn(&mut Runtime<Surfaces>, usize) -> Vec<MenuItem>;

/// One menu for the rows of a [`RowList`](crate::RowList), each row with commands of its own:
/// the lines are built for a row each time the menu opens for it, so a slot that moved to
/// another row opens the commands of the row it shows. It is the menu the kit draws, as
/// [`Menu`](crate::Menu) is.
///
/// A row has a menu when it has commands and its slot shows a door for it: an element the
/// content of the slot names with [`door`](Self::door), that the stylesheet of the application
/// does not hide for that row. A press on the door opens the menu under it by its end edge; the
/// list opens it by the right button and by ⌃Return
/// ([`RowList::row_menu`](crate::RowList::row_menu)), and the application by writing a row to
/// the signal of the open row, under the door of that row. For a row without a menu none of
/// them opens anything, and the signal goes back to none. Choosing a command, a press outside
/// the menu and Escape write none.
#[derive(Clone)]
pub struct RowMenu {
    open_row: Signal<Option<usize>>,
    commands: Rc<RowCommands>,
    doors: Rc<RefCell<Vec<RowDoor>>>,
    /// How the user asked for the menu last, until the menu takes it on opening.
    requested: Rc<Cell<Option<RowMenuRequest>>>,
    /// Whether a list took the menu.
    is_attached: Rc<Cell<bool>>,
}

impl RowMenu {
    /// A menu for the rows of a list, open for the row `open_row` holds. `commands` builds the
    /// lines of the menu of a row, given its index: it is asked each time the menu is to open
    /// for a row, to learn whether the row has any, and again for the lines the menu shows.
    pub fn new(
        open_row: Signal<Option<usize>>,
        commands: impl Fn(&mut Runtime<Surfaces>, usize) -> Vec<MenuItem> + 'static,
    ) -> Self {
        Self {
            open_row,
            commands: Rc::new(commands),
            doors: Rc::new(RefCell::new(Vec::new())),
            requested: Rc::new(Cell::new(None)),
            is_attached: Rc::new(Cell::new(false)),
        }
    }

    /// Makes `element`, which the content of a row slot built, the door of the menu of the row
    /// `row` names as the slot moves: a press on it, or the default action an assistive
    /// technology asks of it, opens the menu of that row under it, and closes the menu when it
    /// is open for that row. For an assistive technology the door is a button; the builder it
    /// returns is there for the application to name it.
    ///
    /// # Panics
    ///
    /// When the menu was not given to the list with [`RowList::row_menu`](crate::RowList::row_menu).
    pub fn door<'built, 'mount>(
        &self,
        mount: &'built mut Mount<'mount>,
        element: ElementId,
        row: Memo<usize>,
    ) -> ElementBuilder<'built, 'mount> {
        assert!(
            self.is_attached.get(),
            "a door opens the menu of a list that took it by `RowList::row_menu`"
        );
        self.doors.borrow_mut().push(RowDoor { element, row });
        let menu = self.clone();
        let mut door = mount.build(element);
        door.accessible_role(AccessibleRole::Button)
            .accessible_actions(AccessibleActions::CLICK)
            .on_event(move |runtime, event| {
                if !presses_door(event) {
                    return Propagation::Continue;
                }
                let row = runtime.get(row);
                menu.toggle(runtime, row);
                Propagation::Stop
            });
        door
    }

    /// Shows the menu over the surface of `mount` while the signal holds a row with a menu,
    /// in an overlay that belongs to `list`.
    ///
    /// # Panics
    ///
    /// When another list took the menu.
    pub(crate) fn attach(&self, mount: &mut Mount<'_>, list: ElementId) {
        assert!(!self.is_attached.replace(true), "a row menu belongs to one list");
        let open_row = self.open_row;
        let shown = mount.runtime().signal(None);
        let menu = self.clone();
        mount.effect(move |runtime, tree| {
            let requested = menu.requested.take();
            let opened = runtime
                .get(open_row)
                .and_then(|row| runtime.untracked(|runtime| menu.opened_menu(runtime, tree, row, requested)));
            if opened.is_none() && runtime.untracked(|runtime| runtime.get(open_row)).is_some() {
                runtime.set(open_row, None);
            }
            if runtime.untracked(|runtime| runtime.get(shown)) != opened {
                runtime.set(shown, opened);
            }
        });
        let close: MenuCloser = Rc::new(move |runtime| runtime.set(open_row, None));
        let dismissed = Rc::clone(&close);
        let commands = Rc::clone(&self.commands);
        show_overlay_for(
            mount,
            list,
            shown,
            move |_, opened: &OpenedMenu| {
                let dismissed = Rc::clone(&dismissed);
                Overlay {
                    anchor: opened.anchor,
                    placement: opened.placement(),
                    interaction: OverlayInteraction::Interactive {
                        on_dismiss: Box::new(move |runtime| dismissed(runtime)),
                    },
                }
            },
            move |mount, _| {
                let opened = mount
                    .runtime()
                    .get(shown)
                    .expect("the overlay opens for a row whose menu is shown");
                let highlights_first = opened.is_asked_by_keyboard || mount.is_opened_from_keyboard();
                MenuPanel {
                    items: commands(mount.runtime(), opened.row).into(),
                    label: String::new(),
                    close_all: Rc::clone(&close),
                    close_submenu: None,
                    highlights_first,
                }
                .mount(mount)
            },
        );
    }

    /// The secondary button went down on the row at `at`, a point of the surface.
    pub(crate) fn open_at(&self, runtime: &mut Runtime<Surfaces>, row: usize, at: Point) {
        self.request(runtime, RowMenuRequest::AtPoint { row, at });
    }

    /// ⌃Return on the row the keyboard is on.
    pub(crate) fn open_by_keyboard(&self, runtime: &mut Runtime<Surfaces>, row: usize) {
        self.request(runtime, RowMenuRequest::ByKeyboard { row });
    }

    fn request(&self, runtime: &mut Runtime<Surfaces>, request: RowMenuRequest) {
        self.requested.set(Some(request));
        runtime.set(self.open_row, Some(request.row()));
    }

    fn toggle(&self, runtime: &mut Runtime<Surfaces>, row: usize) {
        let is_open_for_row = runtime.get(self.open_row) == Some(row);
        runtime.set(self.open_row, (!is_open_for_row).then_some(row));
    }

    /// The menu of the row as it is to open, `requested` telling how the user asked for it;
    /// none when the row has no menu.
    fn opened_menu(
        &self,
        runtime: &mut Runtime<Surfaces>,
        tree: &ElementTree,
        row: usize,
        requested: Option<RowMenuRequest>,
    ) -> Option<OpenedMenu> {
        let door = self.shown_door_of(runtime, tree, row)?;
        if !self.has_commands(runtime, row) {
            return None;
        }
        let requested = requested.filter(|requested| requested.row() == row);
        let anchor = match requested {
            Some(RowMenuRequest::AtPoint { at, .. }) => OverlayAnchor::Point(at),
            _ => OverlayAnchor::Element(door),
        };
        Some(OpenedMenu {
            row,
            anchor,
            is_asked_by_keyboard: matches!(requested, Some(RowMenuRequest::ByKeyboard { .. })),
        })
    }

    /// The door the slot of the row shows, when the last style stage gave it a box.
    fn shown_door_of(&self, runtime: &mut Runtime<Surfaces>, tree: &ElementTree, row: usize) -> Option<ElementId> {
        let mut doors = self.doors.borrow_mut();
        // A slot that went took its door and the index it read with it.
        doors.retain(|door| tree.contains(door.element));
        doors
            .iter()
            .find(|door| runtime.get(door.row) == row)
            .map(|door| door.element)
            .filter(|door| tree.is_rendered(*door))
    }

    /// Whether the row has commands. The lines are built in a scope of their own and dropped
    /// with it: the menu builds its own when it opens.
    fn has_commands(&self, runtime: &mut Runtime<Surfaces>, row: usize) -> bool {
        let mut has_commands = false;
        let scope = runtime.scope(|runtime| has_commands = !(self.commands)(runtime, row).is_empty());
        runtime.dispose(scope);
        has_commands
    }
}

/// Whether the event presses a door: a click, or the default action of an assistive
/// technology.
fn presses_door(event: &ElementEvent<'_>) -> bool {
    match event {
        ElementEvent::Pointer(pointer) => matches!(pointer.kind, PointerEventKind::Clicked { .. }),
        ElementEvent::Accessibility(action) => *action == AccessibilityAction::Click,
        _ => false,
    }
}

impl Debug for RowMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("RowMenu")
            .field("open_row", &self.open_row)
            .finish_non_exhaustive()
    }
}

/// The menu of a row as it is shown: the overlay opens anew when any of it changes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct OpenedMenu {
    row: usize,
    anchor: OverlayAnchor,
    /// Whether ⌃Return asked for the menu: a key with ⌃ does not count as work by the keyboard
    /// on the surface, yet the keyboard opened the menu.
    is_asked_by_keyboard: bool,
}

impl OpenedMenu {
    /// Under the door by its end edge, as under a «…» at the end of a row, or with the top left
    /// corner at the point the secondary button went down.
    fn placement(&self) -> OverlayPlacement {
        match self.anchor {
            OverlayAnchor::Element(_) => OverlayPlacement {
                alignment: OverlayAlignment::End,
                ..UNDER_ANCHOR
            },
            OverlayAnchor::Point(_) => AT_POINTER,
        }
    }
}
