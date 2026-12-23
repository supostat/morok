mod support;

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use morok::WindowVisibility::{Hidden, Miniaturized, Shown};
use morok::components::Button;
use morok::core::Size;
use morok::{Application, Styles, TitleBar, Window, WindowOptions, WindowVisibility};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationDidHideNotification, NSApplicationDidUnhideNotification, NSWindow,
    NSWindowDidDeminiaturizeNotification, NSWindowDidMiniaturizeNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use support::{Expectations, later, stop_the_event_loop};

const CONTENT_SIZE: Size = Size {
    width: 420.0,
    height: 280.0,
};
const FIRST_TITLE: &str = "morok: the first window";
const SECOND_TITLE: &str = "morok: the second window";
/// Long enough for both windows to come on screen.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for a window to go into the Dock or come back from it, with its animation.
const AFTER_A_CHANGE: Duration = Duration::from_secs(2);
/// How long the event loop runs at most before the test gives up on its steps.
const DEADLINE: Duration = Duration::from_secs(60);

/// One thing done to the windows as the user would do it, and what the handler of each window
/// hears of it.
struct Step {
    deed: &'static str,
    act: fn(&Stage),
    first_hears: &'static [WindowVisibility],
    second_hears: &'static [WindowVisibility],
}

/// A window minimised before the application is hidden is hidden with it, and back in the
/// Dock once the application is shown again.
const STEPS: [Step; 9] = [
    Step {
        deed: "the first window goes into the Dock",
        act: |stage| stage.first.native.miniaturize(None),
        first_hears: &[Miniaturized],
        second_hears: &[],
    },
    Step {
        deed: "the first window comes back from the Dock",
        act: |stage| stage.first.native.deminiaturize(None),
        first_hears: &[Shown],
        second_hears: &[],
    },
    Step {
        deed: "the application is hidden",
        act: |stage| NSApplication::sharedApplication(stage.main_thread).hide(None),
        first_hears: &[Hidden],
        second_hears: &[Hidden],
    },
    Step {
        deed: "the application is shown again",
        act: |stage| NSApplication::sharedApplication(stage.main_thread).unhideWithoutActivation(),
        first_hears: &[Shown],
        second_hears: &[Shown],
    },
    Step {
        deed: "the first window goes into the Dock again",
        act: |stage| stage.first.native.miniaturize(None),
        first_hears: &[Miniaturized],
        second_hears: &[],
    },
    Step {
        deed: "the application is hidden with the first window in the Dock",
        act: |stage| NSApplication::sharedApplication(stage.main_thread).hide(None),
        first_hears: &[Hidden],
        second_hears: &[Hidden],
    },
    Step {
        deed: "the application is shown again with the first window in the Dock",
        act: |stage| NSApplication::sharedApplication(stage.main_thread).unhideWithoutActivation(),
        first_hears: &[Miniaturized],
        second_hears: &[Shown],
    },
    Step {
        deed: "the first window comes back from the Dock again",
        act: |stage| stage.first.native.deminiaturize(None),
        first_hears: &[Shown],
        second_hears: &[],
    },
    Step {
        deed: "the button of the frame closes the second window",
        act: |stage| stage.second.native.performClose(None),
        first_hears: &[],
        second_hears: &[],
    },
];

/// What the handlers of both windows had heard each time `AppKit` posted that a window went
/// into the Dock or came back, or that the application was hidden or shown again.
struct HeardAtNotifications {
    first: Rc<RefCell<Vec<WindowVisibility>>>,
    second: Rc<RefCell<Vec<WindowVisibility>>>,
    counts: RefCell<Vec<(usize, usize)>>,
}

define_class!(
    /// Notes how much the handlers of both windows heard at the moment a notification of
    /// minimising or hiding is posted. The notifications come after the call that sets them off
    /// returns, so the moment they are posted is the one a handler run at once would show in.
    /// The watch begins to observe after the views of both windows did, and the centre told it
    /// after them in the runs of this test.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = HeardAtNotifications]
    struct NotificationWatch;

    impl NotificationWatch {
        #[unsafe(method(visibilityNotificationPosted:))]
        fn visibility_notification_posted(&self, _notification: &NSNotification) {
            let state = self.ivars();
            let counts = (state.first.borrow().len(), state.second.borrow().len());
            state.counts.borrow_mut().push(counts);
        }
    }
);

