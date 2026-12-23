mod support;

use std::process::ExitCode;
use std::time::Duration;

use morok::Display;
use morok::core::{ElementId, ElementTree, Point, Rect, Role, Size};
use morok_catalog::{
    Catalog, ITEM_PANEL_SIZE, Page, SEARCH_PANEL_SIZE, UNDER_TITLE_WINDOW_TITLE, WINDOW_SIZE, WINDOW_TITLE,
};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSButton, NSView, NSWindow, NSWindowStyleMask};
use objc2_foundation::NSRect;
use support::{AccessibleElement, EventSource, Expectations, raise_without_activating, visible_windows, window_titled};

/// Long enough for a window to come on screen and for its first frames to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for what a click hands to later turns of the run loop: a panel that opens, and
/// the panel that loses the keyboard to it and closes.
const ONE_CHANGE: Duration = Duration::from_millis(900);
/// How far, in points, a window may lie from where the catalog puts it.
const PLACEMENT_TOLERANCE: f32 = 1.0;
const STATUS_BAR_WINDOW: &str = "NSStatusBarWindow";
const TYPED: &str = "cab";

/// The catalog on its page Presence as the test drives it.
struct Stage {
    main_thread: MainThreadMarker,
    catalog: Catalog,
    expectations: Expectations,
}

/// The button of the status item and the window of the status bar it lies in.
struct ShownItem {
    window: Retained<NSWindow>,
    button: Retained<NSButton>,
}

impl Stage {
    fn settle(&self, duration: Duration) {
        self.catalog.application().run_for(duration);
    }

    fn tree<Outcome>(&self, read: impl FnOnce(&ElementTree) -> Outcome) -> Outcome {
        self.catalog.windows()[0].with_tree(|tree| read(tree))
    }

    /// Clicks the button of the page that reads `label`, and lets what it set off happen.
    fn click_button(&mut self, label: &str) {
        let at = self.tree(|tree| find_text(tree, label).map(|text| middle(tree.surface_box(text))));
        let (Some(at), Some(window)) = (at, window_titled(self.main_thread, WINDOW_TITLE)) else {
            self.expectations
                .expect(false, "the page Presence shows its button", label);
            return;
        };
        EventSource::for_window(window, WINDOW_SIZE).click(at);
        self.settle(ONE_CHANGE);
    }

    fn policy(&self) -> NSApplicationActivationPolicy {
        NSApplication::sharedApplication(self.main_thread).activationPolicy()
    }

    fn displays(&self) -> Vec<Display> {
        self.catalog.application().displays()
    }

    /// The frame of a window in points of the desktop: from the top left corner of the main
    /// display, `y` growing downwards.
    fn on_desktop(&self, frame: NSRect) -> Rect {
        let main_display_height = f64::from(self.displays()[0].frame.height);
        Rect {
            x: frame.origin.x as f32,
            y: (main_display_height - frame.origin.y - frame.size.height) as f32,
            width: frame.size.width as f32,
            height: frame.size.height as f32,
        }
    }

    /// The panels on screen whose surface has `size`.
    fn panels_of_size(&self, size: Size) -> Vec<Retained<NSWindow>> {
        visible_windows(self.main_thread)
            .into_iter()
            .filter(|window| {
                let frame = window.frame().size;
                window.title().to_string().is_empty()
                    && (frame.width as f32 - size.width).abs() < PLACEMENT_TOLERANCE
                    && (frame.height as f32 - size.height).abs() < PLACEMENT_TOLERANCE
            })
            .collect()
    }
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("a test that opens windows runs on the main thread");
    let catalog = Catalog::launch(Page::Presence).expect("this Mac runs Metal 4");
    let mut stage = Stage {
        main_thread,
        catalog,
        expectations: Expectations::default(),
    };
    let Some(window) = window_titled(main_thread, WINDOW_TITLE) else {
        stage
            .expectations
            .expect(false, "the catalog opens its window", WINDOW_TITLE);
        return stage.expectations.report("wire presence");
    };
    raise_without_activating(&window);
    stage.settle(SETTLING);

    let Some(item) = the_catalog_leaves_the_dock_for_the_menu_bar(&mut stage) else {
        return stage.expectations.report("wire presence");
    };
    let search_panel = a_button_opens_a_search_panel_the_letters_reach(&mut stage)
        .and_then(|first| a_second_press_puts_a_new_panel_in_place_of_the_first(&mut stage, &first));
    the_status_item_opens_a_panel_under_itself(&mut stage, &item, search_panel.as_deref());
    a_button_opens_a_window_under_its_title(&mut stage);
    the_catalog_comes_back_to_the_dock(&mut stage, &item);

