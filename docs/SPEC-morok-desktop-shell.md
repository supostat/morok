<!--
  SPEC-morok-desktop-shell.md — what the shell of a desktop application on MOROK needs from the
  open API of the kit, as LARETS slice 8а asks for it. 7 phases.

  DECISION BOUNDARY (fan of 2026-12-08, option A chosen on the recommendation): one spec closes
  every gap of the slice, and one wire assembles them through the facade as the application will.
  Rejected: B — two specs, the shell and the rows: the slice needs both, so it starts no earlier,
  and the rows would be checked apart from the tokens, icons and font they stand with. C — three
  specs by layer (platform, css, components): the icons of an application cross the layers
  (`Renderer::add_icon` in platform, `Mount` in components), and the slice waits for all three.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-window-test.md` — its one phase closed (run de4b8565), committed
  as `4a0eeec`, pushed to `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: the macOS client of LARETS rests on the open API of the kit only (decision М2,
  `/Users/ingvar/Projects/home/larets/docs/GRILL-larets-8-macos.md:26`), and the desktop rules of
  its design system (`/Users/ingvar/Projects/home/larets/design/pages/desktop-rules/desktop-rules.html`)
  ask for what the kit keeps closed or lacks: work handed back from another thread and work by
  time, a font file of the application, icons of the application, tokens of sizes, borders,
  opacity and letter spacing in em, a smallest window size, life after the last window with the
  Dock icon, and rows the application composes.
- Out of scope: the LARETS repository (read only; its font file is copied, nothing there
  changes); events of hiding and minimising a window (slice 8б); a value and a caption in a menu
  item, layers with a field and with a list, the second answer of a dangerous confirmation, the
  menu of a row by the right button, silent rows (slice 8в); the place of a reopened window (it
  opens centred, as every window does); shadows whose colour is a token.
- Exists and is not touched: `List`, `Tree`, `Table`, `OptionList` and their keys; `KitIcon` and
  its set; the seven token families and their grammar; `defer` and `update`; `@font-face` stays
  refused.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates.
- `crates/platform`: an application delegate (`define_class!`), `Window::set_content_min_size`,
  font file registration (`objc2-core-text` feature `CTFontManager`), a main sender and timers
  over `dispatch2`.
- `crates/css`: token families `size-`, `border-`, `opacity-`; the kind `text-tracking-…`;
  `letter-spacing` in em; `opacity` takes a token.
- `crates/core`: letter spacing in em resolved against the font size of the element.
- `crates/components`: `Mount::icon`, `RowList`.
- `crates/morok`: `Application::on_reopen`, `main_sender`, `after`, `every`, `add_icon`;
  `Window::set_content_min_size`; `register_font`; exports `MainSender`, `Timer`, `FontError`,
  `register_font`; the guide chapters and `docs/index.md`.
- `crates/catalog`: the page `Rows`, its tokens and icon, the reopen handler, a smallest window
  size; the test `wire_desktop`.
- `crates/platform/tests/fixtures/fonts/GolosText-Variable.ttf` with `OFL.txt`.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, and never mention phases, tasks or this spec; `docs/` is English.
- An application reaches everything through the facade `morok`: every new exported name gets a
  row in `crates/morok/docs/index.md` and a doc string.
- Window tests follow `.claude/skills/window-test/SKILL.md`.
- One way per need: no second queue beside `main_queue.rs`, no second rasterizer beside
  `icon_library.rs`; the new rows reuse `VirtualRows`.
- A handle that owns something releases it on drop, as `Window`, `Picture` and `VideoStream`
  do: a `Timer` cancels on drop.

# Knowledge

- **The main thread today.** `defer` posts a closure to the main queue of GCD
  (`crates/platform/src/main_queue.rs:8-10`, `crates/morok/src/application.rs:137-138`);
  `Application` holds `Rc` fields (`application.rs:30-33`) and is neither `Send` nor `Sync`. The
  only work by time is `dispatch_after` in `FrameLoop::request_frame_at`
  (`crates/platform/src/frame_loop.rs:60-61`), private to the crate. A posted closure crosses
  threads inside `MainThreadBound` (`main_queue.rs:9`); the sender carries its receiver the same way.
- **The sender.** `Application::main_sender(receive)` gives a `MainSender<Message>`, `Clone + Send
  + Sync` for `Message: Send + 'static`. `send` posts the message; on the main thread the
  receiver runs inside `update`, so a change of signals requests frames as `update` does. A
  message sent after the application is gone is dropped without a call.
