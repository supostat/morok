---
name: window-test
description: >
  Write or change a window test of the MOROK kit — a test target with `harness = false` that
  opens real windows (crates/catalog, crates/morok, crates/platform, crates/bench) — or find
  out why a window gate fails on the front, the display or the frames. Covers how the test gets
  on screen without taking the front from the user, how its events reach the window, how it
  reads overlays, and what to do with a red window gate.
---

# Window tests of the kit

A window test runs while the user works in other applications. Everything below keeps it steady
there. Each rule names the test or the function it stands on; a rule marked **not checked** has
no run behind it yet.

## The shape

- A target of its own: `[[test]]` with `name` and `harness = false` in the crate's `Cargo.toml`
  (`crates/catalog/Cargo.toml` holds `wire_main_path`, `wire_frame_run`, `wire_media`).
- `mod support;` at the top, a `main` that takes `MainThreadMarker::new()` and returns
  `ExitCode`.
- `Expectations` collects what did not hold and `report(<test name>)` prints it at the end, so
  one run checks everything it can.
- Time passes through the run loop of the main thread — `Application::run_for` (a stage's
  `settle`), or `support::run_main_loop` in `crates/platform/tests` — never through a sleep of
  the thread.
- Test support lives per crate in `tests/support/mod.rs`, shared by the crate's test binaries
  (hence its `#![allow(dead_code)]`). The two support modules this skill names differ: the
  catalog's in `crates/catalog/tests/support/mod.rs`, the kit facade's in
  `crates/morok/tests/support/mod.rs`. A test of one crate that needs a function of the other
  takes the same function into its own support module, as `bring_to_front` is in both.

## Finding the window

- In `crates/catalog`: `Catalog::launch(page)` opens the window; `window_titled(main_thread,
  WINDOW_TITLE)` finds it, and a second window by its own title. `WINDOW_TITLE` and
  `WINDOW_SIZE` come from `morok_catalog` (`crates/catalog/src/catalog.rs`). When the window is
  missing, the test reports «the catalog opens its window» and returns, as `wire_media` does.
- In `crates/morok`: `EventSource::for_the_window(main_thread, size)` takes the only window of
  the application; with several windows a test finds each by its title among the visible windows
  of `NSApplication`, as `native_window` in `multiple_windows.rs` does.

## Getting on screen

A test takes every row its scenario needs, after its windows have opened:

| The scenario needs | Do | Stands on |
|---|---|---|
| the menu bar, the key window or the blur | `bring_to_front(main_thread)` and expect it to return `true` | `multiple_windows.rs` |
| keys into the focused element: Tab, the arrows, Home, End, Return (`press(KeyStroke)`) | `raise_without_activating(&window)`; the keys need no front | `wire_desktop.rs` |
| letters typed into a text field (`type_letters`) | `bring_to_front` as above — **not checked** whether typing needs it | `wire_main_path.rs` |
| the pointer to carry something into another window | raise both windows for that scenario and let them sink after (below), and `bring_to_front` as above — **not checked** whether a drag needs it | `wire_main_path.rs` |
| none of the above | `raise_without_activating(&window)` | `wire_media`, `wire_frame_run` |

- `raise_without_activating` (catalog support) puts the window on `NSFloatingWindowLevel`, joins
  it to every space and to the spaces of full screen windows, and orders it in front without
  activating the application. The window stays raised until the test ends; nothing lowers it.
  Observed: `wire_frame_run` and `wire_media` printed «every expectation holds» while
  `lsappinfo front` answered «Ghostty», and `lsappinfo front` right after a passing run of
  `wire_media` answered «Google Chrome».
- Keys go the same way: `press` gives each to the window with `sendEvent`, so they need no front
  either. Observed: the first run of `wire_desktop` failed on «the catalog comes to the front for
  the keys: the system kept another application in front» and on nothing else, while Tab, ↓, End
  and Return reached the focused list and met every expectation; with `raise_without_activating`
  it printed «wire desktop: every expectation holds».
- An overlay is a child window ordered above its parent
  (`crates/platform/src/overlay/shown_overlay.rs`), so it goes with a raised window: the tooltip
  of `wire_frame_run` opens, sits under its button and closes without the front.
- Never make the front an expectation of a scenario that does not need it. The system decides
  activation: run 07a42806 escalated when both attempts of `wire_media` failed on «the catalog
  comes to the front… the system kept another application in front» and on nothing else.
