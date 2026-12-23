<!--
  SPEC-morok-presence.md — the kinds of window and the presence in the system HEMERA needs on
  MOROK: a floating panel that does not activate the application, a window whose content runs
  under its title bar, a status item in the menu bar, and the switch between the Dock and the
  menu bar alone. 5 phases.

  DECISION BOUNDARY (fan of 2026-12-15, option B chosen on the recommendation): a kind of its own
  for each — `Window` keeps its options and gains a title bar over its content, `Panel` opens by
  `Application::open_panel` with options of its own, `StatusItem` and `DockPresence` belong to
  the application. Rejected: A — fields of `WindowOptions` for every kind: combinations AppKit
  refuses (a title bar without activation; `NonactivatingPanel` exists on `NSPanel` only) are
  writable and refused at run time, against the typed builders; C — the kind as an enum inside
  `WindowOptions` with one `Window` type: `visibility` with the Dock, the minimum size by the
  frame and `on_closed` by the button of the frame mean nothing for a panel, and the shape of all
  24 call sites changes. Taken with the fan: the system draws the status item from a template
  image of a kit icon with a short text beside it; the kit gives the displays and the frame of
  the status item, and the application places its panels. Taken at the review: the Dock is a
  phase of its own, and a test that cannot reach the button of the status item leaves its cases
  to a person rather than to a permission of accessibility.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-nested-children.md`, run 55bcfa50 complete; `wire` = 5e53cc0, the
  head of `main` and of `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: HEMERA (`~/Projects/home/hemera`, read only), a helper for macOS, moves from SwiftUI
  to MOROK: four floating panels, a main window under a transparent title bar, an icon in the menu
  bar that opens a window under itself, and the Dock icon only while the main window is open.
- Today: `WindowOptions` holds `title`, `content_size` and `blur_behind`
  (`crates/platform/src/window_options.rs:5-12`); the style of a window is fixed to
  `Titled | Closable | Miniaturizable | Resizable` (`crates/platform/src/window.rs:55-58`); only
  the overlays open a borderless panel that does not activate
  (`crates/platform/src/overlay/overlay_panel.rs:33`); the activation policy is fixed to `Regular`
  (`crates/platform/src/application.rs:41`); there is no `NSStatusItem`.
- Exists and is not touched: the overlays and `OverlayPanel`; the menu bar built from the
  shortcuts; `on_reopen`, the visibility of a window and the lock of the screen; the budgets of
  `crates/bench/budgets.toml`.
