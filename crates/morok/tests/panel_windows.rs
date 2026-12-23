mod support;

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use morok::components::view::Mount;
use morok::components::{Button, TextField};
use morok::core::{ElementId, Point, Rect, Size};
use morok::{Application, Display, Panel, PanelLevel, PanelOptions, PanelSpaces, Styles};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSFloatingWindowLevel, NSRunningApplication, NSScreen, NSStatusWindowLevel, NSWindow,
    NSWindowCollectionBehavior,
};
use support::{EventSource, Expectations};

const SEARCH_SIZE: Size = Size {
    width: 480.0,
    height: 120.0,
};
const SEARCH_TOP_LEFT: Point = Point { x: 200.0, y: 150.0 };
const INDICATOR_SIZE: Size = Size {
    width: 320.0,
    height: 80.0,
};
/// A corner between whole points, where the indicator is asked to open.
const INDICATOR_TOP_LEFT: Point = Point { x: 260.4, y: 320.6 };
const INDICATOR_OPENED_AT: Point = Point { x: 260.0, y: 321.0 };
const MOVED_TOP_LEFT: Point = Point { x: 240.0, y: 180.0 };
const SMALLER_SIZE: Size = Size {
    width: 360.0,
    height: 90.0,
};
/// What the letters c, a and b type, by their virtual key codes.
const LETTERS: [(u16, &str); 3] = [(8, "c"), (0, "a"), (11, "b")];
/// Long enough for a panel to come on screen and draw.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the application to take in one change.
const ONE_CHANGE: Duration = Duration::from_millis(400);

/// A panel of the test, the window of the system it opened, and how often it was told of the
/// focus lost.
struct OpenedPanel {
    panel: Panel,
    native: Retained<NSWindow>,
    focus_losses: Rc<Cell<usize>>,
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("the test runs on the main thread");
    let application = Application::new(Styles::of_kit()).expect("the renderer is created");
    let mut expectations = Expectations::default();
    check_the_displays(&application.displays(), &mut expectations);

    application.run_for(SETTLING);
    let was_active = NSRunningApplication::currentApplication().isActive();
    let typed = application.update(|runtime| runtime.signal(String::new()));
    let field = Rc::new(Cell::new(None::<ElementId>));
    let mounted_field = Rc::clone(&field);
    let search_options = PanelOptions {
        content_size: SEARCH_SIZE,
        top_left: SEARCH_TOP_LEFT,
        level: PanelLevel::Floating,
        spaces: PanelSpaces::EveryDesktop,
    };
    let Some(search) = open(&application, &search_options, main_thread, move |mount| {
        let element = TextField::new(typed).placeholder("Search").mount(mount);
        mounted_field.set(Some(element));
        element
    }) else {
        expectations.expect(false, "the panel opens its window", "no new window of the application");
        return expectations.report("panel windows");
    };
    application.run_for(SETTLING);
    check_the_opened_panel(&search, was_active, main_thread, &mut expectations);

    type_into_the_field(&application, &search, field.get(), &mut expectations);
    let letters: String = LETTERS.iter().map(|(_, letter)| *letter).collect();
    let field_holds = application.update(|runtime| runtime.get(typed));
    expectations.expect(
        field_holds == letters,
        "letters pressed into the panel reach the text field focused in it",
        &format!("the field holds {field_holds:?}"),
    );

    let indicator_options = PanelOptions {
        content_size: INDICATOR_SIZE,
        top_left: INDICATOR_TOP_LEFT,
        level: PanelLevel::AboveFloating,
        spaces: PanelSpaces::CurrentDesktop,
    };
    let Some(indicator) = open(&application, &indicator_options, main_thread, |mount| {
        Button::new("Recording").mount(mount)
    }) else {
        expectations.expect(
            false,
            "a second panel opens its window",
            "no new window of the application",
        );
        return expectations.report("panel windows");
    };
    check_where_it_opened(
        &indicator,
        INDICATOR_OPENED_AT,
        INDICATOR_SIZE,
        main_thread,
        &mut expectations,
    );
    check_the_focus_passing(&application, &search, &indicator, &mut expectations);
    check_moving_and_resizing(&application, &search, main_thread, &mut expectations);
    check_dropping_the_key_panel(&application, indicator, &mut expectations);

