mod support;

use std::borrow::Cow;

use morok_core::{ElementId, FontRequest, LineBox, Rect, Role, Size, TextShaper};
use morok_style::{FontStyle, FontVariantNumeric, FontWeight};
use support::Scene;

static SYSTEM: [Cow<'static, str>; 1] = [Cow::Borrowed("system-ui")];
static SYSTEM_MONOSPACE: [Cow<'static, str>; 1] = [Cow::Borrowed("ui-monospace")];

const RULES: &str = "\
    .paragraph { width: 260px; font-family: var(--font-ui); font-size: var(--text-md); }\n\
    .regular { display: inline; }\n\
    .bold { display: inline; font-weight: var(--text-weight-bold); }\n\
    .mono { display: inline; font-family: var(--font-mono); font-size: var(--text-lg); }";

/// How far the line box of a font with a line height of `normal` reaches above and below its
/// baseline on a surface of scale 1: its ascent, descent and line gap in whole pixels, the gap
/// split in halves, the upper half rounded down.
fn reach(shaper: &mut dyn TextShaper, families: &'static [Cow<'static, str>], size: f32, weight: u16) -> (f32, f32) {
    let metrics = shaper.font_metrics(&FontRequest {
        families,
        size,
        weight: FontWeight(weight),
        style: FontStyle::Normal,
        numeric: FontVariantNumeric::Normal,
    });
    let ascent = metrics.ascent.round();
    let descent = metrics.descent.round();
    let line_gap = metrics.line_gap.round();
    let above = (line_gap / 2.0).floor() + ascent;
    (above, ascent + descent + line_gap - above)
}

/// The number of the line a fragment lies on: the line box that holds its middle.
fn line_of(lines: &[LineBox], fragment: Rect) -> usize {
    let middle = fragment.y + fragment.height / 2.0;
    lines
        .iter()
        .position(|line| line.rect.y <= middle && middle < line.rect.y + line.rect.height)
        .unwrap_or_else(|| panic!("a line holds the fragment {fragment:?}: {lines:?}"))
}

fn fragments(scene: &Scene, element: ElementId) -> Vec<Rect> {
    scene.tree.inline_fragments(element).collect()
}

fn add_inline_text(scene: &mut Scene, parent: ElementId, class: &str, text: &str) -> ElementId {
    let element = scene.tree.create(Role::Text);
    scene.add_classes(element, &[class]);
    scene.tree.set_text(element, text);
    scene.tree.append_child(parent, element);
    element
}

/// A paragraph of a regular, a bold and a monospace run, set by Core Text: the bold run breaks
/// across lines it shares with the runs around it, and every line is as high as the boxes of
/// the runs on it reach, as CSS 2.1 §10.8 has it. Core Text gives the monospace font and the
/// interface font of the system the same ascent and descent at one size, so the monospace run
/// is set at twice the size, where its metrics are larger, and raises its line.
#[test]
fn core_text_sets_a_paragraph_of_inline_runs_in_lines_as_high_as_their_fonts() {
    let mut scene = Scene::new(
        RULES,
        Size {
            width: 400.0,
            height: 300.0,
        },
    );
    let paragraph = scene.add(scene.root(), &["paragraph"]);
    let opening = add_inline_text(&mut scene, paragraph, "regular", "A regular opening, then ");
    let bold = add_inline_text(
        &mut scene,
        paragraph,
        "bold",
        "a bold sentence that runs on across the break of its line,",
    );
    add_inline_text(&mut scene, paragraph, "regular", " and after it some ");
    let mono = add_inline_text(&mut scene, paragraph, "mono", "monospace");
    let closing = add_inline_text(&mut scene, paragraph, "regular", " words to close the paragraph.");

    scene.frame();

    let lines = scene.tree.line_boxes(paragraph).to_vec();
    let bold_fragments = fragments(&scene, bold);
    let opening_fragments = fragments(&scene, opening);
    assert!(bold_fragments.len() >= 2, "the bold run breaks: {bold_fragments:?}");
    assert_eq!(
        line_of(&lines, *opening_fragments.last().expect("the opening has a fragment")),
        line_of(&lines, bold_fragments[0]),
        "the bold run begins on the last line of the opening"
    );
    let mono_fragments = fragments(&scene, mono);
    assert_eq!(mono_fragments.len(), 1, "{mono_fragments:?}");
    let mono_line = line_of(&lines, mono_fragments[0]);

    let regular = reach(&mut scene.text_shaper, &SYSTEM, 16.0, 400);
    let heavy = reach(&mut scene.text_shaper, &SYSTEM, 16.0, 700);
    let monospace = reach(&mut scene.text_shaper, &SYSTEM_MONOSPACE, 32.0, 400);
    assert!(
        monospace.0 + monospace.1 > regular.0 + regular.1,
        "the monospace font reaches farther: {monospace:?} against {regular:?}"
    );
    let mut top = 0.0;
    for (number, line) in lines.iter().enumerate() {
        let mut reaches = vec![regular];
        if bold_fragments
            .iter()
            .any(|fragment| line_of(&lines, *fragment) == number)
        {
            reaches.push(heavy);
        }
        if number == mono_line {
            reaches.push(monospace);
        }
        let above = reaches.iter().map(|reach| reach.0).fold(0.0, f32::max);
        let below = reaches.iter().map(|reach| reach.1).fold(0.0, f32::max);
        let expected = LineBox {
            rect: Rect::new(0.0, top, line.rect.width, above + below),
            baseline: top + above,
        };
        assert_eq!(*line, expected, "line {number} of {lines:?}");
        top += above + below;
    }
    assert!(
        lines[mono_line].rect.height > regular.0 + regular.1,
        "the monospace run raises its line: {lines:?}"
    );
    assert!(!fragments(&scene, closing).is_empty());
    assert_eq!(scene.border_box(paragraph), Rect::new(0.0, 0.0, 260.0, top));
}
