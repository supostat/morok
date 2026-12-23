# Pictures

Four kinds of element show something that is no box and no text: an image the application
loaded, a video whose frames the application hands in, an icon of the kit or of the application,
and a canvas the application draws itself.

## Images

An application hands the kit the **encoded bytes** of a picture — PNG, JPEG, HEIC or any format
the system reads — and gets a `Picture`. The kit decodes off the main thread. The bytes are the
one way in for an encoded picture: the application reads its files itself.

```rust,no_run
use morok::components::Image;
use morok::core::Size;
use morok::{Application, ApplicationError, Styles, TitleBar, WindowOptions};

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    let encoded = std::fs::read("meadow.png").expect("the picture is readable");
    let meadow = application.add_image(encoded);

    let options = WindowOptions {
        title: String::from("Meadow"),
        content_size: Size {
            width: 640.0,
            height: 480.0,
        },
        blur_behind: false,
        title_bar: TitleBar::Standard,
    };
    let _window = application.open_window(&options, |mount| {
        Image::new(meadow.id(), "A meadow in the morning").mount(mount)
    });
    application.run();
    Ok(())
}
```

- `Image::new(image, label)`: `label` is what an assistive technology reads. The image is a
  property: a `Signal<ImageId>` shows whichever picture it holds.
- An image is shown at its natural size unless its style gives it a width or a height; then
  `object-fit` says how the picture fills the box.
- While the picture decodes, and when its bytes are no picture, the element is its box alone.
  `Application::image_status` tells which: `ImageStatus::Decoding`, `Unreadable` or
  `Decoded(size)`.
- `Picture::id` gives the `ImageId` an element shows. An `ImageId` is `Copy`: one picture may be
  shown by any number of elements, in any window of the application.

### Pixels the application made

A picture the application decoded or drew itself — a page of a document, a frame it rendered —
goes in as `BgraPixels` through `Application::add_pixels`, and is ready at once: no thread, no
`Decoding`. The pixels are rows from the top with no padding, four bytes each of premultiplied
blue, green, red and alpha in sRGB; the natural size is the pixel size taken as CSS pixels.
`BgraPixels::new` panics when a side is zero or the bytes are not `width × height × 4`.

```rust
use morok::BgraPixels;

/// A square of opaque orange, `side` pixels wide.
fn orange_square(side: u32) -> BgraPixels {
    let [blue, green, red, alpha] = [0, 128, 255, 255];
    BgraPixels::new(side, side, [blue, green, red, alpha].repeat((side * side) as usize))
}
```

### Who holds a picture

The kit holds a picture while a `Picture` of it lives. A clone is another handle to the same
picture; when the last one is dropped the kit lets the picture go: its pixels and its texture
leave, the texture once the frames that may still read it have finished.

- Drop the `Picture` when the picture leaves the screen: the pages of a long document, the
  photos a list scrolled past. Keep it in what shows the picture — the state of a page, the item
  of a list — and it goes with that.
- An element that still shows the id of a released picture draws no picture from its next frame
  on, and `Application::image_status` answers `ImageStatus::Released`.
- Dropping a `Picture` borrows nothing of the application: a handler or an effect may drop one.

The catalog shows a PNG and a JPEG under every `object-fit`, and a drop zone that takes an image
file from Finder: `crates/catalog/src/pages/images_page.rs`, with the pictures added in
`crates/catalog/src/gallery.rs`. The zone holds the picture of the last drop and lets the one
before it go.

## Videos

The kit plays nothing. An application plays a video with a player of its own — an `AVPlayer`
with an `AVPlayerItemVideoOutput` — and hands the kit the frames through a `VideoSource`; a
`Video` shows them, laid out, clipped and ordered like an image. Sound has no element: the
application plays it with `AVFoundation` and builds its controls from components.

