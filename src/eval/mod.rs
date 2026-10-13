// The valoric runtime: an immutable snapshot model where every step returns a
// new Rt and the fields are never mutated in place, so an old snapshot keeps
// answering with its own values. This is the "attention mechanism" — a pulse
// re-evaluates derived cells whose sources changed and fires each touched edge
// exactly once, in a fixed order, after all writes have landed. No observer
// ever sees a stale-mixed state.

mod runtime;

pub use runtime::*;

use crate::ir::*;
use std::collections::HashMap;

/// Evaluate an expression against the runtime's cell table.
pub fn eval(x: &Expr, cells: &HashMap<CellId, Val>) -> Val {
    match x {
        Expr::Lit(v) => v.clone(),
        Expr::Cell(cid) => cells.get(cid).cloned().unwrap_or(Val::Str(String::new())),
        Expr::Field(_) => Val::Str(String::new()),
        Expr::Bin(bin) => {
            let l = eval(&bin.l, cells);
            let r = eval(&bin.r, cells);
            eval_bin(bin.op, &l, &r)
        }
        Expr::Fn(ef) => {
            let of = eval(&ef.of, cells);
            apply(&ef.fn_def, &of)
        }
    }
}

fn eval_bin(op: Bin, l: &Val, r: &Val) -> Val {
    match op {
        Bin::Add => {
            if let (Val::Int(a), Val::Int(b)) = (l, r) {
                Val::Int(a + b)
            } else if let (Val::Str(a), Val::Str(b)) = (l, r) {
                Val::Str(format!("{}{}", a, b))
            } else {
                Val::Str(String::new())
            }
        }
        Bin::Sub => {
            if let (Val::Int(a), Val::Int(b)) = (l, r) {
                Val::Int(a - b)
            } else {
                Val::Str(String::new())
            }
        }
        Bin::Mul => {
            if let (Val::Int(a), Val::Int(b)) = (l, r) {
                Val::Int(a * b)
            } else {
                Val::Str(String::new())
            }
        }
        Bin::Div => {
            if let (Val::Int(a), Val::Int(b)) = (l, r) {
                if *b != 0 { Val::Int(a / b) } else { Val::Str(String::new()) }
            } else {
                Val::Str(String::new())
            }
        }
        Bin::Mod => {
            if let (Val::Int(a), Val::Int(b)) = (l, r) {
                if *b != 0 { Val::Int(a % b) } else { Val::Str(String::new()) }
            } else {
                Val::Str(String::new())
            }
        }
    }
}

