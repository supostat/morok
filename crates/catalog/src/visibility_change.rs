use morok::WindowVisibility;

/// A change of what the user sees of the catalog, as the devices page lists it: a window gone
/// into the Dock, hidden with the catalog or back on screen, or the screen of the session
/// locked or unlocked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum VisibilityChange {
    Window {
        title: String,
        visibility: WindowVisibility,
    },
    ScreenLock {
        is_locked: bool,
    },
}

impl VisibilityChange {
    /// The line of the log that tells of the change.
    pub(crate) fn line(&self) -> String {
        match self {
            Self::Window { title, visibility } => {
                let seen = match visibility {
                    WindowVisibility::Shown => "Shown",
                    WindowVisibility::Miniaturized => "Miniaturized",
                    WindowVisibility::Hidden => "Hidden",
                };
                format!("{title}: {seen}")
            }
            Self::ScreenLock { is_locked: true } => String::from("Screen locked"),
            Self::ScreenLock { is_locked: false } => String::from("Screen unlocked"),
        }
    }
}