```rust,no_run
use std::time::Duration;

use morok::components::Video;
use morok::core::Size;
use morok::{Application, ApplicationError, BgraPixels, Styles, VideoFrame, VideoSource, TitleBar, WindowOptions};

/// Ten frames a second that brighten from black to orange and start again.
struct Pulse {
    last_tenth: Option<u128>,
}

impl VideoSource for Pulse {
    fn frame_at(&mut self, time: Duration) -> Option<VideoFrame> {
        let tenth = time.as_millis() / 100;
        if self.last_tenth == Some(tenth) {
            return None;
        }
        self.last_tenth = Some(tenth);
        let level = (tenth % 10) as u8 * 25;
        let [blue, green, red, alpha] = [0, level / 2, level, 255];
        let pixels = BgraPixels::new(320, 180, [blue, green, red, alpha].repeat(320 * 180));
        Some(VideoFrame::from_pixels(&pixels))
    }

    fn is_running(&self) -> bool {
        true
    }
}

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    let pulse = application.add_video_source(Pulse { last_tenth: None });
    let options = WindowOptions {
        title: String::from("Pulse"),
        content_size: Size {
            width: 640.0,
            height: 360.0,
        },
        blur_behind: false,
        title_bar: TitleBar::Standard,
    };
    let _window = application.open_window(&options, |mount| {
        Video::new(pulse.id(), "An orange pulse").mount(mount)
    });
    application.run();
    Ok(())
}
```

- `Video::new(video, label)`: `label` is what an assistive technology reads. The video is a
  property: a `Signal<VideoId>` shows whichever stream it holds.
- While `is_running` answers true, the kit asks `frame_at` for the frame at the time of every
  frame of the screen, once per time. `frame_at` returns a frame when it differs from the last
  one it gave, and none while the last one stands.
- `time` is when the frame of the screen is shown, host time on the clock of
  `CACurrentMediaTime`: a video output turns it into the time of its item with
  `itemTimeForHostTime`, and gives the buffer of that time through
  `copyPixelBufferForItemTime`.
- A frame is premultiplied 32-bit BGRA in sRGB on an `IOSurface`. `VideoFrame::new` takes a
  `CVPixelBuffer` of `kCVPixelFormatType_32BGRA` that a surface backs — what a video output
  gives when its pixel buffer attributes ask for that format and for `IOSurface` properties — and
  refuses any other with an `UnsupportedFrame` that says why. `VideoFrame::from_pixels` makes a
  frame of `BgraPixels`.
- A video is shown at the size of its frame unless its style gives it a width or a height; then
  `object-fit` says how the frame fills the box. Before the first frame the element is its box
  alone.
- A source that does not run is not asked. After a seek or a start the application calls
  `VideoStream::source_changed`, and the windows ask the source for a frame in their next frame.
  A new stream is asked for its first frame whether it runs or not.
- A window takes frames from the screen while one of its videos runs, and stops once they all
  pause.

### Who holds a stream

