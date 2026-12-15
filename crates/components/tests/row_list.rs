mod support;

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use morok_components::view::{ElementEvent, Mount};
use morok_components::{MenuCommand, RowList, RowMenu};
use morok_core::accesskit::Role as AccessibleRole;
use morok_core::{
    DisplayItem, ElementId, IconId, Key, KeyPhase, Modifiers, Point, PointerButton, PointerInputKind, Propagation,
    ScrollInput, ScrollPhase,
};
use morok_reactive::Memo;
use morok_style::{Declaration, LengthPercentage, LengthPercentageAuto, Pixels, States};
use support::Stage;

const ROWS: usize = 100_000;
const ROW_HEIGHT: f32 = 44.0;
/// The rows a list keeps from the start, and those it keeps past the ones its viewport shows.
const FIRST_POOL: usize = 32;
const OVERSCAN: usize = 4;
const FILE_ICON: IconId = IconId(0);
const ICON_SIDE: f32 = 16.0;

fn pixels(length: f32) -> LengthPercentageAuto {
    LengthPercentageAuto::LengthPercentage(LengthPercentage {
        pixels: Pixels(length),
        fraction: None,
        tokens: Cow::Borrowed(&[]),
    })
}

/// The content of the slot of a file: its icon, its name and a note on its size.
fn file_row(mount: &mut Mount<'_>, index: Memo<usize>) -> ElementId {
    let runtime = mount.runtime();
    let name = runtime.memo(move |runtime| format!("File {}", runtime.get(index)));
    let note = runtime.memo(move |runtime| format!("{} KB", runtime.get(index) * 4));
    mount
        .element()
        .children(|mount| {
            [
                mount
                    .icon(FILE_ICON)
                    .inline(Declaration::Width(pixels(ICON_SIDE)))
                    .inline(Declaration::Height(pixels(ICON_SIDE)))
                    .id(),
                mount.text(name).id(),
                mount.text(note).id(),
            ]
        })
        .id()
}

/// A list of a hundred thousand files in a view 300 pixels wide, inside an element that hears
/// the presses of Space the list lets through. The list has a menu for its rows, and no slot
/// names a door for it.
struct Files {
    stage: Stage,
    view: ElementId,
    viewport: ElementId,
    /// The element that holds the row slots.
    rows: ElementId,
    opened: Rc<RefCell<Vec<usize>>>,
    spaces_heard_around: Rc<Cell<usize>>,
}

impl Files {
    /// The list in a viewport `rows_in_view` rows high, after the frame that measures the
    /// viewport and the frame whose slots follow it.
    fn new(rows_in_view: usize) -> Self {
        let mut stage = Stage::new();
        let opened = Rc::new(RefCell::new(Vec::new()));
        let spaces_heard_around = Rc::new(Cell::new(0));
        let list_opened = Rc::clone(&opened);
        let spaces = Rc::clone(&spaces_heard_around);
        let open_row = stage.runtime.signal(None);
        let around = stage.mount(move |mount| {
            let menu = RowMenu::new(open_row, |_, _| vec![MenuCommand::new("Show in Finder").into()]);
            mount
                .element()
                .on_event(move |_, event| match event {
                    ElementEvent::Key(key) if key.key == Key::Space && key.phase == KeyPhase::Pressed => {
                        spaces.set(spaces.get() + 1);
                        Propagation::Stop
                    }
                    _ => Propagation::Continue,
                })
                .children(|mount| {
                    let view = RowList::new(ROWS, ROW_HEIGHT, file_row)
                        .on_open(move |_, index| list_opened.borrow_mut().push(index))
                        .row_menu(menu)
                        .label("Files")
                        .mount(mount);
                    mount
                        .build(view)
                        .inline(Declaration::Width(pixels(300.0)))
                        .inline(Declaration::Height(pixels(rows_in_view as f32 * ROW_HEIGHT)));
                    [view]
                })
                .id()
        });
        stage.frame();
        stage.frame();
        let view = stage.children(around)[0];
        let viewport = stage.children(view)[0];
        let rows = stage.children(viewport)[0];
        Self {
            stage,
            view,
            viewport,
            rows,
            opened,
            spaces_heard_around,
        }
    }

    fn slots(&self) -> Vec<ElementId> {
        self.stage.children(self.rows)
    }

