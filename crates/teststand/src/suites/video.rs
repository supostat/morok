use morok_components::Video;
use morok_core::{ElementId, Size};
use morok_css::SourceFile;

use crate::case::Case;
use crate::media_source::ImageSource;
use crate::moment::Moment;
use crate::scene::Scene;
use crate::suite::Suite;
use crate::suites::{component_stylesheet, kit_tokens};

pub(crate) const NAME: &str = "video";

const STYLESHEET_PATH: &str = "crates/teststand/suites/video.css";
const STYLESHEET: &str = include_str!("../../suites/video.css");

/// The one frame of the streams of the suite.
const SKY: ImageSource = ImageSource {
    encoded: include_bytes!("../../suites/images/sky.png"),
    media_type: Some("image/png"),
};

/// A stream that waits for its first frame.
const WAITING: ImageSource = ImageSource {
    encoded: b"no frame yet",
    media_type: None,
};

const OBJECT_FITS: [&str; 5] = ["fill", "contain", "cover", "none", "scale-down"];

/// A video under every `object-fit`, clipped by a rounded parent that hides its overflow, and
/// the video of the kit with a frame and waiting for one.
pub(crate) fn suite() -> Suite {
    Suite {
        name: NAME,
        tokens: kit_tokens(),
        component_stylesheets: vec![component_stylesheet("crates/components/src/video.css")],
        stylesheets: vec![SourceFile::new(STYLESHEET_PATH, STYLESHEET)],
        cases: vec![
            case("fits", 620.0, 240.0, fits),
            case("video-component", 520.0, 114.0, video_component),
        ],
    }
}

fn case(name: &'static str, width: f32, height: f32, build: fn(&mut Scene)) -> Case {
    Case {
        name,
        viewport: Size { width, height },
        build,
        moment: Moment::AtRest,
    }
}

fn stage(scene: &mut Scene) -> ElementId {
    scene.add(scene.root(), &["stage"])
}

/// A wide and a tall box under every `object-fit`, each the size of a parent with rounded
/// corners that hides what overflows it.
fn fits(scene: &mut Scene) {
    let stage = stage(scene);
    for proportion in ["wide", "tall"] {
        let row = scene.add(stage, &["clips"]);
        for fit in OBJECT_FITS {
            let clip = scene.add(row, &["clip", proportion]);
            scene.add_video(clip, &["frame", fit], SKY);
        }
    }
}

/// The video of the kit: a frame at its natural size, the same frame in a box of the suite
/// under `cover` and under `contain`, and a stream that waits, which leaves the box alone.
fn video_component(scene: &mut Scene) {
    let stage = stage(scene);
    let frames = scene.add(stage, &["video-frames"]);
    let sky = scene.video(SKY);
    let waiting = scene.video(WAITING);
    let natural = scene.add(frames, &["video-frame"]);
    scene.mount(natural, move |mount| Video::new(sky, "Sky").mount(mount));
    for fit in ["cover", "contain"] {
        let frame = scene.add(frames, &["video-frame", "boxed", fit]);
        scene.mount(frame, move |mount| Video::new(sky, "Sky").mount(mount));
    }
    let frame = scene.add(frames, &["video-frame", "boxed"]);
    scene.mount(frame, move |mount| Video::new(waiting, "Waiting").mount(mount));
}
