use morok_style::Display;
use taffy::NodeId;

use crate::element_arena::ElementArena;
use crate::element_id::ElementId;
use crate::layout::anonymous_block::AnonymousBlock;
use crate::layout::block_content::BlockContent;
use crate::layout::node_id::LayoutNode;

/// How an element lays out its children, as the last layout of the element found them.
#[derive(Debug, Default)]
pub(crate) struct BlockFlow {
    pub(crate) content: BlockContent,
    /// For mixed content, the nodes Taffy lays out as the children of the element: its
    /// block-level children and an anonymous block for every run of inline-level ones, in order.
    pub(crate) nodes: Vec<NodeId>,
    /// The anonymous blocks of mixed content that layout has given a box.
    pub(crate) anonymous_blocks: Vec<AnonymousBlock>,
}

impl BlockFlow {
    /// Finds what the children of the element are now. Returns whether the paragraphs they form
    /// changed: the element took or lost inline content, or a run of it begins elsewhere.
    pub(crate) fn refresh(&mut self, elements: &ElementArena, id: ElementId) -> bool {
        let content = BlockContent::of(elements, id);
        let mut changed = content != self.content;
        self.content = content;
        if content != BlockContent::Mixed {
            self.nodes.clear();
            self.anonymous_blocks.clear();
            return changed;
        }
        let mut count = 0;
        let mut in_inline_run = false;
        for child in &elements[id].children {
            let node = match elements[*child].style.layout.display {
                Display::None => continue,
                Display::Inline if in_inline_run => continue,
                Display::Inline => {
                    in_inline_run = true;
                    LayoutNode::AnonymousBlock { first_child: *child }
                }
                Display::Block | Display::Flex | Display::Grid => {
                    in_inline_run = false;
                    LayoutNode::Element(*child)
                }
            };
            let node = NodeId::from(node);
            match self.nodes.get_mut(count) {
                Some(held) if *held == node => {}
                Some(held) => {
                    *held = node;
                    changed = true;
                }
                None => {
                    self.nodes.push(node);
                    changed = true;
                }
            }
            count += 1;
        }
        changed |= count != self.nodes.len();
        self.nodes.truncate(count);
        let nodes = &self.nodes;
        self.anonymous_blocks.retain(|block| {
            nodes.contains(&NodeId::from(LayoutNode::AnonymousBlock {
                first_child: block.first_child,
            }))
        });
        changed
    }
}
