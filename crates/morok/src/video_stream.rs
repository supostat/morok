use std::cell::RefCell;
use std::rc::Rc;

use morok_core::VideoId;

use crate::application::Application;
use crate::video_sources::VideoSources;

/// A stream of video frames the application shows, held while this value lives: a
/// [`Video`](morok_components::Video) shows its frames by its id. The windows of the application
/// ask its source for a frame at the time of every frame of the screen while the source runs.
///
/// Dropping it releases the stream: its frames leave once the frames of the screen that may
/// still read them have finished, and an element that still shows its id is its box alone. A
/// handler or an effect may drop one; a source may not.
#[derive(Debug)]
pub struct VideoStream {
    video: VideoId,
    sources: Rc<RefCell<VideoSources>>,
    application: Application,
}

impl VideoStream {
    pub(crate) fn new(video: VideoId, sources: Rc<RefCell<VideoSources>>, application: Application) -> Self {
        Self {
            video,
            sources,
            application,
        }
    }

    /// The id a [`Video`](morok_components::Video) shows the stream by.
    pub fn id(&self) -> VideoId {
        self.video
    }

    /// Tells the kit that the source has a frame to show although it may not run: after a seek,
    /// or when it starts. The windows of the application ask it for that frame in their next
    /// frame. A handler may call it.
    ///
    /// # Panics
    ///
    /// When called by a source.
    pub fn source_changed(&self) {
        self.sources.borrow_mut().mark_changed(self.video);
        self.application.request_frames_soon();
    }
}

impl Drop for VideoStream {
    fn drop(&mut self) {
        let source = self.sources.borrow_mut().remove(self.video);
        self.application.release_video(self.video);
        self.application.request_frames_soon();
        // What the source holds may hold a stream too: it goes once the sources are free.
        drop(source);
    }
}