- **Timers.** `after(delay, work)` runs once; `every(interval, work)` runs again after each run
  until cancelled. Both use the main queue (`DispatchQueue::after`) with a flag the block reads,
  because a block given to GCD cannot be withdrawn. The `Timer` they return is `#[must_use]` and
  cancels on drop. `every` counts from the end of the previous run, so it drifts by the time of
  the work; the test allows for it.
- **The application without a delegate.** No delegate is set anywhere, and nothing in the kit
  ends the process when a window closes: `terminate` belongs to the Quit item only
  (`crates/platform/src/menu_bar.rs:63-68`), and `SurfaceView` observes the close of its window
  through a notification (`crates/platform/src/surface_view.rs:558-562`). AppKit ends an
  application after its last window only when its delegate says so — read in the code, not
  checked by a run. The Dock reports a click on the icon through
  `applicationShouldHandleReopen:hasVisibleWindows:` of the delegate, so the kit gets one anyway;
  it answers no to `applicationShouldTerminateAfterLastWindowClosed:`, and a window test checks
  both by a run.
- **A process that ended passes.** `terminate` ends the process with exit code 0, which a gate
  reads as green: the lifecycle test observes `NSApplicationWillTerminateNotification` and exits
  with 1 when it comes.
- **The Dock in a test.** `run_for` is `NSRunLoop runUntilDate` and hands out no `NSEvent`
  (resolved note 4d249234: `bring_to_front` pumps the `AppKitDefined` events itself for that
  reason), and an Apple Event the process sends itself would, as far as is known, wait in that
  queue — not checked. So the test builds `kAEReopenApplication` of `kCoreEventClass` addressed
  to its own process (`NSAppleEventDescriptor`) and hands it to
  `NSAppleEventManager::dispatchRawAppleEvent`, which calls the handler AppKit installed for the
  event, and that handler asks the delegate. If the delegate is not reached that way, the test
  pumps the event queue as `bring_to_front` does, and the phase records which path holds.
- **The smallest window size.** `WindowOptions` holds a title, a content size and the blur
  (`crates/platform/src/window_options.rs:5-12`), has no `Default` and is built in 24 places (18 in
  code and tests, 6 in the guide). The smallest size goes as `Window::set_content_min_size(size)`
  beside `set_content_size` (`crates/morok/src/window.rs:29`), so no construction changes. LARETS
  asks for 720 × 520 (`desktop-rules.html:154`).
- **Fonts today.** A family counts as found when the `family_name` of the font Core Text made
  equals the family asked for (`crates/platform/src/text/font_resolution.rs:86-104`).
  `CTFontManager` is not among the enabled features (`crates/platform/Cargo.toml:75-84`);
  `objc2-core-text 0.3.2` has `CTFontManagerRegisterFontsForURL(url, scope, error)` and
  `CTFontManagerScope::Process` under the feature `CTFontManager`. `@font-face` stays refused
  (`crates/css/src/stylesheet_reader.rs:186-200`): a family is named by a `--font-…` token, as now.
- **Found after registration — not checked.** Whether Core Text finds a family registered for the
  process by the existing path is the first thing the phase runs. If it does not, `FontLibrary`
  keeps the descriptors of registered files by family and `resolve` asks them before Core Text.
  Not checked either: whether the variable file gives weight 600 through the weight trait; if
  not, the request sets the `wght` axis.
- **The font cache.** `FontLibrary` keeps every request it resolved
  (`crates/platform/src/text/font_library.rs:47-67`), so a family asked for before registration
  would keep its fallback. Registration forgets the resolved requests (font ids stay valid), and
  the guide says to register before the first window.
- **The font file.** `GolosText-Variable.ttf` (180 364 bytes, weights 400–900) and `OFL.txt` from
  `design/system/fonts/` of LARETS; the SIL Open Font License allows the copy with the license
  beside it.
- **Tokens today.** A family is the part of the name before the first hyphen
  (`crates/css/src/token_name.rs:26-30`); there are seven (`crates/css/src/token_family.rs:2-13`).
  Line height already is `text-leading-…`, a number. `letter-spacing` takes px only
  (`crates/css/src/property_syntax/text.rs:185-193`, refused case
  `crates/css/tests/text_properties.rs:259`); `opacity` takes a number or a percentage and no token
  (`crates/css/src/property_syntax/effect.rs:44-46`); `border-width`, `width` and `height` take
  any length token.
