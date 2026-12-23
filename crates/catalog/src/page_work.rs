use std::time::Duration;

use morok::components::view::Mount;
use morok::reactive::Signal;
use morok::{Application, MainSender, Runtime, Timer};

use crate::catalog::CatalogLink;
use crate::presence::Presence;
use crate::visibility_change::VisibilityChange;

/// What a page starts beside its components: threads that hand their results to the main
/// thread, and work by time; and what it reads of the catalog: the log of what the user sees of
/// it. It reaches the application of the catalog without keeping it, so a page gets none of it
/// once the catalog has closed, and none where it is mounted without an application. A clone is
/// another handle to the same application.
#[derive(Clone, Debug)]
pub struct PageWork {
    catalog: CatalogLink,
}

impl PageWork {
    pub(crate) fn of(catalog: CatalogLink) -> Self {
        Self { catalog }
    }

    /// The work of a page mounted without an application, as the bench mounts the pages it
    /// measures: no work a page asks for starts, so the answer of the page Answer does not
    /// grow there.
    pub fn detached() -> Self {
        Self {
            catalog: CatalogLink::detached(),
        }
    }

    /// A sender a thread of the page hands its results through; `receive` writes each into
    /// the signals on the main thread. None once the catalog has closed.
    pub(crate) fn sender<Message: Send + 'static>(
        &self,
        receive: impl Fn(&mut Runtime, Message) + 'static,
    ) -> Option<MainSender<Message>> {
        self.catalog.main_sender(receive)
    }

    /// The changes of what the user sees of the catalog, oldest first. None once the catalog
    /// has closed.
    pub(crate) fn visibility_changes(&self) -> Option<Signal<Vec<VisibilityChange>>> {
        self.catalog.visibility_changes()
    }

    /// Changes what the page Presence shows beyond the windows of the catalog once the event
    /// the application is handling is over; nothing once the catalog has closed.
    pub(crate) fn change_presence(&self, change: impl FnOnce(&Presence, &Application, &CatalogLink) + 'static) {
        self.catalog.change_presence(change);
    }

    /// Runs `work` on the signals every `interval` until the timer returned is dropped. None
    /// once the catalog has closed.
    pub(crate) fn every(&self, interval: Duration, mut work: impl FnMut(&mut Runtime) + 'static) -> Option<Timer> {
        let updating = self.catalog.clone();
        self.catalog
            .every(interval, move || updating.update(|runtime| work(runtime)))
    }
}

/// Keeps `value` for as long as the page shows: the scope of the page owns the signal that
/// holds it, and drops it when the page goes. The timers of a page and the stops of its threads
/// are kept so.
pub(crate) fn keep_while_shown<Value: 'static>(mount: &mut Mount<'_>, value: Value) {
    mount.runtime().signal(value);
}
