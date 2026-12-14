use std::mem;

use morok_style::{Display, StyleSheet, Theme};
use taffy::{
    AvailableSpace, BlockContext, CacheTree, DetailedGridInfo, DetailedLayoutInfo, Layout, LayoutBlockContainer,
    LayoutContainingBlock, LayoutFlexboxContainer, LayoutGridContainer, LayoutInput, LayoutOutput, LayoutPartialTree,
    NodeId, RunMode, TraversePartialTree, compute_block_layout, compute_cached_layout, compute_flexbox_layout,
    compute_grid_layout, compute_hidden_layout, compute_leaf_layout, compute_oof_layout, compute_root_layout,
};

use crate::dirty::Dirty;
use crate::editing::line_mode::LineMode;
use crate::element_arena::ElementArena;
use crate::element_id::ElementId;
use crate::geometry::size::Size;
use crate::layout::anonymous_block::AnonymousBlock;
use crate::layout::block_content::BlockContent;
use crate::layout::child_nodes::ChildNodes;
use crate::layout::element_styles::ElementStyles;
use crate::layout::node_id::LayoutNode;
use crate::layout::taffy_style::TaffyStyle;
use crate::role::Role;
use crate::text::line_metrics::LineMetrics;
use crate::text::paragraph::Paragraph;
use crate::text::paragraph_content::ParagraphContent;
use crate::text::text_layout::TextLayout;
use crate::text::text_request::TextRequest;
use crate::text::text_run::TextRun;
use crate::text::text_shaper::TextShaper;
use crate::text::width_constraint::WidthConstraint;

/// The layout of an anonymous block, which no element holds.
static NO_DETAILED_LAYOUT_INFO: DetailedLayoutInfo<String> = DetailedLayoutInfo::None;

/// The layout stage of a frame: the element arena laid out by the algorithms of Taffy.
///
/// Every element caches the boxes it was given, so only elements whose cache was dropped — and
/// those whose constraints changed with them — are laid out again. An anonymous block is laid
/// out whenever its container is.
pub(crate) struct LayoutPass<'a> {
    pub(crate) elements: &'a mut ElementArena,
    pub(crate) style_sheet: &'a StyleSheet,
    pub(crate) theme: &'a Theme,
    pub(crate) text_shaper: &'a mut dyn TextShaper,
    /// Device pixels to a CSS pixel on the surface.
    pub(crate) scale: f32,
    /// Scratch space for the paragraph being measured.
    pub(crate) paragraph: &'a mut Paragraph,
    pub(crate) laid_out_elements: usize,
}

