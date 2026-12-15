use morok::components::view::Mount;
use morok::components::{Combobox, Select};
use morok::core::ElementId;

use crate::page_layout::{column, page, readout, section};

/// A volume the select picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Volume {
    Macintosh,
    Archive,
    TimeMachine,
}

/// `Select` and `Combobox`: a select of volumes, one disabled, and a combobox of hosts that
/// narrows its options to what is typed, one marked invalid.
pub(crate) fn mount(mount: &mut Mount<'_>) -> ElementId {
    let volume = mount.runtime().signal(Volume::Macintosh);
    let locked_volume = mount.runtime().signal(Volume::Archive);
    let host = mount.runtime().signal(String::new());
    let unknown_host = mount.runtime().signal(String::from("quartz.lan"));
    let picked = mount
        .runtime()
        .memo(move |runtime| format!("volume: {:?}, host: \"{}\"", runtime.get(volume), runtime.get(host)));

    page(mount, "Select and combobox", |mount| {
        [
            section(mount, "SELECT", |mount| {
                column(mount, |mount| {
                    [
                        Select::new(volume)
                            .option(Volume::Macintosh, "Macintosh HD")
                            .option(Volume::Archive, "Archive")
                            .option(Volume::TimeMachine, "Time Machine")
                            .label("Volume")
                            .mount(mount),
                        Select::new(locked_volume)
                            .option(Volume::Macintosh, "Macintosh HD")
                            .option(Volume::Archive, "Archive")
                            .label("Locked volume")
                            .disabled(true)
                            .mount(mount),
                    ]
                })
            }),
            section(mount, "COMBOBOX", |mount| {
                column(mount, |mount| {
                    [
                        Combobox::new(host)
                            .option("quartz.local")
                            .option("quartz-backup.local")
                            .option("domovoi.local")
                            .option("mneme.local")
                            .placeholder("Host")
                            .label("Host")
                            .mount(mount),
                        Combobox::new(unknown_host)
                            .option("quartz.local")
                            .placeholder("Host")
                            .label("Host that is not known")
                            .invalid(true)
                            .mount(mount),
                    ]
                })
            }),
            section(mount, "PICKED", |mount| readout(mount, picked)),
        ]
    })
}
