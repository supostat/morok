mod support;

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use morok_components::RowStack;
use morok_core::{ElementId, Offset, Point, Rect};
use morok_reactive::Signal;
use morok_style::{Declaration, LengthPercentage, LengthPercentageAuto, Pixels};
use support::Stage;

const VIEW_WIDTH: f32 = 400.0;
const VIEW_HEIGHT: f32 = 400.0;
/// How far beyond each edge of the view the rows that have elements reach.
const HALF_VIEW: f32 = VIEW_HEIGHT / 2.0;
/// Where the wheel turns: over the view.
const OVER_THE_VIEW: Point = Point { x: 100.0, y: 100.0 };
/// How many frames a list is given to come to rest after a change.
const FRAMES_TO_REST: usize = 20;
/// How far two places on the surface may lie apart and still be the same place.
const SAME_PLACE: f32 = 0.01;

fn pixels(length: f32) -> LengthPercentageAuto {
    LengthPercentageAuto::LengthPercentage(LengthPercentage {
        pixels: Pixels(length),
        fraction: None,
        tokens: Cow::Borrowed(&[]),
    })
}

/// Heights from 20 to 2 000 pixels that follow no pattern a list could lean on.
fn varied_height(index: usize) -> f32 {
    let height = 20 + index * 7_919 % 1_981;
    f32::from(u16::try_from(height).expect("a height is below 2 001 pixels"))
}

/// A message of the feed: the key the list tells it by, and how high the test makes its row.
#[derive(Clone)]
struct Message {
    key: usize,
    height: Signal<f32>,
}

/// Whether the list opens at its end and stays there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opening {
    AtTheStart,
    FollowingTheEnd,
}

/// A `RowStack` of messages in a view 400 by 400 pixels, each row an element as high as the
/// height signal of its message: the test shaper never wraps a line, so the test gives the
/// heights itself.
struct Feed {
    stage: Stage,
    viewport: ElementId,
    rows: ElementId,
    messages: Signal<Vec<Message>>,
    scroll_to: Signal<Option<usize>>,
    /// Every row element the list built, with the key of its message.
    built: Rc<RefCell<Vec<(usize, ElementId)>>>,
}

impl Feed {
    fn new(heights: impl IntoIterator<Item = f32>, estimated_height: f32, opening: Opening) -> Self {
        let mut stage = Stage::new();
        let runtime = &mut stage.runtime;
        let messages: Vec<Message> = heights
            .into_iter()
            .enumerate()
            .map(|(key, height)| Message {
                key,
                height: runtime.signal(height),
            })
            .collect();
        let messages = runtime.signal(messages);
        let scroll_to = runtime.signal(None);
        let built = Rc::new(RefCell::new(Vec::new()));
        let recorded = Rc::clone(&built);
        let view = stage.mount(|mount| {
            let mut stack = RowStack::new(
                messages,
                |message: &Message| message.key,
                estimated_height,
                move |mount, message| {
                    let height = message.height;
                    let declared = mount
                        .runtime()
                        .memo(move |runtime| Declaration::Height(pixels(runtime.get(height))));
                    let row = mount.element().inline(declared).id();
                    recorded.borrow_mut().push((message.key, row));
                    row
                },
            )
            .scroll_to(scroll_to)
            .label("Messages");
            if opening == Opening::FollowingTheEnd {
                stack = stack.follows_end();
            }
            let view = stack.mount(mount);
            mount
                .build(view)
                .inline(Declaration::Width(pixels(VIEW_WIDTH)))
                .inline(Declaration::Height(pixels(VIEW_HEIGHT)));
            view
        });
        let viewport = stage.children(view)[0];
        let rows = stage.children(viewport)[0];
        Self {
            stage,
            viewport,
            rows,
            messages,
            scroll_to,
            built,
        }
    }

    fn frame(&mut self) {
        self.stage.frame();
    }

