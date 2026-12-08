<!--
  SPEC-morok-media-seams.md — an application owns the pictures it hands the kit and may hand them
  decoded, and shows the frames of a video source of its own in a `Video` element the kit lays out,
  clips and orders like an image. The kit plays nothing. 5 phases.

  DECISION BOUNDARY (arch of 2026-12-08: the kit hosts no view of another framework and decodes no
  media, its seams take pixels; fan of 2026-12-08, option A chosen on the recommendation): owning
  handles for pictures and streams, and the kit pulls the frame of a stream at the time of every
  frame while the stream runs, BGRA only. Rejected: B — ids released by an explicit call and frames
  pushed by the application: a forgotten release is the leak of today by the application's hand,
  and the application, which cannot reach the display link of a window, would pace frames by a
  timer, a second clock off the vsync. C — A and 4:2:0 frames: a second pipeline, two textures and
  a color matrix to prove, for nothing the consumer needs (its videos are H.264 SDR, decoded to BGRA
  by the system). Rejected at the arch stage: native views in the window (AVPlayerView, PDFView) —
  always above the Metal of their window, unclipped, a frame behind while scrolling, with copy, drag
  and print paths of their own; drawing through `Canvas` — every application repeats the GPU code,
  and a canvas is clipped by a scissor only.
-->

# Baseline

- Prior spec: `docs/SPEC-morok-landing.md`, the newest; HEAD is `62309c6`, the working tree clean;
  the last terminal run on `main` is `cc49df76` (complete).
- Prior spec-hash: sha256:606712790f3d1cc7d1b5a7c25b86465a2d431e81ed5f3712bd2e743cb752aab6
- The consumer: the native macOS client of LARETS
  (`/Users/ingvar/Projects/home/larets/docs/decisions.md`, row К4) plays music and video and shows
  PDF and photos. Its bytes come from the application's own source — ranges of at most 1 MiB from
  the server (Т4.10), or copies on disk in AES-256-GCM chunks of 64 KiB (Т5.7) — never from a file a
  player could open by path.
- The gap: `ImageStore` keeps every decoded picture for the life of the renderer
  (`crates/platform/src/media/image_store.rs:20-54`): a version of a photo of up to 4096 px (Т4.20)
  is about 48 MiB of BGRA, and a section of 212 photos (Т4.24) would hold about 10 GiB. A picture
  enters only as encoded bytes (`crates/morok/src/application.rs:129-135`). No element shows frames
  that change with time.
- Exists and is not touched: decoding encoded pictures off the main thread
  (`crates/platform/src/media/image_decoder.rs`), the color atlas and its page eviction
  (`crates/platform/src/render/atlas.rs`), `object-fit` placement
  (`crates/core/src/media/object_placement.rs`), canvases, the frame loop and `request_frame_at`,
  the AppKit boundary — the kit hosts no view of another framework.
- Public API that changes: `Application::add_image` returns a `Picture` in place of an `ImageId`;
  `ImageStatus` gains `Released`; `TreeFrame` gains `videos`; `Role` gains `Video`.
- Out of scope: playing sound, decoding video, reading PDF — the application does them with
  AVFoundation and Core Graphics; 4:2:0 frames and HDR; the element's own `border-radius` clipping
  its media, which neither `Image` nor `Video` does (`crates/core/src/paint/paint_order.rs:84-86`;
  rounding comes from a parent with `overflow: hidden`); the code of LARETS.
- Version: no release automation (`.github/workflows/pages.yml` only deploys `site/`) and nothing
  is published: the workspace stays at `0.1.0`, with no version phase, although public signatures
  change.
- Rationale of the choice — staged decision note (id after accept).

# Stack

- New dependency: `objc2-core-video` `=0.3.2` in the workspace (`default-features = false`, `std`)
  and in `morok-platform`, with the features of the headers it calls.
- `morok-core`: `VideoId`, `VideoStatus`, the port `VideoStatuses`, `TreeFrame::videos`,
  `Role::Video`, `MediaContent::Video`, `DisplayItem::Video`, `ElementTree::set_video` and `video`,
  `ImageStatus::Released`; the test target `video_sizing`.
