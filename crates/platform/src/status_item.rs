mod status_item_target;
mod template_icon;

use std::fmt::{Debug, Formatter, Result};
use std::rc::Rc;

use morok_core::{IconId, NativeMenuItem, Rect};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadOnly, sel};
use objc2_app_kit::{NSCellImagePosition, NSStatusBar, NSStatusBarButton, NSStatusItem, NSVariableStatusItemLength};
use objc2_foundation::NSString;

use crate::application::Application;
use crate::display::Display;
use crate::native_menu::menu_of;
use crate::overlay::screen_space::ScreenSpace;
use crate::render::renderer::Renderer;
use status_item_target::StatusItemTarget;
use template_icon::template_icon;

/// An item of the application in the menu bar of the system: an icon, a title beside it, and a
/// handler or a menu for the click on it. It stays in the bar until the value is dropped.
pub struct StatusItem {
    native: Retained<NSStatusItem>,
    button: Retained<NSStatusBarButton>,
    target: Retained<StatusItemTarget>,
    renderer: Renderer,
}

impl StatusItem {
    /// Shows an item after the items of the bar shown before: `icon`, drawn by the system in
    /// the colour of the bar, then `title` as plain text. The icon is one the renderer of the
    /// application took.
    pub fn show(application: &Application, icon: IconId, title: &str) -> Self {
        let main_thread = application.main_thread();
        let native = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let button = native
            .button(main_thread)
            .expect("the status bar gives every item a button");
        let target = StatusItemTarget::new(main_thread);
        button.setImagePosition(NSCellImagePosition::ImageLeft);
        let receiver: &AnyObject = &target;
        // SAFETY: the target answers the action, and it outlives the button's use of it: the
        // value holds both and takes the item out of the bar before it lets the target go.
        unsafe {
            button.setTarget(Some(receiver));
            button.setAction(Some(sel!(statusItemClicked:)));
        }
        let item = Self {
            native,
            button,
            target,
            renderer: application.renderer().clone(),
        };
        item.set_icon(icon);
        item.set_title(title);
        item
    }

    /// Shows `icon` in place of the icon shown before.
    pub fn set_icon(&self, icon: IconId) {
        let image = template_icon(&self.renderer, icon, self.button.mtm());
        self.button.setImage(Some(&image));
    }

    /// Shows `title` beside the icon in place of the title shown before; an empty one leaves the
    /// icon alone.
    pub fn set_title(&self, title: &str) {
        self.button.setTitle(&NSString::from_str(title));
    }

    /// Names what runs once the user clicked the item while it has no menu, on a later turn of
    /// the run loop. It takes the place of a handler named before, and does not run once the
    /// value is dropped.
    pub fn on_click(&self, handler: impl Fn() + 'static) {
        self.target.set_click_handler(Rc::new(handler));
    }

    /// Gives the item a menu of the system with a line for every item, which a click shows in
    /// place of running the handler of [`on_click`](Self::on_click); none takes the menu away.
    pub fn set_menu(&self, items: Option<&[NativeMenuItem]>) {
        let receiver: &AnyObject = &self.target;
        let menu = items.map(|items| menu_of(items, receiver, sel!(statusItemCommandChosen:), self.button.mtm()));
        self.native.setMenu(menu.as_deref());
    }

    /// Names what runs once the user chose a line of the menu, with the `id` of its command, on
    /// a later turn of the run loop. It takes the place of a handler named before.
    pub fn on_menu_command(&self, handler: impl Fn(usize) + 'static) {
        self.target.set_menu_command_handler(Rc::new(handler));
    }

    /// Where the item lies in the menu bar, in points of the desktop: from the top left corner
    /// of the main display, `y` growing downwards. It spans the band of the menu bar from the
    /// top of the display to the top of its visible part, so a panel the item opens under it
    /// lies under the menu bar.
    pub fn frame(&self) -> Rect {
        let main_thread = self.button.mtm();
        let window = self
            .button
            .window()
            .expect("the button of an item in the bar lies in a window of the bar");
        let button_window = ScreenSpace::current(main_thread).of_desktop_rect(window.frame());
        // The system may keep that window above the top of the screen and off the active
        // desktop, as it did while an application in full screen was in front, so only its
        // place along the bar is the item's.
        let display = Display::all(main_thread)
            .into_iter()
            .find(|display| spans(display.frame, button_window.x))
            .expect("the item lies over a display");
        Rect {
            x: button_window.x,
            y: display.frame.y,
            width: button_window.width,
            height: display.visible.y - display.frame.y,
        }
    }
}

fn spans(frame: Rect, x: f32) -> bool {
    (frame.x..frame.x + frame.width).contains(&x)
}

impl Debug for StatusItem {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("StatusItem")
            .field("title", &self.button.title().to_string())
            .finish_non_exhaustive()
    }
}

impl Drop for StatusItem {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.native);
    }
}
