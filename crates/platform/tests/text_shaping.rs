use std::borrow::Cow;

use morok_core::{
    CaretLines, FontRequest, ItemRange, LineRuns, ShapedGlyph, ShapedText, TextExtent, TextRequest, TextRun,
    TextShaper, WidthConstraint,
};
use morok_platform::CoreTextShaper;
use morok_style::{FontStyle, FontVariantNumeric, FontWeight, OverflowWrap};

static SYSTEM: [Cow<'static, str>; 1] = [Cow::Borrowed("system-ui")];
static SYSTEM_MONOSPACE: [Cow<'static, str>; 1] = [Cow::Borrowed("ui-monospace")];
static MISSING_THEN_MENLO: [Cow<'static, str>; 2] = [Cow::Borrowed("No Such Family"), Cow::Borrowed("Menlo")];
static MISSING: [Cow<'static, str>; 1] = [Cow::Borrowed("No Such Family")];
static GENERIC_MONOSPACE: [Cow<'static, str>; 1] = [Cow::Borrowed("monospace")];

const PANGRAM: &str = "The quick brown fox jumps over the lazy dog and keeps on running";

fn font(families: &'static [Cow<'static, str>], size: f32) -> FontRequest<'static> {
    FontRequest {
        families,
        size,
        weight: FontWeight(400),
        style: FontStyle::Normal,
        numeric: FontVariantNumeric::Normal,
    }
}

fn system_font() -> FontRequest<'static> {
    font(&SYSTEM, 16.0)
}

/// A question about a text set in one font, with no room at its edges.
#[derive(Clone, Copy)]
struct PlainText<'a> {
    text: &'a str,
    runs: [TextRun<'a>; 1],
    overflow_wrap: OverflowWrap,
    width: WidthConstraint,
}

impl PlainText<'_> {
    fn request(&self) -> TextRequest<'_> {
        TextRequest {
            text: self.text,
            runs: &self.runs,
            overflow_wrap: self.overflow_wrap,
            width: self.width,
        }
    }

    fn spaced(mut self, letter_spacing: f32) -> Self {
        self.runs[0].letter_spacing = letter_spacing;
        self
    }
}

fn plain<'a>(text: &'a str, font: FontRequest<'a>, width: WidthConstraint) -> PlainText<'a> {
    PlainText {
        text,
        runs: [TextRun::covering(text, font, 0.0)],
        overflow_wrap: OverflowWrap::Normal,
        width,
    }
}

/// The same question about a text in the font of the system that may break anywhere.
fn breaking(text: &str, width: WidthConstraint) -> PlainText<'_> {
    PlainText {
        overflow_wrap: OverflowWrap::Anywhere,
        ..plain(text, system_font(), width)
    }
}

fn measure(shaper: &mut CoreTextShaper, request: &TextRequest<'_>) -> TextExtent {
    shaper.measure(request, &mut Vec::new())
}

/// The parts of a text that may break anywhere its lines hold at a width, after checking that
/// measuring it finds the same lines.
fn broken_lines<'a>(shaper: &mut CoreTextShaper, text: &'a str, width: f32) -> Vec<&'a str> {
    let question = breaking(text, WidthConstraint::Definite(width));
    let request = question.request();
    let mut typeset = ShapedText::default();
    let mut carets = CaretLines::default();
    shaper.shape_editable(&request, &mut typeset, &mut carets);
    let extent = measure(shaper, &request);
    assert_eq!(extent.line_count, typeset.lines.len(), "the measured lines of {text:?}");
    let widest = typeset.lines.iter().map(|line| line.width).fold(0.0, f32::max);
    assert_close(extent.width, widest, 0.01, "the measured width");
    carets
        .lines
        .iter()
        .map(|line| &text[line.text.start as usize..line.text.end as usize])
        .collect()
}

fn width_of(shaper: &mut CoreTextShaper, text: &str, font: FontRequest<'_>) -> f32 {
    measure(shaper, &plain(text, font, WidthConstraint::MaxContent).request()).width
}

fn shape(shaper: &mut CoreTextShaper, request: &TextRequest<'_>, ellipsis_width: Option<f32>) -> ShapedText {
    let mut typeset = ShapedText::default();
    shaper.shape(request, ellipsis_width, &mut typeset);
    typeset
}

/// The glyphs of a line, run after run.
fn line_glyphs(typeset: &ShapedText, line: usize) -> Vec<ShapedGlyph> {
    typeset
        .runs_of(&typeset.lines[line])
        .iter()
        .flat_map(|run| typeset.glyphs_of(run).iter().copied())
        .collect()
}

/// A paragraph of pieces, each a run in a font of its own.
struct Paragraph<'a> {
    text: String,
    runs: Vec<TextRun<'a>>,
}

