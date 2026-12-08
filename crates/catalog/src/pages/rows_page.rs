use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use morok::MainSender;
use morok::components::RowList;
use morok::components::view::Mount;
use morok::core::{ElementId, IconId};
use morok::reactive::{Memo, Signal};

use crate::gallery::Gallery;
use crate::page_layout::{filled_page, filled_section, readout, row};
use crate::page_work::PageWork;
use crate::styles::CLASSES;

/// The tracks the thread of the page reads: as many as a large music library holds.
pub const TRACKS: usize = 10_000;
/// The height the rows are laid out at: the value of `--size-row` in every token set of the
/// catalog.
const ROW_HEIGHT: f32 = 44.0;
/// How many tracks the thread hands to the main thread at a time.
const BATCH: usize = 500;
const CLOCK_INTERVAL: Duration = Duration::from_secs(1);
const FORMATS: [&str; 3] = ["FLAC", "ALAC", "MP3"];

/// A track as the thread of the page reads it.
struct Track {
    title: String,
    note: String,
}

impl Track {
    fn numbered(index: usize) -> Self {
        Self {
            title: format!("Track {}", index + 1),
            note: format!(
                "{}:{:02} · {}",
                2 + index % 4,
                index * 7 % 60,
                FORMATS[index % FORMATS.len()]
            ),
        }
    }
}

/// Tells the thread that reads the tracks, and the receiver of what it sends, that the page
/// went: the page keeps the value, and the value raises the flag when the page drops it.
#[derive(Default)]
struct ReadingStop {
    stopped: Arc<AtomicBool>,
}

impl Drop for ReadingStop {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

/// `RowList` with rows the catalog composes: ten thousand tracks a thread of the page reads and
/// hands to the main thread in batches, each row an icon of the catalog, a title and a note set
/// in the font of the catalog. A press or Return opens a track; a clock counts how long the page
/// has been open. The thread and the clock stop when the page goes.
pub(crate) fn mount(mount: &mut Mount<'_>, gallery: &Gallery, work: &PageWork) -> ElementId {
    let tracks = mount.runtime().signal(Vec::<Track>::with_capacity(TRACKS));
    let opened = mount.runtime().signal(None::<usize>);
    let open_seconds = mount.runtime().signal(0_u64);
    start_reading(mount, work, tracks);
    start_clock(mount, work, open_seconds);

    let count = mount.runtime().memo(move |runtime| runtime.with(tracks, Vec::len));
    let read = mount
        .runtime()
        .memo(move |runtime| format!("{} of {TRACKS} tracks read", runtime.get(count)));
    let clock = mount.runtime().memo(move |runtime| {
        let seconds = runtime.get(open_seconds);
        format!("Open for {}:{:02}", seconds / 60, seconds % 60)
    });
    let last_opened = mount.runtime().memo(move |runtime| match runtime.get(opened) {
        Some(index) => runtime.with(tracks, |tracks| format!("Opened {}", tracks[index].title)),
        None => String::from("Nothing opened yet"),
    });
    let readouts = [readout(mount, read), readout(mount, clock), readout(mount, last_opened)];
    let status = row(mount, &readouts);

    let icon = gallery.track_icon();
    let list = RowList::new(count, ROW_HEIGHT, move |mount, index| {
        track_row(mount, icon, tracks, index)
    })
    .on_open(move |runtime, index| runtime.set(opened, Some(index)))
    .label("Tracks")
    .mount(mount);
    let section = filled_section(mount, "TEN THOUSAND TRACKS", list);
    filled_page(mount, "Rows", &[status, section])
}

/// The plate of a track: its glyph, and its title over a note on its length and format.
fn track_row(mount: &mut Mount<'_>, icon: IconId, tracks: Signal<Vec<Track>>, index: Memo<usize>) -> ElementId {
    let title = mount.runtime().memo(move |runtime| {
        let index = runtime.get(index);
        runtime.with(tracks, |tracks| tracks[index].title.clone())
    });
    let note = mount.runtime().memo(move |runtime| {
        let index = runtime.get(index);
        runtime.with(tracks, |tracks| tracks[index].note.clone())
    });
    let glyph = mount.icon(icon).class(CLASSES.track_glyph).id();
    let title = mount.text(title).class(CLASSES.track_title).id();
    let note = mount.text(note).class(CLASSES.track_note).id();
    let texts = mount.element().class(CLASSES.track_texts).child(title).child(note).id();
    mount.element().class(CLASSES.track_row).child(glyph).child(texts).id()
}

/// Reads the tracks on a thread of their own into `tracks`, a batch at a time.
fn start_reading(mount: &mut Mount<'_>, work: &PageWork, tracks: Signal<Vec<Track>>) {
    let stop = ReadingStop::default();
    let page_went = Arc::clone(&stop.stopped);
    let sender = work
        .sender(move |runtime, batch: Vec<Track>| {
            if !page_went.load(Ordering::Relaxed) {
                runtime.update(tracks, |tracks| tracks.extend(batch));
            }
        })
        .expect("a page reads its tracks only in a window of a catalog that lives");
    let stopped = Arc::clone(&stop.stopped);
    thread::Builder::new()
        .name(String::from("catalog tracks"))
        .spawn(move || read_tracks(&sender, &stopped))
        .expect("the system starts the thread that reads the tracks");
    keep_while_shown(mount, stop);
}

fn read_tracks(sender: &MainSender<Vec<Track>>, stopped: &AtomicBool) {
    for start in (0..TRACKS).step_by(BATCH) {
        if stopped.load(Ordering::Relaxed) {
            return;
        }
        let batch = (start..(start + BATCH).min(TRACKS)).map(Track::numbered).collect();
        sender.send(batch);
    }
}

/// Counts the seconds the page has been open into `open_seconds`.
fn start_clock(mount: &mut Mount<'_>, work: &PageWork, open_seconds: Signal<u64>) {
    let clock = work
        .every(CLOCK_INTERVAL, move |runtime| {
            runtime.update(open_seconds, |seconds| *seconds += 1);
        })
        .expect("a page runs its clock only in a window of a catalog that lives");
    keep_while_shown(mount, clock);
}

/// Keeps `value` for as long as the page shows: the scope of the page owns the signal that
/// holds it, and drops it when the page goes.
fn keep_while_shown<Value: 'static>(mount: &mut Mount<'_>, value: Value) {
    mount.runtime().signal(value);
}
