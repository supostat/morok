<!--
  SPEC-morok-entry.md — what slice 8б «Вход» of LARETS on the Mac needs from the open API of the
  kit: the facts that tell an application it is off screen, and the menu of a row and the
  dangerous confirmation of the screen «My devices». 6 phases.

  DECISION BOUNDARY (fan of 2026-12-09, option A chosen on the recommendation): the kit hands the
  application facts — what the user sees of a window and whether the screen is locked — and the
  application keeps its own rule of being off screen (LARETS decision М8); one spec closes every
  gap of the slice. Rejected: B — the same facts, with the menus and the layer in a second spec:
  two passes before the plan of one slice, against the order of the protocol (one MOROK spec on
  the gaps of a slice). C — the application listens for the lock of the screen itself through
  objc2: an observer of Foundation on the main thread in every application, and the life of the
  session split between the kit and the application.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-wgpu-probe.md` — its run db3a250e closed, committed as `c116725`,
  pushed to `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: LARETS decisions М8 and М9
  (`/Users/ingvar/Projects/home/larets/docs/GRILL-larets-8-macos.md:127-129`,
  `/Users/ingvar/Projects/home/larets/docs/identity.md:112`) — on the Mac the application is off
  screen when it has no visible window (hidden, minimised to the Dock, closed) or the screen is
  locked, and a visible window behind another program is on screen. The kit hands an application
  `Window::is_open` and `Window::on_closed` only (`crates/morok/src/window.rs:44-55`). The screen
  «My devices» (`/Users/ingvar/Projects/home/larets/design/pages/computer-entry/computer-entry.html:536-597`)
  and the desktop rules (`/Users/ingvar/Projects/home/larets/design/pages/desktop-rules/desktop-rules.html:112`,
  `:145-152`) ask for a menu of a row with a note under its commands, opened by «…», by a press
  of the row, by ⌃Return and by the right button, and for a confirmation whose dangerous answer
  no key presses.
- Out of scope: the LARETS repository (read only); the rule of being off screen, the five minutes
  and the places (the application's); sleep of the Mac and a dark display (not in М8); a value on
  the right of a menu command and the drag of rows (slice 8в); a layer with a field or a list
  (`Dialog::content` holds one already, `crates/components/src/dialog.rs:34-39`); a description of
  elements for assistive technologies; a dangerous answer of `Sheet`.
- Exists and is not touched: `on_closed` and its path; `ContextMenu`; the menu of the system; the
  keys of `RowList` without modifiers; `Dialog::default_action` and `Dialog::cancel_action`.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates.
- `crates/platform`: `WindowVisibility` (`window_visibility.rs`); the part of the surface view that
  follows what the user sees of its window (`surface_view/window_visibility.rs`);
  `ScreenLockWatch` (`screen_lock_watch.rs`, `define_class!`), made and held by `Application`; the
  features `NSDistributedNotificationCenter` of `objc2-foundation` and `CGSession` of
  `objc2-core-graphics`.
- `crates/components`: `MenuItem::note`; `Menu::align_end`; the first line highlighted when the
  keyboard opens a menu; `RowMenu` (`row_menu.rs`) and `RowList::row_menu`;
  `Dialog::destructive_action`; the dangerous look of a button.
- `crates/morok`: `Window::visibility`, `Window::on_visibility_changed`;
  `Application::is_screen_locked`, `Application::on_screen_lock_changed`; exports
  `WindowVisibility` and `RowMenu`; the guide chapters and their rows in
  `crates/morok/docs/index.md`; the test `window_visibility`.
- `crates/catalog`: the page `Devices`; the test `wire_devices`; `secondary_click` in its test
  support.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, and never mention phases, tasks or this spec; `docs/` is English.
- An application reaches everything through the facade `morok`: every new exported name gets a
  row in `crates/morok/docs/index.md` and a doc string.
- Window tests follow `.claude/skills/window-test/SKILL.md`.
- The kit hands facts and leaves rules to the application: no state "off screen" and no clock of
  absence in the kit.
- A handler of a window or of the application runs on a later turn of the run loop, as
  `on_closed` does, and a second call takes the place of the first.
- A state a handler hears is read from AppKit when the notification comes, never counted from
  notifications.
- One way per need: every menu the kit draws is a `MenuPanel`; every modal answer goes through
  `ModalPanel`.

# Knowledge

- **The rule is the application's.** М8 is a decision of the product with rejected rules (the loss
  of activity; the lock and sleep only), so the kit names no "off screen". LARETS, with one
  window, is off screen when its window is closed or not `Shown`, or the screen is locked.
