<!--
  SPEC-morok-wgpu-probe.md — a probe, not a port: wgpu draws on the Mac the very frames the Metal 4
  renderer drew, the pixels are compared, and the CPU time of a frame and the cold start are
  measured against the budgets of the bench. 3 phases.

  DECISION BOUNDARY (fan of 2026-12-09, option A chosen on the recommendation): the offscreen target
  of the kit hands out what its last frame drew — the bytes of its buffers, its batches, its atlas
  pages and the two times of its draw — behind the feature `frame-capture` of `morok-platform`, off
  by default, and a probe crate replays that capture through wgpu with the rectangle and glyph
  shaders ported to WGSL. The kit's code changes only behind that feature: the price of A, accepted
  with the choice, against the boundary "the kit's code is not touched" the task named. At the
  reviews the frame estimate was narrowed: the draw times the writing of the instances apart from
  the encoding of the Metal commands, so the projection replaces only the second with the wgpu
  replay; the cold start of wgpu reports the span of its pipelines beside its total, so its lower
  bound is a number; and "pixels hold" in the report counts the verdicts against Chrome.
  Rejected: B — an encoder of the probe's own from the public display list, with its own Core Text
  shaper and glyph rasterization: repeats about 1200 lines of the kit, and a pixel difference would
  mix the new encoder's bugs with wgpu's; C — measurements over synthetic instances only: no pixel
  comparison, so half of the question stays open.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-quit-title.md`, the newest; HEAD is `e778bb8`, the working tree
  clean; the last terminal run on `main` is `41b6cf10` (complete).
- Prior spec-hash: sha256:<placeholder — confirm>
- The question: whether one renderer on wgpu could serve the Mac, Windows and Linux, or the Mac
  stays on Metal 4 and wgpu serves only the other systems. The probe answers what the Mac can
  show: whether the shaders carry over to WGSL without a pixel lost, and what wgpu costs over the
  Metal 4 path of today.
- Two corrections to the task as worded: the shaders to port are `rect.metal`, `glyph.metal` and
  the `shapes.metal` both include — 447 lines, not 353; the etalon frames are the Chrome etalons of
  the stand (`crates/teststand/etalons/<suite>`, 15 suites), not frames of the catalog.
- Exists and is not touched: the Metal 4 renderer and its draw path with the feature off, its
  shaders and their metallib, the thresholds and etalons of the stand, the budgets of the bench, the
  locked decisions 2, 11 and 17 of `docs/GRILL-morok.md`.
- Out of scope: porting the kit; runs on Windows or Linux; the pipelines of effects, pictures and
  video; surfaces on screen (a wgpu surface over `CAMetalLayer`); the display link.
- Version: no release automation (`.github/workflows/pages.yml` only deploys `site/`) and nothing
  is published: the workspace stays at `0.1.0`, with no version phase.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- New dependency: `wgpu`, its newest release, pinned by `=` in the workspace and used by the probe
  alone.
- `morok-platform`: the feature `frame-capture`; under it `CapturedFrame`, `CapturedBuffer`,
  `CapturedBatch`, `CapturedAtlasPage`, `UncapturedFrame`, `OffscreenTarget::capture`, and the two
  times of a draw taken in `FrameRenderer::render`; the test target `frame_capture`
  (`required-features = ["frame-capture"]`).
- `morok-teststand`: the feature `frame-capture`; `MorokSide::render_case_captured`.
- `morok-bench`: the feature `frame-capture`; `FramePipeline::capture`; the nearest-rank
  percentile and the launcher of the cold start made public.
- New crate `crates/wgpu-probe` (`morok-wgpu-probe`, `publish = false`): the shaders
  `shapes.wgsl`, `rect.wgsl`, `glyph.wgsl`; `Replayer`; the binary with the commands `frame` and
  `cold-start`; the test targets `replay_parity` and `wire_probe`.
- `docs/PROBE-wgpu.md`: the report.

# Conventions

- Every convention of the earlier specs holds: the thresholds of the stand and the budgets of the
  bench unchanged; no heap allocation on the hot path of a frame of the kit.
- The kit's default build and public API are unchanged, and so is its draw path with the feature
  off: what the probe needs from `morok-platform` is behind `frame-capture`, off by default, which
  `morok` does not forward. With the feature on, the draw takes readings of the clock and nothing
  else.
- The locked decisions of `docs/GRILL-morok.md` stand: the platform layer on objc2, the AppKit
  boundary, macOS 26 on Apple Silicon.
- `unsafe` stays in `morok-platform`; the probe is `#![forbid(unsafe_code)]`.
- One type per file. A tool of the harness the probe needs is changed in place in `teststand` or
  `bench`, never copied into the probe.
