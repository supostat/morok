mod support;

use morok_core::{ElementId, Offset, Point, Role, ScrollAnchor, ScrollInput, ScrollPhase, Size};
use support::{CHARACTER_WIDTH, Scene};

const STAGE: &str = ".header { height: 20px; }\n\
    .tall-header { height: 120px; }\n\
    .viewport { overflow: auto; height: 300px; }\n\
    .row { height: 100px; }\n\
    .grown { height: 400px; }";

/// How far apart two lengths may be and still count as one.
const TOLERANCE: f64 = 0.01;

const ROWS: usize = 20;
/// How much longer a row grows.
const GROWTH: f64 = 300.0;
/// The limit of twenty rows of 100 pixels in a viewport 300 pixels high.
const END: f64 = 1700.0;

fn assert_near(actual: impl Into<f64>, expected: impl Into<f64>, what: &str) {
    let (actual, expected) = (actual.into(), expected.into());
    assert!(
        (actual - expected).abs() < TOLERANCE,
        "{what}: {actual} is not {expected}"
    );
}

/// A header of 20 pixels over a viewport 300 pixels high that scrolls one element of rows, each
/// 100 pixels high unless a test sizes it otherwise.
struct Feed {
    scene: Scene,
    header: ElementId,
    viewport: ElementId,
    rows: ElementId,
    items: Vec<ElementId>,
}

impl Feed {
    fn new(anchor: Option<FeedAnchor>) -> Self {
        let mut scene = Scene::new(STAGE);
        let header = scene.add(scene.root(), Role::Element, &["header"]);
        let viewport = scene.add(scene.root(), Role::Scroll, &["viewport"]);
        let rows = scene.add(viewport, Role::Element, &[]);
        let items = (0..ROWS).map(|_| scene.add(rows, Role::Element, &["row"])).collect();
        let mut feed = Self {
            scene,
            header,
            viewport,
            rows,
            items,
        };
        feed.anchor(anchor);
        feed.scene.frame();
        feed
    }

    fn anchor(&mut self, anchor: Option<FeedAnchor>) {
        let anchor = anchor.map(|anchor| ScrollAnchor {
            rows: self.rows,
            follows_end: anchor == FeedAnchor::FollowingTheEnd,
        });
        self.scene.tree.set_scroll_anchor(self.viewport, anchor);
    }

    fn offset(&self) -> f64 {
        self.scene.tree.scroll_offset(self.viewport).y
    }

    fn limit(&self) -> f64 {
        self.scene.tree.scroll_limit(self.viewport).y
    }

    /// How far below the top of the viewport the surface shows the top of the element.
    fn top_in_view(&self, element: ElementId) -> f64 {
        let port_top = self.scene.tree.surface_box(self.viewport).y;
        f64::from(self.scene.tree.surface_box(element).y - port_top)
    }

    fn scroll_to(&mut self, y: f64) {
        self.scene.tree.scroll_to(self.viewport, Offset { x: 0.0, y });
        self.scene.frame();
    }

    fn scroll(&mut self, delta_y: f32, phase: ScrollPhase) {
        self.scene.tree.scroll_input(&ScrollInput {
            position: Point { x: 100.0, y: 100.0 },
            delta: Point { x: 0.0, y: delta_y },
            phase,
        });
    }

