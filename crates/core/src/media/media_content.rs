use crate::geometry::size::Size;
use crate::media::canvas_id::CanvasId;
use crate::media::icon_id::IconId;
use crate::media::image_id::ImageId;
use crate::media::video_id::VideoId;

/// What a leaf shows besides its box: the picture of an image, the frame of a video, an icon or
/// a region the application draws.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum MediaContent {
    #[default]
    None,
    Image {
        image: ImageId,
        /// The size of the picture in CSS pixels once it is decoded; none while the box stands
        /// in for it.
        natural_size: Option<Size>,
    },
    Video {
        video: VideoId,
        /// The size of the frame the stream shows in CSS pixels; none while the box stands in
        /// for it.
        natural_size: Option<Size>,
    },
    Icon(IconId),
    Canvas(CanvasId),
}

impl MediaContent {
    /// The size of the picture or the frame a replaced element shows; none for other content
    /// and while the box stands in for it.
    pub(crate) fn natural_size(self) -> Option<Size> {
        match self {
            Self::Image { natural_size, .. } | Self::Video { natural_size, .. } => natural_size,
            Self::None | Self::Icon(_) | Self::Canvas(_) => None,
        }
    }
}
