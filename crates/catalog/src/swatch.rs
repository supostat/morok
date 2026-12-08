use morok::BgraPixels;

const WIDTH: u32 = 160;
const HEIGHT: u32 = 100;
/// The blue every pixel of the swatch carries.
const BLUE: u8 = 192;

/// The pixels of the swatch the catalog computes rather than decodes: red grows from its left
/// edge to its right, green from its top edge to its bottom, over a blue of their own.
pub fn swatch_pixels() -> BgraPixels {
    let mut bytes = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        let green = channel_along(y, HEIGHT);
        for x in 0..WIDTH {
            bytes.extend_from_slice(&[BLUE, green, channel_along(x, WIDTH), u8::MAX]);
        }
    }
    BgraPixels::new(WIDTH, HEIGHT, bytes)
}

/// A channel that grows from none at the first pixel of a side to full at its last.
fn channel_along(position: u32, length: u32) -> u8 {
    (position * u32::from(u8::MAX) / (length - 1)) as u8
}
