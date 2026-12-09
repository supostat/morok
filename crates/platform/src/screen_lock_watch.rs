use std::cell::{Cell, RefCell};
use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceSessionDidBecomeActiveNotification, NSWorkspaceSessionDidResignActiveNotification,
};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};
use objc2_core_graphics::CGSessionCopyCurrentDictionary;
use objc2_foundation::{
    NSDistributedNotificationCenter, NSNotification, NSNotificationCenter, NSNotificationSuspensionBehavior, ns_string,
};

use crate::main_queue;

/// The key of the session dictionary that is true while the session owns the console. The
/// header names it with the macro `kCGSessionOnConsoleKey`, which the bindings do not carry.
const ON_CONSOLE_KEY: &str = "kCGSSessionOnConsoleKey";
/// The key of the session dictionary that is true while the screen shows the lock window. It is
/// not documented.
const SCREEN_IS_LOCKED_KEY: &str = "CGSSessionScreenIsLocked";

type LockHandler = Rc<dyn Fn(bool)>;

pub(crate) struct ScreenLockState {
    shows_lock_window: Cell<bool>,
    is_off_console: Cell<bool>,
    /// Whether the screen counted as locked when the handler was last told, or at start.
    was_locked: Cell<bool>,
    handler: RefCell<Option<LockHandler>>,
}

impl Debug for ScreenLockState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("ScreenLockState")
            .field("shows_lock_window", &self.shows_lock_window.get())
            .field("is_off_console", &self.is_off_console.get())
            .field("has_handler", &self.handler.borrow().is_some())
            .finish_non_exhaustive()
    }
}

define_class!(
    /// Whether the screen of the session the application runs in is locked: while the system
    /// shows its lock window, and while the session is off the console because the user
    /// switched to another one. It reads the session at start and hears both change.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ScreenLockState]
    #[derive(Debug)]
    pub(crate) struct ScreenLockWatch;

    impl ScreenLockWatch {
        #[unsafe(method(screenIsLocked:))]
        fn screen_is_locked(&self, _notification: &NSNotification) {
            self.ivars().shows_lock_window.set(true);
            self.lock_may_have_changed();
        }

        #[unsafe(method(screenIsUnlocked:))]
        fn screen_is_unlocked(&self, _notification: &NSNotification) {
            self.ivars().shows_lock_window.set(false);
            self.lock_may_have_changed();
        }

        #[unsafe(method(sessionDidResignActive:))]
        fn session_did_resign_active(&self, _notification: &NSNotification) {
            self.ivars().is_off_console.set(true);
            self.lock_may_have_changed();
        }

        #[unsafe(method(sessionDidBecomeActive:))]
        fn session_did_become_active(&self, _notification: &NSNotification) {
            self.ivars().is_off_console.set(false);
            self.lock_may_have_changed();
        }
    }
);

impl ScreenLockWatch {
    pub(crate) fn start(main_thread: MainThreadMarker) -> Retained<Self> {
        let session = CGSessionCopyCurrentDictionary();
        // SAFETY: the keys of the session dictionary are strings and its values are objects of
        // Core Foundation.
        let session = session
            .as_deref()
            .map(|session| unsafe { session.cast_unchecked::<CFString, CFType>() });
        let shows_lock_window = session_says(session, SCREEN_IS_LOCKED_KEY);
        let is_off_console = !session_says(session, ON_CONSOLE_KEY);
        let watch = Self::alloc(main_thread).set_ivars(ScreenLockState {
            shows_lock_window: Cell::new(shows_lock_window),
            is_off_console: Cell::new(is_off_console),
            was_locked: Cell::new(shows_lock_window || is_off_console),
            handler: RefCell::new(None),
        });
        // SAFETY: the superclass initializes an object with no arguments.
        let watch: Retained<Self> = unsafe { msg_send![super(watch), init] };
        watch.observe();
        watch
    }

    pub(crate) fn is_locked(&self) -> bool {
        let state = self.ivars();
        state.shows_lock_window.get() || state.is_off_console.get()
    }

    /// Names what runs on a later turn of the run loop once the screen locks or unlocks, in
    /// place of what was named before.
    pub(crate) fn set_handler(&self, handler: LockHandler) {
        self.ivars().handler.replace(Some(handler));
    }

    /// The watch hears nothing more.
    pub(crate) fn stop(&self) {
        let observer: &AnyObject = self;
        // SAFETY: the watch was added as an observer when it started.
        unsafe {
            NSDistributedNotificationCenter::defaultCenter().removeObserver(observer);
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(observer);
        }
    }

    /// `AppKit` holds back the distributed notifications of an application that is not active,
    /// and the screen locks while another one is in front: they are asked for at once.
    fn observe(&self) {
        let observer: &AnyObject = self;
        let distributed = NSDistributedNotificationCenter::defaultCenter();
        let workspace: Retained<NSNotificationCenter> = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: the watch implements the selectors, each taking the notification, and it stops
        // observing when the application is dropped. The names of the workspace are constants of
        // `AppKit`.
        unsafe {
            distributed.addObserver_selector_name_object_suspensionBehavior(
                observer,
                sel!(screenIsLocked:),
                Some(ns_string!("com.apple.screenIsLocked")),
                None,
                NSNotificationSuspensionBehavior::DeliverImmediately,
            );
            distributed.addObserver_selector_name_object_suspensionBehavior(
                observer,
                sel!(screenIsUnlocked:),
                Some(ns_string!("com.apple.screenIsUnlocked")),
                None,
                NSNotificationSuspensionBehavior::DeliverImmediately,
            );
            workspace.addObserver_selector_name_object(
                observer,
                sel!(sessionDidResignActive:),
                Some(NSWorkspaceSessionDidResignActiveNotification),
                None,
            );
            workspace.addObserver_selector_name_object(
                observer,
                sel!(sessionDidBecomeActive:),
                Some(NSWorkspaceSessionDidBecomeActiveNotification),
                None,
            );
        }
    }

    /// When the screen came to count otherwise, the handler hears of it on a later turn of the
    /// run loop.
    fn lock_may_have_changed(&self) {
        let is_locked = self.is_locked();
        if self.ivars().was_locked.replace(is_locked) == is_locked {
            return;
        }
        let watch = Weak::from_retained(&self.retain());
        main_queue::run_soon(
            Box::new(move || {
                if let Some(watch) = watch.load() {
                    watch.tell(is_locked);
                }
            }),
            self.mtm(),
        );
    }

    /// The handler is cloned out of its cell before it runs, so that it may name another.
    fn tell(&self, is_locked: bool) {
        let handler = self.ivars().handler.borrow().clone();
        if let Some(handler) = handler {
            handler(is_locked);
        }
    }
}

/// Whether the session of the user, as Core Graphics tells it now, holds `key` true. A process
/// outside a session of the window server has none: it is off the console.
fn session_says(session: Option<&CFDictionary<CFString, CFType>>, key: &'static str) -> bool {
    session
        .and_then(|session| session.get(&CFString::from_static_str(key)))
        .and_then(|value| value.downcast::<CFBoolean>().ok())
        .is_some_and(|flag| flag.as_bool())
}
