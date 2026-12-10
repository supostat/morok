<!--
  FIX-menu-note-rows.md — a line of a kit menu with a note shows the note on a row of its own
  under the label, and the menu is as wide as its widest row. 1 phase.

  DECISION BOUNDARY (hypothesis fan of 2026-12-10): hypothesis 2 chosen after a recount.
  Hypothesis 1 — taffy sizes a flex container that fits its content by the sum of the flex bases
  of its items, without their maximum — is real but adds at most 16 px to the 389 px menu; it
  gets a FIX of its own. Shape: a grid of two rows, chosen over a column holding a row of the
  label, because the grid keeps the children of the line and the selectors of focus as they are.
-->

# Baseline

- HEAD is `c36a136` on `main`, pushed to origin.
- The working tree holds one untracked file: the red regression test
  `crates/components/tests/menu_note_rows.rs`.
- The defect came with `MenuItem::note` in `191f679`; the catalog page «Devices» (`b56d541`) shows
  it.
- Version: no release automation, nothing is published, the workspace stays at `0.1.0`, with no
  version phase.

# Stack

- No new crates.

# Conventions

- The fix is the stylesheet of the kit, `crates/components/src/menu.css`. `menu_panel.rs` keeps
  building a line as it does: icon, label, shortcut or chevron, note.
- A selector of morok-css takes one child step (`.menu-item:focus > .menu-item-note`), never two.
- Comments are English, rare, say why, and never mention phases, tasks or this spec; `docs/` is
  English.
- A window test runs under `caffeinate -d -u` and raises its window without taking the front.

# Knowledge

- **The symptom.** In `crates/catalog/tests/wire_devices.rs` the menu of a working row on the
  page «Devices» reads in accessibility as:
    AXMenu 389.1953125×104.59375, AXMenuItem "Unlink" 379.1953125×42.796875, AXMenuItem "Stop" 379.1953125×42.796875
- **The reproduction.** `cargo test -p morok-components --test menu_note_rows` (one line: icon
  `Trash`, label «Unlink», a note of 59 characters) fails with:
    the note starts under its label: line Rect { x: 37.0, y: 37.0, width: 461.0, height: 26.84375 }, label Rect { x: 67.0, y: 41.0, width: 39.0, height: 18.84375 }, note Rect { x: 136.0, y: 41.726563, width: 260.0, height: 17.390625 }
  The stand of the kit sets every text on one line (`OneLineShaper` in
  `crates/components/tests/support/mod.rs`), so the test sees boxes, not wrapping.
- **The cause.** `.menu-item.with-note` (`crates/components/src/menu.css:33`) wraps a flex row,
  and `.menu-item-note` (`menu.css:58-60`) takes `flex-basis: 100%` with `max-width: 260px`. A
  flex line breaks by the hypothetical size of an item, which its maximum clamps, so the note at
  260 px fits beside the label and never takes a row of its own. In the real menu the note sits
  beside the label in two lines: 42.8 px = 4 + 4 of padding + 2 × 17.4 (12 px × 1.45).
- **Not this fix.** taffy 0.15.1 sizes a flex container that fits its content under a definite
  width by the sum of the flex bases of its items, without their maximum
  (`determine_container_main_size`, `src/compute/flexbox.rs:1435`); the overlay surface is such a
  box (`crates/components/src/overlay_surface.css:5`). In the core stand a row of «Stop» and a
  note with `max-width: 100px` in an absolutely placed box measures:
    left: 230.0
    right: 140.0
  With `width: 100px` in place of the maximum the row is 140. taffy 0.16.1 and main keep the same
  sum (read through a summary of the files, not quoted). It adds at most 16 px to this menu; a FIX
  of its own takes it.
- **The shape, measured.** In the core stand, under an absolutely placed box, with a note of at
  most 100 px, «Stop», an icon of 14 px and a line padding of 4 and 8:
    grid icon=true shortcut=true: line Rect { x: 37.0, y: 37.0, width: 138.0, height: 68.0 }, label Rect { x: 67.0, y: 41.0, width: 82.0, height: 20.0 }, note Rect { x: 67.0, y: 61.0, width: 100.0, height: 40.0 }, shortcut Rect { x: 157.0, y: 41.0, width: 10.0, height: 20.0 }
    grid icon=false shortcut=false: line Rect { x: 37.0, y: 37.0, width: 116.0, height: 68.0 }, label Rect { x: 45.0, y: 41.0, width: 40.0, height: 20.0 }, note Rect { x: 45.0, y: 61.0, width: 100.0, height: 40.0 }
  The grid there: `grid-template-columns: auto 1fr auto`, the note `grid-row: 2; grid-column: 1 /
  -1`, past an icon `grid-column: 2 / -1`. A column holding a row of the label gave the same rows,
  but the colors of focus of its shortcut would need a selector of two child steps. Not measured:
  a line with a shortcut and no icon, where auto placement would put the shortcut into the `1fr`
  column; so the shortcut and the chevron name the last column.
- **What a window sees.** Accessibility shows no element for a note: `wire_devices` reads a note
  by the height of its line (`LINE_WITHOUT_NOTE`) and the menu by the frame of `AXMenu`. With the
  note under the label, a menu of commands without icons is no wider than 2 × 1 of border +
  2 × 4 of padding + 2 × 8 of line padding + 260 = 286 px.

# Gameplan

<!-- 1 phase. The regression test of the kit and the window test of the catalog close it. -->

### Phase 1: menu-note-rows — the note of a menu line takes a row of its own under its label

- [ ] `crates/components/src/menu.css`: `.menu-item.with-note` is a grid of two rows in place of
  a wrapping flex row: `display: grid`, `grid-template-columns: auto 1fr auto`, `row-gap: 0`,
  with its height and padding as now; `.menu-item-note` drops `flex-basis` and takes
  `grid-row: 2` and `grid-column: 1 / -1`; `.menu-item-note.past-icon` takes
  `grid-column: 2 / -1` in place of its margin; `.menu-item-shortcut` and `.menu-item-chevron`
  take `grid-column: 3`, which a flex line ignores; the comments say why the line is a grid.
- [ ] `crates/components/tests/menu_note_rows.rs` stays the regression test and gains a line
  without an icon whose note starts where its label starts.
- [ ] `crates/catalog/tests/wire_devices.rs`: the menu of a working row is no wider than 286 px.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-components --test menu_note_rows
```
- A note sits under its label within its width, and the line ends at its widest row (exit 0).
```timeout=900s
cargo test -p morok-components --test overlays_behaviour
```
- The menus of the kit keep their lines, notes, keys and placement (exit 0).
```timeout=900s
caffeinate -d -u cargo test -p morok-catalog --test wire_devices
```
- With the fonts of the system the menu of a working row is no wider than 286 px, beside every other expectation of the page (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy over every target, the comment rules and the documentation checks are clean (exit 0).
