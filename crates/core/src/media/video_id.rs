/// A stream of video frames as the host names it: the tree carries the name from the
/// application to the renderer and reads nothing into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VideoId(pub u32);