impl LayoutPass<'_> {
    /// Lays the tree out inside the viewport and returns the number of elements whose box was computed.
    pub(crate) fn run(mut self, root: ElementId, viewport: Size) -> usize {
        let available_space = taffy::Size {
            width: AvailableSpace::Definite(viewport.width),
            height: AvailableSpace::Definite(viewport.height),
        };
        compute_root_layout(&mut self, NodeId::from(root), available_space);
        self.laid_out_elements
    }

    fn styles(&self) -> ElementStyles<'_> {
        ElementStyles {
            elements: self.elements,
            style_sheet: self.style_sheet,
            theme: self.theme,
        }
    }

    fn style(&self, node: NodeId) -> TaffyStyle<'_> {
        match LayoutNode::from(node) {
            LayoutNode::Element(id) => self.styles().taffy_style(id),
            LayoutNode::AnonymousBlock { first_child } => {
                self.styles().anonymous_block_style(self.block_of(first_child))
            }
        }
    }

    /// The block container of the run an anonymous block wraps.
    fn block_of(&self, first_child: ElementId) -> ElementId {
        self.elements[first_child]
            .parent
            .expect("an anonymous block wraps children of a block")
    }

    fn compute_node_layout(
        &mut self,
        node: NodeId,
        inputs: LayoutInput,
        block_context: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        match LayoutNode::from(node) {
            LayoutNode::Element(id) => self.compute_element_layout(id, node, inputs, block_context),
            LayoutNode::AnonymousBlock { first_child } => {
                self.compute_anonymous_block_layout(first_child, node, inputs)
            }
        }
    }

    /// Finds what the children of the element are before Taffy walks them. A change of the
    /// paragraphs they form lays their lines out again.
    fn refresh_flow(&mut self, id: ElementId) {
        let mut flow = mem::take(&mut self.elements[id].flow);
        let changed = flow.refresh(self.elements, id);
        self.elements[id].flow = flow;
        if changed {
            self.elements.invalidate_text(id);
        }
    }

    fn compute_element_layout(
        &mut self,
        id: ElementId,
        node: NodeId,
        inputs: LayoutInput,
        block_context: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            self.refresh_flow(id);
            return compute_hidden_layout(self, node);
        }
        compute_cached_layout(self, node, inputs, |pass, node, inputs| {
            pass.refresh_flow(id);
            let element = &mut pass.elements[id];
            let display = element.style.layout.display;
            let content = element.flow.content;
            let lays_out_children = element.role.is_container() && !element.children.is_empty();
            if display != Display::Grid {
                element.grid_info = DetailedLayoutInfo::None;
            }
            if inputs.run_mode == RunMode::PerformLayout {
                pass.laid_out_elements += 1;
            }
            let mut output = match (display, lays_out_children) {
                (Display::None, _) => compute_hidden_layout(pass, node),
                (Display::Inline, _) => {
                    unreachable!("an inline-level element is laid out on the lines of its block")
                }
                (Display::Block, true) if content == BlockContent::Paragraph => {
                    pass.compute_paragraph_layout(node, ParagraphContent::Children { block: id, first: 0 }, inputs)
                }
                (Display::Block, true) => compute_block_layout(pass, node, inputs, block_context),
                (Display::Flex, true) => compute_flexbox_layout(pass, node, inputs),
                (Display::Grid, true) => compute_grid_layout(pass, node, inputs),
                (_, false) => pass.compute_leaf_layout(id, node, inputs),
            };
            if inputs.run_mode == RunMode::PerformLayout {
                compute_oof_layout(pass, node, &mut output);
            }
            output
        })
    }

    /// An anonymous block is a leaf measured through the paragraph of its run, set in the style
    /// of its container. It keeps no cache: it is laid out whenever its container is.
    fn compute_anonymous_block_layout(
        &mut self,
        first_child: ElementId,
        node: NodeId,
        inputs: LayoutInput,
    ) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return compute_hidden_layout(self, node);
        }
        let block = self.block_of(first_child);
        let first = self.elements[block]
            .children
            .iter()
            .position(|child| *child == first_child)
            .expect("the first child of a run is a child of its block");
        self.compute_paragraph_layout(node, ParagraphContent::Children { block, first }, inputs)
    }

    /// A paragraph is as wide as its widest line and as high as its lines stacked, each as
    /// high as it reaches. A paragraph that does not wrap is measured on one line whatever width
    /// it is offered.
    fn compute_paragraph_layout(
        &mut self,
        node: NodeId,
        content: ParagraphContent,
        inputs: LayoutInput,
    ) -> LayoutOutput {
        let styles = ElementStyles {
            elements: self.elements,
            style_sheet: self.style_sheet,
            theme: self.theme,
        };
        let style = match LayoutNode::from(node) {
            LayoutNode::Element(id) => styles.taffy_style(id),
            LayoutNode::AnonymousBlock { .. } => styles.anonymous_block_style(content.block()),
        };
        let text_shaper = &mut *self.text_shaper;
        let paragraph = &mut *self.paragraph;
        let theme = self.theme;
        let scale = self.scale;
        compute_leaf_layout(
            inputs,
            &style,
            |handle, basis| styles.calc_value(handle, basis),
            |known_dimensions, available_space| {
                let offered_width = offered_width(known_dimensions, available_space);
                let size = measure_paragraph(
                    content,
                    styles.elements,
                    theme,
                    text_shaper,
                    scale,
                    paragraph,
                    offered_width,
                );
                taffy::Size {
                    width: known_dimensions.width.unwrap_or(size.width),
                    height: known_dimensions.height.unwrap_or(size.height),
                }
            },
        )
    }

    /// The layout of an element without children: an image or a video whose picture has come is
    /// as large as the picture, a text is measured as a paragraph of one run, every other
    /// element has no content of its own. An edited text scrolls inside its box, so it asks for
    /// no width; it is as high as its one line, or as the lines it wraps into at the width it is
    /// given.
    fn compute_leaf_layout(&mut self, id: ElementId, node: NodeId, inputs: LayoutInput) -> LayoutOutput {
        let element = &self.elements[id];
        if element.role == Role::Text && element.editable.is_none() {
            return self.compute_paragraph_layout(node, ParagraphContent::Text(id), inputs);
        }
        let styles = ElementStyles {
            elements: self.elements,
            style_sheet: self.style_sheet,
            theme: self.theme,
        };
        let element = &styles.elements[id];
        let text_shaper = &mut *self.text_shaper;
        let line_runs = &mut self.paragraph.line_runs;
        let theme = self.theme;
        let scale = self.scale;
        compute_leaf_layout(
            inputs,
            &styles.taffy_style(id),
            |handle, basis| styles.calc_value(handle, basis),
            |known_dimensions, available_space| {
                if let Some(natural) = element.media.natural_size() {
                    return taffy::Size {
                        width: known_dimensions.width.unwrap_or(natural.width),
                        height: known_dimensions.height.unwrap_or(natural.height),
                    };
                }
                let Some(editable) = element.editable.as_deref() else {
                    return taffy::Size::ZERO;
                };
                let style = &element.style.text;
                let font = style.font_request(theme);
                let wrap_width = match (known_dimensions.width, available_space.width) {
                    (Some(width), _) | (None, AvailableSpace::Definite(width)) => WidthConstraint::Definite(width),
                    (None, AvailableSpace::MinContent | AvailableSpace::MaxContent) => WidthConstraint::MaxContent,
                };
                let line_count = match editable.line_mode {
                    LineMode::Single => 1,
                    LineMode::Multiple => editable
                        .editor
                        .text()
                        .split('\n')
                        .map(|paragraph| {
                            let runs = [TextRun::covering(paragraph, font, style.letter_spacing)];
                            let request = TextRequest {
                                text: paragraph,
                                runs: &runs,
                                overflow_wrap: style.overflow_wrap,
                                width: wrap_width,
                            };
                            text_shaper.measure(&request, line_runs).line_count.max(1)
                        })
                        .sum(),
                };
                let line = LineMetrics::of(style, &text_shaper.font_metrics(&font), scale);
                taffy::Size {
                    width: known_dimensions.width.unwrap_or(0.0),
                    height: known_dimensions.height.unwrap_or(line_count as f32 * line.line_height),
                }
            },
        )
    }
}

