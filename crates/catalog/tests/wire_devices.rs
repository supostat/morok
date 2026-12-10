mod support;

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use morok::core::{ElementId, ElementTree, Point, Rect, Role};
use morok::style::Class;
use morok_catalog::styles::CLASSES;
use morok_catalog::{Catalog, Page, WINDOW_SIZE, WINDOW_TITLE};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSWindow};
use objc2_foundation::NSRect;
use support::{
    AccessibleElement, EventSource, Expectations, KeyStroke, later, raise_without_activating, stop_the_event_loop,
    visible_windows, window_titled,
};

/// Long enough for the window to come on screen and for its first frames to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the frames a press or a key asks for, and for a menu to open or close.
const ONE_CHANGE: Duration = Duration::from_millis(700);
/// Long enough for the window to go into the Dock or come back from it, with its animation.
const AFTER_A_CHANGE: Duration = Duration::from_secs(2);
/// How long the event loop runs at most before the test gives up on its steps.
const DEADLINE: Duration = Duration::from_secs(60);
/// How many presses of Tab may come before the focus reaches the list.
const MOST_TABS: usize = 40;
/// How far, in points, a menu may lie from where its placement puts it.
const PLACEMENT_TOLERANCE: f64 = 1.0;
/// The distance between a door and the menu under it.
const MENU_GAP: f64 = 4.0;
/// Where a press on a row lands: on its name, away from its door.
const PRESS_INTO_ROW: f32 = 80.0;
/// How high a line of a menu of the kit is without a note: `.menu-item` of its stylesheet. An
/// assistive technology finds a line by its label alone and nothing of its note, so the test
/// sees the note by the room it takes under the label.
const LINE_WITHOUT_NOTE: f64 = 26.0;
/// The widest a note of a menu line may be: `.menu-item-note` of the stylesheet of the menu.
const NOTE_MAX_WIDTH: f64 = 260.0;
/// The room beside the note of a line without an icon, on both sides: the border and the
/// padding of `.menu` and the padding of `.menu-item`.
const ROOM_BESIDE_A_NOTE: f64 = 2.0 * (1.0 + 4.0 + 8.0);

const CURRENT: &str = "MacBook Pro";
const FIRST_WORKING: &str = "iPhone";
const SECOND_WORKING: &str = "iPad Air";
const RESTING: &str = "Mac mini";
const NAMES: [&str; 6] = [
    CURRENT,
    FIRST_WORKING,
    SECOND_WORKING,
    RESTING,
    "Office iMac",
    "Windows laptop",
];
const STOPPED: &str = "Stopped just now";

/// Something done to the window of the catalog as the user would do it.
struct VisibilityStep {
    deed: &'static str,
    act: fn(&Stage),
}

const VISIBILITY_STEPS: [VisibilityStep; 4] = [
    VisibilityStep {
        deed: "the window goes into the Dock",
        act: |stage| stage.window.miniaturize(None),
    },
    VisibilityStep {
        deed: "the window comes back from the Dock",
        act: |stage| stage.window.deminiaturize(None),
    },
    VisibilityStep {
        deed: "the catalog is hidden",
        act: |stage| NSApplication::sharedApplication(stage.main_thread).hide(None),
    },
    VisibilityStep {
        deed: "the catalog is shown again",
        act: |stage| NSApplication::sharedApplication(stage.main_thread).unhideWithoutActivation(),
    },
];

/// The plate of a device row and the door of its commands, where the window shows them.
#[derive(Clone, Copy, Debug)]
struct DeviceRow {
    plate: ElementId,
    door: ElementId,
    plate_box: Rect,
    door_box: Rect,
}

/// An element of a menu window as an assistive technology finds it.
#[derive(Debug)]
struct Seen {
    role: Option<String>,
    title: Option<String>,
    frame: NSRect,
}

/// The catalog on its devices page as the test drives it. The steps of minimising and hiding
/// run inside the event loop of `run`, where `AppKit` posts what they set off, each handing the
/// next to the main queue, so the stage is shared.
struct Stage {
    main_thread: MainThreadMarker,
    catalog: Catalog,
    window: Retained<NSWindow>,
    expectations: RefCell<Expectations>,
    next_step: Cell<usize>,
}

impl Stage {
    fn expect(&self, holds: bool, expectation: &str, observed: &str) {
        self.expectations.borrow_mut().expect(holds, expectation, observed);
    }

