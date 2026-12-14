use morok_style::{BackgroundImage, Declaration, ShadowLayer, StyleSheet, Theme};

use crate::editing::editable_painter;
use crate::element::Element;
use crate::geometry::rect::Rect;
use crate::geometry::sides::Sides;
use crate::media::media_content::MediaContent;
use crate::media::object_placement::object_rect;
use crate::paint::box_frame::{BoxFrame, fitted_radii};
use crate::paint::display_item::DisplayItem;
use crate::paint::display_list::DisplayList;
use crate::paint::gradient_resolver::GradientResolver;
use crate::style::declaration_source::DeclarationSource;

/// Writes the display items of the box of one element.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BoxPainter<'a> {
    pub(crate) style_sheet: &'a StyleSheet,
    pub(crate) theme: &'a Theme,
}

impl BoxPainter<'_> {
    pub(crate) fn frame(element: &Element) -> BoxFrame {
        BoxFrame {
            border_box: element.border_box,
            border_widths: element.style.layout.used_border_width(),
            radii: fitted_radii(element.style.paint.border_radius, &element.border_box),
        }
    }

    /// Appends what CSS paints of a box: its decorations, then what an edited text shows inside
    /// its content box, or the picture of a leaf.
    pub(crate) fn paint_box(self, element: &Element, display_list: &mut DisplayList) {
        let frame = Self::frame(element);
        self.paint_decorations(element, frame, display_list);
        if element.editable.is_some() {
            editable_painter::paint(element, display_list);
        }
        Self::paint_media(element, &frame, display_list);
    }

    /// Appends the decorations of a box, or of a fragment of an inline element, in `frame`,
    /// bottom layer first: the shadows around it, the background color, the background image,
    /// the inset shadows and the border.
    pub(crate) fn paint_decorations(self, element: &Element, frame: BoxFrame, display_list: &mut DisplayList) {
        let paint = &element.style.paint;
        Self::paint_shadows(element, frame, false, display_list);
        if paint.background_color.alpha > 0.0 {
            display_list.items.push(DisplayItem::Background {
                frame,
                color: paint.background_color,
            });
        }
        if let Some(source) = paint.background_image {
            self.paint_background_image(element, source, frame, display_list);
        }
        Self::paint_shadows(element, frame, true, display_list);
        let border_is_visible = [
            (frame.border_widths.top, paint.border_color.top),
            (frame.border_widths.right, paint.border_color.right),
            (frame.border_widths.bottom, paint.border_color.bottom),
            (frame.border_widths.left, paint.border_color.left),
        ]
        .iter()
        .any(|(width, color)| *width > 0.0 && color.alpha > 0.0);
        if border_is_visible {
            display_list.items.push(DisplayItem::Border {
                frame,
                colors: paint.border_color,
            });
        }
    }

    /// Appends the picture, frame, icon or canvas of a leaf inside its content box. An image or
    /// a video whose picture has not arrived shows its box alone.
    fn paint_media(element: &Element, frame: &BoxFrame, display_list: &mut DisplayList) {
        let content_box = Self::content_box(element, frame);
        if content_box.is_empty() {
            return;
        }
        match element.media {
            MediaContent::None => {}
            MediaContent::Image { image, natural_size } => {
                if let Some(natural) = natural_size {
                    display_list.items.push(DisplayItem::Image {
                        image,
                        dest: object_rect(natural, &content_box, element.style.paint.object_fit),
                        clip: content_box,
                    });
                }
            }
            MediaContent::Video { video, natural_size } => {
                if let Some(natural) = natural_size {
                    display_list.items.push(DisplayItem::Video {
                        video,
                        dest: object_rect(natural, &content_box, element.style.paint.object_fit),
                        clip: content_box,
                    });
                }
            }
            MediaContent::Icon(icon) => display_list.items.push(DisplayItem::Icon {
                icon,
                dest: content_box,
                color: element.style.paint.color,
            }),
            MediaContent::Canvas(canvas) => display_list.items.push(DisplayItem::Canvas {
                canvas,
                dest: content_box,
            }),
        }
    }

    /// The padding box without the padding, as layout resolved it.
    fn content_box(element: &Element, frame: &BoxFrame) -> Rect {
        let padding_box = frame.padding_box();
        let padding = element
            .style
            .layout
            .padding
            .map(|side| side.against(element.border_box.width).max(0.0));
        padding_box.expanded(Sides {
            top: -padding.top,
            right: -padding.right,
            bottom: -padding.bottom,
            left: -padding.left,
        })
    }

    pub(crate) fn paint_outline(element: &Element, display_list: &mut DisplayList) {
        let paint = &element.style.paint;
        let width = paint.used_outline_width();
        if width > 0.0 && paint.outline_color.alpha > 0.0 {
            display_list.items.push(DisplayItem::Outline {
                frame: Self::frame(element),
                width,
                offset: paint.outline_offset,
                color: paint.outline_color,
            });
        }
    }

    /// The first layer of a shadow is the topmost in CSS, so the layers are appended last to first.
    fn paint_shadows(element: &Element, frame: BoxFrame, inset: bool, display_list: &mut DisplayList) {
        display_list.items.extend(
            element
                .lists
                .box_shadow
                .iter()
                .rev()
                .filter(|layer| layer.inset == inset && is_visible(layer))
                .map(|layer| DisplayItem::Shadow { frame, layer: *layer }),
        );
    }

    fn paint_background_image(
        self,
        element: &Element,
        source: DeclarationSource,
        frame: BoxFrame,
        display_list: &mut DisplayList,
    ) {
        let gradient = match source.declaration(self.style_sheet, &element.inline_style) {
            Declaration::BackgroundImage(BackgroundImage::Gradient(gradient)) => gradient,
            other => unreachable!("the source of background-image names {other:?}"),
        };
        let resolver = GradientResolver {
            theme: self.theme,
            current_color: element.style.paint.color,
        };
        let gradient = resolver.resolve(gradient, &frame.padding_box(), &mut display_list.gradient_stops);
        display_list.items.push(DisplayItem::Gradient { frame, gradient });
    }
}

fn is_visible(layer: &ShadowLayer) -> bool {
    layer.color.alpha > 0.0
}
