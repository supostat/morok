<!--
  SPEC-morok-overflow-wrap.md — `overflow-wrap: anywhere`: a word wider than its line breaks inside
  the word, and its text shrinks to the column. 1 phase.

  DECISION BOUNDARY (fan of 2026-12-10, option A chosen on the recommendation): the values `normal`
  and `anywhere`, inherited, for labels and for edited texts of several lines. Rejected: B — also
  `break-word`: nothing uses it, and it does not let a row shrink below the word. C — labels only:
  an exception CSS does not have, and a long link in a text area still runs over its edge.
-->

# Baseline

- Prior spec: `docs/FIX-fit-content-narrow.md`, closed by run d9e79929, committed as `ae2c29a`,
  the head of `main` and of `origin/main`.
- Prior spec-hash: sha256:<placeholder — confirm>
- The need: the screen of the computer code in LARETS shows the name of a computer and the address
  of a box, up to 80 characters, with `overflow-wrap: anywhere`
  (`../larets/design/pages/computer-entry/computer-entry.html:42`, `:48`, `:49`).
- Exists and is not touched: where a text without the property breaks; `white-space` and
  `text-overflow`; the styles of the kit, none of which sets the new property.
- Out of scope: `break-word`, the old name `word-wrap`, `word-break`, `hyphens`; the LARETS
  repository (read only), which gets the property when it moves its `rev`.
- Version: no release automation (`.github/workflows/pages.yml` publishes the landing only) and
  nothing is published: no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- No new crates, no new dependencies: `morok-platform` already uses `unicode-segmentation`.
- `crates/style`: the enum `OverflowWrap` in `src/text/overflow_wrap.rs` and
  `Declaration::OverflowWrap`.
- `crates/css`: a row of the text property table, the schema literal, the rendered
  `docs/css-subset.md`.
- `crates/core`: `TextStyle.overflow_wrap`, `TextRequest.overflow_wrap` and the five places that
  build a request.
- `crates/platform`: `TypesetText`, `TypesetScratch`, `MeasureKey`.
- `crates/teststand`: the case `text-anywhere` of the suite `primitives`.

# Conventions

- Every convention of `docs/SPEC-morok.md` and the specs after it holds: comments are English,
  rare, say why, and never mention phases, tasks or this spec; `docs/` is English.
- One way: labels, edited texts and placeholders break through `TypesetText` alone, and measuring
  breaks a text where shaping does.
- The buffers of typesetting live in `TypesetScratch` and keep their capacity.
- A suite of the stand never takes class names of the kit.

# Knowledge

- **The rule.** Under a definite width a line ends at the ordinary place Core Text suggests. When
  the suggestion is no ordinary place, the line ends at the next ordinary place if that is not
  after the suggestion. Otherwise no ordinary place fits: `normal` takes the next one and
  overflows, as today, and `anywhere` takes the last character boundary not after the suggestion.
- **At least one character.** A line always takes one whole character, however narrow the box is:
  otherwise the loop of `for_each_line` (`crates/platform/src/text/typeset_text.rs:89-117`) would
  not advance.
- **A word first moves to a line of its own.** «An uninterruptedlylong…» breaks after «An», and the
  word breaks inside only where it is wider than a whole line.
- **What a character is.** A grapheme cluster of `unicode-segmentation`, as for the stops of a
  caret (`append_caret_line` in `crates/platform/src/text/core_text_shaper.rs`), so a line never
  ends where a caret cannot stand. Offsets of the typesetter are UTF-16 code units, not bytes.
- **Not checked.** What Core Text suggests inside a word wider than the line, and whether it can
  split a cluster. The rule does not rest on the second; the first is proven by the test that the
  next character would not have fitted.
- **The min-content width.** `unbreakable_extent` (`typeset_text.rs:121-140`) walks the stretches
  between ordinary places. With `anywhere` it walks characters: the width is that of the widest
  one. White space stays on the line of the character before it and adds no line.
- **A limit.** That width is read from the text set on one line, where kerning and joined letters
  may make a character narrower than it is alone. In a box that narrow a character may stick out
  by the difference.
- **The cache.** `MeasureKey` (`crates/platform/src/text/measure_cache.rs:11-30`) holds font,
  spacing and width. Without the new value one text in two modes gets one answer.
- **Inheritance.** `TextStyle::inherited` passes on everything but `text_overflow`, so the new
  field is inherited with no more code. `style_pass.rs:138` compares whole text styles, so a change
  of the value lays the text out again.
- **`nowrap` and `pre`.** Such a text is measured and set at `MaxContent`
  (`layout_pass.rs:167-171`, `text_layout_pass.rs:95-104`), where nothing is broken inside a word.
  An ellipsis with `nowrap` cuts as before.
