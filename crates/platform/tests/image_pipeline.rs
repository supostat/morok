mod support;

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::LazyLock;
use std::thread;
use std::time::{Duration, Instant};

use morok_core::{CanvasId, ElementId, ImageId, ImageStatus, Point, Rect, Role, Size};
use morok_platform::{
    BgraPixels, CanvasEncoder, CanvasPainter, FrameImage, OffscreenTarget, Picture, Renderer, RendererOptions,
    RingSector,
};
use morok_style::{Color, Token};
use support::Scene;

const SKY_PNG: &[u8] = include_bytes!("images/sky.png");
const SKY_JPEG: &[u8] = include_bytes!("images/sky.jpg");
const SKY_HEIC: &[u8] = include_bytes!("images/sky.heic");
const FIELD_PNG: &[u8] = include_bytes!("images/field.png");
const SKY_SIZE: Size = Size {
    width: 64.0,
    height: 48.0,
};
/// The sky at its middle, as the file encodes it.
const SKY_MIDDLE: [u8; 4] = [100, 141, 159, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];
/// Decoders of lossy formats and the GPU's filtering may move a channel this far.
const CHANNEL_TOLERANCE: i32 = 8;
const DECODING_TIMEOUT: Duration = Duration::from_secs(5);
/// The bytes of one `field.png` texture: 512 by 384 texels of four bytes.
const FIELD_BYTES: usize = 512 * 384 * 4;

fn renderer() -> &'static Renderer {
    static RENDERER: LazyLock<Renderer> = LazyLock::new(|| Renderer::new().expect("this Mac runs Metal 4"));
    &RENDERER
}

