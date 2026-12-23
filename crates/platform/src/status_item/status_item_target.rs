use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::NSMenuItem;

use crate::main_queue;

type ClickHandler = Rc<dyn Fn()>;
type MenuCommandHandler = Rc<dyn Fn(usize)>;

pub(crate) struct StatusItemTargetState {
    click_handler: RefCell<Option<ClickHandler>>,
    menu_command_handler: RefCell<Option<MenuCommandHandler>>,
}

define_class!(
    /// What the button of a status item and the lines of its menu send their actions to: it
    /// runs the handlers of the application on a later turn of the run loop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = StatusItemTargetState]
    pub(crate) struct StatusItemTarget;

    impl StatusItemTarget {
        #[unsafe(method(statusItemClicked:))]
        fn status_item_clicked(&self, _sender: Option<&AnyObject>) {
            self.later(|target| {
                let handler = target.ivars().click_handler.borrow().clone();
                if let Some(handler) = handler {
                    handler();
                }
            });
        }

        #[unsafe(method(statusItemCommandChosen:))]
        fn status_item_command_chosen(&self, line: &NSMenuItem) {
            let Ok(id) = usize::try_from(line.tag()) else {
                return;
            };
            self.later(move |target| {
                let handler = target.ivars().menu_command_handler.borrow().clone();
                if let Some(handler) = handler {
                    handler(id);
                }
            });
        }
    }
);

impl StatusItemTarget {
    pub(crate) fn new(main_thread: MainThreadMarker) -> Retained<Self> {
        let target = Self::alloc(main_thread).set_ivars(StatusItemTargetState {
            click_handler: RefCell::new(None),
            menu_command_handler: RefCell::new(None),
        });
        // SAFETY: the superclass initializes an object with no arguments.
        unsafe { msg_send![super(target), init] }
    }

    pub(crate) fn set_click_handler(&self, handler: ClickHandler) {
        *self.ivars().click_handler.borrow_mut() = Some(handler);
    }

    pub(crate) fn set_menu_command_handler(&self, handler: MenuCommandHandler) {
        *self.ivars().menu_command_handler.borrow_mut() = Some(handler);
    }

    /// Runs `tell` on a later turn of the run loop, unless the status item went before it.
    fn later(&self, tell: impl FnOnce(&Self) + 'static) {
        let target = Weak::from_retained(&self.retain());
        main_queue::run_soon(
            Box::new(move || {
                if let Some(target) = target.load() {
                    tell(&target);
                }
            }),
            self.mtm(),
        );
    }
}
