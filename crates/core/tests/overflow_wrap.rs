mod support;

use morok_core::{ElementId, Rect, Role};
use support::{CHARACTER_WIDTH, ELLIPSIS, LINE_HEIGHT, Scene, lines_of_text};

/// Fifteen characters: a line and a half of a box ten characters wide.
const WORD: &str = "abcdefghijklmno";

/// A scene with one block ten characters wide under the root, and one text in the block.
fn text_in_block(block_style: &str, text: &str) -> (Scene, ElementId, ElementId) {
    let mut scene = Scene::new(&format!(".block {{ width: 100px; {block_style} }}"));
    let block = scene.add(scene.root(), Role::Element, &["block"]);
    let text = scene.add_text(block, text);
    scene.frame();
    (scene, block, text)
}

#[test]
fn a_word_wider_than_its_line_breaks_between_its_characters() {
    let (scene, block, _) = text_in_block("overflow-wrap: anywhere;", WORD);

    assert_eq!(lines_of_text(&scene), ["abcdefghij", "klmno"]);
    assert_eq!(scene.border_box(block), Rect::new(0.0, 0.0, 100.0, 2.0 * LINE_HEIGHT));
}

#[test]
fn a_word_moves_to_a_line_of_its_own_before_it_breaks() {
    let (scene, _, _) = text_in_block("overflow-wrap: anywhere;", &format!("an {WORD} pq rstuvw"));

    assert_eq!(lines_of_text(&scene), ["an", "abcdefghij", "klmno pq", "rstuvw"]);
}

#[test]
fn a_row_shrinks_to_its_column_when_its_long_word_may_break() {
    let mut scene = Scene::new(
        ".column { display: flex; flex-direction: column; align-items: flex-start; width: 200px; }\n\
         .row { display: flex; }\n\
         .breaking { overflow-wrap: anywhere; }",
    );
    let column = scene.add(scene.root(), Role::Element, &["column"]);
    let row = scene.add(column, Role::Element, &["row"]);
    scene.add_text(row, "Stop");
    let word = scene.add(row, Role::Element, &["breaking"]);
    scene.add_text(word, &"a".repeat(25));
    scene.frame();

    assert_eq!(
        scene.border_box(row),
        Rect::new(0.0, 0.0, 200.0, 2.0 * LINE_HEIGHT),
        "the row ends where the column ends"
    );
    assert_eq!(
        scene.border_box(word),
        Rect::new(
            4.0 * CHARACTER_WIDTH,
            0.0,
            200.0 - 4.0 * CHARACTER_WIDTH,
            2.0 * LINE_HEIGHT
        ),
        "the word breaks in the room the label leaves"
    );
}

#[test]
fn the_value_is_inherited_until_a_descendant_takes_it_back() {
    let mut scene = Scene::new(
        ".outer { width: 100px; overflow-wrap: anywhere; }\n\
         .whole { overflow-wrap: normal; }",
    );
    let outer = scene.add(scene.root(), Role::Element, &["outer"]);
    let inner = scene.add(outer, Role::Element, &[]);
    scene.add_text(inner, WORD);
    let whole = scene.add(outer, Role::Element, &["whole"]);
    scene.add_text(whole, WORD);
    scene.frame();

    assert_eq!(lines_of_text(&scene), ["abcdefghij", "klmno", WORD]);
}

#[test]
fn a_change_of_the_value_lays_the_text_out_again() {
    let mut scene = Scene::new(
        ".block { width: 100px; }\n\
         .breaking { overflow-wrap: anywhere; }",
    );
    let block = scene.add(scene.root(), Role::Element, &["block"]);
    scene.add_text(block, WORD);
    scene.frame();
    assert_eq!(lines_of_text(&scene), [WORD], "without the value the word stays whole");

    scene.add_classes(block, &["breaking"]);
    scene.frame();

    assert_eq!(lines_of_text(&scene), ["abcdefghij", "klmno"]);
    assert_eq!(
        scene.border_box(block).size().height.to_bits(),
        (2.0 * LINE_HEIGHT).to_bits()
    );
}

#[test]
fn a_text_whose_lines_do_not_wrap_is_not_broken() {
    for white_space in ["nowrap", "pre"] {
        let (scene, _, text) = text_in_block(&format!("overflow-wrap: anywhere; white-space: {white_space};"), WORD);

        assert_eq!(lines_of_text(&scene), [WORD], "{white_space}");
        assert_eq!(
            scene.tree.line_boxes(text)[0].rect,
            Rect::new(0.0, 0.0, 15.0 * CHARACTER_WIDTH, LINE_HEIGHT),
            "{white_space}"
        );
    }
}

#[test]
fn an_ellipsis_cuts_a_line_that_does_not_wrap_and_nothing_that_breaks() {
    let cutting = "overflow: hidden; text-overflow: ellipsis; overflow-wrap: anywhere;";

    let (one_line, _, _) = text_in_block(&format!("{cutting} white-space: nowrap;"), WORD);
    let (broken, _, _) = text_in_block(cutting, WORD);

    assert_eq!(lines_of_text(&one_line), [format!("abcdefghi{ELLIPSIS}")]);
    assert_eq!(lines_of_text(&broken), ["abcdefghij", "klmno"]);
}
