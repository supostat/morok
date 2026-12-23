use morok_core::IconId;
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSBitmapImageRep, NSImage, NSScreen};
use objc2_foundation::NSSize;

use crate::media::icon_raster::IconRaster;
use crate::premultiplied_image::premultiplied_image;
use crate::render::renderer::Renderer;

/// The side of the icon of a status item, in points: the size the system draws such icons at.
const ICON_POINTS: f64 = 18.0;
const SCALE_WITHOUT_A_DISPLAY: f64 = 1.0;

/// The icon as an image the system draws in the colour of the menu bar, light or dark, and
/// pressed: a template, of which only the alpha counts. It is drawn at the pixels of the main
/// display.
pub(super) fn template_icon(renderer: &Renderer, icon: IconId, main_thread: MainThreadMarker) -> Retained<NSImage> {
    let scale = NSScreen::screens(main_thread)
        .firstObject()
        .map_or(SCALE_WITHOUT_A_DISPLAY, |main_display| {
            main_display.backingScaleFactor()
        });
    let pixels_across = (ICON_POINTS * scale).round() as u32;
    let raster = renderer
        .icons()
        .rasterize(icon, pixels_across, pixels_across)
        .expect("an icon of 18 points takes pixels");
    let mut pixels = coverage_in_black(&raster);
    let bitmap = premultiplied_image(&mut pixels, raster.width as usize, raster.height as usize)
        .expect("Core Graphics takes the pixels of an icon");
    let points = NSSize::new(ICON_POINTS, ICON_POINTS);
    let representation = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &bitmap);
    representation.setSize(points);
    let image = NSImage::initWithSize(NSImage::alloc(), points);
    image.addRepresentation(&representation);
    image.setTemplate(true);
    image
}

/// The coverage of the icon as premultiplied pixels of black, the colours of an icon that has
/// its own left out.
fn coverage_in_black(raster: &IconRaster) -> Vec<u8> {
    let coverage: Vec<u8> = if raster.is_single_color {
        raster.pixels.clone()
    } else {
        raster.pixels.chunks_exact(4).map(|pixel| pixel[3]).collect()
    };
    coverage.into_iter().flat_map(|alpha| [0, 0, 0, alpha]).collect()
}
