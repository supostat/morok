#![allow(dead_code)]

use std::cell::Cell;
use std::mem;
use std::ops::Range;
use std::time::Duration;

use morok_core::{
    AccessibilityAction, CaretLine, CaretLines, CaretStop, DisplayItem, DragEvent, DragEventKind, DragOutcome,
    DragStart, ElementId, ElementTree, FontId, FontMetrics, FontRequest, FrameOutcome, FrameStage, ImageId,
    ImageStatus, ImageStatuses, InputHandler, ItemRange, Key, KeyEvent, KeyPhase, Modifiers, Payload, Point,
    PointerButton, PointerEvent, PointerEventKind, PointerInput, PointerInputKind, Propagation, Rect, Role,
    ShapedGlyph, ShapedLine, ShapedRun, ShapedText, ShortcutId, Size, StageObserver, TextExtent, TextRequest,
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

/// Sets text as a monospace font would: every character as wide as the next, a line break
/// between words where a line is full and at every line break of the text, and inside a word
/// wider than its line when the text may break anywhere. The glyph of a character is its code.
/// It remembers what it was asked.
#[derive(Debug, Default)]
pub(crate) struct MonospaceShaper {
    pub(crate) measured_texts: Vec<String>,
    pub(crate) shaped_texts: Vec<String>,
    pub(crate) last_font: Option<RequestedFont>,
}

impl MonospaceShaper {
    fn advance(request: &TextRequest<'_>) -> f32 {
        request.font.size * ADVANCE_PER_FONT_SIZE + request.letter_spacing
    }

    /// How many characters a line takes of a word it cannot hold whole.
    fn characters_of_a_broken_word(request: &TextRequest<'_>) -> usize {
        match (request.overflow_wrap, request.width) {
            (OverflowWrap::Normal, _) | (_, WidthConstraint::MaxContent) => usize::MAX,
            (OverflowWrap::Anywhere, WidthConstraint::MinContent) => 1,
            (OverflowWrap::Anywhere, WidthConstraint::Definite(width)) => {
                ((width / Self::advance(request)) as usize).max(1)
            }
        }
    }

    /// The lines of the text as ranges of characters, white space at the end of a wrapped
    /// line left out.
    fn lines(request: &TextRequest<'_>) -> Vec<String> {
        let advance = Self::advance(request);
        let broken_length = Self::characters_of_a_broken_word(request);
        let mut lines = Vec::new();
        let break_word = |line: &mut String, lines: &mut Vec<String>| {
            while let Some((end, _)) = line.char_indices().nth(broken_length) {
                let rest = line.split_off(end);
                lines.push(mem::replace(line, rest));
            }
        };
        for paragraph in request.text.split('\n') {
            if request.text.is_empty() {
                break;
            }
            let fits = |characters: usize| match request.width {
                WidthConstraint::MaxContent => true,
                WidthConstraint::MinContent => false,
                WidthConstraint::Definite(width) => characters as f32 * advance <= width,
            };
            let mut words = paragraph.split(' ');
            let mut line = words.next().unwrap_or_default().to_owned();
            break_word(&mut line, &mut lines);
            for word in words {
                let extended = format!("{line} {word}");
                if !line.trim_end().is_empty() && !fits(extended.trim_end().chars().count()) {
                    lines.push(line.trim_end().to_owned());
                    word.clone_into(&mut line);
                    break_word(&mut line, &mut lines);
                } else {
                    line = extended;
                }
            }
            lines.push(line);
        }
        lines
    }

    /// The lines of an edited text as ranges of its bytes: a line ends behind a line break,
    /// and under a definite width before the word that no longer fits. The spaces a wrapped
    /// line ends with stay on it, and a text that ends with a line break has no line after it.
    fn editable_lines(request: &TextRequest<'_>) -> Vec<Range<usize>> {
        let advance = Self::advance(request);
        let broken_length = Self::characters_of_a_broken_word(request);
        let fits = |characters: usize| match request.width {
            WidthConstraint::MaxContent => true,
            WidthConstraint::MinContent => false,
            WidthConstraint::Definite(width) => characters as f32 * advance <= width,
        };
        let mut lines = Vec::new();
        let mut paragraph_start = 0;
        for paragraph in request.text.split_inclusive('\n') {
            let mut line_start = paragraph_start;
            let mut word_start = paragraph_start;
            for word in paragraph.split_inclusive(' ') {
                let line_with_word = request.text[line_start..word_start + word.len()].trim_end();
                if word_start > line_start && !fits(line_with_word.chars().count()) {
                    lines.push(line_start..word_start);
                    line_start = word_start;
                }
                word_start += word.len();
                while let Some((length, _)) = request.text[line_start..word_start]
                    .trim_end()
                    .char_indices()
                    .nth(broken_length)
                {
                    lines.push(line_start..line_start + length);
                    line_start += length;
                }
            }
            lines.push(line_start..paragraph_start + paragraph.len());
            paragraph_start += paragraph.len();
        }
        lines
    }

    fn remember_font(&mut self, font: &FontRequest<'_>) {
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
        }
    }

    fn measure(&mut self, request: &TextRequest<'_>) -> TextExtent {
        self.measured_texts.push(request.text.to_owned());
        self.remember_font(&request.font);
        let lines = Self::lines(request);
        let widest = lines.iter().map(|line| line.chars().count()).max().unwrap_or(0);
        TextExtent {
            width: widest as f32 * Self::advance(request),
            line_count: lines.len(),
        }
    }

    fn shape(&mut self, request: &TextRequest<'_>, ellipsis_width: Option<f32>, shaped: &mut ShapedText) {
        self.shaped_texts.push(request.text.to_owned());
        self.remember_font(&request.font);
        let advance = Self::advance(request);
        shaped.clear();
        for line in Self::lines(request) {
            let mut characters: Vec<char> = line.chars().collect();
            let overflows = |count: usize| ellipsis_width.is_some_and(|width| count as f32 * advance > width);
            if overflows(characters.len()) {
                while !characters.is_empty() && overflows(characters.len() + 1) {
                    characters.pop();
                }
                characters.push(ELLIPSIS);
            }
            let glyphs_start = shaped.glyphs.len() as u32;
            shaped
                .glyphs
                .extend(characters.iter().enumerate().map(|(position, character)| ShapedGlyph {
                    glyph: *character as u16,
                    x: position as f32 * advance,
                    y: 0.0,
                }));
            let runs_start = shaped.runs.len() as u32;
            shaped.runs.push(ShapedRun {
                font: FontId(0),
                glyphs: ItemRange {
                    start: glyphs_start,
                    end: shaped.glyphs.len() as u32,
                },
            });
            shaped.lines.push(ShapedLine {
                width: characters.len() as f32 * advance,
                runs: ItemRange {
                    start: runs_start,
                    end: shaped.runs.len() as u32,
                },
            });
        }
    }

    fn shape_editable(&mut self, request: &TextRequest<'_>, shaped: &mut ShapedText, carets: &mut CaretLines) {
        self.shaped_texts.push(request.text.to_owned());
        self.remember_font(&request.font);
        let advance = Self::advance(request);
        shaped.clear();
        carets.clear();
        for line in Self::editable_lines(request) {
            let characters = request.text[line.clone()].trim_end_matches('\n');
            let glyphs_start = shaped.glyphs.len() as u32;
            let stops_start = carets.stops.len() as u32;
            for (position, (start, character)) in characters.char_indices().enumerate() {
                shaped.glyphs.push(ShapedGlyph {
                    glyph: character as u16,
                    x: position as f32 * advance,
                    y: 0.0,
                });
                carets.stops.push(CaretStop {
                    offset: (line.start + start) as u32,
                    x: position as f32 * advance,
                });
            }
            carets.stops.push(CaretStop {
                offset: (line.start + characters.len()) as u32,
                x: characters.chars().count() as f32 * advance,
            });
            let runs_start = shaped.runs.len() as u32;
            shaped.runs.push(ShapedRun {
                font: FontId(0),
                glyphs: ItemRange {
                    start: glyphs_start,
                    end: shaped.glyphs.len() as u32,
                },
            });
            shaped.lines.push(ShapedLine {
                width: characters.trim_end().chars().count() as f32 * advance,
                runs: ItemRange {
                    start: runs_start,
                    end: shaped.runs.len() as u32,
                },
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
