//! A macOS UI kit that renders the whole interface through Metal.
//!
//! An application is built from components: functions that run once, build elements and bind
//! their properties to signals. This crate is the composition root — it gives the components
//! the windows, the text and the renderer of the platform — and the one crate an application
//! depends on: the layers of the kit are its modules.
//!
//! The [`guide`] is the way in: how an application is built on the kit, chapter by chapter.

#![forbid(unsafe_code)]

mod application;
mod application_error;
mod application_state;
pub mod guide;
mod hosted_surface;
mod panel;
mod shared_canvas_painter;
mod styles;
mod video_sources;
mod video_stream;
mod window;

pub use application::Application;
pub use application_error::ApplicationError;
pub use morok_components as components;
pub use morok_core as core;
pub use morok_platform::{
    Appearance, AtlasStatistics, AtlasUsage, BgraPixels, CanvasEncoder, CanvasPainter, CanvasRegion, Display,
    DockPresence, FontError, FrameImage, FrameStatistics, MainSender, PanelLevel, PanelOptions, PanelSpaces, Picture,
    RendererError, RingSector, StatusItem, Timer, TitleBar, UnsupportedFrame, VideoFrame, VideoSource, WindowOptions,
    WindowVisibility, register_font_file as register_font,
};
pub use morok_reactive as reactive;
pub use morok_style as style;
pub use panel::Panel;
pub use styles::Styles;
pub use video_stream::VideoStream;
pub use window::Window;

/// The signal graph of an application: its effects act on the surfaces of the application.
pub type Runtime = morok_reactive::Runtime<morok_components::view::Surfaces>;
