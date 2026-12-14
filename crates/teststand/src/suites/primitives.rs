use morok_core::{ElementId, Size, TextPlace};
use morok_css::SourceFile;
use morok_style::States;

use crate::case::Case;
use crate::moment::Moment;
use crate::scene::Scene;
use crate::suite::Suite;
use crate::suites::kit_tokens;

pub(crate) const NAME: &str = "primitives";

const STYLESHEET_PATH: &str = "crates/teststand/suites/primitives.css";
const STYLESHEET: &str = include_str!("../../suites/primitives.css");

const PANGRAM: &str = "The quick brown fox jumps over the lazy dog";
const PARAGRAPH: &str = "Morok draws every glyph itself, so each line has to break where a browser breaks it.";

/// An address with places to break and stretches without one.
const ADDRESS: &str = "arhiv-dvorovogo-orkestra-i-semejnyh-zapisej.domashnij-larets.example.org:8443";

/// The monospace families of the kit: SF Mono by its name, then as the font of `ui-monospace`.
const KIT_MONOSPACE_FAMILIES: &str = "--font-mono: \"SF Mono\", ui-monospace, \"JetBrains Mono\", monospace;";
/// Chrome knows no `ui-monospace`, and the system has no family named SF Mono: Chrome would set
/// monospace text in Menlo, the font of its `monospace`, and the kit in SF Mono. The suite sets
/// it in Menlo, which both find.
const SUITE_MONOSPACE_FAMILIES: &str = "--font-mono: Menlo, monospace;";

/// The primitives every component is made of: boxes, flex and grid layouts, and text.
pub(crate) fn suite() -> Suite {
    Suite {
        name: NAME,
        tokens: tokens(),
        component_stylesheets: Vec::new(),
        stylesheets: vec![SourceFile::new(STYLESHEET_PATH, STYLESHEET)],
        cases: vec![
            case("boxes", 392.0, 224.0, boxes),
            case("shadows", 496.0, 176.0, shadows),
            case("gradients", 328.0, 192.0, gradients),
            case("overlap", 320.0, 220.0, overlap),
            case("flex", 360.0, 332.0, flex),
            case("grid", 360.0, 228.0, grid),
            case("text-sizes", 420.0, 264.0, text_sizes),
            case("text-weights", 380.0, 160.0, text_weights),
            case("text-leading", 264.0, 316.0, text_leading),
            case("text-letter-spacing", 420.0, 168.0, text_letter_spacing),
            case("text-wrapping", 264.0, 464.0, text_wrapping),
            case("text-anywhere", 264.0, 344.0, text_anywhere),
            case("text-ellipsis", 264.0, 172.0, text_ellipsis),
            case("text-numbers", 184.0, 204.0, text_numbers),
            case("text-inline", 264.0, 288.0, text_inline),
            case("text-inline-leading", 264.0, 228.0, text_inline_leading),
            case("text-inline-blocks", 264.0, 236.0, text_inline_blocks),
            case("text-selected", 264.0, 200.0, text_selected),
        ],
    }
}

/// The tokens of the kit, with monospace text set in a font Chrome and the kit both find.
///
/// # Panics
///
/// When the light and the dark tokens of the kit do not name the monospace families the suite
/// replaces.
fn tokens() -> SourceFile {
    let kit = kit_tokens();
    assert_eq!(
        kit.text().matches(KIT_MONOSPACE_FAMILIES).count(),
        2,
        "the light and the dark tokens of the kit name its monospace families"
    );
    SourceFile::new(
        kit.path(),
        kit.text().replace(KIT_MONOSPACE_FAMILIES, SUITE_MONOSPACE_FAMILIES),
    )
}

/// A case on a surface that holds its stage and a strip of bare surface under it.
fn case(name: &'static str, width: f32, height: f32, build: fn(&mut Scene)) -> Case {
    Case {
        name,
        viewport: Size { width, height },
        build,
        moment: Moment::AtRest,
    }
}

