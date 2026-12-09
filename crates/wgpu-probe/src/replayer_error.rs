use std::error::Error;
use std::fmt::{Display, Formatter, Result};

use wgpu::{RequestAdapterError, RequestDeviceError};

/// Why the replayer could not get a device of wgpu.
#[derive(Debug)]
pub enum ReplayerError {
    /// wgpu found no adapter on the Metal backend.
    NoMetalAdapter(RequestAdapterError),
    /// The adapter refused to open a device.
    DeviceRefused(RequestDeviceError),
}

impl Display for ReplayerError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::NoMetalAdapter(error) => write!(formatter, "wgpu found no Metal adapter: {error}"),
            Self::DeviceRefused(error) => write!(formatter, "the Metal adapter of wgpu opened no device: {error}"),
        }
    }
}

impl Error for ReplayerError {}
