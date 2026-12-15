//! The parts every page of a component family is built of: a title over sections, each a
//! caption over the components of the family laid out in a row or a column. Each part is
//! created before what it lays out, which its caller builds in a closure, as `children` of the
//! builder takes it.

use morok::components::view::{Mount, Property};
use morok::core::ElementId;

use crate::styles::CLASSES;

/// A page: its title over the sections `sections` builds.
pub(crate) fn page<Sections>(
    mount: &mut Mount<'_>,
    title: &str,
    sections: impl FnOnce(&mut Mount<'_>) -> Sections,
) -> ElementId
where
    Sections: IntoIterator<Item = ElementId>,
{
    mount
        .element()
        .class(CLASSES.page)
        .children(|mount| [mount.text(title).class(CLASSES.page_title).id()])
        .children(sections)
        .id()
}

/// A page as tall as the room it has, whose sections share that room.
pub(crate) fn filled_page<Sections>(
    mount: &mut Mount<'_>,
    title: &str,
    sections: impl FnOnce(&mut Mount<'_>) -> Sections,
) -> ElementId
where
    Sections: IntoIterator<Item = ElementId>,
{
    let page = page(mount, title, sections);
    mount.build(page).class(CLASSES.filled);
    page
}

/// A section: a caption over what `content` builds.
pub(crate) fn section(
    mount: &mut Mount<'_>,
    caption: &str,
    content: impl FnOnce(&mut Mount<'_>) -> ElementId,
) -> ElementId {
    mount
        .element()
        .class(CLASSES.page_section)
        .children(|mount| [mount.text(caption).class(CLASSES.page_caption).id(), content(mount)])
        .id()
}

/// A section that takes the room its page leaves.
pub(crate) fn filled_section(
    mount: &mut Mount<'_>,
    caption: &str,
    content: impl FnOnce(&mut Mount<'_>) -> ElementId,
) -> ElementId {
    let section = section(mount, caption, content);
    mount.build(section).class(CLASSES.filled);
    section
}

/// Components side by side, wrapping onto further lines where the page ends.
pub(crate) fn row<Children>(mount: &mut Mount<'_>, children: impl FnOnce(&mut Mount<'_>) -> Children) -> ElementId
where
    Children: IntoIterator<Item = ElementId>,
{
    mount.element().class(CLASSES.page_row).children(children).id()
}

/// Components one under another.
pub(crate) fn column<Children>(mount: &mut Mount<'_>, children: impl FnOnce(&mut Mount<'_>) -> Children) -> ElementId
where
    Children: IntoIterator<Item = ElementId>,
{
    mount.element().class(CLASSES.page_column).children(children).id()
}

/// A line under a component that reads back what the component was given.
pub(crate) fn readout(mount: &mut Mount<'_>, text: impl Into<Property<String>>) -> ElementId {
    mount.text(text).class(CLASSES.page_readout).id()
}

/// A line that says what a section shows.
pub(crate) fn note(mount: &mut Mount<'_>, text: &str) -> ElementId {
    mount.text(text).class(CLASSES.page_note).id()
}
