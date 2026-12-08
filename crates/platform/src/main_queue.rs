use std::cell::Cell;
use std::time::Duration;

use dispatch2::{DispatchQueue, DispatchTime, MainThreadBound};
use objc2::MainThreadMarker;

/// Runs `work` on the main thread on a later turn of the run loop, once what the application
/// is in the middle of now is over.
pub(crate) fn run_soon(work: Box<dyn FnOnce()>, main_thread: MainThreadMarker) {
    let work = bound_to_main_thread(work, main_thread);
    post(move || run_bound(&work));
}

/// Runs `work` on the main thread once `delay` has passed.
pub(crate) fn run_after(delay: Duration, work: Box<dyn FnOnce()>, main_thread: MainThreadMarker) {
    let work = bound_to_main_thread(work, main_thread);
    let when = DispatchTime::try_from(delay).unwrap_or(DispatchTime::FOREVER);
    DispatchQueue::main()
        .after(when, move || run_bound(&work))
        .expect("the main queue takes work for later");
}

/// Runs `work`, handed over from any thread, on the main thread on a later turn of its run
/// loop. The thread that posts it does not wait.
pub(crate) fn post(work: impl FnOnce() + Send + 'static) {
    DispatchQueue::main().exec_async(work);
}

type BoundWork = MainThreadBound<Cell<Option<Box<dyn FnOnce()>>>>;

fn bound_to_main_thread(work: Box<dyn FnOnce()>, main_thread: MainThreadMarker) -> BoundWork {
    MainThreadBound::new(Cell::new(Some(work)), main_thread)
}

fn run_bound(work: &BoundWork) {
    let main_thread = MainThreadMarker::new().expect("the main queue runs on the main thread");
    if let Some(work) = work.get(main_thread).take() {
        work();
    }
}
