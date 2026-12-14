<!--
  SPEC-morok-typed-builders.md — the calls of the kit that panic on a shape a type can refuse no
  longer compile. 5 phases.

  DECISION BOUNDARY (fan of 2026-12-14, option B chosen on the recommendation): a builder that
  needs a part before it mounts carries a second type parameter that says whether the part was
  added, and `mount` exists only on the state that has it; menus get a type of their own for
  commands; a placeholder becomes an argument of the text elements. Rejected: A — the required
  part as an argument of `new` (the first option, the flexible pane): the first option stands
  apart from the others, the sidebar has to be rebuilt into groups because a heading comes before
  its first item, and almost every right call changes. Departure from the fan: no marker trait
  with `#[diagnostic::on_unimplemented]`; `mount` lives in an inherent impl of the filled state
  (Knowledge, «The error a wrong call gives»).
-->

# Baseline

- Prior spec: `docs/SPEC-morok-kit-classes.md`, closed by run 895526d9, committed as `6c9813f`,
  the head of `main` and of `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: an API review found panics in «What panics» (`crates/morok/docs/rules.md:54-59`)
  that a type can refuse at compile time.
- Exists and is not touched: `Slider::range` and its check of values at run time (`rules.md:57`);
  the panics of `ElementBuilder::accessible_…` without a role; the markup the components build;
  `MenuItem::separator().icon(…)` and `.disabled(…)`, which mean nothing and panic not.
- Out of scope: nested tree building, the next item of the review.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates, no new dependencies.
- `crates/components`: markers `NoOptions`, `WithOptions`, `NoFlexiblePane`, `WithFlexiblePane`
  and the type `MenuCommand`, each in a file of its own and exported from `src/lib.rs`;
  `radio_group.rs`, `segmented_control.rs`, `select.rs`, `tabs.rs`, `sidebar.rs`,
  `single_choice.rs`, `split_view.rs`, `split_pane.rs`, `menu_item.rs`, `view/mount.rs`,
  `view/element_builder.rs`, `text_field_parts.rs`; the tests that build these components.
- `crates/catalog`, `crates/teststand`: their calls take the new forms.
- `crates/morok/docs`: `rules.md`, `components.md`, `overlays.md`, `elements.md`, `pictures.md`,
  `index.md`.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, say why, and never mention phases, tasks or this spec; `docs/` is English.
- One type, one file; names over comments.
- One way: a right call keeps the shape it has today wherever a type can carry the rule; a wrong
  call does not compile, and nothing checks it again at run time.

# Knowledge

- **The panics today.** `SingleChoice::new` (`crates/components/src/single_choice.rs:34`) for
  RadioGroup, SegmentedControl, Tabs and Sidebar; `dropdown_of` (`crates/components/src/select.rs:134`)
  for `Select::mount` and `Select::mount_panel`; `SplitView::mount`
  (`crates/components/src/split_view.rs:63-68`); `SplitPane::collapsible`
  (`crates/components/src/split_pane.rs:58`); `MenuItem::note` and `MenuItem::on_choose`
  (`crates/components/src/menu_item.rs:94`, `:109`); `ElementBuilder::placeholder`
  (`crates/components/src/view/element_builder.rs:71`), through `ElementTree::set_placeholder`.
- **The state parameter.** `RadioGroup<Value, Options = NoOptions>`, and so `SegmentedControl`,
  `Select`, `Tabs` and `Sidebar`. `new` gives `NoOptions`; `option`, `segment`, `tab` and `item`
  exist on every state and give `WithOptions`; `label`, `disabled` and `heading` keep the state,
  so a sidebar still starts with a heading. `mount`, and `Select::mount_panel`, live in
  `impl<Value> …<Value, WithOptions>` alone. The markers are uninhabited enums carried in a
  `PhantomData`. The asserts of `single_choice.rs:34` and `select.rs:134` go with their
  `# Panics`: no caller reaches them without an option.
