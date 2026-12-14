#![allow(dead_code)]

use std::cell::Cell;
use std::ops::Range;
use std::time::Duration;

use morok_core::{
    AccessibilityAction, CaretLine, CaretLines, CaretStop, DisplayItem, DragEvent, DragEventKind, DragOutcome,
    DragStart, ElementId, ElementTree, FontId, FontMetrics, FontRequest, FrameOutcome, FrameStage, ImageId,
    ImageStatus, ImageStatuses, InputHandler, ItemRange, Key, KeyEvent, KeyPhase, LineRuns, Modifiers, Payload, Point,
    PointerButton, PointerEvent, PointerEventKind, PointerInput, PointerInputKind, Propagation, Rect, Role,
    ShapedGlyph, ShapedLine, ShapedRun, ShapedText, ShortcutId, Size, StageObserver, TextExtent, TextRequest, TextRun,
    TextShaper, TreeFrame, Unobserved, VideoId, VideoStatus, VideoStatuses, WidthConstraint,
};
use morok_css::{CompiledTokens, SourceFile, TokenId, compile_stylesheets, compile_tokens};
use morok_style::{Class, Color, FontStyle, FontVariantNumeric, FontWeight, OverflowWrap, StyleSheet, Theme};

pub(crate) const BASE_TOKENS_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../design/system/tokens.css");
pub(crate) const VIEWPORT: Size = Size {
    width: 800.0,
    height: 600.0,
};

/// The advance of a character of the monospace test font, per CSS pixel of font size.
pub(crate) const ADVANCE_PER_FONT_SIZE: f32 = 0.625;
pub(crate) const ASCENT_PER_FONT_SIZE: f32 = 0.9375;
pub(crate) const DESCENT_PER_FONT_SIZE: f32 = 0.3125;
pub(crate) const UNDERLINE_TOP_PER_FONT_SIZE: f32 = 0.125;
pub(crate) const LINE_THROUGH_TOP_PER_FONT_SIZE: f32 = -0.375;
pub(crate) const DECORATION_THICKNESS_PER_FONT_SIZE: f32 = 0.0625;
/// At the initial font size of 16 pixels a character is 10 pixels wide and a line 20 high.
pub(crate) const CHARACTER_WIDTH: f32 = 10.0;
pub(crate) const LINE_HEIGHT: f32 = 20.0;
pub(crate) const ELLIPSIS: char = '\u{2026}';

/// What a shaper was asked about a font.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RequestedFont {
    pub(crate) families: Vec<String>,
    pub(crate) size: f32,
    pub(crate) weight: FontWeight,
    pub(crate) style: FontStyle,
    pub(crate) numeric: FontVariantNumeric,
}

/// A character as the monospace shaper sets it: the run it comes from, the room before it at
/// the start of its run, and the room it takes on its line, that room included.
#[derive(Clone, Copy, Debug)]
struct SetCharacter {
    source: u32,
    character: char,
    space_before: f32,
    /// The advance of the glyph alone.
    glyph_advance: f32,
    advance: f32,
}

/// Sets text as a monospace font would: every character of a run as wide as the next, by the
/// font size and the letter spacing of its run, the room at the edges of a run counted in the
/// width of its first and last character; a line break between words where a line is full and
/// at every line break of the text, and inside a word wider than its line when the text may
/// break anywhere. The glyph of a character is its code, and a caret stands before a character
/// where its glyph begins, past the room before it. It remembers what it was asked.
#[derive(Debug, Default)]
pub(crate) struct MonospaceShaper {
    pub(crate) measured_texts: Vec<String>,
    pub(crate) shaped_texts: Vec<String>,
    pub(crate) last_font: Option<RequestedFont>,
}

impl MonospaceShaper {
    /// The number of the run that holds the byte; the end of the text is held by the last run.
    fn run_at(request: &TextRequest<'_>, byte: usize) -> usize {
        request
            .runs
            .iter()
            .position(|run| run.text.as_range().contains(&byte))
            .unwrap_or(request.runs.len() - 1)
    }

