/// What one texel of a captured atlas page holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturedTexelFormat {
    /// One byte of coverage, tinted when drawn.
    R8Unorm,
    /// Four bytes of a premultiplied color, blue first.
    Bgra8Unorm,
}