- **The error a wrong call gives.** Not checked by a run: rustc answers `Select::new(s).mount(m)`
  with E0599, no method `mount` for `Select<_, NoOptions>`, and a note that it was found for
  `Select<Value, WithOptions>`. The fan named a marker trait with
  `#[diagnostic::on_unimplemented]` for a text of the kit's own; whether 1.94 shows that text for
  an unsatisfied bound of an inherent method is not checked either, and the trait would add
  exported names for it, so the inherent impl stays. The phase quotes the message it sees in its
  harvest.
- **Loops that build.** A loop that rebinds a builder changes its type at the first item:
  `crates/catalog/src/catalog_window.rs:101-108` (the sidebar of the catalog) and
  `crates/catalog/src/disk_map.rs:83-85` (the segments of the views) add their first item before
  the loop, taken apart from the rest by a slice pattern.
- **The split view.** `SplitView<Flexible = NoFlexiblePane>`: `pane(SplitPane)` on both states
  adds a pane after those added; `flexible(content)` exists on `SplitView<NoFlexiblePane>` alone
  and gives `SplitView<WithFlexiblePane>`; `mount` exists there alone. `WithFlexiblePane` holds the
  content and the number of panes before it in private fields, so `mount` unwraps no `Option`;
  `NoFlexiblePane` is a unit struct with a private field. `Default` stays on
  `SplitView<NoFlexiblePane>`. `SplitPane::flexible` goes, `SplitPane::sized` is the one way to a
  pane, its length is no `Option`, and `collapsible` loses its assert. A divider still belongs to
  the sized pane beside it: after its pane before the flexible pane, before it after.
- **The menus.** `MenuCommand`: `new(label)`, a command that does nothing when chosen; `icon`,
  `shortcut`, `disabled`, `destructive`, `note`, `on_choose`; `impl From<MenuCommand> for MenuItem`.
  `MenuItem` keeps `submenu(label, items)`, `separator()`, `icon` and `disabled` (the stand gives
  a submenu an icon, `crates/teststand/src/suites/overlays.rs:75`), and loses `new`, `shortcut`,
  `destructive`, `note` and `on_choose`. `MenuItemKind` and the fields the panels read stay; `From`
  fills them. Lists stay `Vec<MenuItem>`, and a command enters one with `.into()`.
- **The placeholder.** `Mount::text_input(placeholder)` and `Mount::text_area(placeholder)` take
  it as `impl Into<Property<String>>`, and `ElementBuilder::placeholder` goes. Its one caller is
  `crates/components/src/text_field_parts.rs:80-88`; `ElementBuilder::edits` stays crate-private.
- **What does not compile.** `rules.md` gets a section «What does not compile» after «What
  panics»: for every wrong call a `rust,compile_fail` fence, and beside it the right form in a
  fence that compiles, built as the examples of `components.md` are (a function over
  `&mut Mount<'_>`). They run as doctests of the facade, `cargo test -p morok --doc guide::rules`.
  The function of a wrong call is named after the mistake, and the names of each phase carry its
  marker: `without_options` (`select_without_options`, `sidebar_without_options`, …),
  `without_a_flexible_pane`, `on_a_submenu` (`note_on_a_submenu`, `handler_on_a_submenu`, the
  separator beside them), `placeholder_on_a_plain_element`. None of the four is in `rules.md` at
  HEAD (checked). The opening of `rules.md` says a call a type can refuse does not compile.
- **Limits of the doctest gate.** Stable rustdoc does not check the error code of a
  `compile_fail` fence, so any error passes it; the twin that compiles shows the wrong call is
  the one difference. The filter `guide::rules` selects no doctest at HEAD (`rules.md` holds no
  `rust` fence, checked), libtest exits 0 when no test runs (known, not run), and from phase 2 on
  the fences of the phases before keep it green: a phase proves its own fences by `grep -q` of its
  marker.