/// Apply is the single definition of what a λ computes.
pub fn apply(f: &FnDef, v: &Val) -> Val {
    match f.kind {
        FnKind::IdStr => v.clone(),
        FnKind::Upper => {
            if let Val::Str(s) = v {
                Val::Str(s.to_uppercase())
            } else {
                v.clone()
            }
        }
        FnKind::ShowInt => {
            if let Val::Int(n) = v {
                Val::Str(format!("{}", n))
            } else {
                v.clone()
            }
        }
        FnKind::ShowBool => {
            if let Val::Bool(b) = v {
                Val::Str(format!("{}", b))
            } else {
                v.clone()
            }
        }
        FnKind::ReadInt => {
            if let Val::Str(s) = v {
                Val::Str(s.parse::<i64>().unwrap_or(0).to_string())
            } else {
                v.clone()
            }
        }
        FnKind::Count => {
            if let Val::List(l) = v {
                Val::Int(l.items.len() as i64)
            } else {
                v.clone()
            }
        }
        FnKind::Project => {
            if let Val::List(l) = v {
                let field = f.field.as_deref().unwrap_or("");
                let items: Vec<Val> = l.items.iter().filter_map(|item| {
                    if let Val::Rec(r) = item {
                        r.fields.iter().find(|(k, _)| k == field).map(|(_, v)| v.clone())
                    } else {
                        None
                    }
                }).collect();
                Val::List(VList { of: Ty::Str, items })
            } else {
                v.clone()
            }
        }
        FnKind::Sort => {
            if let Val::List(l) = v {
                let mut items = l.items.clone();
                if let Some(ref field) = f.field {
                    items.sort_by(|a, b| {
                        let va = if let Val::Rec(r) = a {
                            r.fields.iter().find(|(k, _)| k == field).map(|(_, v)| v)
                        } else { None };
                        let vb = if let Val::Rec(r) = b {
                            r.fields.iter().find(|(k, _)| k == field).map(|(_, v)| v)
                        } else { None };
                        match (va, vb) {
                            (Some(Val::Str(a)), Some(Val::Str(b))) => a.cmp(b),
                            (Some(Val::Int(a)), Some(Val::Int(b))) => a.cmp(b),
                            _ => std::cmp::Ordering::Equal,
                        }
                    });
                }
                if f.dir == Ord::Down {
                    items.reverse();
                }
                Val::List(VList { of: l.of, items })
            } else {
                v.clone()
            }
        }
        FnKind::Filter => {
            if let Val::List(l) = v {
                let items: Vec<Val> = l.items.iter().filter(|item| {
                    if let Some(ref pred) = f.pred {
                        if let Val::Rec(r) = item {
                            if let Some(target) = r.fields.iter().find(|(k, _)| k == &pred.field) {
                                let pred_val = eval(&pred.to, &HashMap::new());
                                return &target.1 == &pred_val;
                            }
                        }
                    }
                    true
                }).cloned().collect();
                Val::List(VList { of: l.of, items })
            } else {
                v.clone()
            }
        }
    }
}

/// Lam is the string projection of Apply — a slot holds a string.
pub fn lam(f: &FnDef, v: &Val) -> String {
    let out = apply(f, v);
    match out {
        Val::Str(s) => s,
        Val::Int(n) => format!("{}", n),
        Val::Bool(b) => format!("{}", b),
        _ => String::new(),
    }
}

/// Init builds the runtime snapshot for an app.
pub fn init(app: &App) -> Rt {
    let mut cells: HashMap<CellId, Val> = HashMap::new();
    let mut derived_from: HashMap<CellId, Expr> = HashMap::new();
    let mut derived_sources: HashMap<CellId, Vec<CellId>> = HashMap::new();
    let mut derived_by_src: HashMap<CellId, Vec<CellId>> = HashMap::new();
    let mut cell_ty: HashMap<CellId, Ty> = HashMap::new();

    for c in &app.cells {
        cell_ty.insert(c.id.clone(), c.ty);
        if let Some(ref from) = c.from {
            derived_from.insert(c.id.clone(), from.clone());
            let srcs = expr_cell_ids(from);
            derived_sources.insert(c.id.clone(), srcs.clone());
            cells.insert(c.id.clone(), Val::zero(c.ty));
            for src in &srcs {
                derived_by_src.entry(src.clone()).or_default().push(c.id.clone());
            }
        } else if let Some(ref init_val) = c.init {
            cells.insert(c.id.clone(), init_val.clone());
        }
    }

    let derived_order = topo_order(&derived_from, &derived_sources);

    // Evaluate derived cells in topological order
    for cid in &derived_order {
        if let Some(from) = derived_from.get(cid) {
            cells.insert(cid.clone(), eval(from, &cells));
        }
    }

    let mut kinds: HashMap<NodeId, NodeKind> = HashMap::new();
    let mut paths: HashMap<NodeId, String> = HashMap::new();
    let mut slots: HashMap<String, String> = HashMap::new();
    seed(&app.root, "root", &mut kinds, &mut paths, &mut slots);

    let order: Vec<usize> = (0..app.edges.len()).collect();
    let mut by_cell: HashMap<CellId, Vec<usize>> = HashMap::new();
    for (i, e) in app.edges.iter().enumerate() {
        if let Source::Cell(src) = &e.src {
            by_cell.entry(src.clone()).or_default().push(i);
        }
    }

    let mut rt = Rt {
        app: app.clone(),
        cell_ty,
        cells,
        slots,
        kinds,
        paths,
        by_cell,
        order,
        derived_from,
        derived_sources,
        derived_by_src,
        derived_order,
    };

    // Fire all edges initially
    let all: HashMap<usize, bool> = (0..app.edges.len()).map(|i| (i, true)).collect();
    run(&mut rt, &all);
    rt
}