    /// The element the application built in the slot.
    fn content_of(&self, slot: ElementId) -> ElementId {
        self.stage.children(slot)[0]
    }

    /// The name and the note the slot shows.
    fn texts_of(&self, slot: ElementId) -> [String; 2] {
        let tree = self.stage.tree();
        let children = tree.children(self.content_of(slot));
        [tree.text(children[1]).to_owned(), tree.text(children[2]).to_owned()]
    }

    /// The index of the row the slot shows, read from its name.
    fn row_of(&self, slot: ElementId) -> usize {
        let [name, _] = self.texts_of(slot);
        name.trim_start_matches("File ")
            .parse()
            .expect("a slot shows the name of a file")
    }

    /// The slot that shows the row.
    fn slot_of_row(&self, index: usize) -> ElementId {
        self.slots()
            .into_iter()
            .find(|slot| self.row_of(*slot) == index)
            .unwrap_or_else(|| panic!("a slot shows row {index}"))
    }

    /// The content of the slot that shows the row.
    fn content_of_row(&self, index: usize) -> ElementId {
        self.content_of(self.slot_of_row(index))
    }

    /// The rows whose content carries the ring of the keyboard.
    fn ringed_rows(&self) -> Vec<usize> {
        let tree = self.stage.tree();
        self.slots()
            .into_iter()
            .filter(|slot| tree.states(self.content_of(*slot)).contains(States::FOCUS_VISIBLE))
            .map(|slot| self.row_of(slot))
            .collect()
    }

    /// Whether the slot of the row stands whole in the viewport.
    fn is_in_view(&self, index: usize) -> bool {
        let tree = self.stage.tree();
        let viewport = tree.surface_box(self.viewport);
        let row = tree.surface_box(self.slot_of_row(index));
        row.y >= viewport.y - 0.5 && row.bottom() <= viewport.bottom() + 0.5
    }

    /// The elements of the list, the list among them.
    fn elements(&self) -> Vec<ElementId> {
        let tree = self.stage.tree();
        let mut elements = Vec::new();
        let mut pending = vec![self.view];
        while let Some(element) = pending.pop() {
            elements.push(element);
            pending.extend(tree.children(element));
        }
        elements
    }

    fn checked_elements(&self) -> usize {
        let tree = self.stage.tree();
        self.elements()
            .into_iter()
            .filter(|element| tree.states(*element).contains(States::CHECKED))
            .count()
    }

    /// Presses the key and runs the frames that show what it did: one that scrolls the row into
    /// view and one whose slots follow the scroll.
    fn press(&mut self, key: Key) -> bool {
        let was_used = self.stage.press_key(key, Modifiers::NONE);
        self.settle();
        was_used
    }

    fn click_row(&mut self, index: usize) {
        let content = self.content_of_row(index);
        self.stage.click(content);
        self.settle();
    }

    /// The second press and release of a double click over the row.
    fn second_click_on_row(&mut self, index: usize) {
        let at = self.stage.middle_of(self.content_of_row(index));
        let button = PointerButton::Primary;
        let surface = self.stage.surface;
        self.stage
            .pointer_on(surface, PointerInputKind::Pressed { button, click_count: 2 }, at);
        self.stage
            .pointer_on(surface, PointerInputKind::Released { button, click_count: 2 }, at);
        self.settle();
    }

    fn settle(&mut self) {
        self.stage.frame();
        self.stage.frame();
    }
}

#[test]
fn a_hundred_thousand_rows_have_elements_for_the_rows_in_view_and_the_overscan_alone() {
    let files = Files::new(40);

    assert_eq!(
        files.slots().len(),
        40 + OVERSCAN,
        "forty rows in view and the overscan"
    );
    assert!(
        files.elements().len() < (40 + OVERSCAN) * 5 + 16,
        "{} elements",
        files.elements().len()
    );
    assert_eq!(
        files.stage.tree().border_box(files.rows).height.to_bits(),
        (ROWS as f32 * ROW_HEIGHT).to_bits(),
        "the content is as long as every row"
    );
    assert!((0..40).all(|index| files.is_in_view(index)));
}