- **The rows.** «What panics» loses `rules.md:54`, `:55`, `:56`, `:58` and `:59`; `Slider::range`
  (`:57`) stays. `components.md:108-109` (a group with no options panics) is rewritten; the rows
  `components.md:71`, `:72`, `:116`, `:130`, `:335`, `:336`, the examples at `:96`, `:242-244`,
  `:356-360`, `overlays.md:54-60`, `:88-90`, `:112`, `elements.md:27`, `:90` and `pictures.md:200`
  take the new forms. `index.md` gets rows for the five new exports, and its rows of `SplitPane`
  (`:85`) and `MenuItem` (`:91`) change.
- **Who calls.** From the recon: `MenuItem::new` 30 calls in 12 files, `.note(` 27 in 8,
  `.on_choose(` 8 in 6; `SplitView::new` 11 in 7; `Select::new` 9 in 6; `SegmentedControl::new` 8
  in 6; `Sidebar::new` 6 in 6; `RadioGroup::new` 6 in 4; `Tabs::new` 4 in 4 — the catalog, the
  stand, the tests of the components and the guide. The stand compiles under `cargo xtask check`;
  its etalons are not rendered again, as the markup does not change (not run).
- **The window tests.** `wire_main_path` lists every page in the sidebar
  (`crates/catalog/tests/wire_main_path.rs:346-352`) and opens Buttons, DiskMap, Images, Pickers
  and Scaffolding: the sidebar, the select, the segments of the disk map, the split view, and
  text fields found by their placeholder (`:390`, `:541`). `wire_devices` drives the row menus of
  the Devices page. No window test opens Controls (RadioGroup) or Collections (Tabs): their
  components are left to `controls_behaviour` and `collections`. Window tests run under
  `caffeinate -d -u` (project skill `window-test`).
- **Lint at HEAD.** `cargo xtask check` exits 0 at `6c9813f`; the working tree is unchanged by it.

# Gameplan

<!-- 5 phases: four families of builders, one after another, and the wire over the catalog. -->

### Phase 1: choice-options — a component with options mounts only once one is added

- [ ] `NoOptions` and `WithOptions` in files of their own, exported from `crates/components/src/lib.rs`.
- [ ] `RadioGroup`, `SegmentedControl`, `Select`, `Tabs` and `Sidebar` take the state parameter by
  Knowledge; the asserts of `single_choice.rs:34` and `select.rs:134` go with their `# Panics`.
- [ ] The catalog, the stand and the tests take the new types; the two loops add their first item
  before the loop.
- [ ] `rules.md`: the row of the components with options leaves «What panics»; the section «What
  does not compile» with the five wrong calls, named with `without_options`, and their right
  forms; the opening sentence. `components.md:108-109` rewritten; `index.md` rows for the two markers.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q WithOptions crates/components/src/lib.rs
