mod support;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use morok_core::accesskit::{NodeId, Role as NodeRole};
use morok_core::{DisplayItem, ElementId, FrameScheduler, Rect, Role, Size, VideoId, VideoStatus};
use support::Scene;

const SCREEN: &str = ".row { display: flex; align-items: flex-start; }\n\
    .framed { width: 40px; height: 30px; }";

const CLIP: VideoId = VideoId(3);
const FRAME_SIZE: Size = Size {
    width: 64.0,
    height: 48.0,
};
const FRAMED_SIZE: Size = Size {
    width: 40.0,
    height: 30.0,
};
const PAUSED_AND_WAITING: VideoStatus = VideoStatus::Waiting { is_running: false };

/// Counts the frames a tree asked its host for.
#[derive(Debug, Default)]
struct CountingScheduler {
    requested_frames: Rc<Cell<usize>>,
}

impl FrameScheduler for CountingScheduler {
    fn request_frame(&self) {
        self.requested_frames.set(self.requested_frames.get() + 1);
    }

    fn request_frame_at(&self, _time: Duration) {}
}

/// A row of a scene whose tree has a host, and the number of frames the tree asked for.
fn hosted_row() -> (Scene, ElementId, Rc<Cell<usize>>) {
    let mut scene = Scene::new(SCREEN);
    let row = scene.add(scene.root(), Role::Element, &["row"]);
    let requested_frames = Rc::new(Cell::new(0));
    scene.tree.set_frame_scheduler(Box::new(CountingScheduler {
        requested_frames: Rc::clone(&requested_frames),
    }));
    (scene, row, requested_frames)
}

/// A video in the row that shows the clip.
fn add_video(scene: &mut Scene, row: ElementId, class_names: &[&str]) -> ElementId {
    let video = scene.add(row, Role::Video, class_names);
    scene.tree.set_video(video, CLIP);
    video
}

/// Runs a frame as a host does, which tells the tree what every stream shows by `status`, and
/// returns how many frames the tree asked for in it.
fn hosted_frame(scene: &mut Scene, requested_frames: &Cell<usize>, status: VideoStatus) -> usize {
    let before = requested_frames.get();
    scene.videos.report(status);
    scene.frame();
    requested_frames.get() - before
}

/// The clip showing the frame of `serial`.
fn showing(serial: u64, is_running: bool) -> VideoStatus {
    VideoStatus::Showing {
        size: FRAME_SIZE,
        serial,
        is_running,
    }
}

/// Where the display list places the frame of every video it draws.
fn video_items(scene: &Scene) -> Vec<Rect> {
    scene
        .tree
        .display_list()
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Video { dest, .. } => Some(*dest),
            _ => None,
        })
        .collect()
}

#[test]
fn a_stream_that_waits_leaves_its_video_the_box_its_style_gives_it() {
    let (mut scene, row, requested_frames) = hosted_row();
    let framed = add_video(&mut scene, row, &["framed"]);
    let unstyled = add_video(&mut scene, row, &[]);

    let asked = hosted_frame(&mut scene, &requested_frames, PAUSED_AND_WAITING);

    assert_eq!(
        (
            scene.border_box(framed).size(),
            scene.border_box(unstyled).size(),
            asked
        ),
        (FRAMED_SIZE, Size::default(), 0),
        "a paused stream with no frame gives its video no size and asks for no frame"
    );
    assert_eq!(scene.tree.video(framed), Some(CLIP));
    assert!(
        video_items(&scene).is_empty(),
        "a video with no frame draws its box alone"
    );
}

#[test]
fn the_first_frame_gives_the_video_the_size_of_the_frame() {
    let (mut scene, row, requested_frames) = hosted_row();
    let video = add_video(&mut scene, row, &[]);
    hosted_frame(&mut scene, &requested_frames, PAUSED_AND_WAITING);

    hosted_frame(&mut scene, &requested_frames, showing(1, false));

    assert_eq!(scene.border_box(video).size(), FRAME_SIZE);
    assert_eq!(video_items(&scene), [scene.border_box(video)]);
}