    /// The advance of a character of its own run, without the room at the edges of the run.
    fn glyph_advance(run: &TextRun<'_>) -> f32 {
        run.font.size * ADVANCE_PER_FONT_SIZE + run.letter_spacing
    }

    /// The character at the byte `start` as it is set on a line.
    fn set_character(request: &TextRequest<'_>, start: usize, character: char) -> SetCharacter {
        let source = Self::run_at(request, start);
        let run = &request.runs[source];
        let space_before = if start == run.text.start as usize {
            run.space_before
        } else {
            0.0
        };
        let space_after = if start + character.len_utf8() == run.text.end as usize {
            run.space_after
        } else {
            0.0
        };
        let glyph_advance = Self::glyph_advance(run);
        SetCharacter {
            source: source as u32,
            character,
            space_before,
            glyph_advance,
            advance: space_before + glyph_advance + space_after,
        }
    }

    /// The characters of the bytes `range` as they are set on a line.
    fn characters(request: &TextRequest<'_>, range: Range<usize>) -> Vec<SetCharacter> {
        request.text[range.clone()]
            .char_indices()
            .map(|(offset, character)| Self::set_character(request, range.start + offset, character))
            .collect()
    }

    fn width(request: &TextRequest<'_>, range: Range<usize>) -> f32 {
        Self::characters(request, range)
            .iter()
            .map(|character| character.advance)
            .sum()
    }

