use morok_platform::{CapturedFrame, UncapturedFrame};
use morok_style::ColorScheme;

use crate::case_rendering::CaseRendering;

/// What the kit drew of a case under both color schemes, with the capture of each frame or the
/// reason its target gave none.
#[derive(Clone, Debug, PartialEq)]
pub struct CapturedCaseRendering {
    pub rendering: CaseRendering,
    pub light: Result<CapturedFrame, UncapturedFrame>,
    pub dark: Result<CapturedFrame, UncapturedFrame>,
}

impl CapturedCaseRendering {
    pub fn capture_under(&self, color_scheme: ColorScheme) -> &Result<CapturedFrame, UncapturedFrame> {
        match color_scheme {
            ColorScheme::Light => &self.light,
            ColorScheme::Dark => &self.dark,
        }
    }
}
