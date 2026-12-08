use std::sync::Arc;

use crate::render::frame_clock::FrameClock;

/// A frame of one frame renderer the GPU has not finished yet.
#[derive(Debug)]
pub(crate) struct AwaitedFrame {
    pub(crate) clock: Arc<FrameClock>,
    pub(crate) frame: u64,
}

impl AwaitedFrame {
    pub(crate) fn has_finished(&self) -> bool {
        self.clock.has_finished(self.frame)
    }
}