impl<'a> Paragraph<'a> {
    fn new(pieces: &[(&str, FontRequest<'a>)]) -> Self {
        let mut text = String::new();
        let mut runs = Vec::new();
        for (piece, font) in pieces {
            let start = text.len() as u32;
            text.push_str(piece);
            runs.push(TextRun {
                text: ItemRange {
                    start,
                    end: text.len() as u32,
                },
                font: *font,
                letter_spacing: 0.0,
                space_before: 0.0,
                space_after: 0.0,
            });
        }
        Self { text, runs }
    }

    /// The paragraph with room before and after one of its runs.
    fn with_room(mut self, run: usize, space_before: f32, space_after: f32) -> Self {
        self.runs[run].space_before = space_before;
        self.runs[run].space_after = space_after;
        self
    }

    fn request(&self, width: WidthConstraint) -> TextRequest<'_> {
        TextRequest {
            text: &self.text,
            runs: &self.runs,
            overflow_wrap: OverflowWrap::Normal,
            width,
        }
    }
}

fn bold_font() -> FontRequest<'static> {
    FontRequest {
        weight: FontWeight(700),
        ..system_font()
    }
}

/// The runs of every line a measured text takes.
fn measured_lines(shaper: &mut CoreTextShaper, request: &TextRequest<'_>) -> Vec<LineRuns> {
    let mut lines = Vec::new();
    shaper.measure(request, &mut lines);
    lines
}

/// The runs of the request every shaped run of a line comes from, with the number of its glyphs.
fn sources(typeset: &ShapedText, line: usize) -> Vec<(u32, usize)> {
    typeset
        .runs_of(&typeset.lines[line])
        .iter()
        .map(|run| (run.source, typeset.glyphs_of(run).len()))
        .collect()
}

fn assert_close(actual: f32, expected: f32, tolerance: f32, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: {actual} is not within {tolerance} of {expected}"
    );
}

#[test]
fn a_text_on_one_line_is_as_wide_as_its_glyphs_advance() {
    let mut shaper = CoreTextShaper::new();

    let extent = measure(
        &mut shaper,
        &plain("Hello", system_font(), WidthConstraint::MaxContent).request(),
    );
    let typeset = shape(
        &mut shaper,
        &plain("Hello", system_font(), WidthConstraint::MaxContent).request(),
        None,
    );

    assert_eq!(extent.line_count, 1);
    assert!(extent.width > 20.0 && extent.width < 60.0, "{extent:?}");
    assert_eq!(typeset.lines.len(), 1);
    assert_close(typeset.lines[0].width, extent.width, 0.01, "the typeset line");
    let glyphs = line_glyphs(&typeset, 0);
    assert_eq!(glyphs.len(), 5);
    assert!(glyphs.windows(2).all(|pair| pair[0].x < pair[1].x), "{glyphs:?}");
    assert!(glyphs.iter().all(|glyph| glyph.y.abs() < f32::EPSILON));
}

#[test]
fn a_text_without_characters_takes_no_line() {
    let mut shaper = CoreTextShaper::new();

    let extent = measure(
        &mut shaper,
        &plain("", system_font(), WidthConstraint::MaxContent).request(),
    );
    let typeset = shape(
        &mut shaper,
        &plain("", system_font(), WidthConstraint::MaxContent).request(),
        None,
    );

    assert_eq!(extent, TextExtent::default());
    assert!(typeset.lines.is_empty());
}

#[test]
fn lines_wrap_at_the_width_and_measuring_agrees_with_shaping() {
    let mut shaper = CoreTextShaper::new();
    let one_line = width_of(&mut shaper, PANGRAM, system_font());
    let width = one_line / 3.0;

    let extent = measure(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::Definite(width)).request(),
    );
    let typeset = shape(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::Definite(width)).request(),
        None,
    );

    assert!(typeset.lines.len() >= 3, "{} lines", typeset.lines.len());
    assert_eq!(extent.line_count, typeset.lines.len());
    let widest = typeset.lines.iter().map(|line| line.width).fold(0.0, f32::max);
    assert_close(extent.width, widest, 0.01, "the measured width");
    assert!(typeset.lines.iter().all(|line| line.width <= width + 0.01));
    let glyph_count: usize = (0..typeset.lines.len())
        .map(|line| line_glyphs(&typeset, line).len())
        .sum();
    assert!(glyph_count >= PANGRAM.split(' ').map(str::len).sum());
}

#[test]
fn a_line_exactly_as_wide_as_the_constraint_fits() {
    let mut shaper = CoreTextShaper::new();
    let one_line = width_of(&mut shaper, PANGRAM, system_font());

    let extent = measure(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::Definite(one_line)).request(),
    );

    assert_eq!(extent.line_count, 1);
}

#[test]
fn a_word_wider_than_the_constraint_stays_whole() {
    let mut shaper = CoreTextShaper::new();
    let word = "Supercalifragilistic";
    let one_line = width_of(&mut shaper, word, system_font());

    let extent = measure(
        &mut shaper,
        &plain(word, system_font(), WidthConstraint::Definite(10.0)).request(),
    );

    assert_eq!(extent.line_count, 1);
    assert_close(extent.width, one_line, 0.01, "the overflowing word");
}