/// Pulse applies writes and returns a new snapshot. Never mutates rt.
pub fn pulse(rt: &Rt, writes: &[Write]) -> Result<Rt, Refusal> {
    // Validate writes
    for (i, w) in writes.iter().enumerate() {
        let held = rt.cell_ty.get(&w.cell).ok_or_else(|| Refusal {
            gate: Gate::Graph,
            path: format!("writes[{}].cell", i),
            msg: format!("no cell named {:?}", w.cell),
        })?;
        if w.val.ty_of() != *held {
            return Err(Refusal {
                gate: Gate::Graph,
                path: format!("writes[{}].val", i),
                msg: format!("cell {:?} is {}, the write holds {}", w.cell, held, w.val.ty_of()),
            });
        }
        if rt.derived_from.contains_key(&w.cell) {
            return Err(Refusal {
                gate: Gate::Graph,
                path: format!("writes[{}].cell", i),
                msg: format!("cell {:?} is derived, only its sources may be written", w.cell),
            });
        }
    }

    let mut next = rt.clone();
    let mut changed: HashMap<CellId, bool> = HashMap::new();
    let mut touched: HashMap<usize, bool> = HashMap::new();

    for w in writes {
        next.cells.insert(w.cell.clone(), w.val.clone());
        changed.insert(w.cell.clone(), true);
        if let Some(edges) = next.by_cell.get(&w.cell) {
            for &i in edges {
                touched.insert(i, true);
            }
        }
    }

    // Re-evaluate derived cells whose sources changed, in topological order
    for cid in &next.derived_order {
        let dirty = next.derived_sources.get(cid).map(|srcs| {
            srcs.iter().any(|s| changed.get(s).copied().unwrap_or(false))
        }).unwrap_or(false);

        if !dirty { continue; }

        if let Some(from) = next.derived_from.get(cid) {
            let before = next.cells.get(cid).cloned().unwrap_or(Val::Str(String::new()));
            let after = eval(from, &next.cells);
            if !eq_val(&before, &after) {
                next.cells.insert(cid.clone(), after);
                changed.insert(cid.clone(), true);
                if let Some(edges) = next.by_cell.get(cid) {
                    for &i in edges {
                        touched.insert(i, true);
                    }
                }
            }
        }
    }

    run(&mut next, &touched);
    Ok(next)
}

/// Press handles a button press: read the action off the node, turn it into writes, one pulse.
pub fn press(rt: &Rt, id: &str) -> Result<Rt, Refusal> {
    let k = rt.kinds.get(id).ok_or_else(|| Refusal {
        gate: Gate::Graph,
        path: "press.id".into(),
        msg: format!("no node named {:?}", id),
    })?;

    if *k != NodeKind::Button {
        return Err(Refusal {
            gate: Gate::Graph,
            path: rt.paths.get(id).cloned().unwrap_or_default(),
            msg: format!("{:?} is a {:?} node; only buttons press", id, k),
        });
    }

    let node = find_node(&rt.app.root, id).ok_or_else(|| Refusal {
        gate: Gate::Graph,
        path: "press.id".into(),
        msg: format!("node {:?} not found", id),
    })?;

    let writes = write_action(rt, &node.kind_data.button().unwrap().act);
    pulse(rt, &writes)
}

