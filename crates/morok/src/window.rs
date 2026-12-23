use std::rc::Rc;

use morok_components::view::SurfaceId;
use morok_core::{ElementTree, Size};
use morok_platform::{FrameImage, FrameStatistics, OffscreenTarget, WindowVisibility};

use crate::hosted_surface::HostedSurface;
use crate::shared_canvas_painter::SharedCanvasPainter;

/// A window of an application: one surface with a tree of its own, on screen until this value
/// is dropped or the button of its frame closes it. A window is not dropped while the
/// application handles an event or runs [`Application::update`](crate::Application::update).
#[derive(Debug)]
pub struct Window {
    pub(crate) platform: morok_platform::Window<HostedSurface>,
    pub(crate) surface: SurfaceId,
    /// The application whose renderer draws the window.
    pub(crate) application: Rc<morok_platform::Application>,
    pub(crate) canvas_painter: SharedCanvasPainter,
}

impl Window {
    /// The size of the surface in CSS pixels.
    pub fn viewport(&self) -> Size {
        self.platform.viewport()
    }

    /// The height of the band at the top of the surface that the title bar covers, in CSS
    /// pixels: 0 under [`TitleBar::Standard`](crate::TitleBar::Standard), where the title bar lies
    /// above the surface. The application keeps controls out of the band.
    pub fn title_bar_height(&self) -> f32 {
        self.platform.title_bar_height()
    }

    /// Resizes the window so that its surface takes `content_size` CSS pixels.
    pub fn set_content_size(&self, content_size: Size) {
        self.platform.set_content_size(content_size);
    }

    /// Keeps the user from making the surface smaller than `content_min_size` CSS pixels when
    /// they resize the window by its frame.
    pub fn set_content_min_size(&self, content_min_size: Size) {
        self.platform.set_content_min_size(content_min_size);
    }

    /// What the frame loop of the window has done since the window opened.
    pub fn frame_statistics(&self) -> FrameStatistics {
        self.platform.frame_statistics()
    }

    /// Whether the window is open: false once the button of its frame closed it.
    pub fn is_open(&self) -> bool {
        self.platform.is_open()
    }

    /// What the user sees of the window: shown, minimised into the Dock, or hidden with the
    /// application. A window behind the windows of another application, or on another
    /// desktop, is shown.
    ///
    /// # Panics
    ///
    /// When the frame closed the window: closing is no visibility, and
    /// [`is_open`](Self::is_open) tells of it.
    pub fn visibility(&self) -> WindowVisibility {
        self.platform.visibility()
    }

    /// Names what runs once the user sees the window otherwise: minimised into the Dock, hidden
    /// with the application, or back on screen. It runs on a later turn of the run loop, once
    /// for every change; the window closing does not reach it. It takes the place of a handler
    /// named before.
    pub fn on_visibility_changed(&self, handler: impl Fn(WindowVisibility) + 'static) {
        self.platform.on_visibility_changed(handler);
    }

    /// Names what runs once the button of the frame closed the window. Everything mounted on
    /// its surface is gone by then; the handler runs on the next turn of the run loop, where it
    /// may drop this value, and dropping it closes nothing again. It takes the place of a
    /// handler named before; named after the window closed, it runs on the next turn too.
    pub fn on_closed(&self, handler: impl FnOnce() + 'static) {
        self.platform.on_closed(handler);
    }

    /// The last frame of the window drawn again off screen, as the renderer of the application
    /// drew it on screen: the display list the tree built last, at the scale of the screen the
    /// window is on, its canvases drawn by the painter of the application. The overlays opened
    /// over the window are windows of their own and are not in it.
    ///
    /// # Panics
    ///
    /// When the frame closed the window: its surface is gone.
    pub fn frame_image(&self) -> FrameImage {
        let mut target = OffscreenTarget::new(self.application.renderer(), self.viewport(), self.platform.scale());
        target.set_canvas_painter(Box::new(self.canvas_painter.clone()));
        self.platform.update(|content| {
            let state = content.state.borrow();
            let tree = state.surfaces.surface(self.surface).tree();
            target.render(tree.display_list(), tree.theme())
        })
    }

    /// Reads or changes the tree of the window directly. A change the tree notices asks for a
    /// frame by itself.
    ///
    /// # Panics
    ///
    /// When the frame closed the window: its surface is gone.
    pub fn with_tree<Outcome>(&self, access: impl FnOnce(&mut ElementTree) -> Outcome) -> Outcome {
        self.platform.update(|content| {
            let state = &mut *content.state.borrow_mut();
            access(state.surfaces.surface_mut(self.surface).tree_mut())
        })
    }
}