#[test]
fn a_new_frame_damages_what_the_video_painted_and_the_same_frame_damages_nothing() {
    let (mut scene, row, requested_frames) = hosted_row();
    let video = add_video(&mut scene, row, &["framed"]);
    hosted_frame(&mut scene, &requested_frames, showing(1, false));
    hosted_frame(&mut scene, &requested_frames, showing(1, false));

    let asked_for_the_same_frame = hosted_frame(&mut scene, &requested_frames, showing(1, false));
    let damage_of_the_same_frame = scene.tree.damage().rectangles().to_vec();
    scene.videos.report(showing(2, false));
    let outcome = scene.frame();

    assert_eq!(
        (damage_of_the_same_frame, asked_for_the_same_frame),
        (Vec::new(), 0),
        "the frame the video shows already changes nothing"
    );
    assert_eq!(
        (scene.tree.damage().rectangles(), outcome.rebuilt_elements),
        ([scene.border_box(video)].as_slice(), 0),
        "a new frame damages the box the video painted and leaves the display list as it is"
    );
}

#[test]
fn a_running_stream_asks_for_a_frame_in_every_frame_and_a_paused_one_for_none() {
    let (mut scene, row, requested_frames) = hosted_row();
    add_video(&mut scene, row, &["framed"]);
    let waiting_and_running = hosted_frame(&mut scene, &requested_frames, VideoStatus::Waiting { is_running: true });
    hosted_frame(&mut scene, &requested_frames, showing(1, true));

    let running: Vec<usize> = (2..5)
        .map(|serial| hosted_frame(&mut scene, &requested_frames, showing(serial, true)))
        .collect();
    let still_running = hosted_frame(&mut scene, &requested_frames, showing(4, true));
    hosted_frame(&mut scene, &requested_frames, showing(5, false));
    let paused: Vec<usize> = (0..3)
        .map(|_| hosted_frame(&mut scene, &requested_frames, showing(5, false)))
        .collect();

    assert_eq!(
        waiting_and_running, 1,
        "a running stream asks for frames before its first"
    );
    assert_eq!(
        running,
        [1, 1, 1],
        "a running stream asks for the next frame in every frame"
    );
    assert_eq!(
        still_running, 1,
        "a running stream asks for a frame although its frame did not change"
    );
    assert_eq!(paused, [0, 0, 0], "a paused stream asks for no frame");
}

#[test]
fn a_running_stream_outside_the_tree_asks_for_no_frame() {
    let (mut scene, _, requested_frames) = hosted_row();
    let video = scene.tree.create(Role::Video);
    scene.tree.set_video(video, CLIP);

    let asked = hosted_frame(&mut scene, &requested_frames, showing(1, true));

    assert_eq!(asked, 0, "no frame shows a video outside the tree");
}

#[test]
fn a_released_stream_leaves_its_video_the_box_alone() {
    let (mut scene, row, requested_frames) = hosted_row();
    let framed = add_video(&mut scene, row, &["framed"]);
    let unstyled = add_video(&mut scene, row, &[]);
    hosted_frame(&mut scene, &requested_frames, showing(1, true));

    hosted_frame(&mut scene, &requested_frames, VideoStatus::Released);
    let asked_before = scene.videos.times_asked();
    let asked = hosted_frame(&mut scene, &requested_frames, showing(2, true));

    assert_eq!(
        (scene.border_box(framed).size(), scene.border_box(unstyled).size()),
        (FRAMED_SIZE, Size::default()),
        "a released stream gives its video no size"
    );
    assert!(video_items(&scene).is_empty(), "a released stream draws no frame");
    assert_eq!(
        (scene.videos.times_asked(), asked),
        (asked_before, 0),
        "the host is not asked of a stream it released again, and the tree asks for no frame"
    );
}

#[test]
fn a_removed_video_is_not_asked_of_any_more() {
    let (mut scene, row, requested_frames) = hosted_row();
    let video = add_video(&mut scene, row, &[]);
    hosted_frame(&mut scene, &requested_frames, showing(1, true));

    scene.tree.remove(video);
    let asked_before = scene.videos.times_asked();
    let asked = hosted_frame(&mut scene, &requested_frames, showing(2, true));

    assert_eq!((scene.videos.times_asked(), asked), (asked_before, 0));
}

#[test]
fn a_video_is_a_node_of_the_role_video_with_the_name_it_is_given() {
    let (mut scene, row, _) = hosted_row();
    let video = add_video(&mut scene, row, &["framed"]);
    scene.tree.set_accessible_role(video, Some(NodeRole::Video));
    scene.tree.set_accessible_name(video, "Holiday clip");
    scene.frame();

    let update = scene.tree.accessibility_tree();
    let node = update
        .nodes
        .iter()
        .find_map(|(id, node)| (*id == NodeId::from(video)).then_some(node))
        .expect("the video has a node");

    assert_eq!((node.role(), node.label()), (NodeRole::Video, Some("Holiday clip")));
}