    /// Runs frames until one leaves the rows with elements and the offset as the frame before
    /// left them.
    fn come_to_rest(&mut self) {
        for _ in 0..FRAMES_TO_REST {
            let before = (self.built_keys(), self.offset().to_bits());
            self.frame();
            if (self.built_keys(), self.offset().to_bits()) == before {
                return;
            }
        }
        panic!("the list comes to rest within {FRAMES_TO_REST} frames");
    }

    fn offset(&self) -> f64 {
        self.stage.tree().scroll_offset(self.viewport).y
    }

    fn limit(&self) -> f64 {
        self.stage.tree().scroll_limit(self.viewport).y
    }

    fn view_box(&self) -> Rect {
        self.stage.tree().surface_box(self.viewport)
    }

    /// The keys of the messages whose rows have elements, in their order.
    fn built_keys(&self) -> Vec<usize> {
        let built = self.built.borrow();
        self.stage
            .children(self.rows)
            .iter()
            .map(|row| {
                built
                    .iter()
                    .find(|(_, element)| element == row)
                    .map(|(key, _)| *key)
                    .expect("every row of the list was built by the test")
            })
            .collect()
    }

    /// The element of the row of a message now.
    fn row_of(&self, key: usize) -> ElementId {
        let tree = self.stage.tree();
        self.built
            .borrow()
            .iter()
            .rev()
            .find(|(built_key, element)| *built_key == key && tree.contains(*element))
            .map(|(_, element)| *element)
            .expect("the row of the message has an element")
    }

    /// Where the row of a message stands on the surface.
    fn place_of(&self, key: usize) -> Rect {
        self.stage.tree().surface_box(self.row_of(key))
    }

    /// The message of the first row that reaches into the view, and how far below the top of
    /// the view its top lies.
    fn first_in_view(&self) -> (usize, f32) {
        let view_top = self.view_box().y;
        self.built_keys()
            .into_iter()
            .map(|key| (key, self.place_of(key)))
            .find(|(_, place)| place.y + place.height > view_top)
            .map(|(key, place)| (key, place.y - view_top))
            .expect("a row reaches into the view")
    }

    /// How far above the bottom of the view the bottom of the row of a message lies.
    fn above_the_bottom(&self, key: usize) -> f32 {
        let view = self.view_box();
        let row = self.place_of(key);
        view.y + view.height - (row.y + row.height)
    }

    fn wheel(&mut self, by: f32) {
        let surface = self.stage.surface;
        self.stage.wheel_on(surface, OVER_THE_VIEW, Point { x: 0.0, y: by });
    }

    fn height_of(&mut self, key: usize) -> Signal<f32> {
        self.stage.runtime.with(self.messages, |messages| {
            messages
                .iter()
                .find(|message| message.key == key)
                .map(|message| message.height)
                .expect("the feed has the message")
        })
    }

    fn grow(&mut self, key: usize, by: f32) {
        let height = self.height_of(key);
        self.stage.runtime.update(height, |height| *height += by);
    }

    fn insert_first(&mut self, key: usize, height: f32) {
        let height = self.stage.runtime.signal(height);
        self.stage
            .runtime
            .update(self.messages, |messages| messages.insert(0, Message { key, height }));
    }

    fn add_last(&mut self, key: usize, height: f32) {
        let height = self.stage.runtime.signal(height);
        self.stage
            .runtime
            .update(self.messages, |messages| messages.push(Message { key, height }));
    }
}

fn assert_same_place(now: f32, before: f32, what: &str) {
    assert!((now - before).abs() < SAME_PLACE, "{what}: {now} is not {before}");
}

#[test]
fn only_the_rows_in_and_near_the_view_have_elements() {
    let mut feed = Feed::new((0..10_000).map(varied_height), 300.0, Opening::AtTheStart);
    feed.come_to_rest();
    assert_rows_meet_the_view(&feed);

    feed.stage
        .surfaces
        .surface_mut(feed.stage.surface)
        .tree_mut()
        .scroll_to(feed.viewport, Offset { x: 0.0, y: 3_000_000.0 });
    feed.come_to_rest();

    assert!(feed.offset() > 2_000_000.0, "the view went far down: {}", feed.offset());
    assert_rows_meet_the_view(&feed);
}

