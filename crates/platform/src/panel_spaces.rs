use objc2_app_kit::NSWindowCollectionBehavior;

/// On which desktops of the system a panel shows. Either way it shows over an application in
/// full screen and is left out when the user cycles through the windows from the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelSpaces {
    /// On every desktop: it stays in sight when the user goes to another one.
    EveryDesktop,
    /// On the desktop it opened on.
    CurrentDesktop,
}

impl PanelSpaces {
    pub(crate) fn collection_behavior(self) -> NSWindowCollectionBehavior {
        let beside_every_window = NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Transient
            | NSWindowCollectionBehavior::IgnoresCycle;
        match self {
            Self::EveryDesktop => beside_every_window | NSWindowCollectionBehavior::CanJoinAllSpaces,
            Self::CurrentDesktop => beside_every_window,
        }
    }
}
