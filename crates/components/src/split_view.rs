use std::fmt::{Debug, Formatter, Result};

use morok_core::ElementId;

use crate::no_flexible_pane::NoFlexiblePane;
use crate::split_axis::SplitAxis;
use crate::split_divider::SplitDivider;
use crate::split_pane::SplitPane;
use crate::styles::CLASSES;
use crate::view::{Mount, Property};
use crate::with_flexible_pane::WithFlexiblePane;

/// Panes along an axis that fill the box they are put in, with a divider between every two of
/// them: side by side, or one above another. One pane takes the room the others leave; each of
/// the others is as long along the axis as its signal holds, and the divider beside it changes
/// that length: the pointer drags it, the arrow keys of the axis and an assistive technology
/// move it by steps, within the limits of the pane. A pane that can fold is folded away by a
/// drag far past its shortest length and by Return or Space on its divider. A view mounts once
/// it has the pane that takes the room the others leave, and takes one such pane alone:
/// `Flexible` is [`NoFlexiblePane`] before [`SplitView::flexible`] and [`WithFlexiblePane`]
/// after it.
pub struct SplitView<Flexible = NoFlexiblePane> {
    panes: Vec<SplitPane>,
    axis: SplitAxis,
    label: Property<String>,
    flexible: Flexible,
}

impl SplitView {
    /// A split view of panes side by side, with no panes yet.
    pub fn new() -> Self {
        Self {
            panes: Vec::new(),
            axis: SplitAxis::default(),
            label: Property::Fixed(String::new()),
            flexible: NoFlexiblePane,
        }
    }

    /// Adds the pane that takes the room the others leave, after the panes added before.
    #[must_use]
    pub fn flexible(self, content: impl FnOnce(&mut Mount<'_>) -> ElementId + 'static) -> SplitView<WithFlexiblePane> {
        let Self {
            panes,
            axis,
            label,
            flexible: NoFlexiblePane,
        } = self;
        let flexible = WithFlexiblePane {
            content: Box::new(content),
            panes_before: panes.len(),
        };
        SplitView {
            panes,
            axis,
            label,
            flexible,
        }
    }
}

impl<Flexible> SplitView<Flexible> {
    /// Lays the panes out along `axis`.
    #[must_use]
    pub fn axis(mut self, axis: SplitAxis) -> Self {
        self.axis = axis;
        self
    }

    /// Adds a pane of a length of its own after the panes added before.
    #[must_use]
    pub fn pane(mut self, pane: SplitPane) -> Self {
        self.panes.push(pane);
        self
    }

    /// What an assistive technology calls the dividers of the view.
    #[must_use]
    pub fn label(mut self, label: impl Into<Property<String>>) -> Self {
        self.label = label.into();
        self
    }
}

impl SplitView<WithFlexiblePane> {
    /// Builds the view: a line of the panes along its axis with a divider between every two.
    /// A divider belongs to the pane of a length of its own beside it: it follows its pane
    /// before the flexible pane and comes before it after.
    pub fn mount(self, mount: &mut Mount<'_>) -> ElementId {
        let Self {
            panes,
            axis,
            label,
            flexible,
        } = self;
        let WithFlexiblePane { content, panes_before } = flexible;
        mount
            .element()
            .class(CLASSES.split)
            .class(axis.class())
            .children(|mount| {
                let mut parts = Vec::with_capacity(panes.len() * 2 + 1);
                let mut panes = panes.into_iter();
                for pane in panes.by_ref().take(panes_before) {
                    let (pane, divider) = mount_sized_pane(mount, axis, &label, pane, true);
                    parts.extend([pane, divider]);
                }
                parts.push(mount_flexible_pane(mount, content));
                for pane in panes {
                    let (pane, divider) = mount_sized_pane(mount, axis, &label, pane, false);
                    parts.extend([divider, pane]);
                }
                parts
            })
            .id()
    }
}

/// Builds a pane of a length of its own and its divider: the box of the pane around its
/// content, as long along the axis as the signal of the pane holds and gone while the pane is
/// folded.
fn mount_sized_pane(
    mount: &mut Mount<'_>,
    axis: SplitAxis,
    label: &Property<String>,
    pane: SplitPane,
    pane_lies_before: bool,
) -> (ElementId, ElementId) {
    let SplitPane {
        content,
        length,
        limits,
        is_collapsed,
    } = pane;
    let divider = SplitDivider {
        label: label.clone(),
        axis,
        length,
        limits,
        is_collapsed,
        pane_lies_before,
    };
    let as_long_as_asked = mount.runtime().memo(move |runtime| axis.length(runtime.get(length)));
    let mut pane = mount.element();
    pane.class(CLASSES.split_pane).inline(as_long_as_asked);
    if let Some(is_collapsed) = is_collapsed {
        pane.class_when(CLASSES.collapsed, is_collapsed);
    }
    let pane = pane.children(|mount| [content(mount)]).id();
    (pane, divider.mount(mount))
}

/// Builds the box of the pane that takes the room the others leave, around its content.
fn mount_flexible_pane(mount: &mut Mount<'_>, content: Box<dyn FnOnce(&mut Mount<'_>) -> ElementId>) -> ElementId {
    mount
        .element()
        .class(CLASSES.split_pane)
        .class(CLASSES.flexible)
        .children(|mount| [content(mount)])
        .id()
}

impl Default for SplitView {
    fn default() -> Self {
        Self::new()
    }
}

impl<Flexible: Debug> Debug for SplitView<Flexible> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter
            .debug_struct("SplitView")
            .field("panes", &self.panes)
            .field("axis", &self.axis)
            .field("label", &self.label)
            .field("flexible", &self.flexible)
            .finish()
    }
}
