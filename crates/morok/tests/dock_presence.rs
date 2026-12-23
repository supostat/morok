mod support;

use std::process::ExitCode;
use std::time::Duration;

use morok::components::Button;
use morok::core::Size;
use morok::{Application, DockPresence, Styles, TitleBar, Window, WindowOptions, WindowVisibility};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSRunningApplication, NSWindow};
use support::{Expectations, raise_without_activating};

const WINDOW_TITLE: &str = "morok: dock presence";
/// Long enough for a window to come on screen and draw.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the system to take in a change of the policy.
const ONE_CHANGE: Duration = Duration::from_millis(600);

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("the test runs on the main thread");
    let application = Application::new(Styles::of_kit()).expect("the renderer is created");
    let mut expectations = Expectations::default();
    let window = application.open_window(&options(), |mount| Button::new("Stay open").mount(mount));
    let Some(native) = native_window(main_thread) else {
        expectations.expect(false, "the window of the test opens", "no window carries its title");
        return expectations.report("dock presence");
    };
    raise_without_activating(&native);
    application.run_for(SETTLING);
    expectations.expect(
        policy(main_thread) == NSApplicationActivationPolicy::Regular,
        "a new application shows in the Dock",
        &format!("the policy is {:?}", policy(main_thread)),
    );

    application.set_dock_presence(DockPresence::MenuBarOnly);
    application.run_for(ONE_CHANGE);
    expectations.expect(
        policy(main_thread) == NSApplicationActivationPolicy::Accessory,
        "the menu bar alone makes the application an accessory of the system",
        &format!("the policy is {:?}", policy(main_thread)),
    );
    check_the_window_stays(&window, &native, "in the menu bar alone", &mut expectations);

    application.set_dock_presence(DockPresence::Shown);
    application.run_for(ONE_CHANGE);
    expectations.expect(
        policy(main_thread) == NSApplicationActivationPolicy::Regular,
        "back in the Dock, the application is a regular one again",
        &format!("the policy is {:?}", policy(main_thread)),
    );
    check_the_window_stays(&window, &native, "back in the Dock", &mut expectations);

    record_the_activation(&application);
    expectations.report("dock presence")
}

fn options() -> WindowOptions {
    WindowOptions {
        title: String::from(WINDOW_TITLE),
        content_size: Size {
            width: 360.0,
            height: 240.0,
        },
        blur_behind: false,
        title_bar: TitleBar::Standard,
    }
}

fn native_window(main_thread: MainThreadMarker) -> Option<Retained<NSWindow>> {
    NSApplication::sharedApplication(main_thread)
        .windows()
        .to_vec()
        .into_iter()
        .find(|window| window.title().to_string() == WINDOW_TITLE)
}

fn policy(main_thread: MainThreadMarker) -> NSApplicationActivationPolicy {
    NSApplication::sharedApplication(main_thread).activationPolicy()
}

fn check_the_window_stays(window: &Window, native: &NSWindow, presence: &str, expectations: &mut Expectations) {
    expectations.expect(
        window.is_open() && window.visibility() == WindowVisibility::Shown && native.isVisible(),
        &format!("the window stays open and shown {presence}"),
        &format!(
            "open: {}, visibility: {:?}, visible to the system: {}",
            window.is_open(),
            window.visibility(),
            native.isVisible()
        ),
    );
}

/// The system decides whether the application comes to the front, so what `activate` did is
/// printed, not expected.
fn record_the_activation(application: &Application) {
    let was_active = NSRunningApplication::currentApplication().isActive();
    application.activate();
    application.run_for(SETTLING);
    println!(
        "dock presence: active before activate {was_active}, after {}",
        NSRunningApplication::currentApplication().isActive()
    );
}