    stage.expectations.report("wire presence")
}

fn the_catalog_leaves_the_dock_for_the_menu_bar(stage: &mut Stage) -> Option<ShownItem> {
    let windows_before = status_bar_windows(stage.main_thread);
    stage.click_button("Menu bar only");
    let policy = stage.policy();
    stage.expectations.expect(
        policy == NSApplicationActivationPolicy::Accessory,
        "«Menu bar only» makes the catalog an accessory of the system",
        &format!("the policy is {policy:?}"),
    );
    let item = the_new_item(stage.main_thread, &windows_before);
    let image = item.as_ref().and_then(|item| item.button.image());
    stage.expectations.expect(
        image.as_ref().is_some_and(|image| image.isTemplate()),
        "a status item with an icon of the kit is in the menu bar",
        &format!(
            "item found: {}, its icon a template: {:?}",
            item.is_some(),
            image.map(|image| image.isTemplate())
        ),
    );
    item
}

fn a_button_opens_a_search_panel_the_letters_reach(stage: &mut Stage) -> Option<Retained<NSWindow>> {
    stage.click_button("Open a panel");
    let Some(panel) = stage.panels_of_size(SEARCH_PANEL_SIZE).into_iter().next() else {
        stage.expectations.expect(
            false,
            "«Open a panel» opens the panel of the search field",
            "no window on screen has its size",
        );
        return None;
    };
    let frame = stage.on_desktop(panel.frame());
    let displays = stage.displays();
    let display = displays
        .iter()
        .find(|display| display.has_pointer)
        .unwrap_or(&displays[0]);
    let visible = display.visible;
    let centred_x = visible.x + (visible.width - SEARCH_PANEL_SIZE.width) / 2.0;
    let is_in_the_top_half = frame.y >= visible.y && frame.y + frame.height <= visible.y + visible.height / 2.0;
    stage.expectations.expect(
        (frame.x - centred_x).abs() <= PLACEMENT_TOLERANCE && is_in_the_top_half,
        "the panel opens at the top centre of the visible part of the display the pointer is on",
        &format!("the panel {frame:?}, the visible part {visible:?}"),
    );

    let events = EventSource::for_window(panel.clone(), SEARCH_PANEL_SIZE);
    events.click(Point {
        x: SEARCH_PANEL_SIZE.width / 2.0,
        y: SEARCH_PANEL_SIZE.height / 2.0,
    });
    stage.settle(ONE_CHANGE);
    events.type_letters(TYPED);
    stage.settle(ONE_CHANGE);
    let typed = text_field_value(events.surface_view());
    stage.expectations.expect(
        typed.as_deref() == Some(TYPED),
        "letters typed into the panel reach its search field",
        &format!("the field holds {typed:?}"),
    );
    Some(panel)
}

/// The catalog window takes the keyboard from the first panel as the press opens the second, so
/// the first closes while the second opens.
fn a_second_press_puts_a_new_panel_in_place_of_the_first(
    stage: &mut Stage,
    first: &Retained<NSWindow>,
) -> Option<Retained<NSWindow>> {
    stage.click_button("Open a panel");
    let panels = stage.panels_of_size(SEARCH_PANEL_SIZE);
    let second = match panels.as_slice() {
        [panel] if Retained::as_ptr(panel) != Retained::as_ptr(first) => Some(panel.clone()),
        _ => None,
    };
    stage.expectations.expect(
        second.is_some() && !first.isVisible(),
        "a second «Open a panel» puts a new panel of the search field in place of the first",
        &format!(
            "{} panels of the search field on screen, the first visible: {}",
            panels.len(),
            first.isVisible()
        ),
    );
    second
}