/// Edit handles an input edit: write the string into the bound cell, one pulse.
pub fn edit(rt: &Rt, id: &str, text: &str) -> Result<Rt, Refusal> {
    let k = rt.kinds.get(id).ok_or_else(|| Refusal {
        gate: Gate::Graph,
        path: "edit.id".into(),
        msg: format!("no node named {:?}", id),
    })?;

    if *k != NodeKind::Input {
        return Err(Refusal {
            gate: Gate::Graph,
            path: rt.paths.get(id).cloned().unwrap_or_default(),
            msg: format!("{:?} is a {:?} node; only inputs edit", id, k),
        });
    }

    let node = find_node(&rt.app.root, id).ok_or_else(|| Refusal {
        gate: Gate::Graph,
        path: "edit.id".into(),
        msg: format!("node {:?} not found", id),
    })?;

    let cell = &node.kind_data.input().unwrap().cell;
    pulse(rt, &[Write { cell: cell.clone(), val: Val::Str(text.to_string()) }])
}

/// Fold turns the runtime back into a document.
pub fn fold(rt: &Rt) -> App {
    let cells: Vec<Cell> = rt.app.cells.iter().map(|c| {
        let v = rt.cells.get(&c.id).cloned().unwrap_or(Val::zero(c.ty));
        Cell { id: c.id.clone(), ty: c.ty, init: Some(v), from: None }
    }).collect();

    let root = fold_kind(rt, &rt.app.root);
    App {
        v: rt.app.v,
        cells,
        edges: vec![],
        root,
        clock: rt.app.clock.clone(),
    }
}

// ---- internal helpers ----

fn seed(n: &Node, path: &str, kinds: &mut HashMap<NodeId, NodeKind>, paths: &mut HashMap<NodeId, String>, slots: &mut HashMap<String, String>) {
    kinds.insert(n.id.clone(), n.kind);
    paths.insert(n.id.clone(), path.to_string());

    match &n.kind_data {
        NodeKindData::Stack(s) => {
            for (i, k) in s.kids.iter().enumerate() {
                seed_entry(k, &format!("{}.kids[{}]", path, i), kinds, paths, slots);
            }
        }
        NodeKindData::Each(e) => {
            for (i, k) in e.kids.iter().enumerate() {
                seed_entry(k, &format!("{}.kids[{}]", path, i), kinds, paths, slots);
            }
        }
        NodeKindData::Grid(g) => {
            for (i, k) in g.kids.iter().enumerate() {
                seed_entry(k, &format!("{}.kids[{}]", path, i), kinds, paths, slots);
            }
        }
        NodeKindData::Screen(s) => {
            for (i, k) in s.kids.iter().enumerate() {
                seed_entry(k, &format!("{}.kids[{}]", path, i), kinds, paths, slots);
            }
        }
        NodeKindData::Text(t) => {
            slots.insert(seat(&n.id, Slot::Text), t.content.clone());
        }
        NodeKindData::Button(b) => {
            slots.insert(seat(&n.id, Slot::Label), b.label.clone());
        }
        _ => {}
    }
}

fn seed_entry(e: &ChildEntry, path: &str, kinds: &mut HashMap<NodeId, NodeKind>, paths: &mut HashMap<NodeId, String>, slots: &mut HashMap<String, String>) {
    kinds.insert(e.id.clone(), e.kind);
    paths.insert(e.id.clone(), path.to_string());

    match &e.kind_data {
        NodeKindData::Stack(s) => {
            for (i, k) in s.kids.iter().enumerate() {
                seed_entry(k, &format!("{}.kids[{}]", path, i), kinds, paths, slots);
            }
        }
        NodeKindData::Each(ea) => {
            for (i, k) in ea.kids.iter().enumerate() {
                seed_entry(k, &format!("{}.kids[{}]", path, i), kinds, paths, slots);
            }
        }
        NodeKindData::Grid(g) => {
            for (i, k) in g.kids.iter().enumerate() {
                seed_entry(k, &format!("{}.kids[{}]", path, i), kinds, paths, slots);
            }
        }
        NodeKindData::Screen(s) => {
            for (i, k) in s.kids.iter().enumerate() {
                seed_entry(k, &format!("{}.kids[{}]", path, i), kinds, paths, slots);
            }
        }
        NodeKindData::Text(t) => {
            slots.insert(seat(&e.id, Slot::Text), t.content.clone());
        }
        NodeKindData::Button(b) => {
            slots.insert(seat(&e.id, Slot::Label), b.label.clone());
        }
        _ => {}
    }
}

