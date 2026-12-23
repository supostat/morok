use morok::components::Button;
use morok::components::view::Mount;
use morok::core::ElementId;

use crate::page_layout::{column, note, page, row, section};
use crate::page_work::PageWork;
use crate::presence::Presence;

/// The presence of the catalog on the Mac: a panel over the windows of every application, the
/// menu bar alone with a status item in place of the Dock, and a window that runs its content
/// under its title bar. What it opens stays when the page goes.
pub(crate) fn mount(mount: &mut Mount<'_>, work: &PageWork) -> ElementId {
    let (searching, leaving, returning, opening) = (work.clone(), work.clone(), work.clone(), work.clone());
    page(mount, "Presence", |mount| {
        [
            section(mount, "PANEL", |mount| {
                column(mount, |mount| {
                    [
                        note(
                            mount,
                            "A search field over the windows of every application, at the top of the display the \
                             pointer is on. It closes once it loses the keyboard.",
                        ),
                        Button::new("Open a panel")
                            .on_press(move |_| searching.change_presence(Presence::open_search_panel))
                            .mount(mount),
                    ]
                })
            }),
            section(mount, "MENU BAR", |mount| {
                column(mount, |mount| {
                    [
                        note(
                            mount,
                            "In the menu bar alone the catalog leaves the Dock, and its status item opens a panel \
                             under itself.",
                        ),
                        row(mount, |mount| {
                            [
                                Button::new("Menu bar only")
                                    .on_press(move |_| leaving.change_presence(Presence::leave_the_dock))
                                    .mount(mount),
                                Button::new("Back to the Dock")
                                    .on_press(move |_| {
                                        returning.change_presence(|presence, application, _| {
                                            presence.come_back_to_the_dock(application);
                                        });
                                    })
                                    .mount(mount),
                            ]
                        }),
                    ]
                })
            }),
            section(mount, "TITLE BAR", |mount| {
                column(mount, |mount| {
                    [
                        note(
                            mount,
                            "A window whose page runs up to its top, under a title bar laid over it.",
                        ),
                        Button::new("Window under its title")
                            .on_press(move |_| {
                                opening.change_presence(|presence, application, _| {
                                    presence.open_window_under_title(application);
                                });
                            })
                            .mount(mount),
                    ]
                })
            }),
        ]
    })
}
