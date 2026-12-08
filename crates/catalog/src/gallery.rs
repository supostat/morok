use std::fmt::{self, Debug, Formatter};
use std::rc::Rc;

use morok::core::{IconId, ImageId};
use morok::{BgraPixels, Picture, RendererError, VideoStream};

use crate::gallery_picture::GalleryPicture;
use crate::gradient_clip::GradientClip;
use crate::gradient_source::GradientSource;
use crate::swatch::swatch_pixels;

const MEADOW_PNG: &[u8] = include_bytes!("../images/meadow.png");
const DUNES_JPEG: &[u8] = include_bytes!("../images/dunes.jpg");
/// The glyph of a track on the Rows page, drawn in `currentColor`.
const TRACK_SVG: &str = include_str!("../icons/track.svg");
/// Bytes no decoder reads: the Images page shows what an unreadable picture leaves.
const UNREADABLE: &[u8] = b"these bytes are no picture";

/// The pictures of the catalog: its own files, the swatch it computes and the icon of its
/// tracks, added to the application once and held for as long as the gallery lives; and the
/// ways a page adds a picture the user drops on it and a clip it plays. A clone is another
/// handle to the same pictures.
#[derive(Clone)]
pub struct Gallery {
    meadow: Picture,
    dunes: Picture,
    unreadable: Picture,
    swatch: Picture,
    track_icon: IconId,
    add_dropped: Rc<dyn Fn(Vec<u8>) -> Option<Picture>>,
    add_clip: Rc<dyn Fn(GradientSource) -> Option<VideoStream>>,
}

impl Gallery {
    /// Adds the files of the catalog through `add_image`, the swatch it computes through
    /// `add_pixels` and the icon of its tracks through `add_icon`. `add_dropped` adds a picture
    /// a page read from a file dropped on it, and `add_clip` the source of a clip a page plays;
    /// both give none once the application is gone.
    ///
    /// # Panics
    ///
    /// When `add_icon` refuses the icon of the tracks, which the catalog ships as SVG.
    pub fn new(
        mut add_image: impl FnMut(Vec<u8>) -> Picture,
        add_pixels: impl FnOnce(BgraPixels) -> Picture,
        add_icon: impl FnOnce(&str) -> Result<IconId, RendererError>,
        add_dropped: impl Fn(Vec<u8>) -> Option<Picture> + 'static,
        add_clip: impl Fn(GradientSource) -> Option<VideoStream> + 'static,
    ) -> Self {
        Self {
            meadow: add_image(MEADOW_PNG.to_vec()),
            dunes: add_image(DUNES_JPEG.to_vec()),
            unreadable: add_image(UNREADABLE.to_vec()),
            swatch: add_pixels(swatch_pixels()),
            track_icon: add_icon(TRACK_SVG).expect("the icon of the tracks the catalog ships is SVG"),
            add_dropped: Rc::new(add_dropped),
            add_clip: Rc::new(add_clip),
        }
    }

    /// The image the application shows the picture by.
    pub fn image(&self, picture: GalleryPicture) -> ImageId {
        self.picture(picture).id()
    }

    /// The picture itself, for what shows it longer than the gallery may live.
    pub(crate) fn picture(&self, picture: GalleryPicture) -> &Picture {
        match picture {
            GalleryPicture::Meadow => &self.meadow,
            GalleryPicture::Dunes => &self.dunes,
            GalleryPicture::Unreadable => &self.unreadable,
            GalleryPicture::Swatch => &self.swatch,
        }
    }

    /// The icon a row of a track shows.
    pub(crate) fn track_icon(&self) -> IconId {
        self.track_icon
    }

    /// Adds a picture read from a file dropped on a page; none once the application is gone.
    pub(crate) fn add_dropped(&self, encoded: Vec<u8>) -> Option<Picture> {
        (self.add_dropped)(encoded)
    }

    /// A clip a page plays, from its first frame on and for as long as the clip lives; none
    /// once the application is gone.
    pub(crate) fn add_clip(&self) -> Option<GradientClip> {
        GradientClip::new(|source| (self.add_clip)(source))
    }
}

impl Debug for Gallery {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Gallery")
            .field("meadow", &self.meadow)
            .field("dunes", &self.dunes)
            .field("unreadable", &self.unreadable)
            .field("swatch", &self.swatch)
            .field("track_icon", &self.track_icon)
            .finish_non_exhaustive()
    }
}