/// Hands the image in and waits for the decoder on its thread.
fn decoded(renderer: &Renderer, encoded: &[u8]) -> (Picture, Size) {
    let picture = renderer.add_image(encoded.to_vec());
    let started = Instant::now();
    loop {
        match renderer.image_status(picture.id()) {
            ImageStatus::Decoded(size) => return (picture, size),
            ImageStatus::Unreadable => panic!("the image is unreadable"),
            ImageStatus::Released => panic!("the test holds the picture"),
            ImageStatus::Decoding => {
                assert!(started.elapsed() < DECODING_TIMEOUT, "the image decodes in time");
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

fn assert_pixel_near(image: &FrameImage, x: usize, y: usize, expected: [u8; 4]) {
    let actual = image.pixel(x, y);
    let is_near = actual
        .iter()
        .zip(expected)
        .all(|(channel, expected)| (i32::from(*channel) - i32::from(expected)).abs() <= CHANNEL_TOLERANCE);
    assert!(
        is_near,
        "the pixel ({x}, {y}) is {actual:?}, expected about {expected:?}"
    );
}

/// A scene of one image element styled by `rules` on a 200 by 120 surface.
fn render_image(renderer: &Renderer, rules: &str, image: ImageId, size: Size) -> FrameImage {
    let mut scene = Scene::new(
        rules,
        Size {
            width: 200.0,
            height: 120.0,
        },
    );
    let element = scene.tree.create(Role::Image);
    scene.add_classes(element, &["picture"]);
    let root = scene.root();
    scene.tree.append_child(root, element);
    scene.tree.set_image(element, image, Some(size));
    scene.render(renderer, 1.0)
}

#[test]
fn png_jpeg_and_heic_decode_on_a_thread_of_their_own_to_the_same_size() {
    let renderer = renderer();
    for encoded in [SKY_PNG, SKY_JPEG, SKY_HEIC] {
        let picture = renderer.add_image(encoded.to_vec());
        let handed_in = renderer.image_status(picture.id());
        assert!(
            matches!(handed_in, ImageStatus::Decoding | ImageStatus::Decoded(_)),
            "the image is taken without waiting: {handed_in:?}"
        );
        let (_, size) = decoded(renderer, encoded);
        assert_eq!(size, SKY_SIZE);
    }
}

#[test]
fn data_that_is_no_image_is_reported_unreadable() {
    let renderer = renderer();
    let picture = renderer.add_image(b"not an image".to_vec());
    let started = Instant::now();
    while renderer.image_status(picture.id()) == ImageStatus::Decoding {
        assert!(started.elapsed() < DECODING_TIMEOUT, "the decoder gives up in time");
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(renderer.image_status(picture.id()), ImageStatus::Unreadable);
}

#[test]
fn an_image_filling_a_box_of_its_own_size_shows_its_pixels() {
    let renderer = renderer();
    let (picture, size) = decoded(renderer, SKY_PNG);
    let frame = render_image(
        renderer,
        ".picture { position: absolute; left: 20px; top: 10px; width: 64px; height: 48px; }",
        picture.id(),
        size,
    );

    assert_pixel_near(&frame, 52, 34, SKY_MIDDLE);
    assert_eq!(frame.pixel(10, 10), CLEAR);
}

#[test]
fn contain_leaves_the_sides_of_a_wider_box_clear_and_cover_fills_them() {
    let renderer = renderer();
    let (picture, size) = decoded(renderer, SKY_JPEG);
    let contained = render_image(
        renderer,
        ".picture { position: absolute; left: 20px; top: 10px; width: 128px; height: 48px; object-fit: contain; }",
        picture.id(),
        size,
    );
    let covered = render_image(
        renderer,
        ".picture { position: absolute; left: 20px; top: 10px; width: 128px; height: 48px; object-fit: cover; }",
        picture.id(),
        size,
    );

    assert_eq!(contained.pixel(30, 34), CLEAR);
    assert_pixel_near(&contained, 84, 34, SKY_MIDDLE);
    assert_eq!(contained.pixel(140, 34), CLEAR);
    assert_ne!(covered.pixel(30, 34), CLEAR);
    assert_ne!(covered.pixel(140, 34), CLEAR);
}

#[test]
fn an_image_without_pixels_yet_shows_its_box_alone() {
    let renderer = renderer();
    let picture = renderer.add_image(FIELD_PNG.to_vec());
    let mut scene = Scene::new(
        ".picture { position: absolute; left: 20px; top: 10px; width: 64px; height: 48px; \
         background-color: var(--color-red); }",
        Size {
            width: 200.0,
            height: 120.0,
        },
    );
    let element = scene.tree.create(Role::Image);
    scene.add_classes(element, &["picture"]);
    let root = scene.root();
    scene.tree.append_child(root, element);
    scene.tree.set_image(element, picture.id(), None);

    let frame = scene.render(renderer, 1.0);

    assert_eq!(frame.pixel(52, 34), [255, 0, 0, 255]);
}

/// A scene of one image element styled by `rules` on a 200 by 120 surface, showing no picture
/// yet.
fn scene_of_one_image(rules: &str) -> (Scene, ElementId) {
    let mut scene = Scene::new(
        rules,
        Size {
            width: 200.0,
            height: 120.0,
        },
    );
    let element = scene.tree.create(Role::Image);
    scene.add_classes(element, &["picture"]);
    let root = scene.root();
    scene.tree.append_child(root, element);
    (scene, element)
}

/// 32 by 24 pixels: opaque green on the left half, red at half coverage on the right.
fn green_and_faint_red_halves() -> BgraPixels {
    let mut bytes = Vec::with_capacity(32 * 24 * 4);
    for _row in 0..24 {
        for column in 0..32 {
            let blue_green_red_alpha = if column < 16 {
                [0, 160, 0, 255]
            } else {
                [0, 0, 128, 128]
            };
            bytes.extend_from_slice(&blue_green_red_alpha);
        }
    }
    BgraPixels::new(32, 24, bytes)
}

#[test]
fn pixels_handed_in_decoded_are_ready_at_once_and_show_as_given() {
    let renderer = renderer();
    let picture = renderer.add_pixels(green_and_faint_red_halves());
    let size = Size {
        width: 32.0,
        height: 24.0,
    };

    assert_eq!(renderer.image_status(picture.id()), ImageStatus::Decoded(size));
    let frame = render_image(
        renderer,
        ".picture { position: absolute; left: 20px; top: 10px; width: 32px; height: 24px; }",
        picture.id(),
        size,
    );

    assert_eq!(frame.pixel(28, 22), [0, 160, 0, 255], "the left half: opaque green");
    assert_eq!(
        frame.pixel(44, 22),
        [128, 0, 0, 128],
        "the right half: red at half coverage, premultiplied"
    );
    assert_eq!(frame.pixel(10, 10), CLEAR);
}

#[test]
#[should_panic(expected = "take 2 × 2 × 4 bytes, not 15")]
fn pixels_whose_bytes_do_not_fill_their_rows_are_refused() {
    BgraPixels::new(2, 2, vec![0; 15]);
}

#[test]
#[should_panic(expected = "have no pixel")]
fn pixels_with_a_side_of_zero_are_refused() {
    BgraPixels::new(0, 2, Vec::new());
}

#[test]
fn a_released_picture_is_reported_released_and_its_image_shows_its_box_alone() {
    let renderer = renderer();
    let (picture, size) = decoded(renderer, SKY_PNG);
    let (mut scene, element) = scene_of_one_image(
        ".picture { position: absolute; left: 20px; top: 10px; width: 64px; height: 48px; \
         background-color: var(--color-red); }",
    );
    scene.tree.set_image(element, picture.id(), Some(size));
    let image = picture.id();
    let held = picture.clone();

    drop(picture);
    let while_a_clone_holds_it = (renderer.image_status(image), scene.render(renderer, 1.0).pixel(52, 34));
    drop(held);
    let released = (renderer.image_status(image), scene.render(renderer, 1.0).pixel(52, 34));

    assert_eq!(while_a_clone_holds_it.0, ImageStatus::Decoded(SKY_SIZE));
    assert_ne!(while_a_clone_holds_it.1, [255, 0, 0, 255], "the picture covers its box");
    assert_eq!(
        released,
        (ImageStatus::Released, [255, 0, 0, 255]),
        "the last handle dropped, the image is its box alone"
    );
}

#[test]
fn a_picture_released_while_it_decodes_stays_released() {
    let renderer = renderer();
    let released = renderer.add_image(FIELD_PNG.to_vec()).id();
    let (_decoded_beside_it, _) = decoded(renderer, FIELD_PNG);
    thread::sleep(Duration::from_millis(50));

    assert_eq!(
        renderer.image_status(released),
        ImageStatus::Released,
        "a decoder that finishes after the release drops what it decoded"
    );
}

#[test]
fn the_texture_of_a_released_picture_leaves_once_every_renderer_that_drew_it_finished() {
    let renderer = Renderer::new().expect("this Mac runs Metal 4");
    let (picture, size) = decoded(&renderer, FIELD_PNG);
    let (mut scene, element) =
        scene_of_one_image(".picture { position: absolute; left: 0; top: 0; width: 128px; height: 96px; }");
    scene.tree.set_image(element, picture.id(), Some(size));
    scene.frame();
    let viewport = Size {
        width: 200.0,
        height: 120.0,
    };
    let mut first = OffscreenTarget::new(&renderer, viewport, 1.0);
    let mut second = OffscreenTarget::new(&renderer, viewport, 1.0);
    let mut dropped_after_drawing = OffscreenTarget::new(&renderer, viewport, 1.0);
    first.draw(scene.tree.display_list(), scene.tree.theme());
    second.draw(scene.tree.display_list(), scene.tree.theme());
    dropped_after_drawing.draw(scene.tree.display_list(), scene.tree.theme());
    drop(dropped_after_drawing);
    let drawn = renderer.image_statistics();

    drop(picture);
    let released = renderer.image_statistics();
    first.wait_until_drawn();
    second.wait_until_drawn();
    first.draw(scene.tree.display_list(), scene.tree.theme());
    first.wait_until_drawn();
    let finished = renderer.image_statistics();

    assert_eq!(
        (drawn.uploads, drawn.texture_bytes),
        (1, FIELD_BYTES),
        "three renderers draw one texture"
    );
    assert_eq!(released.texture_bytes, 0, "the released picture holds no texture");
    assert_eq!(
        (finished.texture_bytes, finished.retired_bytes, finished.uploads),
        (0, 0, 1),
        "the texture let go leaves once every renderer finished the frames that drew it"
    );
}

#[test]
fn large_images_are_dropped_from_their_textures_at_the_byte_budget_and_uploaded_again() {
    let renderer = Renderer::with_options(&RendererOptions {
        image_byte_budget: FIELD_BYTES + FIELD_BYTES / 2,
        ..RendererOptions::default()
    })
    .expect("this Mac runs Metal 4");
    let first = decoded(&renderer, FIELD_PNG);
    let second = decoded(&renderer, FIELD_PNG);
    let mut scene = Scene::new(
        ".picture { position: absolute; left: 0; top: 0; width: 128px; height: 96px; }",
        Size {
            width: 200.0,
            height: 120.0,
        },
    );
    let element = scene.tree.create(Role::Image);
    scene.add_classes(element, &["picture"]);
    let root = scene.root();
    scene.tree.append_child(root, element);
    let mut target = OffscreenTarget::new(
        &renderer,
        Size {
            width: 200.0,
            height: 120.0,
        },
        1.0,
    );
    let mut show = |(picture, size): &(Picture, Size)| {
        scene.tree.set_image(element, picture.id(), Some(*size));
        scene.frame();
        target.render(scene.tree.display_list(), scene.tree.theme());
    };

    show(&first);
    let after_first = renderer.image_statistics();
    show(&second);
    let after_second = renderer.image_statistics();
    show(&first);
    let after_third = renderer.image_statistics();

    assert_eq!((after_first.uploads, after_first.evictions), (1, 0));
    assert_eq!((after_second.uploads, after_second.evictions), (2, 1));
    assert_eq!((after_third.uploads, after_third.evictions), (3, 2));
    assert!(after_third.texture_bytes <= FIELD_BYTES + FIELD_BYTES / 2);
}

/// Fills a rectangle reaching far past the canvas.
struct SpillingPainter;

impl CanvasPainter for SpillingPainter {
    fn draw(&mut self, _canvas: CanvasId, encoder: &mut CanvasEncoder<'_>) {
        encoder.fill(
            Rect::new(-100.0, -100.0, 400.0, 400.0),
            Color {
                red: 0,
                green: 0,
                blue: 255,
                alpha: 1.0,
            },
        );
    }
}

#[test]
fn a_canvas_draw_stays_inside_the_content_box_of_its_element() {
    let renderer = renderer();
    let mut scene = Scene::new(
        ".drawing { position: absolute; left: 50px; top: 30px; width: 100px; height: 60px; }",
        Size {
            width: 200.0,
            height: 120.0,
        },
    );
    let element: ElementId = scene.tree.create(Role::Canvas);
    scene.add_classes(element, &["drawing"]);
    let root = scene.root();
    scene.tree.append_child(root, element);
    scene.tree.set_canvas(element, CanvasId(7));
    let mut target = OffscreenTarget::new(
        renderer,
        Size {
            width: 200.0,
            height: 120.0,
        },
        1.0,
    );
    target.set_canvas_painter(Box::new(SpillingPainter));
    scene.frame();

    let frame = target.render(scene.tree.display_list(), scene.tree.theme());

    assert_eq!(frame.pixel(100, 60), [0, 0, 255, 255]);
    assert_eq!(frame.pixel(51, 31), [0, 0, 255, 255]);
    assert_eq!(frame.pixel(49, 60), CLEAR);
    assert_eq!(frame.pixel(100, 91), CLEAR);
    assert_eq!(frame.pixel(10, 10), CLEAR);
}

/// Fills ring sectors in the color a token of the surface has under its theme.
struct RingPainter {
    sectors: Vec<RingSector>,
    color: Token<Color>,
}

impl CanvasPainter for RingPainter {
    fn draw(&mut self, _canvas: CanvasId, encoder: &mut CanvasEncoder<'_>) {
        let color = *encoder.theme().resolve(self.color);
        for sector in &self.sectors {
            encoder.fill_ring_sector(*sector, color);
        }
    }
}

/// A 100 by 100 canvas whose painter fills `sectors` around its middle in red.
fn render_ring_sectors(sectors: Vec<RingSector>) -> FrameImage {
    let viewport = Size {
        width: 100.0,
        height: 100.0,
    };
    let mut scene = Scene::new(".drawing { width: 100px; height: 100px; }", viewport);
    let element = scene.tree.create(Role::Canvas);
    scene.add_classes(element, &["drawing"]);
    let root = scene.root();
    scene.tree.append_child(root, element);
    scene.tree.set_canvas(element, CanvasId(1));
    let mut target = OffscreenTarget::new(renderer(), viewport, 1.0);
    target.set_canvas_painter(Box::new(RingPainter {
        sectors,
        color: scene.color_token("color-red"),
    }));
    scene.frame();
    target.render(scene.tree.display_list(), scene.tree.theme())
}

fn ring(start_angle: f32, end_angle: f32) -> RingSector {
    RingSector {
        center: Point { x: 50.0, y: 50.0 },
        inner_radius: 20.0,
        outer_radius: 40.0,
        start_angle,
        end_angle,
    }
}

#[test]
fn a_ring_sector_fills_between_its_radii_and_its_angles_in_a_color_of_the_theme() {
    const RED: [u8; 4] = [255, 0, 0, 255];

    let frame = render_ring_sectors(vec![ring(0.0, FRAC_PI_2)]);

    assert_eq!(
        frame.pixel(71, 71),
        RED,
        "the middle of the sector, below and right of the center"
    );
    assert_eq!(
        frame.pixel(80, 52),
        RED,
        "just past the start angle, which points right"
    );
    assert_eq!(frame.pixel(52, 80), RED, "just before the end angle, which points down");
    assert_eq!(frame.pixel(71, 28), CLEAR, "above the center: before the start angle");
    assert_eq!(frame.pixel(28, 71), CLEAR, "left of the center: past the end angle");
    assert_eq!(frame.pixel(57, 57), CLEAR, "inside the inner radius");
    assert_eq!(frame.pixel(82, 82), CLEAR, "outside the outer radius");
}

#[test]
fn a_ring_sector_of_a_whole_turn_is_a_whole_ring() {
    let frame = render_ring_sectors(vec![ring(-FRAC_PI_2, TAU - FRAC_PI_2)]);

    for (x, y) in [(50, 80), (50, 20), (20, 50), (80, 50), (71, 71)] {
        assert_eq!(frame.pixel(x, y), [255, 0, 0, 255], "the ring is filled at ({x}, {y})");
    }
    assert_eq!(frame.pixel(50, 50), CLEAR);
}
