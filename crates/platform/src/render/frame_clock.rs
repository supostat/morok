use std::sync::atomic::{AtomicU64, Ordering};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLDevice, MTLEvent, MTLSharedEvent};

/// A GPU that has not finished a frame of boxes after this long is not going to.
const FRAME_TIMEOUT_MILLISECONDS: u64 = 10_000;

/// How far the GPU has come with the frames of one frame renderer: how many the renderer handed
/// to it, and the event it signals with the number of every frame it finished.
#[derive(Debug)]
pub(crate) struct FrameClock {
    finished_frames: Retained<ProtocolObject<dyn MTLSharedEvent>>,
    submitted_frames: AtomicU64,
}

impl FrameClock {
    pub(crate) fn new(device: &ProtocolObject<dyn MTLDevice>) -> Self {
        Self {
            finished_frames: device.newSharedEvent().expect("Metal creates a shared event"),
            submitted_frames: AtomicU64::new(0),
        }
    }

    /// Counts a frame handed to the GPU and returns its number, which the GPU signals once it
    /// finished the frame.
    pub(crate) fn submit(&self) -> u64 {
        self.submitted_frames.fetch_add(1, Ordering::AcqRel) + 1
    }

    pub(crate) fn submitted_frames(&self) -> u64 {
        self.submitted_frames.load(Ordering::Acquire)
    }

    /// The event the GPU signals with the number of every frame it finished.
    pub(crate) fn finished_frames(&self) -> &ProtocolObject<dyn MTLEvent> {
        ProtocolObject::from_ref(&*self.finished_frames)
    }

    pub(crate) fn has_finished(&self, frame: u64) -> bool {
        self.finished_frames.signaledValue() >= frame
    }

    /// Blocks until the GPU has finished the frame.
    ///
    /// # Panics
    ///
    /// When the GPU does not finish the frame in time.
    pub(crate) fn wait_for(&self, frame: u64) {
        if self.has_finished(frame) {
            return;
        }
        assert!(
            self.finished_frames
                .waitUntilSignaledValue_timeoutMS(frame, FRAME_TIMEOUT_MILLISECONDS),
            "the GPU finishes frame {frame} within {FRAME_TIMEOUT_MILLISECONDS} ms"
        );
    }
}