- `morok-platform`: `BgraPixels`; `Renderer::add_pixels` and `release_image`; the retirement of
  textures by finished frames, shared by images and videos; `VideoFrame`, `UnsupportedFrame`,
  `VideoSource`; `VideoTextures`; `Renderer::show_video_frame`, `set_video_running`,
  `release_video`; `PictureSource::VideoTexture`; the test target `video_pipeline`.
- `morok-components`: `Mount::video`, the component `Video`, `crates/components/src/video.css`;
  the test target `video`.
- `morok`: `Picture`, `VideoStream`, `Application::add_pixels` and `add_video_source`; the pull of
  the sources at the time of a frame; the guide; the test target `video_frames`
  (`harness = false`).
- `morok-teststand`: the suite `video`, videos in `Scene`, the markup and the kit side of a video.
- `morok-catalog`: a picture from pixels and a generated video on the page of images; the test
  target `wire_media` (`harness = false`).
- `docs/GRILL-morok.md` (decision 19 amended, a line under "The AppKit boundary"),
  `docs/MOROK-ARCHITECTURE.md`.

# Conventions

- Every convention of the earlier specs holds: no heap allocation on the hot path of a frame,
  window tests with the display kept on, the stand thresholds and the bench budgets unchanged.
- The kit hosts no view of another framework and plays nothing: no crate depends on AVFoundation,
  AVKit or PDFKit.
- `unsafe` stays in `morok-platform`; the facade keeps `#![forbid(unsafe_code)]`.
- One way to own: an application holds a picture through a `Picture` and a stream through a
  `VideoStream`; the ids they give are what properties carry.
- A wrong input of the application is refused where it enters the kit — pixels whose length does
  not match their size, a frame that is not BGRA on an IOSurface — never in the middle of a frame.
- A behaviour that changes updates, in the same phase, the test that pinned it.
- Comments are English, rare, and never mention phases, tasks or this spec; `docs/` is English.

# Knowledge

- **Who owns a picture.** `Picture` is what `add_image` and `add_pixels` return: `Clone`, and the
  last clone dropped releases the picture; `Picture::id` gives the `ImageId` an `Image` shows. It
  holds a clone of the renderer (`Renderer` is `Clone` over `Arc<Mutex<…>>`,
  `crates/platform/src/render/renderer.rs:60-63`), so dropping it inside a handler or an effect
  borrows no state of the application. `ImageId` stays `Copy`: any number of elements in any
  window show one picture.
- **What release does.** The store forgets the state of the id; a decoder thread that finishes
  after the release drops its result (`image_store.rs:35-42` inserts unconditionally now). The
  texture of a large picture leaves `ImageTextures` by retirement. A small picture's entry stays in
  the color atlas until its page is evicted: the atlas frees whole pages only (`atlas.rs:173`), and
  ids are never given out twice (`image_store.rs:31-32`), so the entry is never found again.
  `image_status` answers `Released` for an id given out and released, and still panics for an id
  never given out (`renderer.rs:166`). The tree treats `Released` as `Unreadable` — the element is
  its box alone (`crates/core/src/element_tree.rs:515`) — and the encoder draws nothing for a state
  the store does not hold (`display_list_encoder.rs:223`, `frame_execution.rs:214-222`).
- **Pixels.** `BgraPixels::new(width, height, bytes)`: rows from the top, premultiplied BGRA in
  sRGB, `width × height × 4` bytes with no padding — the layout of `DecodedImage`
  (`crates/platform/src/media/decoded_image.rs:3-8`); it panics when a side is zero or the length
  does not match, documented under `# Panics`. `add_pixels` stores them decoded at once, with no
  thread. The natural size is the pixel size taken as CSS pixels, as for an encoded picture
  (`renderer.rs:170-173`).
- **Retirement by finished frames.** Today a texture let go stays three counts of
  `ImageTextures::begin_frame` (`image_textures.rs:20,75`), and every surface render counts
  (`frame_renderer.rs:159-161`): with several windows three counts pass in less than three frames
  of one window, and a texture may leave the residency set while a frame in flight still reads it.
  Release makes retirement frequent and video makes it constant, so the count gives way to the
  word of the GPU: each `FrameRenderer` has a shared event that takes the number of every frame it
  finished (`frame_renderer.rs:51-52,192-196`). The renderer keeps its live frame renderers; a
  texture let go records how many frames each had submitted, and leaves the residency set once
  each has signalled that many. A frame renderer that is dropped has waited for its frames
  (`frame_renderer.rs:231-235`). One module serves image and video textures; LRU eviction retires
  through it too.
