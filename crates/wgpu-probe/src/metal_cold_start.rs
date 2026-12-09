use std::borrow::Cow;

use morok_core::DisplayList;
use morok_platform::{OffscreenTarget, Renderer};
use morok_style::Theme;

use crate::cold_start_probe::{FIRST_FRAME_LINE, FIRST_FRAME_SCALE, FIRST_FRAME_VIEWPORT};
use crate::probe_error::ProbeError;

/// The command of the probe that runs as the process of the Metal cold start.
pub const COMMAND: &str = "cold-start-metal";

/// The cold start of the renderer of the kit: the renderer, a target of the surface of the
/// first frame, and an empty display list drawn into it and read back; then the line of the
/// first frame.
pub fn run() -> Result<(), ProbeError> {
    let renderer = Renderer::new()?;
    let mut target = OffscreenTarget::new(&renderer, FIRST_FRAME_VIEWPORT, FIRST_FRAME_SCALE);
    target.render(&DisplayList::default(), &theme_without_tokens());
    println!("{FIRST_FRAME_LINE}");
    Ok(())
}

/// An empty display list resolves no token, so its theme holds no value.
fn theme_without_tokens() -> Theme {
    Theme {
        colors: Cow::Borrowed(&[]),
        lengths: Cow::Borrowed(&[]),
        font_families: Cow::Borrowed(&[]),
        leadings: Cow::Borrowed(&[]),
        trackings: Cow::Borrowed(&[]),
        font_weights: Cow::Borrowed(&[]),
        shadows: Cow::Borrowed(&[]),
        durations: Cow::Borrowed(&[]),
        easings: Cow::Borrowed(&[]),
        opacities: Cow::Borrowed(&[]),
    }
}
