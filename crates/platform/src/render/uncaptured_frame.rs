use std::error::Error;
use std::fmt::{Display, Formatter, Result};

/// Why an offscreen target hands out no capture of its last frame: nothing was drawn yet, or
/// the frame draws something a capture does not hold, named by the first such command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UncapturedFrame {
    NothingDrawn,
    /// A group, drawn into a picture of its own and laid over the target.
    Group,
    Picture,
    Video,
    Canvas,
}

impl Display for UncapturedFrame {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter.write_str(match self {
            Self::NothingDrawn => "the target has drawn no frame yet",
            Self::Group => "the frame draws a group",
            Self::Picture => "the frame draws a picture",
            Self::Video => "the frame draws a video",
            Self::Canvas => "the frame draws a canvas",
        })
    }
}

impl Error for UncapturedFrame {}
