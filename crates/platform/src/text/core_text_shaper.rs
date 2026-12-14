use std::ptr::{self, NonNull};

use morok_core::{
    CaretLine, CaretLines, CaretStop, FontId, FontMetrics, FontRequest, ItemRange, LineRuns, ShapedGlyph, ShapedLine,
    ShapedRun, ShapedText, TextExtent, TextRequest, TextRun, TextShaper, WidthConstraint,
};
use objc2_core_foundation::{
    CFArray, CFDictionary, CFIndex, CFRange, CFRetained, CFString, CFType, CGPoint, CGSize, Type,
};
use objc2_core_graphics::CGGlyph;
use objc2_core_text::{
    CTFont, CTFontOrientation, CTLine, CTLineTruncationType, CTRun, kCTFontAttributeName, kCTRunDelegateAttributeName,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::text::font_library::font_library;
use crate::text::measure_cache::{MeasureCache, MeasureKey};
use crate::text::typeset_text::{TypesetScratch, TypesetText};

/// A line as wide as the width it is cut to needs no ellipsis; widths come out of sums of floats.
const FIT_TOLERANCE: f32 = 0.01;

/// The text shaper of the kit: Core Text picks the fonts, shapes the glyphs, orders
/// bidirectional runs and breaks the lines. Measurements are remembered by string, runs and
/// width.
#[derive(Debug, Default)]
pub struct CoreTextShaper {
    measurements: MeasureCache,
    measure_key: MeasureKey,
    /// The fonts of the runs of a request, as the font library names them and as Core Text
    /// sets them.
    run_font_ids: Vec<FontId>,
    run_fonts: Vec<CFRetained<CTFont>>,
    run_glyphs: RunGlyphs,
    typeset_scratch: TypesetScratch,
}

/// Scratch space for the glyphs of a run Core Text set, their positions and the offsets of the
/// set text they come from.
#[derive(Debug, Default)]
struct RunGlyphs {
    glyphs: Vec<CGGlyph>,
    positions: Vec<CGPoint>,
    advances: Vec<CGSize>,
    string_indices: Vec<CFIndex>,
}

impl CoreTextShaper {
    /// A shaper that remembers no measurement yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// How many measurements the shaper remembers.
    pub fn cached_measurements(&self) -> usize {
        self.measurements.len()
    }

    /// Resolves the font of every run of the request.
    fn resolve_fonts(&mut self, runs: &[TextRun<'_>]) {
        self.run_font_ids.clear();
        self.run_fonts.clear();
        let mut library = font_library();
        for run in runs {
            let font = library.resolve(&run.font);
            self.run_font_ids.push(font);
            self.run_fonts.push(library.font(font).retain());
        }
    }
}

impl RunGlyphs {
    /// Appends the runs of a line Core Text set, left to right as they are drawn, the
    /// placeholders of the room at the edges of runs left out. A run of Core Text that holds
    /// glyphs of several runs of the request, set in one font, is split where its glyphs pass
    /// from one to the next. The ellipsis of a cut line comes from the first run, whose font
    /// it is set in.
    fn append_line(
        &mut self,
        typeset: &TypesetText<'_>,
        line: &CTLine,
        source_runs: LineRuns,
        shaped: &mut ShapedText,
    ) {
        let runs_start = shaped.runs.len();
        // SAFETY: the glyph runs of a line are an array of `CTRun`.
        let runs = unsafe { CFRetained::cast_unchecked::<CFArray<CTRun>>(line.glyph_runs()) };
        for run in runs.iter() {
            // SAFETY: the attributes of a run are string attributes, keyed by strings.
            let attributes = unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(run.attributes()) };
            // SAFETY: the key is a constant of Core Text.
            if attributes.contains_key(unsafe { kCTRunDelegateAttributeName }) {
                continue;
            }
            // SAFETY: the run is valid.
            let glyph_count = unsafe { run.glyph_count() } as usize;
            if glyph_count == 0 {
                continue;
            }
            self.glyphs.resize(glyph_count, 0);
            self.positions.resize(glyph_count, CGPoint { x: 0.0, y: 0.0 });
            self.advances.resize(
                glyph_count,
                CGSize {
                    width: 0.0,
                    height: 0.0,
                },
            );
            self.string_indices.resize(glyph_count, 0);
            let whole_run = CFRange { location: 0, length: 0 };
            // SAFETY: the buffers hold as many entries as the run has glyphs.
            unsafe {
                run.glyphs(whole_run, NonNull::from(&mut self.glyphs[0]));
                run.positions(whole_run, NonNull::from(&mut self.positions[0]));
                run.advances(whole_run, NonNull::from(&mut self.advances[0]));
                run.string_indices(whole_run, NonNull::from(&mut self.string_indices[0]));
            }
            let font = run_font(&attributes);
            let is_ellipsis = typeset.is_ellipsis(&attributes);
            let mut previous_source = None;
            let glyphs = self.glyphs.iter().zip(&self.positions).zip(&self.advances);
            for (((glyph, position), advance), string_index) in glyphs.zip(&self.string_indices) {
                let source = if is_ellipsis {
                    0
                } else {
                    typeset.source_at(*string_index)
                };
                if previous_source != Some(source) {
                    let glyphs_at = shaped.glyphs.len() as u32;
                    shaped.runs.push(ShapedRun {
                        font,
                        glyphs: ItemRange {
                            start: glyphs_at,
                            end: glyphs_at,
                        },
                        source,
                        advance: 0.0,
                    });
                    previous_source = Some(source);
                }
                shaped.glyphs.push(ShapedGlyph {
                    glyph: *glyph,
                    x: position.x as f32,
                    y: -position.y as f32,
                });
                let shaped_run = shaped.runs.last_mut().expect("a run was opened");
                shaped_run.glyphs.end += 1;
                shaped_run.advance += advance.width as f32;
            }
        }
        shaped.lines.push(ShapedLine {
            width: line_width(line),
            runs: ItemRange {
                start: runs_start as u32,
                end: shaped.runs.len() as u32,
            },
            source_runs,
        });
    }
}

impl TextShaper for CoreTextShaper {
    fn font_metrics(&mut self, font: &FontRequest<'_>) -> FontMetrics {
        let (_, font) = resolved(font);
        // SAFETY: the font is valid.
        let (ascent, descent, line_gap, underline_position, thickness, x_height) = unsafe {
            (
                font.ascent(),
                font.descent(),
                font.leading(),
                font.underline_position(),
                font.underline_thickness(),
                font.x_height(),
            )
        };
        FontMetrics {
            ascent: ascent as f32,
            descent: descent as f32,
            line_gap: line_gap as f32,
            underline_top: (-underline_position - thickness / 2.0) as f32,
            line_through_top: (-x_height / 2.0 - thickness / 2.0) as f32,
            decoration_thickness: thickness as f32,
            space_width: space_width(&font),
        }
    }

    fn measure(&mut self, request: &TextRequest<'_>, lines: &mut Vec<LineRuns>) -> TextExtent {
        lines.clear();
        if request.text.is_empty() {
            return TextExtent::default();
        }
        self.resolve_fonts(request.runs);
        self.measure_key.fill(request, self.run_font_ids.iter().copied());
        if let Some(extent) = self.measurements.get(&self.measure_key, request.text, lines) {
            return extent;
        }
        let typeset = TypesetText::new(request, &self.run_fonts, &mut self.typeset_scratch);
        let extent = if request.width == WidthConstraint::MinContent {
            typeset.unbreakable_extent(lines)
        } else {
            let mut extent = TextExtent::default();
            typeset.for_each_line(|line| {
                extent.width = extent.width.max(line_width(line));
                extent.line_count += 1;
                lines.push(typeset.runs_of_line(line));
            });
            extent
        };
        self.measurements.insert(&self.measure_key, request.text, extent, lines);
        extent
    }

    fn shape(&mut self, request: &TextRequest<'_>, ellipsis_width: Option<f32>, shaped: &mut ShapedText) {
        shaped.clear();
        if request.text.is_empty() {
            return;
        }
        self.resolve_fonts(request.runs);
        let typeset = TypesetText::new(request, &self.run_fonts, &mut self.typeset_scratch);
        let run_glyphs = &mut self.run_glyphs;
        typeset.for_each_line(|line| {
            let cut = ellipsis_width
                .filter(|width| line_width(line) > width + FIT_TOLERANCE)
                .and_then(|width| {
                    // SAFETY: the line and the ellipsis line are valid.
                    unsafe {
                        line.truncated_line(
                            f64::from(width),
                            CTLineTruncationType::End,
                            Some(&typeset.ellipsis_line()),
                        )
                    }
                });
            run_glyphs.append_line(
                &typeset,
                cut.as_deref().unwrap_or(line),
                typeset.runs_of_line(line),
                shaped,
            );
        });
    }

    fn shape_editable(&mut self, request: &TextRequest<'_>, shaped: &mut ShapedText, carets: &mut CaretLines) {
        shaped.clear();
        carets.clear();
        if request.text.is_empty() {
            return;
        }
        self.resolve_fonts(request.runs);
        let typeset = TypesetText::new(request, &self.run_fonts, &mut self.typeset_scratch);
        let run_glyphs = &mut self.run_glyphs;
        let mut line_start = 0;
        typeset.for_each_line(|line| {
            // SAFETY: the line is valid.
            let range = unsafe { line.string_range() };
            let utf16_length =
                typeset.request_offset(range.location + range.length) - typeset.request_offset(range.location);
            let line_end = byte_after_utf16(request.text, line_start, utf16_length);
            append_caret_line(line, &typeset, request.text, line_start..line_end, carets);
            run_glyphs.append_line(&typeset, line, typeset.runs_of_line(line), shaped);
            line_start = line_end;
        });
    }
}

/// Appends the stops of a line that holds the bytes `range` of the text: before every grapheme
/// cluster of the line that is no line break, and after the last of them, where Core Text
/// puts the caret.
fn append_caret_line(
    line: &CTLine,
    typeset: &TypesetText<'_>,
    text: &str,
    range: std::ops::Range<usize>,
    carets: &mut CaretLines,
) {
    let stops_start = carets.stops.len();
    let characters = text[range.clone()].trim_end_matches(['\n', '\r']);
    let line_text_start = utf16_length(&text[..range.start]);
    let mut utf16_offset = 0;
    let mut push_stop = |byte: usize, utf16_offset: usize| {
        let index = typeset.set_offset(line_text_start + utf16_offset);
        // SAFETY: the index lies inside the string of the line; no secondary offset is asked for.
        let x = unsafe { line.offset_for_string_index(index, ptr::null_mut()) };
        carets.stops.push(CaretStop {
            offset: byte as u32,
            x: x as f32,
        });
    };
    for (start, cluster) in characters.grapheme_indices(true) {
        push_stop(range.start + start, utf16_offset);
        utf16_offset += utf16_length(cluster);
    }
    push_stop(range.start + characters.len(), utf16_offset);
    carets.lines.push(CaretLine {
        text: ItemRange {
            start: range.start as u32,
            end: range.end as u32,
        },
        stops: ItemRange {
            start: stops_start as u32,
            end: carets.stops.len() as u32,
        },
    });
}

fn utf16_length(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// The byte of the text `utf16_count` UTF-16 code units after the byte `start`.
fn byte_after_utf16(text: &str, start: usize, utf16_count: usize) -> usize {
    let mut counted = 0;
    for (position, character) in text[start..].char_indices() {
        if counted >= utf16_count {
            return start + position;
        }
        counted += character.len_utf16();
    }
    text.len()
}

/// The font of a request and its name in the font library.
fn resolved(request: &FontRequest<'_>) -> (FontId, CFRetained<CTFont>) {
    let mut library = font_library();
    let font = library.resolve(request);
    (font, library.font(font).retain())
}

/// The advance of the glyph of a space in the font; zero for a font without one.
fn space_width(font: &CTFont) -> f32 {
    let mut space = u16::from(b' ');
    let mut glyph: CGGlyph = 0;
    // SAFETY: the font is valid, and both buffers hold the one character and glyph counted.
    let advance = unsafe {
        if !font.glyphs_for_characters(NonNull::from(&mut space), NonNull::from(&mut glyph), 1) {
            return 0.0;
        }
        font.advances_for_glyphs(
            CTFontOrientation::Horizontal,
            NonNull::from(&mut glyph),
            ptr::null_mut(),
            1,
        )
    };
    advance as f32
}

/// The font Core Text set a run in, by the attributes of the run: the font of the text, or the
/// fallback it picked for characters the font lacks.
fn run_font(attributes: &CFDictionary<CFString, CFType>) -> FontId {
    // SAFETY: the key is a constant of Core Text.
    let font = attributes
        .get(unsafe { kCTFontAttributeName })
        .and_then(|font| font.downcast::<CTFont>().ok())
        .expect("Core Text attaches a font to every run");
    font_library().name(&font)
}

/// The advance of a line without the white space it ends with.
fn line_width(line: &CTLine) -> f32 {
    // SAFETY: the line is valid; null pointers skip the metrics that are not asked for.
    let (advance, trailing_white_space) = unsafe {
        (
            line.typographic_bounds(ptr::null_mut(), ptr::null_mut(), ptr::null_mut()),
            line.trailing_whitespace_width(),
        )
    };
    (advance - trailing_white_space).max(0.0) as f32
}