    fn settle(&self, duration: Duration) {
        self.catalog.application().run_for(duration);
    }

    fn tree<Outcome>(&self, read: impl FnOnce(&ElementTree) -> Outcome) -> Outcome {
        self.catalog.windows()[0].with_tree(|tree| read(tree))
    }

    fn events(&self) -> EventSource {
        EventSource::for_window(self.window.clone(), WINDOW_SIZE)
    }

    /// The window of a menu over the window of the catalog, while one is open.
    fn menu_window(&self) -> Option<Retained<NSWindow>> {
        visible_windows(self.main_thread)
            .into_iter()
            .find(|window| !window.title().to_string().starts_with(WINDOW_TITLE))
    }

    /// The texts of the elements that carry `class`, in document order.
    fn texts_of_class(&self, class: Class) -> Vec<String> {
        self.tree(|tree| {
            elements(tree)
                .into_iter()
                .filter(|element| tree.classes(*element).contains(&class))
                .map(|element| tree.text(element).to_owned())
                .collect()
        })
    }

    /// The names of the devices, in the order of the rows.
    fn names(&self) -> Vec<String> {
        self.texts_of_class(CLASSES.device_name)
    }

    fn row_of(&self, name: &str) -> Option<DeviceRow> {
        self.tree(|tree| {
            let name = elements(tree)
                .into_iter()
                .find(|element| tree.classes(*element).contains(&CLASSES.device_name) && tree.text(*element) == name)?;
            let plate = tree.parent(tree.parent(name)?)?;
            let door = *tree.children(plate).last()?;
            Some(DeviceRow {
                plate,
                door,
                plate_box: tree.surface_box(plate),
                door_box: tree.surface_box(door),
            })
        })
    }

    fn note_of(&self, name: &str) -> Option<String> {
        let row = self.row_of(name)?;
        self.tree(|tree| {
            let texts = tree.children(row.plate)[1];
            let note = *tree.children(texts).last()?;
            Some(tree.text(note).to_owned())
        })
    }

    fn shows_menu_of(&self, row: DeviceRow) -> bool {
        self.tree(|tree| tree.classes(row.plate).contains(&CLASSES.menu_shown))
    }

    /// The button whose label reads `label`.
    fn button_labelled(&self, label: &str) -> Option<ElementId> {
        self.tree(|tree| {
            let text = elements(tree)
                .into_iter()
                .find(|element| tree.role(*element) == Role::Text && tree.text(*element) == label)?;
            tree.parent(text)
        })
    }

    fn focused(&self) -> Option<ElementId> {
        self.tree(ElementTree::focused)
    }

    /// The view of the list of devices, which takes the focus of the list.
    fn list_viewport(&self) -> Option<ElementId> {
        let row = self.row_of(CURRENT)?;
        self.tree(|tree| scroller_around(tree, row.plate))
    }

    /// Presses a key in the window of the open menu and lets the menu answer.
    fn press_in_menu(&self, menu: Retained<NSWindow>, keys: &[KeyStroke]) {
        let events = EventSource::for_window(menu, WINDOW_SIZE);
        for key in keys {
            events.press(*key);
        }
        self.settle(ONE_CHANGE);
    }

    fn expect_under_the_door(&self, seen: &[Seen], row: DeviceRow, opener: &str) {
        let door_corner = self.events().on_screen(Point {
            x: row.door_box.x + row.door_box.width,
            y: row.door_box.bottom(),
        });
        let frame = menu_frame(seen);
        let lies_under = frame.is_some_and(|frame| {
            let (right, top) = (frame.origin.x + frame.size.width, frame.origin.y + frame.size.height);
            (right - door_corner.x).abs() <= PLACEMENT_TOLERANCE
                && (top - (door_corner.y - MENU_GAP)).abs() <= PLACEMENT_TOLERANCE
        });
        self.expect(
            lies_under,
            &format!("{opener} opens the menu under the door of its row, by the end edge"),
            &format!(
                "the menu at {frame:?}, the bottom right corner of the door at ({}, {})",
                door_corner.x, door_corner.y
            ),
        );
    }

    fn the_log_starts_empty(&self) {
        let lines = self.texts_of_class(CLASSES.visibility_line);
        self.expect(
            lines.is_empty() && self.names() == NAMES,
            "the page lists the six devices and logs no change before the user sees one",
            &format!("devices {:?}, log {lines:?}", self.names()),
        );
    }

