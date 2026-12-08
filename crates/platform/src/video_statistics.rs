/// What the frames of the video streams of a renderer hold now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VideoStatistics {
    /// The streams that show a frame.
    pub shown_frames: usize,
    /// The frames replaced or released that frames in flight may still read.
    pub retired_frames: usize,
    /// The textures the residency set of the videos holds: those of the frames shown and of
    /// the frames retired.
    pub resident_textures: usize,
}
