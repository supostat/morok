mod support;

use std::ptr::{self, NonNull};
use std::sync::LazyLock;

use morok_core::{ElementId, ImageId, Role, Size, VideoId, VideoStatus};
use morok_platform::{BgraPixels, FrameImage, OffscreenTarget, Renderer, UnsupportedFrame, VideoFrame};
use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, kCVPixelBufferIOSurfacePropertiesKey, kCVPixelFormatType_32BGRA,
    kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, kCVReturnSuccess,
};
use support::Scene;

const VIEWPORT: Size = Size {
    width: 200.0,
    height: 120.0,
};
const CLEAR: [u8; 4] = [0, 0, 0, 0];
const RED_BOX: [u8; 4] = [255, 0, 0, 255];
/// Opaque colors as a frame holds them, blue first, and as a rendered frame reads, red first.
const TEAL_FRAME: [u8; 4] = [160, 128, 0, 255];
const TEAL: [u8; 4] = [0, 128, 160, 255];
const ORANGE_FRAME: [u8; 4] = [0, 128, 240, 255];
const ORANGE: [u8; 4] = [240, 128, 0, 255];

fn renderer() -> &'static Renderer {
    static RENDERER: LazyLock<Renderer> = LazyLock::new(|| Renderer::new().expect("this Mac runs Metal 4"));
    &RENDERER
}