    /// The bytes `range` without the white space they end with.
    fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
        range.start..range.start + text[range].trim_end().len()
    }

    fn fits(request: &TextRequest<'_>, range: Range<usize>) -> bool {
        match request.width {
            WidthConstraint::MaxContent => true,
            WidthConstraint::MinContent => false,
            WidthConstraint::Definite(width) => Self::width(request, Self::trimmed(request.text, range)) <= width,
        }
    }

    /// Ends lines inside the word from `line_start` to `word_end` while it does not fit, each
    /// behind the last character that does and at least one character long, when the text may
    /// break anywhere.
    fn break_word(request: &TextRequest<'_>, line_start: &mut usize, word_end: usize, lines: &mut Vec<Range<usize>>) {
        if request.overflow_wrap == OverflowWrap::Normal || request.width == WidthConstraint::MaxContent {
            return;
        }
        let text = request.text;
        while !Self::fits(request, *line_start..word_end) && text[*line_start..word_end].chars().nth(1).is_some() {
            let mut characters = text[*line_start..word_end]
                .char_indices()
                .map(|(offset, character)| *line_start + offset + character.len_utf8());
            let mut end = characters.next().expect("the word holds two characters");
            for next_end in characters {
                if !Self::fits(request, *line_start..next_end) {
                    break;
                }
                end = next_end;
            }
            lines.push(*line_start..end);
            *line_start = end;
        }
    }

    /// The lines of the text as ranges of its bytes, white space at the end of a wrapped line
    /// left out.
    fn lines(request: &TextRequest<'_>) -> Vec<Range<usize>> {
        let text = request.text;
        let mut lines = Vec::new();
        if text.is_empty() {
            return lines;
        }
        let mut paragraph_start = 0;
        for paragraph in text.split('\n') {
            let paragraph_end = paragraph_start + paragraph.len();
            let mut line_start = paragraph_start;
            let mut word_start = paragraph_start;
            for (position, word) in paragraph.split(' ').enumerate() {
                let word_end = word_start + word.len();
                let line_before_word = Self::trimmed(text, line_start..word_start);
                if position > 0 && !line_before_word.is_empty() && !Self::fits(request, line_start..word_end) {
                    lines.push(line_before_word);
                    line_start = word_start;
                }
                if line_start == word_start {
                    Self::break_word(request, &mut line_start, word_end, &mut lines);
                }
                word_start = word_end + 1;
            }
            lines.push(line_start..paragraph_end);
            paragraph_start = paragraph_end + 1;
        }
        lines
    }

    /// The lines of an edited text as ranges of its bytes: a line ends behind a line break,
    /// and under a definite width before the word that no longer fits. The spaces a wrapped
    /// line ends with stay on it, and a text that ends with a line break has no line after it.
    fn editable_lines(request: &TextRequest<'_>) -> Vec<Range<usize>> {
        let text = request.text;
        let mut lines = Vec::new();
        let mut paragraph_start = 0;
        for paragraph in text.split_inclusive('\n') {
            let mut line_start = paragraph_start;
            let mut word_start = paragraph_start;
            for word in paragraph.split_inclusive(' ') {
                let word_end = word_start + word.len();
                if word_start > line_start && !Self::fits(request, line_start..word_end) {
                    lines.push(line_start..word_start);
                    line_start = word_start;
                }
                word_start = word_end;
                let visible = Self::trimmed(text, line_start..word_start);
                Self::break_word(request, &mut line_start, visible.end, &mut lines);
            }
            lines.push(line_start..paragraph_start + paragraph.len());
            paragraph_start += paragraph.len();
        }
        lines
    }

    /// The runs every line holds: from the run of its first character to the run of the last
    /// byte before the next line, its trailing white space and line break among them.
    fn line_runs(request: &TextRequest<'_>, lines: &[Range<usize>], line_runs: &mut Vec<LineRuns>) {
        line_runs.clear();
        let next_starts = lines.iter().skip(1).map(|line| line.start).chain([request.text.len()]);
        line_runs.extend(lines.iter().zip(next_starts).map(|(line, next_start)| LineRuns {
            first: Self::run_at(request, line.start) as u32,
            last: Self::run_at(request, next_start.max(line.start + 1) - 1) as u32,
        }));
    }

    /// Appends the glyphs of the characters, each behind the room the characters before it
    /// take, and a run of the shaped text for every stretch of them from one run of the request.
    /// Returns the room they take.
    fn append_glyphs(characters: &[SetCharacter], shaped: &mut ShapedText) -> f32 {
        let mut x = 0.0;
        let mut previous_source = None;
        for character in characters {
            if previous_source != Some(character.source) {
                previous_source = Some(character.source);
                let glyphs_at = shaped.glyphs.len() as u32;
                shaped.runs.push(ShapedRun {
                    font: FontId(0),
                    glyphs: ItemRange {
                        start: glyphs_at,
                        end: glyphs_at,
                    },
                    source: character.source,
                    advance: 0.0,
                });
            }
            shaped.glyphs.push(ShapedGlyph {
                glyph: character.character as u16,
                x: x + character.space_before,
                y: 0.0,
            });
            let run = shaped.runs.last_mut().expect("a run was opened");
            run.glyphs.end += 1;
            run.advance += character.glyph_advance;
            x += character.advance;
        }
        x
    }

    fn remember_font(&mut self, request: &TextRequest<'_>) {
        let font = &request.runs[0].font;
        self.last_font = Some(RequestedFont {
            families: font.families.iter().map(ToString::to_string).collect(),
            size: font.size,
            weight: font.weight,
            style: font.style,
            numeric: font.numeric,
        });
    }
}

impl TextShaper for MonospaceShaper {
    fn font_metrics(&mut self, font: &FontRequest<'_>) -> FontMetrics {
        FontMetrics {
            ascent: font.size * ASCENT_PER_FONT_SIZE,
            descent: font.size * DESCENT_PER_FONT_SIZE,
            line_gap: 0.0,
            underline_top: font.size * UNDERLINE_TOP_PER_FONT_SIZE,
            line_through_top: font.size * LINE_THROUGH_TOP_PER_FONT_SIZE,
            decoration_thickness: font.size * DECORATION_THICKNESS_PER_FONT_SIZE,
            space_width: font.size * ADVANCE_PER_FONT_SIZE,
        }
    }

    fn measure(&mut self, request: &TextRequest<'_>, line_runs: &mut Vec<LineRuns>) -> TextExtent {
        self.measured_texts.push(request.text.to_owned());
        self.remember_font(request);
        let lines = Self::lines(request);
        Self::line_runs(request, &lines, line_runs);
        TextExtent {
            width: lines
                .iter()
                .map(|line| Self::width(request, line.clone()))
                .fold(0.0, f32::max),
            line_count: lines.len(),
        }
    }

