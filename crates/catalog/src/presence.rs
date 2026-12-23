use std::cell::RefCell;

use morok::components::{Button, TextField};
use morok::core::{IconId, Point, Size};
use morok::{
    Application, Display, DockPresence, Panel, PanelLevel, PanelOptions, PanelSpaces, StatusItem, TitleBar, Window,
    WindowOptions,
};

use crate::catalog::CatalogLink;
use crate::page_layout::{note, page};
use crate::styles::CLASSES;

/// The size of the panel of the search field.
pub const SEARCH_PANEL_SIZE: Size = Size {
    width: 560.0,
    height: 64.0,
};
/// The size of the panel the status item opens under itself.
pub const ITEM_PANEL_SIZE: Size = Size {
    width: 300.0,
    height: 112.0,
};
/// The title of the window that runs its content under its title bar.
pub const UNDER_TITLE_WINDOW_TITLE: &str = "Under its title";
const UNDER_TITLE_WINDOW_SIZE: Size = Size {
    width: 640.0,
    height: 420.0,
};
/// The title of the status item beside its icon.
const STATUS_ITEM_TITLE: &str = "MOROK";
/// How far below the top of the visible part of its display the search panel opens, as a part
/// of the height of that part.
const SEARCH_PANEL_DROP: f32 = 0.2;

/// What the page Presence shows beyond the windows of the catalog: a panel with a search field,
/// the status item while the catalog lives in the menu bar alone with the panel it opens, and a
/// window that runs its content under its title bar. Opening one again replaces the one before.
#[derive(Debug)]
pub(crate) struct Presence {
    status_icon: IconId,
    search_panel: RefCell<Option<Panel>>,
    status_item: RefCell<Option<StatusItem>>,
    item_panel: RefCell<Option<Panel>>,
    window_under_title: RefCell<Option<Window>>,
}

impl Presence {
    /// Nothing shown yet; the status item will show `status_icon`.
    pub(crate) fn new(status_icon: IconId) -> Self {
        Self {
            status_icon,
            search_panel: RefCell::new(None),
            status_item: RefCell::new(None),
            item_panel: RefCell::new(None),
            window_under_title: RefCell::new(None),
        }
    }

    /// Opens a search field in a panel at the top centre of the visible part of the display the
    /// pointer is on. The panel closes once it loses the keyboard, at once: a later turn could
    /// find the panel opened in its place.
    pub(crate) fn open_search_panel(&self, application: &Application, catalog: &CatalogLink) {
        drop(self.search_panel.take());
        let Some(display) = display_with_pointer(application) else {
            return;
        };
        let options = PanelOptions {
            content_size: SEARCH_PANEL_SIZE,
            top_left: Point {
                x: display.visible.x + (display.visible.width - SEARCH_PANEL_SIZE.width) / 2.0,
                y: display.visible.y + display.visible.height * SEARCH_PANEL_DROP,
            },
            level: PanelLevel::Floating,
            spaces: PanelSpaces::EveryDesktop,
        };
        let panel = application.open_panel(&options, |mount| {
            let query = mount.runtime().signal(String::new());
            mount
                .element()
                .class(CLASSES.presence_panel)
                .children(|mount| [TextField::new(query).placeholder("Search the catalog").mount(mount)])
                .id()
        });
        let closing = catalog.clone();
        panel.on_focus_lost(move || closing.with_presence(|presence| drop(presence.search_panel.take())));
        *self.search_panel.borrow_mut() = Some(panel);
    }

    /// Leaves the Dock for the menu bar, where the status item of the catalog opens a panel
    /// under itself on a click.
    pub(crate) fn leave_the_dock(&self, application: &Application, catalog: &CatalogLink) {
        drop(self.status_item.take());
        let item = application.show_status_item(self.status_icon, STATUS_ITEM_TITLE);
        let opening = catalog.clone();
        item.on_click(move || opening.change_presence(Self::open_item_panel));
        *self.status_item.borrow_mut() = Some(item);
        application.set_dock_presence(DockPresence::MenuBarOnly);
    }

    /// Comes back to the Dock and to the front, and takes the status item and its panel away.
    pub(crate) fn come_back_to_the_dock(&self, application: &Application) {
        drop(self.item_panel.take());
        drop(self.status_item.take());
        application.set_dock_presence(DockPresence::Shown);
        application.activate();
    }

    /// Opens a window whose page starts at the top of the window, under its title bar.
    pub(crate) fn open_window_under_title(&self, application: &Application) {
        drop(self.window_under_title.take());
        let options = WindowOptions {
            title: String::from(UNDER_TITLE_WINDOW_TITLE),
            content_size: UNDER_TITLE_WINDOW_SIZE,
            blur_behind: false,
            title_bar: TitleBar::UnderContent,
        };
        let window = application.open_window(&options, |mount| {
            let shown = page(mount, UNDER_TITLE_WINDOW_TITLE, |mount| {
                [note(
                    mount,
                    "The surface takes the whole window, and the title bar lies over its top.",
                )]
            });
            mount.build(shown).class(CLASSES.presence_under_title_bar);
            shown
        });
        *self.window_under_title.borrow_mut() = Some(window);
    }

    /// Opens a panel under the status item, from where the catalog comes back to the Dock. The
    /// click may come after the catalog took the item away, and then nothing opens.
    fn open_item_panel(&self, application: &Application, catalog: &CatalogLink) {
        drop(self.item_panel.take());
        let Some(item_frame) = self.status_item.borrow().as_ref().map(StatusItem::frame) else {
            return;
        };
        let options = PanelOptions {
            content_size: ITEM_PANEL_SIZE,
            top_left: Point {
                x: item_frame.x,
                y: item_frame.y + item_frame.height,
            },
            level: PanelLevel::Floating,
            spaces: PanelSpaces::EveryDesktop,
        };
        let returning = catalog.clone();
        let panel = application.open_panel(&options, |mount| {
            mount
                .element()
                .class(CLASSES.presence_panel)
                .children(|mount| {
                    [
                        note(mount, "The catalog lives in the menu bar."),
                        Button::new("Back to the Dock")
                            .on_press(move |_| {
                                returning.change_presence(|presence, application, _| {
                                    presence.come_back_to_the_dock(application);
                                });
                            })
                            .mount(mount),
                    ]
                })
                .id()
        });
        let closing = catalog.clone();
        panel.on_focus_lost(move || closing.with_presence(|presence| drop(presence.item_panel.take())));
        *self.item_panel.borrow_mut() = Some(panel);
    }
}

/// The display the pointer is on, or the main display when the system puts the pointer on
/// none; none on a Mac without a display.
fn display_with_pointer(application: &Application) -> Option<Display> {
    let displays = application.displays();
    displays
        .iter()
        .find(|display| display.has_pointer)
        .or_else(|| displays.first())
        .copied()
}
