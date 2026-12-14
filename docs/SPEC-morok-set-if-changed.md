<!--
  SPEC-morok-set-if-changed.md — a write of a signal that wakes nothing when the value it is
  given equals the one it holds. 1 phase.

  DECISION BOUNDARY (fan of 2026-12-14, option A chosen on the recommendation): a new method
  `Runtime::set_if_changed` for `T: PartialEq` beside `set` and `update`; `set` keeps waking
  always. Rejected: B — `set` itself compares: changes the behaviour of 163 writes outside
  morok-reactive, and whether one of them needs to wake on an equal value is not checked.
  C — equality as a property of the signal, chosen at its creation: a line with `set` no longer
  shows whether it wakes, and the node needs a new field.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-inline-text.md`, closed by run f33eda6e, committed as `547b55e`,
  the head of `main` and of `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: a review of the API found the write «compare, then set» by hand in the kit and the
  catalog; the guide advises it (`crates/morok/docs/signals.md:218-220`).
- Exists and is not touched: `set` and `update` and their behaviour; memos, which compare already
  (`crates/reactive/src/runtime.rs:74`); the 163 writes through `set` outside the sites below.
- Out of scope: the other findings of the review (a nested form of building the tree, panics moved
  into types, a check of the style sheet in `Application::new`), each a spec of its own.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates, no new dependencies.
- `crates/reactive`: `Runtime::set_if_changed` in `src/runtime.rs`; tests in `tests/graph.rs` and
  `tests/steady_allocations.rs`.
- `crates/components`: the writes in `src/view/surface.rs`, `src/view/surfaces/overlays.rs`,
  `src/row_menu.rs`, `src/split_divider.rs`, `src/dropdown.rs`, `src/menu_navigation.rs`.
- `crates/catalog`: the write in `src/file_pane.rs`.
- `crates/morok/docs/signals.md`.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, say why, and never mention phases, tasks or this spec; `docs/` is English.
- One way: a write that must not wake on an equal value is `set_if_changed`, never a comparison by
  hand; `set` is the write that wakes whatever the value.
- The signal graph allocates nothing on a steady write.

# Knowledge

- **The operation.** `set_if_changed(signal, value)` for `T: PartialEq + 'static` compares `value`
  with the value in the node in place, as `with` reads it (`.content.value()`,
  `runtime.rs:137-150`), but calls neither `refresh_source` nor `track`: a signal is never stale,
  and the read must not make what runs right now depend on the signal. On a different value it
  writes as `set` does; on an equal one it does nothing. It asks no `Clone`.
- **Why the read is untracked.** In `crates/components/src/row_menu.rs:112-121` an effect compares
  the signal `shown` and writes it. Read with tracking, the effect would depend on `shown`, and its
  own write would wake it again in the same flush. The graph test pins this: an effect that writes
  its result through `set_if_changed` runs once per change of its source.
- **The sites.** Under `untracked`, outside any effect, where `untracked` does nothing (`track`
  returns at once without an observer, `runtime.rs:237-240`): `surface.rs:242`, `:263`, `:280`
  (start of a frame), `overlays.rs:152`, `:155` (`overlay_placed`, called by the host),
  `crates/catalog/src/file_pane.rs:95` (a handler). Under `untracked` inside an effect:
  `row_menu.rs:120`. With a tracked `get` and a clone, in handlers: `split_divider.rs:218`
  (`set_length`), `dropdown.rs:105` (`highlight`), and the private helper `set_changed` of
  `menu_navigation.rs:166-174` with eight calls at lines 100-133, which goes.
- **Equality of floats.** The value's `PartialEq` decides. `surface.rs:242` and `:263` already
  compare `ScrollArea` and `Size`, whose fields are `f32`, by their derived `PartialEq`.
  `overlays.rs:155` compares a bare `f32` by its bits because clippy's `float_cmp` refuses `!=`
  between floats in code; inside the generic method no lint applies. Under `PartialEq`, `0.0` and
  `-0.0` are equal and write nothing, and a NaN never equals itself, so it always writes.
- **Not checked.** Whether the edge shift of an overlay can be NaN. If it can, every placement wakes
  its readers, as `set` does today.
- **`set` stays.** It wakes whether or not the value differs: for a value without `PartialEq`, and
  for a write that must wake what depends on it even unchanged.
- **The limit of the gates.** No criterion proves that the comparison by hand is gone from every
  site; the tasks list them, and `set_changed` going is checked by the compiler.

# Gameplan

<!-- 1 phase: the method has no meaning apart from the sites it replaces. -->

### Phase 1: set-if-changed — a write that wakes only when the value changes

- [ ] `crates/reactive/src/runtime.rs`: `set_if_changed` beside `set` and `update`, by Knowledge;
  its doc says that an equal value wakes nothing and that the read makes nothing depend on it.
- [ ] `crates/reactive/tests/graph.rs`: an equal value wakes no effect and no memo; a different
  value wakes both; an effect that writes its result through `set_if_changed` runs once per change
  of its source; `0.0` then `-0.0` wakes nothing.
- [ ] `crates/reactive/tests/steady_allocations.rs`: the rounds also write through
  `set_if_changed`, an equal value and a different one, with no allocation.
- [ ] `crates/components` and `crates/catalog`: every site of Knowledge writes through
  `set_if_changed`; `set_changed` of `menu_navigation.rs` is removed.
- [ ] `crates/morok/docs/signals.md`: a row for `set_if_changed` in the table of methods; the
  sentence on value types names its `PartialEq`; the bullet on `set` in «What to avoid» says to
  write a value that may be unchanged with `set_if_changed`.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q set_if_changed crates/reactive/tests/graph.rs
```
- The tests of the graph cover the new write (exit 0).
```timeout=900s
cargo test -p morok-reactive --test graph
```
- An equal value wakes nothing, a different one wakes what depends on it, and an effect writing through it does not wake itself (exit 0).
```timeout=900s
cargo test -p morok-reactive --test steady_allocations
```
- The new write allocates nothing (exit 0).
```timeout=900s
cargo test -p morok-components
```
- The menus, the dropdown, the split view, the overlays and the followed scrolls, sizes and states behave as before (exit 0).
```timeout=60s
grep -q set_if_changed crates/morok/docs/signals.md
```
- The guide names the write (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide leads to every chapter and names every export (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).