- The probe measures and reports; its exit code never carries a budget's verdict.
- A behaviour that changes updates, in the same phase, the test that pinned it.
- Comments are English, rare, and never mention phases, tasks or this spec; `docs/` is English.

# Knowledge

- **What the probe cannot tell.** It runs on the Mac through the Metal backend of wgpu: no number
  for D3D12 or Vulkan comes out of it. It covers the rectangle and glyph pipelines only. It does not
  measure the GPU, as the bench does not. Its frame figures are a projection, not a port.
- **The capture.** `OffscreenTarget::capture(&self) -> Result<CapturedFrame, UncapturedFrame>`
  reads the frame resources the last `draw` wrote; an offscreen target has one set
  (`crates/platform/src/render/offscreen_target.rs:56`). `CapturedFrame` holds the pixel size of the
  target; each of the uniforms, rect instances, glyph instances, gradient stops, clips and
  transforms (`frame_resources.rs:51-61`) as a `CapturedBuffer { stride, bytes }` — the bytes as the
  GPU reads them, the stride the size of one entry; the batches of the commands (`frame_command.rs`,
  `draw_batch.rs`) as `CapturedBatch { pipeline, scissor, first_instance, instance_count }`, the
  pipeline `Rects` or `Glyphs` with the index of its page among the captured pages, the scissor in
  device pixels; every page of both glyph atlases as `CapturedAtlasPage { format, side, pixels }` —
  mask `R8Unorm` and color `BGRA8Unorm`, `Shared` storage (`atlas.rs:193`), read as the target is
  read (`offscreen_target.rs:97-111`); and the two times of the draw that wrote it. The instance
  layouts stay private: bytes, not structs.
- **The times of a draw.** With the feature on, `FrameRenderer::render` reads `Instant::now` when it
  begins, when `DisplayListEncoder::encode` returns, and when it ends (`frame_renderer.rs`);
  `CapturedFrame` holds `instance_writing`, the first span, and `command_encoding`, the second — the
  passes, the argument table, the draws and the commit of Metal. Three readings of the clock, no
  allocation; with the feature off the code is not compiled.
- **Refusal.** A group, a picture, a video or a canvas among the commands of the frame →
  `UncapturedFrame` naming the first of them; no frame drawn yet → `UncapturedFrame::NothingDrawn`.
  Icons are glyph batches (the same atlases) and are captured.
- **The draw path.** The capture reads after `draw` and allocates for the caller. With the feature
  off nothing on the path of `draw` changes; with it on, only the readings of the clock above.
- **Feature unification.** With the probe in the workspace, a command over the whole workspace
  (`cargo clippy --workspace`, `cargo xtask check`) builds `morok-platform` with the feature on; a
  command over one crate of the kit builds it off. `cargo test -p morok-platform --lib` proves the
  default build.
- **WGSL.** WGSL has no `#include`: `shapes.wgsl` is prepended to `rect.wgsl` and `glyph.wgsl` when
  the modules are made (`concat!` of `include_str!`). Each struct mirrors its MSL twin byte for byte;
  the size of each WGSL struct equals the stride its buffer carries in the capture, checked at
  replay. Instances are read by index from storage buffers in both stages; `@builtin(instance_index)`
  counts from the first instance as `[[instance_id]]` does with a base instance; four vertices make
  a triangle strip per instance (`frame_execution.rs:469-480`). A glyph reads the texel under
  `floor(texel)` with `textureLoad`, as `atlas.read` does (`glyph.metal:54`).
