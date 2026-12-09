use std::time::Duration;

/// What a draw of a captured frame cost the CPU, from its first write of a buffer to the return
/// of its submit, and the instances it drew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayDraw {
    pub cpu_time: Duration,
    /// The heap allocations made over the same span.
    pub allocations: u64,
    pub instances: usize,
}