- **Edited texts.** An area wraps at the width of its box and is as high as its lines
  (`layout_pass.rs:127-154`, `editable_layout_pass.rs:44-60`). A field of one line is set at
  `MaxContent` and keeps scrolling. A caret at a break inside a word stands on either line, as at
  any wrap: `wraps_into_next` compares offsets only (`crates/core/src/editing/editable_layout.rs:81`).
- **The test shaper.** `MonospaceShaper` (`crates/core/tests/support/mod.rs`) breaks lines itself,
  in `lines` and in `editable_lines`; both learn the rule. `OneLineShaper` of the components never
  wraps and stays.
- **The guard without the property.** `a_row_never_shrinks_below_a_word_that_cannot_break`
  (`crates/core/tests/fit_content_narrow.rs:83`) stays as it is. With `anywhere` the same row, a
  label of 40 and a word of 250 in a column of 200, is 200 wide and two lines high.
- **The etalons.** A manifest holds the hash of the whole stylesheet of its suite, so a new rule in
  `primitives.css` makes all 13 present cases stale. `etalons render primitives` renders them anew
  with the pinned Chrome; the pictures and boxes of the 13 must come out unchanged.
- **The address of LARETS has hyphens.** They may be ordinary places to break, so the tests and the
  case also hold a word with no hyphen.

# Gameplan

<!-- 1 phase: the property does nothing until it reaches the typesetter, so no part stands alone. -->

### Phase 1: overflow-wrap — a word wider than its line breaks between its characters

- [ ] `crates/style`: `OverflowWrap` with `Normal` and `Anywhere` in a file of its own, exported;
  `Declaration::OverflowWrap`.
- [ ] `crates/css`: the row `overflow-wrap` with «`normal` or `anywhere`», the schema literal,
  `docs/css-subset.md` rendered anew; `text_properties.rs` compiles both values and refuses
  `break-word`.
- [ ] `crates/core`: `overflow_wrap` in `TextStyle`, initially `Normal`, in the style resolver and
  in `TextRequest`; the layout pass, the text layout pass and the editable layout pass hand it on,
  the placeholder included. The documentation of `TextShaper` states the rule.
- [ ] `crates/platform`: `TypesetText` breaks and measures by the rule; the character boundaries
  live in `TypesetScratch` and are looked for only with `anywhere` under a constraint that wraps;
  `MeasureKey` holds the value.
- [ ] `crates/platform/tests/text_shaping.rs`: a long word fills its lines and the next character
  would not have fitted; ordinary places come first; a family emoji and a letter with a combining
  accent stay whole; one character per line in a box narrower than a character; the min-content
  width and its lines; measuring agrees with shaping; the cache keeps the two modes apart.
- [ ] `crates/core/tests/support/mod.rs`: `MonospaceShaper` follows the rule.
- [ ] `crates/core/tests/overflow_wrap.rs`: a label breaks a long word; a row shrinks to its column;
  the value is inherited and `normal` on a child takes it back; a change of the value lays the text
  out again; `nowrap` and an ellipsis stay as they were.
- [ ] `crates/core/tests/text_editing.rs`: an area breaks a long word and grows by its lines, the
  caret stands on both sides of such a break, a field of one line still scrolls.
- [ ] `crates/teststand`: the case `text-anywhere` with a long word after a short one, the longest
  address of LARETS, a row in a narrow column and a `nowrap` line with an ellipsis; the etalons of
  `primitives` rendered anew.
- [ ] `docs/MOROK-ARCHITECTURE.md`: `overflow-wrap` joins the text properties the kit sets.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-core --test overflow_wrap
```
- A label breaks, a row shrinks to its column, the value is inherited, `nowrap` is untouched (exit 0).
```timeout=60s
grep -q OverflowWrap::Anywhere crates/platform/tests/text_shaping.rs
```
- The tests of the Core Text shaper cover the new value (exit 0).
```timeout=900s
cargo test -p morok-platform --test text_shaping
```
- Core Text breaks between whole characters, and measuring agrees with shaping (exit 0).
```timeout=60s
grep -q OverflowWrap::Anywhere crates/css/tests/text_properties.rs
```
- The tests of the compiler cover the new value (exit 0).
```timeout=900s
cargo test -p morok-css --test text_properties
```
- The compiler takes both values and refuses `break-word` (exit 0).
```timeout=60s
grep -q overflow-wrap crates/core/tests/text_editing.rs
```
- The tests of edited texts cover the property (exit 0).
```timeout=900s
cargo test -p morok-core
```
- Edited texts follow the rule, and every layout without the property stays as it was (exit 0).
```timeout=60s
grep -q text-anywhere crates/teststand/src/suites/primitives.rs
```
- The suite has the new case (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check primitives
```
- The new case and the 13 others match Chrome (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules, the CSS reference and the guide are clean (exit 0).
