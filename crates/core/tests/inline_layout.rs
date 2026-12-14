mod support;

use morok_core::{ElementId, LineBox, Rect, Role};
use morok_css::SourceFile;
use morok_style::Display;
use support::Scene;

/// At the initial font size of 16 pixels a character of the test font is 10 pixels wide, with
/// 15 pixels above the baseline and 5 below it; at 32 pixels it is 20 wide, with 30 above and 10
/// below. A line height of `normal` is the content area of the font.
const TOKENS: &str = "--color-ink: #000000; --text-large: 32px;";

const INLINE: &str = ".inline { display: inline; }";

fn scene(rules: &str) -> Scene {
    let tokens = SourceFile::new(
        "tokens.css",
        format!(":root {{ {TOKENS} }}\n@media (prefers-color-scheme: dark) {{ :root {{ {TOKENS} }} }}\n"),
    );
    Scene::with_tokens(&tokens, &format!("{INLINE}\n{rules}"))
}

/// Adds an inline text with the given classes as the last child of `parent`.
fn add_inline_text(scene: &mut Scene, parent: ElementId, classes: &[&str], text: &str) -> ElementId {
    let element = scene.add(parent, Role::Text, classes);
    scene.tree.set_text(element, text);
    element
}

fn line(x: f32, y: f32, width: f32, height: f32, baseline: f32) -> LineBox {
    LineBox {
        rect: Rect::new(x, y, width, height),
        baseline,
    }
}

fn fragments(scene: &Scene, element: ElementId) -> Vec<Rect> {
    scene.tree.inline_fragments(element).collect()
}

/// The middle run sets every character 2 pixels wider, so how wide each line is tells which
/// characters of which run it holds.
#[test]
fn runs_of_different_styles_break_as_one_paragraph() {
    let mut scene = scene(".paragraph { width: 120px; }\n.spaced { display: inline; letter-spacing: 2px; }");
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph"]);
    add_inline_text(&mut scene, paragraph, &["inline"], "one ");
    add_inline_text(&mut scene, paragraph, &["spaced"], "two three");
    add_inline_text(&mut scene, paragraph, &["inline"], " four five");

    scene.frame();

    assert_eq!(
        scene.text_shaper.shaped_texts.last().map(String::as_str),
        Some("one two three four five")
    );
    assert_eq!(
        scene.tree.line_boxes(paragraph),
        [
            line(0.0, 0.0, 76.0, 20.0, 15.0),
            line(0.0, 20.0, 110.0, 20.0, 35.0),
            line(0.0, 40.0, 40.0, 20.0, 55.0),
        ]
    );
    assert_eq!(scene.border_box(paragraph), Rect::new(0.0, 0.0, 120.0, 60.0));
}

#[test]
fn white_space_collapses_across_runs_and_preserved_white_space_stays() {
    let mut scene = scene(".preserved { display: inline; white-space: pre; }");
    let collapsed = scene.add(scene.root(), Role::Element, &[]);
    for text in ["  one  ", "  two", " ", " three  "] {
        add_inline_text(&mut scene, collapsed, &["inline"], text);
    }
    let preserved = scene.add(scene.root(), Role::Element, &[]);
    add_inline_text(&mut scene, preserved, &["preserved"], "a  ");
    add_inline_text(&mut scene, preserved, &["inline"], " b ");

    scene.frame();

    assert!(
        scene
            .text_shaper
            .shaped_texts
            .iter()
            .any(|text| text == "one two three"),
        "{:?}",
        scene.text_shaper.shaped_texts
    );
    assert!(
        scene.text_shaper.shaped_texts.iter().any(|text| text == "a   b"),
        "{:?}",
        scene.text_shaper.shaped_texts
    );
    assert_eq!(scene.tree.line_boxes(collapsed), [line(0.0, 0.0, 130.0, 20.0, 15.0)]);
}

#[test]
fn every_white_space_character_collapses_and_white_space_alone_sets_no_line() {
    let mut scene = scene(".kept { display: inline; white-space: pre-wrap; }");
    let words = scene.add(scene.root(), Role::Element, &[]);
    add_inline_text(&mut scene, words, &["inline"], "one\t\ttwo\r\n");
    add_inline_text(&mut scene, words, &["inline"], "\u{C}three");
    let blank = scene.add(scene.root(), Role::Element, &[]);
    let white_space = scene.add_text(blank, " \n\t ");
    let kept = scene.add(scene.root(), Role::Element, &[]);
    add_inline_text(&mut scene, kept, &["kept"], "\ta b\t");
    add_inline_text(&mut scene, kept, &["inline"], "");

    scene.frame();

    let shaped = &scene.text_shaper.shaped_texts;
    assert!(shaped.iter().any(|text| text == "one two three"), "{shaped:?}");
    assert!(shaped.iter().any(|text| text == "\ta b\t"), "{shaped:?}");
    assert!(scene.tree.line_boxes(white_space).is_empty());
    assert_eq!(scene.border_box(blank), Rect::new(0.0, 20.0, 800.0, 0.0));
}