- **A window today.** `SurfaceView` observes `NSWindowWillCloseNotification` and keeps the
  notifications about its own window (`crates/platform/src/surface_view.rs:179-183`, `:831-838`);
  the observers are added at its creation (`:520-563`) and removed in `close` (`:650-664`).
  `window_closed` closes the view, tells the content and runs the handler through
  `main_queue::run_soon` (`:684-690`): a handler may drop the window (note ec16a944) and opens
  windows through `defer` (note c00a7059).
- **What the user sees.** `WindowVisibility` is `Shown`, `Miniaturized` (in the Dock) or `Hidden`
  (hidden with the application, ⌘H). It is read from AppKit when a notification comes:
  `NSApplication::isHidden` gives `Hidden`, else `NSWindow::isMiniaturized` gives `Miniaturized`,
  else `Shown`. A window minimised before ⌘H is `Hidden` while the application is hidden and
  `Miniaturized` after it comes back. The handler hears a change only, on a later turn. Signals:
  `NSWindowDidMiniaturizeNotification` and `NSWindowDidDeminiaturizeNotification` about the own
  window, `NSApplicationDidHideNotification` and `NSApplicationDidUnhideNotification` for every
  window (`objc2-app-kit 0.3.2`: `NSWindow.rs:994`, `:2667`; `NSApplication.rs:534`, `:1823`).
- **Behind another program is on screen.** `NSWindow::occlusionState` calls a window covered by
  other windows not visible, which М8 counts on screen, so it is not read. A window on another
  desktop (Space) stays `Shown` for the same reason.
- **A closed window.** Closing is no visibility: the handler of visibility does not run on it,
  and `visibility()` panics once the frame closed the window, as `with_tree` and `frame_image` do
  (`crates/morok/src/window.rs:57-86`); `is_open` tells that it closed. The doc of `is_open` says
  «on screen» today (`window.rs:44`) and becomes «open».
- **Visibility in a test.** Lifecycle checks run inside the real `Application::run()`, as
  `application_lifecycle` does (`crates/morok/tests/application_lifecycle.rs:309-326`): under
  `run_for` the delegate is not asked (resolved note 2abbe9a2), and whether the notifications of
  minimising come there is not checked. `NSWindow::miniaturize` and `deminiaturize`,
  `NSApplication::hide` and `unhideWithoutActivation` (`NSApplication.rs:511`) drive the test; the
  last keeps the front of the user, and whether it posts `NSApplicationDidUnhideNotification` is
  not checked — if not, the test calls `unhide` and keeps `bring_to_front` for that step. Nothing
  else needs the front: no pixels are read.
- **The lock of the screen.** The kit counts the screen locked while it shows the lock window or
  the session of the user is off the console (a switch to another user). Signals, from general
  knowledge and not checked by a run: the distributed notifications `com.apple.screenIsLocked`
  and `com.apple.screenIsUnlocked` (not documented by Apple);
  `NSWorkspaceSessionDidResignActiveNotification` and
  `NSWorkspaceSessionDidBecomeActiveNotification` (documented, `NSWorkspace.rs:744`). The state at
  start comes from `CGSessionCopyCurrentDictionary` (`objc2-core-graphics 0.3.2`, feature
  `CGSession`): the key `kCGSSessionOnConsoleKey` (the macro `kCGSessionOnConsoleKey` of
  `CGSession.h`) and the key `CGSSessionScreenIsLocked` (not documented). The handler hears a
  change only, on a later turn.
- **What no test can do.** A test cannot lock the screen of the person at work, and a distributed
  notification a test posts reaches every program of the Mac. The kit checks the state at start:
  a gate runs in an unlocked session on the console, so `is_screen_locked()` is false there. The
  transitions are left to the human acceptance at the boundary of `wire`; a switch to another
  user needs a second account of the Mac and stays unchecked without one.
- **Sleep.** М8 names neither sleep of the Mac nor a dark display; with a password after sleep the
  lock comes by itself, so neither is in the kit. For the plan of 8б, from general knowledge and
  not checked: `std::time::Instant` on macOS does not count the time the Mac sleeps, so five
  minutes off screen counted by it can miss a night.