- **The new names.** `size-…` and `border-…` are lengths in px; `opacity-…` is a number from 0 to
  1; `text-tracking-…` is a letter spacing in em or px, a kind of the `text-` family beside
  `text-leading-…` and `text-weight-…`. The names LARETS uses (`--line-height-…`, `--font-size-…`,
  `--font-weight-…`, `--tracking-…`) are mapped by its own generator (open branch 8а of the
  protocol): `--font-size-…` would fall into the family `font`, which holds lists of families.
- **Letter spacing in em.** The resolver writes letter spacing in pixels
  (`crates/core/src/style/style_resolver.rs:321`) into the same `TextStyle` that holds the font
  size (`crates/core/src/style/text_style.rs:28`, `:73`). A spacing in em becomes em × the font
  size of the element there, whatever the order of the declarations. Laid-out spacing is tested
  in `crates/core/tests/line_layout.rs:251`.
- **Icons today.** resvg rasterizes the kit's SVG icons at their size on screen in device pixels
  (`crates/platform/src/render/display_list_encoder.rs:334-336`). `currentColor` is read as white,
  and an icon painted only in white is kept as a mask tinted with the element's `color`
  (`crates/platform/src/media/icon_library.rs:11`, `:31`, `:43-50`;
  `crates/core/src/paint/display_item.rs:93`). `Renderer::add_icon(svg)`
  (`crates/platform/src/render/renderer.rs:166`) is closed to applications; `Mount::kit_icon`
  makes a `Role::Icon` element (`crates/components/src/view/mount.rs:93-95`). An icon of the
  application goes the same path: `Application::add_icon(svg) -> Result<IconId, RendererError>`
  and `Mount::icon(IconId)`; `IconId` is `morok::core::IconId`.
- **Rows today.** A `List` row holds one text and is 28 px high
  (`crates/components/src/list.rs:19`, `:87-109`); `VirtualRows` is private to the crate
  (`crates/components/src/virtual_rows.rs:26`). Keys are ↑ ↓ Home End and Space
  (`crates/components/src/row_choice.rs:58-70`); Page Up and Page Down scroll without moving the
  row. The ring is drawn on the whole list (`crates/components/src/list.css:3-4`). No component
  takes content of its own per row.
- **The rows LARETS asks for.** `desktop-rules.html`: a row 44 px high holds a glyph, a name, a
  note on a second line, a value and a «…» button (`:135`, `:444`); a press opens the row, with
  no selection and no double press (`:136`); the ring shows on keyboard travel only, along the
  inner edge of the plate, colour `--color-focus` (`:141-142`); ↑ ↓ move by rows, and Home, End,
  Page Up and Page Down go to the first row, the last row and one list height minus a row
  (`:108-109`, `:709-711`); Return opens (`:110`); Space belongs to the application (`:111`); the
  list is one Tab stop (`:143`).
- **`RowList`.** `RowList::new(count, row_height, row)`, where `row: Fn(&mut Mount, Signal<usize>)
  -> ElementId` builds the content of a slot once and reads its row from the signal as the slot
  moves; `.on_open(Fn(usize))`, `.label(…)`, `.mount(…)`. It reuses `VirtualRows` and keeps the
  keyboard row in view. The keyboard row carries `States::FOCUS_VISIBLE` while the list has
  focus by the keyboard, so the stylesheet of the application draws the ring with
  `:focus-visible` (`crates/style/src/states.rs:7-32`). A press and Return call `on_open`; Space
  and the keys the list does not use propagate. Roles of accessibility are those of a list
  without choice, not `ListBox`. The row height is a number in px the application keeps equal to
  its `--size-row` token.
- **Window tests.** They follow the skill: a scenario with keys brings the application to the
  front (`bring_to_front`), others raise the window without activation; gates need the display
  on (`caffeinate -d -u`).
- **What the wire cannot see.** The wire registers the font file and checks it gets `Ok`, but it
  cannot read which face the text of a row took: the resolution of the family is proven by
  `font_registration`, and the face on the page is left to the human acceptance at the boundary
  of `wire`.
- **Lint at HEAD.** `cargo xtask check` exits 0 at `4a0eeec`; the working tree is unchanged
  before and after the run.

# Gameplan

