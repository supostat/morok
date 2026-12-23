use std::rc::Rc;
use std::time::Duration;

use morok_style::ColorScheme;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSApplication, NSWorkspace};
use objc2_foundation::{NSDate, NSRunLoop};

use crate::appearance::{Appearance, color_scheme_of};
use crate::application_delegate::ApplicationDelegate;
use crate::display::Display;
use crate::dock_presence::DockPresence;
use crate::main_queue;
use crate::main_sender::MainSender;
use crate::menu_bar;
use crate::render::renderer::Renderer;
use crate::renderer_error::RendererError;
use crate::screen_lock_watch::ScreenLockWatch;
use crate::surface_settings::SurfaceSettings;
use crate::timer::Timer;

/// The running application: the event loop of `AppKit` and the GPU resources its windows share.
/// It runs on after its last window closes, until it quits.
#[derive(Debug)]
pub struct Application {
    native: Retained<NSApplication>,
    /// `AppKit` holds its delegate weakly: the application keeps it alive.
    delegate: Retained<ApplicationDelegate>,
    screen_lock_watch: Retained<ScreenLockWatch>,
    main_thread: MainThreadMarker,
    renderer: Renderer,
}

impl Application {
    /// # Panics
    ///
    /// When called from a thread other than the main one: `AppKit` lives there.
    pub fn new() -> Result<Self, RendererError> {
        let main_thread = MainThreadMarker::new().expect("an application is created on the main thread");
        let native = NSApplication::sharedApplication(main_thread);
        native.setActivationPolicy(DockPresence::Shown.activation_policy());
        let delegate = ApplicationDelegate::new(main_thread);
        native.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let renderer = Renderer::new()?;
        Ok(Self {
            native,
            delegate,
            screen_lock_watch: ScreenLockWatch::start(main_thread),
            main_thread,
            renderer,
        })
    }

    /// Names what runs when the user clicks the icon of the application in the Dock while
    /// none of its windows is visible: the application opens its window again there. A
    /// minimised window comes back by itself. The handler runs while no window handles an
    /// event, and takes the place of a handler named before.
    pub fn on_reopen(&self, handler: impl Fn() + 'static) {
        self.delegate.set_reopen_handler(Rc::new(handler));
    }

    /// Whether the screen of the session the application runs in is locked: while the system
    /// shows its lock window, and while the user switched to another session.
    pub fn is_screen_locked(&self) -> bool {
        self.screen_lock_watch.is_locked()
    }

    /// Names what runs once the screen locks or unlocks, told whether it is locked now: on a
    /// later turn of the run loop, once for every change. It takes the place of a handler named
    /// before.
    pub fn on_screen_lock_changed(&self, handler: impl Fn(bool) + 'static) {
        self.screen_lock_watch.set_handler(Rc::new(handler));
    }

    /// Names the whole title of the line of the menu of the application that quits it, in place
    /// of "Quit" and the name of the process. The line keeps ⌘Q, and the bar shown now takes the
    /// title at once.
    pub fn set_quit_title(&self, title: &str) {
        menu_bar::set_quit_title(title, self.main_thread);
    }

    /// Shows the application in the Dock with a menu bar of its own, or in the menu bar of the
    /// system alone. Its windows stay open across the switch.
    pub fn set_dock_presence(&self, presence: DockPresence) {
        self.native.setActivationPolicy(presence.activation_policy());
    }

    /// Asks the system to bring the application to the front: its windows come over those of
    /// other applications. The system decides whether and when it does.
    pub fn activate(&self) {
        self.native.activate();
    }

    /// Every display of the Mac as it is now, the main one first: where the application places
    /// its panels.
    pub fn displays(&self) -> Vec<Display> {
        Display::all(self.main_thread)
    }

    /// The renderer every window of the application draws with.
    pub fn renderer(&self) -> &Renderer {
        &self.renderer
    }

    /// Shows the application in the given appearance, or lets it follow the system again.
    /// Every window is told when its color scheme changes with it.
    pub fn set_appearance(&self, appearance: Appearance) {
        self.native.setAppearance(appearance.system_appearance().as_deref());
    }

    /// The color scheme the application is shown in now.
    pub fn color_scheme(&self) -> ColorScheme {
        color_scheme_of(&self.native.effectiveAppearance())
    }

    /// Whether "Reduce motion" is on in the accessibility settings of the system now.
    pub fn reduces_motion(&self) -> bool {
        NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }

    /// What a surface the application opens now is to follow.
    pub fn surface_settings(&self) -> SurfaceSettings {
        SurfaceSettings {
            color_scheme: self.color_scheme(),
            reduces_motion: self.reduces_motion(),
        }
    }

    /// Runs the event loop until the application quits.
    pub fn run(&self) {
        self.native.run();
    }

    /// Runs the event loop for `duration` and returns: what falls due in the meantime, display
    /// link callbacks among it, is delivered.
    pub fn run_for(&self, duration: Duration) {
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(duration.as_secs_f64()));
    }

    /// Runs `work` on the main thread once the event the application is handling is over:
    /// where a handler does what it cannot do in place — open or close a window — because
    /// the application is in the middle of telling it of the event.
    pub fn run_soon(&self, work: impl FnOnce() + 'static) {
        main_queue::run_soon(Box::new(work), self.main_thread);
    }

    /// A sender other threads hand messages to `receive` through: it is called on the main
    /// thread with every message, on a later turn of the run loop.
    pub fn main_sender<Message: Send + 'static>(&self, receive: impl Fn(Message) + 'static) -> MainSender<Message> {
        MainSender::new(Box::new(receive), self.main_thread)
    }

    /// Runs `work` on the main thread once `delay` has passed, unless the timer returned is
    /// dropped before.
    pub fn after(&self, delay: Duration, work: impl FnOnce() + 'static) -> Timer {
        Timer::once(delay, work, self.main_thread)
    }

    /// Runs `work` on the main thread every `interval`, counted from the end of the run before,
    /// until the timer returned is dropped.
    pub fn every(&self, interval: Duration, work: impl FnMut() + 'static) -> Timer {
        Timer::repeating(interval, work, self.main_thread)
    }

    pub(crate) fn main_thread(&self) -> MainThreadMarker {
        self.main_thread
    }
}

impl Drop for Application {
    fn drop(&mut self) {
        self.screen_lock_watch.stop();
    }
}