- Out of scope: what HEMERA's panels and window show; a toolbar in the title bar; a menu of the
  status item drawn by the kit (its menu is the system's); the HEMERA repository.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates and no new dependencies. `objc2-app-kit` of `crates/platform` gains the features
  `NSStatusBar`, `NSStatusItem`, `NSStatusBarButton`, `NSButton`, `NSControl`, `NSCell` and
  `NSBitmapImageRep` (all present in 0.3.2).
- `crates/platform`: `TitleBar` (`src/title_bar.rs`), the field `WindowOptions::title_bar`,
  `Window::title_bar_height`; `FloatingPanel`, a subclass of `NSPanel` (`src/floating_panel.rs`);
  `Panel` (`src/panel.rs`) with `PanelOptions`, `PanelLevel`, `PanelSpaces` in files of their own;
  `Display` (`src/display.rs`) and `Application::displays`; `StatusItem` (`src/status_item.rs`);
  `DockPresence` (`src/dock_presence.rs`), `Application::set_dock_presence`,
  `Application::activate`; the handler of the focus lost in `SurfaceView`.
- `crates/morok`: `Application::open_panel` and `Panel` (`src/panel.rs`),
  `Application::show_status_item`, the re-exports; the window tests `tests/panel_windows.rs`,
  `tests/title_bar.rs`, `tests/status_item.rs`, `tests/dock_presence.rs`; the guide
  `docs/application.md` and `docs/index.md`.
- `crates/catalog`: the page `Presence`; the window test `wire_presence`.
- `docs/MOROK-ARCHITECTURE.md` §10 «Windows and the AppKit boundary».

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, say why, and never mention phases, tasks or this spec; `docs/` is English.
- One way: a window with a frame is a `Window`, a window without a frame that the application
  opens is a `Panel`, an overlay stays an overlay, and the menu of a status item is a
  `NativeMenu` the system shows.
- A window without a frame shows only what its surface draws: no background and no shadow of
  the system, as an overlay (`overlay_panel.rs:46-48`).
- Points of the desktop are those of the overlays: from the top left corner of the main display,
  `y` growing downwards (`crates/platform/src/overlay/screen_space.rs:5-8`); `ScreenSpace` stays
  the one conversion.
- The kit gives facts — the displays, the frame of the status item, the focus lost — and the
  application decides where a panel goes and when it closes (corpus note e06af711).
- A handler runs on a later turn of the run loop, once per change, and takes the place of a
  handler named before, as `on_visibility_changed` does.
- Window tests take the front only where AppKit needs it, keep the display awake with
  `caffeinate -d -u`, and follow the project skill `window-test`.

# Knowledge

- **What HEMERA does today** (read only, the files under `~/Projects/home/hemera`):
  - Spotlight and the capture of a note: `[.borderless, .nonactivatingPanel]`, level `.floating`,
    `[.canJoinAllSpaces, .fullScreenAuxiliary, .transient]`, `hidesOnDeactivate = false`,
    `canBecomeKey`, closed in `resignKey` (`App/Sources/Interface/Spotlight/SpotlightPanel.swift:12-48`,
    `App/Sources/Interface/Capture/CapturePanel.swift:11-37`);
  - the palette ⌘K: borderless, `.floating`, `[.fullScreenAuxiliary, .transient]`
    (`App/Sources/Interface/Palette/PalettePanel.swift:10-29`); it activates, but it opens over
    the main window of an application already active, where a panel that does not activate acts
    the same;
  - the dictation: level `.statusBar`, `[.canJoinAllSpaces, .fullScreenAuxiliary, .stationary,
    .ignoresCycle]` (`Packages/Voice/Sources/Voice/Overlay/DictationPanel.swift:13-33`);
  - the place of Spotlight: the display under the pointer, centred in its visible part, near its
    top (`App/Sources/Interface/Spotlight/SpotlightController.swift:80-88`);
  - the main window: `.fullSizeContentView`, a transparent title bar without its separator
    (`App/Sources/Interface/MainWindow/MainWindowChrome.swift:11-15`);
  - the menu bar: `MenuBarExtra` of style `.window`, an icon with a timer beside it while a
    meeting records (`App/Sources/HEMERAApplication.swift:37-42`, `MenuBarLabel`);
  - the Dock: `.regular` and `NSApp.activate()` when the main window shows, `.accessory` when it
    closes (`App/Sources/Interface/ApplicationModel.swift:392-439`).
- **The panel.** `FloatingPanel` is a subclass of `NSPanel` with the style
  `Borderless | NonactivatingPanel`; `canBecomeKeyWindow` is true and `canBecomeMainWindow`
  false; it is not released when closed, not opaque, with a clear background, no shadow,
  `hidesOnDeactivate` false and no animation, as `OverlayPanel` (`overlay_panel.rs:46-51`).
  `PanelLevel::Floating` is `NSFloatingWindowLevel` and `PanelLevel::AboveFloating` is
  `NSStatusWindowLevel`, the level of the dictation. `PanelSpaces::EveryDesktop` is
  `CanJoinAllSpaces | FullScreenAuxiliary | Transient | IgnoresCycle` and
  `PanelSpaces::CurrentDesktop` is `FullScreenAuxiliary | Transient | IgnoresCycle`: a panel shows
  over a full-screen application either way and never takes part in ⌘`.
- **Opening a panel.** `Application::open_panel(&PanelOptions, root) -> Panel` with
  `PanelOptions { content_size, top_left, level, spaces }`; `top_left` is a point of the desktop,
  converted by `ScreenSpace::to_desktop`; the size is in whole points as an overlay's
  (`crates/platform/src/overlay/shown_overlay.rs:131-133`). The panel is ordered front with
  `orderFrontRegardless` and made key with `makeKeyWindow`, and its surface takes the keyboard;
  the application stays as active or inactive as it was. Like `open_window` it panics when called
  while the application tells a handler of an event: a handler opens it through `defer`.
- **What a `Panel` does.** `on_focus_lost`, `move_to(top_left)`, `set_content_size`, `viewport`,
  `frame_statistics` and `with_tree`, as a `Window`; dropping the value closes it. It has no
  `on_closed` and no `visibility`: nothing but the value closes a panel, and it is never
  minimised.
- **The focus lost.** `SurfaceView` already hears `windowDidResignKey:`
  (`crates/platform/src/surface_view.rs:182-185`). The handler of `on_focus_lost` runs on a later
  turn once the panel stopped being the key window: another panel or window took the keyboard,
  or another application did. Dropping the panel does not run it. HEMERA closes its panels there
  (`SpotlightPanel.swift:45-48`).
- **One way to host a surface.** `open_window` builds the surface of a window — theme, frame
  scheduler, clipboard, mount, `HostedSurface` (`crates/morok/src/application.rs:77-105`);
  `open_panel` calls the same function, extracted, never copied. In `crates/platform`,
  `Window::open` and `Panel::open` share the building of the `SurfaceView` and its content.
- **The title bar over the content.** `TitleBar::Standard` is the window of today.
  `TitleBar::UnderContent` adds `FullSizeContentView` to the style and sets
  `titlebarAppearsTransparent`, `titleVisibility = Hidden` and `titlebarSeparatorStyle = None`;
  the surface takes the whole frame, and `content_size` is the size of the whole window.
  `Window::title_bar_height()` is the height of the band at the top of the surface that the title
  bar covers, in CSS pixels: the height of the frame less that of `contentLayoutRect`; 0 under
  `Standard`. The application keeps that band free of controls; the buttons of the window stay
  where the system puts them.
- **Not checked: a click in the band of the title bar.** The title bar and its buttons lie over
  the surface. Whether a click in the band reaches the surface is not known: the test of the
  phase clicks there, and the guide says what it saw.
- **The displays.** `Application::displays() -> Vec<Display>`,
  `Display { frame, visible, scale, has_pointer }`, rectangles in points of the desktop; `visible`
  is `visibleFrame`, without the menu bar and the Dock; `has_pointer` is true for the display
  whose `frame` holds `NSEvent::mouseLocation`; the main display comes first.
- **The status item.** `Application::show_status_item(icon, title) -> StatusItem` makes an item
  of variable length in `NSStatusBar::systemStatusBar()`. Its button shows the icon, then the
  title as plain text (HEMERA puts its timer there). `set_icon`, `set_title`; `frame()` is the
  frame of the button's window in points of the desktop; dropping the value removes the item
  from the bar.
- **The icon of the status item.** The kit icon is rasterized by `IconLibrary::rasterize`
  (`crates/platform/src/media/icon_library.rs:37`) at 18 × 18 points times the backing scale of
  the main display, put in an `NSBitmapImageRep` of an `NSImage` sized 18 × 18 points, and marked
  as a template: the system draws it in the colour of the menu bar, light or dark, and pressed,
  and only its alpha counts.
- **A click and a menu.** With no menu, a click on the item runs the handler of `on_click` on a
  later turn. `set_menu(Some(NativeMenu))` gives the item a menu of the system, built by
  `native_menu::menu_of` (`crates/platform/src/native_menu.rs:39-52`): a click shows it, the line
  chosen runs the handler of `on_menu_command` with its id, and `on_click` is not run. The window
  HEMERA shows under its icon is a `Panel` the application opens below `frame()` on a click.
- **Not checked: the button in a test.** The button lives in a window of class
  `NSStatusBarWindow`; apps commonly filter that class out of `NSApplication::windows`, so it is
  expected there, which the first task of the phase confirms. Found, the test clicks the button
  with `performClick`, reads its image and title, and sees it go when the item is dropped. Not
  found, the test keeps what the value itself gives — `frame()` inside the band of the menu bar
  of a display — and the cases of the button move to the limit below: reaching the menu bar of
  the system through accessibility needs a permission the test binary may not have, and a gate
  must not turn red on a permission. A shown menu runs a tracking loop that would hold the test,
  so the menu on a click is accepted by a person at the boundary of `wire` either way.
- **The Dock.** `set_dock_presence(DockPresence::Shown)` sets the policy `Regular`, and
  `DockPresence::MenuBarOnly` sets `Accessory`: the Dock icon and the menu bar of the application
  go, its windows stay open. `Application::activate()` brings the application to the front with
  `NSApplication::activate`, as HEMERA does after showing its main window: an application in the
  menu bar alone is not active, and a window it opens stays behind those of others until it is.
  A test cannot prove `activate`: `activate()` left the test application inactive (corpus note
  4d249234). A person checks it at the boundary of `wire`.
- **Every `WindowOptions` changes.** The 24 literals of the kit (bench, catalog, the tests of
  `platform` and `morok`, the guide) take `title_bar: TitleBar::Standard`; LARETS takes it at 3
  places when it moves its `rev`.
- **Cases of the panel** (`crates/morok/tests/panel_windows.rs`):
  - opened at `top_left` (200, 150) with 480 × 120: its frame on the desktop is there, and the
    surface is 480 × 120;
  - the application is as active after the opening as before it, and the panel is the key window;
  - `Floating` and `AboveFloating` give their levels; `EveryDesktop` and `CurrentDesktop` give
    their collection behaviours, both with `FullScreenAuxiliary` and `IgnoresCycle`;
  - letters pressed into the panel reach the `TextField` focused in it;
  - a second panel opens: the first is told of the focus lost once, on a later turn;
  - `move_to` and `set_content_size` move and size the frame;
  - the panel draws frames;
  - dropping the panel takes its window off the screen, and its handler does not run;
  - `displays()`: one display has the pointer, the main display comes first at (0, 0), and every
    `visible` lies inside its `frame`.
- **Cases of the title bar** (`crates/morok/tests/title_bar.rs`):
  - `UnderContent`: the surface is as high as the frame, `title_bar_height()` is above 0, and the
    title bar is transparent with its title hidden;
  - `Standard`: the surface is `content_size` and `title_bar_height()` is 0;
  - a click in the band of the title bar: what it reached is recorded, not expected.
- **Cases of the status item** (`crates/morok/tests/status_item.rs`):
  - shown: its button carries a template image of 18 points and the title;
  - `frame()` is the frame of the button's window, inside the top band of a display;
  - a click with no menu runs `on_click` once;
  - `set_icon` and `set_title` change the button;
  - dropping the item takes the button away.
- **Cases of the Dock** (`crates/morok/tests/dock_presence.rs`):
  - `MenuBarOnly` gives the policy `Accessory`, and `Shown` gives `Regular` again;
  - a window open across both switches stays open and shown.
- **The main path** (`crates/catalog/tests/wire_presence.rs`), on the real modules:
  - «Menu bar only» on the page `Presence`: the policy is `Accessory`, and a status item with an
    icon of the kit is in the bar;
  - «Open a panel» opens a panel with a `TextField` at the top centre of the visible part of the
    display with the pointer; letters reach the field;
  - a click on the status item opens a panel whose top left is the bottom left of the item's
    frame, and the first panel loses the focus and closes;
  - «Window under its title» opens a window whose surface begins at the top of its frame;
  - «Back to the Dock»: the policy is `Regular`, and the status item is gone.
- **Limit: what a person accepts at the boundary of `wire`.** Window tests cannot show the
  following, and none of it is passed off as an agent-judged criterion:
  - how the panels look: corners and shadow drawn by the surface;
  - a panel over a full-screen application and on every desktop;
  - a panel on a second display;
  - the icon of the status item in a light and in a dark menu bar, and pressed;
  - the menu of the item on a click;
  - the cases of the button of the status item, when the first task of its phase finds no window
    of it;
  - `activate` on the way back to the Dock;
  - an overlay opened over a panel.
- **HEAD lint.** `cargo xtask check` on HEAD 5e53cc0: exit 0, and the status of the working tree
  the same before and after.

# Gameplan

<!-- 5 phases: the panel first, since the main path opens panels at the status item; the title
     bar, the status item and the Dock after it, each on its own, so that what is not known about
     one does not hold another; the catalog on all four. -->

### Phase 1: panel — a borderless panel that does not activate the application, placed on the desktop and told when it loses the keyboard; the displays

- [ ] `crates/platform`: `PanelOptions`, `PanelLevel`, `PanelSpaces`; `FloatingPanel` as «The
  panel» says; `Panel<Content>` with `open`, `update`, `viewport`, `scale`, `move_to`,
  `set_content_size`, `frame_statistics` and `on_focus_lost`, closed on drop; the building of
  the surface shared with `Window::open`.
- [ ] `crates/platform`: `SurfaceView` runs the handler of the focus lost as «The focus lost»
  says; `Display` and `Application::displays` as «The displays» says.
- [ ] `crates/morok`: the building of a surface extracted from `open_window`;
  `Application::open_panel` and `Panel` as «What a `Panel` does» says; `PanelOptions`,
  `PanelLevel`, `PanelSpaces` and `Display` re-exported.
- [ ] `crates/morok/tests/panel_windows.rs` (`harness = false`, a `[[test]]` in
  `crates/morok/Cargo.toml`): every case of «Cases of the panel».
- [ ] `crates/morok/docs/application.md`: a section «Panels» with an example; rows of `Panel`,
  `PanelOptions` and `Display` in `crates/morok/docs/index.md`; `docs/MOROK-ARCHITECTURE.md` §10
  names the panel beside the window and the overlay.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test panel_windows
```
- A panel opens where it is asked without activating the application, takes the keyboard and is told when it loses it (exit 0).
```timeout=60s
grep -q NonactivatingPanel crates/platform/src/floating_panel.rs
```
- The panel does not activate the application by its style (exit 0).
```timeout=900s
cargo test -p morok --test overlay_windows
```
- The overlays open, sit and close as before (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the public documentation and the guide are clean (exit 0).

### Phase 2: title-bar — a window whose content runs under its title bar (order-only после фазы 1)

- [ ] `crates/platform`: `TitleBar` and `WindowOptions::title_bar`; `Window::open` builds the
  window as «The title bar over the content» says; `Window::title_bar_height`.
- [ ] `crates/morok`: `Window::title_bar_height`; `TitleBar` re-exported.
- [ ] Every `WindowOptions` literal of the workspace takes its `title_bar`, as «Every
  `WindowOptions` changes» says.
- [ ] `crates/morok/tests/title_bar.rs` (`harness = false`): every case of «Cases of the title
  bar».
- [ ] `crates/morok/docs/application.md`: a section «A title bar over the content» with what the
  click in its band reached; the row of `WindowOptions` in `crates/morok/docs/index.md` names
  the title bar.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test title_bar
```
- A window under `UnderContent` has its surface under the title bar, and a `Standard` window is as before (exit 0).
```timeout=60s
grep -q FullSizeContentView crates/platform/src/window.rs
```
- The window runs its content under the title bar by its style (exit 0).
```timeout=900s
cargo test -p morok --test window_visibility
```
- A standard window is still shown, minimised and hidden as before (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the public documentation and the guide are clean (exit 0).

### Phase 3: status-item — an icon of the application in the menu bar, with a click or a menu (order-only после фазы 2)

- [ ] First: whether `NSApplication::windows` lists the window of the button of a status item,
  as «Not checked: the button in a test» says; the test and the limit take the path the answer
  gives, and the guide says which.
- [ ] `crates/platform/Cargo.toml`: the features of «Stack».
- [ ] `crates/platform`: `StatusItem` with `set_icon`, `set_title`, `on_click`, `set_menu`,
  `on_menu_command` and `frame`, removed on drop, as «The status item», «The icon of the status
  item» and «A click and a menu» say.
- [ ] `crates/morok`: `Application::show_status_item`; `StatusItem` re-exported.
- [ ] `crates/morok/tests/status_item.rs` (`harness = false`): every case of «Cases of the status
  item» the path of the first task reaches.
- [ ] `crates/morok/docs/application.md`: a section «The status item»; the row of `StatusItem`
  in `crates/morok/docs/index.md`.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test status_item
```
- A status item shows in the menu bar, gives its frame, and — where the test reaches its button — shows a template icon and its title, runs its click and goes when dropped (exit 0).
```timeout=60s
grep -q NSStatusBar crates/platform/src/status_item.rs
```
- The item lives in the status bar of the system (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the public documentation and the guide are clean (exit 0).

### Phase 4: dock-presence — the switch between the Dock and the menu bar alone, and the activation (order-only после фазы 3)

- [ ] `crates/platform`: `DockPresence`, `Application::set_dock_presence` and
  `Application::activate`, as «The Dock» says.
- [ ] `crates/morok`: `Application::set_dock_presence` and `Application::activate`;
  `DockPresence` re-exported.
- [ ] `crates/morok/tests/dock_presence.rs` (`harness = false`): every case of «Cases of the
  Dock».
- [ ] `crates/morok/docs/application.md`: the section «The last window and the Dock icon» gains
  the switch and `activate`; the row of `DockPresence` in `crates/morok/docs/index.md`.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test dock_presence
```
- The application leaves the Dock for the menu bar and comes back, its windows open (exit 0).
```timeout=60s
grep -q Accessory crates/platform/src/dock_presence.rs
```
- The menu bar alone is the policy of the system for it (exit 0).
```timeout=900s
cargo test -p morok --test application_lifecycle
```
- The application still runs after its last window and still hears the Dock (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the public documentation and the guide are clean (exit 0).

### Phase 5: wire — the catalog shows a panel, a status item, the Dock switch and a window under its title (потребляет фазы 1-4)

- [ ] `crates/catalog`: the page `Presence` with the buttons «Open a panel», «Menu bar only»,
  «Back to the Dock» and «Window under its title», which do what «The main path» says. The
  panels close on the focus lost. The status item exists only between «Menu bar only» and «Back
  to the Dock», so a run of the catalog leaves no icon in the bar.
- [ ] `crates/catalog/tests/wire_presence.rs` (`harness = false`, a `[[test]]` in
  `crates/catalog/Cargo.toml`): every step of «The main path»; the click on the status item
  takes the path phase 3 found.
- [ ] `crates/morok/docs/index.md`: the rows of `Panel`, `StatusItem` and `DockPresence` name the
  page as their use.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-catalog --test wire_presence
```
- A window of the catalog opens panels by a button and by its status item, leaves the Dock and comes back, and opens a window under its title, on the real modules (exit 0).
```timeout=60s
grep -q Presence crates/catalog/src/page.rs
```
- The catalog has the page (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the public documentation and the guide are clean (exit 0).