- Why the front for the menu bar, the key window and the blur: without it, the menu bar of
  `multiple_windows` stayed ["File"] after `makeKeyWindow` and the row under the blurred window
  came out flat. `bring_to_front` hands the application the `AppKitDefined` events until it is
  active, because `run_for` hands it none. A test that needs the keyboard in a given window
  makes that window key with `makeKeyWindow()` on its `NSWindow`, as `multiple_windows.rs` does.
- A drag into another window: the kit finds the target by the hit test of the window server,
  among the windows of every application — with Chrome over the zone, the pointer hit Chrome's
  window until the windows were raised. `place_second_window_over_the_first` in
  `wire_main_path.rs` puts the first window at the left of the main screen and the second over
  the right half of the first, puts both on `NSFloatingWindowLevel` with
  `orderFrontRegardless()`, and makes the second key; `let_windows_sink` puts both back on
  `NSNormalWindowLevel` after the drag. That test drags under `bring_to_front`; no drag has run
  without it, so a drag keeps it until a run shows otherwise. `window_hit` in
  `wire_main_path.rs` names the window under a point when such a check misses.
- These three functions live in `wire_main_path.rs`. A second test that needs them moves them
  into the catalog's support module, so that one way stays; it never copies them.

## Events

Both support modules make the events `AppKit` would and give them to a window with
`window.sendEvent`, except where noted. The two `EventSource` types differ:

| Action | catalog `EventSource` | morok `EventSource` |
|---|---|---|
| make one | `for_window(window, WINDOW_SIZE)` | `for_the_window(main_thread, size)`, `for_window(window, size)` |
| click | `click(at)` | `click(at)` |
| button down / up | `button_down(at)`, `button_up(at)` | `press(at)`, `release(at)` |
| move with the button down | `drag_to(at)` | `drag_to(at)` |
| a drag the system takes over | — | `drag_and_release(main_thread, from, to)`: the release goes into the queue of the application with `postEvent_atStart`, because a drag of the system that began on the way takes the events of the queue |
| move without a button | `move_to(at)` — to `mouseMoved` of the surface view, as its tracking area hands moves on | — |
| wheel | `scroll_down(main_thread, at, pixels)` — to `scrollWheel` of the surface view; an event of Core Graphics belongs to no window and `AppKit` reads its location as a point of the window it is given to, so the location is set to the point of the window, flipped as the screen is | — |
| secondary click | — | `secondary_click(at)` |
| a key | `press(KeyStroke)`, `type_letters(letters)` | `press_key(key_code, characters)` |

`press` means a key in the catalog's support and the primary button in the facade's.

A drag from one catalog window into another goes through the `EventSource` of the window it
starts in: `button_down` on the picture, `drag_to` beside it, `drag_to` the point
`source.same_place_as(&target, zone_middle)` gives — the point of the source's surface that lies
on screen where the zone of the target lies — and `button_up` there
(`drag_pictures_from_the_first_window_to_the_second` in `wire_main_path.rs`; `AppKit` sends
such moves to the window the press began in). Every point of a surface turns on the size given
to its `EventSource`: `wire_main_path` gives both windows of the catalog `WINDOW_SIZE`, and a
window of another size needs its own.

## Reading what happened

- Overlay windows in the catalog: `visible_windows(main_thread)` minus the window titled
  `WINDOW_TITLE` (catalog support).
- Where an overlay lies: the frame of its element in accessibility (`AccessibleElement::frame`,
  catalog support), never the frame of its `NSWindow` — the window is the whole surface of the
  overlay, with a margin for its shadow (`wire_frame_run`).
- The pixels the screen shows along a row, with or without the windows under a window:
  `screen_row` (facade support), as `multiple_windows.rs` reads the blur.

## The display

`CADisplayLink` does not tick while the display is off, and a window test without frames fails
on everything. Run window tests and window gates under `caffeinate -d -u`: `-u` alone woke the
display once and let it go dark again two minutes later.

## A red window gate

- Red on a check the phase did not change: run the same tests on HEAD, unchanged, first. Red on
  HEAD is a bug of its own — `/mneme:fix` in a run of its own, then a new run of the spec — not
  a retry of the phase (run 3b276f1c escalated on a system menu check that failed on HEAD too).
- Red on the front alone («the system kept another application in front»): the scenario either
  needs the front, and the test keeps `bring_to_front`, or it does not, and it moves to
  `raise_without_activating`.
- A note or a comment about the failure states only what a run printed or a line shows; a cause
  nobody observed is marked as not checked.
