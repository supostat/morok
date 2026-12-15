# Components

The components of the kit are in `morok::components`. Every one is built the same way:

1. `new` takes what the component cannot do without — most often the signal it shows.
2. Methods chained after it, each taking the component by value, give it the rest: `label`,
   `placeholder`, `disabled`, `on_press`.
3. `mount(mount)` builds its elements and returns the outermost as an `ElementId`, which the
   application gives its parent among the children `children` builds, like any element of its
   own.

```rust
use morok::components::view::Mount;
use morok::components::{Button, TextField};
use morok::core::ElementId;

fn sign_in(mount: &mut Mount<'_>) -> ElementId {
    let name = mount.runtime().signal(String::new());
    let is_nameless = mount.runtime().memo(move |runtime| runtime.get(name).is_empty());

    mount
        .element()
        .children(|mount| {
            [
                TextField::new(name).placeholder("Name").label("Name").mount(mount),
                Button::new("Sign in")
                    .primary()
                    .disabled(is_nameless)
                    .on_press(move |runtime| runtime.set(name, String::new()))
                    .mount(mount),
            ]
        })
        .id()
}
```

Three rules hold for all of them:

- **A component that shows a value shows a signal and writes it back.** `TextField::new(name)`
  shows what `name` holds and writes what the user types to it; a write to `name` from anywhere
  else changes the field. There is no separate "on change": whatever needs the value reads the
  signal, in a memo or an effect.
- **`label` is what an assistive technology calls the component.** A component whose text names
  it already — a `Button`, a `Checkbox` — takes its label in `new`; one that shows no name of its
  own takes it through `label`.
- **A handler is given the signal graph**, `&mut Runtime<Surfaces>`, and writes signals.

Every component answers the pointer, the keyboard and an assistive technology; its doc comment
says how. The pages named below are in `crates/catalog/src/pages`.

## Buttons

`buttons_page.rs`.

| Component | Built with |
|---|---|
| `Button` | `Button::new(label)`, then `primary()`, `disabled(is_disabled)`, `on_press(handler)`. |
| `IconButton` | `IconButton::new(icon, label)`: an icon of `KitIcon` in place of a text. `toggled(is_on)` makes it a toggle that flips a `Signal<bool>`. |

## Text fields

`text_fields_page.rs`. Each edits a `Signal<String>`.

| Component | Built with |
|---|---|
| `TextField` | `TextField::new(value)`: one line. `placeholder`, `label`, `disabled`, `invalid(is_invalid)`, `on_submit(handler)` for Return. |
| `SearchField` | `SearchField::new(query)`: one line in a rounded box with a magnifier. `placeholder`, `label`, `disabled`, `on_submit`. |
| `TextArea` | `TextArea::new(value)`: lines that wrap and scroll. `placeholder`, `label`, `disabled`, `invalid`. |

## Controls

`controls_page.rs`.

| Component | Built with |
|---|---|
| `Checkbox` | `Checkbox::new(is_checked, label)` over a `Signal<bool>`. |
| `Switch` | `Switch::new(is_on, label)` over a `Signal<bool>`. |
| `RadioGroup` | `RadioGroup::new(selected)` over a `Signal<Value>`, then an `option(value, label)` for every radio button. |
| `SegmentedControl` | `SegmentedControl::new(selected)` over a `Signal<Value>`, then a `segment(value, label)` for every segment. |
| `Slider` | `Slider::new(value)` over a `Signal<f64>`, from zero to one in hundredths; `range(range, step)` gives it other numbers. |
| `ProgressBar` | `ProgressBar::determinate(done)`, from zero to one, or `ProgressBar::indeterminate()`. |
| `Spinner` | `Spinner::new()`. |

The value a `RadioGroup`, a `SegmentedControl`, a `Select`, `Tabs` or a `Sidebar` chooses is any
type that is `Clone + PartialEq`: most often an enum of the application.

```rust
use morok::components::view::Mount;
use morok::components::{RadioGroup, Slider, Switch};
use morok::core::ElementId;

#[derive(Clone, Copy, PartialEq)]
enum Quality {
    Draft,
    Final,
}

fn export_settings(mount: &mut Mount<'_>) -> ElementId {
    let quality = mount.runtime().signal(Quality::Draft);
    let scale = mount.runtime().signal(1.0);
    let keeps_metadata = mount.runtime().signal(true);

    mount
        .element()
        .children(|mount| {
            [
                RadioGroup::new(quality)
                    .option(Quality::Draft, "Draft")
                    .option(Quality::Final, "Final")
                    .label("Quality")
                    .mount(mount),
                Slider::new(scale).range(0.5..=4.0, 0.5).label("Scale").mount(mount),
                Switch::new(keeps_metadata, "Keep metadata").mount(mount),
            ]
        })
        .id()
}
```

