use morok_components::view::SurfaceId;
use morok_core::{ElementTree, Point, Size};
use morok_platform::FrameStatistics;

use crate::hosted_surface::HostedSurface;

/// A panel of an application: a window without a frame over the windows of every application,
/// at a point of the desktop the application chooses, with one surface and a tree of its own.
/// It takes the keyboard without making the application the active one, and is on screen until
/// this value is dropped: nothing else closes it. A panel is not dropped while the application
/// handles an event or runs [`Application::update`](crate::Application::update).
#[derive(Debug)]
pub struct Panel {
    pub(crate) platform: morok_platform::Panel<HostedSurface>,
    pub(crate) surface: SurfaceId,
}

impl Panel {
    /// The size of the surface in CSS pixels.
    pub fn viewport(&self) -> Size {
        self.platform.viewport()
    }

    /// Moves the panel so that its top left corner lies at `top_left`, in points of the desktop.
    pub fn move_to(&self, top_left: Point) {
        self.platform.move_to(top_left);
    }

    /// Resizes the panel so that its surface takes `content_size` CSS pixels, in whole points.
    /// Its top left corner stays where it is.
    pub fn set_content_size(&self, content_size: Size) {
        self.platform.set_content_size(content_size);
    }

    /// Names what runs once the panel stopped taking the keyboard: another panel or window of
    /// the application took it, or another application did. It runs on a later turn of the run
    /// loop, where it may drop this value, and does not run for the panel being dropped. It
    /// takes the place of a handler named before.
    pub fn on_focus_lost(&self, handler: impl Fn() + 'static) {
        self.platform.on_focus_lost(handler);
    }

    /// What the frame loop of the panel has done since the panel opened.
    pub fn frame_statistics(&self) -> FrameStatistics {
        self.platform.frame_statistics()
    }

    /// Reads or changes the tree of the panel directly. A change the tree notices asks for a
    /// frame by itself.
    pub fn with_tree<Outcome>(&self, access: impl FnOnce(&mut ElementTree) -> Outcome) -> Outcome {
        self.platform.update(|content| {
            let state = &mut *content.state.borrow_mut();
            access(state.surfaces.surface_mut(self.surface).tree_mut())
        })
    }
}
