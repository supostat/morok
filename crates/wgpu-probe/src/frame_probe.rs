use std::time::Duration;

use morok_bench::{Budgets, FramePipeline, Milliseconds, ReferenceScene, percentile_95};
use morok_platform::Renderer;

use crate::probe_error::ProbeError;
use crate::probed_frame::ProbedFrame;
use crate::replayer::Replayer;

/// The command of the probe that measures the frames of the reference scene.
pub const COMMAND: &str = "frame";

/// Runs the reference scene of the bench through the kit as the frame budgets sample it,
/// replays the capture of each frame through wgpu, and prints the 95th percentile of each time
/// of the projection and the most allocations a replay made, each beside its budget.
pub fn run() -> Result<(), ProbeError> {
    let budgets = Budgets::of_workspace()?;
    let renderer = Renderer::new()?;
    let mut scene = ReferenceScene::changing();
    let mut pipeline = FramePipeline::new(&renderer, &mut scene)?;
    let mut replayer = Replayer::new()?;
    let frame_budget = budgets.frame;
    let mut measured = Vec::with_capacity(frame_budget.measured_frames);
    for frame in 0..frame_budget.warm_up_frames + frame_budget.measured_frames {
        let probed = probe_frame(&mut pipeline, &mut scene, &mut replayer, frame)?;
        if frame >= frame_budget.warm_up_frames {
            measured.push(probed);
        }
    }

    let encoding_budget = budgets.stages.encoding;
    for (subject, time_of, budget) in [
        (
            "Metal encoding",
            ProbedFrame::metal_encoding as fn(&ProbedFrame) -> Duration,
            encoding_budget,
        ),
        ("Metal command encoding", ProbedFrame::command_encoding, encoding_budget),
        ("wgpu replay", ProbedFrame::replay, encoding_budget),
        ("projected encoding", ProbedFrame::projected_encoding, encoding_budget),
        ("projected total", ProbedFrame::projected_total, frame_budget.total),
    ] {
        let percentile = Milliseconds::of(percentile_95(measured.iter().map(time_of).collect()));
        println!("{subject}: p95 {percentile} (budget {budget})");
    }
    let most_allocations = measured
        .iter()
        .map(|probed| probed.replay.allocations)
        .max()
        .expect("the budget measures at least one frame");
    println!(
        "wgpu replay allocations: at most {most_allocations} (budget {})",
        frame_budget.allocations
    );
    println!(
        "over {} frames after {} of warm-up",
        frame_budget.measured_frames, frame_budget.warm_up_frames
    );
    Ok(())
}

/// One frame of the scene through the kit, then its capture drawn by wgpu; each GPU finishes
/// its frame before the next begins, so the frames do not overlap.
fn probe_frame(
    pipeline: &mut FramePipeline,
    scene: &mut ReferenceScene,
    replayer: &mut Replayer,
    frame: usize,
) -> Result<ProbedFrame, ProbeError> {
    let metal = pipeline.run_frame(scene, frame);
    let capture = pipeline.capture()?;
    let replay = replayer.draw(&capture);
    replayer.wait_until_drawn();
    Ok(ProbedFrame {
        metal,
        command_encoding: capture.command_encoding,
        replay,
    })
}
