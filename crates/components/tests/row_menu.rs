mod support;

use morok_components::styles::CLASSES;
use morok_components::view::{Mount, SurfaceId, Surfaces};
use morok_components::{KIT_TOKENS, MenuCommand, MenuItem, RowList, RowMenu, STYLESHEETS, StylesheetSource};
use morok_core::{ElementId, Key, Modifiers, OverlayAlignment, OverlaySide, Point, PointerButton, Rect};
use morok_css::{SourceFile, compile_stylesheets, compile_tokens};
use morok_reactive::{Memo, Runtime, Signal};
use morok_style::{Class, StyleSheet};
use support::Stage;

const ROWS: usize = 1_000;
const ROW_HEIGHT: f32 = 44.0;
/// How the application lays out its list of devices and the row of a device, and the rule by
/// which it hides the door of a row.
const APPLICATION_RULES: &str = "
.devices { width: 300px; height: 264px; }
.device-row { display: flex; align-items: center; height: 44px; }
.device-name { flex-grow: 1; }
.device-door { width: 24px; height: 24px; }
.device-door.door-hidden { display: none; }
";

/// The classes the rules of the application name.
#[derive(Clone, Copy)]
struct DeviceClasses {
    list: Class,
    row: Class,
    name: Class,
    door: Class,
    door_hidden: Class,
}

/// The style sheet of the kit with the rules of the application compiled after it.
fn application_style_sheet() -> (StyleSheet, DeviceClasses) {
    let tokens = compile_tokens(&SourceFile::new(KIT_TOKENS.path, KIT_TOKENS.text))
        .unwrap_or_else(|diagnostics| panic!("the tokens of the kit compile:\n{diagnostics}"));
    let mut sources: Vec<SourceFile> = STYLESHEETS
        .iter()
        .map(|StylesheetSource { path, text }| SourceFile::new(*path, *text))
        .collect();
    sources.push(SourceFile::new("devices.css", APPLICATION_RULES));
    let style_sheet = compile_stylesheets(&sources, &tokens)
        .unwrap_or_else(|diagnostics| panic!("the rules of the application compile:\n{diagnostics}"));
    let class = |name: &str| {
        style_sheet
            .class_named(name)
            .unwrap_or_else(|| panic!("the rules name `{name}`"))
    };
    let classes = DeviceClasses {
        list: class("devices"),
        row: class("device-row"),
        name: class("device-name"),
        door: class("device-door"),
        door_hidden: class("door-hidden"),
    };
    (style_sheet, classes)
}

/// The commands chosen, each with the row it was chosen for.
type Chosen = Signal<Vec<(usize, &'static str)>>;

/// The commands of a device: an even row has two with notes, an odd row one, and every tenth
/// row none.
fn device_commands(chosen: Chosen) -> impl Fn(&mut Runtime<Surfaces>, usize) -> Vec<MenuItem> {
    move |_, row| {
        let command = |label: &'static str| {
            MenuCommand::new(label).on_choose(move |runtime| runtime.update(chosen, |chosen| chosen.push((row, label))))
        };
        if row % 10 == 0 {
            Vec::new()
        } else if row % 2 == 0 {
            vec![
                command("Stop")
                    .note("Syncing stops until the device starts it again.")
                    .into(),
                command("Unlink")
                    .note("The device signs out and forgets the account.")
                    .destructive()
                    .into(),
            ]
        } else {
            vec![command("Unlink").destructive().into()]
        }
    }
}

