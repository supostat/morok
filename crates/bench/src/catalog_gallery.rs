use morok_catalog::Gallery;
use morok_platform::Renderer;

/// The gallery of the catalog, its pictures added to `renderer`, for the pages the bench mounts
/// without an application: a picture dropped on a page is added too, and a page asks for a clip
/// in vain.
pub(crate) fn catalog_gallery(renderer: &Renderer) -> Gallery {
    let dropping = renderer.clone();
    Gallery::new(
        |encoded| renderer.add_image(encoded),
        |pixels| renderer.add_pixels(pixels),
        |svg| renderer.add_icon(svg),
        move |encoded| Some(dropping.add_image(encoded)),
        |_| None,
    )
}
