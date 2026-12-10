#![allow(dead_code)]

use std::cell::Cell;
use std::process::ExitCode;
use std::time::Duration;

use dispatch2::{DispatchQueue, DispatchTime, MainThreadBound};
use morok::core::{Point, Size};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibilityOrientation, NSApplication, NSApplicationWillTerminateNotification, NSEvent, NSEventMask,
    NSEventModifierFlags, NSEventType, NSFloatingWindowLevel, NSScreen, NSView, NSWindow, NSWindowCollectionBehavior,
};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGScrollEventUnit};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventSendOptions, NSArray, NSDate, NSDefaultRunLoopMode, NSError, NSNotification,
    NSNotificationCenter, NSNumber, NSPoint, NSRect, NSString,
};

/// How long the system has at most to bring the application to the front.
const COMING_TO_FRONT: Duration = Duration::from_secs(3);
/// The Apple Event the Dock sends when the user clicks the icon of a running application.
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const REOPEN_APPLICATION: u32 = u32::from_be_bytes(*b"rapp");
const AUTO_GENERATE_RETURN_ID: i16 = -1;
const ANY_TRANSACTION_ID: i32 = 0;
/// How long the Apple Event Manager waits for the event to be handled.
const EVENT_TIMEOUT_SECONDS: f64 = 5.0;

/// What a test that runs on the main thread expected and did not see. Such a test checks
/// everything it can in one run of the application and reports at the end.
#[derive(Debug, Default)]
pub(crate) struct Expectations {
    failures: Vec<String>,
}

impl Expectations {
    pub(crate) fn expect(&mut self, holds: bool, expectation: &str, observed: &str) {
        if !holds {
            self.failures.push(format!("{expectation}: {observed}"));
        }
    }

    pub(crate) fn report(self, test_name: &str) -> ExitCode {
        if self.failures.is_empty() {
            println!("{test_name}: every expectation holds");
            ExitCode::SUCCESS
        } else {
            eprintln!("{test_name} failed:\n{}", self.failures.join("\n"));
            ExitCode::FAILURE
        }
    }
}

/// A key of the keyboard: its virtual key code, what it types and the modifiers held with it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KeyStroke {
    pub(crate) key_code: u16,
    pub(crate) characters: &'static str,
    pub(crate) modifiers: NSEventModifierFlags,
}

impl KeyStroke {
    const fn plain(key_code: u16, characters: &'static str) -> Self {
        Self {
            key_code,
            characters,
            modifiers: NSEventModifierFlags::empty(),
        }
    }

    pub(crate) const RETURN: Self = Self::plain(0x24, "\r");
    pub(crate) const CONTROL_RETURN: Self = Self {
        modifiers: NSEventModifierFlags::Control,
        ..Self::RETURN
    };
    pub(crate) const SPACE: Self = Self::plain(0x31, " ");
    pub(crate) const TAB: Self = Self::plain(0x30, "\t");
    pub(crate) const ESCAPE: Self = Self::plain(0x35, "\u{1b}");
    pub(crate) const DOWN: Self = Self::plain(0x7D, "\u{f701}");
    pub(crate) const HOME: Self = Self::plain(0x73, "\u{f729}");
    pub(crate) const END: Self = Self::plain(0x77, "\u{f72b}");

    /// The key of a lowercase letter on the ANSI layout.
    pub(crate) fn letter(letter: char) -> Self {
        const LETTERS: [(char, u16, &str); 26] = [
            ('a', 0x00, "a"),
            ('b', 0x0B, "b"),
            ('c', 0x08, "c"),
            ('d', 0x02, "d"),
            ('e', 0x0E, "e"),
            ('f', 0x03, "f"),
            ('g', 0x05, "g"),
            ('h', 0x04, "h"),
            ('i', 0x22, "i"),
            ('j', 0x26, "j"),
            ('k', 0x28, "k"),
            ('l', 0x25, "l"),
            ('m', 0x2E, "m"),
            ('n', 0x2D, "n"),
            ('o', 0x1F, "o"),
            ('p', 0x23, "p"),
            ('q', 0x0C, "q"),
            ('r', 0x0F, "r"),
            ('s', 0x01, "s"),
            ('t', 0x11, "t"),
            ('u', 0x20, "u"),
            ('v', 0x09, "v"),
            ('w', 0x0D, "w"),
            ('x', 0x07, "x"),
            ('y', 0x10, "y"),
            ('z', 0x06, "z"),
        ];
        let (_, key_code, characters) = LETTERS
            .into_iter()
            .find(|(typed, _, _)| *typed == letter)
            .unwrap_or_else(|| panic!("`{letter}` is a lowercase letter"));
        Self::plain(key_code, characters)
    }
}

