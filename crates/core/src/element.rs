use std::iter;

use morok_style::{Class, Display, Overflow, States};
use taffy::{Cache, DetailedLayoutInfo, Layout};

use crate::accessibility::semantics::Semantics;
use crate::dirty::Dirty;
use crate::drag::drag_role::DragRole;
use crate::editing::editable_text::EditableText;
use crate::editing::line_mode::LineMode;
use crate::element_id::ElementId;
use crate::geometry::offset::Offset;
use crate::geometry::point::Point;
use crate::geometry::rect::Rect;
use crate::input::focusability::Focusability;
use crate::layout::block_flow::BlockFlow;
use crate::media::media_content::MediaContent;
use crate::motion::element_motion::ElementMotion;
use crate::paint::painted_element::PaintedElement;
use crate::role::Role;
use crate::scroll::scroll_state::ScrollState;
use crate::style::computed_style::ComputedStyle;
use crate::style::inline_style::InlineStyle;
use crate::style::positioning::Positioning;
use crate::style::resolved_length::ResolvedLength;
use crate::style::resolved_length_or_auto::ResolvedLengthOrAuto;
use crate::style::selector_target::SelectorTarget;
use crate::style::style_lists::StyleLists;
use crate::text::text_layout::TextLayout;
use crate::transfer::payload_type::PayloadType;

/// One node of an element tree with everything the frame stages keep about it.
#[derive(Debug)]
pub(crate) struct Element {
    pub(crate) role: Role,
    pub(crate) parent: Option<ElementId>,
    pub(crate) children: Vec<ElementId>,
    /// Whether the element is the root or one of its descendants.
    pub(crate) is_attached: bool,
    pub(crate) classes: Vec<Class>,
    pub(crate) states: States,
    pub(crate) focusability: Focusability,
    /// What the element is to an assistive technology; none for an element without a node in
    /// the accessibility tree.
    pub(crate) semantics: Option<Box<Semantics>>,
    pub(crate) inline_style: InlineStyle,
    pub(crate) text: String,
    /// The picture, icon or canvas of a leaf of those roles.
    pub(crate) media: MediaContent,
    pub(crate) dirty: Dirty,
    /// The style the element shows: the cascaded one with the values of its motion.
    pub(crate) style: ComputedStyle,
    /// The lists of the style the element shows.
    pub(crate) lists: StyleLists,
    /// The transitions and animations of an element that has run one; none for the others.
    pub(crate) motion: Option<Box<ElementMotion>>,
    /// Whether the last style stage left the element rendered: attached, and neither it nor an
    /// ancestor with `display: none`. Only then has it a style a transition can start from.
    pub(crate) is_rendered: bool,
    pub(crate) layout_cache: Cache,
    /// The box layout gave the element, relative to the element that positions it.
    pub(crate) layout: Layout,
    /// The containing block of an out-of-flow element: the ancestor its box is relative to.
    pub(crate) containing_block: Option<ElementId>,
    pub(crate) grid_info: DetailedLayoutInfo<String>,
    /// How the element lays out its children: as blocks, as the lines of a paragraph, or both.
    pub(crate) flow: BlockFlow,
    /// The border box on the surface.
    pub(crate) border_box: Rect,
    pub(crate) painted: PaintedElement,
    /// The lines of a text, or of the paragraph of a block whose children are all inline-level;
    /// empty for the others.
    pub(crate) text_layout: TextLayout,
    /// The text the user edits in an element of an editable role; none for the others.
    pub(crate) editable: Option<Box<EditableText>>,
    /// How far its content is scrolled, for an element of the `Scroll` role; none for the others.
    pub(crate) scroll: Option<Box<ScrollState>>,
    /// How far the frame moves the element from where layout placed it: the shift of a sticky
    /// element, or the travel of a scroll thumb along its bar.
    pub(crate) shift: Offset,
    /// Whether the element is the thumb of a scroll bar, which the tree moves along its bar.
    pub(crate) is_scroll_thumb: bool,
    /// How far a component moves the element from where layout placed it; none for an element
    /// no component ever moved.
    pub(crate) displacement: Option<Offset>,
    /// What the element is to a drag; none for an element that was never a drag source nor a
    /// drop target.
    pub(crate) drag_role: Option<Box<DragRole>>,
}

