mod support;

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use morok::core::{IconId, Rect};
use morok::{Application, Display, StatusItem, Styles};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSButton, NSView, NSWindow};
use objc2_foundation::NSSize;
use support::Expectations;

const DOT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="currentColor"/></svg>"#;
const RING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="5" fill="none" stroke="currentColor" stroke-width="2"/></svg>"#;
const STATUS_BAR_WINDOW: &str = "NSStatusBarWindow";
/// The side of the icon of a status item, in points.
const ICON_SIZE: NSSize = NSSize::new(18.0, 18.0);
/// Long enough for the item to come into the bar.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the application to take in one change.
const ONE_CHANGE: Duration = Duration::from_millis(400);

/// The button of the item and the window of the status bar it lies in.
struct ShownButton {
    window: Retained<NSWindow>,
    button: Retained<NSButton>,
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("the test runs on the main thread");
    let application = Application::new(Styles::of_kit()).expect("the renderer is created");
    let mut expectations = Expectations::default();
    let dot = application.add_icon(DOT).expect("the icon of a dot reads");
    let ring = application.add_icon(RING).expect("the icon of a ring reads");

    let windows_before = status_bar_windows(main_thread);
    let item = application.show_status_item(dot, "12:04");
    application.run_for(SETTLING);
    let Some(shown) = the_new_button(main_thread, &windows_before) else {
        expectations.expect(
            false,
            "the item shows its button in a window of the status bar",
            "no new window of the status bar holds a button",
        );
        return expectations.report("status item");
    };

    check_the_button(&shown.button, "12:04", &mut expectations);
    check_the_frame(&item, &shown.window, &application.displays(), &mut expectations);
    check_the_click(&application, &item, &shown.button, &mut expectations);
    check_the_changes(&application, &item, &shown.button, ring, &mut expectations);

    drop(item);
    application.run_for(ONE_CHANGE);
    let is_listed = status_bar_windows(main_thread)
        .iter()
        .any(|window| Retained::as_ptr(window) == Retained::as_ptr(&shown.window));
    expectations.expect(
        !is_listed || !shown.window.isVisible(),
        "dropping the item takes its button out of the bar",
        &format!(
            "the window of the button is listed: {is_listed}, visible: {}",
            shown.window.isVisible()
        ),
    );

    expectations.report("status item")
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
fn the_new_button(main_thread: MainThreadMarker, windows_before: &[Retained<NSWindow>]) -> Option<ShownButton> {
    let window = status_bar_windows(main_thread).into_iter().find(|window| {
        !windows_before
            .iter()
            .any(|known| Retained::as_ptr(known) == Retained::as_ptr(window))
    })?;
    let content = window.contentView()?;
    let button = button_in(&content)?;
    Some(ShownButton { window, button })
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

fn check_the_button(button: &NSButton, title: &str, expectations: &mut Expectations) {
    let image = button.image();
    expectations.expect(
        image
            .as_ref()
            .is_some_and(|image| image.isTemplate() && image.size() == ICON_SIZE),
        "the button shows the icon as a template of 18 points",
        &format!(
            "template: {:?}, size {:?}",
            image.as_ref().map(|image| image.isTemplate()),
            image.as_ref().map(|image| image.size())
        ),
    );
    expectations.expect(
        button.title().to_string() == title,
        &format!("the button shows the title {title:?}"),
        &format!("it shows {:?}", button.title().to_string()),
    );
}

/// The item lies along the bar where its button does, in the band of the menu bar of the
/// display under it.
fn check_the_frame(item: &StatusItem, window: &NSWindow, displays: &[Display], expectations: &mut Expectations) {
    let frame = item.frame();
    let window_frame = window.frame();
    let display = displays
        .iter()
        .find(|display| (display.frame.x..display.frame.x + display.frame.width).contains(&frame.x));
    let expected = display.map(|display| Rect {
        x: window_frame.origin.x as f32,
        y: display.frame.y,
        width: window_frame.size.width as f32,
        height: display.visible.y - display.frame.y,
    });
    expectations.expect(
        expected == Some(frame) && frame.height > 0.0,
        "the frame of the item lies along the bar where its button does, in the band of the menu bar",
        &format!("the frame {frame:?}, the window of the button {window_frame:?}, the display {display:?}"),
    );
}

fn check_the_click(application: &Application, item: &StatusItem, button: &NSButton, expectations: &mut Expectations) {
    let clicks = Rc::new(Cell::new(0_u32));
    let counting = Rc::clone(&clicks);
    item.on_click(move || counting.set(counting.get() + 1));
    // The handler had already run once `performClick` returned, so the test sends the action
    // the way a click of the button does.
    let target = button.target();
    // SAFETY: the action and the target are the button's own, and the item holds the target.
    unsafe { button.sendAction_to(button.action(), target.as_deref()) };
    let told_at_once = clicks.get();
    application.run_for(ONE_CHANGE);
    expectations.expect(
        told_at_once == 0 && clicks.get() == 1,
        "a click on the item with no menu runs its handler once, on a later turn",
        &format!("told {told_at_once} times at once, {} times later", clicks.get()),
    );
}

fn check_the_changes(
    application: &Application,
    item: &StatusItem,
    button: &NSButton,
    other_icon: IconId,
    expectations: &mut Expectations,
) {
    let image_before = button.image();
    item.set_icon(other_icon);
    item.set_title("12:05");
    application.run_for(ONE_CHANGE);
    let image_after = button.image();
    let is_another_image = match (&image_before, &image_after) {
        (Some(before), Some(after)) => Retained::as_ptr(before) != Retained::as_ptr(after),
        _ => false,
    };
    expectations.expect(
        is_another_image && image_after.as_ref().is_some_and(|image| image.isTemplate()),
        "set_icon gives the button another template image",
        &format!("another image: {is_another_image}"),
    );
    expectations.expect(
        button.title().to_string() == "12:05",
        "set_title gives the button its new title",
        &format!("it shows {:?}", button.title().to_string()),
    );
}
