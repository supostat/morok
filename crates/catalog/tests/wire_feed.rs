mod support;

use std::process::ExitCode;
use std::time::Duration;

use morok::core::{ElementId, ElementTree, Point, Rect, Role};
use morok::style::Class;
use morok_catalog::styles::CLASSES;
use morok_catalog::{ASKED_MESSAGE, Catalog, MESSAGES, Page, THREADS, WINDOW_SIZE, WINDOW_TITLE};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::NSWindow;
use objc2_foundation::NSSize;
use support::{EventSource, Expectations, raise_without_activating, window_titled};

/// Long enough for the window to come on screen and for its first frames to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);
/// Long enough for the frames a press or a turn of the wheel asks for.
const ONE_CHANGE: Duration = Duration::from_millis(700);
/// How long the test lets the answer stream on between two looks at the feed.
const BETWEEN_LOOKS: Duration = Duration::from_millis(400);
/// How many times the test looks at the feed while the answer streams.
const LOOKS: usize = 4;
/// How far, in CSS pixels, a row may stand from where it stood and still stand in place.
const SAME_PLACE: f32 = 0.5;
/// How far the wheel takes the feed up from its end: the last message stays in view, below
/// the bottom of the view, as it grows.
const WHEEL_UP: i32 = 200;
/// How far the wheel takes the threads down from their top.
const WHEEL_DOWN_THE_THREADS: i32 = 900;
/// How much narrower the window gets, in points.
const NARROWING: f64 = 300.0;
const MESSAGE: &str = "Message ";
const THREAD: &str = "Thread ";

/// A row of a list as the last frame laid it out: the number its first text carries and its
/// box on the surface.
#[derive(Clone, Copy, Debug)]
struct ShownRow {
    number: usize,
    shown: Rect,
}

/// The row a list shows first in its view, and how far its top lies below the top of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FirstInView {
    number: usize,
    below_the_top: f32,
}

/// The catalog on its feed page as the test drives it.
struct Stage {
    main_thread: MainThreadMarker,
    catalog: Catalog,
    window: Retained<NSWindow>,
    expectations: Expectations,
}

impl Stage {
    fn settle(&self, duration: Duration) {
        self.catalog.application().run_for(duration);
    }

    fn tree<Outcome>(&self, read: impl FnOnce(&ElementTree) -> Outcome) -> Outcome {
        self.catalog.windows()[0].with_tree(|tree| read(tree))
    }

    fn events(&self) -> EventSource {
        EventSource::for_window(self.window.clone(), WINDOW_SIZE)
    }

    fn messages(&self) -> Vec<ShownRow> {
        self.tree(|tree| shown_rows(tree, CLASSES.message, MESSAGE))
    }

    fn threads(&self) -> Vec<ShownRow> {
        self.tree(|tree| shown_rows(tree, CLASSES.thread_row, THREAD))
    }

    /// The box of the view of the list the rows of `row_class` are built in.
    fn view_of(&self, row_class: Class) -> Option<Rect> {
        self.tree(|tree| {
            let row = elements(tree)
                .into_iter()
                .find(|element| tree.classes(*element).contains(&row_class))?;
            scroller_around(tree, row).map(|view| tree.surface_box(view))
        })
    }

    fn the_message(&self, number: usize) -> Option<ShownRow> {
        self.messages().into_iter().find(|row| row.number == number)
    }

    fn first_in_view(&self, rows: &[ShownRow], row_class: Class) -> Option<FirstInView> {
        let view = self.view_of(row_class)?;
        rows.iter()
            .filter(|row| row.shown.bottom() > view.y)
            .min_by(|row, other| row.shown.y.total_cmp(&other.shown.y))
            .map(|row| FirstInView {
                number: row.number,
                below_the_top: row.shown.y - view.y,
            })
    }

    /// How far the bottom of the last message lies below the bottom of the view of the feed;
    /// none while the last message has no element.
    fn last_message_below_the_bottom(&self) -> Option<f32> {
        let view = self.view_of(CLASSES.message)?;
        let last = self.the_message(MESSAGES)?;
        Some(last.shown.bottom() - view.bottom())
    }

    /// Clicks the button that reads `label` and lets the change show. Returns whether the
    /// window shows the button.
    fn click_button(&mut self, label: &str) -> bool {
        let at = self.tree(|tree| button_labelled(tree, label).map(|button| middle(tree.surface_box(button))));
        let Some(at) = at else {
            self.expectations.expect(false, "the page shows its button", label);
            return false;
        };
        self.events().click(at);
        self.settle(ONE_CHANGE);
        true
    }

