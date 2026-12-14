mod support;

use morok_core::accesskit::{NodeId, Rect as NodeRect, Role as NodeRole};
use morok_core::{BoxFrame, Corners, DisplayItem, ElementId, Point, PointerEventKind, Rect, Role, Sides};
use morok_css::SourceFile;
use morok_style::Color;
use support::{InputLog, Scene};

/// At the initial font size of 16 pixels a character of the test font is 10 pixels wide, with
/// 15 pixels above the baseline and 5 below it. It says its underline begins 2 pixels below the
/// baseline and its line through 6 pixels above it, both 1 pixel thick.
const TOKENS: &str = "--color-ink: #000000; --color-paper: #FFFFFF; --color-red: #FF0000; \
    --color-blue: #0000FF; --color-mark: #FFFF00; --radius-small: 4px; --text-large: 28px;";

const RULES: &str = ".paragraph { width: 300px; color: var(--color-ink); }\n\
    .narrow { width: 100px; }\n\
    .paper { background-color: var(--color-paper); }\n\
    .inline { display: inline; }\n\
    .mark { display: inline; background-color: var(--color-mark); }\n\
    .tag { display: inline; border: 2px solid var(--color-ink); border-radius: var(--radius-small); }\n\
    .red { display: inline; color: var(--color-red); }\n\
    .blue { display: inline; color: var(--color-blue); }\n\
    .under { display: inline; text-decoration: underline; }\n\
    .large-under { display: inline; font-size: var(--text-large); text-decoration: underline; }\n\
    .struck { display: inline; text-decoration: line-through; }\n\
    .link { display: inline; color: var(--color-blue); }\n\
    .link:hover { color: var(--color-red); }\n\
    .row { display: flex; }";

const INK: Color = rgb(0, 0, 0);
const RED: Color = rgb(255, 0, 0);
const BLUE: Color = rgb(0, 0, 255);

const fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color {
        red,
        green,
        blue,
        alpha: 1.0,
    }
}

fn scene() -> Scene {
    let tokens = SourceFile::new(
        "tokens.css",
        format!(":root {{ {TOKENS} }}\n@media (prefers-color-scheme: dark) {{ :root {{ {TOKENS} }} }}\n"),
    );
    Scene::with_tokens(&tokens, RULES)
}

fn add_inline_text(scene: &mut Scene, parent: ElementId, class: &str, text: &str) -> ElementId {
    let element = scene.add(parent, Role::Text, &[class]);
    scene.tree.set_text(element, text);
    element
}

/// What each item of the display list is, in paint order.
fn item_kinds(scene: &Scene) -> Vec<&'static str> {
    scene
        .tree
        .display_list()
        .items()
        .iter()
        .map(|item| match item {
            DisplayItem::Background { .. } => "background",
            DisplayItem::Border { .. } => "border",
            DisplayItem::GlyphRun { .. } => "glyphs",
            DisplayItem::TextDecoration { .. } => "decoration",
            _ => "other",
        })
        .collect()
}

