# Rules

The kit does not guard against a mistake of the application with a quiet fallback. Where a type
can refuse a call that has no meaning, the call does not compile; where it cannot, the call
panics, and the doc comment of the item says when under `# Panics`. This chapter gathers what an
application meets first.

## What a caller must keep

- **The main thread.** `Application::new` is called on it, and everything of the kit stays on it:
  `Application` and the signal graph are not `Send`. Work on another thread hands its result back
  to the main thread before it writes a signal.
- **The windows.** A `Window` closes when it is dropped. The application keeps every window it
  wants on screen.
- **The pictures.** A picture lives while a `Picture` of it does: the application keeps one for
  every picture it shows ([Pictures](pictures.md#who-holds-a-picture)).
- **The video streams.** A stream lives while its `VideoStream` does, and a paused source that
  changed tells the kit through `VideoStream::source_changed`
  ([Pictures](pictures.md#videos)).
- **A source that returns at once.** The kit asks a `VideoSource` for its frame in the middle of
  a frame of the screen, with the state of the application borrowed: `frame_at` and
  `is_running` return at once, call nothing of the `Application` and drop no `VideoStream`.
- **Nothing that touches a window in the middle of an event.** A handler writes signals. It does
  not open or drop a window and does not switch themes: it hands that to `Application::defer`
  ([An application](application.md#defer-what-a-handler-cannot-do-at-once)).
- **No flush.** The kit runs the effects at the start of every frame; an application never calls
  `Runtime::flush`.
- **A handle only while its node lives.** A signal, memo or effect created in a component goes
  with what the component built ([Signals](signals.md#who-owns-a-node)).
- **The stylesheets of the kit first.** A style sheet of an application is compiled by
  `generate_application`, which puts the stylesheets of the kit before those of the application.
  `Application::new` refuses a style sheet that does not hold every class of the kit where the
  components look for it.
- **Every token of the kit.** The tokens file of an application defines them all.
- **A size for what scrolls.** A `List`, a `Tree`, a `Table` and a `ScrollView` scroll inside
  the box their style gives them, and a `SplitView` fills the box it is put in: the application
  gives each a height.
- **An accessible name.** A component that shows no text of its own is given a `label`.

## What panics

| Where | When |
|---|---|
| `Application::new` | Called from a thread other than the main one. |
| `Application::open_window`, `Application::set_themes` | Called while the application tells a handler of an event. |
| `Application::image_status` | The id names no picture the application added. |
| `BgraPixels::new` | A side is zero, or the bytes are not `width × height × 4`. |
| `Window::with_tree`, `Window::frame_image` | The button of the frame closed the window: its surface is gone. |
| A frame of a window | An effect keeps waking itself: it writes a signal it reads. |
| A frame of a window | A `VideoSource` called into the `Application` or dropped a `VideoStream`. |
| `VideoStream::source_changed` | Called by a source. |
| A use of a `Signal`, `Memo` or `Effect` | The scope that owned its node was disposed. |
| A read of a memo | The memo reads its own value while computing it. |
| `Runtime::flush` | Called from inside an effect. |
| `Slider::range` | The range holds one number or none, or the step does not move forward. |
| `ElementBuilder::accessible_name` and the other `accessible_…` methods | The element has no accessible role yet. |

## What does not compile

A component that chooses among options mounts only once it has one. `RadioGroup::new`,
`SegmentedControl::new`, `Select::new`, `Tabs::new` and `Sidebar::new` give the component in the
state `NoOptions`; the first `option`, `segment`, `tab` or `item` turns it into `WithOptions`,
and `mount` belongs to that state alone. A heading of a sidebar keeps the state it finds. A loop
that adds the options takes the first one before it, as the type changes with it.

```rust
use morok::components::view::Mount;
use morok::components::{RadioGroup, SegmentedControl, Select, Sidebar, SidebarItem, Tabs};
use morok::core::ElementId;

fn radio_group_with_options(mount: &mut Mount<'_>) -> ElementId {
    let quality = mount.runtime().signal(0);
    RadioGroup::new(quality).option(0, "Draft").mount(mount)
}

fn segmented_control_with_options(mount: &mut Mount<'_>) -> ElementId {
    let view = mount.runtime().signal(0);
    SegmentedControl::new(view).segment(0, "Treemap").mount(mount)
}

fn select_with_options(mount: &mut Mount<'_>) -> ElementId {
    let sorting = mount.runtime().signal(0);
    Select::new(sorting).option(0, "By name").mount(mount)
}

fn tabs_with_options(mount: &mut Mount<'_>) -> ElementId {
    let tab = mount.runtime().signal(0);
    Tabs::new(tab).tab(0, "General").mount(mount)
}

fn sidebar_with_options(mount: &mut Mount<'_>) -> ElementId {
    let place = mount.runtime().signal(0);
    Sidebar::new(place).heading("MAILBOXES").item(SidebarItem::new(0, "Inbox")).mount(mount)
}
```

Each of them without its option does not compile:

```rust,compile_fail
use morok::components::RadioGroup;
use morok::components::view::Mount;
use morok::core::ElementId;

fn radio_group_without_options(mount: &mut Mount<'_>) -> ElementId {
    let quality = mount.runtime().signal(0);
    RadioGroup::new(quality).mount(mount)
}
```

```rust,compile_fail
use morok::components::SegmentedControl;
use morok::components::view::Mount;
use morok::core::ElementId;

fn segmented_control_without_options(mount: &mut Mount<'_>) -> ElementId {
    let view = mount.runtime().signal(0);
    SegmentedControl::new(view).mount(mount)
}
```

```rust,compile_fail
use morok::components::Select;
use morok::components::view::Mount;
use morok::core::ElementId;

fn select_without_options(mount: &mut Mount<'_>) -> ElementId {
    let sorting = mount.runtime().signal(0);
    Select::new(sorting).mount(mount)
}
```

```rust,compile_fail
use morok::components::Tabs;
use morok::components::view::Mount;
use morok::core::ElementId;

fn tabs_without_options(mount: &mut Mount<'_>) -> ElementId {
    let tab = mount.runtime().signal(0);
    Tabs::new(tab).mount(mount)
}
```

```rust,compile_fail
use morok::components::Sidebar;
use morok::components::view::Mount;
use morok::core::ElementId;

fn sidebar_without_options(mount: &mut Mount<'_>) -> ElementId {
    let place = mount.runtime().signal(0);
    Sidebar::new(place).heading("MAILBOXES").mount(mount)
}
```

A split view mounts once it has the pane that takes the room the others leave, and takes one
such pane alone. `SplitView::new` gives the view in the state `NoFlexiblePane`; `flexible`
belongs to that state and turns it into `WithFlexiblePane`, and `mount` belongs to that state
alone. `pane` adds a `SplitPane::sized` in either state, so the panes stand in the order of the
calls. Every `SplitPane` has a length of its own, so every one of them may fold.

```rust
use morok::components::view::Mount;
use morok::components::{SplitPane, SplitView};
use morok::core::ElementId;

fn split_view_with_a_flexible_pane(mount: &mut Mount<'_>) -> ElementId {
    let sidebar_width = mount.runtime().signal(200.0_f32);
    let is_sidebar_folded = mount.runtime().signal(false);
    SplitView::new()
        .pane(
            SplitPane::sized(sidebar_width, 120.0..=320.0, |mount| mount.text("Places").id())
                .collapsible(is_sidebar_folded),
        )
        .flexible(|mount| mount.text("Files").id())
        .mount(mount)
}
```

A view without the flexible pane, a view with two, and a flexible pane that folds do not compile:

```rust,compile_fail
use morok::components::view::Mount;
use morok::components::{SplitPane, SplitView};
use morok::core::ElementId;

fn split_view_without_a_flexible_pane(mount: &mut Mount<'_>) -> ElementId {
    let sidebar_width = mount.runtime().signal(200.0_f32);
    SplitView::new()
        .pane(SplitPane::sized(sidebar_width, 120.0..=320.0, |mount| mount.text("Places").id()))
        .mount(mount)
}
```

```rust,compile_fail
use morok::components::SplitView;
use morok::components::view::Mount;
use morok::core::ElementId;

fn split_view_with_two_flexible_panes(mount: &mut Mount<'_>) -> ElementId {
    SplitView::new()
        .flexible(|mount| mount.text("Files").id())
        .flexible(|mount| mount.text("Preview").id())
        .mount(mount)
}
```

```rust,compile_fail
use morok::components::SplitView;
use morok::components::view::Mount;
use morok::core::ElementId;

fn split_view_with_a_folding_flexible_pane(mount: &mut Mount<'_>) -> ElementId {
    let is_files_folded = mount.runtime().signal(false);
    SplitView::new()
        .flexible(|mount| mount.text("Files").id())
        .collapsible(is_files_folded)
        .mount(mount)
}
```

Only a command of a menu is chosen and says what choosing it leads to. `MenuCommand` is that
line: `on_choose` and `note` belong to it alone, and it enters a list of `MenuItem`s with
`.into()`. `MenuItem::submenu` and `MenuItem::separator` give the lines nobody chooses, and they
take neither.

```rust
use morok::components::view::Mount;
use morok::components::{Button, Menu, MenuCommand, MenuItem};
use morok::core::ElementId;

fn menu_with_a_command(mount: &mut Mount<'_>) -> ElementId {
    let is_open = mount.runtime().signal(false);
    let chosen = mount.runtime().signal(String::new());
    let more = Button::new("More").mount(mount);
    let trash = MenuCommand::new("Move to Trash")
        .note("Items in the Trash are deleted after 30 days.")
        .on_choose(move |runtime| runtime.set(chosen, String::from("trash")));
    let export = MenuItem::submenu("Export", vec![MenuCommand::new("PDF").into()]);
    Menu::new(is_open, vec![export, MenuItem::separator(), trash.into()]).attach(mount, more);
    more
}
```

A handler or a note on a submenu or on a separator does not compile:

```rust,compile_fail
use morok::components::view::{Mount, Surfaces};
use morok::components::{Button, Menu, MenuCommand, MenuItem};
use morok::core::ElementId;
use morok::reactive::Runtime;

fn handler_on_a_submenu(mount: &mut Mount<'_>) -> ElementId {
    let is_open = mount.runtime().signal(false);
    let more = Button::new("More").mount(mount);
    let export = MenuItem::submenu("Export", vec![MenuCommand::new("PDF").into()])
        .on_choose(|_runtime: &mut Runtime<Surfaces>| {});
    Menu::new(is_open, vec![export]).attach(mount, more);
    more
}
```

```rust,compile_fail
use morok::components::view::{Mount, Surfaces};
use morok::components::{Button, Menu, MenuCommand, MenuItem};
use morok::core::ElementId;
use morok::reactive::Runtime;

fn note_on_a_submenu(mount: &mut Mount<'_>) -> ElementId {
    let is_open = mount.runtime().signal(false);
    let more = Button::new("More").mount(mount);
    let export = MenuItem::submenu("Export", vec![MenuCommand::new("PDF").into()])
        .note("Saves a copy in another format.");
    Menu::new(is_open, vec![export]).attach(mount, more);
    more
}
```

```rust,compile_fail
use morok::components::view::{Mount, Surfaces};
use morok::components::{Button, Menu, MenuCommand, MenuItem};
use morok::core::ElementId;
use morok::reactive::Runtime;

fn handler_on_a_separator(mount: &mut Mount<'_>) -> ElementId {
    let is_open = mount.runtime().signal(false);
    let more = Button::new("More").mount(mount);
    let separator = MenuItem::separator().on_choose(|_runtime: &mut Runtime<Surfaces>| {});
    Menu::new(is_open, vec![MenuCommand::new("Duplicate").into(), separator]).attach(mount, more);
    more
}
```

```rust,compile_fail
use morok::components::view::{Mount, Surfaces};
use morok::components::{Button, Menu, MenuCommand, MenuItem};
use morok::core::ElementId;
use morok::reactive::Runtime;

fn note_on_a_separator(mount: &mut Mount<'_>) -> ElementId {
    let is_open = mount.runtime().signal(false);
    let more = Button::new("More").mount(mount);
    let separator = MenuItem::separator().note("Groups the commands below.");
    Menu::new(is_open, vec![MenuCommand::new("Duplicate").into(), separator]).attach(mount, more);
    more
}
```

Only text the user edits shows a placeholder while it is empty. `Mount::text_input` and
`Mount::text_area` take it as they create the element, and the builder of an element has no
call for it.

```rust
use morok::components::view::Mount;
use morok::core::ElementId;

fn text_input_with_a_placeholder(mount: &mut Mount<'_>) -> ElementId {
    mount.text_input("Name").id()
}
```

A placeholder on an element that edits no text does not compile:

```rust,compile_fail
use morok::components::view::Mount;
use morok::core::ElementId;

fn placeholder_on_a_plain_element(mount: &mut Mount<'_>) -> ElementId {
    mount.element().placeholder("Name").id()
}
```

## What is refused at build time

A stylesheet outside the subset, a token of the wrong kind, a token of the kit left out of the
tokens file: each fails the build with a diagnostic, never the running application
([Styles](styles.md#what-the-compiler-refuses-and-what-it-says)).

## What fails without a panic

- `Application::new` returns `ApplicationError::Renderer` when Metal cannot give the renderer
  what it needs.
- `Application::new` returns `ApplicationError::KitClassOutOfPlace`, with the name of the class,
  when the style sheet was not compiled with the stylesheets of the kit first: a popover, a menu
  or the list of a select would have found no class of the kit where the components look for it.
- A picture whose bytes no decoder reads shows its box alone; `Application::image_status` answers
  `ImageStatus::Unreadable`.
- An element that shows a picture the application let go shows its box alone;
  `Application::image_status` answers `ImageStatus::Released`.
- A pixel buffer that is not 32-bit BGRA on an `IOSurface` is refused where it enters the kit:
  `VideoFrame::new` returns an `UnsupportedFrame` that names its pixel format or says it has no
  surface.
- A video whose stream was dropped, or whose source gave no frame yet, shows its box alone.
- A handler that answers `Propagation::Continue` to every event uses none: the event goes on to
  the element around it.
