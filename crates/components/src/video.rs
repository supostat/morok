use morok_core::accesskit::Role as AccessibleRole;
use morok_core::{ElementId, VideoId};

use crate::styles::CLASSES;
use crate::view::{Mount, Property};

/// The frames of a stream the application shows, one at a time: at the size of the frame shown
/// unless the style of the element sizes it, and fitted into that box by the `object-fit` of
/// its style. Before the first frame, and once the stream is released, the element is its box
/// alone; an assistive technology reads its label all the same.
#[derive(Debug)]
pub struct Video {
    video: Property<VideoId>,
    label: Property<String>,
}

impl Video {
    /// A video of the stream `video` names, which an assistive technology calls `label`.
    pub fn new(video: impl Into<Property<VideoId>>, label: impl Into<Property<String>>) -> Self {
        Self {
            video: video.into(),
            label: label.into(),
        }
    }

    /// Builds the video: one element that shows the frames of its stream.
    pub fn mount(self, mount: &mut Mount<'_>) -> ElementId {
        mount
            .video(self.video)
            .class(CLASSES.video)
            .accessible_role(AccessibleRole::Video)
            .accessible_name(self.label)
            .id()
    }
}
