use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::bench_error::BenchError;
use crate::timed_launch::TimedLaunch;

/// Starts the command as a process of its own and times it from asking the system for the
/// process to the process printing `line` on its standard output; hands back the lines it
/// printed before. The clock runs outside the process, so the time holds everything a start
/// costs: loading the binary and its libraries, and all the process does before the line.
pub fn launch_until_line(command: &mut Command, line: &str) -> Result<TimedLaunch, BenchError> {
    let executable = PathBuf::from(command.get_program());
    let no_launch = |error| BenchError::NoLaunch {
        executable: executable.clone(),
        error,
    };
    let started = Instant::now();
    let mut process = command.stdout(Stdio::piped()).spawn().map_err(no_launch)?;
    let output = process.stdout.take().expect("the output of the process is piped");
    let mut lines_before = Vec::new();
    let mut time_to_line = None;
    for printed in BufReader::new(output).lines() {
        let printed = printed.map_err(no_launch)?;
        if printed == line {
            time_to_line = Some(started.elapsed());
            break;
        }
        lines_before.push(printed);
    }
    let waited = started.elapsed();
    process.wait().map_err(no_launch)?;
    match time_to_line {
        Some(time_to_line) => Ok(TimedLaunch {
            time_to_line,
            lines_before,
        }),
        None => Err(BenchError::NoLine {
            executable,
            line: line.to_owned(),
            waited,
        }),
    }
}
