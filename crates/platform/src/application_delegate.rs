use std::cell::RefCell;
use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationDelegate};

pub(crate) struct ApplicationDelegateState {
    reopen_handler: RefCell<Option<Rc<dyn Fn()>>>,
}

impl Debug for ApplicationDelegateState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("ApplicationDelegateState")
            .field("has_reopen_handler", &self.reopen_handler.borrow().is_some())
            .finish()
    }
}

define_class!(
    /// What `AppKit` asks about the life of the application: it keeps the application running
    /// once its last window closes, and tells the application of a click on its icon in the
    /// Dock while none of its windows is visible. It answers such a click with yes, so that
    /// `AppKit` brings back a minimised window by itself.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ApplicationDelegateState]
    #[derive(Debug)]
    pub(crate) struct ApplicationDelegate;

    unsafe impl NSObjectProtocol for ApplicationDelegate {}

    unsafe impl NSApplicationDelegate for ApplicationDelegate {
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn should_terminate_after_last_window_closed(&self, _application: &NSApplication) -> bool {
            false
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _application: &NSApplication, has_visible_windows: bool) -> bool {
            if !has_visible_windows {
                self.reopen();
            }
            true
        }
    }
);

impl ApplicationDelegate {
    pub(crate) fn new(main_thread: MainThreadMarker) -> Retained<Self> {
        let delegate = Self::alloc(main_thread).set_ivars(ApplicationDelegateState {
            reopen_handler: RefCell::new(None),
        });
        // SAFETY: the superclass initializes an object with no arguments.
        unsafe { msg_send![super(delegate), init] }
    }

    pub(crate) fn set_reopen_handler(&self, handler: Rc<dyn Fn()>) {
        self.ivars().reopen_handler.replace(Some(handler));
    }

    /// The handler is cloned out of its cell before it runs, so that it may name another one.
    fn reopen(&self) {
        let handler = self.ivars().reopen_handler.borrow().clone();
        if let Some(handler) = handler {
            handler();
        }
    }
}
