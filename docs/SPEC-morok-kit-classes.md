<!--
  SPEC-morok-kit-classes.md — `Application::new` refuses a style sheet that does not hold the
  classes of the kit under their IDs, instead of a panic when a panel opens. 1 phase.

  DECISION BOUNDARY (fan of 2026-12-14, option A chosen on the recommendation): every class of
  the kit is checked by its name at its ID, in `Application::new`, which returns a new error of
  the facade; the fields of `Styles` stay open. Rejected: B — `Styles` with closed fields and a
  checking constructor: the error comes from `Styles::new`, not from `Application::new` as the
  task asks, and every application builds its `Styles` through a `Result`. C — `overlay_surface`
  alone: the other classes of the kit keep panicking or taking the rules of another class.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-set-if-changed.md`, closed by run 89df0d98, committed as
  `553cf27`, the head of `main` and of `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: an API review found that a style sheet compiled without the stylesheets of the kit
  first fails only when a user opens a popover (`crates/morok/docs/rules.md:59`).
- Exists and is not touched: the order `generate_application` gives the stylesheets
  (`crates/css/src/build_script.rs:56`); the fields of `Styles`; `RendererError` and what returns
  it besides `Application::new`; the components layer, whose `Surfaces::open_overlay` still panics
  on such a sheet, as its documentation says.
- Out of scope: the themes of `Styles` (a tokens file without a token of the kit is refused when
  it compiles, `compile_application_tokens`); the panics a type can prevent
  (`MenuItem::on_choose`, `SplitView`, components without options, `placeholder`), a spec of their
  own.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates, no new dependencies.
- `crates/style`: `StyleSheet::first_class_out_of_place` in `src/style_sheet.rs`.
- `crates/morok`: `ApplicationError` in `src/application_error.rs`, exported; `Application::new`
  in `src/application.rs`; the test `tests/application_styles.rs` (`harness = false`); the
  chapters `docs/rules.md`, `docs/overlays.md`, `docs/application.md`, `docs/pictures.md`,
  `docs/signals.md`, `docs/index.md`.
- `crates/components`: tests in `tests/style_tables.rs`.
- `crates/catalog`: `Catalog::launch` in `src/catalog.rs`; a test in `tests/style_tables.rs`.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, say why, and never mention phases, tasks or this spec; `docs/` is English.
- One type, one file; names over comments.
- One way: a style sheet reaches the kit through `Application::new` alone, and the check runs
  there, once.
- `RendererError` stays the error of the platform: the facade wraps it, and it never learns of
  classes.

# Knowledge

- **Where it panics.** `ElementTree::add_class` only pushes the class
  (`crates/core/src/element_tree.rs:386-393`). The panic is `StyleSheet::class_style`
  (`crates/style/src/style_sheet.rs:29-35`), `&self.classes[class.index()]`, called for every
  class of an element by `keyed_rule_positions` (`crates/core/src/style/style_resolver.rs:95-100`).
- **More than panels.** Read from the code, not run: a sheet shorter than the kit's panics for
  every class of the kit past its end, whatever component holds it; a sheet that holds other
  classes at those IDs gives a component of the kit the rules of another class, silently.
  `rules.md:59` names one case of it.
- **The contract.** The ID of a class is the position of the first appearance of its name in the
  stylesheets as compiled, and the name stays in `classes[id].name`
  (`crates/style/src/class_style.rs`). A sheet keeps the classes of the kit when, at every index
  of `morok_components::styles::STYLE_SHEET.classes`, it holds a class of the same name. Rules
  are not compared: an application may add rules for the classes of the kit.
- **The method.** `StyleSheet::first_class_out_of_place(&self, base: &StyleSheet) ->
  Option<Class>`: the first class of `base`, in the order of IDs, that `self` does not hold under
  the same ID by name, or none. A sheet shorter than `base` answers with the first class past its
  end.
- **The error.** `ApplicationError` in the facade: `Renderer(RendererError)` and
  `KitClassOutOfPlace` with the name of the class. `Display` says which class of the kit the sheet
  does not hold where the components look for it, and that the stylesheets of the kit come
  first; `Error::source` gives the `RendererError`; `From<RendererError>` lets a `main` that also
  adds icons use `?` on both.