#[test]
fn a_word_that_may_break_anywhere_fills_every_line_it_takes() {
    let mut shaper = CoreTextShaper::new();
    let word = "Supercalifragilisticexpialidocious";
    let width = 60.0;

    let lines = broken_lines(&mut shaper, word, width);

    assert!(lines.len() >= 3, "{lines:?}");
    assert_eq!(lines.concat(), word);
    for pair in lines.windows(2) {
        let next_character = pair[1].chars().next().expect("a line holds characters");
        let with_next = format!("{}{next_character}", pair[0]);
        assert!(width_of(&mut shaper, pair[0], system_font()) <= width + 0.5, "{pair:?}");
        assert!(
            width_of(&mut shaper, &with_next, system_font()) > width - 0.5,
            "{pair:?}"
        );
    }
}

#[test]
fn an_ordinary_place_to_break_comes_before_a_break_inside_a_word() {
    let mut shaper = CoreTextShaper::new();
    let width = width_of(&mut shaper, "uninterrupted", system_font());

    assert_eq!(
        broken_lines(&mut shaper, "An uninterrupted line", width),
        ["An ", "uninterrupted ", "line"],
        "a word that fills a line of its own stays whole, and the space behind it stays with it"
    );
    assert_eq!(
        broken_lines(&mut shaper, "An uninterruptedly it is", width),
        ["An ", "uninterrupted", "ly it is"],
        "a wider word breaks on a line of its own, and what follows shares the line it ends on"
    );
}

#[test]
fn white_space_behind_a_full_line_starts_no_line() {
    let mut shaper = CoreTextShaper::new();
    let width = width_of(&mut shaper, "mmmm", system_font());

    assert_eq!(broken_lines(&mut shaper, "mmmm    mm", width), ["mmmm    ", "mm"]);
    assert_eq!(broken_lines(&mut shaper, "mmmmmmmm mm", width), ["mmmm", "mmmm ", "mm"]);
    assert_eq!(
        broken_lines(&mut shaper, "mmmmmm\n\nm", width),
        ["mmmm", "mm\n", "\n", "m"]
    );
}

#[test]
fn a_break_anywhere_never_splits_a_grapheme_cluster() {
    let mut shaper = CoreTextShaper::new();
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let accented = "e\u{301}";
    let flag = "\u{1F1EB}\u{1F1F7}";
    let thai_syllable_core_text_would_split = "\u{0E01}\u{0E33}";

    for cluster in [family, accented, flag, thai_syllable_core_text_would_split] {
        let text = cluster.repeat(6);
        let cluster_width = width_of(&mut shaper, cluster, system_font());
        for share in [0.1, 0.5, 1.0, 1.5, 2.5, 3.9] {
            let lines = broken_lines(&mut shaper, &text, cluster_width * share);
            assert_eq!(lines.concat(), text);
            assert!(
                lines.iter().all(|line| line.len() % cluster.len() == 0),
                "{cluster:?} at {share} of its width: {lines:?}"
            );
        }
    }
}

#[test]
fn a_line_takes_one_character_however_narrow_it_is() {
    let mut shaper = CoreTextShaper::new();

    for width in [0.0, 1.0] {
        assert_eq!(
            broken_lines(&mut shaper, "wide it", width),
            ["w", "i", "d", "e ", "i", "t"]
        );
    }
}

#[test]
fn a_text_that_may_break_anywhere_is_as_narrow_as_its_widest_character() {
    let mut shaper = CoreTextShaper::new();
    let widest = width_of(&mut shaper, "m", system_font());

    let extent = measure(
        &mut shaper,
        &breaking("lime it\n\nl", WidthConstraint::MinContent).request(),
    );

    assert_close(extent.width, widest, 0.5, "the widest character");
    assert_eq!(extent.line_count, 8, "six letters, an empty line and a letter");
}

#[test]
fn a_text_on_one_line_never_breaks_inside_a_word() {
    let mut shaper = CoreTextShaper::new();
    let word = "Supercalifragilistic";

    let extent = measure(&mut shaper, &breaking(word, WidthConstraint::MaxContent).request());

    assert_eq!(
        extent,
        measure(
            &mut shaper,
            &plain(word, system_font(), WidthConstraint::MaxContent).request()
        )
    );
}

#[test]
fn the_min_content_width_is_the_widest_stretch_without_a_break() {
    let mut shaper = CoreTextShaper::new();
    let long_word = width_of(&mut shaper, "wider", system_font());

    let latin = measure(
        &mut shaper,
        &plain("a wider bit", system_font(), WidthConstraint::MinContent).request(),
    );
    let ideographs_on_a_line = width_of(&mut shaper, "中文字", system_font());
    let ideographs = measure(
        &mut shaper,
        &plain("中文字", system_font(), WidthConstraint::MinContent).request(),
    );

    assert_close(latin.width, long_word, 0.01, "the widest word");
    assert_eq!(latin.line_count, 3);
    assert_eq!(ideographs.line_count, 3, "a line may break between ideographs");
    assert_close(ideographs.width, ideographs_on_a_line / 3.0, 0.5, "one ideograph");
}