/// Builds the content of a row slot, given the index of the row it shows.
type RowContent = fn(&mut Mount<'_>, Memo<usize>, &RowMenu, DeviceClasses) -> ElementId;

/// The name of a device and its «…», which every seventh row hides.
fn device_row(mount: &mut Mount<'_>, index: Memo<usize>, menu: &RowMenu, classes: DeviceClasses) -> ElementId {
    let runtime = mount.runtime();
    let name = runtime.memo(move |runtime| format!("Device {}", runtime.get(index)));
    let hides_door = runtime.memo(move |runtime| runtime.get(index) % 7 == 0);
    mount
        .element()
        .class(classes.row)
        .children(|mount| {
            let name = mount.text(name).class(classes.name).id();
            let door = mount
                .element()
                .class(classes.door)
                .class_when(classes.door_hidden, hides_door)
                .id();
            menu.door(mount, door, index).accessible_name("More");
            [name, door]
        })
        .id()
}

/// The name of a device alone: the slot names no door.
fn row_without_door(mount: &mut Mount<'_>, index: Memo<usize>, _: &RowMenu, classes: DeviceClasses) -> ElementId {
    let name = mount
        .runtime()
        .memo(move |runtime| format!("Device {}", runtime.get(index)));
    mount
        .element()
        .class(classes.row)
        .children(|mount| [mount.text(name).class(classes.name).id()])
        .id()
}

/// A thousand devices in a view six rows high, with one menu for their rows.
struct Devices {
    stage: Stage,
    /// The element that holds the row slots.
    rows: ElementId,
    open_row: Signal<Option<usize>>,
    chosen: Chosen,
    /// The rows a press or Return opened.
    opened: Signal<Vec<usize>>,
}

impl Devices {
    fn new(row: RowContent) -> Self {
        let (style_sheet, classes) = application_style_sheet();
        let mut stage = Stage::with_style_sheet(style_sheet);
        let open_row = stage.runtime.signal(None);
        let chosen = stage.runtime.signal(Vec::new());
        let opened = stage.runtime.signal(Vec::new());
        let view = stage.mount(move |mount| {
            let menu = RowMenu::new(open_row, device_commands(chosen));
            let doors = menu.clone();
            let view = RowList::new(ROWS, ROW_HEIGHT, move |mount, index| row(mount, index, &doors, classes))
                .on_open(move |runtime, index| runtime.update(opened, |opened| opened.push(index)))
                .row_menu(menu)
                .label("Devices")
                .mount(mount);
            mount.build(view).class(classes.list);
            view
        });
        stage.frame_all();
        stage.frame_all();
        let viewport = stage.children(view)[0];
        let rows = stage.children(viewport)[0];
        Self {
            stage,
            rows,
            open_row,
            chosen,
            opened,
        }
    }

    fn settle(&mut self) {
        self.stage.frame_all();
        self.stage.frame_all();
    }

    fn slots(&self) -> Vec<ElementId> {
        self.stage.children(self.rows)
    }

    /// The element the application built in the slot.
    fn content_of(&self, slot: ElementId) -> ElementId {
        self.stage.children(slot)[0]
    }

    /// The index of the row the slot shows, read from the name of its device.
    fn row_of(&self, slot: ElementId) -> usize {
        let tree = self.stage.tree();
        let name = tree.children(self.content_of(slot))[0];
        tree.text(name)
            .trim_start_matches("Device ")
            .parse()
            .expect("a slot shows the name of a device")
    }

    fn slot_of_row(&self, row: usize) -> ElementId {
        self.slots()
            .into_iter()
            .find(|slot| self.row_of(*slot) == row)
            .unwrap_or_else(|| panic!("a slot shows row {row}"))
    }

    fn name_of_row(&self, row: usize) -> ElementId {
        self.stage.children(self.content_of(self.slot_of_row(row)))[0]
    }

    fn door_of_row(&self, row: usize) -> ElementId {
        self.stage.children(self.content_of(self.slot_of_row(row)))[1]
    }

    /// Whether the slot of the row stands whole in the viewport.
    fn is_in_view(&self, row: usize) -> bool {
        let tree = self.stage.tree();
        let viewport = tree.surface_box(tree.parent(self.rows).expect("the rows lie in the viewport"));
        let slot = tree.surface_box(self.slot_of_row(row));
        slot.y >= viewport.y - 0.5 && slot.bottom() <= viewport.bottom() + 0.5
    }

    fn open_row(&mut self) -> Option<usize> {
        self.stage.runtime.get(self.open_row)
    }

    fn press(&mut self, element: ElementId) {
        self.stage.click(element);
        self.settle();
    }

    /// Clicks the name of the device: the row opens and becomes the row of the keyboard.
    fn click_row(&mut self, row: usize) {
        self.press(self.name_of_row(row));
    }

    /// Presses the secondary button on the name of the device; returns where.
    fn right_click_row(&mut self, row: usize) -> Point {
        let at = self.stage.middle_of(self.name_of_row(row));
        self.stage.click_on(self.stage.surface, PointerButton::Secondary, at);
        self.settle();
        at
    }

    /// Presses ⌃Return; returns whether the list used it.
    fn control_return(&mut self) -> bool {
        let was_used = self.stage.press_key(Key::Enter, Modifiers::CONTROL);
        self.settle();
        was_used
    }

    fn open_by_application(&mut self, row: usize) {
        self.stage.runtime.set(self.open_row, Some(row));
        self.settle();
    }

    fn scroll_by_rows(&mut self, rows: usize) {
        let surface = self.stage.surface;
        self.stage.wheel_on(
            surface,
            Point { x: 100.0, y: 100.0 },
            Point {
                x: 0.0,
                y: rows as f32 * ROW_HEIGHT,
            },
        );
        self.settle();
    }

    /// The menu open over the list, if one is.
    fn menu(&self) -> Option<SurfaceId> {
        let overlays = self.stage.overlays_of(self.stage.surface);
        assert!(overlays.len() <= 1, "one menu is open at the most");
        overlays.first().copied()
    }

    fn open_menu(&self) -> SurfaceId {
        self.menu().expect("a menu is open")
    }

    /// The panel of the menu, inside the box that leaves room for its shadow.
    fn panel_of(&self, menu: SurfaceId) -> ElementId {
        let tree = self.stage.tree_of(menu);
        let frame = tree.children(tree.root())[0];
        tree.children(frame)[0]
    }

    fn lines_of(&self, menu: SurfaceId) -> Vec<ElementId> {
        self.stage.tree_of(menu).children(self.panel_of(menu)).to_vec()
    }

    fn labels_of(&self, menu: SurfaceId) -> Vec<String> {
        let tree = self.stage.tree_of(menu);
        self.lines_of(menu)
            .into_iter()
            .map(|line| tree.text(tree.children(line)[0]).to_owned())
            .collect()
    }

    fn focused_in(&self, menu: SurfaceId) -> Option<ElementId> {
        self.stage.tree_of(menu).focused()
    }

    fn assert_under_door(&self, menu: SurfaceId, door: ElementId) {
        let geometry = self
            .stage
            .surfaces
            .overlay_geometry(menu)
            .expect("the door has a box after the frame");
        assert_eq!(
            geometry.anchor,
            self.stage.tree().surface_box(door),
            "the menu stands under the door"
        );
        assert_eq!(
            (geometry.placement.side, geometry.placement.alignment),
            (OverlaySide::Below, OverlayAlignment::End),
            "the menu stands by the end edge of the door"
        );
    }

    fn assert_nothing_open(&mut self, row: usize, way: &str) {
        assert_eq!(self.open_row(), None, "{way} opens nothing for row {row}");
        assert!(self.menu().is_none(), "{way} shows no menu for row {row}");
    }
}

#[test]
fn a_press_on_the_door_of_a_row_opens_its_commands_under_the_door_by_its_end_edge() {
    let mut devices = Devices::new(device_row);
    let door = devices.door_of_row(3);

    devices.press(door);

    assert_eq!(devices.open_row(), Some(3));
    let menu = devices.open_menu();
    assert_eq!(devices.labels_of(menu), ["Unlink"], "an odd row has one command");
    devices.assert_under_door(menu, door);
    assert_eq!(
        devices.focused_in(menu),
        Some(devices.panel_of(menu)),
        "a menu a press opened highlights nothing"
    );
    assert!(
        devices.stage.runtime.get(devices.opened).is_empty(),
        "a press on the door opens the menu, not the row"
    );

    devices.press(door);

    assert_eq!(
        devices.open_row(),
        None,
        "a press on the door of the open menu closes it"
    );
    assert!(devices.menu().is_none());
}

#[test]
fn after_a_scroll_the_door_of_a_slot_opens_the_commands_of_the_row_it_shows() {
    let mut devices = Devices::new(device_row);
    let slot = devices.slot_of_row(2);

    devices.scroll_by_rows(32);

    assert_eq!(
        devices.row_of(slot),
        34,
        "the slot of row 2 shows row 34 after the scroll"
    );
    assert!(devices.is_in_view(34));
    devices.press(devices.door_of_row(34));

    assert_eq!(devices.open_row(), Some(34));
    let menu = devices.open_menu();
    assert_eq!(
        devices.labels_of(menu),
        ["Stop", "Unlink"],
        "an even row has two commands"
    );
    let tree = devices.stage.tree_of(menu);
    assert!(
        devices
            .lines_of(menu)
            .iter()
            .all(|line| tree.classes(*line).contains(&CLASSES.with_note)),
        "both commands show their notes"
    );
}

#[test]
fn the_right_button_on_a_row_opens_its_commands_where_the_pointer_is() {
    let mut devices = Devices::new(device_row);

    let at = devices.right_click_row(5);

    assert_eq!(devices.open_row(), Some(5));
    let menu = devices.open_menu();
    assert_eq!(devices.labels_of(menu), ["Unlink"]);
    let geometry = devices
        .stage
        .surfaces
        .overlay_geometry(menu)
        .expect("a point is a place at once");
    assert_eq!(geometry.anchor, Rect::new(at.x, at.y, 0.0, 0.0));
    assert_eq!(
        (
            geometry.placement.side,
            geometry.placement.alignment,
            geometry.placement.gap
        ),
        (OverlaySide::Below, OverlayAlignment::Start, 0.0),
        "the top left corner of the menu is where the pointer is"
    );
    assert_eq!(
        devices.focused_in(menu),
        Some(devices.panel_of(menu)),
        "a menu the secondary button opened highlights nothing"
    );
    assert!(
        devices.stage.runtime.get(devices.opened).is_empty(),
        "the right button opens no row"
    );
}

#[test]
fn control_return_opens_the_menu_of_the_keyboard_row_under_its_door_on_its_first_line() {
    let mut devices = Devices::new(device_row);
    devices.click_row(4);

    assert!(devices.control_return(), "the list uses ⌃Return");

    assert_eq!(
        devices.open_row(),
        Some(4),
        "the row a press opened is the row of the keyboard"
    );
    let menu = devices.open_menu();
    let door = devices.door_of_row(4);
    devices.assert_under_door(menu, door);
    assert_eq!(
        devices.focused_in(menu),
        Some(devices.lines_of(menu)[0]),
        "the keyboard opened the menu, so its first line is highlighted after a press too"
    );
}

#[test]
fn a_row_without_commands_or_with_its_door_hidden_opens_nothing_by_any_way() {
    let mut devices = Devices::new(device_row);
    devices.scroll_by_rows(9);
    assert!(
        devices.is_in_view(10) && devices.is_in_view(14),
        "rows 9 to 14 are in view"
    );
    assert!(devices.stage.tree().is_rendered(devices.door_of_row(10)));
    assert!(
        !devices.stage.tree().is_rendered(devices.door_of_row(14)),
        "the rule of the application hides the door of row 14"
    );

    devices.press(devices.door_of_row(10));
    devices.assert_nothing_open(10, "the door");
    devices.stage.accessibility_click(devices.door_of_row(14));
    devices.settle();
    devices.assert_nothing_open(14, "the door");

    for row in [10, 14] {
        devices.right_click_row(row);
        devices.assert_nothing_open(row, "the right button");

        devices.click_row(row);
        assert_eq!(
            devices.stage.runtime.get(devices.opened).last(),
            Some(&row),
            "the press made row {row} the row of the keyboard"
        );
        devices.control_return();
        devices.assert_nothing_open(row, "⌃Return");

        devices.open_by_application(row);
        devices.assert_nothing_open(row, "the application");
    }
    assert!(devices.stage.runtime.get(devices.chosen).is_empty());
}

#[test]
fn a_list_whose_slots_name_no_door_opens_nothing_by_the_right_button() {
    let mut devices = Devices::new(row_without_door);

    devices.right_click_row(5);

    devices.assert_nothing_open(5, "the right button");
}

#[test]
fn the_application_opens_the_menu_of_a_row_under_its_door() {
    let mut devices = Devices::new(device_row);
    devices.click_row(1);

    devices.open_by_application(4);

    let menu = devices.open_menu();
    assert_eq!(devices.labels_of(menu), ["Stop", "Unlink"]);
    devices.assert_under_door(menu, devices.door_of_row(4));
    assert_eq!(
        devices.focused_in(menu),
        Some(devices.panel_of(menu)),
        "a menu opened after a press highlights nothing"
    );
}

#[test]
fn a_chosen_command_runs_for_its_row_and_escape_closes_the_menu() {
    let mut devices = Devices::new(device_row);
    devices.press(devices.door_of_row(4));
    let menu = devices.open_menu();

    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        devices.stage.press_key_on(menu, key);
        devices.settle();
    }

    assert_eq!(devices.stage.runtime.get(devices.chosen), [(4, "Unlink")]);
    devices.assert_nothing_open(4, "a chosen command");

    devices.press(devices.door_of_row(2));
    let menu = devices.open_menu();
    devices.stage.press_key_on(menu, Key::Escape);
    devices.settle();

    devices.assert_nothing_open(2, "Escape");
    assert_eq!(
        devices.stage.runtime.get(devices.chosen),
        [(4, "Unlink")],
        "Escape chooses nothing"
    );
}
