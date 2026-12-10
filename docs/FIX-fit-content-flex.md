<!--
  FIX-fit-content-flex.md — a flex container that takes its width from its content counts every
  item within its maximum. 1 phase.

  DECISION BOUNDARY (hypothesis fan of 2026-12-10): hypothesis 1 chosen, the sums inside taffy.
  Rejected: clamping a text in the core (leaves `width` and `flex-basis` over the maximum) and
  asking taffy for the max-content width from the core (leaves `flex-shrink: 0` and wrapping rows
  in a narrow column). The corrected taffy is a fork taken by git, not a copy in the repository:
  the copy would add 56 third-party files for two sums.
-->

# Baseline

- HEAD is `e172c26` on `main`, pushed to origin.
- The working tree holds the red regression test `crates/core/tests/fit_content_flex.rs`,
  untracked, and this spec.
- `taffy` is pinned to `=0.15.1` from crates.io; only `morok-core` depends on it.
- The phase starts once the public fork `https://github.com/supostat/taffy` has the branch
  `morok-0.15.1`: the tag `v0.15.1` and one commit with the correction below. On 2026-12-10 the
  fork did not exist.
- No stylesheet of the kit shows the defect today: its one `max-width` is the note of a menu
  line, which is a grid. Applications can meet it.
- Version: nothing is published, the workspace stays at `0.1.0`, with no version phase.

# Stack

- No new crates. `taffy` stays at 0.15.1 with the same features and comes from the fork by git,
  pinned by the full hash of its commit.

# Conventions

- The fork differs from `v0.15.1` only by the correction; nothing of the kit goes into it.
- The branch `morok-0.15.1` is never rewritten or deleted: every revision of the kit that names
  its commit needs it to build.
- Comments are English, rare, say why, and never mention phases, tasks or this spec; `docs/` is
  English.

# Knowledge

- **The reproduction.** `cargo test -p morok-core --test fit_content_flex` fails in both tests:
    the row ends where its last item ends
      left: Rect { x: 0.0, y: 0.0, width: 230.0, height: 40.0 }
     right: Rect { x: 0.0, y: 0.0, width: 140.0, height: 40.0 }
    the item keeps within its maximum on a line of its own
      left: Rect { x: 40.0, y: 0.0, width: 100.0, height: 20.0 }
     right: Rect { x: 0.0, y: 20.0, width: 100.0, height: 20.0 }
- **The cause.** `determine_container_main_size` of taffy 0.15.1 (`src/compute/flexbox.rs`) sums
  `child.flex_basis.maybe_max(child.min_size…)` without `child.max_size` in two places: line 1435
  under a definite width and line 1501 for a wrapping container under min-content.
- **Where it shows.** An absolutely placed row, a row in a column with `align-items: flex-start`
  and a row in a grid with `justify-items: start` all measure 230 where Chrome gives 140. A block
  item without a basis is spared: taffy applies the maximum of a block while measuring it
  (`block.rs:406-410`) and not that of a leaf (`leaf.rs:42-46`).
- **Not the core, not the version.** The same row in taffy alone, without the core, is 230 in
  0.15.1 and in 0.16.1; the main branch held the same sum on 2026-12-10.
- **The correction, tried.** Both sums take
  `maybe_clamp(child.min_size.main(…), child.max_size.main(…))` in place of `maybe_max`. On the
  tag `v0.15.1` the tests of taffy pass with it, the 6605 of its XML suite included. With that
  taffy as a git dependency from a local repository, the tests of `morok-core` and
  `morok-components`, `cargo xtask check` and the suites `primitives` and `controls` pass. All 14
  suites passed earlier with the same two sums in a copy of taffy inside the repository.
- **The source of the fork.** The tag `v0.15.1` is commit
  `0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a` of `DioxusLabs/taffy`; its `src/` equals the
  published package.
- **Why a git dependency.** `[patch]` works only in the root workspace, and LARETS takes the kit
  by git. A scratch project with `morok-core` by git resolved `taffy` to the git source that the
  workspace names.
- **When the fork goes.** `DioxusLabs/taffy#1298`, open and stacked on the open #1166, reworks the
  sum under a definite width; it was not tried here. The merged #1459 changes only the max-content
  branch. A published taffy that passes `fit_content_flex` replaces the fork.
- **Limits that stay.** An empty item with `flex-basis: 190px; max-width: 100px` makes the row 140
  (230 before), and Chrome gives 40. A row wider than its column does not shrink to it even
  without a maximum: 230 in a column of 200, where Chrome gives 200; that is a defect of its own.
- **Stale etalons.** `button`, `overlays` and `scaffold` answer «changed since Chrome rendered it:
  stylesheet» without this fix too, so they are no gates here. Rendered anew in a scratch copy,
  they matched.

# Gameplan

<!-- 1 phase. The regression test closes it; the suites guard every other layout. -->

### Phase 1: fit-content-flex — a flex container that fits its content counts its items within their maximum

- [ ] `Cargo.toml`: `taffy` takes `git = "https://github.com/supostat/taffy"` and `rev`, the full
  hash of the head of `morok-0.15.1`, beside its version and features; a comment above says why a
  fork and names `DioxusLabs/taffy#1298`.
- [ ] `Cargo.lock`: only the source of `taffy` changes.
- [ ] `crates/core/tests/fit_content_flex.rs` stays as the regression test.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-core --test fit_content_flex
```
- A row that fits its content and a wrapping row count an item within its maximum (exit 0).
```timeout=60s
grep -q github.com/supostat/taffy Cargo.lock
```
- The lock file takes taffy from the public fork (exit 0).
```timeout=900s
cargo test -p morok-core
```
- Every other layout of the core stays as it was (exit 0).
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
- The controls match their Chrome etalons (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean (exit 0).