/// Every row with an element reaches into the stretch from half a view above the view to half
/// a view below it, and the rows cover the whole view.
fn assert_rows_meet_the_view(feed: &Feed) {
    let view = feed.view_box();
    let keys = feed.built_keys();
    assert!(keys.len() < 50, "{} rows have elements", keys.len());
    for key in &keys {
        let row = feed.place_of(*key);
        assert!(
            row.y + row.height > view.y - HALF_VIEW && row.y < view.y + view.height + HALF_VIEW,
            "row {key} at {} to {} is far from the view at {} to {}",
            row.y,
            row.y + row.height,
            view.y,
            view.y + view.height
        );
    }
    let first = feed.place_of(keys[0]);
    let last = feed.place_of(keys[keys.len() - 1]);
    assert!(first.y <= view.y, "the rows begin above the view");
    assert!(
        last.y + last.height >= view.y + view.height,
        "the rows end below the view"
    );
}

#[test]
fn a_list_that_follows_its_end_shows_its_last_row_at_the_bottom_of_the_view_in_its_first_frame() {
    let mut feed = Feed::new((0..100).map(|_| 100.0), 50.0, Opening::FollowingTheEnd);

    feed.frame();

    assert_same_place(feed.above_the_bottom(99), 0.0, "the last row at the bottom");
    assert_eq!(feed.offset().to_bits(), feed.limit().to_bits());
}

#[test]
fn the_last_row_that_grows_in_every_frame_keeps_its_bottom_at_the_bottom_of_the_view() {
    let mut feed = Feed::new((0..100).map(|_| 100.0), 100.0, Opening::FollowingTheEnd);
    feed.come_to_rest();

    for _ in 0..10 {
        feed.grow(99, 100.0);
        feed.frame();
        assert_same_place(feed.above_the_bottom(99), 0.0, "the last row at the bottom");
    }
}

#[test]
fn a_wheel_up_leaves_the_end_and_the_row_in_view_keeps_its_place_as_the_last_row_grows() {
    let mut feed = Feed::new((0..100).map(|_| 100.0), 100.0, Opening::FollowingTheEnd);
    feed.come_to_rest();

    feed.wheel(-300.0);
    feed.come_to_rest();
    let (key, top) = feed.first_in_view();
    let offset = feed.offset();
    feed.grow(99, 100.0);
    feed.frame();

    assert_eq!(feed.first_in_view().0, key);
    assert_same_place(feed.first_in_view().1, top, "the first row in view");
    assert_eq!(feed.offset().to_bits(), offset.to_bits(), "the offset stays");
    feed.frame();
    assert_same_place(feed.place_of(key).y - feed.view_box().y, top, "the first row in view");
}

#[test]
fn a_wheel_back_to_the_end_makes_the_list_follow_its_end_again() {
    let mut feed = Feed::new((0..100).map(|_| 100.0), 100.0, Opening::FollowingTheEnd);
    feed.come_to_rest();
    feed.wheel(-300.0);
    feed.come_to_rest();

    feed.wheel(1_000.0);
    feed.frame();
    assert_eq!(feed.offset().to_bits(), feed.limit().to_bits());
    for _ in 0..3 {
        feed.grow(99, 100.0);
        feed.frame();
        assert_same_place(feed.above_the_bottom(99), 0.0, "the last row at the bottom");
    }
}

#[test]
fn a_row_above_the_view_that_grows_leaves_the_first_row_in_view_where_it_stands() {
    let mut feed = Feed::new((0..1_000).map(|_| 100.0), 100.0, Opening::AtTheStart);
    feed.come_to_rest();
    feed.wheel(5_050.0);
    feed.come_to_rest();
    let view_top = feed.view_box().y;
    let above = feed
        .built_keys()
        .into_iter()
        .find(|key| {
            let row = feed.place_of(*key);
            row.y + row.height <= view_top
        })
        .expect("a row above the view has an element");
    let (key, top) = feed.first_in_view();

    feed.grow(above, 500.0);
    feed.frame();

    assert_eq!(feed.first_in_view().0, key);
    assert_same_place(feed.first_in_view().1, top, "the first row in view");
}

