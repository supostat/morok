<!--
  SPEC-morok-inline-text.md — paragraphs of inline elements of different styles, and static text
  the user selects with the pointer and the keys and copies. 6 phases.

  DECISION BOUNDARY (fan of 2026-12-14, option A chosen on the recommendation): `display: inline`
  joins the CSS subset, and an element with inline children lays them out as one paragraph; the
  application parses markdown; a selection runs across elements inside a `user-select: text`
  region. Rejected: B — a list of styled fragments inside one Text: a second path for styles,
  states, hit testing and accessibility beside elements. C — a markdown component in the kit:
  one dialect imposed on every application, and the dialect of HEMERA differs (bare links,
  its own link policy, lists nested by indentation).
-->

# Baseline

- Prior spec: `docs/SPEC-morok-overflow-wrap.md`, closed by run e0c80b75, committed as `1387c5d`,
  the head of `main` and of `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: the chat feed of HEMERA moves from a web view to MOROK. Its answers are markdown built
  as DOM today (`../HEMERA/Packages/ChatWeb/Sources/ChatWeb/Feed/markdown.js`), styled by
  `feed.css:243-266`: inline code with a background, a border, a radius and padding; links with an
  underline on `:hover`; tables, quotes, nested lists.
- Locked decision 12 (`docs/GRILL-morok.md:137`, plain text only) is amended by this spec.
- Exists and is not touched: edited texts (`TextInput`, `TextArea`), their selection, history and
  input; a `Text` with the initial `display: block` lays out as today; the budgets of
  `crates/bench/budgets.toml`.
- Out of scope: parsing markdown (the application's); the HEMERA repository (read only);
  `vertical-align`, `inline-block`, a block inside an inline element; dragging selected text;
  reporting a static selection to assistive technologies; styled text inside edited texts.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates, no new dependencies.
- `crates/style`: `Display::Inline`; `UserSelect` and its declaration.
- `crates/css`: `display` takes `inline`; the row `user-select`; `docs/css-subset.md` rendered anew.
- `crates/core`: `TextRun`, `TextRequest` of runs, `ShapedRun.source`, the runs of every measured
  line; the inline formatting context (paragraph roots, anonymous blocks, line boxes of mixed
  fonts, fragments of inline elements); painting, hit testing and accessibility bounds of inline
  elements; the static selection with its pointer, keys, copy and painting.
- `crates/platform`: `CoreTextShaper`, `TypesetText`, `MeasureKey` set and cache paragraphs of runs.
- `crates/teststand`: an inline element is a `span`; the cases `text-inline`,
  `text-inline-leading`, `text-inline-blocks`, `text-selected` of the suite `primitives`.
- `crates/catalog`: the page `Answer`; the window test `wire_rich_text`.
- `crates/bench`: the scenario `stream-text`.
- `docs/GRILL-morok.md`, `docs/MOROK-ARCHITECTURE.md`, the guide `crates/morok/docs/text.md`.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, say why, and never mention phases, tasks or this spec; `docs/` is English.
- One way: a plain text is a paragraph of one run. The layout pass, the text layout pass, the
  editable layout pass and the placeholder build requests of runs; there is no second path for
  plain text.
- Chrome is the reference: where the kit and the pinned Chrome differ, the kit follows Chrome.
- The buffers of shaping, line layout and selection live in scratch that keeps its capacity; a
  steady frame allocates nothing.
- A suite of the stand never takes class names of the kit.
- `crates/bench/budgets.toml` is not edited.

# Knowledge

- **Inline-level.** An element is inline-level when its computed `display` is `inline`. Only
  `Text` and `Element` are; any other role with `display: inline` is laid out as `block`. A
  child of a flex or grid container is blockified, as CSS has it: `inline` there lays out as
  `block`.
- **The paragraph.** A block container whose children are all inline-level is a paragraph root:
  its inline descendants, in tree order through inline elements, are set as one paragraph. Taffy
  sees the root as a leaf measured through the paragraph; `child_ids` and `child_count`
  (`crates/core/src/layout/layout_pass.rs`, `child_nodes.rs`) show none of its inline children.
  A run of inline children among block siblings forms an anonymous block, as CSS has it; its node
  ID is marked by a bit above the generation, as `text_run_node` marks the nodes of text runs
  (`crates/core/src/editing/text_runs.rs:26`). A block-level child of an inline element panics
  at layout, naming the element.
- **The text of a paragraph.** The texts of its inline `Text` elements joined in tree order;
  inline `Element`s add no characters. White space is processed across the whole paragraph, each
  text by its own `white-space`: a collapsible space after a collapsible space of the run before
  is removed, as CSS Text 3 has it.
- **Runs.** One `TextRun` per inline `Text`: the bytes of the paragraph text it covers, the font
  and letter spacing of its style, and a space before and after it. The space before is the sum
  of `margin-left`, `border-left-width` and `padding-left` of every inline element that opens at
  the run, the outermost first; the space after likewise, of those that close at it. The spaces
  count in the width of a line and in its breaking. The space before stays on the line of the
  first character of the run, the space after on the line of its last.
- **The port.** `TextRequest { text, runs, overflow_wrap, width }`. `measure` also fills, for
  every line, its first and last run into a buffer the caller keeps: the height of a line depends
  on the runs on it. `ShapedRun.source` is the number of the request run its glyphs come from.
  Core Text sets the runs as one attributed string with the font and the kern of each range.
- **The line box (CSS 2.1 §10.8).** On every line the strut of the paragraph root, the inline box
  of every run and that of every inline element with a run on the line stand on one baseline.
  Each box reaches its ascent plus the half leading of its own font and `line-height` above the
  baseline, and its descent plus the other half below. The line box runs from the highest top to
  the lowest bottom, so a monospace run can make a line taller than `line-height`. `LineBox`
  carries its own height; lines stack. Device pixels are rounded as `LineMetrics::of` rounds
  them (`crates/core/src/text/line_metrics.rs`).
- **Fragments.** Every inline element has one fragment per line it reaches. A fragment runs
  sideways from its first glyph, less the element's left padding and border on its first
  fragment, to its last glyph, plus the right ones on its last fragment. Upright it covers the
  content area of the element's own font plus its vertical padding and border, which do not move
  the line, as in CSS. Backgrounds, borders and radii are painted per fragment with
  `box-decoration-break: slice`: the left edge on the first fragment, the right on the last.
- **Painting.** A paragraph paints with its root in the order of CSS 2.1 Appendix E: the
  backgrounds and borders of the inline boxes in tree order, then the runs, each in the color of
  its `Text`, an underline below the glyphs and a line through above them
  (`crates/core/src/paint/box_painter.rs:129-169`, per run now).
- **Hit testing.** A point inside a fragment hits the innermost inline element whose fragment
  holds it, otherwise the paragraph root. Pointer states (`:hover`, `:active`) and handlers of an
  inline element work as those of a box. The node of an inline element has the union of its
  fragments as its bounds; a link is an inline `Element` with the accessible role `Link`.
- **Invalidation.** A change of the text or the style of an inline element marks its paragraph
  root `Dirty::TEXT` and drops the layout caches of the root and its ancestors only, so siblings
  keep theirs. Read in `text_layout_pass.rs:37-45` and `element_tree.rs:440-470`, not checked by
  a run: `MonospaceShaper.shaped_texts` proves that a growing last paragraph is the only text
  shaped again.
- **The stand.** An inline element is a `span`, a `Text` keeps `data-text`. Boxes are collected
  from `div, svg, img` (`crates/teststand/src/chrome_side.rs:56`, `:67`), and the side of the kit
  leaves inline elements out of its list, so both compare the same boxes and the pixels cover
  inline content. A manifest holds the hash of the stylesheet of its suite: new rules in
  `primitives.css` make all 13 present cases stale, and `etalons render primitives` must render
  their pictures and boxes unchanged.
- **Suites red at HEAD.** By the corpus note of 2026-12-10, `check all` is red on stale etalons
  of `button`, `overlays`, `scaffold` and `screens`; they are not gates here. A gated suite that is
  red is run on HEAD first, before anything is changed for it.
- **`user-select`.** Takes `none` or `text`, inherited, initially `none`. The initial value of CSS
  is `auto`, but the labels of the kit stay unselectable as they are today. Cases declare the
  value explicitly, so Chrome agrees.
- **The static selection.** One per tree. Its anchor and head are each a `Text` and a byte offset
  into its text at a character boundary. Its region is the outermost ancestor-or-self of the
  pressed text whose `user-select` is `text`, and it never leaves that region. It runs through the
  `Text`s of the region in tree order and skips `user-select: none` subtrees.
- **The pointer.** A press of the primary button on a selectable text collapses the selection
  there, with no caret drawn. A drag extends it by `DragUnit`
  (`crates/core/src/editing/selection_drag.rs`): a double press selects a word, a triple press
  the text of the paragraph root. Shift and a press extend it. A press outside every region clears
  it.
- **The keys.** An edited text with focus takes keys first. Otherwise Shift with Left or Right
  extends by a character, Shift-Option by a word, Shift with Up or Down by a line keeping its
  column. ⌘A selects the whole region of the selection. ⌘C copies, both from the key and from Copy
  in the Edit menu (`perform_text_command`, `crates/core/src/element_tree/text_editing.rs:185`).
- **Focus.** A press on a selectable text takes focus from an edited text; focus coming to an
  edited text clears the static selection.
- **The copied text.** The selected part of every `Text` in tree order, as its lines show it
  (collapsed white space collapsed). Between texts of different paragraph roots or blocks there is
  a `\n`, between runs of one paragraph nothing. It goes through the `Clipboard` port as plain
  text.
- **Changes under a selection.** An end in a text that changed is clamped to its new length at a
  character boundary; an end in a removed element clears the selection.
- **Painting a selection.** On every line, from the start of the selected part to its end, the
  height of the line box, as an edited text paints it (`crates/core/src/editing/editable_painter.rs`).
  The color is the `::selection` background of the `Text`, otherwise of its nearest ancestor that
  has one, as the highlight inheritance of the pinned Chrome has it. The case `text-selected`
  proves the geometry and the color against Chrome.
- **The stand marks a static selection.** The markup puts `data-selection-anchor` and
  `data-selection-head` (UTF-16 offsets) on the spans of the two ends. The page calls
  `getSelection().setBaseAndExtent`, and the colors of a page without focus are handled as for
  edited texts (`chrome_side.rs:149`).
- **The catalog page `Answer`.** A chat answer built from kit primitives: a heading; paragraphs
  with bold, italic, inline code and links; a code block; a quote; a nested list whose item holds
  inline text and then a list, which is an anonymous block; a table on a grid. Links run handlers
  that write a status line, and a timer signal grows the last paragraph word by word. The answer
  is a `user-select: text` region.
- **The wire test keeps the user's pasteboard.** The facade copies to the general pasteboard
  (`crates/morok/src/application.rs:79`, `hosted_surface.rs:382`). The test saves every item of
  it, with all its types, before the copy and writes them back after, whatever the outcome. The
  display is kept awake with `caffeinate -d -u` for window gates (corpus note).
- **The scenario `stream-text`.** On the page `Answer`, every frame sets the last paragraph to
  the next prefix of a fixed answer. The growth starts over from the empty prefix within the 50
  warm-up frames of `budgets.toml`, so every buffer reaches its size before the measurement and
  a steady frame allocates nothing.
- **HEAD lint.** `cargo xtask check` on HEAD `1387c5d`: exit 0, the status of the working tree
  the same before and after.

# Gameplan

<!-- 6 phases: shaping runs, inline layout, inline painting and hit testing, etalons of Chrome, the static selection, wire. -->

### Phase 1: text-runs — A paragraph of runs of different fonts goes through the shaping port

- [ ] `crates/core`: `TextRun` in `src/text/text_run.rs`; `TextRequest` holds `runs` in place of
  `font` and `letter_spacing`; `ShapedRun.source`; `measure` fills the runs of every line into a
  buffer the caller keeps; the layout pass, the text layout pass, the editable layout pass and
  the placeholder build a request of one run. The documentation of `TextShaper` states the rules
  of runs.
- [ ] `crates/core/tests/support/mod.rs`: `MonospaceShaper` sets every run by its own font size
  and spacing, takes the spaces at the edges and reports the runs of every line.
- [ ] `crates/platform`: `CoreTextShaper` and `TypesetText` set an attributed string with the font
  and the kern of every run; the space at the edges widens the line and moves the glyphs after
  it; `ShapedRun.source` comes from the string range of the `CTRun`; `MeasureKey` holds the runs;
  the scratch keeps its buffers.
- [ ] `crates/platform/tests/text_shaping.rs`: two fonts in one paragraph break as one; a bold run
  is wider than the same text regular; every shaped run names its source; `space_before` and
  `space_after` count in the width and in breaking and stay with the first and last character of
  their run; the runs of every line; measuring agrees with shaping; the cache tells two run lists
  apart.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-platform --test text_shaping
```
- Core Text sets a paragraph of runs and measuring agrees with shaping (exit 0).
```timeout=60s
grep -q space_before crates/platform/tests/text_shaping.rs
```
- The tests of the shaper cover the spaces at the edges of a run (exit 0).
```timeout=900s
cargo test -p morok-core
```
- Plain and edited texts lay out as they did (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check primitives
```
- The 13 cases of plain text still match Chrome (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check text-fields
```
- Edited texts still match Chrome (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the guide are clean (exit 0).

### Phase 2: inline-layout — Inline elements lay out as one paragraph with lines of mixed fonts (потребляет фазу 1: абзац из ранов через порт TextShaper)

- [ ] `crates/style`: `Display::Inline`. `crates/css`: `display` takes `inline`; the compiler tests
  take it; `docs/css-subset.md` rendered anew.
- [ ] `crates/core`: inline-level elements and blockification; paragraph roots as leaves of Taffy
  with their inline children hidden; anonymous blocks; the panic on a block inside an inline
  element; the text of a paragraph with white space processed across runs; runs with their edge
  spaces; line boxes by CSS 2.1 §10.8 with a height per line; fragments of inline elements,
  read through `ElementTree::inline_fragments`; invalidation of a paragraph root by its inline
  descendants.
- [ ] `crates/core/tests/inline_layout.rs`: runs of different styles break as one paragraph; white
  space collapses across runs; a larger run makes its line taller; the fragments of an element
  per line, with its padding and border on the first and last; an anonymous block between blocks;
  an inline child of a flex container lays out as a block; a block inside an inline element
  panics; a growing last paragraph is the only text shaped again.
- [ ] `crates/platform/tests/inline_paragraph.rs`: a tree with a paragraph of a regular, a bold
  and a `ui-monospace` run laid out with the real `CoreTextShaper`: lines break across runs, and
  the monospace run raises its line where its metrics are larger.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-core --test inline_layout
```
- Paragraphs, line boxes, fragments and invalidation follow CSS (exit 0).
```timeout=900s
cargo test -p morok-platform --test inline_paragraph
```
- The real shaper of the first phase sets a paragraph of inline elements (exit 0).
```timeout=900s
cargo test -p morok-css --test stylesheet_compiler
```
- The compiler takes `display: inline` (exit 0).
```timeout=900s
cargo test -p morok-css --test subset_reference
```
- The reference of the subset lists `inline` (exit 0).
```timeout=900s
cargo test -p morok-core
```
- Every layout without inline elements stays as it was (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the guide are clean (exit 0).

### Phase 3: inline-painting — Inline boxes and runs are painted, hit and named by their fragments (потребляет фазу 2: строки абзаца и фрагменты inline-элементов)

- [ ] `crates/core`: a paragraph paints with its root in the paint order: backgrounds, borders and
  radii of inline boxes per fragment, sliced across breaks; the runs, each in the color of its
  `Text`, with the underline below and the line through above the glyphs.
- [ ] `crates/core`: hit testing by fragments, the innermost inline element first; pointer states
  and handlers of inline elements; the union of fragments as the bounds of their nodes; a link as
  an inline `Element` with the role `Link`.
- [ ] `crates/core/tests/inline_painting.rs`: the display items of a paragraph in paint order; a
  background sliced across a break, its left edge on the first fragment and its right on the
  last; every run in its own color; an underline below and a line through above a run; a press on
  a fragment of a link runs its handler and `:hover` repaints it; a point between fragments hits
  the paragraph root; the bounds and the role of a link that wraps across lines.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-core --test inline_painting
```
- Inline boxes and runs paint, hit and report their bounds as CSS and AccessKit expect (exit 0).
```timeout=900s
cargo test -p morok-core --test inline_layout
```
- The real fragments of the second phase stay as they were laid out (exit 0).
```timeout=900s
cargo test -p morok-core --test hit_testing
```
- Hit testing of boxes is untouched (exit 0).
```timeout=900s
cargo test -p morok-core
```
- Painting and accessibility without inline elements stay as they were (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the guide are clean (exit 0).

### Phase 4: inline-etalons — Paragraphs of inline elements match Chrome on the stand (потребляет фазу 3: отрисовку inline-боксов и ранов)

- [ ] `crates/teststand`: an inline element is a `span`; the box list of the kit leaves inline
  elements out.
- [ ] `primitives`: `text-inline` (bold, italic, inline code with a background, a border, a radius
  and padding, a link with an underline, wrapped across at least three lines, and a centered
  copy); `text-inline-leading` (a monospace run and a larger run raising their lines);
  `text-inline-blocks` (a heading, a quote with a border, a list item with inline text and then a
  nested list). The etalons of `primitives` rendered anew; the 13 present cases come out unchanged.
- [ ] Every difference from Chrome fixed in `crates/core` or `crates/platform`, each with a test
  in `crates/core/tests/inline_layout.rs`, `crates/core/tests/inline_painting.rs` or
  `crates/platform/tests/text_shaping.rs`.

**Done when (EXECUTABLE):**
```timeout=60s
grep -q text-inline-blocks crates/teststand/src/suites/primitives.rs
```
- The suite has the new cases (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check primitives
```
- The new cases and the 13 others match Chrome (exit 0).
```timeout=900s
cargo test -p morok-teststand
```
- The comparator and the frames of the stand pass (exit 0).
```timeout=900s
cargo test -p morok-core --test inline_layout
```
- The fixes keep the rules of inline layout (exit 0).
```timeout=900s
cargo test -p morok-core --test inline_painting
```
- The fixes keep the rules of inline painting (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the guide are clean (exit 0).

### Phase 5: static-selection — Static text is selected with the pointer and the keys and copied with ⌘C (потребляет фазу 4: разметку span стенда для кейса выделения)

- [ ] `crates/style` and `crates/css`: `user-select` with `none` and `text`, inherited, initially
  `none`; the compiler tests; `docs/css-subset.md` rendered anew.
- [ ] `crates/core`: the static selection, its region and its points; the press, the drag, the
  double and triple press and Shift with a press; the keys; ⌘A and ⌘C from the key and from
  `perform_text_command`; focus taken from an edited text and the selection cleared by focus on
  one; ends clamped or cleared when texts change; the copied text; `::selection` painted per line.
- [ ] `crates/core/tests/static_selection.rs`: a drag across two paragraphs with inline runs; a
  word and a paragraph by presses; Shift extends; the keys by character, word and line; ⌘A stays
  inside the region; the copied text with `\n` between blocks and none between runs; a
  `user-select: none` subtree is skipped; focus moves both ways; a growing text keeps the
  selection and a removed one clears it; the painted rectangles.
- [ ] `crates/teststand`: the markup marks the ends of a static selection and the page sets it;
  the case `text-selected` in `primitives`, from the middle of a paragraph to the middle of the
  next, across inline runs.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-core --test static_selection
```
- Selection by pointer and keys, its copy and its painting follow the rules (exit 0).
```timeout=900s
cargo test -p morok-core --test text_editing
```
- The selection of edited texts is untouched (exit 0).
```timeout=900s
cargo test -p morok-css --test text_properties
```
- The compiler takes `user-select` (exit 0).
```timeout=60s
grep -q text-selected crates/teststand/src/suites/primitives.rs
```
- The suite has the case of a selection (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check primitives
```
- The selection over the span markup of the stand matches Chrome (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check text-fields
```
- Edited texts still match Chrome (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the guide are clean (exit 0).

### Phase 6: wire — A chat answer in a window is read, selected, copied and grows within the budgets (потребляет фазы 1-5)

- [ ] `crates/catalog`: the page `Answer` in `src/pages/answer_page.rs` as Knowledge describes it.
- [ ] `crates/catalog/tests/wire_rich_text.rs`, a `[[test]]` with `harness = false`, by the
  window-test recipe: a drag from the middle of the first paragraph to the middle of the second
  and ⌘C put the expected plain text on the general pasteboard, which the test then restores; a
  press on a link writes the status line; the growing paragraph leaves the boxes above it where
  they were.
- [ ] `crates/bench`: the scenario `stream-text` on the page `Answer`, in `NAMES` and `all`.
- [ ] `docs/GRILL-morok.md`: decision 12 amended on 2026-12-14; `docs/MOROK-ARCHITECTURE.md` §9:
  paragraphs of inline elements and the static selection; the guide chapter
  `crates/morok/docs/text.md`, attached to the facade and led to from the overview.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-catalog --test wire_rich_text
```
- In a real window the pointer selects across paragraphs, ⌘C copies, a link answers and the answer grows (exit 0).
```timeout=1800s
cargo run --release -p morok-bench -- stream-text
```
- A growing answer holds the frame budgets (exit 0).
```timeout=60s
git diff --quiet 1387c5d -- crates/bench/budgets.toml
```
- The budgets are not touched (exit 0).
```timeout=60s
grep -q 2026-12-14 docs/GRILL-morok.md
```
- Decision 12 is amended (exit 0).
```timeout=900s
cargo test -p morok --test guide
```
- The guide leads to the new chapter and names every new export (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the guide are clean (exit 0).