- **A menu line today.** `MenuItem` holds a label, an icon, a chord, a disabled flag and the
  destructive mark (`crates/components/src/menu_item.rs:12-18`); `mount_line` builds the icon, the
  label and the chord or the chevron (`crates/components/src/menu_panel.rs:101-135`); the
  destructive mark is drawn only by a menu the kit draws (`menu_item.rs:75-76`).
- **The note.** `MenuItem::note(text)`: a second line under the label, wrapping, in the colour of a
  secondary text of the theme. Like the destructive mark it is drawn by a menu the kit draws; the
  menu of the system shows the label alone.
- **The note and assistive technologies.** The accessible name of the line stays its label: no
  description travels from an element to the accessibility of the system today (none in
  `crates/core/src/accessibility` nor in `crates/platform/src/accessibility`). Whether VoiceOver
  reads the text of the note inside the line is not checked.
- **Where a menu stands.** `Menu::attach` puts the menu under its anchor by the start edge
  (`crates/components/src/menu.rs:12-16`); `OverlayAlignment::End` exists
  (`crates/core/src/overlay/overlay_alignment.rs:4-11`). `Menu::align_end()` puts it by the end
  edge, as under a «…» at the end of a row (`desktop-rules.html:146`).
- **The first line from the keyboard.** A menu highlights no line when it opens
  (`highlights_first: false`, `menu.rs:76`); only a submenu the keyboard opened does
  (`menu_panel.rs:145-173`). The rule (`desktop-rules.html:147`): a menu the keyboard opened
  highlights its first choosable line. The focus manager keeps the input modality of a surface,
  keyboard or pointer (`crates/core/src/input/focus_manager.rs:37-44`); every menu the kit draws
  reads the modality of the surface of its anchor when it opens, so a press of the pointer, the
  right button included, highlights nothing. How the overlay reaches that modality is not checked.
- **A row and its menu today.** `RowList` hands the content of a slot a `Memo<usize>` of the row it
  shows, and the slot moves from row to row (`crates/components/src/row_list.rs:21-49`); a key
  with modifiers goes on (`row_list.rs:168`), so ⌃Return reaches nothing. `ContextMenu` takes its
  commands once (`crates/components/src/context_menu.rs:37`, `:61-67`), so in a slot it would
  show the commands of the row the slot showed first. The commands of a device differ by row: a
  working device has «Stop» and «Unlink», another «Unlink» only, the current device none
  (`computer-entry.html:540`, `:577-582`).
- **`RowMenu`.** `RowMenu::new(open_row: Signal<Option<usize>>, commands: impl
  Fn(&mut Runtime<Surfaces>, usize) -> Vec<MenuItem>)`, `Clone`: one menu for the rows of a list,
  its commands built for the row each time it opens. `door(mount, element, row)` in the content
  of a slot makes `element` the door of the row of the slot: a press on it opens the menu under it
  by the end edge. A row has a menu when its commands are not empty and its slot shows a door for
  it — named, and laid out, not hidden by the stylesheet of the application for that row. For a
  row without a menu no way opens anything — the door, the right button, ⌃Return, or `open_row`,
  which goes back to `None` — as the right button works only on rows with «…»
  (`desktop-rules.html:146`). `RowList::row_menu(menu)`: the right button on a row opens the menu
  with its top left corner at the point; ⌃Return opens the menu of the keyboard row under its
  door. The application opens it with `open_row` set to `Some(row)`, under the door of that row —
  in view after a press or a key — as a press of a device row does (`computer-entry.html:181`),
  and styles the row whose menu is open with `class_when` (`desktop-rules.html:145`). Choosing a
  command or Escape writes `None`.
- **The dangerous answer.** `Dialog` has two answers: the default, pressed by Return, and the
  cancelling one, pressed by Escape (`crates/components/src/dialog.rs:44-63`,
  `crates/components/src/modal_panel.rs:153-164`); the first focus goes to the default answer,
  else the cancelling one (`modal_panel.rs:137`). The rule (`desktop-rules.html:151-152`): in a
  dangerous confirmation the main answer is the cancelling one, Return and Escape cancel, the
  dangerous button is pressed by the pointer or by Space while it has focus, and the layer opens
  with focus on «Cancel». `Dialog::destructive_action(label, handler)` takes the place of the
  default answer: a button in the colour of danger that no key presses, while Return and Escape
  give the cancelling answer and focus opens on it. A dialog with a dangerous answer and no
  cancelling one could not be left by a key, so `mount` panics on it. `Button` has a primary look
  only (`crates/components/src/button.rs:34`); the dangerous button takes the class `danger` with
  `--color-danger`, as a menu line does (`crates/components/src/menu.css:28-29`).
