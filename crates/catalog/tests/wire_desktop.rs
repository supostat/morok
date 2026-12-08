mod support;

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

use morok::core::{ElementId, ElementTree, Role};
use morok::style::{Color, States};
use morok::{Appearance, FrameImage, Window};
use morok_catalog::{Catalog, FONT_FILE, Page, TRACKS, WINDOW_MIN_SIZE, WINDOW_SIZE, WINDOW_TITLE, tokens};
use objc2::MainThreadMarker;
use objc2_app_kit::NSWindow;
use objc2_foundation::NSSize;
use support::{
    EventSource, Expectations, KeyStroke, TerminationWatch, later, raise_without_activating, send_reopen_event,
    stop_the_event_loop, visible_windows, window_titled,
};

/// Long enough for a window to come on screen and for its first frames to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the frames a key asks for to be drawn: one that scrolls the row into view
/// and one whose slots follow the scroll.
const ONE_CHANGE: Duration = Duration::from_millis(700);
/// How long the thread of the page has at most to read every track.
const READING: Duration = Duration::from_secs(10);
/// Longer than the interval of the clock of the page, which the time of its work delays.
const CLOCK_LOOK: Duration = Duration::from_millis(1500);
/// Long enough for a window to close and for what that sets off in `AppKit` to run.
const AFTER_CLOSING: Duration = Duration::from_secs(2);
/// How long the event loop runs at most before the test gives up on its steps.
const DEADLINE: Duration = Duration::from_secs(30);
/// How many presses of Tab may come before the focus reaches the list.
const MOST_TABS: usize = 40;
/// Where the test reads the ring: a pixel into the plate from its top edge, the middle of a
/// ring two pixels wide, from a little past the left edge to short of the scroll bar.
const RING_DEPTH: f32 = 1.0;
const RING_INSET_LEFT: f32 = 8.0;
const RING_INSET_RIGHT: f32 = 24.0;
/// The share of the pixels along the top of a plate that are of the focus color when its ring
/// is drawn, and at most when it is not.
const RINGED_SHARE: f32 = 0.9;
const UNRINGED_SHARE: f32 = 0.1;
/// How far a channel of a pixel may stray from the color it is drawn in.
const COLOR_TOLERANCE: u8 = 8;
const CLOCK_PREFIX: &str = "Open for ";

/// The catalog as the test drives it. The steps after the window closes run inside the event
/// loop of `run`, each handing the next to the main queue, so the stage is shared.
struct Stage {
    main_thread: MainThreadMarker,
    catalog: Catalog,
    expectations: RefCell<Expectations>,
}

impl Stage {
    fn expect(&self, holds: bool, expectation: &str, observed: &str) {
        self.expectations.borrow_mut().expect(holds, expectation, observed);
    }

    fn settle(&self, duration: Duration) {
        self.catalog.application().run_for(duration);
    }

    fn tree<Outcome>(&self, read: impl FnOnce(&mut ElementTree) -> Outcome) -> Outcome {
        self.catalog.windows()[0].with_tree(read)
    }

    fn events(&self) -> Option<EventSource> {
        let window = window_titled(self.main_thread, WINDOW_TITLE)?;
        Some(EventSource::for_window(window, WINDOW_SIZE))
    }

    fn shows_text(&self, text: &str) -> bool {
        self.tree(|tree| find_text(tree, text).is_some())
    }

    /// The first text the window shows that `matches`.
    fn text_where(&self, matches: impl Fn(&str) -> bool) -> Option<String> {
        self.tree(|tree| {
            elements(tree)
                .into_iter()
                .find(|element| tree.role(*element) == Role::Text && matches(tree.text(*element)))
                .map(|element| tree.text(element).to_owned())
        })
    }

    fn clock(&self) -> Option<String> {
        self.text_where(|text| text.starts_with(CLOCK_PREFIX))
    }

    /// The plate of the row of a track: the element whose text is the title of the track, in
    /// the texts of the plate.
    fn plate_of(&self, row: usize) -> Option<ElementId> {
        self.tree(|tree| {
            let title = find_text(tree, &title_of(row))?;
            tree.parent(tree.parent(title)?)
        })
    }

