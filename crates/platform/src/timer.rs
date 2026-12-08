use std::cell::{Cell, RefCell};
use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;
use std::time::Duration;

use objc2::MainThreadMarker;

use crate::main_queue;

/// Work the application asked to run later on the main thread, once or again and again. It
/// runs while this value lives: dropping the value cancels every run still to come.
#[must_use = "a timer is cancelled when it is dropped"]
pub struct Timer {
    cancelled: Rc<Cell<bool>>,
}

impl Timer {
    pub(crate) fn once(delay: Duration, work: impl FnOnce() + 'static, main_thread: MainThreadMarker) -> Self {
        let cancelled = Rc::new(Cell::new(false));
        let watched = Rc::clone(&cancelled);
        main_queue::run_after(
            delay,
            Box::new(move || {
                if !watched.get() {
                    work();
                }
            }),
            main_thread,
        );
        Self { cancelled }
    }

    pub(crate) fn repeating(interval: Duration, work: impl FnMut() + 'static, main_thread: MainThreadMarker) -> Self {
        let cancelled = Rc::new(Cell::new(false));
        run_again(
            interval,
            Rc::new(RefCell::new(work)),
            Rc::clone(&cancelled),
            main_thread,
        );
        Self { cancelled }
    }
}

impl Debug for Timer {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("Timer")
            .field("cancelled", &self.cancelled.get())
            .finish()
    }
}

impl Drop for Timer {
    /// A block given to the main queue cannot be withdrawn: it finds the timer cancelled when
    /// its time comes and does nothing.
    fn drop(&mut self) {
        self.cancelled.set(true);
    }
}

/// The next run is counted from the end of this one, so the time the work takes delays the
/// runs after it.
fn run_again(
    interval: Duration,
    work: Rc<RefCell<dyn FnMut()>>,
    cancelled: Rc<Cell<bool>>,
    main_thread: MainThreadMarker,
) {
    main_queue::run_after(
        interval,
        Box::new(move || {
            if cancelled.get() {
                return;
            }
            (work.borrow_mut())();
            if !cancelled.get() {
                run_again(interval, work, cancelled, main_thread);
            }
        }),
        main_thread,
    );
}