```
- The markers are exported (exit 0).
```timeout=60s
grep -q without_options crates/morok/docs/rules.md
```
- The chapter of rules holds the fences of a component without options (exit 0).
```timeout=900s
cargo test -p morok --doc guide::rules
```
- The five wrong calls do not compile and their right forms do (exit 0).
```timeout=900s
cargo test -p morok-components --test controls_behaviour
```
- Radio groups and segmented controls behave as before (exit 0).
```timeout=900s
cargo test -p morok-components --test select_combobox
```
- Selects behave as before (exit 0).
```timeout=900s
cargo test -p morok-components --test collections
```
- Tabs behave as before (exit 0).
```timeout=900s
cargo test -p morok-components --test scaffold_behaviour
```
- Sidebars behave as before (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The index has a row for every export (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).

### Phase 2: split-panes — a split view mounts only with one flexible pane (order-only после фазы 1)

- [ ] `NoFlexiblePane` and `WithFlexiblePane` in files of their own, exported.
- [ ] `SplitView` and `SplitPane` by Knowledge; `SplitPane::flexible` and both asserts go.
- [ ] The catalog, the stand and the tests take `flexible(content)`.
- [ ] `rules.md`: the rows of `SplitView::mount` and `SplitPane::collapsible` leave «What panics»;
  «What does not compile» gains a view without a flexible pane, named with
  `without_a_flexible_pane`, a view with two, and `collapsible` on a flexible pane;
  `components.md:336`, `:356-360`; `index.md` rows.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q WithFlexiblePane crates/components/src/lib.rs
```
- The markers are exported (exit 0).
```timeout=60s
grep -q without_a_flexible_pane crates/morok/docs/rules.md
```
- The chapter of rules holds the fences of a split view without a flexible pane (exit 0).
```timeout=900s
cargo test -p morok --doc guide::rules
```
- The wrong split views do not compile and their right forms do (exit 0).
```timeout=900s
cargo test -p morok-components --test scaffold_behaviour
```
- Split views, their dividers and folding behave as before (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The index has a row for every export (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).

### Phase 3: menu-commands — only a command is chosen or carries a note (order-only после фазы 2)

- [ ] `MenuCommand` in `crates/components/src/menu_command.rs`, exported, with `From` for `MenuItem`.
- [ ] `MenuItem` by Knowledge; its asserts at `menu_item.rs:94` and `:109` go.
- [ ] The catalog, the stand, the tests and the guide build commands with `MenuCommand`.
- [ ] `rules.md`: the row of `MenuItem::on_choose` leaves «What panics»; «What does not compile»
  gains `on_choose` and `note` on a submenu, named with `on_a_submenu`, and on a separator;
  `components.md:242-244`, `overlays.md:54-60`, `:88-90`, `:112`, `pictures.md:200`; `index.md` rows.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q MenuCommand crates/components/src/lib.rs
```
- The command type is exported (exit 0).
```timeout=60s
grep -q on_a_submenu crates/morok/docs/rules.md
```
- The chapter of rules holds the fences of a handler and a note on a submenu (exit 0).
```timeout=900s
cargo test -p morok --doc guide::rules
```
- A handler or a note on a submenu or a separator does not compile, on a command it does (exit 0).
```timeout=900s
cargo test -p morok-components --test overlays_behaviour
```
- Menus and context menus behave as before (exit 0).
```timeout=900s
cargo test -p morok-components --test menu_note_rows
```
- Notes under commands are laid out as before (exit 0).
```timeout=900s
cargo test -p morok-components --test row_menu
```
- Row menus behave as before (exit 0).
```timeout=900s
cargo test -p morok-components --test row_list
```
- Row lists with menus behave as before (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The index has a row for every export (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).

### Phase 4: text-placeholder — a placeholder only on text the user edits (order-only после фазы 3)

- [ ] `Mount::text_input` and `Mount::text_area` take the placeholder; `ElementBuilder::placeholder` goes.
- [ ] `text_field_parts.rs` passes it.
- [ ] `rules.md`: the row of `ElementBuilder::placeholder` leaves «What panics»; «What does not
  compile» gains a placeholder on an element that edits no text, named
  `placeholder_on_a_plain_element`; `elements.md:27`, `:90`.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q placeholder crates/components/src/view/mount.rs
```
- The text elements take the placeholder (exit 0).
```timeout=60s
grep -q placeholder_on_a_plain_element crates/morok/docs/rules.md
```
- The chapter of rules holds the fence of a placeholder on an element that edits no text (exit 0).
```timeout=900s
cargo test -p morok --doc guide::rules
```
- A placeholder on an element that edits no text does not compile, on a text input it does (exit 0).
```timeout=900s
cargo test -p morok-components --test scaffold_behaviour
```
- The search field shows its placeholder as before (exit 0).
```timeout=900s
cargo test -p morok-components --test select_combobox
```
- The combobox shows its placeholder as before (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- Every chapter is reachable and its paths exist (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).

### Phase 5: wire — the catalog runs its windows over the new forms (потребляет фазы 1-4: the typed builders, MenuCommand, the placeholder argument)

- [ ] Run the window tests of the main path and of the devices page under `caffeinate -d -u`, by
  Knowledge; what they find is fixed in the kit or the catalog.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-catalog --test wire_main_path
```
- The sidebar, the select, the segments, the split view and the text fields of the catalog work in its window (exit 0).
```timeout=900s
cargo test -p morok-catalog --test wire_devices
```
- The row menus of the Devices page choose their commands (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).