impl Element {
    pub(crate) fn new(role: Role) -> Self {
        Self {
            role,
            parent: None,
            children: Vec::new(),
            is_attached: false,
            classes: Vec::new(),
            states: States::NONE,
            focusability: Focusability::NotFocusable,
            semantics: None,
            inline_style: InlineStyle::default(),
            text: String::new(),
            media: MediaContent::None,
            dirty: Dirty::STYLE.union(Dirty::PAINT).union(Dirty::TEXT),
            style: ComputedStyle::INITIAL,
            lists: StyleLists::default(),
            motion: None,
            is_rendered: false,
            layout_cache: Cache::new(),
            layout: Layout::new(),
            containing_block: None,
            grid_info: DetailedLayoutInfo::None,
            flow: BlockFlow::default(),
            border_box: Rect::ZERO,
            painted: PaintedElement::default(),
            text_layout: TextLayout::default(),
            editable: LineMode::of(role).map(|line_mode| Box::new(EditableText::new(line_mode))),
            scroll: (role == Role::Scroll).then(Box::default),
            shift: Offset::default(),
            is_scroll_thumb: false,
            displacement: None,
            drag_role: None,
        }
    }

    /// Whether the frame or a component may move the element from where layout placed it; such
    /// an element paints as a group, so that it moves as one.
    pub(crate) fn is_shifted(&self) -> bool {
        self.is_scroll_thumb || self.displacement.is_some() || self.style.layout.positioning == Positioning::Sticky
    }

    /// How far the element stands from where layout placed it.
    pub(crate) fn moved_by(&self) -> Offset {
        let displacement = self.displacement.unwrap_or_default();
        Offset {
            x: self.shift.x + displacement.x,
            y: self.shift.y + displacement.y,
        }
    }

    /// Whether the boxes of the tree stay as they are whatever text the element holds: it is
    /// block-level, for an inline text lies on the lines of its block; along each axis its size
    /// is a length, or the element is absolutely positioned between two insets with no size of
    /// its own, which its containing block alone sets; and its parent hides what overflows it,
    /// so that no scroll is as long as the text.
    pub(crate) fn keeps_its_box_for_any_text(&self, parent: &Self) -> bool {
        let layout = &self.style.layout;
        let is_length = |size: ResolvedLengthOrAuto| {
            matches!(
                size,
                ResolvedLengthOrAuto::Length(ResolvedLength { fraction: None, .. })
            )
        };
        let is_absolute = layout.positioning == Positioning::Absolute;
        let is_set_by = |size: ResolvedLengthOrAuto, start: ResolvedLengthOrAuto, end: ResolvedLengthOrAuto| {
            is_length(size)
                || (is_absolute
                    && matches!(size, ResolvedLengthOrAuto::Auto)
                    && matches!(start, ResolvedLengthOrAuto::Length(_))
                    && matches!(end, ResolvedLengthOrAuto::Length(_)))
        };
        let hides_overflow = |overflow: Overflow| overflow == Overflow::Hidden;
        layout.display != Display::Inline
            && is_set_by(layout.width, layout.inset.left, layout.inset.right)
            && is_set_by(layout.height, layout.inset.top, layout.inset.bottom)
            && hides_overflow(parent.style.layout.overflow_x)
            && hides_overflow(parent.style.layout.overflow_y)
    }

    /// The paragraphs the element holds, each with the corner on the surface of the box its
    /// lines are placed in: the lines of a text or of a block whose children are all
    /// inline-level, at its border box, and those of every anonymous block among its children,
    /// at the box of that block.
    pub(crate) fn paragraphs(&self) -> impl Iterator<Item = (Point, &TextLayout)> {
        let origin = self.border_box.origin();
        let anonymous_blocks = self.flow.anonymous_blocks.iter().map(move |anonymous_block| {
            let location = anonymous_block.layout.location;
            let corner = Point {
                x: origin.x + location.x,
                y: origin.y + location.y,
            };
            (corner, &anonymous_block.text_layout)
        });
        iter::once((origin, &self.text_layout)).chain(anonymous_blocks)
    }

    /// Whether the pointer may drag the element.
    pub(crate) fn is_drag_source(&self) -> bool {
        self.drag_role.as_deref().is_some_and(|role| role.is_source)
    }

    /// The payload types a drag is dropped on the element in; empty unless the element is a
    /// drop target.
    pub(crate) fn drop_types(&self) -> &[PayloadType] {
        self.drag_role.as_deref().map_or(&[], |role| &role.drop_types)
    }

    pub(crate) fn selector_target(&self) -> SelectorTarget<'_> {
        SelectorTarget {
            classes: &self.classes,
            states: self.states,
        }
    }
}
