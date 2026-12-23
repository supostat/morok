use objc2_app_kit::{NSFloatingWindowLevel, NSStatusWindowLevel, NSWindowLevel};

/// How high a panel stands over the windows of every application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelLevel {
    /// Over the windows of every application, as a palette or a search field is.
    Floating,
    /// Over floating panels as well, as an indicator that must stay in sight is.
    AboveFloating,
}

impl PanelLevel {
    pub(crate) fn window_level(self) -> NSWindowLevel {
        match self {
            Self::Floating => NSFloatingWindowLevel,
            Self::AboveFloating => NSStatusWindowLevel,
        }
    }
}