    expectations.report("panel windows")
}

fn check_the_opened_panel(
    search: &OpenedPanel,
    was_active: bool,
    main_thread: MainThreadMarker,
    expectations: &mut Expectations,
) {
    check_where_it_opened(search, SEARCH_TOP_LEFT, SEARCH_SIZE, main_thread, expectations);
    // `NSApplication` counts the application active while one of its panels takes the keyboard;
    // the system, which decides the front and the menu bar, does not.
    let is_active = NSRunningApplication::currentApplication().isActive();
    expectations.expect(
        is_active == was_active && search.native.isKeyWindow(),
        "the panel takes the keyboard, and the system keeps the application as active as before it opened",
        &format!(
            "active before {was_active}, after {is_active}; key window: {}",
            search.native.isKeyWindow()
        ),
    );
    check_the_level_and_spaces(
        &search.native,
        PanelLevel::Floating,
        PanelSpaces::EveryDesktop,
        expectations,
    );
    expectations.expect(
        search.panel.frame_statistics().presented_frames > 0,
        "the panel draws frames",
        &format!("{:?}", search.panel.frame_statistics()),
    );
}

fn check_the_focus_passing(
    application: &Application,
    search: &OpenedPanel,
    indicator: &OpenedPanel,
    expectations: &mut Expectations,
) {
    let told_at_once = search.focus_losses.get();
    application.run_for(SETTLING);
    expectations.expect(
        told_at_once == 0 && search.focus_losses.get() == 1,
        "a second panel takes the keyboard, and the first is told of the focus lost once, on a later turn",
        &format!(
            "told {told_at_once} times at once, {} times later",
            search.focus_losses.get()
        ),
    );
    expectations.expect(
        indicator.native.isKeyWindow(),
        "the second panel is the key window",
        "it is not",
    );
    check_the_level_and_spaces(
        &indicator.native,
        PanelLevel::AboveFloating,
        PanelSpaces::CurrentDesktop,
        expectations,
    );
}

fn check_moving_and_resizing(
    application: &Application,
    search: &OpenedPanel,
    main_thread: MainThreadMarker,
    expectations: &mut Expectations,
) {
    search.panel.move_to(MOVED_TOP_LEFT);
    application.run_for(ONE_CHANGE);
    check_where_it_opened(search, MOVED_TOP_LEFT, SEARCH_SIZE, main_thread, expectations);
    search.panel.set_content_size(SMALLER_SIZE);
    application.run_for(ONE_CHANGE);
    check_where_it_opened(search, MOVED_TOP_LEFT, SMALLER_SIZE, main_thread, expectations);
}

fn check_dropping_the_key_panel(application: &Application, indicator: OpenedPanel, expectations: &mut Expectations) {
    let OpenedPanel {
        panel,
        native,
        focus_losses,
    } = indicator;
    drop(panel);
    application.run_for(ONE_CHANGE);
    expectations.expect(
        !native.isVisible() && focus_losses.get() == 0,
        "dropping the key panel takes its window off the screen, and its handler does not run",
        &format!("visible: {}, told {} times", native.isVisible(), focus_losses.get()),
    );
}