#[test]
fn a_line_break_in_the_text_always_ends_a_line() {
    let mut shaper = CoreTextShaper::new();

    let typeset = shape(
        &mut shaper,
        &plain("one\ntwo\n\nfour", system_font(), WidthConstraint::MaxContent).request(),
        None,
    );

    let glyphs_per_line: Vec<usize> = (0..typeset.lines.len())
        .map(|line| {
            line_glyphs(&typeset, line)
                .iter()
                .filter(|glyph| glyph.x >= 0.0)
                .count()
        })
        .collect();
    assert_eq!(typeset.lines.len(), 4, "{glyphs_per_line:?}");
    assert!(typeset.lines[2].width < 0.01, "an empty line has no width");
    assert!(typeset.lines[3].width > 0.0);
}

#[test]
fn the_width_of_a_line_leaves_out_the_white_space_it_ends_with() {
    let mut shaper = CoreTextShaper::new();

    let bare = width_of(&mut shaper, "word", system_font());
    let trailing = width_of(&mut shaper, "word   ", system_font());

    assert_close(trailing, bare, 0.01, "the line with trailing spaces");
}

#[test]
fn a_line_wider_than_the_ellipsis_width_is_cut_and_ends_with_an_ellipsis() {
    let mut shaper = CoreTextShaper::new();
    let whole = shape(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::MaxContent).request(),
        None,
    );
    let ellipsis = shape(
        &mut shaper,
        &plain("\u{2026}", system_font(), WidthConstraint::MaxContent).request(),
        None,
    );
    let ellipsis_glyph = line_glyphs(&ellipsis, 0)[0].glyph;

    let cut = shape(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::MaxContent).request(),
        Some(120.0),
    );

    assert_eq!(cut.lines.len(), 1);
    assert!(cut.lines[0].width <= 120.01, "{}", cut.lines[0].width);
    assert!(cut.lines[0].width > 90.0, "{}", cut.lines[0].width);
    let glyphs = line_glyphs(&cut, 0);
    assert!(glyphs.len() < line_glyphs(&whole, 0).len());
    assert_eq!(glyphs.last().map(|glyph| glyph.glyph), Some(ellipsis_glyph));
}

#[test]
fn the_ellipsis_of_a_cut_line_comes_from_the_first_run() {
    let mut shaper = CoreTextShaper::new();
    let paragraph = Paragraph::new(&[("Plain ", system_font()), ("bold words that go on and on", bold_font())])
        .with_room(0, 8.0, 0.0);

    let cut = shape(
        &mut shaper,
        &paragraph.request(WidthConstraint::MaxContent),
        Some(120.0),
    );

    let runs = cut.runs_of(&cut.lines[0]);
    let first = runs.first().expect("the cut line keeps glyphs");
    let ellipsis = runs.last().expect("the cut line ends with an ellipsis");
    assert_eq!(cut.glyphs_of(ellipsis).len(), 1, "{runs:?}");
    assert_eq!((ellipsis.source, ellipsis.font), (0, first.font), "{runs:?}");
}

#[test]
fn a_line_that_fits_the_ellipsis_width_is_left_whole() {
    let mut shaper = CoreTextShaper::new();
    let whole = shape(
        &mut shaper,
        &plain("Short", system_font(), WidthConstraint::MaxContent).request(),
        None,
    );

    let kept = shape(
        &mut shaper,
        &plain("Short", system_font(), WidthConstraint::MaxContent).request(),
        Some(whole.lines[0].width),
    );

    assert_eq!(kept, whole);
}

#[test]
fn right_to_left_text_is_set_in_the_order_it_is_read() {
    let mut shaper = CoreTextShaper::new();
    let glyph_of = |shaper: &mut CoreTextShaper, letter: &str| {
        let alone = shape(
            shaper,
            &plain(letter, system_font(), WidthConstraint::MaxContent).request(),
            None,
        );
        line_glyphs(&alone, 0)[0].glyph
    };
    let alef = glyph_of(&mut shaper, "א");
    let gimel = glyph_of(&mut shaper, "ג");
    let latin_c = glyph_of(&mut shaper, "c");

    let mixed = shape(
        &mut shaper,
        &plain("abc אבג", system_font(), WidthConstraint::MaxContent).request(),
        None,
    );

    let glyphs = line_glyphs(&mixed, 0);
    let position = |glyph: u16| {
        glyphs
            .iter()
            .find(|candidate| candidate.glyph == glyph)
            .unwrap_or_else(|| panic!("the line holds the glyph {glyph}: {glyphs:?}"))
            .x
    };
    assert!(position(latin_c) < position(gimel), "the Latin word comes first");
    assert!(
        position(gimel) < position(alef),
        "the first Hebrew letter is the rightmost: {glyphs:?}"
    );
}

