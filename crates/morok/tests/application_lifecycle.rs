mod support;

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use dispatch2::{DispatchQueue, DispatchTime, MainThreadBound};
use morok::components::Button;
use morok::core::Size;
use morok::{Application, Styles, Window, WindowOptions};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationWillTerminateNotification, NSEvent, NSEventModifierFlags, NSEventType, NSWindow,
};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventSendOptions, NSError, NSNotification, NSNotificationCenter, NSPoint,
    NSProcessInfo, NSSize,
};
use support::Expectations;

const CONTENT_SIZE: Size = Size {
    width: 480.0,
    height: 320.0,
};
const CONTENT_MIN_SIZE: Size = Size {
    width: 360.0,
    height: 240.0,
};
const FIRST_TITLE: &str = "morok: the only window";
const REOPENED_TITLE: &str = "morok: opened again";
/// The title an application in another language than English names for the line that quits.
const QUIT_TITLE: &str = "Завершить Ларец";
/// Long enough for a window to come on screen and for its first frames to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for a window to close and for what that sets off in `AppKit` to run.
const AFTER_CLOSING: Duration = Duration::from_secs(2);
/// Long enough for a window to open.
const ONE_CHANGE: Duration = Duration::from_millis(700);
/// How long the event loop runs at most before the test gives up on its steps.
const DEADLINE: Duration = Duration::from_secs(30);
/// The Apple Event the Dock sends when the user clicks the icon of a running application.
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const REOPEN_APPLICATION: u32 = u32::from_be_bytes(*b"rapp");
const AUTO_GENERATE_RETURN_ID: i16 = -1;
const ANY_TRANSACTION_ID: i32 = 0;
/// How long the Apple Event Manager waits for the event to be handled.
const EVENT_TIMEOUT_SECONDS: f64 = 5.0;

define_class!(
    /// Ends the test with a failure when the application is about to quit: `terminate` would
    /// end the process with success, and a gate would read that as a pass.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct TerminationWatch;

    impl TerminationWatch {
        #[unsafe(method(applicationWillTerminate:))]
        fn application_will_terminate(&self, _notification: &NSNotification) {
            eprintln!("application lifecycle failed:\nthe application quits after its last window closed");
            std::process::exit(1);
        }
    }
);

impl TerminationWatch {
    fn start(main_thread: MainThreadMarker) -> Retained<Self> {
        let watch = Self::alloc(main_thread).set_ivars(());
        // SAFETY: the superclass is initialized without arguments.
        let watch: Retained<Self> = unsafe { msg_send![super(watch), init] };
        let observer: &AnyObject = &watch;
        // SAFETY: the watch implements the selector, which takes the notification, and lives
        // until the process ends. The name is a constant of `AppKit`.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                observer,
                sel!(applicationWillTerminate:),
                Some(NSApplicationWillTerminateNotification),
                None,
            );
        }
        watch
    }
}

/// The application with what the steps read of it. `AppKit` decides about the last window
/// only inside the event loop of `run`, so every step after the first window opened runs
/// there, each handing the next to the main queue.
struct Stage {
    application: Application,
    main_thread: MainThreadMarker,
    expectations: RefCell<Expectations>,
    first_window: RefCell<Option<Window>>,
    reopens: Rc<Cell<usize>>,
    replaced_handler_calls: Rc<Cell<usize>>,
    reopened_window: Rc<RefCell<Option<Window>>>,
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("the test runs on the main thread");
    let _termination_watch = TerminationWatch::start(main_thread);
    let application = Application::new(Styles::of_kit()).expect("the renderer is created");
    let window = application.open_window(&options(FIRST_TITLE), |mount| Button::new("Nothing").mount(mount));
    window.set_content_min_size(CONTENT_MIN_SIZE);
    application.run_for(SETTLING);

    let stage = Rc::new(Stage {
        application: application.clone(),
        main_thread,
        expectations: RefCell::default(),
        first_window: RefCell::new(Some(window)),
        reopens: Rc::default(),
        replaced_handler_calls: Rc::default(),
        reopened_window: Rc::default(),
    });
    stage.check_the_smallest_size();
    stage.name_the_quit_line();
    stage.name_reopen_handlers();

    let closing = Rc::clone(&stage);
    application.defer(move || closing.close_the_only_window());
    let giving_up = Rc::clone(&stage);
    later(
        DEADLINE,
        move || {
            giving_up.expect(false, "the steps of the test finish", "the deadline came first");
            giving_up.stop_the_event_loop();
        },
        main_thread,
    );
    application.run();