fn run(rt: &mut Rt, touched: &HashMap<usize, bool>) {
    for &i in &rt.order {
        if !touched.get(&i).copied().unwrap_or(false) { continue; }
        let e = &rt.app.edges[i];
        if let Source::Cell(src) = &e.src {
            if let Some(val) = rt.cells.get(src) {
                rt.slots.insert(seat(&e.dst, e.slot), lam(&e.fn_def, val));
            }
        }
    }
}

fn write_action(rt: &Rt, act: &ActionData) -> Vec<Write> {
    match act {
        ActionData::Set(s) => vec![Write { cell: s.cell.clone(), val: s.to.clone() }],
        ActionData::Incr(incr) => {
            if let Some(Val::Int(n)) = rt.cells.get(&incr.cell) {
                vec![Write { cell: incr.cell.clone(), val: Val::Int(n + 1) }]
            } else {
                vec![]
            }
        }
        ActionData::Toggle(t) => {
            if let Some(Val::Bool(b)) = rt.cells.get(&t.path.root) {
                vec![Write { cell: t.path.root.clone(), val: Val::Bool(!b) }]
            } else {
                vec![]
            }
        }
        _ => vec![],
    }
}

fn fold_kind(rt: &Rt, n: &Node) -> Node {
    match &n.kind_data {
        NodeKindData::Text(_) => {
            let content = rt.slots.get(&seat(&n.id, Slot::Text)).cloned().unwrap_or_default();
            Node { id: n.id.clone(), kind: NodeKind::Text, kind_data: NodeKindData::Text(NodeText { content }), style: n.style.clone(), role: n.role }
        }
        NodeKindData::Button(b) => {
            let label = rt.slots.get(&seat(&n.id, Slot::Label)).cloned().unwrap_or_default();
            Node { id: n.id.clone(), kind: NodeKind::Button, kind_data: NodeKindData::Button(NodeButton { label, act: b.act.clone() }), style: n.style.clone(), role: n.role }
        }
        NodeKindData::Input(_) => n.clone(),
        NodeKindData::Stack(s) => {
            let kids: Vec<ChildEntry> = s.kids.iter().map(|k| fold_entry(rt, k)).collect();
            Node { id: n.id.clone(), kind: NodeKind::Stack, kind_data: NodeKindData::Stack(NodeStack { dir: s.dir, gap: s.gap, kids }), style: n.style.clone(), role: n.role }
        }
        NodeKindData::Grid(g) => {
            let kids: Vec<ChildEntry> = g.kids.iter().map(|k| fold_entry(rt, k)).collect();
            Node { id: n.id.clone(), kind: NodeKind::Grid, kind_data: NodeKindData::Grid(NodeGrid { cols: g.cols, gap: g.gap, kids }), style: n.style.clone(), role: n.role }
        }
        NodeKindData::Screen(s) => {
            let kids: Vec<ChildEntry> = s.kids.iter().map(|k| fold_entry(rt, k)).collect();
            Node { id: n.id.clone(), kind: NodeKind::Screen, kind_data: NodeKindData::Screen(NodeScreen { at: s.at.clone(), kids }), style: n.style.clone(), role: n.role }
        }
        _ => n.clone(),
    }
}

