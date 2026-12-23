use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use morok_components::styles::STYLE_SHEET as KIT_STYLE_SHEET;
use morok_components::view::{Mount, Surfaces};
use morok_core::{ElementId, FrameScheduler, IconId, ImageId, ImageStatus, VideoId};
use morok_platform::{
    Appearance, AtlasStatistics, BgraPixels, CanvasPainter, Display, DockPresence, MainSender, PanelOptions,
    PasteboardClipboard, Picture, RendererError, StatusItem, SurfaceSettings, Timer, VideoSource, WindowOptions,
};
use morok_reactive::Runtime;
use morok_style::Theme;

use crate::application_error::ApplicationError;
use crate::application_state::ApplicationState;
use crate::hosted_surface::HostedSurface;
use crate::panel::Panel;
use crate::shared_canvas_painter::SharedCanvasPainter;
use crate::styles::Styles;
use crate::video_sources::VideoSources;
use crate::video_stream::VideoStream;
use crate::window::Window;

/// A running application: the event loop of the system, the GPU resources its windows share
/// and the signal graph its components live in. Every window is a surface with a tree of its
/// own; one signal may be shown in several of them.
///
/// A clone is another handle to the same application: a handler keeps one to open and close
/// windows through [`defer`](Self::defer).
#[derive(Clone, Debug)]
pub struct Application {
    platform: Rc<morok_platform::Application>,
    state: Rc<RefCell<ApplicationState>>,
    canvas_painter: SharedCanvasPainter,
    video_sources: Rc<RefCell<VideoSources>>,
}

impl Application {
    /// An application whose trees are styled by `styles`. Its style sheet holds every class of
    /// the kit under the ID the components look it up by, as one compiled from the stylesheets
    /// of the kit first does; any other is refused before anything is created.
    ///
    /// # Panics
    ///
    /// When called from a thread other than the main one.
    pub fn new(styles: Styles) -> Result<Self, ApplicationError> {
        if let Some(class) = styles.style_sheet.first_class_out_of_place(&KIT_STYLE_SHEET) {
            let name = KIT_STYLE_SHEET.class_style(class).name.to_string();
            return Err(ApplicationError::KitClassOutOfPlace(name));
        }
        let platform = morok_platform::Application::new()?;
        let mut state = ApplicationState::new(styles, platform.renderer().clone());
        state.surfaces.register_kit_icons(|svg| {
            platform
                .renderer()
                .add_icon(svg)
                .expect("the icons of the kit are SVG the renderer reads")
        });
        Ok(Self {
            platform: Rc::new(platform),
            state: Rc::new(RefCell::new(state)),
            canvas_painter: SharedCanvasPainter::default(),
            video_sources: Rc::new(RefCell::new(VideoSources::new())),
        })
    }

