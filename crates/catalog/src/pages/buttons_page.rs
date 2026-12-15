use morok::components::view::Mount;
use morok::components::{Button, IconButton, KitIcon};
use morok::core::ElementId;

use crate::page_layout::{page, readout, row, section};

/// `Button` and `IconButton`: plain, primary and disabled, and an icon button that stays on.
pub(crate) fn mount(mount: &mut Mount<'_>) -> ElementId {
    let presses = mount.runtime().signal(0_u32);
    let is_starred = mount.runtime().signal(true);
    let counted = mount
        .runtime()
        .memo(move |runtime| format!("pressed {} times", runtime.get(presses)));

    page(mount, "Buttons", |mount| {
        [
            section(mount, "BUTTON", |mount| {
                row(mount, |mount| {
                    [
                        Button::new("Reveal")
                            .on_press(move |runtime| runtime.update(presses, |presses| *presses += 1))
                            .mount(mount),
                        Button::new("Clean up 4.2 GB")
                            .primary()
                            .on_press(move |runtime| runtime.update(presses, |presses| *presses += 1))
                            .mount(mount),
                        Button::new("Unavailable").disabled(true).mount(mount),
                        Button::new("Empty Trash").primary().disabled(true).mount(mount),
                    ]
                })
            }),
            section(mount, "PRESSES", |mount| readout(mount, counted)),
            section(mount, "ICON BUTTON", |mount| {
                row(mount, |mount| {
                    [
                        IconButton::new(KitIcon::Star, "Favourite")
                            .toggled(is_starred)
                            .mount(mount),
                        IconButton::new(KitIcon::Trash, "Move to Trash")
                            .on_press(move |runtime| runtime.update(presses, |presses| *presses += 1))
                            .mount(mount),
                        IconButton::new(KitIcon::Gear, "Settings").disabled(true).mount(mount),
                    ]
                })
            }),
        ]
    })
}