fn stage(scene: &mut Scene) -> ElementId {
    scene.add(scene.root(), &["stage"])
}

fn boxes(scene: &mut Scene) {
    let stage = stage(scene);
    let swatches = scene.add(stage, &["swatches"]);
    scene.add(swatches, &["swatch"]);
    scene.add(swatches, &["swatch", "accent"]);
    scene.add(swatches, &["swatch", "pill"]);
    scene.add(swatches, &["swatch", "tab"]);
    scene.add(swatches, &["swatch", "thick"]);
    scene.add(swatches, &["swatch", "sunken"]);
    scene.add(swatches, &["swatch", "marked"]);
    scene.add(swatches, &["swatch", "ring"]);
    let hovered = scene.add(swatches, &["swatch"]);
    scene.set_state(hovered, States::HOVER);
    let pressed = scene.add(swatches, &["swatch", "accent"]);
    scene.set_state(pressed, States::HOVER.union(States::ACTIVE));
    let disabled = scene.add(swatches, &["swatch", "pill"]);
    scene.set_state(disabled, States::DISABLED);
}

fn shadows(scene: &mut Scene) {
    let stage = stage(scene);
    let elevations = scene.add(stage, &["elevations"]);
    scene.add(elevations, &["card", "raised"]);
    scene.add(elevations, &["card", "float"]);
    scene.add(elevations, &["card", "modal"]);
}

fn gradients(scene: &mut Scene) {
    let stage = stage(scene);
    let gradients = scene.add(stage, &["gradients"]);
    scene.add(gradients, &["gradient", "across"]);
    scene.add(gradients, &["gradient", "diagonal"]);
    scene.add(gradients, &["gradient", "fading"]);
    scene.add(gradients, &["gradient", "spot"]);
}

fn overlap(scene: &mut Scene) {
    let stage = stage(scene);
    let stack = scene.add(stage, &["stack"]);
    scene.add(stack, &["plate", "focused"]);
    scene.add(stack, &["plate"]);
    scene.add(stack, &["plate"]);
    scene.add(stack, &["badge"]);
    let porthole = scene.add(stage, &["porthole"]);
    scene.add(porthole, &["flood"]);
}

fn flex(scene: &mut Scene) {
    let stage = stage(scene);
    let rows = scene.add(stage, &["rows"]);

    let plain = scene.add(rows, &["row"]);
    scene.add(plain, &["chip"]);
    scene.add(plain, &["chip", "tall"]);
    scene.add(plain, &["chip", "growing"]);
    scene.add(plain, &["chip"]);

    let centered = scene.add(rows, &["row", "centered"]);
    scene.add(centered, &["chip"]);
    scene.add(centered, &["chip", "tall"]);
    scene.add(centered, &["chip"]);

    let spread = scene.add(rows, &["row", "spread"]);
    scene.add(spread, &["chip"]);
    scene.add(spread, &["chip", "tall"]);
    scene.add(spread, &["chip"]);

    let wrapping = scene.add(rows, &["row", "wrapping"]);
    scene.add(wrapping, &["chip", "wide"]);
    scene.add(wrapping, &["chip", "wide"]);
    scene.add(wrapping, &["chip", "half"]);
    scene.add(wrapping, &["chip", "pushed"]);

    let shrinking = scene.add(rows, &["row"]);
    scene.add(shrinking, &["chip", "rigid"]);
    scene.add(shrinking, &["chip", "wide"]);
    scene.add(shrinking, &["chip", "wide"]);
    scene.add(shrinking, &["chip", "wide"]);
}

fn grid(scene: &mut Scene) {
    let stage = stage(scene);
    let mixed = scene.add(stage, &["grid"]);
    scene.add(mixed, &["cell"]);
    scene.add(mixed, &["cell", "across"]);
    scene.add(mixed, &["cell", "down"]);
    scene.add(mixed, &["cell"]);
    scene.add(mixed, &["cell", "inset"]);
    scene.add(mixed, &["cell", "last"]);

    let even = scene.add(stage, &["grid", "even"]);
    for _ in 0..6 {
        scene.add(even, &["cell"]);
    }
}