    fn shape(&mut self, request: &TextRequest<'_>, ellipsis_width: Option<f32>, shaped: &mut ShapedText) {
        self.shaped_texts.push(request.text.to_owned());
        self.remember_font(request);
        let ellipsis_advance = Self::glyph_advance(&request.runs[0]);
        shaped.clear();
        let lines = Self::lines(request);
        let mut source_runs = Vec::new();
        Self::line_runs(request, &lines, &mut source_runs);
        for (line, source_runs) in lines.into_iter().zip(source_runs) {
            let mut characters = Self::characters(request, line);
            let width_of =
                |characters: &[SetCharacter]| characters.iter().map(|character| character.advance).sum::<f32>();
            let overflows = |width: f32| ellipsis_width.is_some_and(|ellipsis_width| width > ellipsis_width);
            if overflows(width_of(&characters)) {
                while !characters.is_empty() && overflows(width_of(&characters) + ellipsis_advance) {
                    characters.pop();
                }
                characters.push(SetCharacter {
                    source: 0,
                    character: ELLIPSIS,
                    space_before: 0.0,
                    glyph_advance: ellipsis_advance,
                    advance: ellipsis_advance,
                });
            }
            let runs_start = shaped.runs.len() as u32;
            let width = Self::append_glyphs(&characters, shaped);
            shaped.lines.push(ShapedLine {
                width,
                runs: ItemRange {
                    start: runs_start,
                    end: shaped.runs.len() as u32,
                },
                source_runs,
            });
        }
    }

    fn shape_editable(&mut self, request: &TextRequest<'_>, shaped: &mut ShapedText, carets: &mut CaretLines) {
        self.shaped_texts.push(request.text.to_owned());
        self.remember_font(request);
        shaped.clear();
        carets.clear();
        let lines = Self::editable_lines(request);
        let mut source_runs = Vec::new();
        Self::line_runs(request, &lines, &mut source_runs);
        for (line, source_runs) in lines.into_iter().zip(source_runs) {
            let shown = line.start..line.start + request.text[line.clone()].trim_end_matches('\n').len();
            let characters = Self::characters(request, shown.clone());
            let stops_start = carets.stops.len() as u32;
            let mut x = 0.0;
            for ((offset, _), character) in request.text[shown.clone()].char_indices().zip(&characters) {
                carets.stops.push(CaretStop {
                    offset: (shown.start + offset) as u32,
                    x: x + character.space_before,
                });
                x += character.advance;
            }
            carets.stops.push(CaretStop {
                offset: shown.end as u32,
                x,
            });
            let runs_start = shaped.runs.len() as u32;
            Self::append_glyphs(&characters, shaped);
            shaped.lines.push(ShapedLine {
                width: Self::width(request, Self::trimmed(request.text, shown)),
                runs: ItemRange {
                    start: runs_start,
                    end: shaped.runs.len() as u32,
                },
                source_runs,
            });
            carets.lines.push(CaretLine {
                text: ItemRange {
                    start: line.start as u32,
                    end: line.end as u32,
                },
                stops: ItemRange {
                    start: stops_start,
                    end: carets.stops.len() as u32,
                },
            });
        }
    }
}

/// The pictures as a host reports them to a tree: every one at the status a test reported last,
/// still decoding until it reports another.
#[derive(Debug)]
pub(crate) struct ReportedImages {
    status: ImageStatus,
    times_asked: Cell<usize>,
}

impl ReportedImages {
    pub(crate) fn report(&mut self, status: ImageStatus) {
        self.status = status;
    }

    /// How many times the tree has asked how far a picture has come.
    pub(crate) fn times_asked(&self) -> usize {
        self.times_asked.get()
    }
}

impl Default for ReportedImages {
    fn default() -> Self {
        Self {
            status: ImageStatus::Decoding,
            times_asked: Cell::new(0),
        }
    }
}