    fn a_press_on_a_working_row_opens_its_commands_under_its_door(&self) {
        let Some(row) = self.row_of(FIRST_WORKING) else {
            self.expect(false, "the page shows a row for every device", FIRST_WORKING);
            return;
        };
        self.events().click(press_point(row));
        self.settle(ONE_CHANGE);
        let menu = self.menu_window();
        let seen = menu.as_deref().map_or_else(Vec::new, seen_in);
        self.expect(
            lines_of(&seen) == ["Stop", "Unlink"] && every_line_has_a_note(&seen),
            "a press on a working row opens «Stop» and «Unlink» in a window of their own, each with its note",
            &format!("{seen:?}"),
        );
        self.expect(
            menu_frame(&seen).is_some_and(|frame| frame.size.width <= NOTE_MAX_WIDTH + ROOM_BESIDE_A_NOTE),
            "the notes sit under their labels, so the menu is no wider than a note and the room beside it",
            &format!("the menu at {:?}", menu_frame(&seen)),
        );
        self.expect(
            self.shows_menu_of(row),
            "the row whose menu is open is marked",
            "the plate carries no `menu-shown`",
        );
        self.expect_under_the_door(&seen, row, "a press on the row");
        if let Some(menu) = menu {
            self.press_in_menu(menu, &[KeyStroke::ESCAPE]);
        }
        self.expect(
            self.menu_window().is_none() && !self.shows_menu_of(row),
            "Escape closes the menu and the row is no longer marked",
            &format!("menu window open: {}", self.menu_window().is_some()),
        );
    }

    fn the_keyboard_opens_the_menu_of_its_row_on_its_first_line(&self) {
        let events = self.events();
        let Some(viewport) = self.list_viewport() else {
            self.expect(false, "the page shows the list of devices", "no view around the rows");
            return;
        };
        let mut tabs = 0;
        while self.focused() != Some(viewport) && tabs < MOST_TABS {
            events.press(KeyStroke::TAB);
            tabs += 1;
        }
        self.expect(
            self.focused() == Some(viewport),
            "Tab brings the focus to the list of devices",
            &format!("{tabs} presses of Tab"),
        );
        events.press(KeyStroke::HOME);
        events.press(KeyStroke::DOWN);
        self.settle(ONE_CHANGE);
        for (opener, key, name) in [
            ("Return", KeyStroke::RETURN, FIRST_WORKING),
            ("⌃Return", KeyStroke::CONTROL_RETURN, SECOND_WORKING),
        ] {
            events.press(key);
            self.settle(ONE_CHANGE);
            let menu = self.menu_window();
            let seen = menu.as_deref().map_or_else(Vec::new, seen_in);
            if let Some(row) = self.row_of(name) {
                self.expect_under_the_door(&seen, row, opener);
            }
            if let Some(menu) = menu {
                self.press_in_menu(menu, &[KeyStroke::RETURN]);
            }
            let note = self.note_of(name);
            self.expect(
                note.as_deref() == Some(STOPPED) && self.menu_window().is_none(),
                &format!("{opener} opens the menu of the keyboard row on its first line: Return in it chooses «Stop»"),
                &format!(
                    "the note of {name}: {note:?}, a menu window open: {}",
                    self.menu_window().is_some()
                ),
            );
            events.press(KeyStroke::DOWN);
            self.settle(ONE_CHANGE);
        }
    }

    fn the_right_button_opens_unlink_alone_at_the_point_on_a_resting_device(&self) {
        let Some(row) = self.row_of(RESTING) else {
            self.expect(false, "the page shows a row for every device", RESTING);
            return;
        };
        let at = press_point(row);
        self.events().secondary_click(at);
        self.settle(ONE_CHANGE);
        let menu = self.menu_window();
        let seen = menu.as_deref().map_or_else(Vec::new, seen_in);
        let pointer = self.events().on_screen(at);
        let frame = menu_frame(&seen);
        let lies_at_the_point = frame.is_some_and(|frame| {
            (frame.origin.x - pointer.x).abs() <= PLACEMENT_TOLERANCE
                && (frame.origin.y + frame.size.height - pointer.y).abs() <= PLACEMENT_TOLERANCE
        });
        self.expect(
            lines_of(&seen) == ["Unlink"] && every_line_has_a_note(&seen) && lies_at_the_point,
            "the right button on a resting device opens «Unlink» alone with its top left corner at the pointer",
            &format!("{seen:?}, the pointer at ({}, {})", pointer.x, pointer.y),
        );
        if let Some(menu) = menu {
            self.press_in_menu(menu, &[KeyStroke::ESCAPE]);
        }
    }