    stage.expectations.take().report("application lifecycle")
}

impl Stage {
    fn expect(&self, holds: bool, expectation: &str, observed: &str) {
        self.expectations.borrow_mut().expect(holds, expectation, observed);
    }

    fn check_the_smallest_size(&self) {
        let Some(native) = self.visible_window(FIRST_TITLE) else {
            self.expect(false, "the window opens", "no visible window carries its title");
            return;
        };
        let smallest = native.contentMinSize();
        let asked = NSSize::new(f64::from(CONTENT_MIN_SIZE.width), f64::from(CONTENT_MIN_SIZE.height));
        self.expect(
            smallest == asked,
            "the window keeps the smallest size of its surface",
            &format!("{smallest:?}"),
        );
    }

    /// The bar of the first window is shown by now; the title named afterwards reaches its line
    /// with no frame in between.
    fn name_the_quit_line(&self) {
        let unnamed = quit_line_titled(&format!("Quit {}", NSProcessInfo::processInfo().processName()));
        let shown = self.quit_line();
        self.expect(
            shown.as_ref() == Some(&unnamed),
            "the line that quits reads Quit and the name of the process, with ⌘Q, until the application names it",
            &format!("{shown:?}"),
        );
        self.application.set_quit_title(QUIT_TITLE);
        self.expect_the_named_quit_line("the line that quits takes the title the application names at once, with ⌘Q");
    }

    fn expect_the_named_quit_line(&self, expectation: &str) {
        let shown = self.quit_line();
        self.expect(
            shown == Some(quit_line_titled(QUIT_TITLE)),
            expectation,
            &format!("{shown:?}"),
        );
    }

    /// The line of the menu of the application whose action quits it. `AppKit` shows the submenu
    /// of the first item of the main menu as the menu of the application.
    fn quit_line(&self) -> Option<QuitLine> {
        let bar = NSApplication::sharedApplication(self.main_thread).mainMenu()?;
        let menu = bar.itemAtIndex(0)?.submenu()?;
        (0..menu.numberOfItems())
            .filter_map(|position| menu.itemAtIndex(position))
            .find(|line| line.action() == Some(sel!(terminate:)))
            .map(|line| {
                (
                    line.title().to_string(),
                    line.keyEquivalent().to_string(),
                    line.keyEquivalentModifierMask(),
                )
            })
    }

    /// The first handler is named only to be replaced: the second takes its place, counts the
    /// calls and opens a window, which it may do in place.
    fn name_reopen_handlers(&self) {
        let replaced = Rc::clone(&self.replaced_handler_calls);
        self.application.on_reopen(move || replaced.set(replaced.get() + 1));

        let opening = self.application.clone();
        let reopens = Rc::clone(&self.reopens);
        let opened = Rc::clone(&self.reopened_window);
        self.application.on_reopen(move || {
            reopens.set(reopens.get() + 1);
            let window = opening.open_window(&options(REOPENED_TITLE), |mount| Button::new("Back").mount(mount));
            opened.replace(Some(window));
        });
    }

    /// The window closes as the button of its frame closes it.
    fn close_the_only_window(self: Rc<Self>) {
        match self.visible_window(FIRST_TITLE) {
            Some(native) => native.performClose(None),
            None => self.expect(false, "the window is on screen before it closes", "it is not"),
        }
        let main_thread = self.main_thread;
        later(AFTER_CLOSING, move || self.check_that_the_window_closed(), main_thread);
    }

    /// The application lets the value of the closed window go, as an application that keeps
    /// its windows does in `Window::on_closed`. Had the application begun to quit, the process
    /// would have ended with a failure by now.
    fn check_that_the_window_closed(self: Rc<Self>) {
        let window = self.first_window.take();
        self.expect(
            window.as_ref().is_some_and(|window| !window.is_open()),
            "the button of the frame closes the window",
            "the window is still open",
        );
        drop(window);
        let visible = NSApplication::sharedApplication(self.main_thread)
            .windows()
            .to_vec()
            .into_iter()
            .filter(|window| window.isVisible())
            .count();
        self.expect(
            visible == 0,
            "no window of the application is visible after the only one closed",
            &format!("{visible} visible"),
        );
        self.expect_the_named_quit_line(
            "the line that quits keeps the named title in the bar built anew after the window closed",
        );

        let ran = Rc::new(Cell::new(false));
        let running = Rc::clone(&ran);
        self.application.defer(move || running.set(true));
        let main_thread = self.main_thread;
        later(
            ONE_CHANGE,
            move || {
                self.expect(
                    ran.get(),
                    "the application runs on after its last window closed",
                    "a closure given to defer did not run",
                );
                self.reopen_from_the_dock();
            },
            main_thread,
        );
    }