impl ImageStatuses for ReportedImages {
    fn image_status(&self, _image: ImageId) -> ImageStatus {
        self.times_asked.set(self.times_asked.get() + 1);
        self.status
    }
}

/// The videos as a host reports them to a tree: every stream at the status a test reported
/// last, waiting and paused until it reports another.
#[derive(Debug)]
pub(crate) struct ReportedVideos {
    status: VideoStatus,
    times_asked: Cell<usize>,
}

impl ReportedVideos {
    pub(crate) fn report(&mut self, status: VideoStatus) {
        self.status = status;
    }

    /// How many times the tree has asked what a stream shows.
    pub(crate) fn times_asked(&self) -> usize {
        self.times_asked.get()
    }
}

impl Default for ReportedVideos {
    fn default() -> Self {
        Self {
            status: VideoStatus::Waiting { is_running: false },
            times_asked: Cell::new(0),
        }
    }
}

impl VideoStatuses for ReportedVideos {
    fn video_status(&self, _video: VideoId) -> VideoStatus {
        self.times_asked.set(self.times_asked.get() + 1);
        self.status
    }
}

/// An element tree styled by a stylesheet the real compiler compiled against the base tokens.
pub(crate) struct Scene {
    pub(crate) tree: ElementTree,
    pub(crate) text_shaper: MonospaceShaper,
    pub(crate) images: ReportedImages,
    pub(crate) videos: ReportedVideos,
    pub(crate) viewport: Size,
    /// Device pixels to a CSS pixel on the surface the scene is laid out for.
    pub(crate) scale: f32,
    /// The time of the last frame.
    pub(crate) time: Duration,
    tokens: CompiledTokens,
    style_sheet: StyleSheet,
}

impl Scene {
    /// A scene under the base tokens of the kit.
    pub(crate) fn new(rules: &str) -> Self {
        let tokens = SourceFile::read(BASE_TOKENS_FILE).expect("the base tokens file is readable");
        Self::with_tokens(&tokens, rules)
    }

    /// A scene under tokens of its own; `rules` is the text of its stylesheet.
    pub(crate) fn with_tokens(tokens: &SourceFile, rules: &str) -> Self {
        let tokens = compile_tokens(tokens).unwrap_or_else(|diagnostics| panic!("the tokens compile:\n{diagnostics}"));
        let style_sheet = compile_stylesheets(&[SourceFile::new("scene.css", rules)], &tokens)
            .unwrap_or_else(|diagnostics| panic!("the stylesheet compiles:\n{diagnostics}"));
        Self {
            tree: ElementTree::new(style_sheet.clone(), tokens.light.clone()),
            text_shaper: MonospaceShaper::default(),
            images: ReportedImages::default(),
            videos: ReportedVideos::default(),
            viewport: VIEWPORT,
            scale: 1.0,
            time: Duration::ZERO,
            tokens,
            style_sheet,
        }
    }

    pub(crate) fn class(&self, name: &str) -> Class {
        self.style_sheet
            .class_named(name)
            .unwrap_or_else(|| panic!("the stylesheet names the class `{name}`"))
    }

    pub(crate) fn root(&self) -> ElementId {
        self.tree.root()
    }

    /// Adds an element with the given classes as the last child of `parent`.
    pub(crate) fn add(&mut self, parent: ElementId, role: Role, class_names: &[&str]) -> ElementId {
        let element = self.tree.create(role);
        self.add_classes(element, class_names);
        self.tree.append_child(parent, element);
        element
    }

    pub(crate) fn add_text(&mut self, parent: ElementId, text: &str) -> ElementId {
        let element = self.add(parent, Role::Text, &[]);
        self.tree.set_text(element, text);
        element
    }

    pub(crate) fn add_classes(&mut self, element: ElementId, class_names: &[&str]) {
        for name in class_names {
            let class = self.class(name);
            self.tree.add_class(element, class);
        }
    }

    /// Runs a frame at the time of the frame before, as a host runs it.
    pub(crate) fn frame(&mut self) -> FrameOutcome {
        self.frame_at(self.time)
    }

