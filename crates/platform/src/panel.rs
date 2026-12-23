use std::cell::RefCell;
use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;

use morok_core::{FrameScheduler, Point, Rect, Size};
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_foundation::{NSPoint, NSRect, NSSize};

use crate::application::Application;
use crate::canvas::canvas_painter::CanvasPainter;
use crate::floating_panel::FloatingPanel;
use crate::frame_statistics::FrameStatistics;
use crate::hosted_view::hosted_view;
use crate::overlay::screen_space::{ScreenSpace, window_size};
use crate::panel_options::PanelOptions;
use crate::surface_content::SurfaceContent;
use crate::surface_settings::SurfaceSettings;
use crate::surface_view::SurfaceView;

/// A window of the application without a frame, standing over the windows of every application
/// at a point of the desktop the application chooses: it shows only what its surface draws, and
/// takes the keyboard without making the application the active one. It is on screen until the
/// value is dropped; nothing else closes it.
pub struct Panel<Content> {
    native: Retained<FloatingPanel>,
    view: Retained<SurfaceView>,
    content: Rc<RefCell<Content>>,
}

impl<Content: SurfaceContent + 'static> Panel<Content> {
    /// Opens a panel on the content `build_content` returns, as [`Window::open`] opens a window,
    /// and gives it the keyboard: the surface takes the keys, and the application stays as
    /// active or inactive as it was.
    ///
    /// [`Window::open`]: crate::Window::open
    pub fn open(
        application: &Application,
        options: &PanelOptions,
        build_content: impl FnOnce(Box<dyn FrameScheduler>, SurfaceSettings) -> Content,
    ) -> Self {
        let main_thread = application.main_thread();
        let size = window_size(options.content_size);
        let (view, content) = hosted_view(application, NSRect::new(NSPoint::ZERO, size), false, build_content);
        let frame = ScreenSpace::current(main_thread).to_desktop(desktop_rect(options.top_left, size));
        let native = FloatingPanel::new(main_thread, frame, options.level, options.spaces);
        native.setContentView(Some(&view));
        native.makeFirstResponder(Some(&view));
        native.orderFrontRegardless();
        native.makeKeyWindow();
        Self { native, view, content }
    }

    /// Reads or changes the content. A change its tree notices asks for a frame by itself.
    pub fn update<Outcome>(&self, change: impl FnOnce(&mut Content) -> Outcome) -> Outcome {
        change(&mut self.content.borrow_mut())
    }
}

impl<Content> Panel<Content> {
    /// The size of the surface in CSS pixels.
    pub fn viewport(&self) -> Size {
        self.view.viewport()
    }

    /// Device pixels per CSS pixel on the screen the panel is shown on.
    pub fn scale(&self) -> f32 {
        self.view.scale()
    }

    /// Moves the panel so that its top left corner lies at `top_left`, in points of the desktop,
    /// at the nearest whole point.
    pub fn move_to(&self, top_left: Point) {
        self.place(top_left, self.native.frame().size);
    }

    /// Resizes the panel so that its surface takes `content_size` CSS pixels, in whole points.
    /// Its top left corner stays where it is.
    pub fn set_content_size(&self, content_size: Size) {
        let top_left = ScreenSpace::current(self.native.mtm())
            .of_desktop_rect(self.native.frame())
            .origin();
        self.place(top_left, window_size(content_size));
    }

    /// Names what runs once the panel stopped taking the keyboard, because another panel or
    /// window took it, or another application did. It runs on a later turn of the run loop, not
    /// for the panel being dropped, and takes the place of a handler named before.
    pub fn on_focus_lost(&self, handler: impl Fn() + 'static) {
        self.view.set_focus_lost_handler(Rc::new(handler));
    }

    /// What the frame loop of the panel has done since the panel opened.
    pub fn frame_statistics(&self) -> FrameStatistics {
        self.view.statistics()
    }

    /// Names who draws the canvases of the panel.
    pub fn set_canvas_painter(&self, painter: Box<dyn CanvasPainter>) {
        self.view.set_canvas_painter(painter);
    }

    fn place(&self, top_left: Point, size: NSSize) {
        let frame = ScreenSpace::current(self.native.mtm()).to_desktop(desktop_rect(top_left, size));
        self.native.setFrame_display(frame, true);
    }
}

impl<Content> Debug for Panel<Content> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("Panel")
            .field("viewport", &self.viewport())
            .field("frame_statistics", &self.frame_statistics())
            .finish_non_exhaustive()
    }
}

impl<Content> Drop for Panel<Content> {
    fn drop(&mut self) {
        self.view.close();
        self.native.orderOut(None);
        self.native.close();
    }
}

/// `AppKit` widened a panel whose corner lay between whole points by a point, so the corner
/// goes to the nearest whole point and the surface keeps its size.
fn desktop_rect(top_left: Point, size: NSSize) -> Rect {
    Rect {
        x: top_left.x.round(),
        y: top_left.y.round(),
        width: size.width as f32,
        height: size.height as f32,
    }
}