impl NotificationWatch {
    fn start(first: &WatchedWindow, second: &WatchedWindow, main_thread: MainThreadMarker) -> Retained<Self> {
        let watch = Self::alloc(main_thread).set_ivars(HeardAtNotifications {
            first: Rc::clone(&first.heard),
            second: Rc::clone(&second.heard),
            counts: RefCell::default(),
        });
        // SAFETY: the superclass is initialized without arguments.
        let watch: Retained<Self> = unsafe { msg_send![super(watch), init] };
        let observer: &AnyObject = &watch;
        let notifications = NSNotificationCenter::defaultCenter();
        // SAFETY: the watch implements the selector, which takes the notification, and the
        // centre holds it weakly. The names are constants of `AppKit`.
        unsafe {
            for name in [
                NSWindowDidMiniaturizeNotification,
                NSWindowDidDeminiaturizeNotification,
                NSApplicationDidHideNotification,
                NSApplicationDidUnhideNotification,
            ] {
                notifications.addObserver_selector_name_object(
                    observer,
                    sel!(visibilityNotificationPosted:),
                    Some(name),
                    None,
                );
            }
        }
        watch
    }

    /// What the handlers had heard at each notification since the last call.
    fn take_counts(&self) -> Vec<(usize, usize)> {
        self.ivars().counts.take()
    }
}

/// A window of the test with what its handlers heard.
struct WatchedWindow {
    window: Window,
    native: Retained<NSWindow>,
    heard: Rc<RefCell<Vec<WindowVisibility>>>,
    closings: Rc<Cell<usize>>,
}

/// The application with its two windows. The notifications of minimising and hiding are
/// handled inside the event loop of `run`, so every step runs there, each handing the next to
/// the main queue.
struct Stage {
    main_thread: MainThreadMarker,
    expectations: RefCell<Expectations>,
    first: WatchedWindow,
    second: WatchedWindow,
    notification_watch: Retained<NotificationWatch>,
    next_step: Cell<usize>,
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("the test runs on the main thread");
    let application = Application::new(Styles::of_kit()).expect("the renderer is created");
    let first = open_window(&application, FIRST_TITLE);
    let second = open_window(&application, SECOND_TITLE);
    application.run_for(SETTLING);

    let mut expectations = Expectations::default();
    let (Some(first), Some(second)) = (
        watch(first, FIRST_TITLE, main_thread),
        watch(second, SECOND_TITLE, main_thread),
    ) else {
        expectations.expect(false, "both windows open", "a window carrying its title is missing");
        return expectations.report("window visibility");
    };
    let notification_watch = NotificationWatch::start(&first, &second, main_thread);
    let stage = Rc::new(Stage {
        main_thread,
        expectations: RefCell::new(expectations),
        first,
        second,
        notification_watch,
        next_step: Cell::new(0),
    });
    stage.check_the_windows_open_shown();

    let stepping = Rc::clone(&stage);
    application.defer(move || stepping.take_the_next_step());
    let giving_up = Rc::clone(&stage);
    later(
        DEADLINE,
        move || {
            giving_up.expect(false, "the steps of the test finish", "the deadline came first");
            stop_the_event_loop(giving_up.main_thread);
        },
        main_thread,
    );
    application.run();

    stage.expectations.take().report("window visibility")
}

impl Stage {
    fn expect(&self, holds: bool, expectation: &str, observed: &str) {
        self.expectations.borrow_mut().expect(holds, expectation, observed);
    }

    fn check_the_windows_open_shown(&self) {
        for (window, title) in [(&self.first, FIRST_TITLE), (&self.second, SECOND_TITLE)] {
            self.expect(
                window.window.visibility() == Shown && window.heard.borrow().is_empty(),
                &format!("{title} opens shown, and its handler hears nothing of it"),
                &format!("{:?}, heard {:?}", window.window.visibility(), window.heard.borrow()),
            );
        }
    }

