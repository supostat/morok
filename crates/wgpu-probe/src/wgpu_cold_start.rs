use std::time::Duration;

use crate::cold_start_probe::{FIRST_FRAME_LINE, FIRST_FRAME_SCALE, FIRST_FRAME_VIEWPORT};
use crate::probe_error::ProbeError;
use crate::replayer::Replayer;

/// The command of the probe that runs as the process of the wgpu cold start.
pub const COMMAND: &str = "cold-start-wgpu";

const PIPELINE_SPAN_PREFIX: &str = "shader modules and pipelines made in ";
const PIPELINE_SPAN_SUFFIX: &str = " ns";

/// The cold start of wgpu: the instance, the adapter and the device, the two shader modules and
/// the two pipelines, a target of the surface of the first frame, and one pass that clears it,
/// submitted and waited for; then the line of the span the shader modules and pipelines took,
/// and the line of the first frame.
pub fn run() -> Result<(), ProbeError> {
    let mut replayer = Replayer::new()?;
    replayer.clear(
        device_pixels(FIRST_FRAME_VIEWPORT.width),
        device_pixels(FIRST_FRAME_VIEWPORT.height),
    );
    replayer.wait_until_drawn();
    println!(
        "{PIPELINE_SPAN_PREFIX}{}{PIPELINE_SPAN_SUFFIX}",
        replayer.pipeline_making_time().as_nanos()
    );
    println!("{FIRST_FRAME_LINE}");
    Ok(())
}

/// The span of the shader modules and pipelines among the lines the process printed before its
/// first frame.
pub fn pipeline_span(printed: &[String]) -> Option<Duration> {
    printed.iter().find_map(|line| {
        let nanoseconds = line
            .strip_prefix(PIPELINE_SPAN_PREFIX)?
            .strip_suffix(PIPELINE_SPAN_SUFFIX)?;
        nanoseconds.parse().ok().map(Duration::from_nanos)
    })
}

fn device_pixels(css_pixels: f32) -> usize {
    (css_pixels * FIRST_FRAME_SCALE) as usize
}