- **The page of the catalog.** It takes the structure of «My devices», not its texts or look: a
  row 44 px high of a glyph, a name, a note and a «…» (`computer-entry.html:536-544`); the current
  device without «…»; the menu «Stop» with its note, a separator, «Unlink» destructive with its
  note (`:573-582`); the confirmation with «Unlink» dangerous and «Cancel» focused (`:584-588`).
- **What `wire` cannot see.** The wire drives minimising and hiding, but no test locks the screen,
  and whether macOS keeps ⌃Return for itself shows only on a Mac in use (`desktop-rules.html:119`).
  The boundary of `wire` is the human acceptance: the person runs `cargo run -p morok-catalog`,
  opens «Devices», locks the screen with ⌃⌘Q and unlocks it — the log of the page lists both in
  order — and opens a device menu with ⌃Return. The look against the etalon of LARETS is accepted
  in slice 8б.
- **Lint at HEAD.** `cargo xtask check` exits 0 at `c116725` in 6 s; the working tree is unchanged
  before and after the run.

# Gameplan

<!-- 6 phases. The facts of the window and of the screen come first, then the menu line, the menu
of a row and the dangerous answer; the wire assembles them in the catalog as an application
would. -->

### Phase 1: window-visibility — An application hears its window minimised to the Dock, hidden with the application and back on screen, apart from closing

- [ ] `crates/platform`: `WindowVisibility` (`Shown`, `Miniaturized`, `Hidden`); the surface view
  observes the four notifications of Knowledge «What the user sees» from its creation to `close`,
  reads the state from AppKit and runs the handler on a later turn on a change only, in
  `surface_view/window_visibility.rs`.
- [ ] `Window::visibility()` and `Window::on_visibility_changed(handler)` in platform and in the
  facade; a second call takes the place of the first; `visibility` panics after the frame closed
  the window; the doc of `is_open` says «open».
- [ ] `crates/morok/tests/window_visibility.rs` (`harness = false`), inside `Application::run()`:
  two windows open `Shown`; the first minimised → its handler hears `Miniaturized` once, on a
  later turn, and the second hears nothing; back → `Shown`; the application hidden → both hear
  `Hidden`, shown → `Shown`; the first minimised, then the application hidden → `Hidden`, shown →
  `Miniaturized`, back → `Shown`; the button of the frame closes the second → its `on_closed`
  runs and its handler of visibility does not.
- [ ] `crates/morok/docs/application.md`: what the user sees of a window, beside «Several
  windows»; the row of `WindowVisibility` in `crates/morok/docs/index.md`.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test window_visibility