    /// The share of the pixels along the top of the plate of the row that are of the focus
    /// color, in the frame the window drew last, and whether the tree marks the plate
    /// `:focus-visible`.
    fn ring_on(&self, row: usize) -> Option<(f32, bool)> {
        let plate = self.plate_of(row)?;
        let (placed, marked) = self.tree(|tree| {
            (
                tree.surface_box(plate),
                tree.states(plate).contains(States::FOCUS_VISIBLE),
            )
        });
        let frame = self.catalog.windows()[0].frame_image();
        let scale = frame.width as f32 / WINDOW_SIZE.width;
        let y = ((placed.y + RING_DEPTH) * scale) as usize;
        let left = ((placed.x + RING_INSET_LEFT) * scale) as usize;
        let right = ((placed.x + placed.width - RING_INSET_RIGHT) * scale) as usize;
        let focus = channels(*tokens::LIGHT.resolve(tokens::TOKENS.color_focus));
        let ringed = (left..right)
            .filter(|x| is_close(pixel_channels(&frame, *x, y), focus))
            .count();
        Some((ringed as f32 / (right - left).max(1) as f32, marked))
    }

    fn expect_ring_on(&self, row: usize, keys: &str) {
        let ring = self.ring_on(row);
        self.expect(
            ring.is_some_and(|(share, _)| share >= RINGED_SHARE),
            &format!("{keys} draw the ring of --color-focus along the plate of row {row}"),
            &format!("share of focus pixels and :focus-visible: {ring:?}"),
        );
    }

    fn expect_no_ring_on(&self, row: usize, keys: &str) {
        let ring = self.ring_on(row);
        self.expect(
            ring.is_none_or(|(share, _)| share <= UNRINGED_SHARE),
            &format!("after {keys} the plate of row {row} carries no ring"),
            &format!("share of focus pixels and :focus-visible: {ring:?}"),
        );
    }

    fn the_window_keeps_its_smallest_size(&self, window: &NSWindow) {
        let smallest = window.contentMinSize();
        self.expect(
            smallest == ns_size(WINDOW_MIN_SIZE),
            "the window of the catalog keeps its smallest size",
            &format!("{smallest:?}"),
        );
    }

    fn the_thread_reads_every_track(&self) {
        let read = format!("{TRACKS} of {TRACKS} tracks read");
        let deadline = Instant::now() + READING;
        while !self.shows_text(&read) && Instant::now() < deadline {
            self.settle(ONE_CHANGE);
        }
        self.expect(
            self.shows_text(&read),
            "the thread of the page reads every track into the list",
            &format!("{:?}", self.text_where(|text| text.ends_with("tracks read"))),
        );
    }

    fn the_clock_ticks(&self) {
        let mut readings = vec![self.clock()];
        for _ in 0..2 {
            self.settle(CLOCK_LOOK);
            readings.push(self.clock());
        }
        let ticked = readings.iter().all(Option::is_some) && readings.windows(2).all(|pair| pair[0] != pair[1]);
        self.expect(
            ticked,
            "the clock of the page changes from look to look",
            &format!("{readings:?}"),
        );
    }

    fn the_keys_move_the_ring(&self) {
        let viewport = self
            .plate_of(0)
            .and_then(|plate| self.tree(|tree| scroller_around(tree, plate)));
        let (Some(viewport), Some(events)) = (viewport, self.events()) else {
            self.expect(false, "the page shows the list of tracks", "no plate of row 0");
            return;
        };
        let mut tabs = 0;
        while self.tree(|tree| tree.focused()) != Some(viewport) && tabs < MOST_TABS {
            events.press(KeyStroke::TAB);
            tabs += 1;
        }
        self.expect(
            self.tree(|tree| tree.focused()) == Some(viewport),
            "Tab brings the focus to the list of tracks",
            &format!("{tabs} presses of Tab"),
        );
        self.settle(ONE_CHANGE);
        self.expect_ring_on(0, "Tab");

        for _ in 0..3 {
            events.press(KeyStroke::DOWN);
        }
        self.settle(ONE_CHANGE);
        self.expect_ring_on(3, "↓ three times");
        self.expect_no_ring_on(0, "↓ three times");

        events.press(KeyStroke::END);
        self.settle(ONE_CHANGE);
        self.expect_ring_on(TRACKS - 1, "End");
    }

    fn return_opens_the_keyboard_row(&self) {
        let Some(events) = self.events() else {
            self.expect(false, "the window of the catalog is on screen", WINDOW_TITLE);
            return;
        };
        events.press(KeyStroke::RETURN);
        self.settle(ONE_CHANGE);
        let opened = format!("Opened {}", title_of(TRACKS - 1));
        self.expect(
            self.shows_text(&opened),
            "Return opens the keyboard row",
            &format!("{:?}", self.text_where(|text| text.starts_with("Opened"))),
        );
    }

    /// The window closes as the button of its frame closes it.
    fn close_the_window(self: Rc<Self>) {
        match window_titled(self.main_thread, WINDOW_TITLE) {
            Some(window) => window.performClose(None),
            None => self.expect(false, "the window is on screen before it closes", "it is not"),
        }
        let main_thread = self.main_thread;
        later(AFTER_CLOSING, move || self.check_that_the_window_closed(), main_thread);
    }

