mod support;

use std::process::ExitCode;
use std::time::Duration;

use morok::core::{ElementId, ElementTree, Point, Rect, Role, Size};
use morok::{FrameImage, FrameStatistics};
use morok_catalog::{Catalog, GalleryPicture, Page, WINDOW_SIZE, WINDOW_TITLE, swatch_pixels};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSFloatingWindowLevel, NSWindowCollectionBehavior};
use support::{EventSource, Expectations, window_titled};

/// Long enough for a window to come on screen and for its first frames to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the frames a click or a turn of the wheel asks for to be drawn.
const ONE_CHANGE: Duration = Duration::from_millis(700);
/// How long the test lets the clip play between two looks at it: a quarter of the time its
/// bands take to cross a frame.
const PLAYING: Duration = Duration::from_secs(1);
/// The frames a clip that plays for a second gives at least, on a screen that refreshes sixty
/// times a second or less often under load.
const LEAST_PLAYED_FRAMES: u64 = 10;
/// Long enough for a display link that should have stopped to show that it has not.
const IDLE: Duration = Duration::from_millis(1500);
/// How far a channel of a pixel of the swatch the renderer drew may be from the pixel the
/// catalog computed: the swatch is scaled to the screen and filtered on the way.
const PICTURE_TOLERANCE: i32 = 4;
/// How far a channel of a pixel of the clip must move between two looks for the clip to have
/// moved.
const LEAST_MOTION: u8 = 8;
/// How much room the test leaves around an element it scrolls into view.
const VIEW_MARGIN: f32 = 16.0;
const SWATCH_SIZE: Size = Size {
    width: 160.0,
    height: 100.0,
};
/// Pixels of the swatch, counted from its top left: dark at the top left, red and green
/// grown in the middle, both full at the bottom right.
const SWATCH_PROBES: [(u32, u32); 3] = [(10, 10), (80, 50), (150, 90)];
const PAUSE: &str = "Pause";
const PLAY: &str = "Play";

/// The catalog as the test drives it, with what the expectations read of it.
struct Stage {
    main_thread: MainThreadMarker,
    catalog: Catalog,
    expectations: Expectations,
}

impl Stage {
    fn settle(&self, duration: Duration) {
        self.catalog.application().run_for(duration);
    }

    fn tree<Outcome>(&self, read: impl FnOnce(&mut ElementTree) -> Outcome) -> Outcome {
        self.catalog.windows()[0].with_tree(read)
    }

    fn frame(&self) -> FrameImage {
        self.catalog.windows()[0].frame_image()
    }

    fn statistics(&self) -> FrameStatistics {
        self.catalog.windows()[0].frame_statistics()
    }

    fn events(&self) -> Option<EventSource> {
        let window = window_titled(self.main_thread, WINDOW_TITLE)?;
        Some(EventSource::for_window(window, WINDOW_SIZE))
    }

    /// Turns the wheel over the scroll view around the element until the whole element lies
    /// inside it, and lets the frames that follow show it.
    fn scroll_into_view(&self, element: ElementId) {
        let placed = self.tree(|tree| {
            let scroller = scroller_around(tree, element)?;
            Some((tree.surface_box(scroller), tree.surface_box(element)))
        });
        let (Some((viewport, shown)), Some(events)) = (placed, self.events()) else {
            return;
        };
        let past_bottom = shown.bottom() + VIEW_MARGIN - viewport.bottom();
        if past_bottom > 0.0 {
            events.scroll_down(self.main_thread, middle(viewport), past_bottom.ceil() as i32);
            self.settle(ONE_CHANGE);
        }
    }

    /// Whether the whole element lies inside the scroll view around it, where the window
    /// shows it.
    fn is_in_view(&self, element: ElementId) -> bool {
        self.tree(|tree| {
            scroller_around(tree, element).is_some_and(|scroller| {
                let (viewport, shown) = (tree.surface_box(scroller), tree.surface_box(element));
                shown.y >= viewport.y && shown.bottom() <= viewport.bottom()
            })
        })
    }

    /// Clicks the button that reads `label`, and lets the change show. Returns whether the
    /// window shows the button.
    fn click_button(&mut self, label: &str) -> bool {
        let at = self.tree(|tree| find_text(tree, label).map(|text| middle(tree.surface_box(text))));
        let (Some(at), Some(events)) = (at, self.events()) else {
            self.expectations
                .expect(false, "the page shows the button of the clip", label);
            return false;
        };
        events.click(at);
        self.settle(ONE_CHANGE);
        true
    }

