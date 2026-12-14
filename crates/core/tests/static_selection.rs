mod support;

use std::cell::RefCell;
use std::rc::Rc;

use morok_core::{
    Clipboard, DisplayItem, ElementId, Focusability, Key, Modifiers, Payload, PayloadType, Point, PointerButton,
    PointerInput, PointerInputKind, Rect, Role, StaticSelection, TextCommand, TextPlace,
};
use morok_css::SourceFile;
use morok_style::Color;
use support::{InputLog, Scene};

/// At the initial font size of 16 pixels a character of the test font is 10 pixels wide and a
/// line is 20 pixels high.
const TOKENS: &str = "--color-ink: #000000; --color-mark: #FFFF00; --color-red: #FF0000;";

const RULES: &str = ".answer { width: 300px; user-select: text; color: var(--color-ink); }\n\
    .answer::selection { background-color: var(--color-mark); }\n\
    .inline { display: inline; }\n\
    .red-selection { display: inline; }\n\
    .red-selection::selection { background-color: var(--color-red); }\n\
    .unselectable { display: inline; user-select: none; }\n\
    .narrow { width: 100px; }\n\
    .field { width: 100px; height: 20px; }";

const MARK: Color = rgb(255, 255, 0);
const RED: Color = rgb(255, 0, 0);
const SHIFT_OPTION: Modifiers = Modifiers::SHIFT.union(Modifiers::OPTION);

const fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color {
        red,
        green,
        blue,
        alpha: 1.0,
    }
}

/// What the clipboard of a test holds, shared with the tree.
#[derive(Clone, Debug, Default)]
struct SharedClipboard(Rc<RefCell<Payload>>);

impl SharedClipboard {
    fn text(&self) -> Option<String> {
        self.0.borrow().text.clone()
    }
}

impl Clipboard for SharedClipboard {
    fn read(&mut self, types: &[PayloadType]) -> Payload {
        Payload {
            text: self.text().filter(|_| types.contains(&PayloadType::Text)),
            ..Payload::default()
        }
    }

    fn write(&mut self, payload: &Payload) {
        *self.0.borrow_mut() = payload.clone();
    }
}

/// An answer whose text may be selected, of two paragraphs, each of three texts on one line:
/// "Read the docs now" from the top and "Then copy it" 20 pixels below it.
struct Answer {
    scene: Scene,
    log: InputLog,
    clipboard: SharedClipboard,
    read: ElementId,
    docs: ElementId,
    now: ElementId,
    then: ElementId,
    copy: ElementId,
    it: ElementId,
}

impl Answer {
    fn new() -> Self {
        Self::with_middle_of_first_paragraph(None)
    }

    /// With an inline element whose text may not be selected between "Read " and "the docs".
    fn with_unselectable(text: &str) -> Self {
        Self::with_middle_of_first_paragraph(Some(text))
    }

    fn with_middle_of_first_paragraph(unselectable: Option<&str>) -> Self {
        let tokens = SourceFile::new(
            "tokens.css",
            format!(":root {{ {TOKENS} }}\n@media (prefers-color-scheme: dark) {{ :root {{ {TOKENS} }} }}\n"),
        );
        let mut scene = Scene::with_tokens(&tokens, RULES);
        let answer = scene.add(scene.root(), Role::Element, &["answer"]);
        let first = scene.add(answer, Role::Element, &[]);
        let read = add_text(&mut scene, first, "inline", "Read ");
        if let Some(unselectable) = unselectable {
            add_text(&mut scene, first, "unselectable", unselectable);
        }
        let docs = add_text(&mut scene, first, "inline", "the docs");
        let now = add_text(&mut scene, first, "inline", " now");
        let second = scene.add(answer, Role::Element, &[]);
        let then = add_text(&mut scene, second, "inline", "Then ");
        let copy = add_text(&mut scene, second, "red-selection", "copy");
        let it = add_text(&mut scene, second, "inline", " it");
        let clipboard = SharedClipboard::default();
        scene.tree.set_clipboard(Box::new(clipboard.clone()));
        scene.frame();
        Self {
            scene,
            log: InputLog::default(),
            clipboard,
            read,
            docs,
            now,
            then,
            copy,
            it,
        }
    }

    fn press(&mut self, x: f32, y: f32, click_count: u32, modifiers: Modifiers) {
        let input = PointerInput {
            kind: PointerInputKind::Pressed {
                button: PointerButton::Primary,
                click_count,
            },
            position: Point { x, y },
            modifiers,
        };
        self.scene.tree.pointer_input(&input, &mut self.log);
        self.scene.release(x, y, &mut self.log);
        self.scene.frame();
    }

    fn click(&mut self, x: f32, y: f32) {
        self.press(x, y, 1, Modifiers::NONE);
    }

    fn drag(&mut self, from: Point, to: Point) {
        self.scene.press(from.x, from.y, &mut self.log);
        self.scene.move_pointer(to.x, to.y, &mut self.log);
        self.scene.release(to.x, to.y, &mut self.log);
        self.scene.frame();
    }