#[test]
fn characters_the_font_lacks_are_set_in_a_fallback_font() {
    let mut shaper = CoreTextShaper::new();

    let mixed = shape(
        &mut shaper,
        &plain("A中", system_font(), WidthConstraint::MaxContent).request(),
        None,
    );

    let runs = mixed.runs_of(&mixed.lines[0]);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_ne!(runs[0].font, runs[1].font);
    assert!(runs.iter().all(|run| !mixed.glyphs_of(run).is_empty()));
}

#[test]
fn letter_spacing_follows_every_character() {
    let mut shaper = CoreTextShaper::new();
    let unspaced = width_of(&mut shaper, "abcd", system_font());

    let spaced = measure(
        &mut shaper,
        &plain("abcd", system_font(), WidthConstraint::MaxContent)
            .spaced(2.0)
            .request(),
    )
    .width;

    assert_close(spaced, unspaced + 8.0, 0.5, "four characters spaced by two pixels");
}

#[test]
fn tabular_numbers_give_every_digit_one_advance() {
    let mut shaper = CoreTextShaper::new();
    let tabular = FontRequest {
        numeric: FontVariantNumeric::TabularNums,
        ..system_font()
    };

    let ones = width_of(&mut shaper, "1111", tabular);
    let zeros = width_of(&mut shaper, "0000", tabular);
    let proportional_ones = width_of(&mut shaper, "1111", system_font());

    assert_close(ones, zeros, 0.01, "four ones against four zeros");
    assert!(proportional_ones < ones, "{proportional_ones} against {ones}");
}

#[test]
fn a_heavier_weight_and_a_larger_size_set_wider_text() {
    let mut shaper = CoreTextShaper::new();
    let regular = width_of(&mut shaper, "Weight", system_font());

    let bold = width_of(
        &mut shaper,
        "Weight",
        FontRequest {
            weight: FontWeight(700),
            ..system_font()
        },
    );
    let doubled = width_of(&mut shaper, "Weight", font(&SYSTEM, 32.0));

    assert!(bold > regular, "{bold} against {regular}");
    assert_close(doubled, regular * 2.0, regular * 0.1, "the text at twice the size");
}

#[test]
fn an_italic_style_is_set_in_the_italic_face() {
    let mut shaper = CoreTextShaper::new();
    let italic = FontRequest {
        style: FontStyle::Italic,
        ..system_font()
    };

    let upright = shape(
        &mut shaper,
        &plain("a", system_font(), WidthConstraint::MaxContent).request(),
        None,
    );
    let slanted = shape(
        &mut shaper,
        &plain("a", italic, WidthConstraint::MaxContent).request(),
        None,
    );

    assert_ne!(upright.runs[0].font, slanted.runs[0].font);
}

#[test]
fn the_first_family_the_system_has_is_the_font() {
    let mut shaper = CoreTextShaper::new();
    let narrow_and_wide = |shaper: &mut CoreTextShaper, families: &'static [Cow<'static, str>]| {
        (
            width_of(shaper, "iiii", font(families, 16.0)),
            width_of(shaper, "mmmm", font(families, 16.0)),
        )
    };

    let (menlo_narrow, menlo_wide) = narrow_and_wide(&mut shaper, &MISSING_THEN_MENLO);
    let (generic_narrow, generic_wide) = narrow_and_wide(&mut shaper, &GENERIC_MONOSPACE);
    let (system_monospace_narrow, system_monospace_wide) = narrow_and_wide(&mut shaper, &SYSTEM_MONOSPACE);
    let (system_narrow, system_wide) = narrow_and_wide(&mut shaper, &SYSTEM);
    let (missing_narrow, missing_wide) = narrow_and_wide(&mut shaper, &MISSING);

    assert_close(menlo_narrow, menlo_wide, 0.01, "Menlo after a family the system lacks");
    assert_close(generic_narrow, generic_wide, 0.01, "the generic monospace family");
    assert_close(
        system_monospace_narrow,
        system_monospace_wide,
        0.01,
        "the monospace system font",
    );
    assert!(system_narrow < system_wide);
    assert_close(
        missing_narrow,
        system_narrow,
        0.001,
        "the system font in place of a missing family",
    );
    assert_close(
        missing_wide,
        system_wide,
        0.001,
        "the system font in place of a missing family",
    );
}

