/// What the user sees of an open window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowVisibility {
    /// On screen, wherever it stands: behind the windows of another application and on
    /// another desktop too.
    Shown,
    /// Minimised into the Dock.
    Miniaturized,
    /// Hidden with the application, by ⌘H or by a command of the system.
    Hidden,
}