    fn the_current_device_opens_nothing(&self) {
        let Some(row) = self.row_of(CURRENT) else {
            self.expect(false, "the page shows a row for every device", CURRENT);
            return;
        };
        self.expect(
            !self.tree(|tree| tree.is_rendered(row.door)),
            "the row of the current device shows no door",
            "its door has a box",
        );
        let events = self.events();
        events.click(press_point(row));
        self.settle(ONE_CHANGE);
        let after_a_press = self.menu_window().is_some();
        events.secondary_click(press_point(row));
        self.settle(ONE_CHANGE);
        let after_the_right_button = self.menu_window().is_some();
        self.expect(
            !after_a_press && !after_the_right_button && !self.shows_menu_of(row),
            "neither a press nor the right button opens a menu for the current device",
            &format!("a menu window after a press: {after_a_press}, after the right button: {after_the_right_button}"),
        );
    }

    /// Chooses «Unlink» in the menu a press on the row of `name` opens: the arrow highlights its
    /// first line, and Return chooses it.
    fn ask_to_unlink(&self, name: &str) {
        let Some(row) = self.row_of(name) else {
            self.expect(false, "the page shows a row for every device", name);
            return;
        };
        self.events().click(press_point(row));
        self.settle(ONE_CHANGE);
        match self.menu_window() {
            Some(menu) => self.press_in_menu(menu, &[KeyStroke::DOWN, KeyStroke::RETURN]),
            None => self.expect(false, &format!("a press on {name} opens its menu"), "no menu window"),
        }
    }

    fn unlink_asks_first_and_return_cancels(&self) {
        self.ask_to_unlink(RESTING);
        let question = format!("Unlink “{RESTING}”?");
        let asks = self.shows_text(&question);
        let cancel = self.button_labelled("Cancel");
        self.expect(
            asks && cancel.is_some() && self.focused() == cancel,
            "«Unlink» opens the dialog about the device with focus on «Cancel»",
            &format!(
                "the question shown: {asks}, «Cancel» {cancel:?}, focus on {:?}",
                self.focused()
            ),
        );
        self.events().press(KeyStroke::RETURN);
        self.settle(ONE_CHANGE);
        self.expect(
            self.names() == NAMES && self.button_labelled("Cancel").is_none(),
            "Return cancels: the dialog closes and the device stays",
            &format!("{:?}", self.names()),
        );
    }

    fn tab_and_space_unlink_the_device(&self) {
        self.ask_to_unlink(RESTING);
        let events = self.events();
        events.press(KeyStroke::TAB);
        let unlink = self.button_labelled("Unlink");
        self.expect(
            unlink.is_some() && self.focused() == unlink,
            "Tab moves the focus to the dangerous answer",
            &format!("«Unlink» {unlink:?}, focus on {:?}", self.focused()),
        );
        events.press(KeyStroke::SPACE);
        self.settle(ONE_CHANGE);
        let left: Vec<&str> = NAMES.into_iter().filter(|name| *name != RESTING).collect();
        self.expect(
            self.names() == left,
            "Space on «Unlink» takes the device off the list, one row shorter",
            &format!("{:?}", self.names()),
        );
    }

    fn shows_text(&self, text: &str) -> bool {
        self.tree(|tree| {
            elements(tree)
                .into_iter()
                .any(|element| tree.role(element) == Role::Text && tree.text(element) == text)
        })
    }

    fn take_the_next_visibility_step(self: Rc<Self>) {
        let Some(step) = VISIBILITY_STEPS.get(self.next_step.get()) else {
            self.the_log_lists_what_the_user_saw();
            stop_the_event_loop(self.main_thread);
            return;
        };
        self.next_step.set(self.next_step.get() + 1);
        (step.act)(&self);
        let main_thread = self.main_thread;
        later(
            AFTER_A_CHANGE,
            move || self.take_the_next_visibility_step(),
            main_thread,
        );
    }

