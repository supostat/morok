# An application

## From an empty crate to a window

The manifest names one dependency, the facade. Under a git dependency cargo checks the whole
repository of the kit out, so the guide and the catalog travel with it.

```toml
[dependencies]
morok = { git = "https://github.com/supostat/morok" }
```

The smallest application creates an `Application` with the style tables of the kit, opens a
window on a component and runs the event loop:

```rust,no_run
use morok::components::Button;
use morok::core::Size;
use morok::{Application, ApplicationError, Styles, TitleBar, WindowOptions};

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    let options = WindowOptions {
        title: String::from("Hello"),
        content_size: Size {
            width: 480.0,
            height: 320.0,
        },
        blur_behind: false,
        title_bar: TitleBar::Standard,
    };
    let _window = application.open_window(&options, |mount| Button::new("Press me").mount(mount));
    application.run();
    Ok(())
}
```

- `Application::new` is called on the main thread; it fails with an `ApplicationError`: `Renderer`
  when Metal cannot give the renderer what it needs, `KitClassOutOfPlace` when the style sheet
  does not hold the classes of the kit where the components look for them.
- `open_window` calls the component once and makes the element it returns the child of the root
  of the tree of the window. It returns a `Window`: **the window is on screen until that value is
  dropped**, so the application keeps it — here in a binding that lives as long as `main`.
- `content_size` is the size of the surface inside the frame of the window, in CSS pixels.
- `run` returns when the application quits.

The component is any `FnOnce(&mut Mount<'_>) -> ElementId`: a closure, as above, or a function of
the application. [Elements](elements.md) tells what it does with the `Mount`.

## Styles of its own

