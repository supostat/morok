use std::fmt::{Debug, Formatter, Result};
use std::sync::Arc;

use dispatch2::MainThreadBound;
use objc2::MainThreadMarker;

use crate::main_queue;

/// What another thread hands its results to the main thread through: every message it sends
/// reaches the receiver of the application on the main thread, in the order that thread sent
/// them. A clone is another handle to the same receiver; every handle may go to any thread.
pub struct MainSender<Message: 'static> {
    receiver: Arc<Receiver<Message>>,
}

/// The receiver stays on the main thread, whichever thread holds a handle to it.
type Receiver<Message> = MainThreadBound<Box<dyn Fn(Message)>>;

impl<Message: Send + 'static> MainSender<Message> {
    pub(crate) fn new(receiver: Box<dyn Fn(Message)>, main_thread: MainThreadMarker) -> Self {
        Self {
            receiver: Arc::new(MainThreadBound::new(receiver, main_thread)),
        }
    }

    /// Hands `message` to the receiver on the main thread, on a later turn of its run loop.
    /// The calling thread does not wait.
    pub fn send(&self, message: Message) {
        let receiver = Arc::clone(&self.receiver);
        main_queue::post(move || {
            let main_thread = MainThreadMarker::new().expect("the main queue runs on the main thread");
            receiver.get(main_thread)(message);
        });
    }
}

impl<Message: 'static> Clone for MainSender<Message> {
    fn clone(&self) -> Self {
        Self {
            receiver: Arc::clone(&self.receiver),
        }
    }
}

impl<Message: 'static> Debug for MainSender<Message> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter.debug_struct("MainSender").finish_non_exhaustive()
    }
}

impl<Message: 'static> Drop for MainSender<Message> {
    /// The receiver lives on the main thread, and the last handle to it drops it there. A
    /// handle dropped on another thread passes a share of the receiver to the main thread
    /// first, so that its own share is never the last: the thread never waits for the main
    /// one, which may be waiting for it.
    fn drop(&mut self) {
        if MainThreadMarker::new().is_none() {
            let share = Arc::clone(&self.receiver);
            main_queue::post(move || drop(share));
        }
    }
}