/// The large run reaches 30 pixels above the baseline and 10 below it: its line is 40 high,
/// the next one 20, as the strut of the block.
#[test]
fn a_larger_run_makes_its_line_taller() {
    let mut scene = scene(".paragraph { width: 100px; }\n.large { display: inline; font-size: var(--text-large); }");
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph"]);
    add_inline_text(&mut scene, paragraph, &["inline"], "aaaa ");
    add_inline_text(&mut scene, paragraph, &["large"], "bb");
    add_inline_text(&mut scene, paragraph, &["inline"], " cccc dddd");

    scene.frame();

    assert_eq!(
        scene.tree.line_boxes(paragraph),
        [line(0.0, 0.0, 90.0, 40.0, 30.0), line(0.0, 40.0, 90.0, 20.0, 55.0)]
    );
    assert_eq!(scene.border_box(paragraph), Rect::new(0.0, 0.0, 100.0, 60.0));
}

/// The tag opens with a border of 1 and a padding of 4 and closes with a border of 1 and a
/// padding of 6: the room of 5 before its first character and 7 after its last count in the
/// width of their lines, and its fragments take them only there. Upright a fragment covers the
/// content area of 20 with the border and padding above and below it, which leave the line as
/// high as it was.
#[test]
fn an_element_has_a_fragment_per_line_with_its_padding_and_border_on_the_first_and_last() {
    let mut scene = scene(
        ".paragraph { width: 100px; }\n\
         .tag { display: inline; border: 1px solid var(--color-ink); \
         padding-left: 4px; padding-right: 6px; padding-top: 2px; padding-bottom: 3px; }",
    );
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph"]);
    add_inline_text(&mut scene, paragraph, &["inline"], "aa ");
    let tag = scene.add(paragraph, Role::Element, &["tag"]);
    add_inline_text(&mut scene, tag, &["inline"], "bbb ccc ddd");
    add_inline_text(&mut scene, paragraph, &["inline"], " ee");

    scene.frame();

    assert_eq!(
        scene.tree.line_boxes(paragraph),
        [
            line(0.0, 0.0, 65.0, 20.0, 15.0),
            line(0.0, 20.0, 77.0, 20.0, 35.0),
            line(0.0, 40.0, 20.0, 20.0, 55.0),
        ]
    );
    assert_eq!(
        fragments(&scene, tag),
        [Rect::new(30.0, -3.0, 35.0, 27.0), Rect::new(0.0, 17.0, 77.0, 27.0)]
    );
}

#[test]
fn the_fragments_of_a_paragraph_lie_where_its_block_lies() {
    let mut scene = scene(".above { height: 30px; }\n.paragraph { padding-left: 8px; padding-top: 4px; }");
    scene.add(scene.root(), Role::Element, &["above"]);
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph"]);
    let word = add_inline_text(&mut scene, paragraph, &["inline"], "word");

    scene.frame();

    assert_eq!(fragments(&scene, word), [Rect::new(8.0, 34.0, 40.0, 20.0)]);
}

#[test]
fn a_run_of_inline_children_between_blocks_is_an_anonymous_block() {
    let mut scene = scene(".block { height: 30px; }");
    let root = scene.root();
    let above = scene.add(root, Role::Element, &["block"]);
    let first = add_inline_text(&mut scene, root, &["inline"], "inline ");
    let second = add_inline_text(&mut scene, root, &["inline"], "words");
    let below = scene.add(scene.root(), Role::Element, &["block"]);

    scene.frame();

    assert_eq!(scene.border_box(above), Rect::new(0.0, 0.0, 800.0, 30.0));
    assert_eq!(fragments(&scene, first), [Rect::new(0.0, 30.0, 70.0, 20.0)]);
    assert_eq!(fragments(&scene, second), [Rect::new(70.0, 30.0, 50.0, 20.0)]);
    assert_eq!(scene.border_box(below), Rect::new(0.0, 50.0, 800.0, 30.0));
}

#[test]
fn an_anonymous_block_follows_its_run_when_the_run_changes() {
    let mut scene = scene(".block { height: 30px; }");
    let root = scene.root();
    scene.add(root, Role::Element, &["block"]);
    let text = add_inline_text(&mut scene, root, &["inline"], "short");
    let below = scene.add(scene.root(), Role::Element, &["block"]);
    scene.frame();

    scene
        .tree
        .set_text(text, "a text that is long enough for two lines on a narrow root");
    scene.viewport.width = 300.0;
    scene.frame();

    assert_eq!(
        fragments(&scene, text),
        [Rect::new(0.0, 30.0, 300.0, 20.0), Rect::new(0.0, 50.0, 260.0, 20.0)]
    );
    assert_eq!(scene.border_box(below), Rect::new(0.0, 70.0, 300.0, 30.0));
}

