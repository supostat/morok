use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSPanel, NSResponder, NSWindow, NSWindowAnimationBehavior, NSWindowStyleMask,
};
use objc2_foundation::NSRect;

use crate::panel_level::PanelLevel;
use crate::panel_spaces::PanelSpaces;

define_class!(
    /// The window of a panel: no frame, no background and no shadow of its own, so that all it
    /// shows is what its surface draws. It takes the keyboard without making its application
    /// the active one, and never becomes the main window.
    #[unsafe(super(NSPanel, NSWindow, NSResponder))]
    #[thread_kind = MainThreadOnly]
    pub(crate) struct FloatingPanel;

    impl FloatingPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

impl FloatingPanel {
    pub(crate) fn new(
        main_thread: MainThreadMarker,
        frame: NSRect,
        level: PanelLevel,
        spaces: PanelSpaces,
    ) -> Retained<Self> {
        let panel = Self::alloc(main_thread).set_ivars(());
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: the superclass initializes a window with these four arguments, and the
        // panel is not released when closed: the value that opened it owns it.
        let panel: Retained<Self> = unsafe {
            let panel: Retained<Self> = msg_send![
                super(panel),
                initWithContentRect: frame,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ];
            panel.setReleasedWhenClosed(false);
            panel
        };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setHidesOnDeactivate(false);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setLevel(level.window_level());
        panel.setCollectionBehavior(spaces.collection_behavior());
        panel
    }
}
