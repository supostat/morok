mod support;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use morok::components::Video;
use morok::core::{ElementId, Rect, Size};
use morok::{
    Application, BgraPixels, FrameImage, FrameStatistics, Styles, TitleBar, VideoFrame, VideoSource, VideoStream,
    Window, WindowOptions,
};
use support::Expectations;

const CONTENT_SIZE: Size = Size {
    width: 300.0,
    height: 200.0,
};
/// The pixels of a frame of the generated source.
const FRAME_WIDTH: u32 = 64;
const FRAME_HEIGHT: u32 = 36;
/// The frame a seek of the paused source lands on.
const SOUGHT_FRAME: u32 = 1000;
/// Long enough for a window to come on screen and for its first frames to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);
/// How long the source runs: some sixty frames of a screen at 60 Hz.
const RUNNING: Duration = Duration::from_secs(1);
/// The frames a source that runs for a second gives at least, on a screen that refreshes
/// sixty times a second or less often under load.
const LEAST_RUNNING_FRAMES: u64 = 10;
/// Long enough for a display link that should have stopped to show that it has not.
const IDLE: Duration = Duration::from_millis(1500);
/// How far a channel of a pixel may stray from the color of the frame.
const COLOR_TOLERANCE: u8 = 2;

/// What the test and the generated source share: where the source stands, whether it runs and
/// what it gave.
#[derive(Debug, Default)]
struct Reel {
    is_running: bool,
    /// The frame the source shows; it moves on by one each time a running source is asked.
    position: u32,
    last_given: Option<u32>,
    given_frames: u64,
    /// The times the source was asked at, in the order it was asked.
    asked_times: Vec<Duration>,
}

/// A source of solid frames whose color follows their number: it stands for a player.
struct GeneratedSource {
    reel: Rc<RefCell<Reel>>,
}

impl VideoSource for GeneratedSource {
    fn frame_at(&mut self, time: Duration) -> Option<VideoFrame> {
        let mut reel = self.reel.borrow_mut();
        reel.asked_times.push(time);
        if reel.is_running {
            reel.position += 1;
        }
        if reel.last_given == Some(reel.position) {
            return None;
        }
        reel.last_given = Some(reel.position);
        reel.given_frames += 1;
        Some(VideoFrame::from_pixels(&frame_pixels(reel.position)))
    }

    fn is_running(&self) -> bool {
        self.reel.borrow().is_running
    }
}

/// The opaque color of the frame of `number`, red first.
fn frame_color(number: u32) -> [u8; 3] {
    [200, (number * 37 % 200 + 20) as u8, (number * 91 % 200 + 20) as u8]
}

fn frame_pixels(number: u32) -> BgraPixels {
    let [red, green, blue] = frame_color(number);
    let pixel_count = (FRAME_WIDTH * FRAME_HEIGHT) as usize;
    BgraPixels::new(FRAME_WIDTH, FRAME_HEIGHT, [blue, green, red, 255].repeat(pixel_count))
}

struct Stage {
    application: Application,
    window: Window,
    expectations: Expectations,
    video: ElementId,
    reel: Rc<RefCell<Reel>>,
    stream: Option<VideoStream>,
    /// Where the video lay while its stream showed frames.
    shown_box: Rect,
}

impl Stage {
    /// Adds a running generated source and opens a window on a video of its stream.
    fn open() -> Self {
        let application = Application::new(Styles::of_kit()).expect("this Mac runs Metal 4");
        let reel = Rc::new(RefCell::new(Reel {
            is_running: true,
            ..Reel::default()
        }));
        let stream = application.add_video_source(GeneratedSource { reel: Rc::clone(&reel) });
        let options = WindowOptions {
            title: String::from("morok: video frames"),
            content_size: CONTENT_SIZE,
            blur_behind: false,
            title_bar: TitleBar::Standard,
        };
        let mut video = None;
        let window = application.open_window(&options, |mount| {
            mount
                .element()
                .children(|mount| {
                    let shown = Video::new(stream.id(), "Generated clip").mount(mount);
                    video = Some(shown);
                    [shown]
                })
                .id()
        });
        Self {
            application,
            window,
            expectations: Expectations::default(),
            video: video.expect("the window mounted its root component"),
            reel,
            stream: Some(stream),
            shown_box: Rect::default(),
        }
    }

    fn given_frames(&self) -> u64 {
        self.reel.borrow().given_frames
    }

    fn border_box(&self) -> Rect {
        self.window.with_tree(|tree| tree.border_box(self.video))
    }

    /// The color of the pixel at the middle of `area` in the frame the window drew last.
    fn color_in_the_middle_of(frame: &FrameImage, area: Rect) -> [u8; 3] {
        let scale = frame.width as f32 / CONTENT_SIZE.width;
        let x = ((area.x + area.width / 2.0) * scale) as usize;
        let y = ((area.y + area.height / 2.0) * scale) as usize;
        let [red, green, blue, _] = frame.pixel(x, y);
        [red, green, blue]
    }

    /// The color of the pixel in the bottom right corner of the frame, where nothing is drawn.
    fn background(frame: &FrameImage) -> [u8; 3] {
        let [red, green, blue, _] = frame.pixel(frame.width - 2, frame.height - 2);
        [red, green, blue]
    }

