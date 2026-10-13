// Rt: an opaque, immutable runtime snapshot. Every step returns a new Rt.

use crate::ir::*;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Rt {
    pub app: App,
    pub cell_ty: HashMap<CellId, Ty>,
    pub cells: HashMap<CellId, Val>,
    pub slots: HashMap<String, String>,
    pub kinds: HashMap<NodeId, NodeKind>,
    pub paths: HashMap<NodeId, String>,
    pub by_cell: HashMap<CellId, Vec<usize>>,
    pub order: Vec<usize>,

    // Derived-cell dependency graph, computed once at Init.
    pub derived_from: HashMap<CellId, Expr>,
    pub derived_sources: HashMap<CellId, Vec<CellId>>,
    pub derived_by_src: HashMap<CellId, Vec<CellId>>,
    pub derived_order: Vec<CellId>,
}

/// Write is one cell write produced by an action.
#[derive(Debug, Clone)]
pub struct Write {
    pub cell: CellId,
    pub val: Val,
}

/// seat is the key for a node's slot value.
pub fn seat(n: &str, s: Slot) -> String {
    format!("{}\t{}", n, s)
}