`Styles::of_kit()` holds the stylesheets of the components under the base theme of the kit, and
nothing else: an application built on it lays its own elements out with inline declarations
([Elements](elements.md#inline-declarations)) and gives its window a background and a font through
its outermost element ([Elements](elements.md#the-outermost-element-of-a-window)). An application with classes and tokens of its own
compiles them at build time. The catalog is the example to copy; its parts are:

| Part | In the catalog | What it does |
|---|---|---|
| The manifest | `crates/catalog/Cargo.toml` | `morok` as the dependency, `morok-components` and `morok-css` as build-dependencies. |
| The build script | `crates/catalog/build.rs` | Hands the tokens and the stylesheets of the kit, as `morok_components::KIT_TOKENS` and `morok_components::STYLESHEETS`, with the files of the application to `morok_css::build_script::generate_application`. |
| The tokens file | `crates/catalog/tokens/base.css` | Defines **every** token of the kit, under both color schemes, and may add tokens of its own. A token of the kit left out is the diagnostic `--x is not defined`. The canonical file to start from is `design/system/tokens.css`. |
| The stylesheets | `crates/catalog/styles` | Every `.css` file of the directory, compiled after the stylesheets of the kit. |
| Other values of the tokens | `crates/catalog/tokens/ember.css` | Optional: a file that gives exactly the tokens of the tokens file other values, for an application that switches themes. |
| The generated tables | `crates/catalog/src/styles.rs`, `crates/catalog/src/tokens.rs`, `crates/catalog/src/ember.rs` | Each includes one file of `OUT_DIR`: `styles.rs` declares `CLASSES` and `STYLE_SHEET`; `tokens.rs` declares `TOKENS`, `LIGHT` and `DARK`; `themes/ember.rs`, named after the file of the other values, declares `LIGHT` and `DARK`. |
| The styles of the application | `crates/catalog/src/catalog.rs` | The function `styles` builds `Styles { style_sheet: STYLE_SHEET, light: LIGHT, dark: DARK }` and hands it to `Application::new`. |
| The classes in use | `crates/catalog/src/page_layout.rs` | `CLASSES.page` is the class `.page` of `crates/catalog/styles/pages.css`: a class name in kebab case becomes a field in snake case. |

A build fails when the compiler refuses a stylesheet, with a diagnostic for every refusal that
names the file, the line and the column. [Styles](styles.md) tells what a stylesheet may hold.

The stylesheets of the kit are compiled first, in the order of the kit, so the classes of the kit
keep the IDs its components know them by. `generate_application` keeps that order, and
`Application::new` refuses a style sheet that breaks it with `ApplicationError::KitClassOutOfPlace`,
naming the first class of the kit it does not hold in place.

## Themes and appearance

A window follows the appearance of the system: it shows the `light` table of the `Styles` under
the light color scheme and the `dark` one under the dark. Two calls change that while the
application runs:

- `Application::set_appearance` shows the application in `Appearance::Light` or
  `Appearance::Dark`, or lets it follow the system again with `Appearance::System`.
- `Application::set_themes` restyles every window with other values of the tokens: the `LIGHT`
  and `DARK` tables generated from a file of other values. The style sheet stays as it is.

```rust,no_run
use morok::{Appearance, Application, ApplicationError, Styles};

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    application.set_appearance(Appearance::Dark);
    let kit = Styles::of_kit();
    application.set_themes(kit.light, kit.dark);
    application.run();
    Ok(())
}
```

The catalog switches both from its toolbar: `crates/catalog/src/catalog.rs`, the function
`follow_settings`.

## Several windows

Every `open_window` gives a window with a tree of its own. The windows share one signal graph, so
one signal may be shown in several of them: a write to it changes them all.

- The application keeps every `Window`; dropping one closes it.
- The button of the frame closes a window too. `Window::on_closed` names what runs after that, and
  `Window::is_open` tells whether the window is still open. Everything mounted in a closed window
  is gone: its elements, and the signals and effects its components created.
- `Window::set_content_size`, `Window::viewport`, `Window::frame_image` and `Window::with_tree`
  reach the window from outside.
- `Window::set_content_min_size` keeps the user from making the surface smaller than a size, in
  CSS pixels, when they resize the window by its frame.

## What the user sees of a window

`Window::visibility` tells what the user sees of an open window: `WindowVisibility::Shown`,
`Miniaturized` when it is in the Dock, or `Hidden` when the application is hidden, by ⌘H or by a
command of the system. A window behind the windows of another application, or on another
desktop, is `Shown`. `Window::on_visibility_changed` names what runs once that changes: on a
later turn of the run loop, once for every change; a second call takes the place of the first.
A window minimised before the application was hidden is `Hidden` while the application is, and
`Miniaturized` once it is shown again.

Closing is no visibility. The handler does not hear of it, and `visibility` panics once the
frame closed the window: `is_open` and `on_closed` tell of that. An application that pauses its
work while its window is out of sight reads both:

```rust,no_run
use morok::{Window, WindowVisibility};

fn is_in_sight(window: &Window) -> bool {
    window.is_open() && window.visibility() == WindowVisibility::Shown
}
```

The window test `crates/morok/tests/window_visibility.rs` minimises a window, hides and shows the
application, and closes a window by the button of its frame.

## A title bar over the content

`WindowOptions::title_bar` says where the title bar of a window lies. `TitleBar::Standard` puts it
above the surface, with the title of the window in it. `TitleBar::UnderContent` lays it over the
top of the surface, transparent, without the title and without the line under it: the surface
takes the whole window, so `content_size` is the size of the window, and the buttons of the
window stay where the system puts them.

```rust,no_run
use morok::core::Size;
use morok::{TitleBar, WindowOptions};

fn main_window_options() -> WindowOptions {
    WindowOptions {
        title: String::from("Notes"),
        content_size: Size {
            width: 960.0,
            height: 640.0,
        },
        blur_behind: true,
        title_bar: TitleBar::UnderContent,
    }
}
```

- `Window::title_bar_height` is the height of the band at the top of the surface that the title
  bar covers, in CSS pixels, and 0 under `Standard`. The application keeps its controls out of
  the band: the buttons of the window lie over it.
- A click in the band: in the window test `crates/morok/tests/title_bar.rs` a click in the middle
  of a band 32 pixels high reached the surface at the point it was given, and the window stayed
  where it was. The test gives the window the event itself, as every window test of the kit
  does; whether a press of the user there moves the window instead was not checked.

## Panels

A panel is a window without a frame over the windows of every application, where the application
puts it: a search field, a palette of commands, a note taken in passing, an indicator.
`Application::open_panel` opens one on a component, as `open_window` opens a window, and returns a
`Panel` that is on screen until it is dropped: nothing else closes it, and it is never minimised.

- `PanelOptions::top_left` is a point of the desktop, measured from the top left corner of the
  main display with `y` growing downwards, and the panel opens at the nearest whole point;
  `content_size` is the size of its surface in CSS pixels, taken in whole points.
- `PanelLevel::Floating` stands over the windows of every application; `AboveFloating` over
  floating panels too, for an indicator that must stay in sight.
- `PanelSpaces::EveryDesktop` keeps the panel on every desktop; `CurrentDesktop` on the one it
  opened on. Either way it shows over an application in full screen and is left out when the
  user cycles through the windows from the keyboard.
- The panel takes the keyboard at once and leaves the application as active or inactive as it
  was: the application the user works in keeps the front and the menu bar while they type into
  the panel.
- It shows only what its surface draws: no background, frame or shadow of the system. The
  outermost element gives it its background and its corners.
- `Panel::on_focus_lost` names what runs once another panel or window, or another application,
  took the keyboard: on a later turn of the run loop, where the handler may drop the panel.
  Dropping the panel does not run it.
- `Panel::move_to`, `Panel::set_content_size`, `Panel::viewport` and `Panel::with_tree` reach the
  panel from outside; a new size keeps its top left corner where it is.

The kit tells where the displays are, and the application decides where its panel goes.
`Application::displays` gives every `Display`, the main one first: its `frame`, the `visible` part
the menu bar and the Dock leave, its `scale`, and whether it `has_pointer`. A search panel that
opens near the top of the display the user works on, and closes once they turn elsewhere:

```rust,no_run
use std::cell::RefCell;
use std::rc::Rc;

use morok::components::TextField;
use morok::core::{Point, Size};
use morok::reactive::Signal;
use morok::{Application, Panel, PanelLevel, PanelOptions, PanelSpaces};

const SEARCH_SIZE: Size = Size {
    width: 560.0,
    height: 64.0,
};

fn show_search(application: &Application, search: &Rc<RefCell<Option<Panel>>>, query: Signal<String>) {
    let Some(display) = application.displays().into_iter().find(|display| display.has_pointer) else {
        return;
    };
    let options = PanelOptions {
        content_size: SEARCH_SIZE,
        top_left: Point {
            x: display.visible.x + (display.visible.width - SEARCH_SIZE.width) / 2.0,
            y: display.visible.y + display.visible.height / 5.0,
        },
        level: PanelLevel::Floating,
        spaces: PanelSpaces::EveryDesktop,
    };
    let panel = application.open_panel(&options, |mount| TextField::new(query).placeholder("Search").mount(mount));
    let closing = Rc::clone(search);
    panel.on_focus_lost(move || drop(closing.borrow_mut().take()));
    *search.borrow_mut() = Some(panel);
}
```

A handler of a component opens a panel through [`defer`](#defer-what-a-handler-cannot-do-at-once),
as it opens a window. The window test `crates/morok/tests/panel_windows.rs` opens two panels, types
into the first, moves and resizes it, and drops the second while it has the keyboard.

The page Presence of the catalog opens such a search panel, leaves the Dock for the status item
and the panel it opens under itself, and opens a window under its title bar:
`crates/catalog/src/pages/presence_page.rs`, with what it opens in
`crates/catalog/src/presence.rs`. The window test `crates/catalog/tests/wire_presence.rs` takes
every one of these steps.

## The status item

`Application::show_status_item` puts an item of the application into the menu bar of the system:
an icon the application took with `add_icon`, then a title beside it, such as the time a timer
counts. It returns a `StatusItem` that stays in the bar until it is dropped.

- The system draws the icon in the colour of the bar, light or dark, and pressed: the kit hands
  it over as a template of 18 points, and only its alpha counts.
- `StatusItem::set_icon` and `StatusItem::set_title` change what the item shows; an empty title
  leaves the icon alone.
- `StatusItem::on_click` names what runs once the user clicked the item, on a later turn of the
  run loop.
- `StatusItem::set_menu` gives the item a menu of the system built from lines of
  `morok::core::NativeMenuItem`: a click shows it in place of running `on_click`, and
  `StatusItem::on_menu_command` names what runs with the `id` of the line chosen. `None` takes
  the menu away.
- `StatusItem::frame` tells where the item lies, in points of the desktop as `Display` measures
  them: along the bar where its button lies, and down to the bottom of the menu bar of its
  display. A panel whose top left corner is the bottom left corner of the frame opens under the
  item, below the menu bar.

The application decides what a click opens. An item with a timer that opens a panel under itself
on a click, and closes it on the next; the handler holds the item by a `Weak` link, since the
item holds the handler:

```rust,no_run
use std::cell::RefCell;
use std::rc::Rc;

use morok::components::Button;
use morok::core::{IconId, Point, Size};
use morok::{Application, Panel, PanelLevel, PanelOptions, PanelSpaces, StatusItem};

const TIMER_PANEL_SIZE: Size = Size {
    width: 280.0,
    height: 120.0,
};

fn show_timer(application: &Application, icon: IconId) -> Rc<StatusItem> {
    let item = Rc::new(application.show_status_item(icon, "25:00"));
    let shown: Rc<RefCell<Option<Panel>>> = Rc::default();
    let opening = application.clone();
    let placed_under = Rc::downgrade(&item);
    item.on_click(move || {
        if shown.borrow_mut().take().is_some() {
            return;
        }
        let Some(item) = placed_under.upgrade() else {
            return;
        };
        let frame = item.frame();
        let options = PanelOptions {
            content_size: TIMER_PANEL_SIZE,
            top_left: Point {
                x: frame.x,
                y: frame.y + frame.height,
            },
            level: PanelLevel::Floating,
            spaces: PanelSpaces::EveryDesktop,
        };
        let panel = opening.open_panel(&options, |mount| Button::new("Stop the timer").mount(mount));
        *shown.borrow_mut() = Some(panel);
    });
    item
}
```

In the runs of the window test on macOS 26.1, while an application in full screen was in front,
the system kept the window of the button above the top of the screen and off the active desktop;
on a desktop without one it was not checked. So `frame` takes from that window only the place
along the bar, and the band from the display. The window test
`crates/morok/tests/status_item.rs` finds that window among the windows of the application and
the button in it: it reads the template icon and the title, sends the action of the button as a
click does, checks `set_icon`, `set_title` and the frame, and sees the button go once the item is
dropped. How the icon looks in a light and in a dark bar, and the menu a click shows, a person
accepts on the page `Presence` of the catalog.

## The lock of the screen

`Application::is_screen_locked` tells whether the screen of the session the application runs in
is locked: while the system shows its lock window, and while the user switched to another
session. Sleep and a dark display count only when the system locks the screen with them. A
process outside a session of the window server, such as one started over ssh, reads as locked
from the start.
`Application::on_screen_lock_changed` names what runs once the screen locks or unlocks, told
whether it is locked now: on a later turn of the run loop, once for every change; a second call
takes the place of the first.

The kit tells what happens to the windows and to the screen; when the application counts itself
out of sight is its own rule. An application with one window that pauses while the user cannot
see it puts the facts together:

```rust,no_run
use morok::{Application, Window, WindowVisibility};

fn is_out_of_sight(application: &Application, window: &Window) -> bool {
    application.is_screen_locked() || !window.is_open() || window.visibility() != WindowVisibility::Shown
}
```

No test locks the screen of the person at work: the window test
`crates/morok/tests/application_lifecycle.rs` checks only that the screen of the session it runs
in reads as unlocked.

## The last window and the Dock icon

An application runs on after its last window closes: only the line of its menu that quits it
ends it ([below](#the-line-that-quits)). While none of its windows is visible, a click on its
icon in the Dock calls the handler `Application::on_reopen` names, and the application opens its
window again there. The handler runs while no window handles an event, so it may open one in
place. A minimised window comes back by itself, without the handler.

```rust,no_run
use std::cell::RefCell;
use std::rc::Rc;

use morok::components::Button;
use morok::core::Size;
use morok::{Application, ApplicationError, Styles, Window, TitleBar, WindowOptions};

fn open_main_window(application: &Application) -> Window {
    let options = WindowOptions {
        title: String::from("Files"),
        content_size: Size {
            width: 760.0,
            height: 560.0,
        },
        blur_behind: false,
        title_bar: TitleBar::Standard,
    };
    let window = application.open_window(&options, |mount| Button::new("Open").mount(mount));
    window.set_content_min_size(Size {
        width: 720.0,
        height: 520.0,
    });
    window
}

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    let main_window = Rc::new(RefCell::new(Some(open_main_window(&application))));

    let reopening = application.clone();
    let reopened = Rc::clone(&main_window);
    application.on_reopen(move || {
        let mut main_window = reopened.borrow_mut();
        if !main_window.as_ref().is_some_and(Window::is_open) {
            *main_window = Some(open_main_window(&reopening));
        }
    });
    application.run();
    Ok(())
}
```

A second call of `on_reopen` takes the place of the handler named before. The window test
`crates/morok/tests/application_lifecycle.rs` closes the only window, checks the application runs
on, and sends the event of the Dock to its own process.

An application that lives in its status item leaves the Dock while it has no window to show.
`Application::set_dock_presence` switches it: `DockPresence::MenuBarOnly` takes away its icon in
the Dock and its menu bar, and `DockPresence::Shown` gives them back. Its windows stay open across
the switch. In the menu bar alone the application is not active, so a window it opens there stays
behind the windows of other applications: `Application::activate` asks the system to bring it to
the front, and the system decides whether and when it does. An application that leaves the Dock
once its main window closes, and comes back with it:

```rust,no_run
use morok::{Application, DockPresence, Window};

fn leave_the_dock_once_closed(application: &Application, main_window: &Window) {
    let leaving = application.clone();
    main_window.on_closed(move || leaving.set_dock_presence(DockPresence::MenuBarOnly));
}

fn come_back_to_the_dock(application: &Application) {
    application.set_dock_presence(DockPresence::Shown);
    application.activate();
}
```

The window test `crates/morok/tests/dock_presence.rs` switches the application to the menu bar
alone and back, checks the policy of the system each time and the window it keeps open, and
prints what `activate` did: in its runs the application stayed inactive, so whether it comes to
the front a person accepts on the page `Presence` of the catalog.

## The line that quits

The kit puts one line into the menu the system titles with the name of the application: the line
that quits it, with ⌘Q. It reads "Quit" and the name of the process until the application names
it with `Application::set_quit_title`. The title is whole, because the order of words is the
application's language: an application in German names it "Dateien beenden". The menu bar shown
now takes the title at once, and every bar after it; a second call takes the place of the first.
⌘Q quits the application whatever the line reads. The title of the menu itself is not the kit's:
the system gives it.

## `defer`: what a handler cannot do at once

A handler of a component runs in the middle of an event. There a window can be neither opened nor
dropped, and the themes cannot be switched: `open_window` and `set_themes` panic. A handler hands
such work to `Application::defer`, which runs it once the event is over. `Application` is a
handle: a clone of it goes into the handler.

```rust,no_run
use std::cell::RefCell;
use std::rc::Rc;

use morok::components::Button;
use morok::core::Size;
use morok::{Application, ApplicationError, Styles, Window, TitleBar, WindowOptions};

fn options(title: &str) -> WindowOptions {
    WindowOptions {
        title: title.to_owned(),
        content_size: Size {
            width: 360.0,
            height: 240.0,
        },
        blur_behind: false,
        title_bar: TitleBar::Standard,
    }
}

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    let windows: Rc<RefCell<Vec<Window>>> = Rc::default();

    let opening = application.clone();
    let opened = Rc::clone(&windows);
    let first = application.open_window(&options("First"), move |mount| {
        Button::new("Open another window")
            .on_press(move |_| {
                let application = opening.clone();
                let opened = Rc::clone(&opened);
                opening.defer(move || {
                    let window = application.open_window(&options("Another"), |mount| {
                        Button::new("Nothing to do here").mount(mount)
                    });
                    opened.borrow_mut().push(window);
                });
            })
            .mount(mount)
    });
    windows.borrow_mut().push(first);
    application.run();
    Ok(())
}
```

The tree of a window holds its handlers, and this handler holds the windows: a cycle that keeps
them all until the process ends. That is right for an application that runs until it quits. One
that must let go of its windows earlier gives its handlers a `Weak` link instead, as the catalog
does with `CatalogLink` in `crates/catalog/src/catalog.rs`.

## Reaching the signals from outside

`Application::update` hands the signal graph to code that is no component: to create the signals
several windows share before any of them opens, or to write a signal from a timer or a callback
of the application. What a write changes shows in the next frame. [Signals](signals.md) has the
example.

## Work from other threads and by time

`Application` lives on the main thread. A thread of the application hands its results there
through a `MainSender`: `Application::main_sender` takes the receiver, and every message a thread
sends is handed to it on the main thread, on a later turn of the run loop. The receiver writes the
message into the signals as `update` does, and what it changes shows in the next frame. The
messages of one thread arrive in the order it sent them. A sender is `Clone`, `Send` and `Sync`;
it does not keep the application, and a message that arrives after the application is gone is
dropped.

Work by time runs on the main thread too, while no event is handled:

- `Application::after` runs work once a delay has passed.
- `Application::every` runs work again and again, each interval counted from the end of the run
  before, so the time the work takes delays the runs after it.

Both return a `Timer`: the work runs only while the value lives, and dropping it cancels every
run still to come. The work of a timer is a plain closure; one that changes signals calls `update`.

```rust,no_run
use std::thread;
use std::time::Duration;

use morok::{Application, ApplicationError, Styles};

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    let files = application.update(|runtime| runtime.signal(Vec::<String>::new()));
    let ticks = application.update(|runtime| runtime.signal(0_u64));

    let sender = application.main_sender(move |runtime, name: String| {
        runtime.update(files, |files| files.push(name));
    });
    thread::spawn(move || {
        for index in 0..3 {
            sender.send(format!("file {index}"));
        }
    });

    let counting = application.clone();
    let _clock = application.every(Duration::from_secs(1), move || {
        counting.update(|runtime| runtime.update(ticks, |ticks| *ticks += 1));
    });
    application.run();
    Ok(())
}
```

The test `crates/morok/tests/main_thread_work.rs` sends from three threads at once and checks the
order, the delays and the cancelling.
