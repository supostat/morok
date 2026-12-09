use morok_platform::CapturedScissor;

/// The scissor of a batch clipped to the target, as the Metal pass clips it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScissorInTarget {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl ScissorInTarget {
    /// None when nothing of the scissor lies on the target: the batch is not drawn.
    pub(crate) fn of(scissor: CapturedScissor, target_width: usize, target_height: usize) -> Option<Self> {
        let left = scissor.x.min(target_width);
        let top = scissor.y.min(target_height);
        let right = (scissor.x + scissor.width).min(target_width);
        let bottom = (scissor.y + scissor.height).min(target_height);
        (right > left && bottom > top).then(|| Self {
            x: left as u32,
            y: top as u32,
            width: (right - left) as u32,
            height: (bottom - top) as u32,
        })
    }
}
