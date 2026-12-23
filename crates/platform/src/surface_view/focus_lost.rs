use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly, Message};

use super::{FocusLostHandler, SurfaceView};
use crate::main_queue;

/// The window of the view stopped taking the keyboard: another window of the application, or
/// another application, took it.
impl SurfaceView {
    /// Names what runs on a later turn of the run loop once the window stopped being the key
    /// window, in place of what was named before.
    pub(crate) fn set_focus_lost_handler(&self, handler: FocusLostHandler) {
        self.ivars().focus_lost_handler.replace(Some(handler));
    }

    /// The handler hears of it on a later turn of the run loop, unless the view closed by then.
    pub(super) fn focus_lost(&self) {
        let view = Weak::from_retained(&self.retain());
        main_queue::run_soon(
            Box::new(move || {
                if let Some(view) = view.load() {
                    view.tell_focus_lost();
                }
            }),
            self.mtm(),
        );
    }

    /// The handler is cloned out of its cell before it runs, so that it may name another.
    fn tell_focus_lost(&self) {
        if self.is_closed() {
            return;
        }
        let handler = self.ivars().focus_lost_handler.borrow().clone();
        if let Some(handler) = handler {
            handler();
        }
    }
}
