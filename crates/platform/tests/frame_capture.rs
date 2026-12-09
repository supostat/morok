mod support;

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use morok_core::{CanvasId, ElementId, Role, Size};
use morok_platform::{
    BgraPixels, CapturedBuffer, CapturedFrame, CapturedPipeline, CapturedTexelFormat, OffscreenTarget, Renderer,
    UncapturedFrame, VideoFrame,
};
use support::Scene;

const SURFACE: Size = Size {
    width: 240.0,
    height: 120.0,
};

/// A box with a border, rounded corners, a shadow and a linear gradient, whose corners clip
/// the line of text inside it, and a line of text beside it.
const CARD_AND_LABEL: &str = "\
    .card { position: absolute; left: 20px; top: 20px; width: 100px; height: 60px; overflow: hidden; \
      border: 4px solid var(--color-ink); border-radius: var(--radius-corner); box-shadow: var(--shadow-hard); \
      background-image: linear-gradient(90deg, var(--color-red), var(--color-blue)); \
      color: var(--color-paper); font-family: var(--font-ui); font-size: var(--text-md); \
      line-height: var(--text-leading); } \
    .label { position: absolute; left: 140px; top: 20px; width: 90px; height: 30px; \
      color: var(--color-ink); font-family: var(--font-ui); font-size: var(--text-md); \
      line-height: var(--text-leading); }";

/// The box most refused scenes draw their one element in.
const PLACED: &str = "position: absolute; left: 20px; top: 10px; width: 32px; height: 24px;";

/// One renderer for every scene, as an application has one for every surface.
fn renderer() -> &'static Renderer {
    static RENDERER: LazyLock<Renderer> = LazyLock::new(|| Renderer::new().expect("this Mac runs Metal 4"));
    &RENDERER
}

fn card_and_label() -> Scene {
    let mut scene = Scene::new(CARD_AND_LABEL, SURFACE);
    let card = scene.add(scene.root(), &["card"]);
    scene.add_text(card, "Morok");
    let label = scene.add(scene.root(), &["label"]);
    scene.add_text(label, "Beside");
    scene
}

/// A target of its own that drew one frame of the scene at `scale`.
fn drawn(scene: &mut Scene, scale: f32) -> OffscreenTarget {
    scene.scale = scale;
    scene.frame_with(renderer());
    let mut target = OffscreenTarget::new(renderer(), scene.viewport, scale);
    target.draw(scene.tree.display_list(), scene.tree.theme());
    target
}

fn captured(scene: &mut Scene) -> CapturedFrame {
    drawn(scene, 1.0)
        .capture()
        .unwrap_or_else(|refusal| panic!("the frame is captured, yet {refusal}"))
}

fn refusal(scene: &mut Scene) -> UncapturedFrame {
    match drawn(scene, 1.0).capture() {
        Ok(_) => panic!("the frame is refused"),
        Err(refusal) => refusal,
    }
}

/// A scene whose root holds one element of `role` placed by `PLACED`.
fn scene_of_one(role: Role) -> (Scene, ElementId) {
    let mut scene = Scene::new(&format!(".placed {{ {PLACED} }}"), SURFACE);
    let element = scene.tree.create(role);
    scene.add_classes(element, &["placed"]);
    scene.tree.append_child(scene.root(), element);
    (scene, element)
}

fn opaque_green(width: u32, height: u32) -> BgraPixels {
    BgraPixels::new(width, height, [0, 160, 0, 255].repeat((width * height) as usize))
}

