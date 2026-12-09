# Probe: wgpu as the renderer of MOROK

The question: can one renderer on wgpu serve the Mac, Windows and Linux, or does the Mac stay on
Metal 4 while wgpu serves only the other systems? This probe answers what the Mac can show:
whether the shaders carry over to WGSL without a pixel lost, and what wgpu costs over the Metal 4
path of today. It is a probe, not a port. The spec is `docs/SPEC-morok-wgpu-probe.md`.

## Method

- **The frames are the kit's own.** Behind the feature `frame-capture` of `morok-platform`, the
  offscreen target hands out what its last draw handed the GPU: the bytes of its six buffers, its
  batches, its atlas pages and two times of the draw, the writing of the instances and the
  encoding of the Metal commands. `crates/wgpu-probe` replays that capture through wgpu 31.0.1 on
  its Metal backend, with `rect.metal`, `glyph.metal` and the `shapes.metal` both include ported
  to WGSL (`crates/wgpu-probe/shaders`). The WGSL structures are checked against the strides of
  the captured buffers at every replay.
- **Pixels.** `cargo test -p morok-wgpu-probe --test replay_parity` draws every case of the 15
  suites of the stand under both color schemes with the kit, replays each frame the target
  captures, and holds the wgpu frame against the Metal frame under the thresholds of the stand. The
  verdict of each renderer against the Chrome etalon is compared too. `wire_probe` does the same
  for 5 frames of the reference scene of the bench.
- **Frame.** `morok-wgpu-probe frame` runs the reference scene of the bench (2,000 styled boxes,
  500 with a text run, one per cent of the nodes changing each frame) through the frame pipeline
  of the bench: 50 warm-up frames, 300 measured. Each frame gives the Metal sample of the bench.
  Then its capture is replayed, timed from the first `write_buffer` to the return of `submit` with
  no wait for the GPU, and the heap allocations over the same span are counted. Then the GPU is
  waited for. Per frame, projected encoding = Metal encoding − Metal command encoding + replay, and
  projected total = Metal total − Metal command encoding + replay. Each figure is the 95th
  percentile by the bench's nearest rank.
- **The assumption of the projection.** The writing of the instances by Metal stands for both
  renderers. An encoder for wgpu would write the same instances into memory of the process, and
  `write_buffer` would copy them to the GPU. The replay times that copy.
- **Cold start.** `morok-wgpu-probe cold-start` launches the probe's own binary as the process of
  each renderer's cold start, the two in turn, 2 warm-up launches and 20 measured of each, timed
  by the bench's launcher from the spawn to the line of the first frame. Metal makes
  `Renderer::new`, an offscreen target of 800×600 at scale 2, and one `render` of an empty display
  list. wgpu makes its instance, adapter and device, the two shader modules and the two pipelines,
  a target of the same size, and one cleared pass, submitted and waited for. Both processes are
  the same binary, so the cost of loading it cancels out of the projection. The wgpu process also
  times its shader modules and pipelines. Projected first frame = the catalog's p95
  (`morok-bench cold-start`) − the Metal p95 + the wgpu p95.
- **The machine.** Apple M4 Pro, 12 cores (8 performance, 4 efficiency), macOS 26.1, at commit
  `e3b1652` with this phase's changes, release builds. Each run's load average
  (`sysctl -n vm.loadavg`) is given with its numbers.

## Pixels

`replay_parity`, load not recorded (a test run, not a measurement):

| | Frames |
|---|---|
| replayed, matching the Metal frame | 60 of 60 |
| skipped, the frame draws a group | 62 |
| skipped, stale etalon (stylesheet, tokens) | 8 |
| skipped, the frame draws a video | 4 |
| skipped, the frame draws a picture | 4 |

The replayed frames come from 8 suites: primitives 26, overlays 10, controls 6, scroll 6,
scaffold 6, effects 2, icons-images 2, table 2. Among them are frames that draw rectangles and
frames that draw glyphs.

No frame's verdict against Chrome differs between Metal and wgpu: where Metal matches the Chrome
etalon, wgpu matches it too, and where Metal does not, neither does wgpu.

