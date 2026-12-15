use morok::components::view::Mount;
use morok::components::{SearchField, TextArea, TextField};
use morok::core::ElementId;

use crate::page_layout::{column, page, readout, section};

/// `TextField`, `SearchField` and `TextArea`: empty with a placeholder, filled, invalid and
/// disabled, with what the first field holds read back under it.
pub(crate) fn mount(mount: &mut Mount<'_>) -> ElementId {
    let name = mount.runtime().signal(String::new());
    let host = mount.runtime().signal(String::from("quartz.local"));
    let port = mount.runtime().signal(String::from("80a"));
    let locked = mount.runtime().signal(String::from("morok"));
    let query = mount.runtime().signal(String::new());
    let notes = mount.runtime().signal(String::from(
        "Core Text shapes the text, the kit lays out the lines and draws the glyphs.",
    ));
    let typed = mount
        .runtime()
        .memo(move |runtime| format!("name: \"{}\"", runtime.get(name)));

    page(mount, "Text fields", |mount| {
        [
            section(mount, "TEXT FIELD", |mount| {
                column(mount, |mount| {
                    [
                        TextField::new(name).placeholder("Name").label("Name").mount(mount),
                        readout(mount, typed),
                        TextField::new(host).label("Host").mount(mount),
                        TextField::new(port).label("Port").invalid(true).mount(mount),
                        TextField::new(locked).label("User").disabled(true).mount(mount),
                    ]
                })
            }),
            section(mount, "SEARCH FIELD", |mount| {
                column(mount, |mount| {
                    [SearchField::new(query)
                        .placeholder("Search")
                        .label("Search")
                        .mount(mount)]
                })
            }),
            section(mount, "TEXT AREA", |mount| {
                column(mount, |mount| {
                    [TextArea::new(notes).placeholder("Notes").label("Notes").mount(mount)]
                })
            }),
        ]
    })
}
