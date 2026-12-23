mod support;

use std::borrow::Cow;
use std::process::ExitCode;
use std::time::Duration;

use morok::components::view::{ElementEvent, Mount};
use morok::core::{ElementId, Point, PointerEventKind, Propagation, Size};
use morok::reactive::Signal;
use morok::style::{Declaration, LengthPercentage, LengthPercentageAuto, Pixels};
use morok::{Application, Styles, TitleBar, Window, WindowOptions};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSTitlebarSeparatorStyle, NSWindow, NSWindowTitleVisibility};
use support::{EventSource, Expectations, raise_without_activating};

const CONTENT_SIZE: Size = Size {
    width: 480.0,
    height: 320.0,
};
const UNDER_CONTENT_TITLE: &str = "morok: title bar under content";
const STANDARD_TITLE: &str = "morok: standard title bar";
/// Long enough for a window to come on screen and draw.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the application to take in one click.
const ONE_CHANGE: Duration = Duration::from_millis(400);

/// A window of the test, the window of the system it opened, and where the last press of the
/// pointer reached its surface.
struct OpenedWindow {
    window: Window,
    native: Retained<NSWindow>,
    pressed_at: Signal<Option<Point>>,
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("the test runs on the main thread");
    let application = Application::new(Styles::of_kit()).expect("the renderer is created");
    let mut expectations = Expectations::default();
    let under_content = open(&application, UNDER_CONTENT_TITLE, TitleBar::UnderContent, main_thread);
    let standard = open(&application, STANDARD_TITLE, TitleBar::Standard, main_thread);
    let (Some(under_content), Some(standard)) = (under_content, standard) else {
        expectations.expect(false, "both windows open", "a window of the test is missing");
        return expectations.report("title bar");
    };
    raise_without_activating(&under_content.native);
    raise_without_activating(&standard.native);
    application.run_for(SETTLING);

    check_the_window_under_content(&under_content, &mut expectations);
    check_the_standard_window(&standard, &mut expectations);
    record_a_click_in_the_band(&application, &under_content);

    expectations.report("title bar")
}

/// Opens a window whose outermost element takes the whole surface and keeps where the pointer
/// pressed it, and finds the window of the system by its title.
fn open(
    application: &Application,
    title: &str,
    title_bar: TitleBar,
    main_thread: MainThreadMarker,
) -> Option<OpenedWindow> {
    let pressed_at = application.update(|runtime| runtime.signal(None::<Point>));
    let options = WindowOptions {
        title: String::from(title),
        content_size: CONTENT_SIZE,
        blur_behind: false,
        title_bar,
    };
    let window = application.open_window(&options, |mount| whole_surface_keeping_presses(mount, pressed_at));
    let native = NSApplication::sharedApplication(main_thread)
        .windows()
        .to_vec()
        .into_iter()
        .find(|window| window.title().to_string() == title)?;
    Some(OpenedWindow {
        window,
        native,
        pressed_at,
    })
}

fn whole_surface_keeping_presses(mount: &mut Mount<'_>, pressed_at: Signal<Option<Point>>) -> ElementId {
    let whole_height = LengthPercentage {
        pixels: Pixels(0.0),
        fraction: Some(1.0),
        tokens: Cow::Borrowed(&[]),
    };
    mount
        .element()
        .inline(Declaration::Height(LengthPercentageAuto::LengthPercentage(
            whole_height,
        )))
        .on_event(move |runtime, event| {
            if let ElementEvent::Pointer(pointer) = event
                && matches!(pointer.kind, PointerEventKind::Pressed { .. })
            {
                runtime.set(pressed_at, Some(pointer.position));
            }
            Propagation::Continue
        })
        .id()
}

fn check_the_window_under_content(opened: &OpenedWindow, expectations: &mut Expectations) {
    let frame = opened.native.frame().size;
    let viewport = opened.window.viewport();
    let frame_size = Size {
        width: frame.width as f32,
        height: frame.height as f32,
    };
    expectations.expect(
        viewport == frame_size,
        "under its title bar the surface takes the whole window",
        &format!("the surface is {viewport:?}, the frame {frame:?}"),
    );
    expectations.expect(
        viewport == CONTENT_SIZE,
        "under its title bar the window is as large as its content size",
        &format!("the surface is {viewport:?}"),
    );
    expectations.expect(
        opened.window.title_bar_height() > 0.0,
        "the title bar covers a band at the top of the surface",
        &format!("the band is {} high", opened.window.title_bar_height()),
    );
    let native = &opened.native;
    expectations.expect(
        native.titlebarAppearsTransparent()
            && native.titleVisibility() == NSWindowTitleVisibility::Hidden
            && native.titlebarSeparatorStyle() == NSTitlebarSeparatorStyle::None,
        "the title bar over the content is transparent, without its title and its separator",
        &format!(
            "transparent: {}, title visibility {:?}, separator {:?}",
            native.titlebarAppearsTransparent(),
            native.titleVisibility(),
            native.titlebarSeparatorStyle()
        ),
    );
}

fn check_the_standard_window(opened: &OpenedWindow, expectations: &mut Expectations) {
    let viewport = opened.window.viewport();
    let frame = opened.native.frame().size;
    expectations.expect(
        viewport == CONTENT_SIZE && f64::from(viewport.height) < frame.height,
        "a standard window shows its surface at its content size, under the title bar",
        &format!("the surface is {viewport:?}, the frame {frame:?}"),
    );
    expectations.expect(
        opened.window.title_bar_height() == 0.0,
        "the title bar of a standard window covers none of the surface",
        &format!("the band is {} high", opened.window.title_bar_height()),
    );
    expectations.expect(
        !opened.native.titlebarAppearsTransparent()
            && opened.native.titleVisibility() == NSWindowTitleVisibility::Visible,
        "a standard window shows its title bar and its title",
        &format!(
            "transparent: {}, title visibility {:?}",
            opened.native.titlebarAppearsTransparent(),
            opened.native.titleVisibility()
        ),
    );
}

/// Whether a click in the band of the title bar reaches the surface is not settled: the test
/// prints what it reached and expects nothing of it.
fn record_a_click_in_the_band(application: &Application, opened: &OpenedWindow) {
    let band_middle = Point {
        x: CONTENT_SIZE.width / 2.0,
        y: opened.window.title_bar_height() / 2.0,
    };
    let below_the_band = Point {
        x: CONTENT_SIZE.width / 2.0,
        y: CONTENT_SIZE.height / 2.0,
    };
    let events = EventSource::for_window(opened.native.clone(), CONTENT_SIZE);
    for at in [band_middle, below_the_band] {
        application.update(|runtime| runtime.set(opened.pressed_at, None));
        let frame_before = opened.native.frame();
        events.click(at);
        application.run_for(ONE_CHANGE);
        let reached = application.update(|runtime| runtime.get(opened.pressed_at));
        let reached = reached.map_or_else(
            || String::from("nothing of the surface"),
            |position| format!("the surface at {position:?}"),
        );
        println!(
            "title bar: a click at {at:?} of the surface, under a band {} high, reached {reached}; the frame {}",
            opened.window.title_bar_height(),
            if opened.native.frame() == frame_before {
                "stayed"
            } else {
                "moved"
            }
        );
    }
}