/// The width a measured paragraph may take: the width it is given, or else the width offered.
fn offered_width(
    known_dimensions: taffy::Size<Option<f32>>,
    available_space: taffy::Size<AvailableSpace>,
) -> WidthConstraint {
    match (known_dimensions.width, available_space.width) {
        (Some(width), _) | (None, AvailableSpace::Definite(width)) => WidthConstraint::Definite(width),
        (None, AvailableSpace::MinContent) => WidthConstraint::MinContent,
        (None, AvailableSpace::MaxContent) => WidthConstraint::MaxContent,
    }
}

/// The size of the lines of a paragraph at the width offered, by the style of its block. A
/// paragraph without characters has no line.
fn measure_paragraph(
    content: ParagraphContent,
    elements: &ElementArena,
    theme: &Theme,
    text_shaper: &mut dyn TextShaper,
    scale: f32,
    paragraph: &mut Paragraph,
    offered_width: WidthConstraint,
) -> Size {
    let percentage_basis = match offered_width {
        WidthConstraint::Definite(width) => width,
        WidthConstraint::MinContent | WidthConstraint::MaxContent => 0.0,
    };
    let style = &elements[content.block()].style.text;
    let runs = paragraph.collect(content, elements, theme, text_shaper, scale, percentage_basis);
    let size = if paragraph.text.is_empty() {
        paragraph.line_runs.clear();
        Size::default()
    } else {
        let request = TextRequest {
            text: &paragraph.text,
            runs: &runs,
            overflow_wrap: style.overflow_wrap,
            width: if style.white_space.wraps() {
                offered_width
            } else {
                WidthConstraint::MaxContent
            },
        };
        let extent = text_shaper.measure(&request, &mut paragraph.line_runs);
        Size {
            width: extent.width,
            height: paragraph.height(),
        }
    };
    paragraph.give_back(runs);
    size
}