```
- Minimising, hiding and showing reach the handler of the window they concern once each, and closing does not (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 2: screen-lock — An application knows whether the screen is locked and hears it change (order-only после фазы 1)

- [ ] `crates/platform`: `ScreenLockWatch` made and held by `Application`: the state at start from
  `CGSessionCopyCurrentDictionary`, the notifications of Knowledge «The lock of the screen», the
  handler on a later turn on a change only; the features `NSDistributedNotificationCenter` and
  `CGSession`.
- [ ] The facade: `Application::is_screen_locked()` and
  `Application::on_screen_lock_changed(handler)`; a second call takes the place of the first.
- [ ] `crates/morok/tests/application_lifecycle.rs`: the screen of the session the test runs in is
  not locked.
- [ ] `crates/morok/docs/application.md`: the lock of the screen, what counts as locked, and that
  the rule of being off screen is the application's.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test application_lifecycle
```
- The application reads the screen of its session as unlocked at start, and the lifecycle holds (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 3: menu-lines — A command of a menu carries a note, a menu stands by the end of its anchor, and the keyboard opens it on its first line (order-only после фазы 2)

- [ ] `MenuItem::note(text)` and its line, as Knowledge «The note» says, in `menu_panel.rs` and
  `menu.css`.
- [ ] `Menu::align_end()`.
- [ ] Every menu the kit draws highlights its first choosable line when it opens on a surface whose
  modality is the keyboard (Knowledge «The first line from the keyboard»).
- [ ] `crates/components/tests/overlays_behaviour.rs`: a line with a note has two texts and the
  accessible name of its label; a menu with `align_end` ends where its anchor ends; a menu opened
  after a key highlights its first choosable line, a disabled one skipped; opened after a press,
  none.
- [ ] `crates/morok/docs/overlays.md`: the note, the end edge, the first line.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-components --test overlays_behaviour
```
- Notes show under their commands, a menu stands by the end of its anchor, and only the keyboard opens it on its first line (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 4: row-menu — Every row of a list opens its own menu by «…», by the right button, by ⌃Return and by the application (потребляет фазу 3: строку с подписью, правый край и первую строку меню)

- [ ] `crates/components`: `RowMenu` in `row_menu.rs` and `RowList::row_menu`, as Knowledge
  «`RowMenu`» says, on `MenuPanel` and the overlays of `Menu`.
- [ ] `crates/components/tests/row_menu.rs` (an entry in `crates/components/Cargo.toml`): 1 000
  rows whose commands depend on the row — even rows two commands with notes, odd rows one, every
  tenth none, every seventh with its door hidden by a class; a press on the door of row 3 opens
  its commands under the door by its end edge with no line highlighted; after a scroll the same
  slot shows another row and its door opens the commands of that row; the right button on row 5
  opens its commands at the point; ⌃Return on the keyboard row opens under its door with the first
  line highlighted; a row with no commands and a row with its door hidden open nothing by the
  door, the right button, ⌃Return or `open_row`, which goes back to `None`; a list whose slots name
  no door opens nothing by the right button; `open_row` set by the test opens under the door; a
  chosen command runs for its row and writes `None`; Escape writes `None`.
- [ ] `crates/morok/docs/components.md`: `RowMenu` beside `RowList`; its row in
  `crates/morok/docs/index.md`.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-components --test row_menu
```
- Each row opens its own commands by every door, through the real menu panel with its notes, end edge and first line (exit 0).
```timeout=900s
cargo test -p morok-components --test row_list
```
- The rows, keys and ring of the list hold with a menu beside them (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 5: destructive-answer — A confirmation keeps its dangerous answer from Return (order-only после фазы 4)

- [ ] `Dialog::destructive_action(label, handler)` and `ModalPanel`, as Knowledge «The dangerous
  answer» says; the class `danger` of a button in `button.css`.
- [ ] `crates/components/tests/overlays_behaviour.rs`: a dialog with a dangerous answer opens with
  focus on the cancelling one; Return and Escape give the cancelling answer; Tab moves focus to the
  dangerous button and Space runs its handler once; a press of the pointer on it runs it; its
  button carries `danger`; `destructive_action` after `default_action` takes its place; a dialog
  with a default answer keeps Return on it; a dangerous answer without a cancelling one panics on
  mount.
- [ ] `crates/morok/docs/overlays.md`: the dangerous answer.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-components --test overlays_behaviour
```
- Return and Escape cancel a dangerous confirmation, and only the pointer or Space on its button confirms it (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 6: wire — The catalog shows «Devices» assembled from the new API and logs what the user sees of its window (потребляет фазы 1-5)

- [ ] `crates/catalog`: the page `Devices` — a `RowList` of six devices 44 px high, as Knowledge
  «The page of the catalog» says: the current one without a door, working ones with «Stop» and
  «Unlink», the others with «Unlink» alone, notes under both; a press of a row and its «…» open
  its menu through `RowMenu`; «Unlink» opens a `Dialog` with a dangerous answer that removes the
  device; a log on the page lists the changes of `visibility` of the catalog window and of the
  lock of the screen, newest first.
- [ ] `crates/catalog/tests/support/mod.rs`: `secondary_click` taken from
  `crates/morok/tests/support/mod.rs`; ⌃Return as a `KeyStroke` with the control modifier.
- [ ] `crates/catalog/tests/wire_devices.rs` (`harness = false`), the window raised without
  activation: a press on a working row opens its two commands with their notes under its «…» by
  the end edge; Escape closes them; Tab to the list, ↓ and Return open the menu of the keyboard
  row on its first line; ⌃Return does the same; the right button on a device that does not work
  opens «Unlink» alone at the point; the current device opens nothing; «Unlink» opens the dialog
  with focus on «Cancel»; Return cancels and the device stays; again, Tab and Space unlink it and
  the list is one row shorter; the window minimised and back, the application hidden and shown,
  driven as `window_visibility` drives them — the log lists `Miniaturized`, `Shown`, `Hidden`,
  `Shown` in order.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-catalog --test wire_devices
```
- The catalog assembles rows with their own menus, notes, the dangerous confirmation and the visibility of its window through the facade (exit 0).
```timeout=900s
cargo test -p morok-catalog --test style_tables
```
- The style tables of the catalog hold with the new page (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).