fn glyph_run_colors(scene: &Scene) -> Vec<Color> {
    scene
        .tree
        .display_list()
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

/// A paragraph of 100 pixels: "see " and a link to "the docs here", which breaks after "the".
/// The link covers 40 to 70 on the first line and 0 to 90 on the second.
struct LinkScene {
    scene: Scene,
    paragraph: ElementId,
    see: ElementId,
    link: ElementId,
    link_text: ElementId,
}

impl LinkScene {
    fn new() -> Self {
        let mut scene = scene();
        let paragraph = scene.add(scene.root(), Role::Element, &["paragraph", "narrow"]);
        let see = add_inline_text(&mut scene, paragraph, "inline", "see ");
        let link = scene.add(paragraph, Role::Element, &["link"]);
        let link_text = add_inline_text(&mut scene, link, "inline", "the docs here");
        scene.tree.set_accessible_role(link, Some(NodeRole::Link));
        scene.frame();
        Self {
            scene,
            paragraph,
            see,
            link,
            link_text,
        }
    }
}

#[test]
fn a_paragraph_paints_after_its_box_the_boxes_of_its_inline_elements_then_its_runs() {
    let mut scene = scene();
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph", "paper"]);
    add_inline_text(&mut scene, paragraph, "inline", "aa ");
    let mark = scene.add(paragraph, Role::Element, &["mark"]);
    add_inline_text(&mut scene, mark, "inline", "bb");
    add_inline_text(&mut scene, paragraph, "inline", " cc");

    scene.frame();

    assert_eq!(
        item_kinds(&scene),
        ["background", "background", "glyphs", "glyphs", "glyphs"]
    );
    let DisplayItem::Background { frame, .. } = scene.tree.display_list().items()[1] else {
        panic!("the second item is the background of the mark");
    };
    assert_eq!(frame.border_box, Rect::new(30.0, 0.0, 20.0, 20.0));
}

#[test]
fn a_text_laid_out_as_a_flex_container_in_a_block_paints_its_lines() {
    let mut scene = scene();
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph"]);
    let text = scene.add(paragraph, Role::Text, &["row"]);
    scene.tree.set_text(text, "row");

    scene.frame();

    assert_eq!(item_kinds(&scene), ["glyphs"]);
}

/// The tag opens on the first line after "aaaa " and closes on the second after "ccc": the
/// first fragment takes its left border and corners, the last its right ones.
#[test]
fn the_box_of_an_element_broken_across_lines_is_sliced_between_its_fragments() {
    let mut scene = scene();
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph", "narrow"]);
    add_inline_text(&mut scene, paragraph, "inline", "aaaa ");
    let tag = scene.add(paragraph, Role::Element, &["tag"]);
    add_inline_text(&mut scene, tag, "inline", "bbb ccc");

    scene.frame();

    let frames: Vec<BoxFrame> = scene
        .tree
        .display_list()
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Border { frame, .. } => Some(*frame),
            _ => None,
        })
        .collect();
    assert_eq!(
        frames,
        [
            BoxFrame {
                border_box: Rect::new(50.0, -2.0, 32.0, 24.0),
                border_widths: Sides {
                    top: 2.0,
                    right: 0.0,
                    bottom: 2.0,
                    left: 2.0,
                },
                radii: Corners {
                    top_left: 4.0,
                    top_right: 0.0,
                    bottom_right: 0.0,
                    bottom_left: 4.0,
                },
            },
            BoxFrame {
                border_box: Rect::new(0.0, 18.0, 32.0, 24.0),
                border_widths: Sides {
                    top: 2.0,
                    right: 2.0,
                    bottom: 2.0,
                    left: 0.0,
                },
                radii: Corners {
                    top_left: 0.0,
                    top_right: 4.0,
                    bottom_right: 4.0,
                    bottom_left: 0.0,
                },
            },
        ]
    );
    assert_eq!(scene.border_box(paragraph), Rect::new(0.0, 0.0, 100.0, 40.0));
}

#[test]
fn every_run_paints_in_the_color_of_its_text() {
    let mut scene = scene();
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph"]);
    add_inline_text(&mut scene, paragraph, "inline", "ink ");
    add_inline_text(&mut scene, paragraph, "red", "red ");
    let blue = scene.add(paragraph, Role::Element, &["blue"]);
    add_inline_text(&mut scene, blue, "inline", "blue");

    scene.frame();

    assert_eq!(glyph_run_colors(&scene), [INK, RED, BLUE]);
}

