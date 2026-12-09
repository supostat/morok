use std::error::Error;
use std::fmt::{Display, Formatter, Result};

use morok_bench::BenchError;
use morok_platform::{RendererError, UncapturedFrame};

use crate::replayer_error::ReplayerError;

/// Why the probe could not measure; a measurement over a budget is not an error.
#[derive(Debug)]
pub enum ProbeError {
    /// The harness of the bench could not read its budgets, build its scene or launch a process.
    Bench(BenchError),
    /// The kit could not create its renderer.
    Renderer(RendererError),
    /// wgpu gave no Metal device.
    Replayer(ReplayerError),
    /// The target of the kit handed out no capture of a frame to replay.
    Uncaptured(UncapturedFrame),
    /// The process of the wgpu cold start drew its first frame without printing how long its
    /// pipelines took.
    NoPipelineSpan { printed: Vec<String> },
}

impl Display for ProbeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Bench(error) => write!(formatter, "{error}"),
            Self::Renderer(error) => write!(formatter, "{error}"),
            Self::Replayer(error) => write!(formatter, "{error}"),
            Self::Uncaptured(reason) => write!(formatter, "a frame of the reference scene is not captured: {reason}"),
            Self::NoPipelineSpan { printed } => write!(
                formatter,
                "the wgpu cold start printed no span of its pipelines before its first frame, only {printed:?}"
            ),
        }
    }
}

impl Error for ProbeError {}

impl From<BenchError> for ProbeError {
    fn from(error: BenchError) -> Self {
        Self::Bench(error)
    }
}

impl From<RendererError> for ProbeError {
    fn from(error: RendererError) -> Self {
        Self::Renderer(error)
    }
}

impl From<ReplayerError> for ProbeError {
    fn from(error: ReplayerError) -> Self {
        Self::Replayer(error)
    }
}

impl From<UncapturedFrame> for ProbeError {
    fn from(reason: UncapturedFrame) -> Self {
        Self::Uncaptured(reason)
    }
}
