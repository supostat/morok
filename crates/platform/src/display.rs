use morok_core::Rect;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSScreen};
use objc2_foundation::{NSPoint, NSRect};

use crate::overlay::screen_space::ScreenSpace;

/// A display of the Mac, as the application finds it now. Rectangles are in points of the
/// desktop: from the top left corner of the main display, `y` growing downwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    /// The whole display.
    pub frame: Rect,
    /// The part of the display that neither the menu bar nor the Dock covers.
    pub visible: Rect,
    /// Device pixels per point on the display.
    pub scale: f32,
    /// Whether the pointer is on the display. One display has it.
    pub has_pointer: bool,
}

impl Display {
    /// Every display, the main one first.
    pub(crate) fn all(main_thread: MainThreadMarker) -> Vec<Self> {
        let screens = NSScreen::screens(main_thread).to_vec();
        let pointer = NSEvent::mouseLocation();
        let pointer_display = screens.iter().position(|screen| holds(screen.frame(), pointer));
        let desktop = ScreenSpace::current(main_thread);
        screens
            .iter()
            .enumerate()
            .map(|(index, screen)| Self {
                frame: desktop.of_desktop_rect(screen.frame()),
                visible: desktop.of_desktop_rect(screen.visibleFrame()),
                scale: screen.backingScaleFactor() as f32,
                has_pointer: pointer_display == Some(index),
            })
            .collect()
    }
}

/// Edges included: `AppKit` puts the pointer on the top edge of a display when it is at the
/// top row of its pixels.
fn holds(frame: NSRect, point: NSPoint) -> bool {
    (frame.origin.x..=frame.origin.x + frame.size.width).contains(&point.x)
        && (frame.origin.y..=frame.origin.y + frame.size.height).contains(&point.y)
}