- **A frame.** `VideoFrame::new(buffer)` takes a `CVPixelBuffer` of `kCVPixelFormatType_32BGRA`
  backed by an IOSurface and refuses any other with `UnsupportedFrame`, which names the pixel
  format as its four characters or says the buffer has no surface. `VideoFrame::from_pixels`
  makes such a buffer from `BgraPixels`, IOSurface-backed and Metal-compatible
  (`kCVPixelBufferIOSurfacePropertiesKey`, `kCVPixelBufferMetalCompatibilityKey`), copying row by
  row: the bytes per row of a surface may exceed `width × 4`. The pixels of a frame are taken as
  sRGB, as a picture's are: the layer is `BGRA8Unorm` in sRGB
  (`crates/platform/src/surface_view.rs:478-483`).
- **Textures of frames.** `VideoTextures` holds a `CVMetalTextureCache` over the device of the
  renderer, the frame each stream shows with its texture (`MTLPixelFormat::BGRA8Unorm`, plane 0),
  and a residency set of its own that every command buffer uses beside the set of images
  (`frame_renderer.rs:159-161`). A frame replaced or released retires with its texture: Core Video
  does not retain the texture for the GPU, so the `CVMetalTexture` and its buffer are kept until
  the GPU finished the frames that read them (documentation of
  `CVMetalTextureCacheCreateTextureFromImage`). `PictureSource::VideoTexture(VideoId)` draws with
  the pipeline `image` and its instance layout, so the rounded clips of the enclosing boxes apply as
  they do to a picture (`crates/platform/shaders/image.metal:42-58`,
  `display_list_encoder.rs:253-264`). Core Foundation objects held under the `Mutex` of the
  renderer are wrapped as `SharedTexture` and `SharedResidencySet` are, so that `Renderer` stays
  `Send` and `Sync`.
- **objc2-core-video.** It is not in the local registry: read the API of `0.3.2` in the registry
  sources after the first fetch, before designing on it. The functions that release a Core
  Foundation reference by consuming it are left out of the bindings (`CVPixelBufferRelease`,
  `CVBufferRelease`): ownership goes through `CFRetained`.
- **A video in the tree.** `Role::Video` is a replaced element as `Image` is
  (`crates/core/src/layout/element_styles.rs:31`); `MediaContent::Video { video, natural_size }`
  takes its size from the frame shown. The port `VideoStatuses` answers for a `VideoId`:
  `Waiting { is_running }` before the first frame, `Showing { size, serial, is_running }`, or
  `Released`. In `lay_out`, beside `size_images` (`element_tree.rs:690`), the tree sizes its
  videos, adds to the damage the painted bounds of a video whose serial differs from the one it
  painted, as `repaint_canvas` does (`element_tree.rs:579-588`), and asks a frame while an attached
  video runs, as moving elements and springs do (`element_tree.rs:745`). The video elements are kept
  in a list as `images_awaiting_size` is, so a frame allocates nothing. `paint_media` pushes
  `DisplayItem::Video { video, dest, clip }` placed by `object_rect`. The accessibility node takes
  `accesskit::Role::Video` (present in `accesskit 0.25.2`) and the name the component gives.
- **Exhaustive matches on the role.** `crates/core/src/editing/line_mode.rs:18`,
  `crates/teststand/src/markup.rs:47-55,75-115`, `crates/teststand/src/scene.rs:328-330`.
- **A source.** `VideoSource { fn frame_at(&mut self, time: Duration) -> Option<VideoFrame>; fn
  is_running(&self) -> bool; }`: `frame_at` gives the frame to show at `time` when it differs from
  the last one given. `time` is the `now` of the frame, the `targetTimestamp` of the display link
  (`surface_view.rs:148-151`): host time on the clock of `CACurrentMediaTime`, the value
  `AVPlayerItemVideoOutput` turns into the time of its item. The facade keeps the sources, not the
  renderer: a source built on AVFoundation is neither `Send` nor `Sync`.