/// The shaper reports what the font says; rounding to the pixels of a surface is the work of
/// line layout, which knows the scale of the surface.
#[test]
fn font_metrics_are_those_of_the_font_and_grow_with_the_size() {
    let mut shaper = CoreTextShaper::new();

    let metrics = shaper.font_metrics(&system_font());
    let doubled = shaper.font_metrics(&font(&SYSTEM, 32.0));

    assert!(metrics.ascent >= 12.0 && metrics.ascent <= 18.0, "{metrics:?}");
    assert!(metrics.descent >= 2.0 && metrics.descent <= 6.0, "{metrics:?}");
    assert!(
        metrics.underline_top > 0.0 && metrics.underline_top < metrics.descent + 2.0,
        "{metrics:?}"
    );
    assert!(
        metrics.line_through_top < 0.0 && -metrics.line_through_top < metrics.ascent,
        "{metrics:?}"
    );
    assert!(metrics.decoration_thickness > 0.0);
    assert!(metrics.space_width >= 3.0 && metrics.space_width <= 6.0, "{metrics:?}");
    assert!(doubled.space_width > metrics.space_width, "{doubled:?}");
    assert_close(
        doubled.ascent,
        metrics.ascent * 2.0,
        0.01,
        "the ascent at twice the size",
    );
    assert_close(
        doubled.descent,
        metrics.descent * 2.0,
        0.01,
        "the descent at twice the size",
    );
}

#[test]
fn a_measurement_is_remembered_by_string_style_and_width() {
    let mut shaper = CoreTextShaper::new();
    let first = measure(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::Definite(200.0)).request(),
    );
    assert_eq!(shaper.cached_measurements(), 1);

    let again = measure(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::Definite(200.0)).request(),
    );
    assert_eq!(shaper.cached_measurements(), 1);
    assert_eq!(again, first);

    measure(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::Definite(150.0)).request(),
    );
    measure(
        &mut shaper,
        &plain(PANGRAM, font(&SYSTEM, 20.0), WidthConstraint::Definite(200.0)).request(),
    );
    measure(
        &mut shaper,
        &plain("Another text", system_font(), WidthConstraint::Definite(200.0)).request(),
    );
    measure(
        &mut shaper,
        &plain(PANGRAM, system_font(), WidthConstraint::Definite(200.0))
            .spaced(1.0)
            .request(),
    );
    assert_eq!(shaper.cached_measurements(), 5);

    measure(
        &mut shaper,
        &breaking(PANGRAM, WidthConstraint::Definite(200.0)).request(),
    );
    assert_eq!(shaper.cached_measurements(), 6);
}

#[test]
fn two_fonts_in_one_paragraph_break_as_one() {
    let mut shaper = CoreTextShaper::new();
    let pieces = [
        ("The quick brown fox ", system_font()),
        ("jumps over the lazy dog", bold_font()),
        (" and runs", system_font()),
    ];
    let paragraph = Paragraph::new(&pieces);
    let first_line = Paragraph::new(&[pieces[0], ("jumps over", bold_font())]);
    let first_line_width = measure(&mut shaper, &first_line.request(WidthConstraint::MaxContent)).width;
    let width = WidthConstraint::Definite(first_line_width + 1.0);

    let extent = measure(&mut shaper, &paragraph.request(width));
    let lines = measured_lines(&mut shaper, &paragraph.request(width));
    let typeset = shape(&mut shaper, &paragraph.request(width), None);

    assert_eq!(extent.line_count, 2, "{lines:?}");
    assert_eq!(
        lines,
        [LineRuns { first: 0, last: 1 }, LineRuns { first: 1, last: 2 }],
        "the line ends inside the bold run, not where it starts"
    );
    assert_close(typeset.lines[0].width, first_line_width, 0.5, "the first line");
    assert_eq!(
        sources(&typeset, 0),
        [(0, "The quick brown fox ".len()), (1, "jumps over ".len())]
    );
    assert_eq!(
        sources(&typeset, 1),
        [(1, "the lazy dog".len()), (2, " and runs".len())]
    );
}

#[test]
fn a_bold_run_is_wider_than_the_same_text_regular() {
    let mut shaper = CoreTextShaper::new();
    let regular = Paragraph::new(&[("Weight ", system_font()), ("Weight", system_font())]);
    let bold = Paragraph::new(&[("Weight ", system_font()), ("Weight", bold_font())]);

    let regular_width = measure(&mut shaper, &regular.request(WidthConstraint::MaxContent)).width;
    let bold_width = measure(&mut shaper, &bold.request(WidthConstraint::MaxContent)).width;
    let typeset = shape(&mut shaper, &bold.request(WidthConstraint::MaxContent), None);

    assert!(bold_width > regular_width, "{bold_width} against {regular_width}");
    let runs = typeset.runs_of(&typeset.lines[0]);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_ne!(runs[0].font, runs[1].font);
}

#[test]
fn every_shaped_run_names_its_source() {
    let mut shaper = CoreTextShaper::new();
    let paragraph = Paragraph::new(&[
        ("ab", system_font()),
        ("cd", system_font()),
        ("中", system_font()),
        ("ef", bold_font()),
    ]);

    let typeset = shape(&mut shaper, &paragraph.request(WidthConstraint::MaxContent), None);

    assert_eq!(
        sources(&typeset, 0),
        [(0, 2), (1, 2), (2, 1), (3, 2)],
        "runs in one font part where their glyphs pass from one to the next"
    );
}