    fn the_feed_builds_the_messages_near_its_view_alone_and_opens_at_its_end(&mut self) {
        let built = self.messages().len();
        self.expectations.expect(
            built > 0 && built < MESSAGES / 20,
            "the feed has elements only for the messages of its window",
            &format!("{built} of {MESSAGES} messages have elements"),
        );
        let below = self.last_message_below_the_bottom();
        self.expectations.expect(
            below.is_some_and(|below| below.abs() <= SAME_PLACE),
            "the feed opens with its last message at the bottom of its view",
            &format!("the bottom of the last message lies {below:?} px below the bottom of the view"),
        );
    }

    fn while_the_answer_streams_its_bottom_stays_at_the_bottom_of_the_feed(&mut self) {
        let height_before = self.the_message(MESSAGES).map(|last| last.shown.height);
        let mut looks = Vec::with_capacity(LOOKS);
        for _ in 0..LOOKS {
            self.settle(BETWEEN_LOOKS);
            looks.push(self.last_message_below_the_bottom());
        }
        let height_after = self.the_message(MESSAGES).map(|last| last.shown.height);
        self.expectations.expect(
            height_before
                .zip(height_after)
                .is_some_and(|(before, after)| after > before),
            "the answer streams into the last message and makes it taller",
            &format!("its height {height_before:?}, then {height_after:?}"),
        );
        self.expectations.expect(
            looks
                .iter()
                .all(|below| below.is_some_and(|below| below.abs() <= SAME_PLACE)),
            "while the answer streams, the bottom of the last message stays at the bottom of the feed",
            &format!("it lay so far below the bottom of the view: {looks:?}"),
        );
    }

    fn after_a_wheel_up_the_first_message_in_view_keeps_its_place_as_the_answer_grows(&mut self) {
        let Some(view) = self.view_of(CLASSES.message) else {
            self.expectations
                .expect(false, "the page shows the feed", "no message has an element");
            return;
        };
        self.events().scroll_down(self.main_thread, middle(view), -WHEEL_UP);
        self.settle(ONE_CHANGE);
        let first = self.first_in_view(&self.messages(), CLASSES.message);
        let height_before = self.the_message(MESSAGES).map(|last| last.shown.height);
        let mut looks = Vec::with_capacity(LOOKS);
        for _ in 0..LOOKS {
            self.settle(BETWEEN_LOOKS);
            looks.push(self.first_in_view(&self.messages(), CLASSES.message));
        }
        let height_after = self.the_message(MESSAGES).map(|last| last.shown.height);
        let below = self.last_message_below_the_bottom();
        self.expectations.expect(
            height_before.zip(height_after).is_some_and(|(before, after)| after > before)
                && below.is_some_and(|below| below > SAME_PLACE),
            "after a wheel up the answer grows below the bottom of the feed",
            &format!(
                "its height {height_before:?}, then {height_after:?}; its bottom {below:?} px below the bottom of the view"
            ),
        );
        self.expectations.expect(
            first.is_some() && looks.iter().all(|look| keeps_its_place(*look, first)),
            "after a wheel up the first message in view keeps its place as the answer grows",
            &format!("first {first:?}, then {looks:?}"),
        );
    }

    fn the_button_brings_the_message_asked_for_to_the_top_of_the_feed(&mut self) {
        if !self.click_button(&format!("{MESSAGE}{ASKED_MESSAGE}")) {
            return;
        }
        let first = self.first_in_view(&self.messages(), CLASSES.message);
        self.expectations.expect(
            first.is_some_and(|first| first.number == ASKED_MESSAGE && first.below_the_top.abs() <= SAME_PLACE),
            "«Message 1000» puts that message at the top of the feed",
            &format!("the first message in view: {first:?}"),
        );
    }

    fn a_new_thread_leaves_the_thread_in_view_in_place(&mut self) {
        let Some(view) = self.view_of(CLASSES.thread_row) else {
            self.expectations
                .expect(false, "the page shows the threads", "no thread has an element");
            return;
        };
        self.events()
            .scroll_down(self.main_thread, middle(view), WHEEL_DOWN_THE_THREADS);
        self.settle(ONE_CHANGE);
        let first = self.first_in_view(&self.threads(), CLASSES.thread_row);
        let length_before = self.threads_length();
        if !self.click_button("New thread") {
            return;
        }
        let after = self.first_in_view(&self.threads(), CLASSES.thread_row);
        let length_after = self.threads_length();
        self.expectations.expect(
            length_before
                .zip(length_after)
                .is_some_and(|(before, after)| after > before),
            "«New thread» adds a thread to the list",
            &format!("the threads scroll {length_before:?} px, then {length_after:?} px"),
        );
        self.expectations.expect(
            first.is_some_and(|first| first.number < THREADS) && keeps_its_place(after, first),
            "«New thread» leaves the thread in view in place",
            &format!("first {first:?}, then {after:?}"),
        );
    }

