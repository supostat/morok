use std::cell::RefCell;
use std::rc::Rc;

use morok_core::FrameScheduler;
use objc2::rc::Retained;
use objc2_foundation::NSRect;

use crate::application::Application;
use crate::surface_content::SurfaceContent;
use crate::surface_settings::SurfaceSettings;
use crate::surface_view::SurfaceView;

/// The view of a surface that a window of the application shows, with the content
/// `build_content` returns: the content is given the frame scheduler of the view, for its tree
/// to ask for frames through, and the settings of the system the view opens under. A view that
/// is not opaque shows what lies under it wherever its content draws nothing.
pub(crate) fn hosted_view<Content: SurfaceContent + 'static>(
    application: &Application,
    frame: NSRect,
    is_opaque: bool,
    build_content: impl FnOnce(Box<dyn FrameScheduler>, SurfaceSettings) -> Content,
) -> (Retained<SurfaceView>, Rc<RefCell<Content>>) {
    let settings = application.surface_settings();
    let view = SurfaceView::new(
        application.main_thread(),
        application.renderer(),
        frame,
        settings,
        None,
        is_opaque,
    );
    let content = Rc::new(RefCell::new(build_content(view.frame_scheduler(), settings)));
    view.set_content(Rc::clone(&content) as Rc<RefCell<dyn SurfaceContent>>);
    (view, content)
}
