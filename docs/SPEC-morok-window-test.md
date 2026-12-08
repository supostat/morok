<!--
  SPEC-morok-window-test.md — a project skill for the window tests of the kit, with the test
  support and the tests of the catalog brought to it. 1 phase.

  DECISION BOUNDARY (fan of 2026-12-08, option B chosen on the recommendation): the skill lives in
  the repository and the code follows it — one function of the catalog's test support raises a
  window without activating the application, `wire_media` and `wire_frame_run` call it, and the
  skill names it as the one way. Rejected: A — the skill alone, which would have to name
  `wire_frame_run` an exception to its own rule on its first day. C — a skill of a plugin (the
  user's own skills or the future plugin of MOROK for Claude Code): the recipe stands on test
  support private to the crates of the kit, which an application cannot reach, and the plugin
  waits for the first port of an application.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-media-seams.md` — all 5 phases closed (run 869f7e0e), committed up
  to `011a3c4`, pushed to `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The debt: window tests that need no menu bar, key window, blur or typing still take the front
  from the application the user works in. Run 07a42806 escalated at `wire/implement` when both
  attempts of `wire_media` failed on «the catalog comes to the front… the system kept another
  application in front»; `wire_frame_run` still holds that expectation
  (`crates/catalog/tests/wire_frame_run.rs:165-170`). The ways to keep a window test steady are
  spread over notes of four runs, and no recipe holds them.
- Exists and is not touched: `bring_to_front` in both support modules
  (`crates/catalog/tests/support/mod.rs:254`, `crates/morok/tests/support/mod.rs:54`) and the tests
  that need the front — `multiple_windows` (menu bar, key window, blur) and `wire_main_path`
  (typing); the temporary raise of windows for a drag between windows in `wire_main_path`
  (`place_second_window_over_the_first`, `let_windows_sink`); `EventSource`; the kit itself.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates and no new dependencies.
- `.claude/skills/window-test/SKILL.md` — a project skill, tracked in git.
- `crates/catalog/tests/support/mod.rs` — a function that raises a window without activating the
  application.
- `crates/catalog/tests/wire_media.rs`, `crates/catalog/tests/wire_frame_run.rs` — call it.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: window tests and gates
  run with the display kept on; comments are English, rare, and never mention phases, tasks or
  this spec.
- The skill is written in English, as `docs/` is. It states as fact only what a run or a line of
  code shows and marks the rest as not checked.
- One way to raise a window without the front: the support function; no test keeps its own copy.

# Knowledge

- **Who takes the front now.** `bring_to_front` activates the application with
  `activateIgnoringOtherApps` and hands it the `AppKitDefined` events until it is active, 3 s at
  most (`crates/catalog/tests/support/mod.rs:254-275`). Three tests call it and expect it to
  succeed: `multiple_windows.rs:644`, `wire_main_path.rs:1075`, `wire_frame_run.rs:165`. Only
  `wire_frame_run` sends no key: it moves the pointer with `EventSource::move_to` and reads the
  tooltip through accessibility.
- **A test without keys does without the front.** In run 869f7e0e `wire_media` raises its window
  (`crates/catalog/tests/wire_media.rs:329-333`: `setLevel(NSFloatingWindowLevel)`,
  `setCollectionBehavior(CanJoinAllSpaces | FullScreenAuxiliary)`, `orderFrontRegardless`) and
  clicks through `EventSource::for_window`. Its gate passed, and the run after the mutation was
  taken back printed «wire media: every expectation holds», with `lsappinfo front` right after it
  answering «Google Chrome».
- **When the front is needed.** The menu bar, the key window and the blur of the system follow the
  active application: `multiple_windows` started behind a full screen VS Code saw the menu bar stay
  ["File"] after `makeKeyWindow` and a flat row under the blurred window (resolved note 4d249234).
  Typing goes through `window.sendEvent` (`EventSource::press`,
  `crates/catalog/tests/support/mod.rs:198-216`); `wire_main_path` types under the front and has
  never run without it — whether typing needs the front is not checked.
- **Overlays ride their window.** An overlay is a child window ordered above its parent
  (`crates/platform/src/overlay/shown_overlay.rs:94`), so the window of a tooltip goes with a
  raised window. Whether a tooltip opens in an application that is not active is not checked: the
  gate of `wire_frame_run` tells. If it turns red only on the tooltip without the front, the test
  keeps `bring_to_front`, and the skill records the case with the line the test printed.
- **The pointer between windows.** A drag into another window finds its target by the hit test of
  the window server, among the windows of every application; `wire_main_path` raises both windows
  to the floating level for that scenario and lets them sink after (`wire_main_path.rs:848`,
  `:867`; note e9bd8853). That temporary raise serves the hit test and stays as it is.
- **Events.** `EventSource` (`crates/catalog/tests/support/mod.rs:110-247`) hands the window the
  events `AppKit` would: presses and drags through `window.sendEvent`, moves through `mouseMoved`
  of the surface view, as its tracking area hands them on, the wheel through `scrollWheel` of the
  view with the location flipped as the screen is (note bbbca240), keys through
  `window.sendEvent`.
- **Display.** `CADisplayLink` does not tick while the display is off: window tests, `bench idle`
  and gates run under `caffeinate -d -u` (resolved note 81aa0b02).
- **Where an overlay lies.** The window of an overlay is the whole surface of the overlay, with a
  margin for its shadow; its place is checked by the frame of its element in accessibility, not by
  the frame of the `NSWindow` (resolved note 3de09ed0).
- **A red gate outside the phase.** A window gate red on a check the phase did not change runs the
  same tests on HEAD first; red on HEAD is a separate bug for `/mneme:fix` and a new run of the
  spec, not a retry (note 9cd35701).
- **The shape of a window test.** A target with `harness = false` and its `[[test]]` in the
  crate's `Cargo.toml`, a `main` on the main thread, and `Expectations` that collect what failed
  and `report` it at the end (`crates/morok/tests/support/mod.rs:21-44`). Test support lives per
  crate: `bring_to_front` is in two support modules, and a test of another crate that needs the
  raise takes the same function into its own support module.
- **The place of the skill.** `.claude/skills/window-test/SKILL.md`, with a frontmatter `name` and
  a `description` that says when it applies: writing or changing a test target that opens real
  windows, or a window gate that fails on the front, the display or the frames. It serves the
  tests of the kit: the support modules are private to the crates, so an application on MOROK
  cannot use them, and a skill for applications belongs to the plugin planned after the first port
  (note 074bc940).
- **No mutation.** The phase changes where a test window stands, not the kit, so no mutation of the
  kit proves it. The proof is the two tests passing while the front stays with another
  application: the phase records `lsappinfo front` beside its own runs. The gate cannot choose the
  application in front — an honest limit.
- **Lint at HEAD.** `cargo xtask check` exits 0 at `011a3c4`; the working tree is unchanged
  before and after the run.

# Gameplan

<!-- 1 phase. The skill and the code it names change together, so that they agree from the first commit. -->

### Phase 1: window-recipe — Window tests of the kit follow one recipe, and those without keys leave the front to the user

- [ ] `crates/catalog/tests/support/mod.rs`: `raise_without_activating(window)` — the window goes
  to the floating level, joins every space and the spaces of full screen windows, and is ordered in
  front without activating the application.
- [ ] `crates/catalog/tests/wire_media.rs` calls it in place of its own lines.
- [ ] `crates/catalog/tests/wire_frame_run.rs` calls it on the window of the catalog in place of
  `bring_to_front` and drops the expectation that the catalog comes to the front.
- [ ] `.claude/skills/window-test/SKILL.md`: the shape of a window test and where its support
  lives; getting on screen — `raise_without_activating` when the scenario needs no menu bar, key
  window, blur or typing, the temporary raise of `wire_main_path` for the pointer between windows,
  `bring_to_front` with its expectation for the rest, typing marked as not checked; events through
  `EventSource`; the place of an overlay by accessibility; `caffeinate -d -u`; a red gate outside
  the phase run on HEAD first; each rule with the test or the line it stands on.
- [ ] Both tests run with the front left to another application, and the phase records
  `lsappinfo front` beside the runs.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-catalog --test wire_frame_run
```
- In the catalog a tooltip opens once the pointer has rested and closes when it leaves, without the catalog taking the front (exit 0).
```timeout=900s
cargo test -p morok-catalog --test wire_media
```
- The catalog shows the picture from pixels, and the video plays and pauses, its window raised by the support function (exit 0).
```
grep -q raise_without_activating crates/catalog/tests/wire_frame_run.rs
```
- The tooltip test raises its window by the support function (exit 0).
```
grep -q raise_without_activating crates/catalog/tests/wire_media.rs
```
- The media test raises its window by the support function (exit 0).
```
grep -q raise_without_activating .claude/skills/window-test/SKILL.md
```
- The skill names the one way to raise a window (exit 0).
```
grep -q caffeinate .claude/skills/window-test/SKILL.md
```
- The skill keeps the display on for window gates (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).

**Done when (AGENT-JUDGED):** the cold read of the skill passes — a reviewer who knows only the skill and the support modules says, for three scenarios (clicks and a video in one window; the menu bar of a second window; a drag into another window), how the test gets on screen and how its events go, and each answer matches the rule the skill names; agent-judged because what is judged is whether an agent can work from the skill alone, which no command decides.
