use objc2::rc::Weak;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadOnly, Message, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationDidHideNotification, NSApplicationDidUnhideNotification,
    NSWindowDidDeminiaturizeNotification, NSWindowDidMiniaturizeNotification,
};
use objc2_foundation::NSNotificationCenter;

use super::{SurfaceView, VisibilityHandler};
use crate::main_queue;
use crate::window_visibility::WindowVisibility;

/// What the user sees of the window of the view: shown, minimised into the Dock, or hidden with
/// the application. Closing is no visibility: the handler does not hear of it.
impl SurfaceView {
    /// The view hears of its window minimised and back from the Dock, and of the application
    /// hidden and shown again, until it closes.
    pub(super) fn observe_visibility(&self) {
        let observer: &AnyObject = self;
        let notifications = NSNotificationCenter::defaultCenter();
        // SAFETY: the view implements the selectors, each taking the notification, and it stops
        // observing when it closes. The names are constants of `AppKit`.
        unsafe {
            for name in [NSWindowDidMiniaturizeNotification, NSWindowDidDeminiaturizeNotification] {
                notifications.addObserver_selector_name_object(
                    observer,
                    sel!(windowMiniaturizationDidChange:),
                    Some(name),
                    None,
                );
            }
            for name in [NSApplicationDidHideNotification, NSApplicationDidUnhideNotification] {
                notifications.addObserver_selector_name_object(
                    observer,
                    sel!(applicationHidingDidChange:),
                    Some(name),
                    None,
                );
            }
        }
    }

    /// What the user sees of the window, as `AppKit` told it last.
    ///
    /// # Panics
    ///
    /// When the view closed.
    pub(crate) fn visibility(&self) -> WindowVisibility {
        assert!(!self.is_closed(), "a closed window has no visibility");
        self.ivars().visibility.get()
    }

    /// Names what runs on a later turn of the run loop once the user sees the window otherwise,
    /// in place of what was named before.
    pub(crate) fn set_visibility_handler(&self, handler: VisibilityHandler) {
        self.ivars().visibility_handler.replace(Some(handler));
    }

    /// Reads from `AppKit` what the user sees of the window. When that changed, the handler
    /// hears of it on a later turn of the run loop, unless the window closed by then.
    pub(crate) fn read_visibility(&self) {
        let Some(window) = self.window() else {
            return;
        };
        let visibility = if NSApplication::sharedApplication(self.mtm()).isHidden() {
            WindowVisibility::Hidden
        } else if window.isMiniaturized() {
            WindowVisibility::Miniaturized
        } else {
            WindowVisibility::Shown
        };
        if self.ivars().visibility.replace(visibility) == visibility {
            return;
        }
        let view = Weak::from_retained(&self.retain());
        main_queue::run_soon(
            Box::new(move || {
                if let Some(view) = view.load() {
                    view.tell_visibility(visibility);
                }
            }),
            self.mtm(),
        );
    }

    /// The handler is cloned out of its cell before it runs, so that it may name another.
    fn tell_visibility(&self, visibility: WindowVisibility) {
        if self.is_closed() {
            return;
        }
        let handler = self.ivars().visibility_handler.borrow().clone();
        if let Some(handler) = handler {
            handler(visibility);
        }
    }
}
