use std::env;
use std::process::Command;
use std::time::Duration;

use morok_bench::{BenchError, Budgets, Milliseconds, TimedLaunch, launch_until_line, percentile_95};
use morok_core::Size;

use crate::probe_error::ProbeError;
use crate::{metal_cold_start, wgpu_cold_start};

/// The command of the probe that times the cold start of each renderer.
pub const COMMAND: &str = "cold-start";
/// What the process of a cold start prints once its renderer has drawn its first frame.
pub const FIRST_FRAME_LINE: &str = "first frame drawn";
/// The surface the first frame of either renderer is drawn on.
pub(crate) const FIRST_FRAME_VIEWPORT: Size = Size {
    width: 800.0,
    height: 600.0,
};
pub(crate) const FIRST_FRAME_SCALE: f32 = 2.0;

/// Launches the probe as the process of each renderer's cold start as often as the cold start
/// budget asks, the two renderers in turn and the warm-up launches unmeasured, and prints the
/// 95th percentile of each renderer's time to its first frame, and of the span the shader
/// modules and pipelines of wgpu took.
pub fn run() -> Result<(), ProbeError> {
    let budget = Budgets::of_workspace()?.cold_start;
    let mut metal = probe_command(metal_cold_start::COMMAND)?;
    let mut wgpu = probe_command(wgpu_cold_start::COMMAND)?;
    for _ in 0..budget.warm_up_launches {
        launch_until_line(&mut metal, FIRST_FRAME_LINE)?;
        launch_until_line(&mut wgpu, FIRST_FRAME_LINE)?;
    }
    let mut metal_launches = Vec::with_capacity(budget.measured_launches);
    let mut wgpu_launches = Vec::with_capacity(budget.measured_launches);
    for _ in 0..budget.measured_launches {
        metal_launches.push(launch_until_line(&mut metal, FIRST_FRAME_LINE)?);
        wgpu_launches.push(launch_until_line(&mut wgpu, FIRST_FRAME_LINE)?);
    }
    let pipeline_spans = wgpu_launches
        .iter()
        .map(|launch| {
            wgpu_cold_start::pipeline_span(&launch.lines_before).ok_or_else(|| ProbeError::NoPipelineSpan {
                printed: launch.lines_before.clone(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    println!("Metal cold start: p95 {}", time_to_first_frame(&metal_launches));
    println!("wgpu cold start: p95 {}", time_to_first_frame(&wgpu_launches));
    println!(
        "wgpu shader modules and pipelines: p95 {}",
        Milliseconds::of(percentile_95(pipeline_spans))
    );
    println!(
        "over {} launches of each after {} of warm-up",
        budget.measured_launches, budget.warm_up_launches
    );
    Ok(())
}

/// This binary, run with the command of a renderer's cold start.
fn probe_command(command: &str) -> Result<Command, BenchError> {
    let executable = env::current_exe().map_err(|error| BenchError::NoLaunch {
        executable: "morok-wgpu-probe".into(),
        error,
    })?;
    let mut probe = Command::new(executable);
    probe.arg(command);
    Ok(probe)
}

fn time_to_first_frame(launches: &[TimedLaunch]) -> Milliseconds {
    Milliseconds::of(percentile_95(
        launches
            .iter()
            .map(|launch| launch.time_to_line)
            .collect::<Vec<Duration>>(),
    ))
}
