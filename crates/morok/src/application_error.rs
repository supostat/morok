use std::error::Error;
use std::fmt::{Display, Formatter, Result};

use morok_platform::RendererError;

/// Why [`Application::new`](crate::Application::new) could not start the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplicationError {
    /// The shared GPU resources could not be created.
    Renderer(RendererError),
    /// The style sheet does not hold this class of the kit under the ID the components look it
    /// up by: the stylesheets of the application were compiled before those of the kit, or
    /// without some of them.
    KitClassOutOfPlace(String),
}

impl Display for ApplicationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Renderer(error) => write!(formatter, "{error}"),
            Self::KitClassOutOfPlace(name) => write!(
                formatter,
                "the style sheet does not hold the class `.{name}` of the kit where the components look \
                 for it: compile the stylesheets of the kit first"
            ),
        }
    }
}

impl Error for ApplicationError {}

impl From<RendererError> for ApplicationError {
    fn from(error: RendererError) -> Self {
        Self::Renderer(error)
    }
}