- **Pipelines and target.** The target is `Bgra8Unorm`, not sRGB (`renderer.rs:46-48`), cleared
  transparent (`frame_renderer.rs:24-29`). Rectangles and glyphs blend over: color and alpha `One`,
  `OneMinusSrcAlpha` (`renderer.rs:375-381`). The scissor of a batch is clipped to the target and an
  empty one skips the batch (`frame_execution.rs:191-205`). The frame is read back into RGBA as
  `offscreen_target.rs:112-115` reads it, rows padded to the copy alignment wgpu asks.
- **wgpu.** Its newest release when the phase starts, pinned by `=`, `default-features = false`
  with the features of the Metal backend and of WGSL as that release names them; its API is read in
  the registry sources after the first fetch, before designing on it. The adapter is asked for the
  Metal backend only. Futures are blocked on with `futures::executor::block_on` — `futures` is in
  the workspace.
- **Parity.** `replay_parity` drives the stand as `check` does (`crates/teststand/src/check.rs:24-64`):
  `Stand::of_workspace`, `Thresholds::read`, `CompiledSuite::compile`, `EtalonStore::read`; a case
  with no etalon or a stale one is skipped as `check` skips it. The wgpu frame is compared with the
  Metal frame by `compare` under the thresholds of the stand, the boxes of the Metal rendering
  standing for both (layout is the same); its verdict against the Chrome etalon is printed beside
  the Metal one, not gated. Diff images of a mismatch go under `target/wgpu-probe`.
- **The frame.** `FramePipeline::run_frame` gives the Metal sample, its encoding stage being the
  whole `draw` (`crates/bench/src/frame_pipeline.rs:60-77`); then the capture with the two times of
  that draw, not timed itself; then the replay, timed from its first `write_buffer` to the return of
  `submit`, with no wait for the GPU; then the GPU is waited for, so frames do not overlap.
  Allocations: the count of `CountingAllocator` around the replay. Per frame: projected encoding =
  Metal encoding − command encoding + replay; projected total = Metal total − command encoding +
  replay; the p95 of each by the bench's nearest rank over the measured frames. The instance writing
  of Metal stands for both renderers: an encoder for wgpu would write the same instances into memory
  of the process, then `write_buffer` copies them, which the replay times — the report states this
  as the assumption of the projection. Budgets from `crates/bench/budgets.toml`: encoding 1.0 ms,
  total 4.0 ms, 0 allocations, 50 warm-up and 300 measured frames.
- **The cold start.** A command of the probe's binary that a renderer runs as a process of its own:
  Metal — `Renderer::new`, an `OffscreenTarget` of 800×600 at scale 2, one `render` of an empty
  display list; wgpu — instance, adapter, device, the two shader modules, the two pipelines, a
  target of the same size, one cleared pass submitted and waited. Each prints its line and ends; the
  bench's launcher times it from the spawn to the line (`crates/bench/src/cold_start_launch.rs`),
  over the launches of the cold start budget (2 warm-up, 20 measured), and hands back the lines the
  process printed before it. `Renderer::new` makes five pipelines and wgpu makes two here: the wgpu
  figure is a lower bound. The wgpu process reads the clock around the making of its two shader
  modules and two pipelines and prints that span on a line of its own before its last line; the
  probe prints the p95 of the span beside the p95 of the total. Projected first frame = the catalog's
  p95 (`morok-bench cold-start`) − the Metal p95 + the wgpu p95, against 150 ms. The report shows the
  span of the pipelines beside the projection; the verdict rests on what was measured, and no figure
  for five pipelines is derived.
