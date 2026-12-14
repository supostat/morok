use std::slice;

use taffy::NodeId;

use crate::element_id::ElementId;

/// The children of a node as the node IDs Taffy walks: the children of an element, or the
/// nodes that stand for them when runs of inline-level children are wrapped in anonymous blocks.
#[derive(Clone, Debug)]
pub(crate) enum ChildNodes<'a> {
    Elements(slice::Iter<'a, ElementId>),
    Nodes(slice::Iter<'a, NodeId>),
}

impl Iterator for ChildNodes<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        match self {
            Self::Elements(elements) => elements.next().copied().map(NodeId::from),
            Self::Nodes(nodes) => nodes.next().copied(),
        }
    }
}