fn buffers(frame: &CapturedFrame) -> [(&'static str, &CapturedBuffer); 6] {
    [
        ("uniforms", &frame.uniforms),
        ("rect instances", &frame.rect_instances),
        ("glyph instances", &frame.glyph_instances),
        ("gradient stops", &frame.gradient_stops),
        ("clips", &frame.clips),
        ("transforms", &frame.transforms),
    ]
}

fn entries(buffer: &CapturedBuffer) -> usize {
    buffer.bytes.len() / buffer.stride
}

#[test]
fn every_buffer_holds_whole_entries_of_its_stride() {
    let frame = captured(&mut card_and_label());

    for (name, buffer) in buffers(&frame) {
        assert!(buffer.stride > 0, "an entry of the {name} has bytes");
        assert!(!buffer.bytes.is_empty(), "the frame writes {name}");
        assert_eq!(
            buffer.bytes.len() % buffer.stride,
            0,
            "the {name} hold whole entries of {} bytes, yet {} bytes",
            buffer.stride,
            buffer.bytes.len()
        );
    }
}

#[test]
fn a_capture_has_the_pixel_size_of_its_target() {
    let frame = drawn(&mut card_and_label(), 2.0)
        .capture()
        .unwrap_or_else(|refusal| panic!("the frame is captured, yet {refusal}"));

    assert_eq!((frame.width, frame.height), (480, 240));
}

/// The batches of the pipelines `draws` accepts draw each of `instances` once, in the order
/// the instances were written.
fn assert_every_instance_drawn_once(
    frame: &CapturedFrame,
    name: &str,
    instances: &CapturedBuffer,
    draws: impl Fn(CapturedPipeline) -> bool,
) {
    let mut next_instance = 0;
    for batch in frame.batches.iter().filter(|batch| draws(batch.pipeline)) {
        assert_eq!(
            batch.first_instance, next_instance,
            "a {name} batch begins where the one before it ended"
        );
        assert!(batch.instance_count > 0, "a {name} batch draws an instance");
        next_instance += batch.instance_count;
    }
    assert_eq!(
        next_instance,
        entries(instances),
        "the {name} batches draw every {name} instance"
    );
}

#[test]
fn the_batches_draw_every_instance_once_in_the_order_written() {
    let frame = captured(&mut card_and_label());

    assert_every_instance_drawn_once(&frame, "rect", &frame.rect_instances, |pipeline| {
        pipeline == CapturedPipeline::Rects
    });
    assert_every_instance_drawn_once(&frame, "glyph", &frame.glyph_instances, |pipeline| {
        matches!(pipeline, CapturedPipeline::Glyphs { .. })
    });
}

#[test]
fn a_glyph_batch_reads_a_captured_page_that_holds_the_coverage_of_its_glyphs() {
    let frame = captured(&mut card_and_label());
    let glyph_pages: Vec<usize> = frame
        .batches
        .iter()
        .filter_map(|batch| match batch.pipeline {
            CapturedPipeline::Glyphs { page } => Some(page),
            CapturedPipeline::Rects => None,
        })
        .collect();

    assert!(!glyph_pages.is_empty(), "the text is drawn in glyph batches");
    for page in glyph_pages {
        let captured_page = frame.pages.get(page).unwrap_or_else(|| {
            panic!(
                "a glyph batch reads page {page}, yet {} pages are captured",
                frame.pages.len()
            )
        });
        assert_eq!(
            captured_page.format,
            CapturedTexelFormat::R8Unorm,
            "the text of a system font is coverage"
        );
        assert_eq!(captured_page.pixels.len(), captured_page.side * captured_page.side);
        assert!(
            captured_page.pixels.iter().any(|&coverage| coverage > 0),
            "the page holds the coverage of the glyphs"
        );
    }
}

#[test]
fn the_two_times_of_a_draw_lie_within_the_draw() {
    let mut scene = card_and_label();
    scene.frame_with(renderer());
    let mut target = OffscreenTarget::new(renderer(), scene.viewport, 1.0);

    let started = Instant::now();
    target.draw(scene.tree.display_list(), scene.tree.theme());
    let draw = started.elapsed();
    let frame = target
        .capture()
        .unwrap_or_else(|refusal| panic!("the frame is captured, yet {refusal}"));

    assert!(
        frame.instance_writing > Duration::ZERO,
        "writing the instances takes time"
    );
    assert!(
        frame.command_encoding > Duration::ZERO,
        "encoding the commands takes time"
    );
    assert!(
        frame.instance_writing + frame.command_encoding <= draw,
        "{:?} of writing and {:?} of encoding lie within the {draw:?} of the draw",
        frame.instance_writing,
        frame.command_encoding
    );
}

#[test]
fn a_frame_with_a_group_is_refused_as_a_group() {
    let mut scene = Scene::new(
        &format!(".faded {{ {PLACED} background-color: var(--color-red); opacity: 0.5; }}"),
        SURFACE,
    );
    scene.add(scene.root(), &["faded"]);

    assert_eq!(refusal(&mut scene), UncapturedFrame::Group);
}

#[test]
fn a_frame_with_a_picture_is_refused_as_a_picture() {
    let picture = renderer().add_pixels(opaque_green(32, 24));
    let (mut scene, element) = scene_of_one(Role::Image);
    scene.tree.set_image(
        element,
        picture.id(),
        Some(Size {
            width: 32.0,
            height: 24.0,
        }),
    );

    assert_eq!(refusal(&mut scene), UncapturedFrame::Picture);
}

#[test]
fn a_frame_with_a_video_is_refused_as_a_video() {
    let video = renderer().add_video();
    renderer().show_video_frame(video, VideoFrame::from_pixels(&opaque_green(32, 24)));
    let (mut scene, element) = scene_of_one(Role::Video);
    scene.tree.set_video(element, video);

    assert_eq!(refusal(&mut scene), UncapturedFrame::Video);
    renderer().release_video(video);
}

#[test]
fn a_frame_with_a_canvas_is_refused_as_a_canvas() {
    let (mut scene, element) = scene_of_one(Role::Canvas);
    scene.tree.set_canvas(element, CanvasId(1));

    assert_eq!(refusal(&mut scene), UncapturedFrame::Canvas);
}

#[test]
fn a_target_that_drew_nothing_is_refused() {
    let target = OffscreenTarget::new(renderer(), SURFACE, 1.0);

    assert_eq!(target.capture(), Err(UncapturedFrame::NothingDrawn));
}