- **The report.** `docs/PROBE-wgpu.md`, English, in the sections Method, Pixels, Frame, Cold start,
  Limits and Verdict. The numbers are what the runs printed, with the load average when they ran
  (`sysctl -n vm.loadavg`); a run on a loaded machine is repeated — the bench's tail grows with load
  (note 0058df85). The Pixels section lists the frames whose verdict against Chrome differs from the
  Metal frame's; "pixels hold" in the Verdict means every replayed frame matches Metal and no verdict
  against Chrome differs, and a difference is named there with its cases. The Verdict is one of
  three: one renderer on wgpu is within reach on the Mac (pixels hold, every projection within its
  budget; Windows and Linux unmeasured); the Mac stays on Metal 4 and wgpu stays a candidate for the
  other systems (pixels hold, a budget is exceeded — named); the shaders do not carry over (pixels
  differ — the cases named).
- **Display.** The probe draws offscreen. `morok-bench cold-start` opens the catalog's window and
  needs the display on: run it under `caffeinate -d -u`.
- **Rules and their cases.** Every rule the capture and the probe state has a case:
    whole entries in each buffer → a frame of a box with a border, a radius, a shadow and a linear
    gradient beside a line of text, its bytes a multiple of its stride;
    every instance in one batch, in the order drawn → the same frame; red when a batch is left out;
    a glyph batch names a captured page → the same frame; the mask page holds coverage;
    the two times cover the draw → both above zero, their sum at most the time measured around
    `draw`;
    a group, a picture, a video, a canvas refused by name → one frame of each;
    nothing drawn refused → a capture before the first draw;
    WGSL struct sizes equal the strides → checked at every replay of `replay_parity`;
    the replay draws every captured instance → `wire_probe`;
    the wgpu process reports the span of its pipelines → `wire_probe` runs it once: its lines carry
    the span, at most the total;
    exit 2 when it could not run → `wire_probe` runs the binary with no command and with an
    unknown one.
  Limit: "the verdict never in the exit code" has no case — no input makes a measurement exit with
  its verdict; the gates run `frame` and `cold-start` and take exit 0.
- **Keeping the probe.** It stays in the workspace after the report; removing it and its feature is
  decided on the report, outside this spec. While it stays, `cargo xtask check` builds wgpu and naga.
- **Lint at HEAD.** `cargo xtask check` exits 0 at `e778bb8`, the working tree unchanged before and
  after the run.

# Gameplan

<!-- 3 phases: the capture, the replay with its pixel parity, then the measurements and the report. -->

### Phase 1: frame-capture — The offscreen target hands out what its last frame drew, behind a feature off by default

- [ ] The feature `frame-capture` of `morok-platform`, off by default, which `morok` does not
  forward. Under it `CapturedFrame`, `CapturedBuffer`, `CapturedBatch`, `CapturedAtlasPage` and
  `UncapturedFrame`, one per file in `crates/platform/src/render/`, exported from `lib.rs`;
  `OffscreenTarget::capture` and the times of a draw, by the rules of Knowledge.
- [ ] `crates/platform/tests/frame_capture.rs` (`[[test]]` with
  `required-features = ["frame-capture"]`), offscreen, with the cases Knowledge lists for the
  capture.
- [ ] A mutation proves the batches: the capture leaves out its last batch, `frame_capture` turns
  red, and it is taken back.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-platform --features frame-capture --test frame_capture
