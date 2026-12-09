use std::time::Duration;

use morok_bench::{FrameSample, Stage};

use crate::replay_draw::ReplayDraw;

/// One frame of the reference scene as the kit ran it on Metal, and its capture as wgpu drew
/// it. The projection puts the replay in place of the command encoding of Metal; the instance
/// writing of Metal stands for both renderers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProbedFrame {
    pub(crate) metal: FrameSample,
    /// The part of the Metal encoding from the instances written to the commands handed to the
    /// GPU.
    pub(crate) command_encoding: Duration,
    pub(crate) replay: ReplayDraw,
}

impl ProbedFrame {
    pub(crate) fn metal_encoding(&self) -> Duration {
        self.metal.time_of(Stage::Encoding)
    }

    pub(crate) fn command_encoding(&self) -> Duration {
        self.command_encoding
    }

    pub(crate) fn replay(&self) -> Duration {
        self.replay.cpu_time
    }

    pub(crate) fn projected_encoding(&self) -> Duration {
        self.with_replay_for_command_encoding(self.metal_encoding())
    }

    pub(crate) fn projected_total(&self) -> Duration {
        self.with_replay_for_command_encoding(self.metal.total())
    }

    fn with_replay_for_command_encoding(&self, metal_time: Duration) -> Duration {
        metal_time
            .checked_sub(self.command_encoding)
            .expect("the command encoding is a part of the encoding stage")
            + self.replay.cpu_time
    }
}