/// The rectangles of the text decorations of the display list, in paint order.
fn decoration_rects(scene: &Scene) -> Vec<Rect> {
    scene
        .tree
        .display_list()
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::TextDecoration { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

/// "plain " takes 60 pixels and "under " 60 more; the baseline lies 15 pixels down. At 16
/// pixels on a surface of one device pixel to a CSS pixel the underline is 1 pixel thick and 1
/// below the baseline; the line through is where the font says.
#[test]
fn a_run_has_its_underline_below_its_glyphs_and_its_line_through_above_them() {
    let mut scene = scene();
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph"]);
    add_inline_text(&mut scene, paragraph, "inline", "plain ");
    add_inline_text(&mut scene, paragraph, "under", "under");
    add_inline_text(&mut scene, paragraph, "inline", " ");
    add_inline_text(&mut scene, paragraph, "struck", "struck");

    scene.frame();

    assert_eq!(
        item_kinds(&scene),
        ["glyphs", "decoration", "glyphs", "glyphs", "glyphs", "decoration"]
    );
    assert_eq!(
        decoration_rects(&scene),
        [Rect::new(60.0, 16.0, 50.0, 1.0), Rect::new(120.0, 9.0, 60.0, 1.0)]
    );
}

/// At 28 pixels on a surface of two device pixels to a CSS pixel the font is 56 device pixels
/// high: a tenth of that, 5.6, cut to 5 device pixels, is the thickness of the underline, and
/// half of it, 2.8, rounded up to 3, its distance below the baseline. A character is 17.5 pixels
/// wide.
#[test]
fn an_underline_is_a_tenth_of_the_font_size_thick_and_half_as_far_below_the_baseline() {
    let mut scene = scene();
    scene.scale = 2.0;
    let paragraph = scene.add(scene.root(), Role::Element, &["paragraph"]);
    add_inline_text(&mut scene, paragraph, "large-under", "large");

    scene.frame();

    let baseline = scene.tree.line_boxes(paragraph)[0].baseline;
    assert_eq!(decoration_rects(&scene), [Rect::new(0.0, baseline + 1.5, 87.5, 2.5)]);
}

#[test]
fn a_press_on_a_fragment_of_a_link_reaches_the_link_and_hover_repaints_it() {
    let LinkScene {
        mut scene,
        paragraph,
        link,
        link_text,
        ..
    } = LinkScene::new();
    let mut log = InputLog::default();

    scene.press(10.0, 30.0, &mut log);
    scene.release(10.0, 30.0, &mut log);
    scene.frame();

    let clicked = log.receivers_of(PointerEventKind::Clicked { click_count: 1 });
    assert_eq!(clicked[..3], [link_text, link, paragraph]);
    let link_event = log
        .pointer_events
        .iter()
        .position(|(element, _)| *element == link)
        .expect("the link heard of the press");
    assert_eq!(
        log.pointer_event_boxes[link_event],
        Rect::new(0.0, 0.0, 90.0, 40.0),
        "a pointer event tells an inline element the box around its fragments"
    );
    assert_eq!(glyph_run_colors(&scene)[1..], [RED, RED]);

    scene.move_pointer(200.0, 200.0, &mut log);
    scene.frame();

    assert_eq!(glyph_run_colors(&scene), [INK, BLUE, BLUE]);
}

#[test]
fn a_point_outside_every_fragment_hits_the_paragraph_and_one_inside_the_innermost_element() {
    let LinkScene {
        mut scene,
        paragraph,
        see,
        link_text,
        ..
    } = LinkScene::new();

    assert_eq!(scene.tree.element_at(point(85.0, 10.0)), Some(paragraph));
    assert_eq!(scene.tree.element_at(point(95.0, 30.0)), Some(paragraph));
    assert_eq!(scene.tree.element_at(point(10.0, 10.0)), Some(see));
    assert_eq!(scene.tree.element_at(point(50.0, 10.0)), Some(link_text));
}

#[test]
fn a_link_that_wraps_is_a_node_of_the_link_role_bounded_by_its_fragments() {
    let LinkScene { mut scene, link, .. } = LinkScene::new();

    let tree = scene.tree.accessibility_tree();

    let (_, node) = tree
        .nodes
        .iter()
        .find(|(id, _)| *id == NodeId::from(link))
        .expect("the link has a node");
    assert_eq!(node.role(), NodeRole::Link);
    assert_eq!(
        node.bounds(),
        Some(NodeRect {
            x0: 0.0,
            y0: 0.0,
            x1: 90.0,
            y1: 40.0,
        })
    );
}