/// `width` by `height` pixels of one color, given blue first.
fn solid(width: u32, height: u32, blue_green_red_alpha: [u8; 4]) -> BgraPixels {
    BgraPixels::new(width, height, blue_green_red_alpha.repeat((width * height) as usize))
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

/// A stream of the renderer that shows a frame of the pixels.
fn stream_showing(renderer: &Renderer, pixels: &BgraPixels) -> VideoId {
    let video = renderer.add_video();
    renderer.show_video_frame(video, VideoFrame::from_pixels(pixels));
    video
}

/// A scene on a 200 by 120 surface whose root holds one element of `role` classed `picture`,
/// inside one classed `clip` when the rules name such a class.
fn scene_of_one(role: Role, rules: &str) -> (Scene, ElementId) {
    let mut scene = Scene::new(rules, VIEWPORT);
    let root = scene.root();
    let parent = if rules.contains(".clip") {
        scene.add(root, &["clip"])
    } else {
        root
    };
    let element = scene.tree.create(role);
    scene.add_classes(element, &["picture"]);
    scene.tree.append_child(parent, element);
    (scene, element)
}

fn render_video(renderer: &Renderer, rules: &str, video: VideoId) -> FrameImage {
    let (mut scene, element) = scene_of_one(Role::Video, rules);
    scene.tree.set_video(element, video);
    scene.render(renderer, 1.0)
}

fn render_picture(renderer: &Renderer, rules: &str, image: ImageId, size: Size) -> FrameImage {
    let (mut scene, element) = scene_of_one(Role::Image, rules);
    scene.tree.set_image(element, image, Some(size));
    scene.render(renderer, 1.0)
}

/// A pixel buffer of 16 by 16 pixels in the format, on an `IOSurface` or in memory.
fn pixel_buffer(pixel_format: u32, is_on_a_surface: bool) -> CFRetained<CVPixelBuffer> {
    let default_surface = CFDictionary::<CFString, CFType>::empty();
    // SAFETY: the key is a constant of Core Video.
    let surface_key = unsafe { kCVPixelBufferIOSurfacePropertiesKey };
    let attributes = is_on_a_surface
        .then(|| CFDictionary::<CFString, CFType>::from_slices(&[surface_key], &[default_surface.as_ref()]));
    let mut created: *mut CVPixelBuffer = ptr::null_mut();
    // SAFETY: the attributes map keys of pixel buffers to values of their types, and the buffer
    // is written to a local pointer.
    let result = unsafe {
        CVPixelBufferCreate(
            None,
            16,
            16,
            pixel_format,
            attributes.as_deref().map(CFDictionary::as_opaque),
            NonNull::from(&mut created),
        )
    };
    assert_eq!(result, kCVReturnSuccess, "Core Video makes the buffer");
    let created = NonNull::new(created).expect("Core Video returns the buffer it made");
    // SAFETY: a buffer Core Video creates is handed over with one reference, which is ours.
    unsafe { CFRetained::from_raw(created) }
}

#[test]
fn a_stream_tells_whether_it_runs_and_which_frame_it_shows() {
    let renderer = renderer();
    let video = renderer.add_video();
    let opened = renderer.video_status(video);
    renderer.set_video_running(video, true);
    let started = renderer.video_status(video);
    renderer.show_video_frame(video, VideoFrame::from_pixels(&solid(32, 24, TEAL_FRAME)));
    let first = renderer.video_status(video);
    renderer.show_video_frame(video, VideoFrame::from_pixels(&solid(32, 24, ORANGE_FRAME)));
    renderer.set_video_running(video, false);
    let second = renderer.video_status(video);
    renderer.release_video(video);

    let size = Size {
        width: 32.0,
        height: 24.0,
    };
    assert_eq!(
        [opened, started, first, second, renderer.video_status(video)],
        [
            VideoStatus::Waiting { is_running: false },
            VideoStatus::Waiting { is_running: true },
            VideoStatus::Showing {
                size,
                serial: 1,
                is_running: true
            },
            VideoStatus::Showing {
                size,
                serial: 2,
                is_running: false
            },
            VideoStatus::Released,
        ]
    );
}

#[test]
fn a_frame_made_from_pixels_fills_its_box_with_them() {
    let renderer = renderer();
    let video = stream_showing(renderer, &green_and_faint_red_halves());

    let frame = render_video(
        renderer,
        ".picture { position: absolute; left: 20px; top: 10px; width: 32px; height: 24px; }",
        video,
    );

    assert_eq!(frame.pixel(28, 22), [0, 160, 0, 255], "the left half: opaque green");
    assert_eq!(
        frame.pixel(44, 22),
        [128, 0, 0, 128],
        "the right half: red at half coverage, premultiplied"
    );
    assert_eq!(frame.pixel(10, 10), CLEAR);
}

/// A frame is drawn from a texture of its own, so the picture it is held against is one too
/// large for the color atlas.
#[test]
fn contain_and_cover_place_a_frame_as_they_place_a_picture() {
    let renderer = renderer();
    let pixels = solid(384, 288, TEAL_FRAME);
    let video = stream_showing(renderer, &pixels);
    let picture = renderer.add_pixels(pixels);
    let size = Size {
        width: 384.0,
        height: 288.0,
    };
    let rules = |fit: &str| {
        format!(
            ".picture {{ position: absolute; left: 20px; top: 10px; width: 128px; height: 48px; object-fit: {fit}; }}"
        )
    };

    let contained = render_video(renderer, &rules("contain"), video);
    let covered = render_video(renderer, &rules("cover"), video);

    assert_eq!(
        (
            contained.pixel(30, 34),
            contained.pixel(84, 34),
            contained.pixel(140, 34)
        ),
        (CLEAR, TEAL, CLEAR),
        "contain leaves the sides of a wider box clear"
    );
    assert_eq!(
        (covered.pixel(30, 34), covered.pixel(140, 34)),
        (TEAL, TEAL),
        "cover fills them"
    );
    assert!(
        contained == render_picture(renderer, &rules("contain"), picture.id(), size)
            && covered == render_picture(renderer, &rules("cover"), picture.id(), size),
        "a frame lies where a picture of its pixels lies"
    );
}

#[test]
fn a_rounded_parent_that_hides_its_overflow_clips_the_corners_of_a_frame() {
    let renderer = renderer();
    let video = stream_showing(renderer, &solid(64, 48, TEAL_FRAME));

    let frame = render_video(
        renderer,
        ".clip { position: absolute; left: 20px; top: 10px; width: 64px; height: 48px; \
         overflow: hidden; border-radius: 16px; }\n\
         .picture { display: block; width: 64px; height: 48px; }",
        video,
    );

    assert_eq!(frame.pixel(20, 10), CLEAR, "the corner is cut away");
    assert_eq!(frame.pixel(83, 57), CLEAR, "so is the opposite corner");
    assert_eq!(
        (frame.pixel(52, 12), frame.pixel(22, 34), frame.pixel(52, 34)),
        (TEAL, TEAL, TEAL),
        "the sides and the middle show the frame"
    );
}

#[test]
fn a_replaced_frame_shows_its_own_pixels_and_the_frame_before_retires() {
    let renderer = Renderer::new().expect("this Mac runs Metal 4");
    let video = stream_showing(&renderer, &solid(32, 24, TEAL_FRAME));
    let (mut scene, element) = scene_of_one(
        Role::Video,
        ".picture { position: absolute; left: 20px; top: 10px; width: 32px; height: 24px; }",
    );
    scene.tree.set_video(element, video);
    scene.frame_with(&renderer);
    let mut target = OffscreenTarget::new(&renderer, VIEWPORT, 1.0);
    let first = target.render(scene.tree.display_list(), scene.tree.theme());
    target.draw(scene.tree.display_list(), scene.tree.theme());

    renderer.show_video_frame(video, VideoFrame::from_pixels(&solid(32, 24, ORANGE_FRAME)));
    let replaced = renderer.video_statistics();
    target.wait_until_drawn();
    scene.frame_with(&renderer);
    let second = target.render(scene.tree.display_list(), scene.tree.theme());
    let finished = renderer.video_statistics();

    assert_eq!((first.pixel(36, 22), second.pixel(36, 22)), (TEAL, ORANGE));
    assert_eq!(replaced.shown_frames, 1);
    assert_eq!(
        replaced.resident_textures,
        replaced.shown_frames + replaced.retired_frames,
        "the frame before stays resident while a frame may read it, and only then"
    );
    assert_eq!(
        (
            finished.shown_frames,
            finished.retired_frames,
            finished.resident_textures
        ),
        (1, 0, 1),
        "the frame before leaves once the frames that may read it finished"
    );
}

#[test]
fn a_released_stream_draws_nothing_and_holds_no_texture() {
    let renderer = Renderer::new().expect("this Mac runs Metal 4");
    let video = stream_showing(&renderer, &solid(64, 48, TEAL_FRAME));
    let (mut scene, element) = scene_of_one(
        Role::Video,
        ".picture { position: absolute; left: 20px; top: 10px; width: 64px; height: 48px; \
         background-color: var(--color-red); }",
    );
    scene.tree.set_video(element, video);
    let shown = scene.render(&renderer, 1.0).pixel(52, 34);

    renderer.release_video(video);
    let released = scene.render(&renderer, 1.0).pixel(52, 34);
    scene.render(&renderer, 1.0);

    assert_eq!(shown, TEAL);
    assert_eq!(
        (renderer.video_status(video), released),
        (VideoStatus::Released, RED_BOX),
        "a released stream leaves its element the box alone"
    );
    assert_eq!(
        renderer.video_statistics(),
        morok_platform::VideoStatistics::default(),
        "its frame leaves once the frames that read it finished"
    );
}

#[test]
fn a_buffer_whose_pixels_are_not_bgra_is_refused_by_the_name_of_its_format() {
    let refused = VideoFrame::new(pixel_buffer(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, true))
        .expect_err("a frame of 4:2:0 is refused");

    assert_eq!(
        refused,
        UnsupportedFrame::PixelFormat(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange)
    );
    assert_eq!(
        refused.to_string(),
        "the frame is in the pixel format `420v`, not `BGRA`"
    );
}

#[test]
fn a_buffer_on_no_surface_is_refused() {
    let refused =
        VideoFrame::new(pixel_buffer(kCVPixelFormatType_32BGRA, false)).expect_err("a frame in memory is refused");

    assert_eq!(refused, UnsupportedFrame::NoSurface);
    assert_eq!(refused.to_string(), "no IOSurface backs the frame");
}

#[test]
fn a_buffer_of_bgra_on_a_surface_is_a_frame() {
    let frame = VideoFrame::new(pixel_buffer(kCVPixelFormatType_32BGRA, true)).expect("the frame is taken");

    assert_eq!((frame.width(), frame.height()), (16, 16));
}
