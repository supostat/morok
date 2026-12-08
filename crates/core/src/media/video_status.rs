use crate::geometry::size::Size;

/// What the host shows of a stream of video frames, and whether the stream runs: a running
/// stream may show a new frame in any frame of the tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VideoStatus {
    /// No frame has arrived yet.
    Waiting { is_running: bool },
    /// The stream shows a frame `size` pixels large; `serial` changes with every frame it shows.
    Showing { size: Size, serial: u64, is_running: bool },
    /// The application let the stream go: the host holds none of it any more.
    Released,
}