fn fold_entry(rt: &Rt, e: &ChildEntry) -> ChildEntry {
    let folded = fold_kind(rt, &Node { id: e.id.clone(), kind: e.kind, kind_data: e.kind_data.clone(), style: e.style.clone(), role: e.role });
    ChildEntry { id: e.id.clone(), pos: e.pos.clone(), kind: e.kind, kind_data: folded.kind_data, style: e.style.clone(), role: e.role }
}

// ---- topological order (Kahn's algorithm) ----

fn topo_order(derived_from: &HashMap<CellId, Expr>, derived_sources: &HashMap<CellId, Vec<CellId>>) -> Vec<CellId> {
    let mut in_degree: HashMap<&CellId, usize> = HashMap::new();
    for cid in derived_from.keys() {
        let degree = derived_sources.get(cid).map(|srcs| {
            srcs.iter().filter(|s| derived_from.contains_key(*s)).count()
        }).unwrap_or(0);
        in_degree.insert(cid, degree);
    }

    let mut queue: Vec<&CellId> = in_degree.iter()
        .filter(|(_, d)| **d == 0)
        .map(|(k, _)| *k)
        .collect();

    let mut order = Vec::new();
    let mut i = 0;
    while i < queue.len() {
        let cid = queue[i];
        i += 1;
        order.push(cid.clone());

        for (other, srcs) in derived_sources {
            if !derived_from.contains_key(other) { continue; }
            let depends_on = srcs.iter().any(|s| s == cid);
            if depends_on {
                if let Some(deg) = in_degree.get_mut(other) {
                    if *deg > 0 {
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push(other);
                        }
                    }
                }
            }
        }
    }
    order
}

fn expr_cell_ids(x: &Expr) -> Vec<CellId> {
    match x {
        Expr::Cell(cid) => vec![cid.clone()],
        Expr::Bin(bin) => {
            let mut v = expr_cell_ids(&bin.l);
            v.extend(expr_cell_ids(&bin.r));
            v
        }
        Expr::Fn(ef) => expr_cell_ids(&ef.of),
        _ => vec![],
    }
}

fn eq_val(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Int(a), Val::Int(b)) => a == b,
        (Val::Str(a), Val::Str(b)) => a == b,
        (Val::Bool(a), Val::Bool(b)) => a == b,
        _ => false,
    }
}

fn find_node(n: &Node, id: &str) -> Option<Node> {
    if n.id == id { return Some(n.clone()); }
    match &n.kind_data {
        NodeKindData::Stack(s) => {
            for k in &s.kids {
                if let Some(found) = find_entry(k, id) { return Some(found); }
            }
        }
        NodeKindData::Each(e) => {
            for k in &e.kids {
                if let Some(found) = find_entry(k, id) { return Some(found); }
            }
        }
        NodeKindData::Grid(g) => {
            for k in &g.kids {
                if let Some(found) = find_entry(k, id) { return Some(found); }
            }
        }
        NodeKindData::Screen(s) => {
            for k in &s.kids {
                if let Some(found) = find_entry(k, id) { return Some(found); }
            }
        }
        _ => {}
    }
    None
}

fn find_entry(e: &ChildEntry, id: &str) -> Option<Node> {
    if e.id == id {
        return Some(Node { id: e.id.clone(), kind: e.kind, kind_data: e.kind_data.clone(), style: e.style.clone(), role: e.role });
    }
    match &e.kind_data {
        NodeKindData::Stack(s) => {
            for k in &s.kids {
                if let Some(found) = find_entry(k, id) { return Some(found); }
            }
        }
        NodeKindData::Each(ea) => {
            for k in &ea.kids {
                if let Some(found) = find_entry(k, id) { return Some(found); }
            }
        }
        NodeKindData::Grid(g) => {
            for k in &g.kids {
                if let Some(found) = find_entry(k, id) { return Some(found); }
            }
        }
        NodeKindData::Screen(s) => {
            for k in &s.kids {
                if let Some(found) = find_entry(k, id) { return Some(found); }
            }
        }
        _ => {}
    }
    None
}
