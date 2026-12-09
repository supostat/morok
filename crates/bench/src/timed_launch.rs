use std::time::Duration;

/// A process launched and followed until it printed the line it was awaited for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedLaunch {
    /// From asking the system for the process to reading the line.
    pub time_to_line: Duration,
    /// What the process printed before the line, a line each.
    pub lines_before: Vec<String>,
}