    fn grow(&mut self, row: usize) {
        let grown = self.scene.class("grown");
        self.scene.tree.add_class(self.items[row], grown);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FeedAnchor {
    HoldingARow,
    FollowingTheEnd,
}

#[test]
fn a_row_above_the_anchor_that_grows_by_300_pixels_leaves_the_anchor_where_it_stood() {
    let mut feed = Feed::new(Some(FeedAnchor::HoldingARow));
    feed.scroll_to(450.0);
    assert_near(feed.top_in_view(feed.items[4]), -50.0, "row 4 reaches into the view");

    feed.grow(2);
    feed.scene.frame();

    assert_near(
        feed.top_in_view(feed.items[4]),
        -50.0,
        "row 4 stands where it stood in the frame of the change",
    );
    assert_near(feed.offset(), 450.0 + GROWTH, "the offset moves with row 4");
}

#[test]
fn a_row_below_the_anchor_that_grows_leaves_the_offset_where_it_stood() {
    let mut feed = Feed::new(Some(FeedAnchor::HoldingARow));
    feed.scroll_to(450.0);

    feed.grow(8);
    feed.scene.frame();

    assert_near(feed.offset(), 450.0, "the offset stays");
    assert_near(feed.top_in_view(feed.items[4]), -50.0, "row 4 stays");
}

#[test]
fn paragraphs_that_wrap_into_more_lines_in_a_narrower_viewport_keep_the_anchored_paragraph_where_it_stood() {
    let mut scene = Scene::new(".viewport { overflow: auto; height: 300px; }");
    let viewport = scene.add(scene.root(), Role::Scroll, &["viewport"]);
    let rows = scene.add(viewport, Role::Element, &[]);
    let words = ["word"; 60].join(" ");
    let paragraphs: Vec<ElementId> = (0..ROWS)
        .map(|_| {
            let paragraph = scene.add(rows, Role::Element, &[]);
            scene.add_text(paragraph, &words);
            paragraph
        })
        .collect();
    scene.tree.set_scroll_anchor(
        viewport,
        Some(ScrollAnchor {
            rows,
            follows_end: false,
        }),
    );
    scene.frame();
    let wide_height = scene.border_box(paragraphs[6]).height;
    let anchored_top = f64::from(scene.border_box(paragraphs[6]).y) + 10.0;
    scene.tree.scroll_to(
        viewport,
        Offset {
            x: 0.0,
            y: anchored_top,
        },
    );
    scene.frame();
    let top_in_view =
        |scene: &Scene| f64::from(scene.tree.surface_box(paragraphs[6]).y - scene.tree.surface_box(viewport).y);
    assert_near(top_in_view(&scene), -10.0, "paragraph 6 reaches into the view");

    scene.viewport = Size {
        width: 40.0 * CHARACTER_WIDTH,
        height: 600.0,
    };
    scene.frame();

    assert!(
        scene.border_box(paragraphs[6]).height > wide_height,
        "a narrower viewport wraps the paragraphs into more lines"
    );
    assert_near(
        top_in_view(&scene),
        -10.0,
        "paragraph 6 stands where it stood in the frame of the change",
    );
}

#[test]
fn content_that_follows_the_end_stands_at_the_new_end_when_its_last_row_grows() {
    let mut feed = Feed::new(Some(FeedAnchor::FollowingTheEnd));
    assert_near(feed.offset(), END, "the first frame shows the end");

    feed.grow(ROWS - 1);
    feed.scene.frame();

    assert_near(feed.limit(), END + GROWTH, "the content is longer");
    assert_near(feed.offset(), feed.limit(), "the offset is the new limit");
}

#[test]
fn content_that_follows_the_end_and_fits_its_viewport_stands_at_the_end_once_it_grows_past_it() {
    let mut scene = Scene::new(STAGE);
    let viewport = scene.add(scene.root(), Role::Scroll, &["viewport"]);
    let rows = scene.add(viewport, Role::Element, &[]);
    for _ in 0..2 {
        scene.add(rows, Role::Element, &["row"]);
    }
    scene.tree.set_scroll_anchor(
        viewport,
        Some(ScrollAnchor {
            rows,
            follows_end: true,
        }),
    );
    scene.frame();
    assert_near(scene.tree.scroll_limit(viewport).y, 0.0, "two rows fit");

    for _ in 0..3 {
        scene.add(rows, Role::Element, &["row"]);
    }
    scene.frame();

    assert_near(scene.tree.scroll_limit(viewport).y, 200.0, "five rows do not fit");
    assert_near(scene.tree.scroll_offset(viewport).y, 200.0, "the offset is the limit");
}

#[test]
fn a_wheel_up_before_the_frame_ends_following_the_end_and_the_anchor_holds() {
    let mut feed = Feed::new(Some(FeedAnchor::FollowingTheEnd));

    feed.scroll(-300.0, ScrollPhase::Discrete);
    feed.grow(ROWS - 1);
    feed.scene.frame();

    assert_near(feed.offset(), END - 300.0, "the offset is where the wheel put it");
    assert_near(feed.top_in_view(feed.items[14]), 0.0, "row 14 stands at the top");

    feed.grow(10);
    feed.scene.frame();

    assert_near(
        feed.top_in_view(feed.items[14]),
        0.0,
        "row 14 stands where it stood when a row above it grows",
    );
    assert_near(feed.offset(), END - 300.0 + GROWTH, "the offset moves with row 14");
}

#[test]
fn a_trackpad_gesture_under_way_at_the_end_goes_on_when_the_last_row_grows() {
    let mut feed = Feed::new(Some(FeedAnchor::FollowingTheEnd));

    feed.scroll(30.0, ScrollPhase::GestureBegan);
    feed.scene.frame();
    let pulled = feed.offset();
    assert!(pulled > END, "the gesture pulls the content past its end");
    let row_top = feed.top_in_view(feed.items[17]);

    feed.grow(ROWS - 1);
    feed.scene.frame();

    assert_near(feed.offset(), pulled, "no jump to the end");
    assert_near(feed.top_in_view(feed.items[17]), row_top, "row 17 stays");

    feed.scroll(-20.0, ScrollPhase::GestureChanged);
    feed.scene.frame();

    assert_near(feed.offset(), END + 10.0, "the gesture goes on");
}

#[test]
fn a_shift_during_a_gesture_moves_the_point_the_gesture_goes_on_from() {
    let mut feed = Feed::new(Some(FeedAnchor::HoldingARow));
    feed.scroll_to(450.0);

    feed.scroll(-20.0, ScrollPhase::GestureBegan);
    feed.scene.frame();
    feed.grow(2);
    feed.scene.frame();
    assert_near(
        feed.offset(),
        430.0 + GROWTH,
        "the anchor moves the content during the gesture",
    );

    feed.scroll(-20.0, ScrollPhase::GestureChanged);
    feed.scene.frame();

    assert_near(
        feed.offset(),
        410.0 + GROWTH,
        "the gesture goes on from where the content is",
    );
}

#[test]
fn an_element_scrolled_to_stands_at_the_top_of_the_viewport_after_one_frame_over_the_anchor_and_the_end() {
    let mut feed = Feed::new(Some(FeedAnchor::FollowingTheEnd));
    feed.scroll_to(450.0);

    feed.scene.tree.scroll_to_element(feed.viewport, feed.items[15]);
    feed.grow(2);
    feed.scene.frame();

    assert_near(
        feed.top_in_view(feed.items[15]),
        0.0,
        "row 15 stands at the top over the anchor",
    );
    assert_near(feed.offset(), 1500.0 + GROWTH, "the offset is the top of row 15");

    feed.scene.tree.scroll_to_element(feed.viewport, feed.items[ROWS - 2]);
    feed.scene.frame();

    assert_near(feed.limit(), END + GROWTH, "row 18 starts below the limit");
    assert_near(
        feed.offset(),
        feed.limit(),
        "a row near the end brings the content to its limit",
    );

    feed.scene.tree.scroll_to_element(feed.viewport, feed.items[5]);
    feed.grow(ROWS - 1);
    feed.scene.frame();

    assert_near(
        feed.top_in_view(feed.items[5]),
        0.0,
        "row 5 stands at the top over the end",
    );
}

#[test]
fn a_row_removed_before_the_frame_moves_nothing() {
    let mut feed = Feed::new(Some(FeedAnchor::HoldingARow));
    feed.scroll_to(450.0);

    feed.scene.tree.remove(feed.items[4]);
    feed.scene.frame();

    assert_near(feed.offset(), 450.0, "the offset stays");
    assert_near(feed.top_in_view(feed.items[5]), -50.0, "row 5 takes the place of row 4");
}

#[test]
fn a_header_that_grows_over_the_viewport_moves_nothing() {
    let mut feed = Feed::new(Some(FeedAnchor::HoldingARow));
    feed.scroll_to(450.0);

    let tall = feed.scene.class("tall-header");
    feed.scene.tree.add_class(feed.header, tall);
    feed.scene.frame();

    assert_near(feed.scene.border_box(feed.viewport).y, 120.0, "the viewport moved down");
    assert_near(feed.offset(), 450.0, "the offset stays");
    assert_near(feed.top_in_view(feed.items[4]), -50.0, "row 4 stays in the viewport");
}

#[test]
fn a_viewport_with_no_anchor_keeps_its_offset_as_its_rows_change() {
    let mut feed = Feed::new(None);
    feed.scroll_to(450.0);

    feed.grow(2);
    feed.scene.frame();

    assert_near(feed.offset(), 450.0, "a row above does not move the offset");
    assert_near(
        feed.top_in_view(feed.items[4]),
        250.0,
        "row 4 moves down with the row above",
    );

    feed.scroll_to(feed.limit());
    let end = feed.limit();
    feed.grow(ROWS - 1);
    feed.scene.frame();

    assert_near(feed.offset(), end, "the end is not followed");
}
