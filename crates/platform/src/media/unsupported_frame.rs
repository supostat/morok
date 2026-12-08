use std::error::Error;
use std::fmt::{Display, Formatter, Result, Write};

/// Why a pixel buffer is not a frame the kit shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedFrame {
    /// The pixels are in another format than 32-bit BGRA; the code of Core Video names it.
    PixelFormat(u32),
    /// No `IOSurface` backs the buffer, so the GPU cannot read its pixels where they lie.
    NoSurface,
}

impl Display for UnsupportedFrame {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match *self {
            Self::PixelFormat(code) => {
                formatter.write_str("the frame is in the pixel format ")?;
                write_pixel_format(code, formatter)?;
                formatter.write_str(", not `BGRA`")
            }
            Self::NoSurface => formatter.write_str("no IOSurface backs the frame"),
        }
    }
}

impl Error for UnsupportedFrame {}

/// A code of Core Video as its four characters, as `420v`, when they are printable, and in
/// hexadecimal otherwise.
fn write_pixel_format(code: u32, formatter: &mut Formatter<'_>) -> Result {
    let characters = code.to_be_bytes();
    if !characters.iter().all(u8::is_ascii_graphic) {
        return write!(formatter, "{code:#010x}");
    }
    formatter.write_char('`')?;
    for character in characters {
        formatter.write_char(char::from(character))?;
    }
    formatter.write_char('`')
}