#[test]
fn the_room_at_the_edges_of_a_run_widens_its_line_and_moves_the_glyphs_after_it() {
    let mut shaper = CoreTextShaper::new();
    let pieces = [
        ("one ", system_font()),
        ("two", system_font()),
        (" three", system_font()),
    ];
    let bare = Paragraph::new(&pieces);
    let roomy = Paragraph::new(&pieces).with_room(1, 20.0, 30.0);

    let bare_width = measure(&mut shaper, &bare.request(WidthConstraint::MaxContent)).width;
    let roomy_width = measure(&mut shaper, &roomy.request(WidthConstraint::MaxContent)).width;
    let bare_glyphs = line_glyphs(&shape(&mut shaper, &bare.request(WidthConstraint::MaxContent), None), 0);
    let roomy_glyphs = line_glyphs(
        &shape(&mut shaper, &roomy.request(WidthConstraint::MaxContent), None),
        0,
    );

    assert_close(roomy_width, bare_width + 50.0, 0.01, "the line with room around a run");
    assert_eq!(roomy_glyphs.len(), bare_glyphs.len(), "the room takes no glyph");
    let moved = |glyph: usize| roomy_glyphs[glyph].x - bare_glyphs[glyph].x;
    assert_close(moved(3), 0.0, 0.01, "the space before the run");
    assert_close(moved(4), 20.0, 0.01, "the first character of the run");
    assert_close(moved(6), 20.0, 0.01, "the last character of the run");
    assert_close(moved(7), 50.0, 0.01, "the character after the run");
}

#[test]
fn the_space_before_a_run_counts_in_breaking_and_stays_with_its_first_character() {
    let mut shaper = CoreTextShaper::new();
    let pieces = [("one ", system_font()), ("two", system_font())];
    let one_line = measure(
        &mut shaper,
        &Paragraph::new(&pieces).request(WidthConstraint::MaxContent),
    )
    .width;
    let first_word = width_of(&mut shaper, "one", system_font());
    let width = WidthConstraint::Definite(one_line + 10.0);
    let roomy = Paragraph::new(&pieces).with_room(1, 20.0, 0.0);

    let lines = measured_lines(&mut shaper, &roomy.request(width));
    let typeset = shape(&mut shaper, &roomy.request(width), None);

    assert_eq!(
        lines,
        [LineRuns { first: 0, last: 0 }, LineRuns { first: 1, last: 1 }],
        "the room before the run does not fit behind the first word"
    );
    assert_close(typeset.lines[0].width, first_word, 0.01, "the line the room left");
    assert_close(
        line_glyphs(&typeset, 1)[0].x,
        20.0,
        0.01,
        "the first character of the run",
    );
}

#[test]
fn the_space_after_a_run_counts_in_breaking_and_stays_with_its_last_character() {
    let mut shaper = CoreTextShaper::new();
    let pieces = [("one", system_font()), (" two", system_font())];
    let one_line = measure(
        &mut shaper,
        &Paragraph::new(&pieces).request(WidthConstraint::MaxContent),
    )
    .width;
    let first_word = width_of(&mut shaper, "one", system_font());
    let width = WidthConstraint::Definite(one_line + 10.0);
    let roomy = Paragraph::new(&pieces).with_room(0, 0.0, 30.0);

    let lines = measured_lines(&mut shaper, &roomy.request(width));
    let typeset = shape(&mut shaper, &roomy.request(width), None);

    assert_eq!(
        lines,
        [LineRuns { first: 0, last: 1 }, LineRuns { first: 1, last: 1 }],
        "the space behind the room ends the first line"
    );
    assert_close(
        typeset.lines[0].width,
        first_word + 30.0,
        0.01,
        "the line that keeps the room",
    );
    assert_close(line_glyphs(&typeset, 1)[0].x, 0.0, 0.01, "the second word");
}

#[test]
fn the_room_at_the_edges_of_a_run_widens_the_stretch_no_line_break_may_split() {
    let mut shaper = CoreTextShaper::new();
    let word = width_of(&mut shaper, "wide", system_font());
    let roomy = Paragraph::new(&[("wide", system_font()), (" i", system_font())]).with_room(0, 15.0, 25.0);

    let extent = measure(&mut shaper, &roomy.request(WidthConstraint::MinContent));
    let lines = measured_lines(&mut shaper, &roomy.request(WidthConstraint::MinContent));

    assert_close(extent.width, word + 40.0, 0.01, "the word with its room");
    assert_eq!(lines, [LineRuns { first: 0, last: 1 }, LineRuns { first: 1, last: 1 }]);
}