A group mounts only once it has an option: `mount` belongs to the state `WithOptions` that the
first `option`, `segment`, `tab` or `item` gives, so a `RadioGroup`, a `SegmentedControl`, a
`Select`, `Tabs` or a `Sidebar` without one does not compile. A loop that adds the options takes
the first one before it, as the type changes with it
([Rules](rules.md#what-does-not-compile)).

## Select and combobox

`pickers_page.rs`.

| Component | Built with |
|---|---|
| `Select` | `Select::new(selected)` over a `Signal<Value>`, then an `option(value, name)` for every option. It shows the option whose value the signal holds. |
| `Combobox` | `Combobox::new(value)` over a `Signal<String>`, then an `option(name)` for every option. The text is the user's: it need not name an option. |

Both drop their list down in an overlay of their own; the application opens nothing.

## Collections

`collections_page.rs`, `rows_page.rs` and `table_page.rs`.

| Component | Built with |
|---|---|
| `List` | `List::new(count, label_of, selected)`: `count` rows, `label_of` writes the text of the row of an index into the string it is given, `selected` is a `Signal<Vec<usize>>` of the selected indices. `selection(RowSelection::Multiple)` lets the user select several. |
| `Tree` | `Tree::new(roots, expanded, selected)`: `roots` is a `Vec<TreeItem<Key>>`, `expanded` a `Signal<Vec<Key>>` of the open items, `selected` a `Signal<Option<Key>>`. |
| `Table` | `Table::new(row_count, columns, cell, selected, sort)`: `columns` is a `Signal<Vec<TableColumn<Key>>>` the user resizes and reorders, `cell` writes the text of a cell, `sort` a `Signal<Option<TableSort<Key>>>` the headers write. The application puts its rows in the order the sort asks for. |
| `Tabs` | `Tabs::new(selected)` over a `Signal<Value>`, then a `tab(value, label)` for every tab. What a tab shows is the application's: a `show` that follows the signal. |

A `List`, a `Tree` and a `Table` hold as many rows as there may be — a million in the catalog —
because only the rows in view have elements. That has two consequences:

- **They need a size.** Each is a view that scrolls inside the height its style gives it.
  The catalog sizes them with a rule of its stylesheet, `.page-row > .scroll-view` in
  `crates/catalog/styles/pages.css`; an application without stylesheets gives the element the
  component returned a height with `mount.build(list).inline(…)`.
- **The text of a row is written by its index**, by a function the component calls for the rows
  in view. `label_of` of a `List` is given no signal graph: a list whose rows change with a
  signal is rather a `for_each` over a memo ([Signals](signals.md#a-filtered-list)), which suits
  any list short enough to build whole. `cell` of a `Table` is given the graph, and a cell shows
  its text anew whenever a signal `cell` read changes.

```rust
use std::fmt::Write;

use morok::components::view::Mount;
use morok::components::{List, RowSelection};
use morok::core::ElementId;

fn documents(mount: &mut Mount<'_>) -> ElementId {
    let selected = mount.runtime().signal(vec![0]);
    List::new(
        10_000,
        |row, label| write!(label, "Document {}", row + 1).expect("a string takes what is written to it"),
        selected,
    )
    .selection(RowSelection::Multiple)
    .label("Documents")
    .mount(mount)
}
```

### Rows of the application's own

A `RowList` holds rows the application composes, as many as there may be, and the user opens
them: no row is ever selected. `RowList::new(count, row_height, row)` takes the number of rows,
their height in pixels and `row`, which builds the content of a row slot once and is given a
`Memo<usize>` of the row the slot shows: what the content shows follows the memo as the slot
moves from row to row. The height is the one the stylesheet gives a row, the value of a
`--size-…` token the application keeps the number equal to.

```rust
use morok::components::RowList;
use morok::components::view::Mount;
use morok::core::ElementId;
use morok::reactive::Memo;

fn file_row(mount: &mut Mount<'_>, row: Memo<usize>) -> ElementId {
    let name = mount.runtime().memo(move |runtime| format!("File {}", runtime.get(row) + 1));
    mount.element().children(|mount| [mount.text(name).id()]).id()
}

fn files(mount: &mut Mount<'_>) -> ElementId {
    RowList::new(10_000, 44.0, file_row)
        .on_open(|_runtime, row| println!("open file {}", row + 1))
        .label("Files")
        .mount(mount)
}
```

- `on_open` runs with the index of the row on a press of the row, on Return over the row the
  keyboard is on, and when an assistive technology asks the row for its default action. The
  second click of a double click opens nothing again.
- The list is one tab stop. ↑ and ↓ move the row the keyboard is on by a row, Home and End to
  the first and the last row, Page Up and Page Down by the rows the viewport holds less one, and
  the list scrolls to keep that row in view. Space and every other key go on to the elements
  around the list.
- The row the keyboard is on carries `:focus-visible` while the list has the focus of the
  keyboard: after a Tab, and after a key that follows a press of the pointer. The stylesheet of
  the application draws the ring with a rule of the class of its row, `.file-row:focus-visible`;
  the list draws none of its own.
- The element `row` returns takes the presses of the row and the role of an item of a list: a
  handler of its own on that element gives way to the list's, while an element inside it, a «…»
  button, handles its own presses first.

The page Rows of the catalog, `crates/catalog/src/pages/rows_page.rs`, holds ten thousand tracks
a thread reads and hands to the main thread, each row a glyph of the catalog, a title and a note
set in the font the catalog registers. Its rows take their height, their borders, the opacity and
the letter spacing of the note from tokens, and `.track-row:focus-visible` in
`crates/catalog/styles/pages.css` draws the ring inside the plate of the keyboard row.

A `RowMenu` gives each row of a `RowList` a menu of its own. `RowMenu::new(open_row, commands)`
takes a `Signal<Option<usize>>` of the row whose menu is open and `commands`, which builds the
lines of the menu of a row each time the menu opens for it, so a slot that moved to another row
opens the commands of the row it shows. The content of a slot makes its «…» the door of its row
with `menu.door(mount, element, row)`, which hands back the builder of the element to name the
door, and `RowList::row_menu(menu)` gives the list the menu.

```rust
use morok::components::view::Mount;
use morok::components::{MenuCommand, MenuItem, RowList, RowMenu};
use morok::core::ElementId;
use morok::reactive::{Memo, Signal};

fn device_row(mount: &mut Mount<'_>, row: Memo<usize>, menu: &RowMenu) -> ElementId {
    let name = mount.runtime().memo(move |runtime| format!("Device {}", runtime.get(row) + 1));
    mount
        .element()
        .children(|mount| {
            let door = mount.text("…").id();
            menu.door(mount, door, row).accessible_name("More");
            [mount.text(name).id(), door]
        })
        .id()
}

fn devices(mount: &mut Mount<'_>, open_row: Signal<Option<usize>>) -> ElementId {
    let menu = RowMenu::new(open_row, |_runtime, row| {
        if row == 0 {
            return Vec::new();
        }
        vec![
            MenuCommand::new("Stop").note("Syncing stops until the device starts it again.").into(),
            MenuItem::separator(),
            MenuCommand::new("Unlink").destructive().into(),
        ]
    });
    let doors = menu.clone();
    RowList::new(12, 44.0, move |mount, row| device_row(mount, row, &doors))
        .row_menu(menu)
        .label("Devices")
        .mount(mount)
}
```

- A row has a menu when `commands` gives it lines and its slot shows its door: named with
  `door`, and not hidden by the stylesheet of the application for that row. A row without a menu
  opens nothing by any way, and the signal goes back to `None`: the right button works only on
  the rows that show a «…».
- A press on the door opens the menu under it by its end edge, and a second press closes it.
  The right button on a row opens the menu with its top left corner at the pointer. ⌃Return
  opens the menu of the row the keyboard is on under its door, with its first line highlighted.
- The application opens the menu by writing `Some(row)` to the signal, under the door of that
  row, which is in view after a press or a key, and styles the row whose menu is open with
  `class_when`. Choosing a command, a press outside the menu and Escape write `None`.
- `commands` is asked when the menu is to open for a row, to learn whether the row has lines,
  and again for the lines the menu shows. The door is a button for an assistive technology,
  named as the application names it.

### Rows of any height

A `RowStack` holds rows whose height their content gives them, as many as there may be: the
messages of a chat, the threads of a mailbox. `RowStack::new(items, key, estimated_height, row)`
takes the items, a `Vec` or a signal of one; `key`, which tells an item from the others; the
height in pixels a row counts before it was ever built; and `row`, which builds the row of an
item once, when the item comes near the view. What changes in a row afterwards is carried by the
signals its item holds, as in a `for_each`.

```rust
use morok::components::RowStack;
use morok::components::view::Mount;
use morok::core::ElementId;
use morok::reactive::Signal;

#[derive(Clone)]
struct Message {
    id: u64,
    text: Signal<String>,
}

fn message_row(mount: &mut Mount<'_>, message: &Message) -> ElementId {
    mount.element().children(|mount| [mount.text(message.text).id()]).id()
}

fn chat(mount: &mut Mount<'_>, messages: Signal<Vec<Message>>, shown: Signal<Option<u64>>) -> ElementId {
    RowStack::new(messages, |message: &Message| message.id, 120.0, message_row)
        .follows_end()
        .scroll_to(shown)
        .label("Messages")
        .mount(mount)
}
```

- Only the rows in the view and half a view above and below it have elements, laid out in the
  flow at the width of the view. The others stand as padding: a row as high as it was when it
  was last built, a row never built as the mean of the rows built so far.
- The first row in view stays where it is when rows above it grow, shrink, come or go: when the
  window narrows and the messages wrap into more lines, when a message is added above.
- `follows_end()` opens the list at its last row and keeps it there while the last row grows,
  as an answer that streams in does, for as long as the user leaves the list at its end. A
  scroll away ends the following, and a scroll back to the end starts it again.
- `scroll_to(row)` takes a `Signal<Option<Key>>`: the row of the key written to it stands at the
  top of the view in the next frame, as far as the rows below it reach, and the list writes
  `None` back.
- The list counts a row by its border box, so a row carries no vertical margin: the space
  between rows belongs inside them.
- The thumb of the scroll bar is sized by the estimates for the rows never built and changes as
  they are built. An assistive technology sees the rows that have elements only.
- A scroll that brings no row near the view and takes none away writes nothing to the tree.

The page Feed of the catalog, `crates/catalog/src/pages/feed_page.rs`, holds five hundred threads
beside a feed of two thousand messages, from a line to three hundred lines each; a thread of the
page streams an answer into the last of them word by word. `crates/catalog/styles/feed.css` gives
the rows their room between them as padding.

## The scaffolding of a window

`scaffolding_page.rs`; the window of the catalog itself, `crates/catalog/src/catalog_window.rs`,
puts all of them together.

| Component | Built with |
|---|---|
| `Toolbar` | `Toolbar::new()`, then its parts left to right: `title(text)`, `item(component)` for a control, `spacer()` for the room between. |
| `StatusBar` | `StatusBar::new()`, then `text(text)`, `command(chord, label, on_press)` and `spacer()`. |
| `Sidebar` | `Sidebar::new(selected)` over a `Signal<Value>`, then `heading(text)` and `item(SidebarItem::new(value, label))`; a `SidebarItem` takes an `icon` and a `detail`. |
| `SplitView` | `SplitView::new()`, then the panes in their order: a `pane(SplitPane::sized(length, limits, content))` over a `Signal<f32>` the divider writes for a pane of a length of its own, and one `flexible(content)` for the pane that takes the rest; the view mounts once it has that one. `axis(SplitAxis::Vertical)` stacks the panes. |
| `ScrollView` | `ScrollView::new(content)`: a region whose content scrolls under overlay scroll bars. Whoever uses it gives it its size. |

Where a part is built by a component of the application — the `item` of a `Toolbar`, the content
of a pane of a `SplitView` or a `ScrollView` — it is handed as a closure that the scaffold calls
with its own `Mount`:

```rust
use morok::components::view::Mount;
use morok::components::{IconButton, KitIcon, SplitPane, SplitView, Toolbar};
use morok::core::ElementId;

fn workbench(mount: &mut Mount<'_>) -> ElementId {
    let sidebar_width = mount.runtime().signal(220.0);
    mount
        .element()
        .children(|mount| {
            [
                Toolbar::new()
                    .title("Workbench")
                    .spacer()
                    .item(|mount| IconButton::new(KitIcon::Plus, "New document").mount(mount))
                    .label("Workbench")
                    .mount(mount),
                SplitView::new()
                    .pane(SplitPane::sized(sidebar_width, 160.0..=320.0, |mount| {
                        mount.text("Places").id()
                    }))
                    .flexible(|mount| mount.text("The document").id())
                    .label("Workbench")
                    .mount(mount),
            ]
        })
        .id()
}
```

A `SplitView` fills the box it is put in, so that box needs a height: in the catalog the window
is a column as tall as the surface and the split view grows to fill it, `.catalog-window` and
`.catalog-body` in `crates/catalog/styles/catalog.css`.

## Overlays and pictures

`Popover`, `Tooltip`, `Menu`, `ContextMenu`, `Dialog`, `Sheet` and `ToastStack` are in
[Overlays](overlays.md); `Image`, `Video` and the icons of `KitIcon` in [Pictures](pictures.md).

## A component of the application

A component of an application is a function, as in every example above. One with options is a
struct with a `mount` method, as the components of the kit are; any of them is a model, and
`crates/components/src/button.rs` the shortest. Inside, a component is built of elements, classes
and handlers ([Elements](elements.md)) and of other components.