    /// Presses a key and runs the frame that follows it. Returns whether the tree used the key.
    fn key(&mut self, key: Key, modifiers: Modifiers) -> bool {
        let was_used = self.scene.press_key(key, modifiers, &mut self.log);
        self.scene.frame();
        was_used
    }

    fn selection(&self) -> Option<StaticSelection> {
        self.scene.tree.static_selection()
    }

    /// The highlights of the display list with their colors, in paint order.
    fn highlights(&self) -> Vec<(Rect, Color)> {
        self.scene
            .tree
            .display_list()
            .items()
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Fill { rect, color } => Some((*rect, *color)),
                _ => None,
            })
            .collect()
    }
}

fn add_text(scene: &mut Scene, parent: ElementId, class: &str, text: &str) -> ElementId {
    let element = scene.add(parent, Role::Text, &[class]);
    scene.tree.set_text(element, text);
    element
}

const fn place(text: ElementId, offset: usize) -> TextPlace {
    TextPlace { text, offset }
}

const fn selection(anchor: TextPlace, head: TextPlace) -> StaticSelection {
    StaticSelection { anchor, head }
}

/// The press lands two characters into "Read ", the release three characters into the second
/// line, which is two into "copy".
#[test]
fn a_drag_selects_from_the_press_to_the_pointer_across_paragraphs_and_their_inline_runs() {
    let mut answer = Answer::new();

    answer.drag(Point { x: 22.0, y: 10.0 }, Point { x: 72.0, y: 30.0 });

    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.read, 2), place(answer.copy, 2)))
    );
}

#[test]
fn a_drag_upwards_keeps_the_press_as_the_anchor() {
    let mut answer = Answer::new();

    answer.drag(Point { x: 72.0, y: 30.0 }, Point { x: 22.0, y: 10.0 });

    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.copy, 2), place(answer.read, 2)))
    );
}

#[test]
fn two_presses_select_a_word_and_three_the_paragraph() {
    let mut answer = Answer::new();

    answer.press(102.0, 10.0, 2, Modifiers::NONE);
    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.docs, 4), place(answer.docs, 8)))
    );

    answer.press(102.0, 10.0, 3, Modifiers::NONE);
    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.read, 0), place(answer.now, 4)))
    );
}

#[test]
fn shift_with_a_press_extends_the_selection_from_its_anchor() {
    let mut answer = Answer::new();
    answer.click(22.0, 10.0);

    answer.press(32.0, 30.0, 1, Modifiers::SHIFT);

    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.read, 2), place(answer.then, 3)))
    );
}

#[test]
fn a_press_outside_every_region_selects_nothing() {
    let mut answer = Answer::new();
    answer.click(22.0, 10.0);

    answer.click(22.0, 300.0);

    assert_eq!(answer.selection(), None);
}

/// Shift-Right moves the head past "a", Shift-Option-Right to the end of "Read", and Shift-Down
/// to the same column of the line below, in "Then ".
#[test]
fn the_keys_extend_the_selection_by_a_character_a_word_and_a_line() {
    let mut answer = Answer::new();
    answer.click(22.0, 10.0);

    assert!(answer.key(Key::ArrowRight, Modifiers::SHIFT));
    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.read, 2), place(answer.read, 3)))
    );
    assert!(answer.key(Key::ArrowRight, SHIFT_OPTION));
    assert_eq!(
        answer.selection().map(|selection| selection.head),
        Some(place(answer.read, 4))
    );
    assert!(answer.key(Key::ArrowDown, Modifiers::SHIFT));
    assert_eq!(
        answer.selection().map(|selection| selection.head),
        Some(place(answer.then, 4))
    );
    assert!(answer.key(Key::ArrowLeft, Modifiers::SHIFT));
    assert_eq!(
        answer.selection().map(|selection| selection.head),
        Some(place(answer.then, 3))
    );
}

#[test]
fn a_character_step_at_the_end_of_a_paragraph_goes_on_to_the_next() {
    let mut answer = Answer::new();
    answer.click(162.0, 10.0);

    answer.key(Key::ArrowRight, Modifiers::SHIFT);
    answer.key(Key::ArrowRight, Modifiers::SHIFT);

    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.now, 3), place(answer.then, 0)))
    );
}

#[test]
fn command_a_selects_the_whole_region_and_nothing_outside_it() {
    let mut answer = Answer::new();
    let other = answer.scene.add(answer.scene.root(), Role::Element, &["answer"]);
    add_text(&mut answer.scene, other, "inline", "Elsewhere");
    answer.scene.frame();
    answer.click(22.0, 10.0);

    assert!(answer.key(Key::Character('a'), Modifiers::COMMAND));

    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.read, 0), place(answer.it, 3)))
    );
}

#[test]
fn the_copied_text_has_a_line_break_between_blocks_and_none_between_runs() {
    let mut answer = Answer::new();
    answer.drag(Point { x: 22.0, y: 10.0 }, Point { x: 72.0, y: 30.0 });

    assert!(answer.key(Key::Character('c'), Modifiers::COMMAND));

    assert_eq!(answer.clipboard.text().as_deref(), Some("ad the docs now\nThen co"));
}

