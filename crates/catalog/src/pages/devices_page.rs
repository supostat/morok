use morok::Runtime;
use morok::components::view::Mount;
use morok::components::{Dialog, KitIcon, MenuCommand, MenuItem, RowList, RowMenu};
use morok::core::ElementId;
use morok::reactive::{Memo, Signal};

use crate::page_layout::{filled_page, filled_section, note, section};
use crate::page_work::PageWork;
use crate::styles::CLASSES;
use crate::visibility_change::VisibilityChange;

/// The height the rows are laid out at: the value of `--size-row` in every token set of the
/// catalog.
const ROW_HEIGHT: f32 = 44.0;
const STOPPED: &str = "Stopped just now";

/// What a device of the account is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeviceState {
    /// The device the catalog runs on.
    Current,
    Working,
    /// Signed in, but not working now, since the time it tells.
    Resting {
        since: &'static str,
    },
}

/// A device of the account as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Device {
    /// Tells the device apart while the devices before it go.
    id: u32,
    name: &'static str,
    state: DeviceState,
}

impl Device {
    const fn new(id: u32, name: &'static str, state: DeviceState) -> Self {
        Self { id, name, state }
    }

    fn note(&self) -> &'static str {
        match self.state {
            DeviceState::Current => "This Mac",
            DeviceState::Working => "Working now",
            DeviceState::Resting { since } => since,
        }
    }
}

/// The devices of an account, as a screen of an application that keeps them lists them: a row
/// of a glyph, a name over a note and a door to the commands of the device. A working device
/// can be stopped and unlinked, a resting one unlinked; the device the catalog runs on has
/// neither, and no door. A press of a row, its door, the right button, Return and ⌃Return open
/// the commands of the row; unlinking asks first, with the dangerous answer that only the
/// pointer or Space gives. Under the devices the page logs what the user saw change of the
/// windows of the catalog and of the screen, newest first.
pub(crate) fn mount(mount: &mut Mount<'_>, work: &PageWork) -> ElementId {
    let changes = work
        .visibility_changes()
        .expect("a page logs what the user sees only in a window of a catalog that lives");
    let runtime = mount.runtime();
    let devices = runtime.signal(vec![
        Device::new(1, "MacBook Pro", DeviceState::Current),
        Device::new(2, "iPhone", DeviceState::Working),
        Device::new(3, "iPad Air", DeviceState::Working),
        Device::new(
            4,
            "Mac mini",
            DeviceState::Resting {
                since: "Last seen 3 days ago",
            },
        ),
        Device::new(
            5,
            "Office iMac",
            DeviceState::Resting {
                since: "Last seen in March",
            },
        ),
        Device::new(6, "Windows laptop", DeviceState::Working),
    ]);
    let open_row = runtime.signal(None);
    let unlinking = runtime.signal(None);
    let is_asking = runtime.signal(false);
    let count = runtime.memo(move |runtime| runtime.with(devices, Vec::len));

    let menu = RowMenu::new(open_row, move |runtime, row| {
        commands(runtime, devices, row, unlinking, is_asking)
    });
    let doors = menu.clone();
    mount
        .element()
        .class(CLASSES.page_layers)
        .children(|mount| {
            [
                filled_page(mount, "Devices", |mount| {
                    [
                        filled_section(mount, "MY DEVICES", |mount| {
                            RowList::new(count, ROW_HEIGHT, move |mount, index| {
                                device_row(mount, devices, open_row, &doors, index)
                            })
                            .on_open(move |runtime, row| runtime.set(open_row, Some(row)))
                            .row_menu(menu)
                            .label("Devices")
                            .mount(mount)
                        }),
                        section(mount, "WHAT THE USER SEES", |mount| visibility_log(mount, changes)),
                    ]
                }),
                unlink_dialog(mount, devices, unlinking, is_asking),
            ]
        })
        .id()
}

/// The commands of the device of `row`: «Stop» and «Unlink» for a working device, «Unlink» for
/// a resting one, none for the current one.
fn commands(
    runtime: &mut Runtime,
    devices: Signal<Vec<Device>>,
    row: usize,
    unlinking: Signal<Option<u32>>,
    is_asking: Signal<bool>,
) -> Vec<MenuItem> {
    let device = runtime.with(devices, |devices| devices[row].clone());
    let id = device.id;
    let unlink = MenuCommand::new("Unlink")
        .note("It signs out for good, and what it keeps offline is erased.")
        .destructive()
        .on_choose(move |runtime| {
            runtime.set(unlinking, Some(id));
            runtime.set(is_asking, true);
        });
    match device.state {
        DeviceState::Current => Vec::new(),
        DeviceState::Working => {
            let stop = MenuCommand::new("Stop")
                .note("It stops working now and starts again when it next opens.")
                .on_choose(move |runtime| {
                    runtime.update(devices, |devices| {
                        device_of(devices, id).state = DeviceState::Resting { since: STOPPED };
                    });
                });
            vec![stop.into(), MenuItem::separator(), unlink.into()]
        }
        DeviceState::Resting { .. } => vec![unlink.into()],
    }
}