    /// Opens a window on a new surface and mounts `root` on it: the component is called once
    /// and the element it builds becomes the child of the root of the tree. The texts of the
    /// surface copy to and paste from the clipboard of the system. The window shares the GPU
    /// resources of the application with the windows opened before it, and closes when the
    /// value returned is dropped. Its canvases are drawn by the painter of the application.
    ///
    /// # Panics
    ///
    /// When called while the application tells a handler of an event: a handler opens a
    /// window through [`defer`](Self::defer).
    pub fn open_window(&self, options: &WindowOptions, root: impl FnOnce(&mut Mount<'_>) -> ElementId) -> Window {
        let platform = morok_platform::Window::open(&self.platform, options, |frame_scheduler, settings| {
            self.host_surface(frame_scheduler, settings, root)
        });
        platform.set_canvas_painter(Box::new(self.canvas_painter.clone()));
        let surface = platform.update(|content| content.surface);
        Window {
            platform,
            surface,
            application: Rc::clone(&self.platform),
            canvas_painter: self.canvas_painter.clone(),
        }
    }

    /// Opens a panel on a new surface at a point of the desktop and mounts `root` on it, as
    /// [`open_window`](Self::open_window) does for a window: a window without a frame over the
    /// windows of every application, which shows only what its surface draws. It takes the
    /// keyboard and leaves the application as active or inactive as it was, and closes when the
    /// value returned is dropped. [`displays`](Self::displays) tells where the application may
    /// place it.
    ///
    /// # Panics
    ///
    /// When called while the application tells a handler of an event: a handler opens a
    /// panel through [`defer`](Self::defer).
    pub fn open_panel(&self, options: &PanelOptions, root: impl FnOnce(&mut Mount<'_>) -> ElementId) -> Panel {
        let platform = morok_platform::Panel::open(&self.platform, options, |frame_scheduler, settings| {
            self.host_surface(frame_scheduler, settings, root)
        });
        platform.set_canvas_painter(Box::new(self.canvas_painter.clone()));
        let surface = platform.update(|content| content.surface);
        Panel { platform, surface }
    }

    /// Every display of the Mac as it is now, the main one first, in points of the desktop:
    /// from the top left corner of the main display, `y` growing downwards.
    pub fn displays(&self) -> Vec<Display> {
        self.platform.displays()
    }

    /// A new surface with `root` mounted on it, for a window of the system to show: it follows
    /// the settings of the system it opens under, asks for its frames through
    /// `frame_scheduler`, and copies to and pastes from the clipboard of the system.
    fn host_surface(
        &self,
        frame_scheduler: Box<dyn FrameScheduler>,
        settings: SurfaceSettings,
        root: impl FnOnce(&mut Mount<'_>) -> ElementId,
    ) -> HostedSurface {
        let state = &mut *self.state.borrow_mut();
        let theme = state.styles.theme(settings.color_scheme).clone();
        let surface = state
            .surfaces
            .open(&mut state.runtime, state.styles.style_sheet.clone(), theme);
        let tree = state.surfaces.surface_mut(surface).tree_mut();
        tree.set_reduced_motion(settings.reduces_motion);
        tree.set_frame_scheduler(frame_scheduler);
        tree.set_clipboard(Box::new(PasteboardClipboard::general()));
        let tree_root = tree.root();
        state.surfaces.mount(&mut state.runtime, surface, tree_root, root);
        HostedSurface::new(
            Rc::clone(&self.state),
            Rc::clone(&self.video_sources),
            surface,
            Duration::ZERO,
        )
    }

    /// Names who draws the canvases of every window of the application, the windows open now
    /// among them: the painter is handed the content box of each canvas in paint order, with
    /// the values of the tokens of its surface.
    pub fn set_canvas_painter(&self, painter: impl CanvasPainter + 'static) {
        self.canvas_painter.replace(Box::new(painter));
    }

    /// Restyles every surface of the application with other values of its tokens: `light` and
    /// `dark` are the values a tokens file the application switches to gives the tokens its
    /// style sheet was compiled against. Windows opened from now on, and a change of the color
    /// scheme, take them too.
    ///
    /// # Panics
    ///
    /// When called while the application tells a handler of an event: a handler switches the
    /// values through [`defer`](Self::defer).
    pub fn set_themes(&self, light: Theme, dark: Theme) {
        let state = &mut *self.state.borrow_mut();
        state.styles.light = light;
        state.styles.dark = dark;
        let theme = state.styles.theme(self.platform.color_scheme()).clone();
        state.surfaces.set_theme(&theme);
    }

    /// Reads or writes the signals of the application from outside its components. What a
    /// write changes on the surfaces shows in their next frame.
    pub fn update<Outcome>(&self, change: impl FnOnce(&mut Runtime<Surfaces>) -> Outcome) -> Outcome {
        self.state.borrow_mut().change_signals(change)
    }

    /// A sender the threads of the application hand their results to the main thread through.
    /// `receive` is called there with every message, on a later turn of the run loop, and
    /// writes it into the signals as [`update`](Self::update) does: what it changes shows in
    /// the next frame. The messages of one thread arrive in the order it sent them. The sender
    /// does not keep the application: a message that arrives after the application is gone is
    /// dropped, and `receive` is not called.
    pub fn main_sender<Message: Send + 'static>(
        &self,
        receive: impl Fn(&mut Runtime<Surfaces>, Message) + 'static,
    ) -> MainSender<Message> {
        let state = Rc::downgrade(&self.state);
        self.platform.main_sender(move |message| {
            if let Some(state) = state.upgrade() {
                state.borrow_mut().change_signals(|runtime| receive(runtime, message));
            }
        })
    }

    /// Runs `work` on the main thread once `delay` has passed, while no event is handled. The
    /// work runs only while the [`Timer`] returned lives: dropping it cancels the work.
    pub fn after(&self, delay: Duration, work: impl FnOnce() + 'static) -> Timer {
        self.platform.after(delay, work)
    }

    /// Runs `work` on the main thread every `interval`, while no event is handled, until the
    /// [`Timer`] returned is dropped. Each interval is counted from the end of the run before,
    /// so the time the work takes delays the runs after it.
    pub fn every(&self, interval: Duration, work: impl FnMut() + 'static) -> Timer {
        self.platform.every(interval, work)
    }

    /// Runs `work` once the event the application is handling is over. A handler of a
    /// component is called in the middle of an event, where no window can be opened or
    /// dropped; it hands what opens or drops one to this instead.
    pub fn defer(&self, work: impl FnOnce() + 'static) {
        self.platform.run_soon(work);
    }

    /// Names what runs when the user clicks the icon of the application in the Dock while
    /// none of its windows is visible. The application runs on after its last window closes,
    /// so this is where it opens its window again: the handler runs while no window handles
    /// an event, and may open one in place. A minimised window comes back by itself. The
    /// handler takes the place of a handler named before.
    pub fn on_reopen(&self, handler: impl Fn() + 'static) {
        self.platform.on_reopen(handler);
    }

    /// Whether the screen of the session the application runs in is locked: while the system
    /// shows its lock window, and while the user switched to another session. Sleep and a dark
    /// display count only when the system locks the screen with them. A process outside a
    /// session of the window server, such as one started over ssh, reads as locked from the
    /// start.
    pub fn is_screen_locked(&self) -> bool {
        self.platform.is_screen_locked()
    }

    /// Names what runs once the screen locks or unlocks, told whether it is locked now: on a
    /// later turn of the run loop, once for every change. It takes the place of a handler named
    /// before.
    pub fn on_screen_lock_changed(&self, handler: impl Fn(bool) + 'static) {
        self.platform.on_screen_lock_changed(handler);
    }

    /// Shows the application in the Dock with a menu bar of its own, or in the menu bar of the
    /// system alone, as an application that lives in its status item does. Its windows stay
    /// open across the switch; one it opens in the menu bar alone stays behind the windows of
    /// other applications until [`activate`](Self::activate) brings it to the front.
    pub fn set_dock_presence(&self, presence: DockPresence) {
        self.platform.set_dock_presence(presence);
    }

    /// Asks the system to bring the application to the front, over the windows of other
    /// applications, as after it showed its main window from the menu bar. The system decides
    /// whether and when it does.
    pub fn activate(&self) {
        self.platform.activate();
    }

    /// Names the line of the menu of the application that quits it. The title is whole, in the
    /// language and the order of words of the application; until it is named the line reads
    /// "Quit" and the name of the process. The line keeps ⌘Q. The menu bar shown now takes the
    /// title at once, and every bar after it; a second call takes the place of the first.
    pub fn set_quit_title(&self, title: &str) {
        self.platform.set_quit_title(title);
    }

    /// Shows an item of the application in the menu bar of the system: `icon`, an icon the
    /// application took with [`add_icon`](Self::add_icon), drawn by the system in the colour of
    /// the bar, and `title` beside it. The item stays in the bar until the value returned is
    /// dropped; [`StatusItem::frame`] tells where a panel opened under it goes.
    pub fn show_status_item(&self, icon: IconId, title: &str) -> StatusItem {
        StatusItem::show(&self.platform, icon, title)
    }

    /// Takes an icon of the application as SVG, for [`Mount::icon`] to show in any window.
    /// `currentColor` in it is the `color` of the element that shows it, so an icon drawn in
    /// `currentColor` alone follows the theme like a text, and an icon with colors of its own
    /// keeps them. The icon stays while the application runs.
    pub fn add_icon(&self, svg: &str) -> Result<IconId, RendererError> {
        self.platform.renderer().add_icon(svg)
    }

    /// Takes an encoded picture — PNG, JPEG, HEIC or any format the system reads — and decodes
    /// it off the main thread. An [`Image`](morok_components::Image) shows it by its id: at the
    /// size of its box while it decodes, then at its natural size unless its style sizes it.
    /// The application reads the files itself, and holds the picture while the [`Picture`]
    /// returned, or a clone of it, lives.
    pub fn add_image(&self, encoded: Vec<u8>) -> Picture {
        self.platform.renderer().add_image(encoded)
    }

    /// Takes a picture the application decoded or drew itself, ready at once: its natural size
    /// is its pixels taken as CSS pixels. The application holds the picture while the
    /// [`Picture`] returned, or a clone of it, lives.
    pub fn add_pixels(&self, pixels: BgraPixels) -> Picture {
        self.platform.renderer().add_pixels(pixels)
    }

    /// Shows the frames of `source` in the windows of the application while the
    /// [`VideoStream`] returned lives: a [`Video`](morok_components::Video) shows them by its id.
    /// The windows ask the source for its first frame in their next frame, whether it runs or
    /// not, and for a frame at the time of every frame of the screen while it runs. The source
    /// stays on the main thread: a player of `AVFoundation` is one.
    pub fn add_video_source(&self, source: impl VideoSource + 'static) -> VideoStream {
        let video = self.platform.renderer().add_video();
        self.video_sources.borrow_mut().add(video, Box::new(source));
        self.request_frames_soon();
        VideoStream::new(video, Rc::clone(&self.video_sources), self.clone())
    }

    /// How far the decoder has come with a picture the application added, or whether the
    /// application let it go.
    ///
    /// # Panics
    ///
    /// When the id names no picture the application added.
    pub fn image_status(&self, image: ImageId) -> ImageStatus {
        self.platform.renderer().image_status(image)
    }

    /// The state of the glyph atlases the windows of the application share.
    pub fn atlas_statistics(&self) -> AtlasStatistics {
        self.platform.renderer().atlas_statistics()
    }

    /// Shows the application in the given appearance, or lets it follow the system again.
    pub fn set_appearance(&self, appearance: Appearance) {
        self.platform.set_appearance(appearance);
    }

    /// Asks every surface for a frame once the event the application is handling is over.
    pub(crate) fn request_frames_soon(&self) {
        let state = Rc::clone(&self.state);
        self.defer(move || state.borrow_mut().surfaces.request_frames());
    }

    /// Lets the renderer release the frames of `video`.
    pub(crate) fn release_video(&self, video: VideoId) {
        self.platform.renderer().release_video(video);
    }

    /// Runs the event loop until the application quits.
    pub fn run(&self) {
        self.platform.run();
    }

    /// Runs the event loop for `duration` and returns.
    pub fn run_for(&self, duration: Duration) {
        self.platform.run_for(duration);
    }
}