    /// Had the catalog begun to quit, the process would have ended with a failure by now.
    fn check_that_the_window_closed(self: Rc<Self>) {
        let visible = visible_windows(self.main_thread).len();
        let open = self.catalog.windows().iter().filter(|window| window.is_open()).count();
        self.expect(
            visible == 0 && open == 0,
            "the button of the frame closes the only window of the catalog",
            &format!("{visible} visible, {open} open"),
        );
        let ran = Rc::new(Cell::new(false));
        let running = Rc::clone(&ran);
        self.catalog.application().defer(move || running.set(true));
        let main_thread = self.main_thread;
        later(
            ONE_CHANGE,
            move || {
                self.expect(
                    ran.get(),
                    "the catalog runs on after its last window closed",
                    "a closure given to defer did not run",
                );
                self.reopen_from_the_dock();
            },
            main_thread,
        );
    }

    fn reopen_from_the_dock(self: Rc<Self>) {
        if let Err(error) = send_reopen_event() {
            self.expect(false, "the reopen event is handled", &error.to_string());
            stop_the_event_loop(self.main_thread);
            return;
        }
        let main_thread = self.main_thread;
        later(SETTLING, move || self.check_the_reopened_window(), main_thread);
    }

    fn check_the_reopened_window(&self) {
        let visible = visible_windows(self.main_thread);
        let titles: Vec<String> = visible.iter().map(|window| window.title().to_string()).collect();
        let reopened_open = self.catalog.windows().iter().any(Window::is_open);
        self.expect(
            visible.len() == 1 && reopened_open,
            "a click on the icon in the Dock opens a window of the catalog again",
            &format!("visible: {titles:?}"),
        );
        if let Some(window) = visible.first() {
            self.the_window_keeps_its_smallest_size(window);
        }
        stop_the_event_loop(self.main_thread);
    }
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

fn find_text(tree: &ElementTree, text: &str) -> Option<ElementId> {
    elements(tree)
        .into_iter()
        .find(|element| tree.role(*element) == Role::Text && tree.text(*element) == text)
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

/// The title the page gives the track of a row.
fn title_of(row: usize) -> String {
    format!("Track {}", row + 1)
}

fn ns_size(size: morok::core::Size) -> NSSize {
    NSSize::new(f64::from(size.width), f64::from(size.height))
}

fn channels(color: Color) -> [u8; 3] {
    [color.red, color.green, color.blue]
}

fn pixel_channels(frame: &FrameImage, x: usize, y: usize) -> [u8; 3] {
    let [red, green, blue, _] = frame.pixel(x, y);
    [red, green, blue]
}

fn is_close(shown: [u8; 3], expected: [u8; 3]) -> bool {
    shown
        .iter()
        .zip(expected)
        .all(|(shown, expected)| shown.abs_diff(expected) <= COLOR_TOLERANCE)
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("a test that opens windows runs on the main thread");
    let _termination_watch = TerminationWatch::start(main_thread);
    let registered = morok::register_font(FONT_FILE);
    let catalog = Catalog::launch(Page::Rows).expect("this Mac runs Metal 4");
    let stage = Rc::new(Stage {
        main_thread,
        catalog,
        expectations: RefCell::default(),
    });
    stage.expect(
        registered.is_ok(),
        "the font file of the catalog registers before the launch",
        &format!("{registered:?}"),
    );
    let Some(window) = window_titled(main_thread, WINDOW_TITLE) else {
        stage.expect(false, "the catalog opens its window", WINDOW_TITLE);
        return stage.expectations.take().report("wire desktop");
    };
    raise_without_activating(&window);
    let appearance = stage.catalog.appearance();
    stage
        .catalog
        .application()
        .update(|runtime| runtime.set(appearance, Appearance::Light));
    stage.settle(SETTLING);

    stage.the_window_keeps_its_smallest_size(&window);
    stage.the_thread_reads_every_track();
    stage.the_clock_ticks();
    stage.the_keys_move_the_ring();
    stage.return_opens_the_keyboard_row();

    let closing = Rc::clone(&stage);
    stage.catalog.application().defer(move || closing.close_the_window());
    let giving_up = Rc::clone(&stage);
    later(
        DEADLINE,
        move || {
            giving_up.expect(false, "the steps of the test finish", "the deadline came first");
            stop_the_event_loop(giving_up.main_thread);
        },
        main_thread,
    );
    stage.catalog.run();

    stage.expectations.take().report("wire desktop")
}