/// Makes the events `AppKit` would send for a mouse, a wheel and a keyboard and gives them to a
/// window, which finds the view under the point or its first responder as it does for the
/// events of the system.
pub(crate) struct EventSource {
    window: Retained<NSWindow>,
    content_size: Size,
}

impl EventSource {
    /// The source of the events of `window`, whose surface takes `content_size` CSS pixels.
    pub(crate) fn for_window(window: Retained<NSWindow>, content_size: Size) -> Self {
        Self { window, content_size }
    }

    /// The view that shows the surface of the window.
    pub(crate) fn surface_view(&self) -> Retained<NSView> {
        self.window.contentView().expect("the window shows its surface")
    }

    /// A point of the surface in the coordinates of the window.
    fn in_window(&self, at: Point) -> NSPoint {
        NSPoint::new(f64::from(at.x), f64::from(self.content_size.height - at.y))
    }

    /// Where a point of the surface lies on the desktop.
    pub(crate) fn on_screen(&self, at: Point) -> NSPoint {
        self.window.convertPointToScreen(self.in_window(at))
    }

    /// The number the window server knows the window by.
    pub(crate) fn window_number(&self) -> isize {
        self.window.windowNumber()
    }

    /// The point of this surface that lies on the screen where `at` of the surface of `other`
    /// lies; it may lie outside the window.
    pub(crate) fn same_place_as(&self, other: &Self, at: Point) -> Point {
        let in_window = self.window.convertPointFromScreen(other.on_screen(at));
        Point {
            x: in_window.x as f32,
            y: self.content_size.height - in_window.y as f32,
        }
    }

    fn mouse_event(&self, kind: NSEventType, at: Point) -> Retained<NSEvent> {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            self.in_window(at),
            NSEventModifierFlags::empty(),
            0.0,
            self.window.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
        .expect("the mouse event is made")
    }

    /// The pointer moves to a point of the surface with no button down. The tracking area of
    /// the view hands it the moves of the cursor of the system, so the move goes to the view as
    /// the tracking area hands it on.
    pub(crate) fn move_to(&self, at: Point) {
        self.surface_view()
            .mouseMoved(&self.mouse_event(NSEventType::MouseMoved, at));
    }

    /// The primary button goes down and up at a point of the surface.
    pub(crate) fn click(&self, at: Point) {
        self.button_down(at);
        self.button_up(at);
    }

    /// The primary button goes down at a point of the surface.
    pub(crate) fn button_down(&self, at: Point) {
        self.window.sendEvent(&self.mouse_event(NSEventType::LeftMouseDown, at));
    }

    /// The pointer moves with the primary button down to a point the surface measures, which
    /// may lie outside the window: `AppKit` sends such moves to the window the press began in.
    pub(crate) fn drag_to(&self, at: Point) {
        self.window
            .sendEvent(&self.mouse_event(NSEventType::LeftMouseDragged, at));
    }

    /// The primary button comes up at a point the surface measures.
    pub(crate) fn button_up(&self, at: Point) {
        self.window.sendEvent(&self.mouse_event(NSEventType::LeftMouseUp, at));
    }

    /// The secondary button goes down and up at a point of the surface.
    pub(crate) fn secondary_click(&self, at: Point) {
        self.window
            .sendEvent(&self.mouse_event(NSEventType::RightMouseDown, at));
        self.window.sendEvent(&self.mouse_event(NSEventType::RightMouseUp, at));
    }

    /// A key goes down and up.
    pub(crate) fn press(&self, stroke: KeyStroke) {
        let characters = NSString::from_str(stroke.characters);
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,
                NSPoint::ZERO,
                stroke.modifiers,
                0.0,
                self.window.windowNumber(),
                None,
                &characters,
                &characters,
                false,
                stroke.key_code,
            )
            .expect("the key event is made");
            self.window.sendEvent(&event);
        }
    }

    /// Types the lowercase letters a key at a time.
    pub(crate) fn type_letters(&self, letters: &str) {
        for letter in letters.chars() {
            self.press(KeyStroke::letter(letter));
        }
    }

    /// The wheel of the mouse turns over a point of the surface: the content under it moves up
    /// by `pixels`, as a wheel that scrolls by pixels moves it. The event goes to the view of
    /// the surface as the window hands it on. An event Core Graphics makes belongs to no
    /// window, and `AppKit` reads its location as a point of the window it is given to: the
    /// location is set to the point of the window, flipped as the screen is.
    pub(crate) fn scroll_down(&self, main_thread: MainThreadMarker, at: Point, pixels: i32) {
        let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, -pixels, 0, 0)
            .expect("the wheel event is made");
        let in_window = self.in_window(at);
        let primary_screen_height = NSScreen::screens(main_thread)
            .firstObject()
            .expect("a Mac has a screen")
            .frame()
            .size
            .height;
        CGEvent::set_location(
            Some(&event),
            CGPoint::new(in_window.x, primary_screen_height - in_window.y),
        );
        let event = NSEvent::eventWithCGEvent(&event).expect("a wheel event of Core Graphics is an event of AppKit");
        self.surface_view().scrollWheel(&event);
    }
}

