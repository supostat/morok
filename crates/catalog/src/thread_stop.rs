use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Tells a thread a page started, and the receiver of what the thread sends, that the page
/// went: the page keeps the value, and the value raises the flag when the page drops it.
#[derive(Debug, Default)]
pub(crate) struct ThreadStop {
    stopped: Arc<AtomicBool>,
}

impl ThreadStop {
    /// The flag the thread and the receiver read, raised once the page went.
    pub(crate) fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stopped)
    }
}

impl Drop for ThreadStop {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}
