use std::fs;
use std::path::{Path, PathBuf};

use morok::Picture;
use morok::components::view::{ElementEvent, Mount, Surfaces};
use morok::components::{Button, Image, Video};
use morok::core::{DragEventKind, DragReach, DragStart, ElementId, Payload, PayloadType, Propagation};
use morok::reactive::{Runtime, Signal};
use morok::style::Class;

use crate::gallery::Gallery;
use crate::gallery_picture::GalleryPicture;
use crate::page_layout::{column, page, readout, row, section};
use crate::styles::CLASSES;

/// The fits the page shows each picture under, with the class that gives each.
const FITS: [(&str, Class); 5] = [
    ("fill", CLASSES.fit_fill),
    ("contain", CLASSES.fit_contain),
    ("cover", CLASSES.fit_cover),
    ("none", CLASSES.fit_none),
    ("scale-down", CLASSES.fit_scale_down),
];
/// The largest file the drop zone reads: a larger one is no picture worth stalling a frame on.
const LARGEST_DROPPED_FILE: u64 = 32 * 1024 * 1024;

/// A picture dropped on the zone, held while the zone shows it: the picture, its name, and the
/// file it was read from when it came from one.
#[derive(Clone, Debug, PartialEq)]
struct DroppedPicture {
    picture: Picture,
    label: String,
    file: Option<PathBuf>,
}

/// The image and the video of the kit: the two pictures of the catalog, a PNG and a JPEG, in a
/// box of one size under every `object-fit`; the PNG at its natural size beside bytes no
/// decoder reads; the swatch the catalog computes beside a clip the page plays while it shows,
/// with a button that pauses and plays it; and a zone that shows a picture of the page dragged
/// onto it from any window of the catalog or an image file dropped on it from Finder, and gives
/// the file back when the picture of a file is dragged out of it.
pub(crate) fn mount(mount: &mut Mount<'_>, gallery: &Gallery) -> ElementId {
    let meadow_fits = fitted_pictures(mount, gallery, GalleryPicture::Meadow);
    let dunes_fits = fitted_pictures(mount, gallery, GalleryPicture::Dunes);
    let natural = picture_cell(
        mount,
        &[CLASSES.page_picture],
        gallery,
        GalleryPicture::Meadow,
        "natural size",
    );
    let unreadable = picture_cell(
        mount,
        &[CLASSES.page_picture, CLASSES.boxed],
        gallery,
        GalleryPicture::Unreadable,
        "unreadable bytes",
    );
    let states = row(mount, &[natural, unreadable]);
    let swatch = picture_cell(
        mount,
        &[CLASSES.page_picture],
        gallery,
        GalleryPicture::Swatch,
        "computed pixels",
    );
    let clip = clip_player(mount, gallery);
    let computed = row(mount, &[swatch, clip]);
    let zone = drop_zone(mount, gallery.clone());
    let png_section = section(mount, "OBJECT-FIT · PNG", meadow_fits);
    let jpeg_section = section(mount, "OBJECT-FIT · JPEG", dunes_fits);
    let states_section = section(mount, "NATURAL SIZE AND UNREADABLE", states);
    let computed_section = section(mount, "PIXELS AND VIDEO", computed);
    let drop_section = section(mount, "DRAG AND DROP", zone);
    page(
        mount,
        "Images",
        &[
            png_section,
            jpeg_section,
            states_section,
            computed_section,
            drop_section,
        ],
    )
}

/// A clip the page plays from the moment it shows, in a frame, with a button under it that
/// pauses and plays it. The clip goes when the page goes.
///
/// # Panics
///
/// When the catalog has closed: a page shows only in a window of a catalog that lives.
fn clip_player(mount: &mut Mount<'_>, gallery: &Gallery) -> ElementId {
    let clip = gallery
        .add_clip()
        .expect("a page plays a clip only in a window of a catalog that lives");
    let video = Video::new(clip.video(), "Generated clip").mount(mount);
    let frame = mount.element().class(CLASSES.page_picture).child(video).id();
    let is_playing = mount.runtime().signal(true);
    mount
        .runtime()
        .effect(move |runtime, _| clip.set_playing(runtime.get(is_playing)));
    let label = mount.runtime().memo(move |runtime| {
        let label = if runtime.get(is_playing) { "Pause" } else { "Play" };
        label.to_owned()
    });
    let button = Button::new(label)
        .on_press(move |runtime| runtime.update(is_playing, |is_playing| *is_playing = !*is_playing))
        .mount(mount);
    mount
        .element()
        .class(CLASSES.page_picture_cell)
        .child(frame)
        .child(button)
        .id()
}

/// The picture in a box under every fit, each with the name of its fit under it.
fn fitted_pictures(mount: &mut Mount<'_>, gallery: &Gallery, picture: GalleryPicture) -> ElementId {
    let cells: Vec<ElementId> = FITS
        .iter()
        .map(|(fit_name, fit)| {
            picture_cell(
                mount,
                &[CLASSES.page_picture, CLASSES.boxed, *fit],
                gallery,
                picture,
                fit_name,
            )
        })
        .collect();
    row(mount, &cells)
}

