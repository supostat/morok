use std::cell::Cell;
use std::rc::Rc;

use morok::VideoStream;
use morok::core::VideoId;

use crate::gradient_source::GradientSource;

/// The clip a page of the catalog plays: the stream of a [`GradientSource`], shown while the
/// clip lives, and whether it plays.
#[derive(Debug)]
pub(crate) struct GradientClip {
    stream: VideoStream,
    is_playing: Rc<Cell<bool>>,
}

impl GradientClip {
    /// A clip that plays from its first frame on, whose source `add_source` hands the
    /// application; none once the application is gone.
    pub(crate) fn new(add_source: impl FnOnce(GradientSource) -> Option<VideoStream>) -> Option<Self> {
        let is_playing = Rc::new(Cell::new(true));
        let stream = add_source(GradientSource::new(Rc::clone(&is_playing)))?;
        Some(Self { stream, is_playing })
    }

    /// The id a `Video` shows the clip by.
    pub(crate) fn video(&self) -> VideoId {
        self.stream.id()
    }

    /// Plays the clip on from the frame of now, or holds it at the frame it shows.
    pub(crate) fn set_playing(&self, is_playing: bool) {
        let was_playing = self.is_playing.replace(is_playing);
        let starts = is_playing && !was_playing;
        if starts {
            self.stream.source_changed();
        }
    }
}