impl TraversePartialTree for LayoutPass<'_> {
    type ChildIter<'a>
        = ChildNodes<'a>
    where
        Self: 'a;

    fn child_ids(&self, parent: NodeId) -> Self::ChildIter<'_> {
        let LayoutNode::Element(id) = LayoutNode::from(parent) else {
            return ChildNodes::Elements([].iter());
        };
        let element = &self.elements[id];
        match element.flow.content {
            BlockContent::Blocks => ChildNodes::Elements(element.children.iter()),
            BlockContent::Paragraph => ChildNodes::Elements([].iter()),
            BlockContent::Mixed => ChildNodes::Nodes(element.flow.nodes.iter()),
        }
    }

    fn child_count(&self, parent: NodeId) -> usize {
        let LayoutNode::Element(id) = LayoutNode::from(parent) else {
            return 0;
        };
        let element = &self.elements[id];
        match element.flow.content {
            BlockContent::Blocks => element.children.len(),
            BlockContent::Paragraph => 0,
            BlockContent::Mixed => element.flow.nodes.len(),
        }
    }

    fn get_child_id(&self, parent: NodeId, position: usize) -> NodeId {
        let element = &self.elements[LayoutNode::from(parent).element()];
        match element.flow.content {
            BlockContent::Blocks => NodeId::from(element.children[position]),
            BlockContent::Paragraph => unreachable!("a paragraph root lays out no child node"),
            BlockContent::Mixed => element.flow.nodes[position],
        }
    }
}

impl LayoutPartialTree for LayoutPass<'_> {
    type CoreContainerStyle<'a>
        = TaffyStyle<'a>
    where
        Self: 'a;

    type CustomIdent = String;

    fn get_core_container_style(&self, node: NodeId) -> Self::CoreContainerStyle<'_> {
        self.style(node)
    }

    fn resolve_calc_value(&self, handle: *const (), basis: f32) -> f32 {
        self.styles().calc_value(handle, basis)
    }

    /// A paragraph root or an anonymous block whose content box changes its width lays its
    /// lines out again: they are broken by its width.
    fn set_unrounded_layout(&mut self, node: NodeId, layout: &Layout) {
        match LayoutNode::from(node) {
            LayoutNode::Element(id) => {
                let element = &mut self.elements[id];
                let rewraps =
                    element.flow.content == BlockContent::Paragraph && content_width_changed(&element.layout, layout);
                element.layout = *layout;
                self.elements.mark(id, Dirty::GEOMETRY, Dirty::GEOMETRY_BELOW);
                if rewraps {
                    self.elements.invalidate_text(id);
                }
            }
            LayoutNode::AnonymousBlock { first_child } => {
                let block = self.block_of(first_child);
                let anonymous_blocks = &mut self.elements[block].flow.anonymous_blocks;
                let rewraps =
                    if let Some(held) = anonymous_blocks.iter_mut().find(|held| held.first_child == first_child) {
                        let rewraps = content_width_changed(&held.layout, layout);
                        held.layout = *layout;
                        rewraps
                    } else {
                        anonymous_blocks.push(AnonymousBlock {
                            first_child,
                            layout: *layout,
                            text_layout: TextLayout::default(),
                        });
                        true
                    };
                if rewraps {
                    self.elements.invalidate_text(block);
                }
            }
        }
    }

    fn compute_child_layout(&mut self, node: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.compute_node_layout(node, inputs, None)
    }
}