/// Brings the application to the front, as a launch by the user does, and returns whether it
/// came there: its windows then take the keyboard and the menu bar shows the menus of the one
/// that has it. The event loop of a test hands the application no events of the system, so
/// the events that tell it of its activation are handed to it here; the events of the mouse
/// and the keyboard stay in the queue.
pub(crate) fn bring_to_front(main_thread: MainThreadMarker) -> bool {
    let application = NSApplication::sharedApplication(main_thread);
    #[expect(
        deprecated,
        reason = "a process started behind the active application comes to the front only when it insists"
    )]
    application.activateIgnoringOtherApps(true);
    let deadline = NSDate::dateWithTimeIntervalSinceNow(COMING_TO_FRONT.as_secs_f64());
    // SAFETY: the name is a constant of Foundation.
    let mode = unsafe { NSDefaultRunLoopMode };
    while !application.isActive()
        && let Some(event) = application.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::AppKitDefined,
            Some(&deadline),
            mode,
            true,
        )
    {
        application.sendEvent(&event);
    }
    application.isActive()
}

/// Raises a window over the windows of every application, on every space and beside a window in
/// full screen, and leaves the front to the application the user works in. An `EventSource`
/// hands its events to the window itself, so a scenario that needs no menu bar, key window, blur
/// or typing only needs its window to stay on screen whatever the user does meanwhile.
pub(crate) fn raise_without_activating(window: &NSWindow) {
    window.setLevel(NSFloatingWindowLevel);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.orderFrontRegardless();
}

/// The windows of the application that are on screen.
pub(crate) fn visible_windows(main_thread: MainThreadMarker) -> Vec<Retained<NSWindow>> {
    NSApplication::sharedApplication(main_thread)
        .windows()
        .to_vec()
        .into_iter()
        .filter(|window| window.isVisible())
        .collect()
}

/// The window on screen that carries the title.
pub(crate) fn window_titled(main_thread: MainThreadMarker, title: &str) -> Option<Retained<NSWindow>> {
    visible_windows(main_thread)
        .into_iter()
        .find(|window| window.title().to_string() == title)
}

define_class!(
    /// Ends the test with a failure when the application is about to quit: `terminate` would
    /// end the process with success, and a gate would read that as a pass.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    pub(crate) struct TerminationWatch;

    impl TerminationWatch {
        #[unsafe(method(applicationWillTerminate:))]
        fn application_will_terminate(&self, _notification: &NSNotification) {
            eprintln!("the window test failed:\nthe application quits after its last window closed");
            std::process::exit(1);
        }
    }
);

impl TerminationWatch {
    pub(crate) fn start(main_thread: MainThreadMarker) -> Retained<Self> {
        let watch = Self::alloc(main_thread).set_ivars(());
        // SAFETY: the superclass is initialized without arguments.
        let watch: Retained<Self> = unsafe { msg_send![super(watch), init] };
        let observer: &AnyObject = &watch;
        // SAFETY: the watch implements the selector, which takes the notification, and lives
        // until the process ends. The name is a constant of `AppKit`.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                observer,
                sel!(applicationWillTerminate:),
                Some(NSApplicationWillTerminateNotification),
                None,
            );
        }
        watch
    }
}

/// Runs `step` on the main thread `delay` from now, inside the event loop of `run`, where
/// `AppKit` decides about the last window.
pub(crate) fn later(delay: Duration, step: impl FnOnce() + 'static, main_thread: MainThreadMarker) {
    let step = MainThreadBound::new(Cell::new(Some(Box::new(step) as Box<dyn FnOnce()>)), main_thread);
    let when = DispatchTime::try_from(delay).expect("the delay is short enough for a dispatch time");
    DispatchQueue::main()
        .after(when, move || {
            let main_thread = MainThreadMarker::new().expect("the main queue runs on the main thread");
            if let Some(step) = step.get(main_thread).take() {
                step();
            }
        })
        .expect("the main queue takes work for later");
}

