use crate::media::video_id::VideoId;
use crate::media::video_status::VideoStatus;

/// The port through which the tree learns what its host shows of the videos it holds. The tree
/// decodes nothing: the platform implements the port with its renderer.
pub trait VideoStatuses {
    /// What the host shows of the stream `video`.
    fn video_status(&self, video: VideoId) -> VideoStatus;
}