    fn take_the_next_step(self: Rc<Self>) {
        let Some(step) = STEPS.get(self.next_step.get()) else {
            self.check_the_closing();
            stop_the_event_loop(self.main_thread);
            return;
        };
        self.next_step.set(self.next_step.get() + 1);
        let first_heard = self.first.heard.borrow().len();
        let second_heard = self.second.heard.borrow().len();
        self.notification_watch.take_counts();
        (step.act)(&self);
        let main_thread = self.main_thread;
        later(
            AFTER_A_CHANGE,
            move || {
                self.check_what_was_heard(step, first_heard, second_heard);
                self.take_the_next_step();
            },
            main_thread,
        );
    }

    fn check_what_was_heard(&self, step: &Step, first_heard: usize, second_heard: usize) {
        let counts = self.notification_watch.take_counts();
        let is_heard = !step.first_hears.is_empty() || !step.second_hears.is_empty();
        self.expect(
            (!counts.is_empty() || !is_heard) && counts.iter().all(|&heard| heard == (first_heard, second_heard)),
            &format!(
                "{}: the handlers hear of it on a later turn than the notification of `AppKit`",
                step.deed
            ),
            &format!(
                "they had heard {counts:?} at the notifications, {:?} before the step",
                (first_heard, second_heard)
            ),
        );
        for (window, heard_before, hears, which) in [
            (&self.first, first_heard, step.first_hears, "first"),
            (&self.second, second_heard, step.second_hears, "second"),
        ] {
            let heard = window.heard.borrow();
            self.expect(
                heard[heard_before..] == *hears,
                &format!("{}: the handler of the {which} window hears {hears:?}", step.deed),
                &format!("it heard {:?}", &heard[heard_before..]),
            );
            if window.window.is_open() {
                let told = heard.last().copied().unwrap_or(Shown);
                self.expect(
                    window.window.visibility() == told,
                    &format!(
                        "{}: the {which} window tells the visibility its handler heard last",
                        step.deed
                    ),
                    &format!("{:?}, heard last {told:?}", window.window.visibility()),
                );
            }
        }
    }

    fn check_the_closing(&self) {
        self.expect(
            !self.second.window.is_open() && self.second.closings.get() == 1,
            "the button of the frame closes the second window, and its closed handler runs once",
            &format!(
                "open: {}, the closed handler ran {} times",
                self.second.window.is_open(),
                self.second.closings.get()
            ),
        );
        self.expect(
            self.first.window.is_open() && self.first.closings.get() == 0,
            "the first window stays open",
            &format!(
                "open: {}, the closed handler ran {} times",
                self.first.window.is_open(),
                self.first.closings.get()
            ),
        );
    }
}

fn open_window(application: &Application, title: &str) -> Window {
    let options = WindowOptions {
        title: title.to_owned(),
        content_size: CONTENT_SIZE,
        blur_behind: false,
        title_bar: TitleBar::Standard,
    };
    application.open_window(&options, |mount| Button::new("Nothing").mount(mount))
}

/// Names the handlers of `window`, and finds the window of the system carrying `title`: among
/// all the windows of the application, since a window in the Dock or hidden is not visible.
fn watch(window: Window, title: &str, main_thread: MainThreadMarker) -> Option<WatchedWindow> {
    let native = NSApplication::sharedApplication(main_thread)
        .windows()
        .to_vec()
        .into_iter()
        .find(|native| native.title().to_string() == title)?;
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hearing = Rc::clone(&heard);
    window.on_visibility_changed(move |visibility| hearing.borrow_mut().push(visibility));
    let closings = Rc::new(Cell::new(0));
    let closing = Rc::clone(&closings);
    window.on_closed(move || closing.set(closing.get() + 1));
    Some(WatchedWindow {
        window,
        native,
        heard,
        closings,
    })
}
