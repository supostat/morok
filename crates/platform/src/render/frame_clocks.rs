use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use crate::render::awaited_frame::AwaitedFrame;
use crate::render::frame_clock::FrameClock;

/// The clocks of the frame renderers of a renderer that are alive. A clone is a handle to the
/// same clocks.
#[derive(Clone, Debug, Default)]
pub(crate) struct FrameClocks {
    clocks: Arc<Mutex<Vec<Weak<FrameClock>>>>,
}

impl FrameClocks {
    /// Counts the clock among those of the live frame renderers until it is dropped.
    pub(crate) fn register(&self, clock: &Arc<FrameClock>) {
        let mut clocks = self.lock();
        clocks.retain(|registered| registered.strong_count() > 0);
        clocks.push(Arc::downgrade(clock));
    }

    /// The last frame each live frame renderer handed to the GPU, where the GPU has not finished
    /// it yet. A frame renderer that is dropped has waited for its frames.
    pub(crate) fn frames_in_flight(&self) -> Vec<AwaitedFrame> {
        let mut clocks = self.lock();
        clocks.retain(|registered| registered.strong_count() > 0);
        clocks
            .iter()
            .filter_map(Weak::upgrade)
            .map(|clock| AwaitedFrame {
                frame: clock.submitted_frames(),
                clock,
            })
            .filter(|awaited| !awaited.has_finished())
            .collect()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Weak<FrameClock>>> {
        self.clocks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