    fn the_log_lists_what_the_user_saw(&self) {
        let lines = self.texts_of_class(CLASSES.visibility_line);
        let deeds: Vec<&str> = VISIBILITY_STEPS.iter().map(|step| step.deed).collect();
        let newest_first: Vec<String> = ["Shown", "Hidden", "Shown", "Miniaturized"]
            .into_iter()
            .map(|seen| format!("{WINDOW_TITLE}: {seen}"))
            .collect();
        self.expect(
            lines == newest_first,
            &format!(
                "after {}, the log lists Miniaturized, Shown, Hidden and Shown, newest first",
                deeds.join(", ")
            ),
            &format!("{lines:?}"),
        );
    }
}

/// A point on the name of the row, away from its door.
fn press_point(row: DeviceRow) -> Point {
    Point {
        x: row.plate_box.x + PRESS_INTO_ROW,
        y: row.plate_box.y + row.plate_box.height / 2.0,
    }
}

/// The elements of a menu window, as an assistive technology finds them.
fn seen_in(menu: &NSWindow) -> Vec<Seen> {
    let view = menu.contentView().expect("an overlay window shows its surface");
    AccessibleElement::of_view(view)
        .descendants()
        .into_iter()
        .map(|element| Seen {
            role: element.role(),
            title: element.title(),
            frame: element.frame(),
        })
        .collect()
}

fn menu_lines(seen: &[Seen]) -> impl Iterator<Item = &Seen> {
    seen.iter()
        .filter(|element| element.role.as_deref() == Some("AXMenuItem"))
}

/// The labels of the lines of the menu, in alphabetical order.
fn lines_of(seen: &[Seen]) -> Vec<String> {
    let mut lines: Vec<String> = menu_lines(seen).filter_map(|line| line.title.clone()).collect();
    lines.sort();
    lines
}

fn every_line_has_a_note(seen: &[Seen]) -> bool {
    menu_lines(seen).all(|line| line.frame.size.height > LINE_WITHOUT_NOTE)
}

fn menu_frame(seen: &[Seen]) -> Option<NSRect> {
    seen.iter()
        .find(|element| element.role.as_deref() == Some("AXMenu"))
        .map(|element| element.frame)
}

/// The elements of the tree in document order.
fn elements(tree: &ElementTree) -> Vec<ElementId> {
    let mut found = Vec::new();
    let mut unvisited = vec![tree.root()];
    while let Some(element) = unvisited.pop() {
        found.push(element);
        unvisited.extend(tree.children(element).iter().rev());
    }
    found
}

fn scroller_around(tree: &ElementTree, element: ElementId) -> Option<ElementId> {
    let mut around = tree.parent(element);
    while let Some(ancestor) = around {
        if tree.role(ancestor) == Role::Scroll {
            return Some(ancestor);
        }
        around = tree.parent(ancestor);
    }
    None
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("a test that opens windows runs on the main thread");
    let catalog = Catalog::launch(Page::Devices).expect("this Mac runs Metal 4");
    let Some(window) = window_titled(main_thread, WINDOW_TITLE) else {
        let mut expectations = Expectations::default();
        expectations.expect(false, "the catalog opens its window", WINDOW_TITLE);
        return expectations.report("wire devices");
    };
    raise_without_activating(&window);
    let stage = Rc::new(Stage {
        main_thread,
        catalog,
        window,
        expectations: RefCell::default(),
        next_step: Cell::new(0),
    });
    stage.settle(SETTLING);

    stage.the_log_starts_empty();
    stage.a_press_on_a_working_row_opens_its_commands_under_its_door();
    stage.the_keyboard_opens_the_menu_of_its_row_on_its_first_line();
    stage.the_right_button_opens_unlink_alone_at_the_point_on_a_resting_device();
    stage.the_current_device_opens_nothing();
    stage.unlink_asks_first_and_return_cancels();
    stage.tab_and_space_unlink_the_device();

    let stepping = Rc::clone(&stage);
    stage
        .catalog
        .application()
        .defer(move || stepping.take_the_next_visibility_step());
    let giving_up = Rc::clone(&stage);
    later(
        DEADLINE,
        move || {
            giving_up.expect(false, "the steps of the test finish", "the deadline came first");
            stop_the_event_loop(giving_up.main_thread);
        },
        main_thread,
    );
    stage.catalog.run();

    stage.expectations.take().report("wire devices")
}
