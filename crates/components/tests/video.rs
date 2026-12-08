mod support;

use morok_components::Video;
use morok_components::styles::CLASSES;
use morok_core::accesskit::Role as AccessibleRole;
use morok_core::{Role, Size, VideoId, VideoStatus};
use support::Stage;

const HOLIDAY: VideoId = VideoId(4);
const LECTURE: VideoId = VideoId(5);
const FRAME_SIZE: Size = Size {
    width: 160.0,
    height: 90.0,
};

/// A stream showing its first frame, paused.
const SHOWING: VideoStatus = VideoStatus::Showing {
    size: FRAME_SIZE,
    serial: 1,
    is_running: false,
};

#[test]
fn a_video_is_a_named_picture_of_the_video_role() {
    let mut stage = Stage::new();
    let video = stage.mount(|mount| Video::new(HOLIDAY, "Holiday at the lake").mount(mount));
    stage.frame();

    let tree = stage.tree();
    assert_eq!(
        (tree.role(video), tree.classes(video)),
        (Role::Video, [CLASSES.video].as_slice())
    );
    assert_eq!(tree.video(video), Some(HOLIDAY));
    let node = stage.accessible_node(video);
    assert_eq!(
        (node.role(), node.label()),
        (AccessibleRole::Video, Some("Holiday at the lake"))
    );
}

#[test]
fn a_video_takes_the_size_of_its_frame_from_the_host() {
    let mut stage = Stage::new();
    let video = stage.mount(|mount| Video::new(HOLIDAY, "Holiday").mount(mount));
    stage.frame();
    assert_eq!(
        stage.tree().border_box(video).size(),
        Size::default(),
        "before its first frame the video is its box alone"
    );

    stage.report_video(HOLIDAY, SHOWING);
    stage.frame();

    assert_eq!(stage.tree().border_box(video).size(), FRAME_SIZE);
}

#[test]
fn a_video_shows_the_stream_its_signal_names() {
    let mut stage = Stage::new();
    let shown = stage.runtime.signal(HOLIDAY);
    let video = stage.mount(move |mount| Video::new(shown, "Clip").mount(mount));
    stage.flush();
    stage.report_video(HOLIDAY, SHOWING);
    stage.frame();

    stage.runtime.set(shown, HOLIDAY);
    stage.frame();
    assert_eq!(
        stage.tree().border_box(video).size(),
        FRAME_SIZE,
        "the stream it shows written again keeps its size"
    );

    stage.runtime.set(shown, LECTURE);
    stage.frame();
    assert_eq!(stage.tree().video(video), Some(LECTURE));
    assert_eq!(
        stage.tree().border_box(video).size(),
        Size::default(),
        "another stream waits for a frame of its own"
    );
}
