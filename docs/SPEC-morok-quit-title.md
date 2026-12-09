<!--
  SPEC-morok-quit-title.md — an application names the line of its application menu that quits
  it, as the macOS client of LARETS asks. 1 phase.

  DECISION BOUNDARY (fan of 2026-12-09, option A chosen on the recommendation): the application
  gives the whole title through `Application::set_quit_title`, at any time; without it the line
  keeps «Quit <process name>». Rejected: B — the title as a parameter of `Application::new`: it
  changes the signature 30 calls in 23 files rest on, and every other setting of the facade is a
  method that takes effect at any time. C — the application gives only its name and the kit keeps
  the verb: the line reads «Quit Ларец», and «Завершить» needs translations the kit does not carry.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-desktop-shell.md` — its seven phases closed (run e0bd86a4), `wire`
  committed as `79aae5d`; `origin/main` at `6f51c79`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: the desktop rules of LARETS
  (`/Users/ingvar/Projects/home/larets/design/pages/desktop-rules/desktop-rules.html:117`) name the
  line «Завершить Ларец» with ⌘Q, and its slice 8а waits for the kit
  (`/Users/ingvar/Projects/home/larets/docs/SPEC-larets-8a-macos-shell.md:13`, `:65`). The kit
  writes the line as `Quit <process name>` (`crates/platform/src/menu_bar.rs:59-74`).
- Out of scope: the LARETS repository (read only); the title of the application menu, which the
  system takes from the name of the process; the other lines and menus of the bar; translations
  of any text of the kit.
- Exists and is not touched: ⌘Q and the action `terminate:` of the line; `menu_command` and the
  menus an application adds; how and when the bar is rebuilt
  (`crates/platform/src/surface_view.rs:893-912`).
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates, no new dependencies.
- `crates/platform/src/menu_bar.rs`: the title the application named and the quit line of the bar
  shown now, kept beside `SHOWN_FOR`; `set_quit_title`.
- `crates/platform/src/application.rs`, `crates/morok/src/application.rs`:
  `Application::set_quit_title(&self, title: &str)`.
- `crates/morok/tests/application_lifecycle.rs`: the line of the application menu before and
  after the application names it.
- `crates/morok/docs/application.md`: the line that quits.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, and never mention phases, tasks or this spec; `docs/` is English.
- A setting of the facade is a method that takes effect at once, on what is open now too, as
  `set_themes`, `set_appearance` and `on_reopen` do; a second call takes the place of the first.
- One way: the application menu is built by `application_menu` alone, and its title comes from
  one place.
- Window tests follow `.claude/skills/window-test/SKILL.md`.

# Knowledge

- **The line today.** `application_menu` (`crates/platform/src/menu_bar.rs:61-74`) builds the menu
  the system titles with the name of the application, with one line: title `Quit {processName}`,
  key equivalent `q` with the default mask ⌘, action `terminate:` without a target. `show`
  (`:34-45`) puts it first in every bar, before the menus of the view; `forget` (`:49-57`) leaves
  a bar with it alone when the view whose menus were shown closes.
- **When the bar is rebuilt.** `SurfaceView::sync_menu_bar`
  (`crates/platform/src/surface_view.rs:893-912`) builds the bar after a frame only when the
  window has the keyboard or no view has shown menus, and only when the revision of the menus
  changed (decision note 505a00b0). A title kept only for the next build would stay unseen until
  the menus of a window change, so `set_quit_title` also retitles the line of the bar shown now.
  The module keeps that line: `application_menu` records the quit line it builds, and every new
  bar replaces the record, so the retitle does not depend on where the line stands in the bar.
  Before any window showed menus there is no line, and the first bar takes the kept title.
- **The title.** The application gives the whole title: the order of words differs between
  languages, and only the application knows its name in its language. Without a call the line
  keeps `Quit <process name>`. The title of the application menu itself is not the kit's: the
  system takes it from the name of the process (`larets` without a bundle; LARETS slice 8з gives
  «Ларец»).
- **Where the title lives.** The menu bar is one per process, and `menu_bar.rs` already keeps its
  state in a thread local (`SHOWN_FOR`, `:17-20`); `SurfaceView` reaches the module, not the
  application. The title and the line shown now are kept there too, in one thread local, and
  `morok_platform::Application::set_quit_title` hands the title on with the main thread marker.
- **The test.** `application_lifecycle` reads the line from `NSApplication::mainMenu()`: the
  submenu of item 0, which AppKit shows as the menu of the application, and in it the line whose
  action is `terminate:`.
  After the first window settles: the title is `Quit ` and the name `NSProcessInfo` gives, the key
  `q`, the mask ⌘.
  Right after `set_quit_title("Завершить Ларец")`, with no frame in between: the title is
  «Завершить Ларец», and the key and the mask are the same.
  After the only window closed (`forget` built the bar anew) and after the Dock reopened a window:
  the title is still «Завершить Ларец».
- **What the test does not do.** It does not press ⌘Q: `terminate:` ends the process, and the test
  exits with 1 when `NSApplicationWillTerminateNotification` comes. That ⌘Q quits rests on the key
  and the action of the line, which the change does not touch.
- **Proving the test red.** One mutation per run, the file restored after it: the retitle of the
  recorded line removed → the check right after the call fails; `application_menu` ignoring the
  kept title → the checks after the close and after the reopen fail.
- **The display.** Window gates need the display on (`caffeinate -d -u`), as for every window
  gate of the kit.
- **Lint at HEAD.** `cargo xtask check` exits 0 at `6f51c79`; the working tree is unchanged before
  and after the run.

# Gameplan

<!-- 1 phase. -->

### Phase 1: quit-title — An application names the line that quits it

- [ ] `crates/platform/src/menu_bar.rs`: keep the title the application named and the quit line of
  the bar shown now in one thread local of the module; `application_menu` takes the title, or
  `Quit <process name>` when none was named, and records the line it builds;
  `set_quit_title(title, main_thread)` keeps the title and retitles the recorded line (Knowledge
  «When the bar is rebuilt»).
- [ ] `morok_platform::Application::set_quit_title(&self, title: &str)` and the facade
  `morok::Application::set_quit_title(&self, title: &str)`, with doc strings: the whole title, at
  any time, the bar shown now too, ⌘Q stays, `Quit <process name>` until named.
- [ ] `crates/morok/tests/application_lifecycle.rs`: the checks of Knowledge «The test», proved red
  by the mutations of «Proving the test red».
- [ ] `crates/morok/docs/application.md`: the line that quits — its default title,
  `set_quit_title`, ⌘Q; the sentence at `:117` names the method.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok --test application_lifecycle
```
- The line of the application menu carries `Quit <process name>` until named, the named title at once and after the bar is rebuilt, with ⌘Q (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide names only existing paths and the index has a row for every exported name (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).
