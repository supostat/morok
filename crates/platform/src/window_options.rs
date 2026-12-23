use morok_core::Size;

use crate::title_bar::TitleBar;

/// How a window opens.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    pub title: String,
    /// The size of the surface inside the window frame, in CSS pixels. Under
    /// [`TitleBar::UnderContent`] the surface takes the whole window, so this is the size of the
    /// window.
    pub content_size: Size,
    /// Whether the window shows what lies behind it on the screen, blurred by the system,
    /// wherever its surface draws nothing or draws with transparency.
    pub blur_behind: bool,
    /// Whether the title bar lies above the surface or over its top.
    pub title_bar: TitleBar,
}