    /// Runs a frame at `time`, as a host runs it.
    pub(crate) fn frame_at(&mut self, time: Duration) -> FrameOutcome {
        self.frame_observed(time, &mut Unobserved)
    }

    /// Runs a frame at `time` whose stages `observer` hears end.
    pub(crate) fn frame_observed(
        &mut self,
        time: Duration,
        observer: &mut dyn StageObserver<FrameStage>,
    ) -> FrameOutcome {
        self.time = time;
        let frame = TreeFrame {
            viewport: self.viewport,
            scale: self.scale,
            now: time,
            text_shaper: &mut self.text_shaper,
            images: &self.images,
            videos: &self.videos,
        };
        self.tree.run_frame(frame, observer)
    }

    /// Lays the tree out at the time of the frame before, as a host lays out an overlay before
    /// it shows it, with `observer` hearing its stages end.
    pub(crate) fn lay_out_observed(&mut self, observer: &mut dyn StageObserver<FrameStage>) -> FrameOutcome {
        let frame = TreeFrame {
            viewport: self.viewport,
            scale: self.scale,
            now: self.time,
            text_shaper: &mut self.text_shaper,
            images: &self.images,
            videos: &self.videos,
        };
        self.tree.lay_out(frame, observer)
    }

    pub(crate) fn border_box(&self, element: ElementId) -> Rect {
        self.tree.border_box(element)
    }

    /// Gives the tree what the pointer did at a point of the surface, with no modifier held.
    pub(crate) fn pointer(&mut self, kind: PointerInputKind, x: f32, y: f32, log: &mut InputLog) {
        let input = PointerInput {
            kind,
            position: Point { x, y },
            modifiers: Modifiers::NONE,
        };
        self.tree.pointer_input(&input, log);
    }

    pub(crate) fn move_pointer(&mut self, x: f32, y: f32, log: &mut InputLog) {
        self.pointer(PointerInputKind::Moved, x, y, log);
    }

    /// Presses the primary button once.
    pub(crate) fn press(&mut self, x: f32, y: f32, log: &mut InputLog) {
        let pressed = PointerInputKind::Pressed {
            button: PointerButton::Primary,
            click_count: 1,
        };
        self.pointer(pressed, x, y, log);
    }

    /// Releases the primary button after one press.
    pub(crate) fn release(&mut self, x: f32, y: f32, log: &mut InputLog) {
        let released = PointerInputKind::Released {
            button: PointerButton::Primary,
            click_count: 1,
        };
        self.pointer(released, x, y, log);
    }

    /// Presses a key once. Returns whether the tree used the key.
    pub(crate) fn press_key(&mut self, key: Key, modifiers: Modifiers, log: &mut InputLog) -> bool {
        let event = KeyEvent {
            phase: KeyPhase::Pressed,
            key,
            modifiers,
            is_repeat: false,
        };
        self.tree.key_input(&event, log)
    }

    pub(crate) fn light_theme(&self) -> Theme {
        self.tokens.light.clone()
    }

    pub(crate) fn dark_theme(&self) -> Theme {
        self.tokens.dark.clone()
    }

    pub(crate) fn light_color(&self, token_name: &str) -> Color {
        *self.tokens.light.resolve(self.color_token(token_name))
    }

    pub(crate) fn dark_color(&self, token_name: &str) -> Color {
        *self.tokens.dark.resolve(self.color_token(token_name))
    }

    fn color_token(&self, token_name: &str) -> morok_style::Token<Color> {
        match self.tokens.id(token_name) {
            Some(TokenId::Color(token)) => token,
            other => panic!("`--{token_name}` is not a color token: {other:?}"),
        }
    }
}

