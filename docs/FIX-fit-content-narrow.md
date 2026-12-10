<!--
  FIX-fit-content-narrow.md — a flex row that takes its width from its content shrinks to the width
  it is offered. 1 phase.

  DECISION BOUNDARY (hypothesis fan of 2026-12-10): hypothesis 1 chosen, the fit-content width
  inside taffy, as a second commit of the fork. Rejected: shrinking the row in the core (closest to
  Chrome, but a frame of rows nested eight deep takes six times as long) and the stack of
  DioxusLabs/taffy#1298 (three open pull requests, conflicts on 0.15.1, wrong with padding).
-->

# Baseline

- HEAD is `8fe88df` on `main`, pushed to origin.
- The working tree holds the red regression test `crates/core/tests/fit_content_narrow.rs`,
  untracked, and this spec.
- `taffy` comes from `https://github.com/supostat/taffy` by git, `rev`
  `8957c0643b1f014587870b6bcf19ea3c48bade78`, the head of `morok-0.15.1` on 2026-12-10.
- The phase starts once that branch has one more commit on top, the correction below.
- The kit shows the defect in a radio group with a long label: its column aligns its rows to the
  start (`crates/components/src/radio_group.css:6`).
- Version: nothing is published, the workspace stays at `0.1.0`, with no version phase.

# Stack

- No new crates. `taffy` stays at 0.15.1 with the same features, from the same fork.

# Conventions

- The fork differs from `v0.15.1` only by its corrections of the layout; nothing of the kit goes
  into it.
- The branch `morok-0.15.1` only grows: it is never rewritten or deleted, because every revision of
  the kit that names one of its commits needs it to build.
- Comments are English, rare, say why, and never mention phases, tasks or this spec; `docs/` is
  English.

# Knowledge

- **The reproduction.** `cargo test -p morok-core --test fit_content_narrow` fails in three tests of
  four, each on «the row ends where the column ends»:
    two texts
      left: Rect { x: 0.0, y: 0.0, width: 230.0, height: 20.0 }
     right: Rect { x: 0.0, y: 0.0, width: 200.0, height: 40.0 }
    the same with padding and a gap
      left: Rect { x: 0.0, y: 0.0, width: 260.0, height: 20.0 }
     right: Rect { x: 0.0, y: 0.0, width: 200.0, height: 40.0 }
    a wrapping row with a long text
      left: Rect { x: 0.0, y: 0.0, width: 290.0, height: 40.0 }
     right: Rect { x: 0.0, y: 0.0, width: 200.0, height: 60.0 }
- **The guard.** The fourth test, a word that cannot break, passes before the correction too: it
  keeps the row from shrinking below its min-content width.
- **The cause.** `determine_container_main_size` of the fork (`src/compute/flexbox.rs:1487-1491`)
  answers a definite width with the sum of the flex bases: one line is never limited by the width
  offered, several lines are only raised to it.
- **Where it shows.** A row in a column with `align-items: flex-start` or `center`, in a grid with
  `justify-items: start`, and an absolutely placed row. A row laid out as a radio button of the kit
  in a column of 200 is 314 wide; with the correction it is 200 and its label takes two lines.
- **The correction, tried.** Under a definite width a row takes its max-content size, limited by the
  available space but not below its min-content size. The body of the `MinContent | MaxContent` arm
  moves unchanged into `compute_intrinsic_main_size`, which that arm and the new limit call. Columns
  keep their old answer.
- **The inset.** The available space inside that function is already without the padding and the
  border of the container, and the sizes it is compared with include them: the limit is
  `main_axis_available_space + main_content_box_inset`. Without the inset a row with a padding of 10
  on both sides comes out 180 in a column of 200.
- **What passed with it.** The tests of taffy, the 6605 of its XML suite included; with that taffy
  as a git dependency from a local repository, the tests of `morok-core` and `morok-components`,
  `cargo xtask check` and all 14 suites of the test stand, with the stale etalons rendered anew.
- **Against Chrome 158.** Of 23 layouts 8 matched before and 20 match with the correction. The other
  three stay: a text with `flex-shrink: 0` (230, Chrome 200), a text with `flex: 1 0 0` (40, Chrome
  200) and an inner column with a long text (190, Chrome 200).
- **The cost.** In release builds a frame of 1000 such rows went from 8.4 ms to 8.7 ms, 20 chains of
  rows nested eight deep from 3.9 ms to 5.0 ms. The same limit in the core took 12.8 ms and 23.1 ms.
- **When the fork goes.** A published taffy that passes `fit_content_flex` and `fit_content_narrow`
  replaces it. `DioxusLabs/taffy#1298` as it was on 2026-12-10 gives 180 with the padding and 290
  for the wrapping row.
- **The stand of the components does not wrap.** `OneLineShaper` in
  `crates/components/tests/support/mod.rs` measures every text on one line, so a test of this defect
  belongs to the stand of the core.
- **Stale etalons.** `button`, `overlays` and `scaffold` answer «changed since Chrome rendered it:
  stylesheet» in the repository, so they are no gates here.

# Gameplan

<!-- 1 phase. The regression test closes it; the suites guard every other layout. -->

### Phase 1: fit-content-narrow — a flex row that fits its content shrinks to the width it is offered

- [ ] `Cargo.toml`: the `rev` of `taffy` is the full hash of the new head of `morok-0.15.1`; the
  comment above it names both corrections, the maximum of the items and the width offered.
- [ ] `Cargo.lock`: only the source of `taffy` changes.
- [ ] `crates/core/tests/fit_content_narrow.rs` stays as the regression test.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-core --test fit_content_narrow
```
- A row shrinks to a narrower column, with padding and with wrapping, and never below a word (exit 0).
```timeout=60s
grep -q github.com/supostat/taffy Cargo.lock
```
- The lock file takes taffy from the public fork (exit 0).
```timeout=900s
cargo test -p morok-core
```
- Every other layout of the core stays as it was, the maximum of the items included (exit 0).
```timeout=900s
cargo test -p morok-components
```
- The components of the kit keep their layout and behaviour (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check primitives
```
- The primitives match their Chrome etalons (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check controls
```
- The controls, the radio group among them, match their Chrome etalons (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean (exit 0).
