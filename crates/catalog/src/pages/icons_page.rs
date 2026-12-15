use morok::components::KitIcon;
use morok::components::view::Mount;
use morok::core::ElementId;

use crate::page_layout::{page, section};
use crate::styles::CLASSES;

/// The icons of the kit by name, and one of them at every size the kit draws icons at.
pub(crate) fn mount(mount: &mut Mount<'_>) -> ElementId {
    page(mount, "Icons", |mount| {
        [
            section(mount, "THE SET", |mount| {
                mount
                    .element()
                    .class(CLASSES.icon_grid)
                    .children(|mount| {
                        KitIcon::ALL.map(|icon| {
                            mount
                                .element()
                                .class(CLASSES.icon_cell)
                                .children(|mount| {
                                    [
                                        mount.kit_icon(icon).class(CLASSES.icon_glyph).id(),
                                        mount.text(format!("{icon:?}")).id(),
                                    ]
                                })
                                .id()
                        })
                    })
                    .id()
            }),
            section(mount, "SIZES AND COLOR", |mount| {
                mount
                    .element()
                    .class(CLASSES.icon_sizes)
                    .children(|mount| {
                        [
                            mount
                                .kit_icon(KitIcon::Folder)
                                .class(CLASSES.icon_glyph)
                                .class(CLASSES.small)
                                .id(),
                            mount.kit_icon(KitIcon::Folder).class(CLASSES.icon_glyph).id(),
                            mount
                                .kit_icon(KitIcon::Folder)
                                .class(CLASSES.icon_glyph)
                                .class(CLASSES.large)
                                .id(),
                            mount
                                .kit_icon(KitIcon::Folder)
                                .class(CLASSES.icon_glyph)
                                .class(CLASSES.large)
                                .class(CLASSES.accent)
                                .id(),
                            mount
                                .kit_icon(KitIcon::Flag)
                                .class(CLASSES.icon_glyph)
                                .class(CLASSES.large)
                                .id(),
                        ]
                    })
                    .id()
            }),
        ]
    })
}
