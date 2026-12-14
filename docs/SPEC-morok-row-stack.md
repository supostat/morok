<!--
  SPEC-morok-row-stack.md — a virtualized list of rows of any height for the chat feed and the
  thread list of HEMERA: only the rows of its window have elements, a change of layout never moves
  the row the user reads, the view stays at the end while the last row grows, and the application
  scrolls it to a row. 3 phases.

  DECISION BOUNDARY (fan of 2026-12-14, option B chosen on the recommendation): the tree anchors
  the scroll of a `Scroll` element after layout, in the frame that moved its rows, and follows its
  end; a new component `RowStack` lays its rows out in the flow between two paddings that stand for
  the rows out of its window. Rejected: A — `VariableRows` beside `VirtualRows`, rows moved as
  pictures by a cache of heights: heights reach a component a frame after layout
  (`crates/components/src/view/surfaces.rs:140-160`), so every frame of a live resize and every row
  that changes in view shows the rows below it a frame late. C — `VirtualRows` with a model of
  heights: the same frame of lag, and the hot path of `scroll-1m`, `scroll-list` and five
  collections under budgets that are never loosened.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-inline-text.md`, run f33eda6e under way on `main`: its phase
  `text-runs` is committed as `0370fc6`, the head of `main` and of `origin/main`, and its phase
  `inline-layout` is next. The run of this spec starts on `main` once that run is complete: a
  branch holds one unfinished run.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: the chat feed of HEMERA, where an answer grows while it streams and a message is one
  line or hundreds of lines, and its thread list move from SwiftUI to MOROK. `VirtualRows`
  (`crates/components/src/virtual_rows.rs:17-30`) virtualizes rows of one height only.
- Exists and is not touched: `VirtualRows` and the collections on it (`List`, `Table`, `RowList`,
  `OptionList`, `Tree`); `ScrollView`; the budgets of `crates/bench/budgets.toml`; a `Scroll`
  element with no anchor scrolls as today.
- Out of scope: a static selection across rows out of the window (the selection of
  `docs/SPEC-morok-inline-text.md` reaches the rows that have elements); anchoring along the
  horizontal axis; a CSS property for anchoring (`overflow-anchor`); the HEMERA repository (read
  only).
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates, no new dependencies.
- `crates/core`: `ScrollAnchor` in `src/scroll/scroll_anchor.rs`; `ElementTree::set_scroll_anchor`
  and `ElementTree::scroll_to_element`; the anchor and the end in `ScrollState`, kept by
  `settle_scroll`; the test `tests/scroll_anchoring.rs`.
- `crates/components`: `RowStack` in `src/row_stack.rs`, the heights of its rows in
  `src/row_heights.rs`; `Mount::follow_size`; the test `tests/row_stack.rs`.
- `crates/catalog`: the page `Feed`; the window test `wire_feed`.
- `docs/MOROK-ARCHITECTURE.md`; the guide `crates/morok/docs/components.md` and its index.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, say why, and never mention phases, tasks or this spec; `docs/` is English.
- One way: rows of one height stay on `VirtualRows`, rows of any height are a `RowStack`; the
  tree alone corrects an offset for a change of layout, and no component moves an offset after a
  layout by itself.
- Every correction of an offset for a change of layout is made in the frame of that layout.
- `RowStack` takes its rows as `for_each` does: the items, a key of an item, a builder of the
  element of an item.
- Window tests raise their window at a floating level on all spaces and never take the front;
  the display is kept awake with `caffeinate -d -u` (corpus notes, project skill `window-test`).

# Knowledge

- **Why the tree.** In a frame the followers of scrolls and states write first, the effects run
  next, and layout comes last (`crates/components/src/view/surfaces.rs:140-160`). `settle_scroll`
  runs right after the layout pass, in the same frame (`crates/core/src/element_tree.rs:1008-1025`,
  `crates/core/src/element_tree/scrolling.rs:257-300`). A component learns a height a frame after
  the layout that gave it, so only the tree corrects an offset in the frame that moved the rows.
- **The anchor.** `ScrollAnchor { rows, follows_end }` names an element of the content of the
  scroller whose children are its rows. Before the layout pass of a frame the tree picks the first
  child of `rows` whose border box ends below the top of the viewport at the offset the frame
  shows, by the boxes of the last layout, and remembers how far its top lies below the top of the
  padding box of the scroller. After layout `settle_scroll` moves the offset by as much as that
  distance changed, so the row stands where it stood. A scroller that layout moved does not count,
  since distances are taken from its own padding box. A row that left the tree or the rows before
  the layout gives no shift; no child ending below the top gives no anchor.
- **The end.** With `follows_end`, a scroller whose vertical offset was at its limit before the
  layout, with no gesture under way and no spring taking it back, stands at the new limit after
  it. A scroller whose content fits has the limit 0 and its offset at it, so it follows the end
  once the content grows past the viewport. Input before the frame counts: a wheel that took the
  offset off the end ends the following in that frame (an effect once overrode a wheel that came
  before its frame — corpus note 0e0dbdcc).
- **During a gesture.** The shift by the anchor moves the offset and the point the gesture would
  reach without resistance alike, so a gesture under way goes on from where it is.
- **Precedence.** An offset asked by `scroll_to` wins, then `scroll_to_element`, then the end, then
  the anchor. A frame that takes one of the first two takes no shift by the anchor.
- **`scroll_to_element`.** After the next layout the top of the element stands at the top of the
  viewport, kept within the limits. It is resolved in `update_scrolling` after `settle_scroll`, as
  the focus the keyboard moved is revealed (`scrolling.rs:265-271`, `reveal` at `scrolling.rs:465`).
  The element is in the content of the scroller.
- **Offset 0 is no exception.** A row added above the anchor of a list scrolled to its start stays
  above the view; an application that wants it shown scrolls to it.
- **Cases of the anchor** (`crates/core/tests/scroll_anchoring.rs`), each checked in the frame of
  the change:
  - a row above the anchor grows by 300 px: the anchor keeps its distance from the top of the
    viewport;
  - a row below the anchor grows: the offset does not move;
  - the viewport narrows and paragraphs of `MonospaceShaper` wrap into more lines: the anchored
    paragraph keeps its top;
  - `follows_end` at the end, the last row grows: the offset is the new limit;
  - `follows_end`, content shorter than the viewport grows past it: the offset is the limit;
  - `follows_end`, a wheel up before the frame, the last row grows: the offset is where the wheel
    put it, and the anchor holds;
  - a trackpad gesture under way at the end, the last row grows: the gesture goes on, no jump to
    the end;
  - `scroll_to_element` of a row far below: its top at the top of the viewport after one frame,
    within the limits near the end; it wins over the anchor and the end;
  - the anchored row removed before the frame: no shift;
  - a header above the scroller grows and moves the scroller down: no shift;
  - no anchor: the offset behaves as today.
- **The rows of `RowStack`.** The content of the viewport is one element whose children are the
  rows of the window in the order of the items. Its padding at the top and at the bottom stands
  for the rows before and after the window, so every child is a row and the anchor never picks a
  spacer. The rows are built by `for_each` keyed by the key of their item and dropped when they
  leave the window.
- **The window.** The rows that meet the stretch from half a viewport above the top of the view
  to half a viewport below its bottom, by the heights `RowHeights` gives. Before the viewport is
  measured its height is 0 (corpus note 642684c5): the window then holds the first rows that fill
  1 200 px of estimate or, with `follows_end`, the last ones, and the list asks the scroller for
  its end so that the first frame shows them.
- **The heights.** `RowHeights` keeps the measured height of each key; a key never measured
  counts as the mean of the measured heights, or as `estimated_height` before any is measured. The
  sum of the heights before a row comes from a Fenwick tree over the items in their order, built
  again when the list of keys changes and updated in O(log n) when a height changes. A key gone
  from the items is forgotten.
- **Measuring.** A row in the window follows its size by `Mount::follow_size`, written at the
  start of the next frame as `follow_scrolls` writes the area
  (`crates/components/src/view/surface.rs:233-253`); followers of removed elements go as the
  others do (`surface.rs:391`). The lag is harmless: heights size only the paddings of the rows
  out of the window, and the anchor takes up every change of a padding in its frame.
- **Scrolling to a row.** The application writes a key into the signal it gave `scroll_to`. The
  list makes that row the first of the window, asks `scroll_to_element` for it once its element
  is built, and writes none back, as `RowMenu` does with its signal
  (`crates/components/src/row_menu.rs:36-60`).
- **Cases of the list** (`crates/components/tests/row_stack.rs`; `OneLineShaper` never wraps, so
  rows take inline heights from signals of the test):
  - 10 000 rows of 20 to 2 000 px in a view 400 px high: elements only for the rows of the window;
  - `follows_end`: the first frame shows the last row at the bottom of the view;
  - the last row grows by 100 px in each of 10 frames: after each its bottom is at the bottom of
    the view;
  - a wheel up by 300 px, then the last row grows: the first row in view keeps its place and the
    offset stays;
  - a wheel back to the end: the list follows the end again;
  - a row above the view, inside the window, grows by 500 px: the first row in view keeps its
    place in that frame;
  - a scroll up through rows whose estimate is a fifth of their height: in every frame the first
    row in view moves by the wheel alone;
  - `scroll_to` with the key of row 5 000: its top at the top of the view in the first frame
    after, and the signal is none;
  - an item inserted before the first while row 50 is in view: row 50 keeps its place;
  - before any measure the content is `estimated_height` times the rows high; after rows are
    measured, their mean stands for the rest.
- **What it costs.** A row that enters the window is built and allocates, so no scenario of
  `crates/bench` measures the list: their budget of allocations is 0 for every frame, and the
  budgets stay as they are. Scrolling inside the window lays out nothing. `scroll-1m` and
  `scroll-list` are gates of the change to the tree, since `settle_scroll` runs in every frame of
  every scroller.
- **Limits.**
  - Layout lengths are single precision: past about 16 000 000 px of content a step of the
    paddings exceeds a pixel, and the anchor holds to within that step. A feed of 5 000 answers
    of 300 px is 1 500 000 px.
  - The scroll thumb is sized by estimates for rows never measured and changes as they are
    measured.
  - An assistive technology sees the rows of the window only, as with `VirtualRows`.
- **The window test.** It samples settled frames through accessibility; that every frame keeps
  its row in place is proven by the two test files above, where frames run one by one. Real Core
  Text wraps the answers again when the window narrows, which neither test shaper does. The
  window test is the point of human acceptance of the whole spec.
- **HEAD lint.** `cargo xtask check` on HEAD `0370fc6`: exit 0, the status of the working tree the
  same before and after.

# Gameplan

<!-- 3 phases: the tree first, since the list rests on the anchor; then the list; then the
     catalog on both. -->

### Phase 1: scroll-anchor — the tree keeps the row the user reads in place when layout moves it, and follows the end

- [ ] `crates/core`: `ScrollAnchor { rows, follows_end }` in `src/scroll/scroll_anchor.rs`,
  exported; `ElementTree::set_scroll_anchor(scroller, Option<ScrollAnchor>)`; `ScrollState` keeps
  the anchor, and the row picked before the layout of a frame with its distance.
- [ ] `crates/core`: before the layout pass of a frame the tree picks the row of every anchored
  scroller; `settle_scroll` follows the end or shifts by the row in the precedence Knowledge
  gives; the shift during a gesture as Knowledge says.
- [ ] `crates/core`: `ElementTree::scroll_to_element(scroller, element)`, resolved after the
  layout of the next frame as `reveal` is.
- [ ] `crates/core/tests/scroll_anchoring.rs`: every case of «Cases of the anchor».
- [ ] `docs/MOROK-ARCHITECTURE.md`: the anchor and the end join the scrolling of the tree.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-core --test scroll_anchoring
```
- The anchor holds a row in the frame of the change, the end is followed, an element is scrolled to (exit 0).
```timeout=60s
grep -q follows_end crates/core/tests/scroll_anchoring.rs
```
- The tests of the anchor cover the end (exit 0).
```timeout=900s
cargo test -p morok-core
```
- Every scroller without an anchor scrolls as before (exit 0).
```timeout=900s
cargo run --release -p morok-bench -- scroll-1m
```
- The table of a million rows still scrolls within the budgets (exit 0).
```timeout=900s
cargo run --release -p morok-bench -- scroll-list
```
- The list of ten thousand documents still scrolls within the budgets (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the public documentation and the guide are clean (exit 0).

### Phase 2: row-stack — rows of any height, only the window built, held in place, at the end and scrolled to (потребляет фазу 1: ScrollAnchor, scroll_to_element)

- [ ] `crates/components`: `Mount::follow_size(element) -> Signal<Size>`, written at the start of
  a frame as the followers of scrolls are; the followers of removed elements go as the others do.
- [ ] `crates/components`: `RowHeights` in `src/row_heights.rs` as «The heights» says.
- [ ] `crates/components`: `RowStack` in `src/row_stack.rs`, exported:
  `RowStack::new(items, key, estimated_height, row)` with `items: impl Into<Property<Vec<Item>>>`,
  `key: Fn(&Item) -> Key`, `row: Fn(&mut Mount, &Item) -> ElementId`; `.follows_end()`,
  `.scroll_to(Signal<Option<Key>>)`, `.label(…)`, `.mount(mount)`. The viewport is focusable with
  the role `ScrollView` as in `ScrollView`; the rows element carries the `ScrollAnchor`; the window,
  the paddings and the measuring as Knowledge says.
- [ ] `crates/components/tests/row_stack.rs`: every case of «Cases of the list».
- [ ] `crates/morok/docs/components.md`: `RowStack` with an example under «Collections»; its row
  in `crates/morok/docs/index.md`.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-components --test row_stack
```
- The list on the real tree of the kit keeps its rows in place, follows the end and scrolls to a row (exit 0).
```timeout=60s
grep -q set_scroll_anchor crates/components/src/row_stack.rs
```
- The list rests on the anchor of the tree (exit 0).
```timeout=900s
cargo test -p morok-components
```
- The collections on `VirtualRows` and every other component work as before (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the public documentation and the example of the guide are clean (exit 0).

### Phase 3: wire — the catalog shows a chat feed and a thread list on RowStack (потребляет фазы 1-2)

- [ ] `crates/catalog`: the page `Feed`, a `SplitView` of a thread list and a feed. The thread
  list is a `RowStack` of 500 threads of one or two lines, and a button «New thread» inserts one at
  the top. The feed is a `RowStack` with `follows_end` of 2 000 messages from one line to 300
  lines; a thread of `PageWork` streams an answer word by word into the last message, and a button
  «Message 1000» scrolls to it.
- [ ] `crates/catalog/tests/wire_feed.rs` (`harness = false`) on the real modules: the feed has
  elements only for its window; while the answer streams, the bottom of the last message stays at
  the bottom of the feed; after a wheel up, the first message in view keeps its frame as the
  answer grows; «Message 1000» puts that message at the top; a narrower window wraps the messages
  again and the first message in view keeps its top; «New thread» leaves the thread in view in
  place.
- [ ] `crates/morok/docs/index.md`: the row of `RowStack` names the page as its use.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-catalog --test wire_feed
```
- A window of the catalog holds the feed in place, at its end and at a chosen message, on Core Text (exit 0).
```timeout=60s
grep -q Feed crates/catalog/src/page.rs
```
- The catalog has the page (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the public documentation and the guide are clean (exit 0).
