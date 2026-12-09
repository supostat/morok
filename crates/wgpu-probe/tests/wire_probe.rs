//! The probe on its real modules: the frames of the reference scene of the bench replayed
//! through wgpu as Metal drew them, the process of the wgpu cold start reporting the span of
//! its pipelines, and the binary refusing a command it does not run.

use std::process::{Command, ExitCode, Stdio};

use morok_bench::{FramePipeline, ReferenceScene, launch_until_line};
use morok_platform::{CapturedBuffer, CapturedFrame, Renderer};
use morok_teststand::{Rendering, Stand, Thresholds, compare};
use morok_wgpu_probe::{Replayer, cold_start_probe, wgpu_cold_start};

const PROBE: &str = env!("CARGO_BIN_EXE_morok-wgpu-probe");
const FRAMES: usize = 5;
const COULD_NOT_RUN: i32 = 2;

fn main() -> ExitCode {
    let mut failures = Vec::new();
    replays_of_the_reference_scene_match_metal(&mut failures);
    the_wgpu_cold_start_reports_the_span_of_its_pipelines(&mut failures);
    the_probe_exits_2_on_a_command_it_does_not_run(&mut failures);
    if failures.is_empty() {
        println!("wire_probe: every expectation holds");
        ExitCode::SUCCESS
    } else {
        for failure in &failures {
            eprintln!("wire_probe: {failure}");
        }
        ExitCode::FAILURE
    }
}

/// Each frame the bench runs of the reference scene is captured and replayed: the replay draws
/// every instance of the capture, and its pixels match the Metal frame under the thresholds of
/// the stand.
fn replays_of_the_reference_scene_match_metal(failures: &mut Vec<String>) {
    let stand = Stand::of_workspace();
    let thresholds = Thresholds::read(&stand.thresholds_file).expect("the stand reads its thresholds");
    let renderer = Renderer::new().expect("the kit opens its renderer");
    let mut scene = ReferenceScene::changing();
    let mut pipeline = FramePipeline::new(&renderer, &mut scene).expect("the reference scene is built");
    let mut replayer = Replayer::new().expect("wgpu opens a Metal device");
    for frame in 0..FRAMES {
        pipeline.run_frame(&mut scene, frame);
        let capture = pipeline
            .capture()
            .expect("the target captures each frame of the reference scene");
        let held = instances_of(&capture);
        let drawn = replayer.draw(&capture).instances;
        if drawn != held {
            failures.push(format!(
                "frame {frame}: the replay drew {drawn} instances of the {held} the capture holds"
            ));
        }
        let metal = Rendering {
            image: pipeline.image(),
            boxes: Vec::new(),
        };
        let wgpu = Rendering {
            image: replayer.replay(&capture),
            boxes: Vec::new(),
        };
        let comparison = compare(&metal, &wgpu, &thresholds);
        if !comparison.matches() {
            failures.push(format!(
                "frame {frame} differs from the Metal frame: {:?}",
                comparison.mismatches
            ));
        }
    }
}

fn instances_of(capture: &CapturedFrame) -> usize {
    [&capture.rect_instances, &capture.glyph_instances]
        .into_iter()
        .map(|buffer: &CapturedBuffer| buffer.bytes.len() / buffer.stride)
        .sum()
}

/// The process of the wgpu cold start, launched once, prints the span its shader modules and
/// pipelines took before its first frame, and the span lies within its time to that frame.
fn the_wgpu_cold_start_reports_the_span_of_its_pipelines(failures: &mut Vec<String>) {
    let mut command = Command::new(PROBE);
    command.arg(wgpu_cold_start::COMMAND);
    let launch = launch_until_line(&mut command, cold_start_probe::FIRST_FRAME_LINE)
        .expect("the wgpu cold start draws its first frame");
    match wgpu_cold_start::pipeline_span(&launch.lines_before) {
        None => failures.push(format!(
            "the wgpu cold start printed no span of its pipelines, only {:?}",
            launch.lines_before
        )),
        Some(span) if span > launch.time_to_line => failures.push(format!(
            "the pipelines of the wgpu cold start took {span:?}, longer than its {:?} to the first frame",
            launch.time_to_line
        )),
        Some(_) => {}
    }
}

fn the_probe_exits_2_on_a_command_it_does_not_run(failures: &mut Vec<String>) {
    for arguments in [&[][..], &["no-such-command"][..]] {
        let status = Command::new(PROBE)
            .args(arguments)
            .stderr(Stdio::null())
            .status()
            .expect("the probe launches");
        if status.code() != Some(COULD_NOT_RUN) {
            failures.push(format!(
                "the probe run with {arguments:?} exits {:?}, not {COULD_NOT_RUN}",
                status.code()
            ));
        }
    }
}
