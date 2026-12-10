mod support;

use morok_core::{ElementId, Rect, Role};
use support::{CHARACTER_WIDTH, LINE_HEIGHT, Scene};

const LABEL: &str = "Stop";
const LABEL_WIDTH: f32 = 4.0 * CHARACTER_WIDTH;
/// Nineteen characters: beside the label wider than the column on one line, two lines within it.
const NOTE: &str = "aaaa bbbb cccc dddd";
const COLUMN_WIDTH: f32 = 200.0;

struct NarrowColumn {
    scene: Scene,
    row: ElementId,
    second: ElementId,
}

impl NarrowColumn {
    fn with_row(row_style: &str, second_text: &str) -> Self {
        let mut scene = Scene::new(&format!(
            ".column {{ display: flex; flex-direction: column; align-items: flex-start; width: 200px; }}\n\
             .row {{ display: flex; {row_style} }}"
        ));
        let column = scene.add(scene.root(), Role::Element, &["column"]);
        let row = scene.add(column, Role::Element, &["row"]);
        scene.add_text(row, LABEL);
        let second = scene.add_text(row, second_text);
        scene.frame();
        Self { scene, row, second }
    }
}

#[test]
fn a_flex_row_that_fits_its_content_shrinks_to_a_narrower_column() {
    let NarrowColumn { scene, row, second } = NarrowColumn::with_row("", NOTE);

    assert_eq!(
        scene.border_box(row),
        Rect::new(0.0, 0.0, COLUMN_WIDTH, 2.0 * LINE_HEIGHT),
        "the row ends where the column ends"
    );
    assert_eq!(
        scene.border_box(second),
        Rect::new(LABEL_WIDTH, 0.0, COLUMN_WIDTH - LABEL_WIDTH, 2.0 * LINE_HEIGHT),
        "the note wraps in the room the label leaves"
    );
}

#[test]
fn the_padding_of_a_row_shrunk_to_its_column_lies_within_the_column() {
    let NarrowColumn { scene, row, second } = NarrowColumn::with_row("padding: 0 10px; gap: 10px;", NOTE);

    assert_eq!(
        scene.border_box(row),
        Rect::new(0.0, 0.0, COLUMN_WIDTH, 2.0 * LINE_HEIGHT),
        "the row ends where the column ends"
    );
    assert_eq!(
        scene.border_box(second),
        Rect::new(60.0, 0.0, 130.0, 2.0 * LINE_HEIGHT),
        "the note ends where the padding begins"
    );
}

#[test]
fn a_wrapping_row_shrinks_to_its_column_when_one_item_is_wider() {
    let NarrowColumn { scene, row, second } =
        NarrowColumn::with_row("flex-wrap: wrap;", "aaaa bbbb cccc dddd eeee ffff");

    assert_eq!(
        scene.border_box(row),
        Rect::new(0.0, 0.0, COLUMN_WIDTH, 3.0 * LINE_HEIGHT),
        "the row ends where the column ends"
    );
    assert_eq!(
        scene.border_box(second),
        Rect::new(0.0, LINE_HEIGHT, COLUMN_WIDTH, 2.0 * LINE_HEIGHT),
        "the long text wraps on a line of its own"
    );
}

#[test]
fn a_row_never_shrinks_below_a_word_that_cannot_break() {
    let word = "a".repeat(25);
    let word_width = 25.0 * CHARACTER_WIDTH;
    let NarrowColumn { scene, row, second } = NarrowColumn::with_row("", &word);

    assert_eq!(
        scene.border_box(row),
        Rect::new(0.0, 0.0, LABEL_WIDTH + word_width, LINE_HEIGHT),
        "the row is as wide as the label and the word"
    );
    assert_eq!(
        scene.border_box(second),
        Rect::new(LABEL_WIDTH, 0.0, word_width, LINE_HEIGHT),
        "the word stays whole"
    );
}