`wire_probe`: 5 frames of the reference scene, 3,562 instances each, match the Metal frame, and
the replay draws every instance the capture holds. With the replay made to skip its glyph batches,
`wire_probe` failed on every frame: 2,001 instances drawn of 3,562, and 37,922 pixels differing.

## Frame

`cargo run --release -p morok-wgpu-probe -- frame`, load average 5.36 5.33 4.92:

| Figure | p95 | Budget |
|---|---|---|
| Metal encoding | 0.19 ms | 1.00 ms |
| Metal command encoding | 0.03 ms | 1.00 ms |
| wgpu replay | 0.17 ms | 1.00 ms |
| projected encoding | 0.33 ms | 1.00 ms |
| projected total | 0.49 ms | 4.00 ms |
| wgpu replay allocations | at most 57 | 0 |

The replay costs about five times the Metal command encoding it replaces, and both time budgets
still hold with a wide margin. The allocation budget does not hold. In a steady frame the probe's
own replay code allocates nothing: its buffers and bind group are remade only when a buffer must
grow, and the scene keeps its nodes (3,562 instances in each frame `wire_probe` drew). So the
allocations are made inside the wgpu calls of the span: `write_buffer`, the command encoder, the
render pass and `submit`. Which call makes how many, and whether every frame makes as many as the
most, is not measured.

## Cold start

`cargo run --release -p morok-wgpu-probe -- cold-start`, load average 4.52 5.08 4.85 before and
4.32 5.03 4.83 after:

| Process | p95 to the first frame |
|---|---|
| Metal | 26.90 ms |
| wgpu | 30.55 ms |
| of which wgpu's two shader modules and two pipelines | 2.16 ms |

`caffeinate -d -u cargo run --release -p morok-bench -- cold-start`, load average 3.85 4.78 4.75
before and 4.81 4.96 4.82 after: the catalog's first frame p95 129.52 ms, fastest 120.66 ms,
slowest 129.82 ms, over 20 launches after 2 of warm-up.

Projected first frame on wgpu: 129.52 − 26.90 + 30.55 = **133.17 ms**, against the budget of
150 ms. The span of wgpu's shader modules and pipelines is 2.16 ms beside it.

The wgpu figure is a lower bound: `Renderer::new` makes five pipelines, and the wgpu process makes
two. No figure for five pipelines is derived here.

## Limits

What the probe did not measure:

- **Other systems.** It runs on the Mac through the Metal backend of wgpu. No number for D3D12 or
  Vulkan comes out of it, so Windows and Linux are unmeasured.
- **Other pipelines.** Only the rectangle and glyph pipelines are ported. Groups, pictures, video
  and canvases are not, and 70 frames of the stand were skipped for them. The cold start of wgpu
  makes two pipelines where the kit makes five.
- **The GPU.** No GPU time is measured, as the bench measures none.
- **A projection, not a port.** The frame figures put the replay in place of the Metal command
  encoding. The instance writing of Metal stands for both renderers, and no encoder for wgpu
  exists.
- **Surfaces on screen.** The probe draws offscreen. A wgpu surface over `CAMetalLayer`, its
  presentation and the display link are not measured.
- **The first launch on a machine.** The two warm-up launches of each renderer are not measured.
  Whether the system serves wgpu's shader compiles from a cache after the first launch is not
  checked.
- **Allocations frame by frame.** The probe reads the most allocations one replay made, not their
  spread over the frames.

## Verdict

**The Mac stays on Metal 4, and wgpu stays a candidate for the other systems.**

The pixels hold: every one of the 60 replayed frames of the stand and the 5 frames of the
reference scene match the Metal frame, and no verdict against Chrome differs. The shaders carry
over. The time budgets hold too: projected encoding 0.33 ms against 1.00 ms, projected total
0.49 ms against 4.00 ms, projected first frame 133.17 ms against 150 ms.

The budget exceeded is **allocations**: the wgpu replay makes up to 57 heap allocations per frame
against a budget of 0, and the conventions of the kit allow no heap allocation on the hot path of a
frame. Those allocations are wgpu's own, so a renderer of the kit on wgpu cannot hold the budget by
its own code. On the other systems there is no Metal path to keep, and the same allocations would
be the price of wgpu there; they were not measured on D3D12 or Vulkan.