    /// The pixels of the frame the window drew last along the line through the middle of
    /// the video.
    fn line_through(&self, video: ElementId) -> Vec<[u8; 4]> {
        let shown = self.tree(|tree| tree.surface_box(video));
        let frame = self.frame();
        let scale = frame.width as f32 / WINDOW_SIZE.width;
        let y = ((shown.y + shown.height / 2.0) * scale) as usize;
        let left = (shown.x * scale).ceil() as usize;
        let right = ((shown.x + shown.width) * scale) as usize;
        (left..right).map(|x| frame.pixel(x, y)).collect()
    }

    /// What the clip showed along the line through the middle of its video, and the frames
    /// of the window, before and after it played on, paused or not, for `duration`.
    fn watch(&self, video: ElementId, duration: Duration) -> Watched {
        let (line_before, statistics_before) = (self.line_through(video), self.statistics());
        self.settle(duration);
        let (line_after, statistics_after) = (self.line_through(video), self.statistics());
        Watched {
            motion: largest_difference(&line_before, &line_after),
            display_link_callbacks: statistics_after.display_link_callbacks - statistics_before.display_link_callbacks,
            presented_frames: statistics_after.presented_frames - statistics_before.presented_frames,
            line_length: line_after.len(),
        }
    }
}

/// What the test saw of the clip while it watched it.
#[derive(Debug)]
struct Watched {
    /// The most a channel of a pixel on the line through the video moved.
    motion: u8,
    display_link_callbacks: u64,
    presented_frames: u64,
    /// How many pixels of the frame of the window the line holds.
    line_length: usize,
}

/// The elements of the tree in document order.
fn elements(tree: &ElementTree) -> Vec<ElementId> {
    let mut found = Vec::new();
    let mut unvisited = vec![tree.root()];
    while let Some(element) = unvisited.pop() {
        found.push(element);
        unvisited.extend(tree.children(element).iter().rev());
    }
    found
}

fn scroller_around(tree: &ElementTree, element: ElementId) -> Option<ElementId> {
    let mut around = tree.parent(element);
    while let Some(ancestor) = around {
        if tree.role(ancestor) == Role::Scroll {
            return Some(ancestor);
        }
        around = tree.parent(ancestor);
    }
    None
}

fn find_text(tree: &ElementTree, text: &str) -> Option<ElementId> {
    elements(tree)
        .into_iter()
        .find(|element| tree.role(*element) == Role::Text && tree.text(*element) == text)
}

fn find_video(tree: &ElementTree) -> Option<ElementId> {
    elements(tree)
        .into_iter()
        .find(|element| tree.role(*element) == Role::Video)
}

fn middle(rect: Rect) -> Point {
    Point {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    }
}

fn pixel_at(image: &FrameImage, at: Point) -> [u8; 4] {
    let scale = image.width as f32 / WINDOW_SIZE.width;
    image.pixel((at.x * scale) as usize, (at.y * scale) as usize)
}

fn is_within(expected: [u8; 4], pixel: [u8; 4], tolerance: i32) -> bool {
    pixel
        .iter()
        .zip(expected)
        .all(|(channel, expected)| (i32::from(*channel) - i32::from(expected)).abs() <= tolerance)
}

/// The most a channel of a pixel differs between two lines of one length.
fn largest_difference(before: &[[u8; 4]], after: &[[u8; 4]]) -> u8 {
    before
        .iter()
        .zip(after)
        .flat_map(|(before, after)| before.iter().zip(after).map(|(before, after)| before.abs_diff(*after)))
        .max()
        .unwrap_or(0)
}

/// The pixel of the swatch at `(x, y)` as the catalog computed it, red first.
fn computed_swatch_pixel(x: u32, y: u32) -> [u8; 4] {
    let pixels = swatch_pixels();
    let start = ((y * pixels.width() + x) * 4) as usize;
    let [blue, green, red, alpha]: [u8; 4] = pixels.bytes()[start..start + 4]
        .try_into()
        .expect("a pixel of the swatch is four bytes");
    [red, green, blue, alpha]
}

