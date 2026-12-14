use taffy::NodeId;

use crate::element_id::ElementId;

const GENERATION_SHIFT: u32 = 32;
/// Marks the node of an anonymous block. The node of an element is named by the handle of the
/// element, whose generation never reaches this bit.
const ANONYMOUS_BLOCK_MARK: u64 = 1 << 63;

/// What a node of Taffy stands for: an element, or the anonymous block that wraps a run of
/// inline-level children beside block-level ones, named by the first child of the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutNode {
    Element(ElementId),
    AnonymousBlock { first_child: ElementId },
}

impl LayoutNode {
    /// The element of a node that stands for one.
    ///
    /// # Panics
    ///
    /// When the node is an anonymous block.
    pub(crate) fn element(self) -> ElementId {
        match self {
            Self::Element(id) => id,
            Self::AnonymousBlock { first_child } => {
                panic!("the anonymous block before {first_child:?} stands for no element")
            }
        }
    }
}

impl From<ElementId> for NodeId {
    fn from(id: ElementId) -> Self {
        Self::new(u64::from(id.generation()) << GENERATION_SHIFT | u64::from(id.index()))
    }
}

impl From<LayoutNode> for NodeId {
    fn from(node: LayoutNode) -> Self {
        match node {
            LayoutNode::Element(id) => Self::from(id),
            LayoutNode::AnonymousBlock { first_child } => {
                Self::new(ANONYMOUS_BLOCK_MARK | u64::from(Self::from(first_child)))
            }
        }
    }
}

impl From<NodeId> for LayoutNode {
    fn from(node: NodeId) -> Self {
        let bits = u64::from(node);
        let id = |bits: u64| ElementId::new(bits as u32, (bits >> GENERATION_SHIFT) as u32);
        if bits & ANONYMOUS_BLOCK_MARK == 0 {
            Self::Element(id(bits))
        } else {
            Self::AnonymousBlock {
                first_child: id(bits & !ANONYMOUS_BLOCK_MARK),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use taffy::NodeId;

    use super::LayoutNode;
    use crate::element_id::ElementId;

    #[test]
    fn an_element_survives_the_round_trip_through_a_node_id() {
        let node = LayoutNode::Element(ElementId::new(u32::MAX - 1, 3));

        assert_eq!(LayoutNode::from(NodeId::from(node)), node);
    }

    #[test]
    fn an_anonymous_block_survives_the_round_trip_through_a_node_id() {
        let node = LayoutNode::AnonymousBlock {
            first_child: ElementId::new(7, 2),
        };

        assert_eq!(LayoutNode::from(NodeId::from(node)), node);
        assert_ne!(
            NodeId::from(node),
            NodeId::from(LayoutNode::Element(ElementId::new(7, 2)))
        );
    }
}
