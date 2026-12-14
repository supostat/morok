mod support;

use morok_components::view::SurfaceId;
use morok_components::{Button, KitIcon, Menu, MenuCommand};
use morok_core::{ElementId, ElementTree, Rect};
use support::Stage;

const PAST_ICON: &str = "Unlink";
const PLAIN: &str = "Stop";
/// Longer on one line than the widest a note is let be.
const NOTE: &str = "It signs out for good, and what it keeps offline is erased.";
/// The widest a note is let be, as the stylesheet of the menu says.
const NOTE_MAX_WIDTH: f32 = 260.0;
/// The room a line of a menu leaves at its end.
const LINE_PADDING: f32 = 8.0;
/// How far apart two edges of the layout may be and still count as one.
const TOLERANCE: f32 = 0.01;

/// A line of the open menu as it lies: its box and the boxes of its label and its note.
struct LaidLine {
    line: Rect,
    label: Rect,
    note: Rect,
}

impl LaidLine {
    fn of(tree: &ElementTree, line: ElementId, label: &str) -> Self {
        Self {
            line: tree.border_box(line),
            label: tree.border_box(text_under(tree, line, label)),
            note: tree.border_box(text_under(tree, line, NOTE)),
        }
    }

    fn boxes(&self) -> String {
        format!("line {:?}, label {:?}, note {:?}", self.line, self.label, self.note)
    }
}

#[test]
fn a_note_sits_under_its_label_where_the_label_starts_within_its_width() {
    let (stage, overlay) = open_menu();
    let [past_icon, plain] = laid_lines(stage.tree_of(overlay));

    for laid in [past_icon, plain] {
        let boxes = laid.boxes();
        assert!(
            laid.note.y >= laid.label.y + laid.label.height,
            "the note starts under its label: {boxes}"
        );
        assert!(
            lie_together(laid.note.x, laid.label.x),
            "the note starts where its label starts: {boxes}"
        );
        assert!(
            laid.note.width <= NOTE_MAX_WIDTH,
            "the note keeps within its width: {boxes}"
        );
    }
}

#[test]
fn the_menu_is_as_wide_as_its_widest_row() {
    let (stage, overlay) = open_menu();
    let [past_icon, _] = laid_lines(stage.tree_of(overlay));

    assert!(
        lie_together(right_edge(past_icon.line) - right_edge(past_icon.note), LINE_PADDING),
        "the widest row, the note past an icon, ends where the padding of its line begins: {}",
        past_icon.boxes()
    );
}

/// A menu of two commands with the same note, the first with an icon, opened from its button.
fn open_menu() -> (Stage, SurfaceId) {
    let mut stage = Stage::new();
    let is_open = stage.runtime.signal(false);
    let trigger = stage.mount(move |mount| {
        let trigger = Button::new("Open")
            .on_press(move |runtime| runtime.set(is_open, true))
            .mount(mount);
        Menu::new(
            is_open,
            vec![
                MenuCommand::new(PAST_ICON).icon(KitIcon::Trash).note(NOTE).into(),
                MenuCommand::new(PLAIN).note(NOTE).into(),
            ],
        )
        .attach(mount, trigger);
        trigger
    });
    stage.frame_all();
    stage.click(trigger);
    stage.frame_all();
    let overlays = stage.overlays_of(stage.surface);
    assert_eq!(overlays.len(), 1, "the menu opens in an overlay");
    let overlay = overlays[0];
    (stage, overlay)
}

/// The two lines of the menu: the overlay holds the box for the shadow, which holds the panel.
fn laid_lines(tree: &ElementTree) -> [LaidLine; 2] {
    let [frame] = tree.children(tree.root()) else {
        panic!("an overlay surface holds one box");
    };
    let [panel] = tree.children(*frame) else {
        panic!("the box of an overlay surface holds the panel");
    };
    let [past_icon, plain] = tree.children(*panel) else {
        panic!("the menu holds its two lines");
    };
    [
        LaidLine::of(tree, *past_icon, PAST_ICON),
        LaidLine::of(tree, *plain, PLAIN),
    ]
}

fn text_under(tree: &ElementTree, element: ElementId, text: &str) -> ElementId {
    holder_of(tree, element, text).unwrap_or_else(|| panic!("the line shows {text:?}"))
}

fn holder_of(tree: &ElementTree, element: ElementId, text: &str) -> Option<ElementId> {
    if tree.text(element) == text {
        return Some(element);
    }
    tree.children(element)
        .iter()
        .find_map(|child| holder_of(tree, *child, text))
}

fn right_edge(rect: Rect) -> f32 {
    rect.x + rect.width
}

fn lie_together(first: f32, second: f32) -> bool {
    (first - second).abs() < TOLERANCE
}