- **The order in `Application::new`.** The check runs before `morok_platform::Application::new`:
  it needs no Metal, and a refused sheet creates nothing. The `# Panics` of the main thread stays:
  the platform still asserts it for a sheet that passes.
- **What passes.** `Styles::of_kit()` is the kit's own sheet. The catalog compiles the stylesheets
  of the kit first through `generate_application`, which `crates/catalog/tests/style_tables.rs`
  already checks against the build; that test gains the check of the method.
- **Who sees the new type.** Ten examples of the guide declare `fn main() -> Result<(),
  RendererError>`: five in `application.md`, four in `pictures.md`, one in `signals.md`; they
  return `ApplicationError`. `Catalog::launch` (`crates/catalog/src/catalog.rs:176`) returns it,
  and `crates/catalog/src/main.rs` prints any error by `Display`. The tests of `crates/morok` that
  call `Application::new(…).expect(…)` stay as they are.
- **The index of the guide.** `crates/morok/tests/guide.rs` wants a row of
  `crates/morok/docs/index.md` for every name `crates/morok/src/lib.rs` exports: `ApplicationError`
  gets one, and the row of `RendererError` (`index.md:20`) no longer calls it the error of
  `Application::new`.
- **The test of the application.** `tests/application_styles.rs` runs on the main thread
  (`harness = false`): `Application::new` accepts `Styles::of_kit()`, and refuses a sheet compiled
  from a stylesheet of the application before those of the kit (`compile_stylesheets` over
  `KIT_TOKENS` and `STYLESHEETS`, as `crates/components/tests/style_tables.rs` does), naming the
  first class of the kit. It opens no window, so the display and the front do not matter.
- **The components layer.** `Surfaces::open_overlay`
  (`crates/components/src/view/surfaces/overlays.rs:33-35`) keeps its `# Panics`: `Surfaces` can
  be given any sheet without `Application`. The row of `rules.md` is about the application, which
  can no longer hand it one.

# Gameplan

<!-- 1 phase: the method, the error and the documentation make one observable change. -->

### Phase 1: kit-classes — the application refuses a style sheet that moved the classes of the kit

- [ ] `crates/style/src/style_sheet.rs`: `first_class_out_of_place`, by Knowledge.
- [ ] `crates/components/tests/style_tables.rs`: the kit's sheet and a host compiled after the
  kit hold every class in place; a host compiled before the kit answers with the first class of
  the kit; a sheet shorter than the kit's answers with the first class past its end.
- [ ] `crates/morok`: `ApplicationError` in a file of its own, exported; `Application::new` checks
  the sheet first and returns it.
- [ ] `crates/morok/tests/application_styles.rs` with its `[[test]]`, `harness = false`, by
  Knowledge.
- [ ] `crates/catalog`: `Catalog::launch` returns `ApplicationError`; `tests/style_tables.rs`
  checks that the sheet of the catalog holds every class of the kit in place.
- [ ] `crates/morok/docs`: the ten examples return `ApplicationError`; `index.md` has its row
  and the row of `RendererError` changed; `rules.md` moves the row of the panels from «What
  panics» to «What fails without a panic», says the refusal in the bullet «The stylesheets of the
  kit first» and names `ApplicationError::Renderer` where `Application::new` returned
  `RendererError`; `overlays.md` says the application refuses such a sheet instead of a panic.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q first_class_out_of_place crates/components/tests/style_tables.rs
```
- The tests of the style tables cover the check (exit 0).
```timeout=900s
cargo test -p morok-components --test style_tables
```
- The kit's sheet and a host after it pass; a host before it and a short sheet name the first class out of place (exit 0).
```timeout=900s
cargo test -p morok --test application_styles
```
- `Application::new` accepts the kit's sheet and refuses a moved one with the name of the class (exit 0).
```timeout=900s
cargo test -p morok-catalog --test style_tables
```
- The sheet of the catalog holds every class of the kit in place (exit 0).
```timeout=60s
grep -q KitClassOutOfPlace crates/morok/docs/rules.md
```
- The rules name the refusal (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The index has a row for the new export, and every chapter is reachable (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).
