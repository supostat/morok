use std::env;
use std::process::Command;

use crate::bench_error::BenchError;
use crate::cold_start_application::{COMMAND, FIRST_FRAME_LINE};
use crate::cold_start_budget::ColdStartBudget;
use crate::cold_start_gate;
use crate::cold_start_launch::launch_until_line;
use crate::verdict::Verdict;

/// Launches the application of the harness as often as the budget asks for, the launches of
/// the warm-up unmeasured, and holds the time each measured launch took to its first presented
/// frame against the cold start budget.
pub fn run(scenario: &str, budget: &ColdStartBudget) -> Result<Verdict, BenchError> {
    let mut application = application_command()?;
    for _ in 0..budget.warm_up_launches {
        launch_until_line(&mut application, FIRST_FRAME_LINE)?;
    }
    let launches = (0..budget.measured_launches)
        .map(|_| launch_until_line(&mut application, FIRST_FRAME_LINE).map(|launch| launch.time_to_line))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(cold_start_gate::judge(scenario, &launches, budget))
}

/// This binary, run as the application of the harness.
fn application_command() -> Result<Command, BenchError> {
    let executable = env::current_exe().map_err(|error| BenchError::NoLaunch {
        executable: "morok-bench".into(),
        error,
    })?;
    let mut command = Command::new(executable);
    command.arg(COMMAND);
    Ok(command)
}
