//! The tile and graph node projections shared by search goals and captures.

use crate::astar::graph::{self, GraphStorage};
use crate::astar::storage::{Storage, NIL};
pub use ee_base::sparse::SparsePoints;

/// A node as the goals and the capture see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarNodeView {
    pub x: i32,
    pub y: i32,
    pub cost: u32,
    pub path_cost: i32,
    pub estimate: i32,
    pub has_parent: bool,
    pub parent_x: i32,
    pub parent_y: i32,
}

pub(crate) fn view(s: &Storage, node: i32) -> EeAStarNodeView {
    let n = s.node(node);
    let (has_parent, parent_x, parent_y) =
        if n.parent != NIL { (true, s.node(n.parent).x, s.node(n.parent).y) } else { (false, 0, 0) };
    EeAStarNodeView {
        x: n.x,
        y: n.y,
        cost: n.cost,
        path_cost: n.path_cost,
        estimate: n.estimate,
        has_parent,
        parent_x,
        parent_y,
    }
}

/// A graph node as the capture sees it (`EEAIAStarGraphStorage::CaptureNodes`): the parent's index in `parent_x`
/// and the node's own index in `parent_y`.
pub(crate) fn graph_view(s: &GraphStorage, node: i32) -> EeAStarNodeView {
    let n = s.node(node);
    EeAStarNodeView {
        x: n.tile.x,
        y: n.tile.y,
        cost: n.cost,
        path_cost: n.path_cost,
        estimate: n.estimate,
        has_parent: n.parent != graph::NIL,
        parent_x: if n.parent != graph::NIL { s.node(n.parent).index } else { 0 },
        parent_y: n.index,
    }
}
