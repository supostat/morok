use objc2_app_kit::NSApplicationActivationPolicy;

/// Where the application shows itself to the user: in the Dock with a menu bar of its own, or
/// in the menu bar of the system alone, through its status item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockPresence {
    /// An icon in the Dock and a menu bar of its own while it is active.
    Shown,
    /// No icon in the Dock and no menu bar of its own; its windows stay open.
    MenuBarOnly,
}

impl DockPresence {
    pub(crate) fn activation_policy(self) -> NSApplicationActivationPolicy {
        match self {
            Self::Shown => NSApplicationActivationPolicy::Regular,
            Self::MenuBarOnly => NSApplicationActivationPolicy::Accessory,
        }
    }
}