```
- The capture holds whole buffers, every batch, the pages its glyphs use and the times of its draw, and refuses what it cannot hold by name (exit 0).
```timeout=900s
cargo test -p morok-platform --lib
```
- The platform's unit tests pass in the default build, with no capture compiled (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check primitives
```
- The Metal renderer still matches Chrome on the primitives (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean (exit 0).

### Phase 2: wgsl-replay — wgpu draws a captured frame as Metal drew it (consumes phase 1: `CapturedFrame` and `OffscreenTarget::capture`)

- [ ] `wgpu` in the workspace dependencies by the rules of Knowledge; the crate `crates/wgpu-probe`
  (`morok-wgpu-probe`, `publish = false`, `#![forbid(unsafe_code)]`) a member of the workspace,
  with `morok-platform` under `frame-capture`.
- [ ] `crates/wgpu-probe/shaders/shapes.wgsl`, `rect.wgsl` and `glyph.wgsl`: `shapes.metal`,
  `rect.metal` and `glyph.metal` function by function, structs byte for byte.
- [ ] `Replayer`: a wgpu device on the Metal backend, the rect and glyph pipelines, and
  `replay(&CapturedFrame) -> FrameImage`, drawn and read back by the rules of Knowledge.
- [ ] The feature `frame-capture` of `morok-teststand`, forwarding the platform's:
  `MorokSide::render_case_captured` gives, beside the rendering of each color scheme, its capture;
  `render_case` draws as before.
- [ ] `crates/wgpu-probe/tests/replay_parity.rs` by the rules of Knowledge: every case of every
  suite under both color schemes; a refused capture listed as skipped with its reason; every
  replayed frame matches the Metal frame; it prints per suite the frames replayed and skipped and
  the Chrome verdicts that differ, and fails when no replayed frame draws rectangles or none draws
  glyphs.
- [ ] A mutation proves the shaders: `rect.wgsl` reads the colors of a border in reverse order,
  `replay_parity` turns red, and it is taken back.

**Done when (EXECUTABLE):**
```timeout=3600s
cargo test -p morok-wgpu-probe --test replay_parity
```
- Every captured frame of the stand drawn through wgpu matches the frame Metal drew (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check text-fields
```
- The stand draws its cases as before (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean (exit 0).

### Phase 3: wire — The probe measures the frame and the cold start of both renderers, and the report answers the question (consumes phases 1-2)

- [ ] The feature `frame-capture` of `morok-bench`: `FramePipeline::capture` gives the capture of
  the frame it ran. The nearest-rank percentile and the launcher of the cold start become public,
  the launcher taking the command it runs; the bench uses them as before.
- [ ] `morok-wgpu-probe frame`: the reference scene of the bench measured by the rules of Knowledge;
  it prints the p95 of the Metal encoding and of its command encoding, of the replay, of the
  projected encoding and of the projected total, and the most allocations a replay made, each
  beside its budget.
- [ ] `morok-wgpu-probe cold-start`: both renderers launched and timed by the rules of Knowledge;
  it prints the p95 of each, and for wgpu the p95 of the span its shader modules and pipelines took.
- [ ] Exit codes: 0 when the probe measured, 2 when it could not run.
- [ ] `crates/wgpu-probe/tests/wire_probe.rs`, real modules only: the reference scene of the bench
  run for a few frames, each captured and replayed; the replayed frame matches the Metal frame under
  the thresholds of the stand; the replay draws as many instances as the capture holds; the wgpu
  cold start run once reports the span of its pipelines, at most its total; the binary exits 2 with
  no command and with an unknown one.
- [ ] On a quiet machine: `cargo run --release -p morok-wgpu-probe -- frame`, the same with
  `cold-start`, and `caffeinate -d -u cargo run --release -p morok-bench -- cold-start`; then
  `docs/PROBE-wgpu.md` by the rules of Knowledge.
- [ ] A mutation proves the whole path: the replay skips the glyph batches, `wire_probe` turns red,
  and it is taken back.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-wgpu-probe --test wire_probe
```
- A frame of the reference scene goes through the capture and the replay and comes out as Metal drew it (exit 0).
```timeout=1800s
cargo run --release -p morok-wgpu-probe -- frame
```
- The frame of both renderers is measured over the frames of the budget (exit 0).
```timeout=1800s
cargo run --release -p morok-wgpu-probe -- cold-start
```
- The cold start of both renderers is measured over the launches of the budget (exit 0).
```
grep -q Verdict docs/PROBE-wgpu.md
```
- The report gives its verdict (exit 0).
```
grep -q Limits docs/PROBE-wgpu.md
```
- The report names what the probe did not measure (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean (exit 0).