#[test]
fn measuring_runs_agrees_with_shaping_them() {
    let mut shaper = CoreTextShaper::new();
    let paragraph = Paragraph::new(&[
        ("The quick ", system_font()),
        ("brown fox", bold_font()),
        (" jumps over ", font(&SYSTEM_MONOSPACE, 13.0)),
        ("the lazy dog", system_font()),
    ])
    .with_room(1, 6.0, 6.0)
    .with_room(2, 4.0, 4.0);
    let one_line = measure(&mut shaper, &paragraph.request(WidthConstraint::MaxContent)).width;

    for share in [0.25, 0.4, 0.6, 1.0] {
        let width = WidthConstraint::Definite(one_line * share);
        let extent = measure(&mut shaper, &paragraph.request(width));
        let lines = measured_lines(&mut shaper, &paragraph.request(width));
        let typeset = shape(&mut shaper, &paragraph.request(width), None);

        assert_eq!(extent.line_count, typeset.lines.len(), "at {share} of one line");
        assert_eq!(lines.len(), typeset.lines.len(), "at {share} of one line");
        let widest = typeset.lines.iter().map(|line| line.width).fold(0.0, f32::max);
        assert_close(extent.width, widest, 0.01, "the measured width");
        for (line, runs) in lines.iter().enumerate() {
            assert_eq!(typeset.lines[line].source_runs, *runs, "line {line} at {share}");
            let shaped_sources = sources(&typeset, line);
            assert_eq!(runs.first, shaped_sources[0].0, "line {line} at {share}: {lines:?}");
            assert!(
                shaped_sources
                    .iter()
                    .all(|(source, _)| (runs.first..=runs.last).contains(source)),
                "line {line} at {share}: {lines:?} against {shaped_sources:?}"
            );
        }
    }
}

#[test]
fn a_line_cut_to_an_ellipsis_keeps_the_runs_it_held() {
    let mut shaper = CoreTextShaper::new();
    let paragraph = Paragraph::new(&[
        ("The quick brown fox ", system_font()),
        ("jumps over the lazy dog", bold_font()),
    ]);
    let inside_the_first_run = width_of(&mut shaper, "The quick", system_font());

    let typeset = shape(
        &mut shaper,
        &paragraph.request(WidthConstraint::MaxContent),
        Some(inside_the_first_run),
    );

    assert_eq!(typeset.lines.len(), 1);
    assert!(
        sources(&typeset, 0).iter().all(|(source, _)| *source == 0),
        "the cut line shows the first run alone: {:?}",
        sources(&typeset, 0)
    );
    assert_eq!(typeset.lines[0].source_runs, LineRuns { first: 0, last: 1 });
}

#[test]
fn shaping_leaves_the_measurements_as_they_were() {
    let mut shaper = CoreTextShaper::new();
    let paragraph = Paragraph::new(&[("The quick ", system_font()), ("brown fox", bold_font())]);

    shape(&mut shaper, &paragraph.request(WidthConstraint::Definite(60.0)), None);
    let mut typeset = ShapedText::default();
    let mut carets = CaretLines::default();
    shaper.shape_editable(
        &paragraph.request(WidthConstraint::Definite(60.0)),
        &mut typeset,
        &mut carets,
    );

    assert_eq!(shaper.cached_measurements(), 0);
}

#[test]
fn the_cache_tells_two_run_lists_apart() {
    let mut shaper = CoreTextShaper::new();
    let whole = plain("Weight Weight", system_font(), WidthConstraint::MaxContent);
    let regular = Paragraph::new(&[("Weight ", system_font()), ("Weight", system_font())]);
    let bold = Paragraph::new(&[("Weight ", system_font()), ("Weight", bold_font())]);
    let roomy = Paragraph::new(&[("Weight ", system_font()), ("Weight", system_font())]).with_room(1, 5.0, 0.0);

    let whole_width = measure(&mut shaper, &whole.request()).width;
    let regular_width = measure(&mut shaper, &regular.request(WidthConstraint::MaxContent)).width;
    let bold_extent = measure(&mut shaper, &bold.request(WidthConstraint::MaxContent));
    let roomy_width = measure(&mut shaper, &roomy.request(WidthConstraint::MaxContent)).width;
    assert_eq!(shaper.cached_measurements(), 4);
    assert_close(regular_width, whole_width, 0.01, "one run against two in one font");
    assert!(bold_extent.width > regular_width);
    assert_close(roomy_width, regular_width + 5.0, 0.01, "the run with room before it");

    let mut lines = vec![LineRuns { first: 7, last: 7 }; 3];
    let again = shaper.measure(&bold.request(WidthConstraint::MaxContent), &mut lines);
    assert_eq!(shaper.cached_measurements(), 4);
    assert_eq!(again, bold_extent);
    assert_eq!(
        lines,
        [LineRuns { first: 0, last: 1 }],
        "a remembered answer keeps its lines"
    );
}