<!-- 7 phases. The platform seams come first, then styles, icons and rows, and the wire assembles
them in the catalog as an application would. -->

### Phase 1: app-lifecycle — The application outlives its last window, hears the Dock icon, and a window keeps a smallest size

- [ ] `crates/platform`: an application delegate (`define_class!`, `NSApplicationDelegate`), set
  when the application is made and held by it: `applicationShouldTerminateAfterLastWindowClosed:`
  answers no; `applicationShouldHandleReopen:hasVisibleWindows:` calls the reopen handler when no
  window is visible and answers yes, so AppKit itself restores a minimised window.
- [ ] `Window::set_content_min_size(size)` in platform and in the facade (`setContentMinSize`).
- [ ] The facade: `Application::on_reopen(handler)`; a second call replaces the handler.
- [ ] `crates/morok/tests/application_lifecycle.rs` (`harness = false`): the smallest size reads
  back from the window; the only window closes, a closure given to `defer` still runs, and
  `NSApplicationWillTerminateNotification` never comes (it would exit with 1); a reopen event
  handed to AppKit as Knowledge «The Dock in a test» says calls the handler once, and the window
  it opens is on screen.
- [ ] `crates/morok/docs/application.md`: the last window and the Dock icon.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test application_lifecycle
```
- The application runs on after its last window, the Dock reopen reaches its handler, and the smallest size holds (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 2: main-thread-work — Work from another thread returns to the main thread, and work runs by time (order-only после фазы 1)

- [ ] The facade: `Application::main_sender(receive)` returns `MainSender<Message>`; `send` posts
  through the main queue as `main_queue.rs` does; the receiver runs inside `update`; a message
  after the application is gone is dropped.
- [ ] `Application::after(delay, work)` and `Application::every(interval, work)` return a
  `#[must_use]` `Timer` that cancels on drop.
- [ ] `crates/morok/tests/main_thread_work.rs` (`harness = false`): three threads send 100
  messages each, all arrive and keep their order per thread, and a signal the receiver changes is
  seen; `after(300 ms)` runs once and not before 300 ms; `every(100 ms)` runs from 5 to 11 times
  in a second — the lower bound is loose because window tests run on a loaded machine, and the
  precision of time is held by `after`; a dropped timer never runs; a message sent after the
  application is dropped arrives at no one, with the test running the main run loop itself.
- [ ] `crates/morok/docs/application.md`: work from other threads and by time; rows for
  `MainSender` and `Timer` in `crates/morok/docs/index.md`.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test main_thread_work
