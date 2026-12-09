#![forbid(unsafe_code)]

use std::process::ExitCode;

use morok_wgpu_probe::{ProbeError, cold_start_probe, frame_probe, metal_cold_start, wgpu_cold_start};

const USAGE: &str = "usage: morok-wgpu-probe <frame | cold-start>";
/// The command names nothing the probe runs, or the probe could not measure; the probe judges
/// no budget, so a measurement over one still exits 0.
const COULD_NOT_RUN: u8 = 2;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [command] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(COULD_NOT_RUN);
    };
    let run: fn() -> Result<(), ProbeError> = match command.as_str() {
        frame_probe::COMMAND => frame_probe::run,
        cold_start_probe::COMMAND => cold_start_probe::run,
        metal_cold_start::COMMAND => metal_cold_start::run,
        wgpu_cold_start::COMMAND => wgpu_cold_start::run,
        _ => {
            eprintln!("no command is named `{command}`; {USAGE}");
            return ExitCode::from(COULD_NOT_RUN);
        }
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("morok-wgpu-probe: {error}");
            ExitCode::from(COULD_NOT_RUN)
        }
    }
}