- **The pull.** `HostedSurface::frame` (`crates/morok/src/hosted_surface.rs:100-113`) pulls before
  the tree runs: every stream whose source runs or was marked changed, once per `now` later than
  the last pulled — the windows and overlays of one refresh tell its time a little apart — and
  hands a new frame and the running state to the renderer. A source is called with the state of the
  application borrowed: it must return at once and never call into the `Application` or drop a
  stream, as `rules.md` already asks of the canvas painter.
- **Waking a paused stream.** A stream that does not run asks no frame, so a seek or a start would
  show nothing until another change ran one. `VideoStream::source_changed` marks the stream and asks
  every surface for a frame through the run loop (`Application::defer`, `application.rs:125-127`),
  so a handler may call it. A dropped stream releases its frames in the renderer; an element that
  still shows its id is its box alone.
- **The stylesheet of the component.** A new stylesheet of the kit is added by hand to
  `STYLESHEETS` in `crates/components/src/stylesheets.rs`, with the count in its type. The suite
  `screens` loads every stylesheet of the kit, so its etalons go stale until
  `etalons render screens`, which changes only the manifests — seen when `image.css` was added.
- **The stand.** Chrome is pinned (`crates/teststand/chrome.toml`); `etalons render` needs it,
  `check` does not. Chrome shows a video with a frame as the picture it holds — an `<img>` with a
  `data:` source and the classes of the element, as a picture is
  (`crates/teststand/src/markup.rs:81-96`) — and a stream that waits as a `<div>` with its classes,
  as an unreadable picture. The kit side decodes the same PNG into `BgraPixels` and shows it through
  `VideoFrame::from_pixels` and `show_video_frame`. A suite of its own keeps the etalons of
  `icons-images` untouched: one unexplained red `etalons verify icons-images` is on record.
- **The guide.** Every new name the facade, the components and the view export needs a row in
  `crates/morok/docs/index.md` (`crates/morok/tests/guide.rs:232`); every public item needs
  documentation (`cargo xtask public-docs .`, a step of `cargo xtask check`).
- **How LARETS uses it.** Sound: `AVPlayer` with an `AVAssetResourceLoaderDelegate` that answers
  ranges from the application's reader; no element takes part. Video: the same player with an
  `AVPlayerItemVideoOutput` asking `kCVPixelFormatType_32BGRA`, behind a `VideoSource`. PDF:
  `CGPDFDocument` over a `CGDataProvider` that reads by offset, each page drawn into `BgraPixels`
  and shown through `add_pixels`, its `Picture` dropped when the page leaves the screen. None of
  this is in the kit.
- **Limit of the proof.** The kit depends on no AVFoundation, so a source built on
  `AVPlayerItemVideoOutput` does not run here: a generated source stands for it, and LARETS accepts
  that path in its own plan. The retirement by finished frames cannot be made red on demand — the
  GPU finishes faster than a test can catch a frame in flight — so the test proves that a texture
  leaves once every renderer finished, and the reason it waits stands in this Knowledge.
- **Display.** `CADisplayLink` does not tick while the display is off; window tests and gates run
  under `caffeinate -d -u`.
- **Lint at HEAD.** `cargo xtask check` exits 0 at `62309c6`, the working tree unchanged before
  and after the run.

# Gameplan

<!-- 5 phases. Pictures come first: video frames retire through the retirement they bring. -->

### Phase 1: picture-ownership — An application owns its pictures and may hand them decoded

- [ ] `BgraPixels` in `morok-platform`, exported by the facade, by the rules of Knowledge.
- [ ] `ImageStore` takes pixels decoded and releases an id; a decoder that finishes after the
  release drops its result. `Renderer::add_pixels` and `release_image`; `image_status` answers
  `Released` for a released id.
- [ ] `ImageStatus::Released` in `morok-core`; the tree and the encoder treat it as Knowledge says.
- [ ] The retirement by finished frames, one module for every texture the renderer lets go:
  `ImageTextures` retires through it on release and on eviction, in place of the three counts.
- [ ] `Picture` in the facade; `Application::add_image` and `add_pixels` return one; the catalog
  (`crates/catalog/src/gallery.rs`, `crates/catalog/src/pages/images_page.rs`) and the guide
  (`pictures.md`, `rules.md`, `index.md`) follow.
- [ ] `crates/platform/tests/image_pipeline.rs`: pixels show as given; a released picture is its
  box alone and its status is `Released`; a decoder that finishes after the release leaves it
  released; the texture bytes of a released large picture return to zero once every renderer that
  drew it finished, two offscreen targets among them.