/// Remembers the input a tree routed to its elements.
#[derive(Debug, Default)]
pub(crate) struct InputLog {
    pub(crate) pointer_events: Vec<(ElementId, PointerEventKind)>,
    /// The box each pointer event of `pointer_events` told its element it has.
    pub(crate) pointer_event_boxes: Vec<Rect>,
    pub(crate) key_events: Vec<(ElementId, KeyPhase, Key)>,
    pub(crate) shortcuts: Vec<ShortcutId>,
    /// What an assistive technology asked of which element, as the debug form of the action.
    pub(crate) accessibility_actions: Vec<(ElementId, String)>,
    /// The texts the elements were told the user changed theirs to.
    pub(crate) text_changes: Vec<(ElementId, String)>,
    /// The elements that use every event routed to them.
    pub(crate) consumers: Vec<ElementId>,
    /// What a drag source answers the pointer that begins to drag it; none starts no drag.
    pub(crate) drag_start: Option<DragStart>,
    /// The drag sources the pointer began to drag.
    pub(crate) dragged_sources: Vec<ElementId>,
    pub(crate) drag_events: Vec<(ElementId, DragEventKind)>,
    /// What each drag event of `drag_events` told its target the drag carries.
    pub(crate) drag_event_payloads: Vec<Payload>,
    /// The drag sources that heard their drag was over, each with how it ended.
    pub(crate) ended_drags: Vec<(ElementId, DragOutcome)>,
}

impl InputLog {
    /// The elements that heard of a pointer event of the kind, in the order they heard of it.
    pub(crate) fn receivers_of(&self, kind: PointerEventKind) -> Vec<ElementId> {
        self.pointer_events
            .iter()
            .filter(|(_, heard)| *heard == kind)
            .map(|(element, _)| *element)
            .collect()
    }

    /// The elements that were offered a key, in the order they were offered it.
    pub(crate) fn key_receivers(&self) -> Vec<ElementId> {
        self.key_events.iter().map(|(element, _, _)| *element).collect()
    }

    fn answer(&self, element: ElementId) -> Propagation {
        if self.consumers.contains(&element) {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }
}

impl InputHandler for InputLog {
    fn pointer_event(&mut self, element: ElementId, event: &PointerEvent) -> Propagation {
        self.pointer_events.push((element, event.kind));
        self.pointer_event_boxes.push(event.element_box);
        self.answer(element)
    }

    fn key_event(&mut self, element: ElementId, event: &KeyEvent) -> Propagation {
        self.key_events.push((element, event.phase, event.key));
        self.answer(element)
    }

    fn shortcut(&mut self, shortcut: ShortcutId) {
        self.shortcuts.push(shortcut);
    }

    fn accessibility_action(&mut self, element: ElementId, action: &AccessibilityAction<'_>) {
        self.accessibility_actions.push((element, format!("{action:?}")));
    }

    fn text_changed(&mut self, element: ElementId, text: &str) {
        self.text_changes.push((element, text.to_owned()));
    }

    fn drag_started(&mut self, source: ElementId) -> Option<DragStart> {
        self.dragged_sources.push(source);
        self.drag_start.clone()
    }

    fn drag_event(&mut self, target: ElementId, event: &DragEvent<'_>) {
        self.drag_events.push((target, event.kind));
        self.drag_event_payloads.push(event.payload.clone());
    }

    fn drag_ended(&mut self, source: ElementId, outcome: DragOutcome) {
        self.ended_drags.push((source, outcome));
    }
}

/// The glyph runs of the display list: where each starts, the characters its glyphs stand
/// for and their positions along the line.
pub(crate) fn glyph_runs(scene: &Scene) -> Vec<(Point, String, Vec<f32>)> {
    let display_list = scene.tree.display_list();
    display_list
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun { origin, glyphs, .. } => {
                let glyphs: &[ShapedGlyph] = display_list.glyphs(*glyphs);
                Some((
                    *origin,
                    glyphs
                        .iter()
                        .map(|glyph| {
                            char::from_u32(u32::from(glyph.glyph)).expect("a glyph of the test font is a character")
                        })
                        .collect(),
                    glyphs.iter().map(|glyph| glyph.x).collect(),
                ))
            }
            _ => None,
        })
        .collect()
}

/// The characters of every glyph run of the display list: a line of text is one run.
pub(crate) fn lines_of_text(scene: &Scene) -> Vec<String> {
    glyph_runs(scene)
        .into_iter()
        .map(|(_, characters, _)| characters)
        .collect()
}