impl LayoutContainingBlock for LayoutPass<'_> {
    type OofItemStyle<'a>
        = TaffyStyle<'a>
    where
        Self: 'a;

    fn get_oof_item_style(&self, node: NodeId) -> Self::OofItemStyle<'_> {
        self.style(node)
    }

    /// Nothing to clear: an out-of-flow element records its containing block itself, and the
    /// record is replaced whenever the element is positioned again.
    fn clear_hoisted_children(&mut self, _containing_block: NodeId) {}

    fn add_hoisted_children(&mut self, containing_block: NodeId, hoisted: &[NodeId]) {
        let containing_block = LayoutNode::from(containing_block).element();
        for positioned in hoisted {
            self.elements[LayoutNode::from(*positioned).element()].containing_block = Some(containing_block);
        }
    }

    fn get_detailed_layout_info(&self, node: NodeId) -> &DetailedLayoutInfo<String> {
        match LayoutNode::from(node) {
            LayoutNode::Element(id) => &self.elements[id].grid_info,
            LayoutNode::AnonymousBlock { .. } => &NO_DETAILED_LAYOUT_INFO,
        }
    }
}

/// An anonymous block caches nothing.
impl CacheTree for LayoutPass<'_> {
    fn cache_get(&mut self, node: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        match LayoutNode::from(node) {
            LayoutNode::Element(id) => self.elements[id].layout_cache.get(inputs),
            LayoutNode::AnonymousBlock { .. } => None,
        }
    }

    fn cache_store(&mut self, node: NodeId, inputs: &LayoutInput, output: LayoutOutput) {
        if let LayoutNode::Element(id) = LayoutNode::from(node) {
            self.elements[id].layout_cache.store(inputs, output);
        }
    }

    fn cache_clear(&mut self, node: NodeId) {
        if let LayoutNode::Element(id) = LayoutNode::from(node) {
            self.elements[id].layout_cache.clear();
        }
    }
}

impl LayoutFlexboxContainer for LayoutPass<'_> {
    type FlexboxContainerStyle<'a>
        = TaffyStyle<'a>
    where
        Self: 'a;

    type FlexboxItemStyle<'a>
        = TaffyStyle<'a>
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, node: NodeId) -> Self::FlexboxContainerStyle<'_> {
        self.style(node)
    }

    fn get_flexbox_child_style(&self, child: NodeId) -> Self::FlexboxItemStyle<'_> {
        self.style(child)
    }
}

impl LayoutGridContainer for LayoutPass<'_> {
    type GridContainerStyle<'a>
        = TaffyStyle<'a>
    where
        Self: 'a;

    type GridItemStyle<'a>
        = TaffyStyle<'a>
    where
        Self: 'a;

    fn get_grid_container_style(&self, node: NodeId) -> Self::GridContainerStyle<'_> {
        self.style(node)
    }

    fn get_grid_child_style(&self, child: NodeId) -> Self::GridItemStyle<'_> {
        self.style(child)
    }

    /// Kept for the absolutely positioned children of the grid: their containing block is the
    /// grid area their placement names.
    fn set_detailed_grid_info(&mut self, node: NodeId, grid_info: DetailedGridInfo<String>) {
        let element = &mut self.elements[LayoutNode::from(node).element()];
        match &mut element.grid_info {
            DetailedLayoutInfo::Grid(stored) => **stored = grid_info,
            DetailedLayoutInfo::None => element.grid_info = DetailedLayoutInfo::Grid(Box::new(grid_info)),
        }
    }
}

impl LayoutBlockContainer for LayoutPass<'_> {
    type BlockContainerStyle<'a>
        = TaffyStyle<'a>
    where
        Self: 'a;

    type BlockItemStyle<'a>
        = TaffyStyle<'a>
    where
        Self: 'a;

    fn get_block_container_style(&self, node: NodeId) -> Self::BlockContainerStyle<'_> {
        self.style(node)
    }

    fn get_block_child_style(&self, child: NodeId) -> Self::BlockItemStyle<'_> {
        self.style(child)
    }

    fn compute_block_child_layout(
        &mut self,
        node: NodeId,
        inputs: LayoutInput,
        block_context: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        self.compute_node_layout(node, inputs, block_context)
    }
}

/// The width of the content box of a layout.
fn content_width_changed(before: &Layout, after: &Layout) -> bool {
    content_width(before).to_bits() != content_width(after).to_bits()
}

fn content_width(layout: &Layout) -> f32 {
    layout.size.width - layout.padding.left - layout.padding.right - layout.border.left - layout.border.right
}