    /// How far the list of threads scrolls.
    fn threads_length(&self) -> Option<f64> {
        self.tree(|tree| {
            let row = elements(tree)
                .into_iter()
                .find(|element| tree.classes(*element).contains(&CLASSES.thread_row))?;
            scroller_around(tree, row).map(|view| tree.scroll_limit(view).y)
        })
    }

    fn a_narrower_window_wraps_the_messages_again_and_the_first_in_view_keeps_its_top(&mut self) {
        let first = self.first_in_view(&self.messages(), CLASSES.message);
        let height_before = first
            .and_then(|first| self.the_message(first.number))
            .map(|row| row.shown.height);
        let size = NSSize::new(f64::from(WINDOW_SIZE.width) - NARROWING, f64::from(WINDOW_SIZE.height));
        self.window.setContentSize(size);
        self.settle(SETTLING);
        let after = self.first_in_view(&self.messages(), CLASSES.message);
        let height_after = first
            .and_then(|first| self.the_message(first.number))
            .map(|row| row.shown.height);
        self.expectations.expect(
            height_before
                .zip(height_after)
                .is_some_and(|(before, after)| after > before),
            "a narrower window wraps the first message in view into more lines",
            &format!("its height {height_before:?}, then {height_after:?}"),
        );
        self.expectations.expect(
            first.is_some() && keeps_its_place(after, first),
            "a narrower window leaves the first message in view with its top where it stood",
            &format!("first {first:?}, then {after:?}"),
        );
    }
}

fn keeps_its_place(look: Option<FirstInView>, first: Option<FirstInView>) -> bool {
    look.zip(first).is_some_and(|(look, first)| {
        look.number == first.number && (look.below_the_top - first.below_the_top).abs() <= SAME_PLACE
    })
}

/// The rows of `row_class` that have elements, each with the number its first text carries
/// after `prefix`.
fn shown_rows(tree: &ElementTree, row_class: Class, prefix: &str) -> Vec<ShownRow> {
    elements(tree)
        .into_iter()
        .filter(|element| tree.classes(*element).contains(&row_class))
        .filter_map(|row| {
            let first_text = *tree.children(row).first()?;
            let number = tree.text(first_text).strip_prefix(prefix)?.parse().ok()?;
            Some(ShownRow {
                number,
                shown: tree.surface_box(row),
            })
        })
        .collect()
}

/// The button whose label reads `label`.
fn button_labelled(tree: &ElementTree, label: &str) -> Option<ElementId> {
    elements(tree)
        .into_iter()
        .filter(|element| tree.role(*element) == Role::Text && tree.text(*element) == label)
        .filter_map(|text| tree.parent(text))
        .find(|parent| tree.classes(*parent).contains(&CLASSES.button))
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

fn middle(rect: Rect) -> Point {
    Point {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    }
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("a test that opens windows runs on the main thread");
    let catalog = Catalog::launch(Page::Feed).expect("this Mac runs Metal 4");
    let Some(window) = window_titled(main_thread, WINDOW_TITLE) else {
        let mut expectations = Expectations::default();
        expectations.expect(false, "the catalog opens its window", WINDOW_TITLE);
        return expectations.report("wire feed");
    };
    raise_without_activating(&window);
    let mut stage = Stage {
        main_thread,
        catalog,
        window,
        expectations: Expectations::default(),
    };
    stage.settle(SETTLING);

    stage.the_feed_builds_the_messages_near_its_view_alone_and_opens_at_its_end();
    stage.while_the_answer_streams_its_bottom_stays_at_the_bottom_of_the_feed();
    stage.after_a_wheel_up_the_first_message_in_view_keeps_its_place_as_the_answer_grows();
    stage.the_button_brings_the_message_asked_for_to_the_top_of_the_feed();
    stage.a_new_thread_leaves_the_thread_in_view_in_place();
    stage.a_narrower_window_wraps_the_messages_again_and_the_first_in_view_keeps_its_top();

    stage.expectations.report("wire feed")
}