```
- Messages from other threads reach the main thread in order, and timers run once, repeat and cancel (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 3: font-registration — A font file of the application is registered for the process and found by its family name (order-only после фазы 2)

- [ ] The fixture: `crates/platform/tests/fixtures/fonts/GolosText-Variable.ttf` and `OFL.txt`
  copied from `design/system/fonts/` of LARETS.
- [ ] `crates/platform/tests/font_registration.rs`, written first: before registration «Golos
  Text» resolves to another family; after it, to «Golos Text»; weights 400 and 600 give different
  faces; a second registration of the file is `Ok`; a missing path and a file that is no font are
  errors naming the path.
- [ ] `crates/platform`: `register_font_file(path) -> Result<(), FontError>` through
  `CTFontManagerRegisterFontsForURL` with `CTFontManagerScope::Process`; registration forgets the
  resolved requests of `FontLibrary`; the fallback registry of Knowledge only if the test shows
  Core Text does not find the family.
- [ ] The facade: `morok::register_font(path)` and `FontError`; `crates/morok/docs/styles.md:267-268`
  rewritten — fonts are those of the system and those the application registers, before its first
  window; rows in `crates/morok/docs/index.md`.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-platform --test font_registration
```
- A registered font file is found by its family name with its weights, and bad paths are errors (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 4: token-families — Tokens of sizes, borders, opacity and letter spacing in em compile (order-only после фазы 3)

- [ ] `crates/css`: the families `size-` and `border-` (lengths in px) and `opacity-` (a number
  from 0 to 1) in `token_family.rs` and its list of prefixes; the kind `text-tracking-…` (em or
  px) beside `text-leading-…`; the generated Rust tokens give the new kinds their types.
- [ ] `letter-spacing` takes em, directly and through a token; `opacity` takes `var(--opacity-…)`.
- [ ] `crates/core`: a spacing in em becomes em × the font size of the element in the resolver.
- [ ] Tests: `crates/css/tests/token_compiler.rs` (the families accepted, a wrong value refused
  with its message), `crates/css/tests/application_tokens.rs` (an application file with the new
  tokens compiles), `crates/css/tests/text_properties.rs` (em accepted, the refused case at :259
  turned into an accepted one), `crates/css/tests/effect_properties.rs` (opacity by token),
  `crates/core/tests/line_layout.rs` (em spacing follows the font size).
- [ ] `crates/morok/docs/styles.md`: the table of families.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-css --test token_compiler
```
- The new families compile and wrong values are refused with their messages (exit 0).
```timeout=900s
cargo test -p morok-css --test application_tokens
```
- An application tokens file with sizes, borders, opacity and tracking compiles (exit 0).
```timeout=900s
cargo test -p morok-css --test text_properties
```
- Letter spacing in em compiles, directly and through a token (exit 0).
```timeout=900s
cargo test -p morok-css --test effect_properties
```
- Opacity takes a token (exit 0).
```timeout=900s
cargo test -p morok-core --test line_layout
```
- Letter spacing in em follows the font size of the element in layout (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 5: app-icons — Icons of the application are drawn in the colour of the theme (order-only после фазы 4)

- [ ] The facade: `Application::add_icon(svg) -> Result<IconId, RendererError>` through
  `Renderer::add_icon`.
- [ ] `crates/components`: `Mount::icon(IconId)` makes a `Role::Icon` element as `kit_icon` does.
- [ ] `crates/morok/tests/app_icons.rs` (`harness = false`), with SVG fixtures of its own: an
  icon stroked in `currentColor` is drawn in the `color` of its element, and follows it from the
  light theme to the dark one (pixels of `frame_image`); an icon with colours of its own keeps
  them; a text that is no SVG is an error.
- [ ] `crates/morok/docs/pictures.md`: icons of the application beside the kit set.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test app_icons
```
- An icon of the application is tinted with the colour of its element in both themes, and bad SVG is an error (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 6: row-list — Rows the application composes, virtualised, travelled by the keys and ringed on the keyboard row (order-only после фазы 5)

- [ ] `crates/components`: `RowList` as Knowledge says, on `VirtualRows`.
- [ ] Keys: ↑ ↓ by a row, Home and End to the first and last row, Page Up and Page Down by the
  rows that fit minus one; Return opens; Space and other keys propagate.
- [ ] `crates/components/tests/row_list.rs`: 100 000 rows mount only the visible rows and the
  overscan; a slot with an icon and two texts shows the row of its signal after a scroll; every
  key moves the keyboard row and keeps it in view; a press and Return call `on_open` with the row,
  and no row is ever checked; the keyboard row has `FOCUS_VISIBLE` after a Tab and not after a
  press of the pointer; Space propagates.
- [ ] `crates/morok/docs/components.md`: `RowList`; its row in `crates/morok/docs/index.md`.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-components --test row_list
```
- Rows of their own composition are virtualised, travelled by the keys, opened, and ringed only on keyboard travel (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

### Phase 7: wire — The catalog shows a shell of a desktop application assembled from the new API (потребляет фазы 1-6)

- [ ] `crates/catalog`: the page `Rows` — a `RowList` of 10 000 rows 44 px high, each an icon the
  catalog adds with `add_icon`, a name and a note with a tracking token, rows filled by a worker
  thread through `MainSender`, a clock text a `Timer` updates every second, the text of the last
  opened row; tokens `--size-row`, `--border-…`, `--opacity-…`, `--text-tracking-…` in
  `crates/catalog/tokens/base.css` and `ember.css`.
- [ ] The catalog window keeps a smallest size of 720 × 520, and `on_reopen` opens it again.
- [ ] `crates/catalog/tests/wire_desktop.rs` (`harness = false`): the font fixture registers
  `Ok` before launch; the page fills 10 000 rows from the worker thread; the clock changes at
  least twice; Tab, ↓ three times and End move the ring (pixels of `--color-focus` along the
  keyboard row in `frame_image`); Return shows the opened row; the window closes, the application
  runs on, and a reopen event handed to AppKit as in `application_lifecycle` brings the window
  back.
- [ ] The index row of `RowList` names the catalog page as its use.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-catalog --test wire_desktop
```
- The catalog assembles the font, tokens, icons, rows, worker thread, timer, smallest size and Dock reopen through the facade (exit 0).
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
