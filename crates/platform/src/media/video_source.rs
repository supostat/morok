use std::time::Duration;

use crate::media::video_frame::VideoFrame;

/// Where the frames of a video come from: a player of the application, a decoder or anything
/// that makes frames. The kit asks it for a frame at the time of every frame of the screen
/// while it runs, and once after the application tells the stream that its source changed.
///
/// The kit calls it on the main thread with the state of the application borrowed: it returns
/// at once, and calls nothing of the application and drops no stream.
pub trait VideoSource {
    /// The frame to show at `time` when it differs from the last frame given, none when the
    /// last one still stands. `time` is the time the frame of the screen is shown at, on the
    /// clock of `CACurrentMediaTime`: the host time a video output of `AVFoundation` takes.
    fn frame_at(&mut self, time: Duration) -> Option<VideoFrame>;

    /// Whether the frames move: a source that does not run is asked for a frame only after the
    /// application said it changed.
    fn is_running(&self) -> bool;
}
