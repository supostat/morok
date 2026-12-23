use morok_core::{Point, Size};

use crate::panel_level::PanelLevel;
use crate::panel_spaces::PanelSpaces;

/// How a panel opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelOptions {
    /// The size of the surface of the panel, in CSS pixels: the panel takes it in whole points.
    pub content_size: Size,
    /// Where the top left corner of the panel lies, in points of the desktop: from the top left
    /// corner of the main display, `y` growing downwards. The panel opens at the nearest whole
    /// point.
    pub top_left: Point,
    pub level: PanelLevel,
    pub spaces: PanelSpaces,
}