/// A picture in a frame of the classes, with a caption under it. The pointer drags the
/// picture by its frame to the drop zone of any window of the catalog.
fn picture_cell(
    mount: &mut Mount<'_>,
    frame_classes: &[Class],
    gallery: &Gallery,
    picture: GalleryPicture,
    caption: &str,
) -> ElementId {
    let image = Image::new(gallery.image(picture), picture.label()).mount(mount);
    let mut frame = mount.element();
    for class in frame_classes {
        frame.class(*class);
    }
    let frame = frame
        .drag_source(move |_| {
            Some(DragStart {
                payload: picture.payload(),
                reach: DragReach::Surface,
            })
        })
        .child(image)
        .id();
    let caption = mount.text(caption).class(CLASSES.page_picture_caption).id();
    mount
        .element()
        .class(CLASSES.page_picture_cell)
        .child(frame)
        .child(caption)
        .id()
}

/// A zone that shows the picture of a drop on it, and gives the file back when the picture of
/// a file is dragged out of it; a line under it says what it holds.
fn drop_zone(mount: &mut Mount<'_>, gallery: Gallery) -> ElementId {
    let dropped = mount.runtime().signal(Vec::<DroppedPicture>::new());
    let said = mount.runtime().signal(String::from("nothing dropped yet"));
    let is_empty = mount
        .runtime()
        .memo(move |runtime| runtime.with(dropped, Vec::is_empty));
    let zone = mount
        .element()
        .class(CLASSES.page_drop_zone)
        .drop_target(&[
            PayloadType::Files,
            PayloadType::Custom(String::from(GalleryPicture::DRAGGED_TYPE)),
        ])
        .drag_source(move |runtime| {
            let file = runtime.with(dropped, |dropped| {
                dropped.first().and_then(|picture| picture.file.clone())
            })?;
            Some(DragStart {
                payload: Payload {
                    files: vec![file],
                    ..Payload::default()
                },
                reach: DragReach::System,
            })
        })
        .on_event(move |runtime, event| {
            if let ElementEvent::Drag(drag) = event
                && drag.kind == DragEventKind::Dropped
            {
                take_drop(runtime, &gallery, drag.payload, dropped, said);
            }
            Propagation::Continue
        })
        .show(is_empty, |mount| {
            mount
                .text("Drop a picture or an image file here")
                .class(CLASSES.page_drop_hint)
                .id()
        })
        .for_each(
            dropped,
            |dropped| dropped.picture.id(),
            |mount, dropped| Image::new(dropped.picture.id(), dropped.label.clone()).mount(mount),
        )
        .id();
    let said = readout(mount, said);
    column(mount, &[zone, said])
}

/// Shows what a drop on the zone carries: a picture of the catalog as the gallery holds it, an
/// image file by what the application decodes of it. The picture the zone showed before goes
/// with its last holder. Says what keeps the zone from reading a file.
fn take_drop(
    runtime: &mut Runtime<Surfaces>,
    gallery: &Gallery,
    payload: &Payload,
    dropped: Signal<Vec<DroppedPicture>>,
    said: Signal<String>,
) {
    if let Some(picture) = GalleryPicture::carried_by(payload) {
        let shown = DroppedPicture {
            picture: gallery.picture(picture).clone(),
            label: picture.label().to_owned(),
            file: None,
        };
        runtime.set(dropped, vec![shown]);
        runtime.set(said, format!("dropped {}", picture.label()));
        return;
    }
    let Some(file) = payload.files.first() else {
        return;
    };
    match read_picture(file) {
        Ok(encoded) => {
            if let Some(picture) = gallery.add_dropped(encoded) {
                let shown = DroppedPicture {
                    picture,
                    label: file_name(file),
                    file: Some(file.clone()),
                };
                runtime.set(dropped, vec![shown]);
                runtime.set(said, format!("dropped {}", file.display()));
            }
        }
        Err(problem) => runtime.set(said, problem),
    }
}

/// The bytes of a dropped file, or what keeps the zone from reading it.
fn read_picture(file: &Path) -> Result<Vec<u8>, String> {
    let size = fs::metadata(file)
        .map_err(|error| format!("could not read {}: {error}", file.display()))?
        .len();
    if size > LARGEST_DROPPED_FILE {
        return Err(format!(
            "{} is {size} bytes, more than a picture the zone reads",
            file.display()
        ));
    }
    fs::read(file).map_err(|error| format!("could not read {}: {error}", file.display()))
}

/// The name of the file without its folders, which an assistive technology reads for the
/// picture.
fn file_name(file: &Path) -> String {
    file.file_name().map_or_else(
        || file.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