fn text_sizes(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    scene.add_text(lines, &["size-xs"], PANGRAM);
    scene.add_text(lines, &["size-sm"], PANGRAM);
    scene.add_text(lines, &[], PANGRAM);
    scene.add_text(lines, &["size-lg"], PANGRAM);
    scene.add_text(lines, &["size-xl"], PANGRAM);
    scene.add_text(lines, &["size-2xl"], "The quick brown fox jumps");
}

fn text_weights(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines", "size-lg"]);
    scene.add_text(lines, &[], PANGRAM);
    scene.add_text(lines, &["weight-medium"], PANGRAM);
    scene.add_text(lines, &["weight-semibold"], PANGRAM);
    scene.add_text(lines, &["italic", "muted"], PANGRAM);
}

fn text_leading(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    for leading in ["leading-tight", "leading-normal"] {
        let column = scene.add(lines, &["column", leading]);
        scene.add_text(column, &[], PARAGRAPH);
    }
    let column = scene.add(lines, &["column"]);
    scene.add_text(column, &[], PARAGRAPH);
}

fn text_letter_spacing(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    scene.add_text(lines, &["tracking-tight"], PANGRAM);
    scene.add_text(lines, &[], PANGRAM);
    scene.add_text(lines, &["tracking-wide"], PANGRAM);
    scene.add_text(lines, &["tracking-wider"], PANGRAM);
}

fn text_wrapping(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    let wrapped = scene.add(lines, &["column"]);
    scene.add_text(wrapped, &[], PARAGRAPH);
    let centered = scene.add(lines, &["column", "middle"]);
    scene.add_text(centered, &[], PARAGRAPH);
    let right = scene.add(lines, &["column", "end", "muted"]);
    scene.add_text(right, &[], PARAGRAPH);
    let unbroken = scene.add(lines, &["column", "unbroken"]);
    scene.add_text(unbroken, &[], "One line, however narrow the box is");
    let long_word = scene.add(lines, &["column"]);
    scene.add_text(long_word, &[], "An uninterruptedlylongwordthatcannotbreak overflows");
}

fn text_anywhere(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    let long_word = scene.add(lines, &["column", "anywhere"]);
    scene.add_text(
        long_word,
        &[],
        "An uninterruptedlylongwordthatbreakswhereverthelineisfull goes on",
    );
    let address = scene.add(lines, &["column", "anywhere"]);
    scene.add_text(address, &[], ADDRESS);
    let fitted = scene.add(lines, &["column", "fitted"]);
    let shrinking = scene.add(fitted, &["shrinking"]);
    scene.add_text(shrinking, &["muted"], "Address");
    scene.add_text(shrinking, &["anywhere"], "larets.example.org/uninterruptedlylongword");
    let one_line = scene.add(lines, &["column", "truncated", "anywhere"]);
    scene.add_text(one_line, &[], ADDRESS);
}

fn text_ellipsis(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    let cut = scene.add(lines, &["column", "truncated"]);
    scene.add_text(cut, &[], PARAGRAPH);
    let fitting = scene.add(lines, &["column", "truncated"]);
    scene.add_text(fitting, &[], "A line that fits");
    let large = scene.add(lines, &["column", "truncated", "size-lg", "accented"]);
    scene.add_text(large, &[], PANGRAM);
}

fn text_numbers(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    for figures in [&["column", "figures"][..], &["column", "figures", "tabular"][..]] {
        let column = scene.add(lines, figures);
        scene.add_text(column, &[], "1,111,111.11");
        scene.add_text(column, &[], "9,876,543.20");
        scene.add_text(column, &[], "40,404.00");
    }
}

fn text_inline(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    for column in [&["column"][..], &["column", "middle"][..]] {
        let paragraph = scene.add(lines, column);
        formatted_paragraph(scene, paragraph);
    }
}