#[test]
fn an_inline_child_of_a_flex_container_lays_out_as_a_block() {
    let mut scene = scene(".row { display: flex; }");
    let row = scene.add(scene.root(), Role::Element, &["row"]);
    let first = add_inline_text(&mut scene, row, &["inline"], "ab");
    let second = add_inline_text(&mut scene, row, &["inline"], "cd");

    scene.frame();

    assert_eq!(scene.tree.style(first).layout.display, Display::Block);
    assert_eq!(scene.border_box(first), Rect::new(0.0, 0.0, 20.0, 20.0));
    assert_eq!(scene.border_box(second), Rect::new(20.0, 0.0, 20.0, 20.0));
    assert!(fragments(&scene, first).is_empty());
}

#[test]
fn the_root_an_absolutely_positioned_element_and_a_scroll_lay_out_as_blocks() {
    let mut scene =
        scene(".floating { display: inline; position: absolute; }\n.scroll { display: inline; height: 40px; }");
    let root = scene.root();
    scene.add_classes(root, &["inline"]);
    let floating = add_inline_text(&mut scene, root, &["floating"], "float");
    let scroll = scene.add(scene.root(), Role::Scroll, &["scroll"]);

    scene.frame();

    assert_eq!(scene.tree.style(scene.root()).layout.display, Display::Block);
    assert_eq!(scene.tree.style(floating).layout.display, Display::Block);
    assert_eq!(scene.tree.style(scroll).layout.display, Display::Block);
    assert_eq!(scene.border_box(scroll), Rect::new(0.0, 0.0, 800.0, 40.0));
}

#[test]
fn a_child_moved_out_of_a_flex_container_lies_on_the_lines_of_its_new_block() {
    let mut scene = scene(".row { display: flex; }");
    let row = scene.add(scene.root(), Role::Element, &["row"]);
    let text = add_inline_text(&mut scene, row, &["inline"], "moved");
    let paragraph = scene.add(scene.root(), Role::Element, &[]);
    scene.frame();

    scene.tree.detach(text);
    scene.tree.append_child(paragraph, text);
    scene.frame();

    assert_eq!(scene.tree.style(text).layout.display, Display::Inline);
    assert_eq!(fragments(&scene, text), [Rect::new(0.0, 0.0, 50.0, 20.0)]);
}

#[test]
#[should_panic(expected = "holds the block-level Text")]
fn a_block_inside_an_inline_element_panics() {
    let mut scene = scene(".span { display: inline; }");
    let paragraph = scene.add(scene.root(), Role::Element, &[]);
    let span = scene.add(paragraph, Role::Element, &["span"]);
    scene.add_text(span, "a block-level text");

    scene.frame();
}

#[test]
fn a_new_style_of_an_inline_element_lays_its_paragraph_out_again() {
    let mut scene = scene(".large { font-size: var(--text-large); }");
    let paragraph = scene.add(scene.root(), Role::Element, &[]);
    add_inline_text(&mut scene, paragraph, &["inline"], "aa ");
    let span = scene.add(paragraph, Role::Element, &["inline"]);
    add_inline_text(&mut scene, span, &["inline"], "bb");
    scene.frame();
    assert_eq!(scene.tree.line_boxes(paragraph), [line(0.0, 0.0, 50.0, 20.0, 15.0)]);

    scene.add_classes(span, &["large"]);
    scene.frame();

    assert_eq!(scene.tree.line_boxes(paragraph), [line(0.0, 0.0, 70.0, 40.0, 30.0)]);
    assert_eq!(scene.border_box(paragraph), Rect::new(0.0, 0.0, 800.0, 40.0));
}

/// Every message of a thread is a paragraph of its own; the last one grows as a reply streams
/// in. Only its paragraph is measured and shaped again.
#[test]
fn a_growing_last_paragraph_is_the_only_text_shaped_again() {
    let mut scene = scene(".bold { display: inline; font-weight: bold; }");
    for number in ["one", "two", "three"] {
        let message = scene.add(scene.root(), Role::Element, &[]);
        add_inline_text(&mut scene, message, &["inline"], "message ");
        add_inline_text(&mut scene, message, &["bold"], number);
    }
    let last = scene.add(scene.root(), Role::Element, &[]);
    let reply = add_inline_text(&mut scene, last, &["inline"], "a reply");
    scene.frame();
    scene.text_shaper.measured_texts.clear();
    scene.text_shaper.shaped_texts.clear();

    scene.tree.set_text(reply, "a reply that grows");
    scene.frame();

    assert_eq!(scene.text_shaper.shaped_texts, ["a reply that grows"]);
    assert!(
        scene
            .text_shaper
            .measured_texts
            .iter()
            .all(|text| text == "a reply that grows"),
        "{:?}",
        scene.text_shaper.measured_texts
    );
    assert_eq!(fragments(&scene, reply), [Rect::new(0.0, 60.0, 180.0, 20.0)]);
}
