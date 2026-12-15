use morok::components::view::Mount;
use morok::components::{Checkbox, ProgressBar, RadioGroup, SegmentedControl, Slider, Spinner, Switch};
use morok::core::ElementId;

use crate::page_layout::{column, page, readout, row, section};

/// How a folder is sorted, for the radio group and the segmented control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrangement {
    Name,
    Size,
    Date,
}

/// The controls that set a value: check boxes, a radio group, switches, a slider and a
/// segmented control, on and off and disabled, and the indicators of progress.
pub(crate) fn mount(mount: &mut Mount<'_>) -> ElementId {
    let shows_hidden = mount.runtime().signal(true);
    let follows_links = mount.runtime().signal(false);
    let is_locked = mount.runtime().signal(true);
    let arrangement = mount.runtime().signal(Arrangement::Name);
    let syncs = mount.runtime().signal(true);
    let compresses = mount.runtime().signal(false);
    let volume = mount.runtime().signal(40.0_f64);
    let view = mount.runtime().signal(Arrangement::Size);
    let volume_said = mount
        .runtime()
        .memo(move |runtime| format!("volume: {}", runtime.get(volume)));

    page(mount, "Controls", |mount| {
        [
            section(mount, "CHECK BOX AND RADIO GROUP", |mount| {
                row(mount, |mount| {
                    [
                        column(mount, |mount| {
                            [
                                Checkbox::new(shows_hidden, "Show hidden files").mount(mount),
                                Checkbox::new(follows_links, "Follow symbolic links").mount(mount),
                                Checkbox::new(is_locked, "Locked by the system")
                                    .disabled(true)
                                    .mount(mount),
                            ]
                        }),
                        RadioGroup::new(arrangement)
                            .option(Arrangement::Name, "Name")
                            .option(Arrangement::Size, "Size")
                            .option(Arrangement::Date, "Date modified")
                            .label("Sort by")
                            .mount(mount),
                    ]
                })
            }),
            section(mount, "SWITCH", |mount| {
                column(mount, |mount| {
                    [
                        Switch::new(syncs, "Sync over iCloud").mount(mount),
                        Switch::new(compresses, "Compress backups").mount(mount),
                        Switch::new(syncs, "Managed by the profile").disabled(true).mount(mount),
                    ]
                })
            }),
            section(mount, "SLIDER", |mount| {
                column(mount, |mount| {
                    [
                        Slider::new(volume).range(0.0..=100.0, 5.0).label("Volume").mount(mount),
                        readout(mount, volume_said),
                        Slider::new(volume).label("Balance").disabled(true).mount(mount),
                    ]
                })
            }),
            section(mount, "SEGMENTED CONTROL", |mount| {
                column(mount, |mount| {
                    [
                        SegmentedControl::new(view)
                            .segment(Arrangement::Name, "List")
                            .segment(Arrangement::Size, "Treemap")
                            .segment(Arrangement::Date, "Timeline")
                            .label("View")
                            .mount(mount),
                        SegmentedControl::new(view)
                            .segment(Arrangement::Name, "List")
                            .segment(Arrangement::Size, "Treemap")
                            .label("Locked view")
                            .disabled(true)
                            .mount(mount),
                    ]
                })
            }),
            section(mount, "PROGRESS", |mount| {
                column(mount, |mount| {
                    [
                        ProgressBar::determinate(0.38).label("Copying").mount(mount),
                        ProgressBar::indeterminate().label("Scanning").mount(mount),
                        Spinner::new().label("Loading").mount(mount),
                    ]
                })
            }),
        ]
    })
}