    /// The Dock reports a click on the icon of a running application with an Apple Event. The
    /// test sends the same event to its own process, which the Apple Event Manager hands
    /// straight to the handler `AppKit` installed for it when `run` finished the launch.
    fn reopen_from_the_dock(self: Rc<Self>) {
        if let Err(error) = send_reopen_event() {
            self.expect(false, "the reopen event is handled", &error.to_string());
            self.stop_the_event_loop();
            return;
        }
        let reopens_at_once = self.reopens.get();
        let main_thread = self.main_thread;
        later(
            ONE_CHANGE,
            move || self.check_the_reopened_window(reopens_at_once),
            main_thread,
        );
    }

    fn check_the_reopened_window(&self, reopens_at_once: usize) {
        self.expect(
            self.reopens.get() == 1,
            "a click on the icon in the Dock calls the reopen handler once",
            &format!(
                "called {reopens_at_once} times at once and {} times after",
                self.reopens.get()
            ),
        );
        self.expect(
            self.replaced_handler_calls.get() == 0,
            "a second reopen handler takes the place of the first",
            &format!("the first was called {} times", self.replaced_handler_calls.get()),
        );
        self.expect(
            self.reopened_window.borrow().as_ref().is_some_and(Window::is_open)
                && self.visible_window(REOPENED_TITLE).is_some(),
            "the window the reopen handler opens is on screen",
            "no visible window carries its title",
        );
        self.expect_the_named_quit_line("the line that quits keeps the named title once the Dock reopened a window");
        self.stop_the_event_loop();
    }

    /// `stop` takes effect once the loop has handled an event, so the test posts one.
    fn stop_the_event_loop(&self) {
        let native = NSApplication::sharedApplication(self.main_thread);
        native.stop(None);
        let wake =
            NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
                NSEventType::ApplicationDefined,
                NSPoint::ZERO,
                NSEventModifierFlags::empty(),
                0.0,
                0,
                None,
                0,
                0,
                0,
            )
            .expect("the event is made");
        native.postEvent_atStart(&wake, true);
    }

    fn visible_window(&self, title: &str) -> Option<Retained<NSWindow>> {
        NSApplication::sharedApplication(self.main_thread)
            .windows()
            .to_vec()
            .into_iter()
            .find(|window| window.isVisible() && window.title().to_string() == title)
    }
}

/// What the line that quits shows: its title, its key and the keys held with it.
type QuitLine = (String, String, NSEventModifierFlags);

fn quit_line_titled(title: &str) -> QuitLine {
    (String::from(title), String::from("q"), NSEventModifierFlags::Command)
}

fn options(title: &str) -> WindowOptions {
    WindowOptions {
        title: title.to_owned(),
        content_size: CONTENT_SIZE,
        blur_behind: false,
    }
}

/// Runs `step` on the main thread `delay` from now, inside the event loop.
fn later(delay: Duration, step: impl FnOnce() + 'static, main_thread: MainThreadMarker) {
    let step = MainThreadBound::new(Cell::new(Some(Box::new(step) as Box<dyn FnOnce()>)), main_thread);
    let when = DispatchTime::try_from(delay).expect("the delay is short enough for a dispatch time");
    DispatchQueue::main()
        .after(when, move || {
            let main_thread = MainThreadMarker::new().expect("the main queue runs on the main thread");
            if let Some(step) = step.get(main_thread).take() {
                step();
            }
        })
        .expect("the main queue takes work for later");
}

fn send_reopen_event() -> Result<(), Retained<NSError>> {
    let own_process = NSAppleEventDescriptor::currentProcessDescriptor();
    // SAFETY: the class method takes two four-character codes, the target, a return id and a
    // transaction id, and returns a new event.
    let event: Retained<NSAppleEventDescriptor> = unsafe {
        msg_send![
            NSAppleEventDescriptor::class(),
            appleEventWithEventClass: CORE_EVENT_CLASS,
            eventID: REOPEN_APPLICATION,
            targetDescriptor: &*own_process,
            returnID: AUTO_GENERATE_RETURN_ID,
            transactionID: ANY_TRANSACTION_ID
        ]
    };
    event
        .sendEventWithOptions_timeout_error(NSAppleEventSendOptions::NoReply, EVENT_TIMEOUT_SECONDS)
        .map(drop)
}
