use std::time::Duration;

/// How long the two parts of the last draw of a surface took.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawTimes {
    /// From the start of the draw until its instances were written.
    pub(crate) instance_writing: Duration,
    /// From then until the commands were handed to the GPU.
    pub(crate) command_encoding: Duration,
}
