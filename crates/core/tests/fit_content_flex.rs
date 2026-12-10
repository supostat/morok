mod support;

use morok_core::{Rect, Role};
use support::{CHARACTER_WIDTH, LINE_HEIGHT, Scene};

const LABEL: &str = "Stop";
const LABEL_WIDTH: f32 = 4.0 * CHARACTER_WIDTH;
/// Nineteen characters: wider on one line than its maximum, two lines within it.
const NOTE: &str = "aaaa bbbb cccc dddd";
const MAX_WIDTH: f32 = 100.0;

#[test]
fn a_flex_row_that_fits_its_content_counts_an_item_within_its_maximum() {
    let mut scene = Scene::new(
        ".row { display: flex; position: absolute; top: 0; left: 0; }\n\
         .note { max-width: 100px; }",
    );
    let row = scene.add(scene.root(), Role::Element, &["row"]);
    scene.add_text(row, LABEL);
    let note = scene.add_text(row, NOTE);
    scene.add_classes(note, &["note"]);

    scene.frame();

    assert_eq!(
        scene.border_box(note),
        Rect::new(LABEL_WIDTH, 0.0, MAX_WIDTH, 2.0 * LINE_HEIGHT),
        "the note keeps within its maximum"
    );
    assert_eq!(
        scene.border_box(row),
        Rect::new(0.0, 0.0, LABEL_WIDTH + MAX_WIDTH, 2.0 * LINE_HEIGHT),
        "the row ends where its last item ends"
    );
}

#[test]
fn a_wrapping_flex_row_is_never_narrower_than_its_widest_item_within_its_maximum() {
    let mut scene = Scene::new(
        ".narrow { display: flex; width: 50px; }\n\
         .row { display: flex; flex-wrap: wrap; }\n\
         .item { width: 190px; max-width: 100px; height: 20px; }",
    );
    let narrow = scene.add(scene.root(), Role::Element, &["narrow"]);
    let row = scene.add(narrow, Role::Element, &["row"]);
    scene.add_text(row, LABEL);
    let item = scene.add(row, Role::Element, &["item"]);

    scene.frame();

    assert_eq!(
        scene.border_box(item),
        Rect::new(0.0, LINE_HEIGHT, MAX_WIDTH, LINE_HEIGHT),
        "the item keeps within its maximum on a line of its own"
    );
    assert_eq!(
        scene.border_box(row),
        Rect::new(0.0, 0.0, MAX_WIDTH, 2.0 * LINE_HEIGHT),
        "the row is as wide as its widest item"
    );
}