/// Bold, italic, inline code and a link among plain words, the code and the link broken
/// across lines.
fn formatted_paragraph(scene: &mut Scene, paragraph: ElementId) {
    scene.add_text(paragraph, &["inline"], "Set ");
    let strong = scene.add(paragraph, &["inline", "weight-semibold"]);
    scene.add_text(strong, &["inline"], "bold");
    scene.add_text(paragraph, &["inline"], ", ");
    let emphasis = scene.add(paragraph, &["inline", "italic"]);
    scene.add_text(emphasis, &["inline"], "italic");
    scene.add_text(paragraph, &["inline"], " and ");
    let code = scene.add(paragraph, &["code"]);
    scene.add_text(code, &["inline"], "inline code that wraps");
    scene.add_text(paragraph, &["inline"], " on the lines of one paragraph, with ");
    let link = scene.add(paragraph, &["link"]);
    scene.add_text(link, &["inline"], "a link that runs on to the next line");
    scene.add_text(paragraph, &["inline"], " at its end.");
}

fn text_inline_leading(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    for column in [&["column", "leading-tight"][..], &["column"][..]] {
        let paragraph = scene.add(lines, column);
        scene.add_text(paragraph, &["inline"], "Plain words, then ");
        scene.add_text(paragraph, &["inline", "mono"], "monospace words");
        scene.add_text(paragraph, &["inline"], " and a ");
        scene.add_text(paragraph, &["inline", "size-xl"], "larger");
        scene.add_text(paragraph, &["inline"], " run that raise the lines they lie on.");
    }
}

fn text_inline_blocks(scene: &mut Scene) {
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines"]);
    let column = scene.add(lines, &["column"]);

    let heading = scene.add(column, &["heading"]);
    scene.add_text(heading, &["inline"], "A heading with ");
    let code = scene.add(heading, &["code"]);
    scene.add_text(code, &["inline"], "code");

    let quote = scene.add(column, &["quote"]);
    scene.add_text(quote, &["inline"], "A quote with ");
    let emphasis = scene.add(quote, &["inline", "italic"]);
    scene.add_text(emphasis, &["inline"], "a word in italic");
    scene.add_text(quote, &["inline"], " inside it.");

    let item = scene.add(column, &["item"]);
    scene.add_text(item, &["inline"], "An item with ");
    let strong = scene.add(item, &["inline", "weight-semibold"]);
    scene.add_text(strong, &["inline"], "inline text");
    scene.add_text(item, &["inline"], " and then a list:");
    let nested = scene.add(item, &["list"]);
    let first = scene.add(nested, &["item"]);
    scene.add_text(first, &["inline"], "a nested item with ");
    let link = scene.add(first, &["link"]);
    scene.add_text(link, &["inline"], "a link");
    let second = scene.add(nested, &["item"]);
    scene.add_text(second, &["inline"], "and one more");
}

/// A selection from the middle of a paragraph to the middle of the next, over semibold text,
/// inline code and italic text, and over the ends of the lines between.
fn text_selected(scene: &mut Scene) {
    const MARKED: &[&str] = &["inline", "marked"];
    let stage = stage(scene);
    let lines = scene.add(stage, &["lines", "selectable"]);

    let first = scene.add(lines, &["column"]);
    let start = scene.add_text(first, MARKED, "Select from the middle of ");
    let strong = scene.add(first, &["inline", "weight-semibold"]);
    scene.add_text(strong, MARKED, "one paragraph");
    scene.add_text(first, MARKED, " over ");
    let code = scene.add(first, &["code"]);
    scene.add_text(code, MARKED, "inline code");
    scene.add_text(first, MARKED, " to its end.");

    let second = scene.add(lines, &["column"]);
    scene.add_text(second, MARKED, "Then on into ");
    let emphasis = scene.add(second, &["inline", "italic"]);
    let end = scene.add_text(emphasis, MARKED, "the next one");
    scene.add_text(second, MARKED, ", where it stops.");

    scene.select_static_text(
        TextPlace {
            text: start,
            offset: 12,
        },
        TextPlace { text: end, offset: 8 },
    );
}