The kit holds a stream while its `VideoStream` lives. Dropping it releases the stream: its frames
leave once the frames that may still read them have finished, and a video that still shows its id
is its box alone. A handler or an effect may drop one; a source may not, since the kit asks the
sources with the state of the application borrowed ([Rules](rules.md#what-a-caller-must-keep)).

A document is shown as pictures, not as a video: the application draws each page with Core
Graphics into `BgraPixels`, hands it in through `Application::add_pixels`, and drops its
`Picture` when the page leaves the screen.

## Icons

The icons of the kit are the variants of `morok::components::KitIcon`; `KitIcon::ALL` lists them.
`Mount::kit_icon` creates an element that shows one.

```rust
use morok::components::KitIcon;
use morok::components::tokens::TOKENS;
use morok::components::view::Mount;
use morok::core::ElementId;
use morok::style::{ColorValue, Declaration};

fn folder_icon(mount: &mut Mount<'_>) -> ElementId {
    mount
        .kit_icon(KitIcon::Folder)
        .inline(Declaration::Color(ColorValue::Token(TOKENS.color_accent)))
        .id()
}
```

- An icon has no size of its own: its style gives it a width and a height. In the catalog that is
  the class `.icon-glyph` of `crates/catalog/styles/pages.css`.
- An icon drawn in `currentColor` takes the `color` of its element, so it follows the theme like
  a text.
- The components take an icon as a `KitIcon`: `IconButton::new(icon, label)`,
  `SidebarItem::icon`, `MenuCommand::icon`, `MenuItem::icon`.
- The icons of the kit are the SVG files of `design/icons`, and the catalog shows them by name
  in `crates/catalog/src/pages/icons_page.rs`.

### Icons of the application

An icon of the application goes in as the text of an SVG through `Application::add_icon`, which
gives the `IconId` of `morok::core` that `Mount::icon` shows in any window. The application reads
its files itself, as it does for images, or puts them into its binary with `include_str!`.

```rust,no_run
use morok::components::tokens::TOKENS;
use morok::core::Size;
use morok::style::{ColorValue, Declaration};
use morok::{Application, ApplicationError, Styles, TitleBar, WindowOptions};

const PLAY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><path d="M6 4l10 6-10 6z"/></svg>"#;

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    let play = application.add_icon(PLAY)?;
    let options = WindowOptions {
        title: String::from("Player"),
        content_size: Size {
            width: 480.0,
            height: 320.0,
        },
        blur_behind: false,
        title_bar: TitleBar::Standard,
    };
    let _window = application.open_window(&options, |mount| {
        mount
            .icon(play)
            .inline(Declaration::Color(ColorValue::Token(TOKENS.color_accent)))
            .id()
    });
    application.run();
    Ok(())
}
```

- `currentColor` in the SVG is the `color` of the element. An icon drawn in `currentColor` alone
  is tinted with it and follows the theme as the icons of the kit do; an icon with colors of its
  own keeps them, whatever `color` says.
- A text that is no SVG is `RendererError::UnreadableIcon`, with what the parser said.
- An icon stays while the application runs, and an `IconId` is `Copy`: the application adds each
  icon once, before its first window, and keeps the ids.
- `IconButton`, `SidebarItem`, `MenuCommand` and `MenuItem` take a `KitIcon` only.

## Canvases

A canvas is an element the kit lays out, clips and orders like any other, and whose content the
application draws through the renderer of the kit. Two things make one:

1. An element created with `Mount::canvas(canvas)`, where `canvas` is a `CanvasId`: a number the
   application chose for it.
2. A painter, a type that implements `CanvasPainter`, named once for the whole application with
   `Application::set_canvas_painter`. The kit calls `draw` once per canvas per frame, in paint
   order, with the pass clipped to the canvas.

```rust,no_run
use morok::components::tokens::TOKENS;
use morok::core::{CanvasId, Rect, Size};
use morok::style::{Declaration, LengthPercentage, LengthPercentageAuto, Pixels};
use morok::{Application, ApplicationError, CanvasEncoder, CanvasPainter, Styles, TitleBar, WindowOptions};

const LEVEL_METER: CanvasId = CanvasId(1);

/// Draws a bar filled to three quarters, in the accent color of the theme.
struct MeterPainter;

impl CanvasPainter for MeterPainter {
    fn draw(&mut self, canvas: CanvasId, encoder: &mut CanvasEncoder<'_>) {
        if canvas != LEVEL_METER {
            return;
        }
        let region = encoder.region();
        let accent = *encoder.theme().resolve(TOKENS.color_accent);
        encoder.fill(Rect::new(0.0, 0.0, region.width * 0.75, region.height), accent);
    }
}

fn pixels(pixels: f32) -> LengthPercentageAuto {
    LengthPercentageAuto::LengthPercentage(LengthPercentage {
        pixels: Pixels(pixels),
        fraction: None,
        tokens: std::borrow::Cow::Borrowed(&[]),
    })
}

fn main() -> Result<(), ApplicationError> {
    let application = Application::new(Styles::of_kit())?;
    application.set_canvas_painter(MeterPainter);
    let options = WindowOptions {
        title: String::from("Level"),
        content_size: Size {
            width: 320.0,
            height: 80.0,
        },
        blur_behind: false,
        title_bar: TitleBar::Standard,
    };
    let _window = application.open_window(&options, |mount| {
        mount
            .canvas(LEVEL_METER)
            .inline(Declaration::Width(pixels(280.0)))
            .inline(Declaration::Height(pixels(16.0)))
            .id()
    });
    application.run();
    Ok(())
}
```

- A canvas has no size of its own: its style gives it a width and a height.
- What `draw` is given is in CSS pixels from the top left corner of the canvas:
  `CanvasEncoder::region` is its content box, with the scale of the device pixels.
- `fill` fills a rectangle and `fill_ring_sector` a `RingSector`, the part of a ring between two
  angles. `metal_encoder` is the Metal encoder of the pass, for an application that draws with
  pipelines of its own.
- `CanvasEncoder::theme` holds the values of the tokens of the window: a painter that resolves
  its colors there follows the theme and the color scheme without being told of a change.
- The painter draws what it holds. Data that changes reaches it through what the application
  shares with it — an `Rc<RefCell<…>>`, or one canvas per state, chosen by a signal: the canvas
  is a property, and a `Signal<CanvasId>` or a `Memo<CanvasId>` shows whichever it holds.

The disk map of the catalog draws a sunburst and a treemap this way: the element in
`crates/catalog/src/disk_map.rs`, the painter in `crates/catalog/src/disk_map_painter.rs`.
