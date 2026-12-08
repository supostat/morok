use std::error::Error;
use std::fmt::{Display, Formatter, Result};
use std::path::PathBuf;

/// Why the fonts of a file were not registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontError {
    /// No file lies at the path.
    Missing(PathBuf),
    /// The file is no font the system reads.
    NotAFont(PathBuf),
    /// The system refused the file for another reason, which it gives.
    Refused { path: PathBuf, reason: String },
}

impl Display for FontError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Missing(path) => write!(formatter, "no font file lies at {}", path.display()),
            Self::NotAFont(path) => write!(formatter, "{} is not a font file the system reads", path.display()),
            Self::Refused { path, reason } => {
                write!(
                    formatter,
                    "the system did not register the fonts of {}: {reason}",
                    path.display()
                )
            }
        }
    }
}

impl Error for FontError {}