fn the_swatch_shows_the_pixels_the_catalog_computed(stage: &mut Stage) {
    let computed = stage.catalog.gallery().image(GalleryPicture::Swatch);
    let swatch = stage.tree(|tree| {
        elements(tree)
            .into_iter()
            .find(|element| tree.image(*element) == Some(computed))
    });
    let Some(swatch) = swatch else {
        stage.expectations.expect(
            false,
            "the page of the images shows the swatch the catalog computed",
            "no such picture",
        );
        return;
    };
    let (laid_out, placed) = stage.tree(|tree| (tree.border_box(swatch).size(), tree.surface_box(swatch)));
    stage.expectations.expect(
        laid_out == SWATCH_SIZE && stage.is_in_view(swatch),
        "the swatch takes the size of its pixels at once, inside the page",
        &format!("{laid_out:?} at {placed:?}"),
    );

    let frame = stage.frame();
    let differing: Vec<String> = SWATCH_PROBES
        .iter()
        .filter_map(|(x, y)| {
            let at = Point {
                x: placed.x + *x as f32 + 0.5,
                y: placed.y + *y as f32 + 0.5,
            };
            let (drawn, computed) = (pixel_at(&frame, at), computed_swatch_pixel(*x, *y));
            (!is_within(computed, drawn, PICTURE_TOLERANCE))
                .then(|| format!("({x}, {y}): {drawn:?}, computed {computed:?}"))
        })
        .collect();
    stage.expectations.expect(
        differing.is_empty(),
        "the frame of the window holds the pixels the catalog computed where the swatch lies",
        &differing.join("; "),
    );
}

fn the_clip_moves_while_it_plays(stage: &mut Stage, video: ElementId) {
    let laid_out = stage.tree(|tree| tree.border_box(video).size());
    stage.expectations.expect(
        laid_out != Size::default() && stage.is_in_view(video),
        "the video takes the size of the frames of the clip, inside the page",
        &format!("{laid_out:?}"),
    );
    let watched = stage.watch(video, PLAYING);
    stage.expectations.expect(
        watched.motion >= LEAST_MOTION && watched.presented_frames >= LEAST_PLAYED_FRAMES,
        "while the clip plays, the window presents frame after frame and the video shows the bands where its source moved them",
        &format!("{watched:?}"),
    );
}

fn the_button_pauses_the_clip(stage: &mut Stage, video: ElementId) {
    if !stage.click_button(PAUSE) {
        return;
    }
    stage.settle(SETTLING);
    let reads_play = stage.tree(|tree| find_text(tree, PLAY).is_some());
    let watched = stage.watch(video, IDLE);
    stage.expectations.expect(
        reads_play
            && watched.motion == 0
            && watched.line_length > 0
            && watched.presented_frames == 0
            && watched.display_link_callbacks <= 1,
        "the button paused, it reads Play, the video holds its frame and the window draws no frame and takes at most one more display-link callback",
        &format!("reads Play: {reads_play}, {watched:?}"),
    );
}

fn the_button_plays_the_clip_again(stage: &mut Stage, video: ElementId) {
    if !stage.click_button(PLAY) {
        return;
    }
    let watched = stage.watch(video, PLAYING);
    stage.expectations.expect(
        watched.motion >= LEAST_MOTION && watched.presented_frames >= LEAST_PLAYED_FRAMES,
        "the button played the clip again: the window presents frame after frame and the bands move on",
        &format!("{watched:?}"),
    );
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("a test that opens windows runs on the main thread");
    let catalog = Catalog::launch(Page::Images).expect("this Mac runs Metal 4");
    let mut stage = Stage {
        main_thread,
        catalog,
        expectations: Expectations::default(),
    };
    let Some(window) = window_titled(main_thread, WINDOW_TITLE) else {
        stage
            .expectations
            .expect(false, "the catalog opens its window", WINDOW_TITLE);
        return stage.expectations.report("wire media");
    };
    // The clicks go to the window itself and the scenario needs no keyboard, so the catalog
    // need not take the front from the application the user works in; it only must stay on
    // screen whatever space the user shows, or the system slows its display link.
    window.setLevel(NSFloatingWindowLevel);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.orderFrontRegardless();
    stage.settle(SETTLING);

    let Some((video, row)) = stage.tree(|tree| {
        let video = find_video(tree)?;
        let frame = tree.parent(video)?;
        let player = tree.parent(frame)?;
        Some((video, tree.parent(player)?))
    }) else {
        stage.expectations.expect(
            false,
            "the page of the images shows a video",
            "no element of the video role",
        );
        return stage.expectations.report("wire media");
    };
    stage.scroll_into_view(row);
    stage.settle(SETTLING);

    the_swatch_shows_the_pixels_the_catalog_computed(&mut stage);
    the_clip_moves_while_it_plays(&mut stage, video);
    the_button_pauses_the_clip(&mut stage, video);
    the_button_plays_the_clip_again(&mut stage, video);

    stage.expectations.report("wire media")
}