/// Ends the event loop of `run`. `stop` takes effect once the loop has handled an event, so an
/// event is posted after it.
pub(crate) fn stop_the_event_loop(main_thread: MainThreadMarker) {
    let application = NSApplication::sharedApplication(main_thread);
    application.stop(None);
    let wake = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::ZERO,
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        0,
        0,
        0,
    )
    .expect("the event is made");
    application.postEvent_atStart(&wake, true);
}

/// Sends the process the Apple Event the Dock sends when the user clicks the icon of a running
/// application. The Apple Event Manager hands it straight to the handler `AppKit` installed for
/// it when `run` finished the launch.
pub(crate) fn send_reopen_event() -> Result<(), Retained<NSError>> {
    let own_process = NSAppleEventDescriptor::currentProcessDescriptor();
    // SAFETY: the class method takes two four-character codes, the target, a return id and a
    // transaction id, and returns a new event.
    let event: Retained<NSAppleEventDescriptor> = unsafe {
        msg_send![
            NSAppleEventDescriptor::class(),
            appleEventWithEventClass: CORE_EVENT_CLASS,
            eventID: REOPEN_APPLICATION,
            targetDescriptor: &*own_process,
            returnID: AUTO_GENERATE_RETURN_ID,
            transactionID: ANY_TRANSACTION_ID
        ]
    };
    event
        .sendEventWithOptions_timeout_error(NSAppleEventSendOptions::NoReply, EVENT_TIMEOUT_SECONDS)
        .map(drop)
}

/// An accessibility element of the system, asked as an assistive technology asks it.
pub(crate) struct AccessibleElement(Retained<AnyObject>);

impl AccessibleElement {
    /// The element of a view.
    pub(crate) fn of_view(view: Retained<NSView>) -> Self {
        Self(Retained::into_super(Retained::into_super(Retained::into_super(view))))
    }

    pub(crate) fn role(&self) -> Option<String> {
        // SAFETY: an accessibility element answers `accessibilityRole` with a string or nil.
        text_of(unsafe { msg_send![&*self.0, accessibilityRole] })
    }

    pub(crate) fn title(&self) -> Option<String> {
        // SAFETY: an accessibility element answers `accessibilityTitle` with a string or nil.
        text_of(unsafe { msg_send![&*self.0, accessibilityTitle] })
    }

    /// The value of the element: its text, or its number written out.
    pub(crate) fn value(&self) -> Option<String> {
        // SAFETY: an accessibility element answers `accessibilityValue` with an object or nil.
        let value: Option<Retained<AnyObject>> = unsafe { msg_send![&*self.0, accessibilityValue] };
        let value = value?;
        match value.downcast::<NSString>() {
            Ok(text) => Some(text.to_string()),
            Err(value) => value
                .downcast::<NSNumber>()
                .ok()
                .map(|number| number.stringValue().to_string()),
        }
    }

    /// Where the element lies on the desktop, in the coordinates of the screen.
    pub(crate) fn frame(&self) -> NSRect {
        // SAFETY: an accessibility element answers `accessibilityFrame` with a rectangle.
        unsafe { msg_send![&*self.0, accessibilityFrame] }
    }

    /// Which way the element runs, for an element of a role that has a direction, such as a
    /// splitter.
    pub(crate) fn orientation(&self) -> NSAccessibilityOrientation {
        // SAFETY: an accessibility element answers `accessibilityOrientation` with a value of
        // the enumeration, `Unknown` for an element that runs no way.
        unsafe { msg_send![&*self.0, accessibilityOrientation] }
    }

    pub(crate) fn children(&self) -> Vec<Self> {
        // SAFETY: an accessibility element answers `accessibilityChildren` with an array or nil.
        let children: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![&*self.0, accessibilityChildren] };
        children.map_or_else(Vec::new, |children| children.to_vec().into_iter().map(Self).collect())
    }

    /// The element and every element under it, the element first.
    pub(crate) fn descendants(self) -> Vec<Self> {
        let mut found = Vec::new();
        let mut unvisited = vec![self];
        while let Some(element) = unvisited.pop() {
            unvisited.extend(element.children());
            found.push(element);
        }
        found
    }
}

/// The text an attribute holds; none for an attribute that is not set or holds no text.
fn text_of(attribute: Option<Retained<AnyObject>>) -> Option<String> {
    attribute
        .and_then(|value| value.downcast::<NSString>().ok())
        .map(|text| text.to_string())
}