#[test]
fn a_slot_with_an_icon_and_two_texts_shows_the_row_it_moves_to_after_a_scroll() {
    let mut files = Files::new(10);
    let slots = files.slots();
    assert_eq!(slots.len(), FIRST_POOL);
    assert_eq!(files.texts_of(slots[0]), ["File 0", "0 KB"]);

    files
        .stage
        .surfaces
        .surface_mut(files.stage.surface)
        .scroll_input(&ScrollInput {
            position: Point { x: 100.0, y: 100.0 },
            delta: Point { x: 0.0, y: ROW_HEIGHT },
            phase: ScrollPhase::Discrete,
        });
    files.stage.frame();

    assert_eq!(files.slots(), slots, "every slot stays");
    assert_eq!(
        files.texts_of(slots[0]),
        ["File 32", "128 KB"],
        "the slot of the row that left the view shows the row that came into it"
    );
    assert_eq!(
        files.texts_of(slots[1]),
        ["File 1", "4 KB"],
        "the other slots keep their rows"
    );
    assert!(files.is_in_view(1) && files.is_in_view(10), "rows 1 to 10 are in view");
    let painted_icons = files
        .stage
        .tree()
        .display_list()
        .items()
        .iter()
        .filter(|item| matches!(item, DisplayItem::Icon { icon, .. } if *icon == FILE_ICON))
        .count();
    assert!(painted_icons >= 10, "every row in view shows its icon: {painted_icons}");
}

#[test]
fn every_key_moves_the_keyboard_row_and_keeps_it_in_view() {
    let mut files = Files::new(10);
    assert!(files.press(Key::Tab), "Tab gives the list the focus");
    assert_eq!(files.stage.tree().focused(), Some(files.viewport));
    assert_eq!(files.ringed_rows(), [0]);

    for (key, row) in [
        (Key::ArrowDown, 1),
        (Key::ArrowDown, 2),
        (Key::ArrowUp, 1),
        (Key::PageDown, 10),
        (Key::PageDown, 19),
        (Key::PageUp, 10),
        (Key::End, ROWS - 1),
        (Key::ArrowDown, ROWS - 1),
        (Key::PageUp, ROWS - 10),
        (Key::Home, 0),
        (Key::ArrowUp, 0),
    ] {
        assert!(files.press(key), "the list uses {key:?}");
        assert_eq!(files.ringed_rows(), [row], "{key:?} moves the keyboard row to {row}");
        assert!(files.is_in_view(row), "{key:?} keeps row {row} in view");
    }
}

#[test]
fn a_press_and_return_open_the_row_and_no_row_is_ever_checked() {
    let mut files = Files::new(10);
    let accessibility_tree_roles = [
        files.stage.accessible_node(files.viewport).role(),
        files.stage.accessible_node(files.content_of_row(0)).role(),
    ];
    assert_eq!(
        accessibility_tree_roles,
        [AccessibleRole::List, AccessibleRole::ListItem],
        "the list offers no choice"
    );

    files.click_row(3);
    files.second_click_on_row(3);
    assert_eq!(
        *files.opened.borrow(),
        [3],
        "the second click of a double click opens nothing again"
    );
    files.press(Key::Enter);
    files.press(Key::ArrowDown);
    files.press(Key::Enter);
    files.stage.accessibility_click(files.content_of_row(6));

    assert_eq!(
        *files.opened.borrow(),
        [3, 3, 4, 6],
        "a press opens its row, Return the keyboard row, and so does an assistive technology"
    );
    assert_eq!(files.checked_elements(), 0, "no row is checked");
}

#[test]
fn the_ring_shows_after_a_tab_and_a_key_and_not_after_a_press_of_the_pointer() {
    let mut files = Files::new(10);
    files.press(Key::Tab);
    assert_eq!(files.ringed_rows(), [0], "a Tab rings the keyboard row");

    files.click_row(2);
    assert_eq!(files.stage.tree().focused(), Some(files.viewport));
    assert!(
        files.ringed_rows().is_empty(),
        "a press keeps the focus and drops the ring"
    );

    files.press(Key::ArrowDown);
    assert_eq!(
        files.ringed_rows(),
        [3],
        "a key brings the ring back on the row after the pressed one"
    );
}

#[test]
fn space_goes_on_to_the_elements_around_the_list() {
    let mut files = Files::new(10);
    files.press(Key::Tab);

    assert!(files.press(Key::Space), "an element around the list uses Space");
    assert_eq!(files.spaces_heard_around.get(), 1);
    assert!(files.opened.borrow().is_empty(), "Space opens nothing");
    assert_eq!(files.ringed_rows(), [0], "Space moves nothing");
}
