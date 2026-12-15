<!--
  SPEC-morok-nested-children.md — an element and its children are written top-down: the builder
  takes its children as a closure over the Mount. 4 phases.

  DECISION BOUNDARY (fan of 2026-12-14, option A chosen with the corrections of a review):
  `ElementBuilder::children(|mount| [..])`, one closure for all the children of an element;
  `child(id)` goes. Rejected: B — a closure per child, `child(|mount| ..)`: like `show` and
  `for_each`, but five closures in the file pane where A has two, and a list of children has to
  be boxed closures or a loop that builds inside out again; C — a macro `ui!`: a language to learn,
  no rustfmt inside it, errors that point into the macro, a builder still needed under it, a new
  crate; the implicit parent (what a closure creates goes into its parent by itself): hides where
  an element goes and rebuilds every component of the kit; elements as values mounted at the end:
  removes `.id()` and the order of building, but is another model of components and allocates a
  description of the tree. Taken from the review: the kit keeps `children(|_| [..])` where an id
  is needed outside; the shape is proven by an agent-judged criterion, not by a rename; the order
  of creation is a test of its own; the API, the guide and the catalog go before the kit. Departure
  from the review: its count took the `let` line for a use (Knowledge, «Where the review's count
  goes»).
-->

# Baseline

- Prior spec: `docs/SPEC-morok-typed-builders.md`, closed by run dbdb5b9c, its last commit
  `ea3d6cb`, the head of `main` and of `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: an API review found the tree built inside out — `crates/catalog/src/file_pane.rs:62-101`
  builds icon, path and summary, then the header of them, then the table, and the root last — and
  the guide teaching it: «children are built first and the parent last» (`elements.md:45`).
- Exists and is not touched: the model of components, a function `(&mut Mount<'_>) -> ElementId`;
  `show` and `for_each` and the `'static` of their content; `Mount::build(element)`; the
  components that take a built element — `Tooltip::mount(mount, target)`
  (`crates/components/src/tooltip.rs:35`), `ContextMenu::mount(mount, target)`
  (`context_menu.rs:61`), `Popover::attach` (`popover.rs:72`), `Menu::attach` (`menu.rs:65`);
  `ElementBuilder::id()`; the markup the components build.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates, no new dependencies.
- `crates/components`: `src/view/element_builder.rs` (`children`; `child` goes); the 31 files of
  the kit that call `child`; `tests/view_model.rs` and five more tests.
- `crates/catalog`: `src/page_layout.rs`, `src/file_pane.rs`, `src/file_manager.rs`,
  `src/catalog_window.rs`, `src/disk_map.rs` and the pages; `tests/wire_main_path.rs`.
- `crates/morok`: `docs/elements.md`, `components.md`, `overlays.md`, `text.md`, `signals.md`;
  seven window tests.
- `crates/teststand`: `src/suites/scaffold.rs`, `src/suites/overlays.rs`.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, say why, and never mention phases, tasks or this spec; `docs/` is English.
- One type, one file; names over comments.
- One way: an element is given its children by `children` alone. A child is built inside the
  closure of its parent; an id built before its parent is given only when it is needed outside
  the closure — by an effect, a handler, a component that takes a built element, or as the value
  returned.

# Knowledge

- **The method.** `ElementBuilder::children(build)` calls `build` once, before it returns, with
  the Mount the builder borrows, and appends what `build` returns, in its order, after the
  children the element has at the moment of the call. `build` is `FnOnce(&mut Mount<'_>) ->
  Children` with `Children: IntoIterator<Item = ElementId>` and no `'static`: unlike the content
  of `show` and `for_each` (`element_builder.rs:194-241`), which an effect mounts later, it runs
  at once, so it may borrow the locals of the component. The doc comment says so, or the
  signature gets copied from `show`. The exact lifetime of the Mount in the signature is the one
  the borrow checker accepts (not checked by a run).
- **What returns the children.** A fixed set is an array:
  `[mount.text("Notes").id(), Button::new(..).mount(mount)]`; two chains in one array compile
  while `ElementBuilder` has no `Drop` (it has none, grep of `crates/components/src/view`; the
  array itself not checked by a run). A loop collects into a `Vec` inside the closure: a lazy
  iterator over `mount` would outlive the borrow of the closure (not checked by a run). Ids built
  before are given as `children(|_| [rail, fill])`, or `children(|_| lines.iter().copied())`,
  which borrows a local — allowed, as `build` is not `'static`.
- **Why `.id()` stays.** Every `ElementBuilder` holds the `&mut Mount`, so two builders cannot be
  alive at once: each chain inside the closure ends in `.id()` before the next begins. The nested
  form changes the order of the code, not `.id()`; it is a property of the model.
- **Calls in turn.** `children` may be called again and between `show` and `for_each`: each puts
  its elements after the children the element has at the moment of the call, as both fragments
  do, and `ChildFragments::open` (`crates/components/src/view/child_fragments.rs:17-26`) counts
  them as fixed children before a fragment, as it counts those of `child` today. A fixed child
  after a fragment — a footer under a list — is `.children(..).show(..).children(..)`. The tests
  `show_mounts_its_content_while_the_condition_holds_between_the_children_around_it`
  (`crates/components/tests/view_model.rs:191`) and
  `two_fragments_of_one_parent_keep_their_places_among_its_children` (`:284`) prove it once they
  build on `children`.
- **The order of creation.** `Mount::element` creates the element at the call
  (`crates/components/src/view/mount.rs:61-64`), so in the nested form a parent is created before
  its children. The numbers of `ElementId` change, and so does the order in which the effects of
  bindings first run: `Runtime::effect` queues a new effect at the back
  (`crates/reactive/src/runtime.rs:97-100`) and `run_queued_effects` takes from the front
  (`:213-214`), so the bindings of a parent now run before those of its children. Tab order
  (`crates/core/src/input/tab_order.rs:70-117`) and the children of accessibility nodes
  (`crates/core/src/accessibility/accessibility_pass.rs:61-68`) follow the child lists of the
  tree, not ids (read, not run); no attribute of the stand's markup carries an id
  (`crates/teststand/src/markup.rs:16-28`). Code or tests that lean on the order of the first
  flush or on the numbers of ids were not searched for: the test `…built_nested…` of
  `view_model.rs` builds one subtree both ways — its children first and given by id, and nested —
  with focusable elements, a bound class and text and a `show`, and after the first frame compares
  the child lists, the order Tab gives focus, the accessibility nodes and the bound values. The
  kit phase runs every test of the components after its own order flips.
- **The page layout.** `page`, `filled_page`, `section`, `filled_section`, `row` and `column`
  (`crates/catalog/src/page_layout.rs`) take what they lay out as a closure over the Mount, as
  `children` does, instead of `&[ElementId]`:
  `page(mount, "Buttons", |mount| [section(mount, "Push buttons", |mount| row(mount, |mount| [..]))])`.
  Their 12 caller files in the catalog change with them, so the layout goes with the catalog,
  not with the method.
- **Where the review's count goes.** Counted per function — the name of the argument stands only
  at its `let` and its `child` call; a field of the same name is taken for a use (`place.icon`
  for `icon`), so the second number is high: the kit 68 calls — 28 nest, 27 use the id elsewhere,
  13 take a parameter or a loop; the catalog 88 — 49, 32, 7; the chapters 35 — 18, 11, 6. The
  review counted the `let` line as a use (50 of 69, 59 of 88): `slider.rs:79-81` builds rail,
  fill and thumb only to give them at `:125-127`. So the kit nests where its ids serve nothing
  else and keeps `children(|_| [..])` for the rest: a kit phase that writes `|_|` everywhere is
  not done.
- **Who calls `child`.** `crates/components/src` 69 calls in 31 files; `crates/catalog/src` 88
  in 14; the chapters 35 in 5 — `elements.md` 7, `components.md` 6 (`:26`, `:103`, `:186`,
  `:236`, `:295`, `:366`, the workbench included), `text.md` 6 (`:101-111`), `overlays.md` 2
  (`:85`, `:166`), `signals.md` 2 (`:100`, `:164`); `crates/components/tests` 22 in 6;
  `crates/morok/tests` 23 in 7, all window tests (`app_icons`, `button_interaction`,
  `video_frames`, `images`, `overlay_windows`, `drag_windows`, `multiple_windows`);
  `crates/teststand/src/suites` 3 in 2.
- **The chapter of elements.** `elements.md:3-16` (what a component is, the first example),
  `:42-60` («The builder»: the sentence «children are built first and the parent last» goes; the
  nested form, when `children(|_| [..])` is right, why `.id()` stays), `:135-147`, `:289-296`,
  `:298-310` («Children that come and go»: «`child` appends an element for good» becomes
  `children`). The chapter teaches `children` alone from the first phase on. `index.md:119` and
  `overview.md:60` name children in words and stay.
- **Proof of the shape.** No gate can read whether an id is needed outside its closure: the
  executable criteria grep for markers and run the tests, and the agent-judged criterion of each
  phase reads the files of the phase against the convention «One way». A phase that renames
  `child(a).child(b)` to `children(|_| [a, b])` where `a` and `b` serve nothing else passes every
  executable gate and fails that one.
- **`child` goes.** `awk /fn.child..mut/{exit(1)} <file>` exits 1 at the first line that matches
  and 0 when none does: `/usr/bin/awk` gave 0 on the builder without `child` and 1 on the builder
  of `ea3d6cb`. `grep -L` does not serve: the gate runs `/usr/bin/grep` (BSD 2.6.0), which exits
  1 when it lists the file and 0 when a line matches — run 9ed24eaa escalated on it; the grep of
  the agent's shell is ugrep, which exits the other way. `fn.child..mut` matches `fn child(&mut`
  and not `fn children(&mut`. The calls of `child` that would be left fail to compile: the catalog, the
  tests and the stand under clippy `--all-targets`, the chapters as doctests, both inside
  `cargo xtask check`.
- **No test opens the file manager.** `wire_main_path` lists every page in the sidebar
  (`crates/catalog/tests/wire_main_path.rs:346-352`) and opens Buttons, Pickers, Images, DiskMap
  and Scaffolding; the file manager (`Page::FileManager`, `crates/catalog/src/page.rs:30`) is
  opened by no test. The stand's suite `screens` builds it as the catalog does
  (`crates/teststand/src/suites/screens.rs:48`), but the etalons of screens, scaffold, button and
  overlays were last rendered at `0b66dba`, the stylesheet changed after them at `1387c5d`, and
  run e0c80b75 found them stale (memory, not rerun): the stand is no gate here. The wire phase
  adds the file manager to `wire_main_path`; until then the pane is proven by compiling alone.
- **Window tests.** Under `caffeinate -d -u` (project skill `window-test`). `wire_main_path`
  needs the front: with Chrome in full screen its drags hit Chrome's window, with Ghostty in front
  it failed on «the system kept another application in front», with Finder put in front by
  `open -a Finder` right before the run it passed (run dbdb5b9c). `wire_desktop` raises its window
  without activating and needs no front. The seven window tests of `crates/morok` take the new
  form and compile under `cargo xtask check`; none of them runs in this spec — a limit: the order
  of creation lives in the components, which their headless tests cover, and the platform under
  the windows gets a tree of the same shape.
- **Lint at HEAD.** `cargo xtask check` exits 0 at `ea3d6cb`; `git status --porcelain` is the
  same before and after it.

# Gameplan

<!-- 4 phases: the method with the chapter and the file pane, the catalog and the guide, the kit, the wire. -->

### Phase 1: nested-children — an element takes its children as a closure; the chapter of elements and the file pane are written top-down

- [ ] `ElementBuilder::children(build)` by Knowledge «The method» and «What returns the children»;
  `child` stays until the kit gives it up.
- [ ] `view_model.rs`: the tests at `:191` and `:284` build on `children`; a test that the closure
  borrows a local and its elements come in its order; the test `…built_nested…` by Knowledge
  «The order of creation».
- [ ] `elements.md` by Knowledge «The chapter of elements».
- [ ] `file_pane.rs` builds the pane top-down: the root with its handler, inside it the header
  with icon, path and summary, then the table.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q fn.children crates/components/src/view/element_builder.rs
```
- The builder has the method (exit 0).
```timeout=60s
grep -q built_nested crates/components/tests/view_model.rs
```
- The test of the order of creation exists (exit 0).
```timeout=60s
grep -q children..mount crates/catalog/src/file_pane.rs
```
- The file pane builds inside a closure over the Mount (exit 0).
```timeout=900s
cargo test -p morok-components --test view_model
```
- Children come in order and in turn with fragments, and a tree built nested equals one built inside out (exit 0).
```timeout=900s
cargo test -p morok --doc guide::elements
```
- The examples of the chapter of elements compile and run (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).

**Done when (AGENT-JUDGED):** `file_pane.rs` and every example of `elements.md` build each element inside the closure of its parent, and an id built before its parent is given only where it is needed outside the closure (convention «One way»); agent-judged because whether an id is needed outside is a reading of the code that no pattern decides.

### Phase 2: catalog-guide — the catalog and the chapters build top-down (потребляет фазу 1: ElementBuilder::children)

- [ ] `page_layout.rs` by Knowledge «The page layout».
- [ ] The pages of the catalog, `catalog_window.rs`, `file_manager.rs` and `disk_map.rs` build
  top-down; no `child` is left in `crates/catalog/src`.
- [ ] `components.md`, `overlays.md`, `text.md` and `signals.md` by Knowledge «Who calls `child`»:
  their examples nest.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q children..mount crates/catalog/src/page_layout.rs
```
- The page layout builds inside closures over the Mount (exit 0).
```timeout=900s
cargo test -p morok --doc guide
```
- Every example of the guide compiles and runs over the real `children` (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).

**Done when (AGENT-JUDGED):** `page_layout.rs`, the files of the catalog the phase changed and the examples of the four chapters build each element inside the closure of its parent, and an id built before its parent is given only where it is needed outside the closure (convention «One way»); agent-judged because whether an id is needed outside is a reading of the code that no pattern decides.

### Phase 3: kit-children — the kit, its tests and the stand give children by children alone (потребляет фазу 1: ElementBuilder::children; order-only после фазы 2)

- [ ] The 31 files of `crates/components/src` give children by `children`: a child built only to
  be given nests, the rest by convention «One way».
- [ ] `crates/components/tests`, `crates/morok/tests` and `crates/teststand/src/suites` take
  `children`.
- [ ] `ElementBuilder::child` goes.

**Done when (EXECUTABLE):**
```timeout=60s
awk /fn.child..mut/{exit(1)} crates/components/src/view/element_builder.rs
```
- The builder has no `child` (exit 0 when the line is absent).
```timeout=900s
cargo test -p morok-components --tests
```
- Every test of the components passes after the kit's order of creation flips, over the real `children` (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).

**Done when (AGENT-JUDGED):** the files of `crates/components/src`, the tests and the stand the phase changed build each element inside the closure of its parent, and an id built before its parent is given only where it is needed outside the closure (convention «One way», Knowledge «Where the review's count goes»); agent-judged because whether an id is needed outside is a reading of the code that no pattern decides.

### Phase 4: wire — the catalog runs its windows over the nested tree (потребляет фазы 1-3: children, the page layout, the kit)

- [ ] `wire_main_path.rs` opens the file manager page and finds both panes: the path of each
  place in its header and its entries in its table (project skill `window-test`; Knowledge «No
  test opens the file manager»).
- [ ] Run `wire_main_path` and `wire_desktop` by Knowledge «Window tests»; what they find is
  fixed in the kit or the catalog.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q FileManager crates/catalog/tests/wire_main_path.rs
```
- The main path opens the file manager (exit 0).
```timeout=900s
cargo test -p morok-catalog --test wire_main_path
```
- The pages, the sidebar, the file manager and the kit's components work in the catalog's window (exit 0).
```timeout=900s
cargo test -p morok-catalog --test wire_desktop
```
- Tab and the keys walk the focused list of the Rows page in the nested tree (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the examples of the guide are clean (exit 0).
