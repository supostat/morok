use std::cell::RefCell;
use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;

use morok_core::{FrameScheduler, Size};
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBackingStoreType, NSTitlebarSeparatorStyle, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow, NSWindowStyleMask,
    NSWindowTitleVisibility,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use crate::application::Application;
use crate::canvas::canvas_painter::CanvasPainter;
use crate::frame_image::FrameImage;
use crate::frame_statistics::FrameStatistics;
use crate::hosted_view::hosted_view;
use crate::surface_content::SurfaceContent;
use crate::surface_settings::SurfaceSettings;
use crate::surface_view::SurfaceView;
use crate::title_bar::TitleBar;
use crate::window_options::WindowOptions;
use crate::window_visibility::WindowVisibility;

/// A window of the system showing one surface. The window is on screen until the value is
/// dropped or the button of its frame closes it, whichever comes first.
pub struct Window<Content> {
    native: Retained<NSWindow>,
    view: Retained<SurfaceView>,
    content: Rc<RefCell<Content>>,
}

impl<Content: SurfaceContent + 'static> Window<Content> {
    /// Opens a window on the content `build_content` returns. The content is given the frame
    /// scheduler of the window, for its tree to ask for frames through, and the settings of the
    /// system the window opens under. The surface takes the keyboard of the window.
    pub fn open(
        application: &Application,
        options: &WindowOptions,
        build_content: impl FnOnce(Box<dyn FrameScheduler>, SurfaceSettings) -> Content,
    ) -> Self {
        let main_thread = application.main_thread();
        let content_rect = NSRect::new(NSPoint::ZERO, ns_size(options.content_size));
        let (view, content) = hosted_view(application, content_rect, !options.blur_behind, build_content);

        let style = style_mask(options.title_bar);
        // SAFETY: the window is created on the main thread, and it is not released when closed:
        // this value owns it.
        let native = unsafe {
            let native = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main_thread),
                content_rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            native.setReleasedWhenClosed(false);
            native
        };
        native.setTitle(&NSString::from_str(&options.title));
        if options.title_bar == TitleBar::UnderContent {
            clear_the_title_bar_of(&native);
        }
        if options.blur_behind {
            native.setContentView(Some(&blurred_backdrop_under(&view, content_rect)));
        } else {
            native.setContentView(Some(&view));
        }
        native.makeFirstResponder(Some(&view));
        native.center();
        native.makeKeyAndOrderFront(None);
        view.read_visibility();
        Self { native, view, content }
    }

    /// Reads or changes the content. A change its tree notices asks for a frame by itself.
    pub fn update<Outcome>(&self, change: impl FnOnce(&mut Content) -> Outcome) -> Outcome {
        change(&mut self.content.borrow_mut())
    }
}

impl<Content> Window<Content> {
    /// The size of the surface in CSS pixels.
    pub fn viewport(&self) -> Size {
        self.view.viewport()
    }

    /// Device pixels per CSS pixel on the screen the window is shown on.
    pub fn scale(&self) -> f32 {
        self.view.scale()
    }

    /// Whether the window is open: false once the button of its frame closed it.
    pub fn is_open(&self) -> bool {
        !self.view.is_closed()
    }

    /// What the user sees of the window: shown, minimised into the Dock, or hidden with the
    /// application.
    ///
    /// # Panics
    ///
    /// When the frame closed the window: closing is no visibility, and `is_open` tells of it.
    pub fn visibility(&self) -> WindowVisibility {
        self.view.visibility()
    }

    /// Names what runs once the user sees the window otherwise: minimised, hidden with the
    /// application, or back on screen. It runs on a later turn of the run loop, once for every
    /// change, and not for the window closing. It takes the place of a handler named before.
    pub fn on_visibility_changed(&self, handler: impl Fn(WindowVisibility) + 'static) {
        self.view.set_visibility_handler(Rc::new(handler));
    }

    /// Names what runs once the button of the frame, or a command of the system, closed the
    /// window: on the next turn of the run loop, where it may drop this value. It takes the
    /// place of a handler named before; named after the window closed, it runs on the next
    /// turn too.
    pub fn on_closed(&self, handler: impl FnOnce() + 'static) {
        self.view.set_closed_handler(Box::new(handler));
    }

    /// The height of the band at the top of the surface that the title bar covers, in CSS
    /// pixels: 0 under [`TitleBar::Standard`], where the title bar lies above the surface.
    pub fn title_bar_height(&self) -> f32 {
        let surface_height = self.view.frame().size.height;
        let uncovered_height = self.native.contentLayoutRect().size.height;
        (surface_height - uncovered_height) as f32
    }

    /// Resizes the window so that its surface takes `content_size` CSS pixels.
    pub fn set_content_size(&self, content_size: Size) {
        self.native.setContentSize(ns_size(content_size));
    }

    /// Keeps the user from making the surface smaller than `content_min_size` CSS pixels when
    /// they resize the window by its frame.
    pub fn set_content_min_size(&self, content_min_size: Size) {
        self.native.setContentMinSize(ns_size(content_min_size));
    }

    /// What the frame loop of the window has done since the window opened.
    pub fn frame_statistics(&self) -> FrameStatistics {
        self.view.statistics()
    }

    /// The picture the window gave the system for the last drag it began there, read back from
    /// the image the dragging session shows under the pointer: rows from the top, in device
    /// pixels. None while the window has begun no drag with a picture.
    pub fn handed_drag_picture(&self) -> Option<FrameImage> {
        self.view.handed_drag_picture()
    }

    /// Names who draws the canvases of the window.
    pub fn set_canvas_painter(&self, painter: Box<dyn CanvasPainter>) {
        self.view.set_canvas_painter(painter);
    }
}

impl<Content> Debug for Window<Content> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("Window")
            .field("viewport", &self.viewport())
            .field("frame_statistics", &self.frame_statistics())
            .finish_non_exhaustive()
    }
}

impl<Content> Drop for Window<Content> {
    /// A window its frame closed is not closed again.
    fn drop(&mut self) {
        if self.view.is_closed() {
            return;
        }
        self.view.close();
        self.native.close();
    }
}

fn style_mask(title_bar: TitleBar) -> NSWindowStyleMask {
    let standard = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable;
    match title_bar {
        TitleBar::Standard => standard,
        TitleBar::UnderContent => standard | NSWindowStyleMask::FullSizeContentView,
    }
}

/// Leaves of the title bar only the buttons of the window, over the surface.
fn clear_the_title_bar_of(native: &NSWindow) {
    native.setTitlebarAppearsTransparent(true);
    native.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    native.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
}

/// A view of the system that shows what lies behind the window, blurred, with `view` over
/// all of it: the surface of `view` shows the blur through wherever it is not opaque.
fn blurred_backdrop_under(view: &SurfaceView, frame: NSRect) -> Retained<NSVisualEffectView> {
    let backdrop = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(view.mtm()), frame);
    backdrop.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    backdrop.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
    backdrop.setState(NSVisualEffectState::FollowsWindowActiveState);
    view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    backdrop.addSubview(view);
    backdrop
}

fn ns_size(size: Size) -> NSSize {
    NSSize::new(f64::from(size.width), f64::from(size.height))
}
