use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use morok::{BgraPixels, VideoFrame, VideoSource};

const FRAME_WIDTH: u32 = 192;
const FRAME_HEIGHT: u32 = 108;
/// How long the bands of the gradient take to move across a whole frame.
const PERIOD: Duration = Duration::from_secs(4);
/// The colors the bands pass through, red first, before they come back to the first.
const STOPS: [[f32; 3]; 3] = [[52.0, 120.0, 246.0], [175.0, 82.0, 222.0], [48.0, 176.0, 199.0]];
/// How far the bands lean over the height of a frame, as a share of the width of a frame.
const LEAN: f32 = 0.25;

/// A source that stands for a player: bands of color that move with the time they are asked
/// for, as a live feed does, drawn where a player would decode a frame. It runs while the clip
/// it serves plays.
#[derive(Debug)]
pub struct GradientSource {
    is_playing: Rc<Cell<bool>>,
}

impl GradientSource {
    pub(crate) fn new(is_playing: Rc<Cell<bool>>) -> Self {
        Self { is_playing }
    }
}

impl VideoSource for GradientSource {
    fn frame_at(&mut self, time: Duration) -> Option<VideoFrame> {
        Some(VideoFrame::from_pixels(&gradient_at(time)))
    }

    fn is_running(&self) -> bool {
        self.is_playing.get()
    }
}

/// The frame of the gradient at `time`: the bands stand where `time` has moved them.
fn gradient_at(time: Duration) -> BgraPixels {
    let phase = (time.as_secs_f64() / PERIOD.as_secs_f64()).fract() as f32;
    let mut bytes = Vec::with_capacity((FRAME_WIDTH * FRAME_HEIGHT * 4) as usize);
    for y in 0..FRAME_HEIGHT {
        let lean = y as f32 / FRAME_HEIGHT as f32 * LEAN;
        for x in 0..FRAME_WIDTH {
            let along = (x as f32 / FRAME_WIDTH as f32 + lean + phase).fract();
            let [red, green, blue] = color_along(along);
            bytes.extend_from_slice(&[blue, green, red, u8::MAX]);
        }
    }
    BgraPixels::new(FRAME_WIDTH, FRAME_HEIGHT, bytes)
}

/// The color of the bands at `along`, from 0 to 1 once around their stops.
fn color_along(along: f32) -> [u8; 3] {
    let position = along * STOPS.len() as f32;
    let from = STOPS[position as usize % STOPS.len()];
    let to = STOPS[(position as usize + 1) % STOPS.len()];
    let share = position.fract();
    [0, 1, 2].map(|channel| (from[channel] + (to[channel] - from[channel]) * share).round() as u8)
}