/// Opens a panel and finds the window of the system it opened: the one the application did not
/// have before.
fn open(
    application: &Application,
    options: &PanelOptions,
    main_thread: MainThreadMarker,
    root: impl FnOnce(&mut Mount<'_>) -> ElementId,
) -> Option<OpenedPanel> {
    let before = windows(main_thread);
    let panel = application.open_panel(options, root);
    let native = windows(main_thread).into_iter().find(|window| {
        !before
            .iter()
            .any(|known| Retained::as_ptr(known) == Retained::as_ptr(window))
    })?;
    let focus_losses = Rc::new(Cell::new(0));
    let counting = Rc::clone(&focus_losses);
    panel.on_focus_lost(move || counting.set(counting.get() + 1));
    Some(OpenedPanel {
        panel,
        native,
        focus_losses,
    })
}

fn windows(main_thread: MainThreadMarker) -> Vec<Retained<NSWindow>> {
    NSApplication::sharedApplication(main_thread).windows().to_vec()
}

fn check_the_displays(displays: &[Display], expectations: &mut Expectations) {
    expectations.expect(
        displays.iter().filter(|display| display.has_pointer).count() == 1,
        "one display has the pointer",
        &format!("{displays:?}"),
    );
    expectations.expect(
        displays
            .first()
            .is_some_and(|main| main.frame.x == 0.0 && main.frame.y == 0.0),
        "the main display comes first, at the origin of the desktop",
        &format!("{displays:?}"),
    );
    expectations.expect(
        displays
            .iter()
            .all(|display| lies_inside(display.visible, display.frame)),
        "the visible part of every display lies inside it",
        &format!("{displays:?}"),
    );
}

fn lies_inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

/// The frame of the window on the desktop, from the top left corner of the main display down,
/// and the surface of the panel.
fn check_where_it_opened(
    opened: &OpenedPanel,
    top_left: Point,
    size: Size,
    main_thread: MainThreadMarker,
    expectations: &mut Expectations,
) {
    let main_display_height = NSScreen::screens(main_thread)
        .firstObject()
        .expect("a Mac has a display")
        .frame()
        .size
        .height;
    let frame = opened.native.frame();
    let on_desktop = Rect {
        x: frame.origin.x as f32,
        y: (main_display_height - frame.origin.y - frame.size.height) as f32,
        width: frame.size.width as f32,
        height: frame.size.height as f32,
    };
    let expected = Rect {
        x: top_left.x,
        y: top_left.y,
        width: size.width,
        height: size.height,
    };
    expectations.expect(
        on_desktop == expected && opened.panel.viewport() == size,
        &format!("the panel lies at {expected:?} on the desktop, its surface {size:?}"),
        &format!("it lies at {on_desktop:?}, its surface {:?}", opened.panel.viewport()),
    );
}

fn check_the_level_and_spaces(
    native: &NSWindow,
    level: PanelLevel,
    spaces: PanelSpaces,
    expectations: &mut Expectations,
) {
    let expected_level = match level {
        PanelLevel::Floating => NSFloatingWindowLevel,
        PanelLevel::AboveFloating => NSStatusWindowLevel,
    };
    let beside_every_window = NSWindowCollectionBehavior::FullScreenAuxiliary
        | NSWindowCollectionBehavior::Transient
        | NSWindowCollectionBehavior::IgnoresCycle;
    let expected_behavior = match spaces {
        PanelSpaces::EveryDesktop => beside_every_window | NSWindowCollectionBehavior::CanJoinAllSpaces,
        PanelSpaces::CurrentDesktop => beside_every_window,
    };
    expectations.expect(
        native.level() == expected_level && native.collectionBehavior() == expected_behavior,
        &format!("a panel {level:?} on {spaces:?} stands at its level and on its desktops"),
        &format!("level {}, behaviour {:?}", native.level(), native.collectionBehavior()),
    );
}

/// A click puts the focus into the field, then the letters go to the panel as keys.
fn type_into_the_field(
    application: &Application,
    search: &OpenedPanel,
    field: Option<ElementId>,
    expectations: &mut Expectations,
) {
    let Some(field) = field else {
        expectations.expect(false, "the panel mounts its text field", "no field was mounted");
        return;
    };
    let field_box = search.panel.with_tree(|tree| tree.surface_box(field));
    let events = EventSource::for_window(search.native.clone(), SEARCH_SIZE);
    events.click(Point {
        x: field_box.x + field_box.width / 2.0,
        y: field_box.y + field_box.height / 2.0,
    });
    application.run_for(ONE_CHANGE);
    for (key_code, letter) in LETTERS {
        events.press_key(key_code, letter);
    }
    application.run_for(ONE_CHANGE);
}