/// The click takes the way of the window test of the status item: the button sends its action
/// the way a click does.
fn the_status_item_opens_a_panel_under_itself(stage: &mut Stage, item: &ShownItem, search_panel: Option<&NSWindow>) {
    let target = item.button.target();
    // SAFETY: the action and the target are the button's own, and the status item holds the
    // target.
    unsafe { item.button.sendAction_to(item.button.action(), target.as_deref()) };
    stage.settle(ONE_CHANGE);
    let Some(item_panel) = stage.panels_of_size(ITEM_PANEL_SIZE).into_iter().next() else {
        stage.expectations.expect(
            false,
            "a click on the status item opens a panel",
            "no window on screen has the size of the panel of the item",
        );
        return;
    };
    let button_window = stage.on_desktop(item.window.frame());
    let displays = stage.displays();
    let band_bottom = displays
        .iter()
        .find(|display| (display.frame.x..display.frame.x + display.frame.width).contains(&button_window.x))
        .map(|display| display.visible.y);
    let panel = stage.on_desktop(item_panel.frame());
    stage.expectations.expect(
        (panel.x - button_window.x).abs() <= PLACEMENT_TOLERANCE
            && band_bottom.is_some_and(|bottom| (panel.y - bottom).abs() <= PLACEMENT_TOLERANCE),
        "the panel of the item opens with its top left at the bottom left of the item",
        &format!("the panel {panel:?}, the button {button_window:?}, the bottom of the menu bar {band_bottom:?}"),
    );
    stage.expectations.expect(
        search_panel.is_some_and(|search_panel| !search_panel.isVisible()),
        "the search panel loses the keyboard to the panel of the item and closes",
        &format!(
            "the search panel is visible: {:?}",
            search_panel.map(NSWindow::isVisible)
        ),
    );
}

fn a_button_opens_a_window_under_its_title(stage: &mut Stage) {
    stage.click_button("Window under its title");
    stage.settle(SETTLING);
    let Some(window) = window_titled(stage.main_thread, UNDER_TITLE_WINDOW_TITLE) else {
        stage.expectations.expect(
            false,
            "«Window under its title» opens its window",
            UNDER_TITLE_WINDOW_TITLE,
        );
        return;
    };
    let frame_height = window.frame().size.height;
    let surface_height = window.contentView().map(|view| view.frame().size.height);
    stage.expectations.expect(
        window.styleMask().contains(NSWindowStyleMask::FullSizeContentView)
            && surface_height.is_some_and(|height| (height - frame_height).abs() < f64::from(PLACEMENT_TOLERANCE)),
        "the surface of the window begins at the top of its frame",
        &format!("the frame is {frame_height} high, the surface {surface_height:?}"),
    );
}

fn the_catalog_comes_back_to_the_dock(stage: &mut Stage, item: &ShownItem) {
    stage.click_button("Back to the Dock");
    let policy = stage.policy();
    stage.expectations.expect(
        policy == NSApplicationActivationPolicy::Regular,
        "«Back to the Dock» makes the catalog a regular application again",
        &format!("the policy is {policy:?}"),
    );
    let is_listed = status_bar_windows(stage.main_thread)
        .iter()
        .any(|window| Retained::as_ptr(window) == Retained::as_ptr(&item.window));
    stage.expectations.expect(
        !is_listed || !item.window.isVisible(),
        "the status item leaves the menu bar",
        &format!(
            "its window is listed: {is_listed}, visible: {}",
            item.window.isVisible()
        ),
    );
}

fn status_bar_windows(main_thread: MainThreadMarker) -> Vec<Retained<NSWindow>> {
    NSApplication::sharedApplication(main_thread)
        .windows()
        .to_vec()
        .into_iter()
        .filter(|window| window.class().name().to_string_lossy() == STATUS_BAR_WINDOW)
        .collect()
}

/// The button in the window of the status bar the application did not have before.
fn the_new_item(main_thread: MainThreadMarker, windows_before: &[Retained<NSWindow>]) -> Option<ShownItem> {
    let window = status_bar_windows(main_thread).into_iter().find(|window| {
        !windows_before
            .iter()
            .any(|known| Retained::as_ptr(known) == Retained::as_ptr(window))
    })?;
    let content = window.contentView()?;
    let button = button_in(&content)?;
    Some(ShownItem { window, button })
}

fn button_in(view: &NSView) -> Option<Retained<NSButton>> {
    view.subviews()
        .to_vec()
        .into_iter()
        .find_map(|subview| match subview.downcast::<NSButton>() {
            Ok(button) => Some(button),
            Err(subview) => button_in(&subview),
        })
}

/// The value of the text field an assistive technology finds on the surface.
fn text_field_value(surface: Retained<NSView>) -> Option<String> {
    AccessibleElement::of_view(surface)
        .descendants()
        .into_iter()
        .find(|element| element.role().as_deref() == Some("AXTextField"))
        .and_then(|field| field.value())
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

fn find_text(tree: &ElementTree, text: &str) -> Option<ElementId> {
    elements(tree)
        .into_iter()
        .find(|element| tree.role(*element) == Role::Text && tree.text(*element) == text)
}

fn middle(rect: Rect) -> Point {
    Point {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    }
}