    fn a_running_source_gives_a_frame_to_every_frame_of_the_window(&mut self) {
        self.application.run_for(SETTLING);
        let opened = self.window.frame_statistics();
        self.expectations.expect(
            opened.presented_frames >= 1,
            "the window presents a first frame; is the display on?",
            &format!("{opened:?}"),
        );

        let given_before = self.given_frames();
        self.application.run_for(RUNNING);
        let ran = self.window.frame_statistics();
        let given = self.given_frames() - given_before;
        let presented = ran.presented_frames - opened.presented_frames;
        self.expectations.expect(
            given >= LEAST_RUNNING_FRAMES && presented + 1 >= given,
            "while the source runs it is asked for a frame in every frame of the window, and every frame it gives is presented",
            &format!("{given} frames given, {presented} presented"),
        );
        let asked_times = self.reel.borrow().asked_times.clone();
        self.expectations.expect(
            asked_times.windows(2).all(|pair| pair[0] < pair[1]),
            "the source is asked once per time, and at later times only",
            &format!("{asked_times:?}"),
        );

        self.shown_box = self.border_box();
        let frame_size = Size {
            width: FRAME_WIDTH as f32,
            height: FRAME_HEIGHT as f32,
        };
        self.expectations.expect(
            self.shown_box.size() == frame_size,
            "the video takes the size of the frames of its stream",
            &format!("{:?}", self.shown_box),
        );
        let current = self.reel.borrow().last_given.expect("the source gave a frame");
        let shown = Self::color_in_the_middle_of(&self.window.frame_image(), self.shown_box);
        self.expectations.expect(
            is_close_to(shown, frame_color(current)),
            "the frame of the window holds the pixels of the frame the source gave last",
            &format!(
                "{shown:?} for frame {current}, whose color is {:?}",
                frame_color(current)
            ),
        );
    }

    fn a_paused_source_stops_the_display_link_after_one_more_callback(&mut self) {
        let given_before = self.given_frames();
        let running = self.window.frame_statistics();
        self.reel.borrow_mut().is_running = false;
        self.application.run_for(IDLE);
        let paused = self.window.frame_statistics();
        let (callbacks, _) = frames_since(running, paused);
        self.expectations.expect(
            callbacks <= 1 && self.given_frames() == given_before,
            "a paused source is asked for no frame, and its window takes at most one more display-link callback",
            &format!(
                "{running:?} became {paused:?}, {} frames given",
                self.given_frames() - given_before
            ),
        );
    }

    fn a_change_of_a_paused_source_shows_one_new_frame(&mut self) {
        let given_before = self.given_frames();
        let paused = self.window.frame_statistics();
        self.reel.borrow_mut().position = SOUGHT_FRAME;
        self.stream
            .as_ref()
            .expect("the stage holds the stream")
            .source_changed();
        self.application.run_for(IDLE);
        let changed = self.window.frame_statistics();
        let (_, presented) = frames_since(paused, changed);
        self.expectations.expect(
            self.given_frames() - given_before == 1 && presented == 1,
            "a paused source that changed is asked for one frame, and its window presents it once",
            &format!(
                "{} frames given, {paused:?} became {changed:?}",
                self.given_frames() - given_before
            ),
        );
        let shown = Self::color_in_the_middle_of(&self.window.frame_image(), self.shown_box);
        self.expectations.expect(
            is_close_to(shown, frame_color(SOUGHT_FRAME)),
            "the frame of the window holds the pixels of the frame sought",
            &format!("{shown:?}, the frame sought is {:?}", frame_color(SOUGHT_FRAME)),
        );
    }

    fn a_dropped_stream_leaves_its_video_the_box_alone(&mut self) {
        drop(self.stream.take());
        self.application.run_for(SETTLING);
        let released_box = self.border_box();
        let frame = self.window.frame_image();
        let shown = Self::color_in_the_middle_of(&frame, self.shown_box);
        let background = Self::background(&frame);
        self.expectations.expect(
            released_box.size() == Size::default() && is_close_to(shown, background),
            "the stream dropped, its video is its box alone and the window shows no frame of it",
            &format!("{released_box:?}, {shown:?} where the background is {background:?}"),
        );
    }
}

fn frames_since(earlier: FrameStatistics, later: FrameStatistics) -> (u64, u64) {
    (
        later.display_link_callbacks - earlier.display_link_callbacks,
        later.presented_frames - earlier.presented_frames,
    )
}

fn is_close_to(shown: [u8; 3], expected: [u8; 3]) -> bool {
    shown
        .iter()
        .zip(expected)
        .all(|(shown, expected)| shown.abs_diff(expected) <= COLOR_TOLERANCE)
}

fn main() -> ExitCode {
    let mut stage = Stage::open();

    stage.a_running_source_gives_a_frame_to_every_frame_of_the_window();
    stage.a_paused_source_stops_the_display_link_after_one_more_callback();
    stage.a_change_of_a_paused_source_shows_one_new_frame();
    stage.a_dropped_stream_leaves_its_video_the_box_alone();

    stage.expectations.report("video frames")
}
