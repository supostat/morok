use std::fmt::{self, Debug, Formatter};
use std::mem;
use std::time::Duration;

use morok_core::VideoId;
use morok_platform::{Renderer, VideoSource};

/// The sources of the video streams of an application, pulled by its windows at the time of
/// their frames. They are kept apart from the state of the application, so that a handler,
/// which runs while that state is borrowed, may still mark a stream changed or drop it.
pub(crate) struct VideoSources {
    streams: Vec<PulledStream>,
    /// The time of the last pull. The windows and overlays of one refresh of the screen tell
    /// its time a little apart, and a source is asked once per time.
    last_pull: Option<Duration>,
}

/// A stream of the renderer and the source of its frames.
struct PulledStream {
    video: VideoId,
    source: Box<dyn VideoSource>,
    /// Whether the source is to be asked for a frame in the next pull although it may not run.
    is_changed: bool,
    /// Whether the renderer was told that the stream runs.
    is_running: bool,
}

impl VideoSources {
    pub(crate) fn new() -> Self {
        Self {
            streams: Vec::new(),
            last_pull: None,
        }
    }

    /// Pulls the frames of `video` from `source` from here on, the first in the next pull
    /// whether the source runs or not.
    pub(crate) fn add(&mut self, video: VideoId, source: Box<dyn VideoSource>) {
        self.streams.push(PulledStream {
            video,
            source,
            is_changed: true,
            is_running: false,
        });
    }

    /// Asks the source of `video` for a frame in the next pull, although it may not run.
    ///
    /// # Panics
    ///
    /// When no source of `video` is pulled.
    pub(crate) fn mark_changed(&mut self, video: VideoId) {
        self.stream_mut(video).is_changed = true;
    }

    /// Pulls nothing more of `video` and hands its source back.
    ///
    /// # Panics
    ///
    /// When no source of `video` is pulled.
    pub(crate) fn remove(&mut self, video: VideoId) -> Box<dyn VideoSource> {
        let position = self
            .streams
            .iter()
            .position(|stream| stream.video == video)
            .unwrap_or_else(|| panic!("the source of {video:?} is pulled while its stream lives"));
        self.streams.swap_remove(position).source
    }

    /// Asks every source that runs, or that changed, for its frame at `now`, and hands the
    /// renderer each new frame and whether each stream runs. A time no later than that of the
    /// last pull asks nothing.
    pub(crate) fn pull(&mut self, now: Duration, renderer: &Renderer) {
        if self.last_pull.is_some_and(|last_pull| now <= last_pull) {
            return;
        }
        self.last_pull = Some(now);
        for stream in &mut self.streams {
            stream.pull(now, renderer);
        }
    }

    fn stream_mut(&mut self, video: VideoId) -> &mut PulledStream {
        self.streams
            .iter_mut()
            .find(|stream| stream.video == video)
            .unwrap_or_else(|| panic!("the source of {video:?} is pulled while its stream lives"))
    }
}

impl PulledStream {
    fn pull(&mut self, now: Duration, renderer: &Renderer) {
        let is_running = self.source.is_running();
        let is_changed = mem::take(&mut self.is_changed);
        if (is_running || is_changed)
            && let Some(frame) = self.source.frame_at(now)
        {
            renderer.show_video_frame(self.video, frame);
        }
        if is_running != self.is_running {
            renderer.set_video_running(self.video, is_running);
            self.is_running = is_running;
        }
    }
}

impl Debug for VideoSources {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VideoSources")
            .field(
                "streams",
                &self.streams.iter().map(|stream| stream.video).collect::<Vec<_>>(),
            )
            .field("last_pull", &self.last_pull)
            .finish_non_exhaustive()
    }
}