#[test]
fn a_scroll_up_through_rows_counted_at_a_fifth_of_their_height_moves_the_row_in_view_by_the_wheel_alone() {
    let heights = (0..1_000).map(|index| if index < 900 { 200.0 } else { 40.0 });
    let mut feed = Feed::new(heights, 40.0, Opening::FollowingTheEnd);
    feed.come_to_rest();

    for _ in 0..40 {
        let (key, top) = feed.first_in_view();
        feed.wheel(-150.0);
        feed.frame();
        let now = feed.place_of(key).y - feed.view_box().y;
        assert_same_place(now, top + 150.0, &format!("row {key} moved by the wheel"));
    }
    assert!(
        feed.first_in_view().0 < 890,
        "the view reached the rows of 200 pixels: {:?}",
        feed.first_in_view()
    );
}

#[test]
fn a_row_asked_for_stands_at_the_top_of_the_view_in_the_next_frame() {
    let mut feed = Feed::new((0..10_000).map(varied_height), 300.0, Opening::AtTheStart);
    feed.come_to_rest();

    feed.stage.runtime.set(feed.scroll_to, Some(5_000));
    feed.frame();

    assert_same_place(feed.place_of(5_000).y, feed.view_box().y, "the row asked for");
    assert_eq!(feed.stage.runtime.get(feed.scroll_to), None);
    feed.come_to_rest();
    assert_same_place(feed.place_of(5_000).y, feed.view_box().y, "the row asked for");
}

#[test]
fn a_key_no_message_has_scrolls_nothing_then_or_later() {
    let mut feed = Feed::new((0..1_000).map(|_| 100.0), 100.0, Opening::AtTheStart);
    feed.come_to_rest();

    feed.stage.runtime.set(feed.scroll_to, Some(5_000));
    feed.frame();
    assert_eq!(feed.offset().to_bits(), 0.0_f64.to_bits());
    assert_eq!(feed.stage.runtime.get(feed.scroll_to), None);

    feed.add_last(5_000, 100.0);
    feed.come_to_rest();
    assert_eq!(feed.offset().to_bits(), 0.0_f64.to_bits());
}

#[test]
fn a_message_added_before_the_first_leaves_the_row_in_view_where_it_stands() {
    let mut feed = Feed::new((0..1_000).map(|_| 100.0), 100.0, Opening::AtTheStart);
    feed.frame();
    feed.stage.runtime.set(feed.scroll_to, Some(50));
    feed.come_to_rest();
    assert_eq!(feed.first_in_view().0, 50);
    assert_same_place(feed.first_in_view().1, 0.0, "row 50");

    feed.insert_first(1_000, 300.0);
    feed.frame();

    assert_eq!(feed.first_in_view().0, 50);
    assert_same_place(feed.first_in_view().1, 0.0, "row 50");
}

#[test]
fn rows_out_of_the_window_count_as_the_estimate_until_rows_are_measured_and_then_as_their_mean() {
    let mut feed = Feed::new((0..1_000).map(|_| 50.0), 20.0, Opening::AtTheStart);

    feed.frame();
    let built = feed.built_keys().len();
    let estimated = rows_long(built, 50.0) + rows_long(1_000 - built, 20.0);
    assert_same_place(feed.stage.tree().border_box(feed.rows).height, estimated, "the content");

    feed.frame();
    assert!(
        feed.built_keys().len() < built,
        "the measured viewport holds fewer rows"
    );
    assert_same_place(
        feed.stage.tree().border_box(feed.rows).height,
        rows_long(1_000, 50.0),
        "the content",
    );
}

/// How long `rows` rows of `height` are.
fn rows_long(rows: usize, height: f32) -> f32 {
    f32::from(u16::try_from(rows).expect("fewer rows than 2^16")) * height
}