- [ ] `crates/core/tests/image_sizing.rs`: a released picture leaves its element its box alone.
  `crates/morok/tests/images.rs`: dropping the last `Picture` empties the element in the window.
- [ ] A mutation proves the release: the store keeps the state of a released id, the cases of
  release turn red, and it is taken back.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-platform --test image_pipeline
```
- Pixels show as given, a released picture is its box alone, and its texture goes once every renderer finished (exit 0).
```timeout=900s
cargo test -p morok-platform --test atlas_eviction
```
- The atlas still evicts its pages as before (exit 0).
```timeout=900s
cargo test -p morok-core --test image_sizing
```
- A released picture leaves its element its box alone (exit 0).
```timeout=900s
cargo test -p morok --test images
```
- In a window a picture shows while its owner holds it and goes when the last `Picture` is dropped (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check icons-images
```
- The pictures of the stand still match Chrome (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean, the index naming the new exports (exit 0).

### Phase 2: video-frames — The tree shows the frames of a stream the renderer holds (consumes phase 1: the retirement of textures by finished frames)

- [ ] `morok-core`: `VideoId`, `VideoStatus`, the port `VideoStatuses` and `TreeFrame::videos`;
  `Role::Video`, `MediaContent::Video`, `ElementTree::set_video` and `video`; the step of
  `lay_out`, `DisplayItem::Video` and the accessibility role of Knowledge. Every `TreeFrame` built
  in the workspace passes a port; the exhaustive matches of Knowledge take the role.
- [ ] `objc2-core-video` in the workspace and in `morok-platform`; `VideoFrame` and
  `UnsupportedFrame` by the rules of Knowledge.
- [ ] `VideoTextures`, `Renderer::show_video_frame`, `set_video_running` and `release_video`, and
  `VideoStatuses` for `Renderer`; `PictureSource::VideoTexture` drawn by the pipeline `image`;
  frames replaced or released retire through the module of the retirement; every command buffer
  uses the residency set of the videos.
- [ ] `HostedSurface` passes the renderer as the port of videos.
- [ ] `crates/core/tests/video_sizing.rs`: a stream that waits leaves its element its box alone;
  the first frame gives the natural size; a new serial damages the painted bounds and the same
  serial damages nothing; an attached running stream asks a frame in every frame and a paused one
  none; a released stream is the box alone; the node has the role `Video`.
- [ ] `crates/platform/tests/video_pipeline.rs`, offscreen: a frame made from pixels fills its
  box; `contain` and `cover` place it as they place a picture; a parent with `overflow: hidden` and
  a radius clips its corners; a replaced frame shows its own pixels and the replaced texture
  retires; a released stream draws nothing; `VideoFrame::new` refuses a buffer that is not BGRA and
  one with no surface, naming why.
- [ ] A mutation proves the running state: the tree asks no frame for a running stream,
  `video_sizing` turns red, and it is taken back.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-core --test video_sizing
```
- A video is sized by its frame, damaged by a new frame only, and keeps frames coming only while it runs (exit 0).
```timeout=900s
cargo test -p morok-platform --test video_pipeline
```
- A frame is drawn placed and clipped as a picture, a replaced frame retires through the retirement by finished frames, and a frame of another kind is refused (exit 0).
```timeout=900s
cargo test -p morok-core
```
- Every test of core passes with the new port and role (exit 0).
```timeout=900s
cargo test -p morok-platform --test display_link_idle
```
- A window with no damage still takes no display-link callback (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean (exit 0).

### Phase 3: video-component — An application shows a source of its own with the `Video` component (consumes phase 2: `VideoId`, `VideoFrame` and the streams of the renderer)

- [ ] `Mount::video` and the component `Video::new(video, label)`: the class `video`, the role and
  the name; `crates/components/src/video.css` (`display: block; object-fit: contain`) added to
  `STYLESHEETS`.
- [ ] `VideoSource` in `morok-platform`, exported by the facade; `Application::add_video_source`
  returns a `VideoStream` with `id` and `source_changed`; dropping it releases the stream.
- [ ] The pull of Knowledge in `HostedSurface::frame`, before the tree runs.
- [ ] The guide: a section on videos in `pictures.md` with a `no_run` example, the rules of a
  source in `rules.md`, the rows of `index.md`.
- [ ] `crates/components/tests/video.rs`: a video is a named picture of the role `Video`, takes its
  size from the host and shows the stream its signal names.
- [ ] `crates/morok/tests/video_frames.rs` (`harness = false`, `[[test]]` in
  `crates/morok/Cargo.toml`), on a generated source: while it runs, the presented frames follow its
  frames and the pixels of `frame_image` are those of its current frame; paused, the window takes at
  most one more display-link callback; `source_changed` while paused shows one new frame; dropping
  the stream leaves the box alone.
- [ ] `etalons render screens`: the new stylesheet changes only the manifests of the suite.
- [ ] A mutation proves the pull: the facade pulls a source on its first frame only,
  `video_frames` turns red, and it is taken back.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-components --test video
```
- The component is a named video of the role `Video` that shows the stream its signal names (exit 0).
```timeout=900s
cargo test -p morok --test video_frames
```
- In a window the frames of a source follow it while it runs, stop when it pauses, wake on a change, and go with the stream (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check screens
```
- The screens of the stand match Chrome with the new stylesheet of the kit (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean, the guide and its index among them (exit 0).

### Phase 4: video-stand — The stand compares a video with Chrome (consumes phase 3: the `Video` component and its stylesheet)

- [ ] `Scene::add_video(parent, class_names, ImageSource)` and `Scene::video(ImageSource) ->
  VideoId` for a mounted component, as `add_image` and `picture` are; `mount` records the videos of
  a component.
- [ ] The markup and the kit side of Knowledge for `Role::Video`.
- [ ] The suite `video` (`crates/teststand/src/suites/video.rs`,
  `crates/teststand/suites/video.css`) in `crates/teststand/src/suites.rs`: the case `fits`, the
  five values of `object-fit` under a parent with `overflow: hidden` and a radius; the case
  `video-component`, `Video` with a frame and one that waits; `etalons render video`.
- [ ] A mutation proves the kit side: every video drawn stretched whatever its `object-fit`,
  `check video` turns red, and it is taken back.

**Done when (EXECUTABLE):**
```timeout=900s
cargo run -p morok-teststand -- check video
```
- A video under every `object-fit`, clipped by a rounded parent, and a waiting one match Chrome (exit 0).
```timeout=900s
cargo run -p morok-teststand -- check icons-images
```
- The pictures of the stand still match Chrome (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean (exit 0).

### Phase 5: wire — An application shows pictures it owns and a video of its own through the real kit (consumes phases 1-4)

- [ ] The page of images of the catalog: a picture the catalog computes as `BgraPixels`, and a
  `Video` of a generated source — a gradient that moves with the time it is asked for, made with
  `VideoFrame::from_pixels` — with a button that pauses and plays it.
- [ ] `crates/catalog/tests/wire_media.rs` (`harness = false`, `[[test]]` in
  `crates/catalog/Cargo.toml`): the catalog opened on the page of images, real modules only; the
  picture from pixels is on screen; frames follow the source while it plays and stop when the
  button pauses it.
- [ ] `docs/GRILL-morok.md`: decision 19 amended on 2026-12-08, additions only — `Image` takes
  decoded pixels and is owned by its application; `Video` shows the frames of a source of the
  application; under "The AppKit boundary", the line that media are decoded and played by the
  application with the frameworks of the system and that the kit hosts no view of theirs.
  `docs/MOROK-ARCHITECTURE.md`: pictures and videos in §4, the role in §5, the primitive in §8, the
  line in §10.
- [ ] A mutation proves the whole path: the facade never pulls a source, `wire_media` turns red,
  and it is taken back.

**Done when (EXECUTABLE):**
```timeout=900s
cargo test -p morok-catalog --test wire_media
```
- The catalog shows a picture from pixels and a video whose frames follow its source while it plays and stop when it pauses (exit 0).
```
grep -q 2026-12-08 docs/GRILL-morok.md
```
- The protocol records the amendment of decision 19 (exit 0).
```
grep -q VideoSource docs/MOROK-ARCHITECTURE.md
```
- The architecture names the source of frames (exit 0).
```timeout=900s
cargo xtask check
```
- Formatting, clippy, the comment rules and the documentation checks are clean (exit 0).