#[test]
fn copy_of_the_edit_menu_copies_the_static_selection() {
    let mut answer = Answer::new();
    answer.press(102.0, 10.0, 2, Modifiers::NONE);

    assert!(
        answer
            .scene
            .tree
            .perform_text_command(TextCommand::Copy, &mut answer.log)
    );

    assert_eq!(answer.clipboard.text().as_deref(), Some("docs"));
}

#[test]
fn a_subtree_whose_text_may_not_be_selected_is_skipped() {
    let mut answer = Answer::with_unselectable("hidden ");
    answer.click(22.0, 10.0);
    answer.key(Key::Character('a'), Modifiers::COMMAND);

    answer.key(Key::Character('c'), Modifiers::COMMAND);

    assert_eq!(
        answer.clipboard.text().as_deref(),
        Some("Read the docs now\nThen copy it")
    );
}

#[test]
fn a_press_on_static_text_takes_focus_from_an_edited_text_and_focus_on_one_clears_the_selection() {
    let mut answer = Answer::new();
    let field = answer.scene.add(answer.scene.root(), Role::TextInput, &["field"]);
    answer.scene.tree.set_focusability(field, Focusability::TabStop);
    assert!(answer.scene.tree.focus(field));
    answer.scene.frame();

    answer.click(22.0, 10.0);
    assert_eq!(answer.scene.tree.focused_text_input(), None);
    assert!(answer.selection().is_some());

    assert!(answer.scene.tree.focus(field));
    answer.scene.frame();
    assert_eq!(answer.selection(), None);
}

#[test]
fn a_text_that_grows_keeps_the_selection_one_that_shrinks_clamps_it_and_one_removed_clears_it() {
    let mut answer = Answer::new();
    answer.drag(Point { x: 22.0, y: 10.0 }, Point { x: 72.0, y: 30.0 });
    let selected = answer.selection();

    answer.scene.tree.set_text(answer.copy, "copying");
    answer.scene.frame();
    assert_eq!(answer.selection(), selected);

    answer.scene.tree.set_text(answer.copy, "c");
    answer.scene.frame();
    assert_eq!(
        answer.selection(),
        Some(selection(place(answer.read, 2), place(answer.copy, 1)))
    );

    answer.scene.tree.remove(answer.copy);
    answer.scene.frame();
    assert_eq!(answer.selection(), None);
}

/// Every text paints its selected characters as high as its line, from the caret before them
/// to the caret after them, in the `::selection` color of the text or else of its region. The
/// selection runs on past " now", so it covers a space after it too.
#[test]
fn the_highlight_covers_the_selected_characters_of_every_line() {
    let mut answer = Answer::new();

    answer.drag(Point { x: 22.0, y: 10.0 }, Point { x: 72.0, y: 30.0 });

    assert_eq!(
        answer.highlights(),
        [
            (Rect::new(20.0, 0.0, 30.0, 20.0), MARK),
            (Rect::new(50.0, 0.0, 80.0, 20.0), MARK),
            (Rect::new(130.0, 0.0, 50.0, 20.0), MARK),
            (Rect::new(0.0, 20.0, 50.0, 20.0), MARK),
            (Rect::new(50.0, 20.0, 20.0, 20.0), RED),
        ]
    );

    answer.click(22.0, 300.0);
    assert_eq!(answer.highlights(), []);
}

/// "Read the docs now" wraps after "Read the ": the space it wraps at shows no glyph, and a
/// selection over it covers a space after "the" as it covers one at the end of a paragraph.
#[test]
fn a_selection_that_runs_on_past_the_end_of_a_line_covers_a_space_after_its_glyphs() {
    let mut answer = Answer::new();
    let narrow = answer
        .scene
        .add(answer.scene.root(), Role::Element, &["answer", "narrow"]);
    let wrapped = add_text(&mut answer.scene, narrow, "inline", "Read the docs now");
    answer.scene.frame();

    answer
        .scene
        .tree
        .set_static_selection(selection(place(wrapped, 2), place(wrapped, 11)));
    answer.scene.frame();
    assert_eq!(
        answer.highlights(),
        [
            (Rect::new(20.0, 40.0, 70.0, 20.0), MARK),
            (Rect::new(0.0, 60.0, 20.0, 20.0), MARK),
        ]
    );

    answer
        .scene
        .tree
        .set_static_selection(selection(place(wrapped, 0), place(wrapped, 8)));
    answer.scene.frame();
    assert_eq!(answer.highlights(), [(Rect::new(0.0, 40.0, 80.0, 20.0), MARK)]);
}

#[test]
fn a_selection_set_from_outside_is_painted_and_its_region_is_that_of_its_anchor() {
    let mut answer = Answer::new();

    answer
        .scene
        .tree
        .set_static_selection(selection(place(answer.docs, 4), place(answer.it, 1)));
    answer.scene.frame();

    assert_eq!(answer.highlights().len(), 5);
    answer.key(Key::Character('c'), Modifiers::COMMAND);
    assert_eq!(answer.clipboard.text().as_deref(), Some("docs now\nThen copy "));
}