fn device_of(devices: &mut [Device], id: u32) -> &mut Device {
    devices
        .iter_mut()
        .find(|device| device.id == id)
        .expect("the device a command was chosen for is listed")
}

/// The plate of a device: its glyph, its name over its note, and the door of its commands,
/// hidden for the device the catalog runs on.
fn device_row(
    mount: &mut Mount<'_>,
    devices: Signal<Vec<Device>>,
    open_row: Signal<Option<usize>>,
    menu: &RowMenu,
    index: Memo<usize>,
) -> ElementId {
    let runtime = mount.runtime();
    let device = runtime.memo(move |runtime| {
        let row = runtime.get(index);
        runtime.with(devices, |devices| devices[row].clone())
    });
    let name = runtime.memo(move |runtime| runtime.get(device).name.to_owned());
    let note = runtime.memo(move |runtime| runtime.get(device).note().to_owned());
    let is_current = runtime.memo(move |runtime| runtime.get(device).state == DeviceState::Current);
    let shows_menu = runtime.memo(move |runtime| runtime.get(open_row) == Some(runtime.get(index)));

    mount
        .element()
        .class(CLASSES.device_row)
        .class_when(CLASSES.menu_shown, shows_menu)
        .children(|mount| {
            [
                mount.kit_icon(KitIcon::Disk).class(CLASSES.device_glyph).id(),
                mount
                    .element()
                    .class(CLASSES.device_texts)
                    .children(|mount| {
                        [
                            mount.text(name).class(CLASSES.device_name).id(),
                            mount.text(note).class(CLASSES.device_note).id(),
                        ]
                    })
                    .id(),
                device_door(mount, menu, index, is_current),
            ]
        })
        .id()
}

/// The door of the commands of a device: an ellipsis the menu of the row opens from, hidden
/// while `is_hidden` holds.
fn device_door(mount: &mut Mount<'_>, menu: &RowMenu, index: Memo<usize>, is_hidden: Memo<bool>) -> ElementId {
    let door = mount
        .element()
        .class(CLASSES.device_door)
        .class_when(CLASSES.door_hidden, is_hidden)
        .children(|mount| [mount.text("…").id()])
        .id();
    menu.door(mount, door, index).accessible_name("More");
    door
}

/// The question unlinking asks: «Cancel» is its main answer, and «Unlink» takes the device off
/// the list.
fn unlink_dialog(
    mount: &mut Mount<'_>,
    devices: Signal<Vec<Device>>,
    unlinking: Signal<Option<u32>>,
    is_asking: Signal<bool>,
) -> ElementId {
    let title = mount.runtime().memo(move |runtime| match runtime.get(unlinking) {
        Some(id) => runtime.with(devices, |devices| {
            let device = devices
                .iter()
                .find(|device| device.id == id)
                .expect("the device the dialog asks about is listed");
            format!("Unlink “{}”?", device.name)
        }),
        None => String::new(),
    });
    Dialog::new(is_asking, title)
        .message("It signs out for good, and what it keeps offline is erased.")
        .cancel_action("Cancel", move |runtime| runtime.set(unlinking, None))
        .destructive_action("Unlink", move |runtime| {
            let id = runtime.get(unlinking).expect("the dialog asks about a device");
            runtime.update(devices, |devices| devices.retain(|device| device.id != id));
            runtime.set(unlinking, None);
        })
        .mount(mount)
}

/// The lines of the log, newest first, or a note that nothing has changed yet.
fn visibility_log(mount: &mut Mount<'_>, changes: Signal<Vec<VisibilityChange>>) -> ElementId {
    let runtime = mount.runtime();
    let lines = runtime.memo(move |runtime| {
        runtime.with(changes, |changes| {
            changes
                .iter()
                .enumerate()
                .rev()
                .map(|(ordinal, change)| (ordinal, change.line()))
                .collect::<Vec<_>>()
        })
    });
    let is_empty = runtime.memo(move |runtime| runtime.with(changes, Vec::is_empty));
    mount
        .element()
        .class(CLASSES.visibility_log)
        .show(is_empty, |mount| {
            note(
                mount,
                "Nothing changed yet: minimise the window, hide the catalog or lock the screen",
            )
        })
        .for_each(
            lines,
            |(ordinal, _)| *ordinal,
            |mount, (_, line)| mount.text(line.clone()).class(CLASSES.visibility_line).id(),
        )
        .id()
}
