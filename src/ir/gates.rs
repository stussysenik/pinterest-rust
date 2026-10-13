// G2 Graph Gate: meaning. Declared once, references resolved, every edge typed
// at both ends, at most one writer per slot, no cycles among derived cells,
// actions type-checked. Returns nil when the app is valid. Gate 1 proved the
// shape; gate 2 proves the shape means something.

use std::collections::{HashMap, HashSet};
use super::*;

pub fn check_app(app: &App) -> Option<Refusal> {
    let mut cell_ty: HashMap<&str, Ty> = HashMap::new();
    let mut derived: HashSet<&str> = HashSet::new();

    // Cell table + init/type agreement
    for (i, c) in app.cells.iter().enumerate() {
        if cell_ty.contains_key(c.id.as_str()) {
            return Some(Refusal {
                gate: Gate::Graph,
                path: format!("cells[{}].id", i),
                msg: format!("cell {:?} is already declared", c.id),
            });
        }
        if let Some(ref init) = c.init {
            if init.ty_of() != c.ty {
                return Some(Refusal {
                    gate: Gate::Graph,
                    path: format!("cells[{}].init", i),
                    msg: format!("cell {:?} is {}, init holds {}", c.id, c.ty, init.ty_of()),
                });
            }
        }
        cell_ty.insert(&c.id, c.ty);
    }

    // Derived cells: expression type must match declared type
    for (i, c) in app.cells.iter().enumerate() {
        if let Some(ref from) = c.from {
            derived.insert(&c.id);
            match expr_ty(from, &cell_ty) {
                Ok(Some(got)) => {
                    if got != c.ty {
                        return Some(Refusal {
                            gate: Gate::Graph,
                            path: format!("cells[{}].from", i),
                            msg: format!("cell {:?} is {}, expression yields {}", c.id, c.ty, got),
                        });
                    }
                }
                Ok(None) => {} // row-dependent, can't check
                Err(ref refusal) => {
                    let mut r = refusal.clone();
                    r.path = format!("cells[{}].from", i) + &r.path;
                    return Some(r);
                }
            }
        }
    }

    // Cycle detection among derived cells
    if let Some(refusal) = check_cycle(&derived, &app.cells) {
        return Some(refusal);
    }

    // Clock must be an int cell
    if let Some(ref clock) = app.clock {
        match cell_ty.get(clock.as_str()) {
            None => return Some(Refusal {
                gate: Gate::Graph,
                path: "clock".into(),
                msg: format!("no cell named {:?}", clock),
            }),
            Some(ty) if *ty != Ty::Int => return Some(Refusal {
                gate: Gate::Graph,
                path: "clock".into(),
                msg: format!("cell {:?} is {}, the clock wants int", clock, ty),
            }),
            _ => {}
        }
    }

    // Index node kinds + field-source scope
    let mut kinds: HashMap<&str, NodeKind> = HashMap::new();
    index_node(&app.root, &mut kinds);

    let mut in_each: HashSet<&str> = HashSet::new();
    index_inside_each(&app.root, &mut in_each, false);

    // Edges: typing + one-writer-per-slot
    let mut writer: HashSet<String> = HashSet::new();
    for (i, e) in app.edges.iter().enumerate() {
        let p = format!("edges[{}]", i);

        if !kinds.contains_key(e.dst.as_str()) {
            return Some(Refusal {
                gate: Gate::Graph,
                path: format!("{}.dst", p),
                msg: format!("no node named {:?}", e.dst),
            });
        }

        match &e.src {
            Source::Cell(src_id) => {
                match cell_ty.get(src_id.as_str()) {
                    None => return Some(Refusal {
                        gate: Gate::Graph,
                        path: format!("{}.src", p),
                        msg: format!("no cell named {:?}", src_id),
                    }),
                    Some(held) => {
                        match check_fn(&e.fn_def, *held) {
                            Ok(out) => {
                                if out != slot_ty(e.slot) {
                                    return Some(Refusal {
                                        gate: Gate::Graph,
                                        path: format!("{}.slot", p),
                                        msg: format!("{:?} yields {}, slot {} wants {}", e.fn_def.kind, out, e.slot, slot_ty(e.slot)),
                                    });
                                }
                            }
                            Err(msg) => return Some(Refusal {
                                gate: Gate::Graph,
                                path: format!("{}.fn", p),
                                msg,
                            }),
                        }
                    }
                }
            }
            Source::Field(_) => {
                if !in_each.contains(e.dst.as_str()) {
                    return Some(Refusal {
                        gate: Gate::Graph,
                        path: format!("{}.src", p),
                        msg: format!("field source has no enclosing each"),
                    });
                }
            }
        }

        let k = kinds[e.dst.as_str()];
        if !owns_slot(k, e.slot) {
            return Some(Refusal {
                gate: Gate::Graph,
                path: format!("{}.slot", p),
                msg: format!("slot {} belongs to a {:?} node, node {:?} has kind {}", e.slot, slot_owner(e.slot), e.dst, k),
            });
        }

        let seat = format!("{}\t{}", e.dst, e.slot);
        if writer.contains(&seat) {
            return Some(Refusal {
                gate: Gate::Graph,
                path: p,
                msg: format!("slot {} of node {:?} already has a writer", e.slot, e.dst),
            });
        }
        writer.insert(seat);
    }

    // Tree: duplicate ids, input/each/image rules, action types, style applicability
    let mut seen: HashSet<&str> = HashSet::new();
    check_node(&app.root, "root", &mut seen, &cell_ty, &derived)
}

// ---- type-checking primitives ----

fn check_fn(f: &FnDef, inn: Ty) -> Result<Ty, String> {
    match f.kind {
        FnKind::IdStr => {
            if inn != Ty::Str { return Err(format!("id-str wants str, found {}", inn)); }
            Ok(Ty::Str)
        }
        FnKind::Upper => {
            if inn != Ty::Str { return Err(format!("upper wants str, found {}", inn)); }
            Ok(Ty::Str)
        }
        FnKind::ShowInt => {
            if inn != Ty::Int { return Err(format!("show-int wants int, found {}", inn)); }
            Ok(Ty::Str)
        }
        FnKind::ShowBool => {
            if inn != Ty::Bool { return Err(format!("show-bool wants bool, found {}", inn)); }
            Ok(Ty::Str)
        }
        FnKind::ReadInt => {
            if inn != Ty::Str { return Err(format!("read-int wants str, found {}", inn)); }
            Ok(Ty::Int)
        }
        FnKind::Count => Ok(Ty::Int),
        FnKind::Project | FnKind::Sort => Ok(inn),
        FnKind::Filter => Ok(inn),
    }
}

fn expr_ty(x: &Expr, cell_ty: &HashMap<&str, Ty>) -> Result<Option<Ty>, Refusal> {
    match x {
        Expr::Lit(v) => Ok(Some(v.ty_of())),
        Expr::Cell(cid) => {
            match cell_ty.get(cid.as_str()) {
                Some(ty) => Ok(Some(*ty)),
                None => Err(Refusal {
                    gate: Gate::Graph,
                    path: String::new(),
                    msg: format!("no cell named {:?}", cid),
                }),
            }
        }
        Expr::Field(_) => Ok(None), // row-dependent
        Expr::Bin(bin) => {
            let lt = expr_ty(&bin.l, cell_ty)?;
            let rt = expr_ty(&bin.r, cell_ty)?;
            match (lt, rt) {
                (Some(lt), Some(rt)) => {
                    match bin.op {
                        Bin::Add => {
                            if lt == Ty::Str && rt == Ty::Str { Ok(Some(Ty::Str)) }
                            else if lt == Ty::Int && rt == Ty::Int { Ok(Some(Ty::Int)) }
                            else { Err(Refusal { gate: Gate::Graph, path: String::new(), msg: format!("+ wants two ints or two strs, left {}, right {}", lt, rt) }) }
                        }
                        Bin::Sub | Bin::Mul | Bin::Div | Bin::Mod => {
                            if lt == Ty::Int && rt == Ty::Int { Ok(Some(Ty::Int)) }
                            else { Err(Refusal { gate: Gate::Graph, path: String::new(), msg: format!("{} wants two ints, left {}, right {}", bin.op, lt, rt) }) }
                        }
                    }
                }
                _ => Ok(None),
            }
        }
        Expr::Fn(ef) => {
            let inn = expr_ty(&ef.of, cell_ty)?;
            match inn {
                Some(inn) => {
                    match check_fn(&ef.fn_def, inn) {
                        Ok(out) => Ok(Some(out)),
                        Err(msg) => Err(Refusal { gate: Gate::Graph, path: String::new(), msg }),
                    }
                }
                None => Ok(None),
            }
        }
    }
}

// ---- cycle detection ----

fn check_cycle(_derived: &HashSet<&str>, cells: &[Cell]) -> Option<Refusal> {
    let mut deps: HashMap<String, Vec<String>> = HashMap::new();
    for c in cells {
        if let Some(ref from) = c.from {
            let cells: Vec<String> = expr_cells(from).into_iter().map(|s| s.to_string()).collect();
            deps.insert(c.id.clone(), cells);
        }
    }

    for c in cells {
        if c.from.is_none() { continue; }
        let mut gray: HashSet<String> = HashSet::new();
        if let Some(ring) = visit_cycle(&c.id, &deps, &mut gray, &[]) {
            return Some(Refusal {
                gate: Gate::Graph,
                path: format!("cells[{}].from", cell_index(cells, &c.id).unwrap_or(0)),
                msg: format!("cell {:?} would form a cycle: {}", c.id, ring.join(" -> ")),
            });
        }
    }
    None
}

fn visit_cycle(id: &str, deps: &HashMap<String, Vec<String>>, gray: &mut HashSet<String>, path: &[String]) -> Option<Vec<String>> {
    gray.insert(id.to_string());
    let mut new_path: Vec<String> = path.to_vec();
    new_path.push(id.to_string());

    if let Some(children) = deps.get(id) {
        for ch in children {
            if !deps.contains_key(ch) { continue; }
            if gray.contains(ch) {
                new_path.push(ch.to_string());
                return Some(new_path);
            }
            if let Some(ring) = visit_cycle(ch, deps, gray, &new_path) {
                return Some(ring);
            }
        }
    }
    gray.remove(id);
    None
}

fn expr_cells(x: &Expr) -> Vec<&str> {
    match x {
        Expr::Cell(cid) => vec![cid.as_str()],
        Expr::Bin(bin) => {
            let mut v = expr_cells(&bin.l);
            v.extend(expr_cells(&bin.r));
            v
        }
        Expr::Fn(ef) => expr_cells(&ef.of),
        _ => vec![],
    }
}

fn cell_index(cells: &[Cell], id: &str) -> Option<usize> {
    cells.iter().position(|c| c.id == id)
}

// ---- node indexing + tree checks ----

fn index_node<'a>(n: &'a Node, kinds: &mut HashMap<&'a str, NodeKind>) {
    kinds.insert(&n.id, n.kind);
    match &n.kind_data {
        NodeKindData::Stack(s) => {
            for k in &s.kids { index_entry(k, kinds); }
        }
        NodeKindData::Each(e) => {
            for k in &e.kids { index_entry(k, kinds); }
        }
        NodeKindData::Grid(g) => {
            for k in &g.kids { index_entry(k, kinds); }
        }
        NodeKindData::Screen(s) => {
            for k in &s.kids { index_entry(k, kinds); }
        }
        _ => {}
    }
}

fn index_entry<'a>(e: &'a ChildEntry, kinds: &mut HashMap<&'a str, NodeKind>) {
    kinds.insert(&e.id, e.kind);
    match &e.kind_data {
        NodeKindData::Stack(s) => {
            for k in &s.kids { index_entry(k, kinds); }
        }
        NodeKindData::Each(ea) => {
            for k in &ea.kids { index_entry(k, kinds); }
        }
        NodeKindData::Grid(g) => {
            for k in &g.kids { index_entry(k, kinds); }
        }
        NodeKindData::Screen(s) => {
            for k in &s.kids { index_entry(k, kinds); }
        }
        _ => {}
    }
}

fn index_inside_each<'a>(n: &'a Node, in_each: &mut HashSet<&'a str>, inside: bool) {
    if inside { in_each.insert(&n.id); }
    match &n.kind_data {
        NodeKindData::Stack(s) => {
            for k in &s.kids { index_inside_each_entry(k, in_each, inside); }
        }
        NodeKindData::Each(e) => {
            for k in &e.kids { index_inside_each_entry(k, in_each, true); }
        }
        NodeKindData::Grid(g) => {
            for k in &g.kids { index_inside_each_entry(k, in_each, inside); }
        }
        NodeKindData::Screen(s) => {
            for k in &s.kids { index_inside_each_entry(k, in_each, inside); }
        }
        _ => {}
    }
}

fn index_inside_each_entry<'a>(e: &'a ChildEntry, in_each: &mut HashSet<&'a str>, inside: bool) {
    if inside { in_each.insert(&e.id); }
    match &e.kind_data {
        NodeKindData::Stack(s) => {
            for k in &s.kids { index_inside_each_entry(k, in_each, inside); }
        }
        NodeKindData::Each(ea) => {
            for k in &ea.kids { index_inside_each_entry(k, in_each, true); }
        }
        NodeKindData::Grid(g) => {
            for k in &g.kids { index_inside_each_entry(k, in_each, inside); }
        }
        NodeKindData::Screen(s) => {
            for k in &s.kids { index_inside_each_entry(k, in_each, inside); }
        }
        _ => {}
    }
}

fn check_node<'a>(n: &'a Node, path: &str, seen: &mut HashSet<&'a str>, cell_ty: &HashMap<&str, Ty>, derived: &HashSet<&str>) -> Option<Refusal> {
    if seen.contains(n.id.as_str()) {
        return Some(Refusal {
            gate: Gate::Graph,
            path: format!("{}.id", path),
            msg: format!("node {:?} is already declared", n.id),
        });
    }
    seen.insert(&n.id);

    match &n.kind_data {
        NodeKindData::Stack(s) => {
            for (i, k) in s.kids.iter().enumerate() {
                if let Some(r) = check_entry(k, &format!("{}.kids[{}]", path, i), seen, cell_ty, derived) {
                    return Some(r);
                }
            }
        }
        NodeKindData::Button(b) => {
            if let Some(r) = act_types(&b.act, path, cell_ty, derived) {
                return Some(r);
            }
        }
        NodeKindData::Input(inp) => {
            if !cell_ty.contains_key(inp.cell.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.cell", path), msg: format!("no cell named {:?}", inp.cell) });
            }
            if derived.contains(inp.cell.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.cell", path), msg: format!("cell {:?} is derived, inputs need an authored cell", inp.cell) });
            }
            if cell_ty[inp.cell.as_str()] != Ty::Str {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.cell", path), msg: format!("input binds cell {:?} which is {}, inputs need str", inp.cell, cell_ty[inp.cell.as_str()]) });
            }
        }
        NodeKindData::Each(e) => {
            if !cell_ty.contains_key(e.src.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.src", path), msg: format!("no cell named {:?}", e.src) });
            }
            for (i, k) in e.kids.iter().enumerate() {
                if let Some(r) = check_entry(k, &format!("{}.kids[{}]", path, i), seen, cell_ty, derived) {
                    return Some(r);
                }
            }
        }
        NodeKindData::Img(img) => {
            if img.alt.is_empty() {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.alt", path), msg: format!("image {:?} has no alt", n.id) });
            }
        }
        NodeKindData::Grid(g) => {
            for (i, k) in g.kids.iter().enumerate() {
                if let Some(r) = check_entry(k, &format!("{}.kids[{}]", path, i), seen, cell_ty, derived) {
                    return Some(r);
                }
            }
        }
        NodeKindData::Screen(s) => {
            for (i, k) in s.kids.iter().enumerate() {
                if let Some(r) = check_entry(k, &format!("{}.kids[{}]", path, i), seen, cell_ty, derived) {
                    return Some(r);
                }
            }
        }
        _ => {}
    }

    style_applies(n.kind, &n.style, path)
}

fn check_entry<'a>(e: &'a ChildEntry, path: &str, seen: &mut HashSet<&'a str>, cell_ty: &HashMap<&str, Ty>, derived: &HashSet<&str>) -> Option<Refusal> {
    if seen.contains(e.id.as_str()) {
        return Some(Refusal {
            gate: Gate::Graph,
            path: format!("{}.id", path),
            msg: format!("node {:?} is already declared", e.id),
        });
    }
    seen.insert(&e.id);

    match &e.kind_data {
        NodeKindData::Stack(s) => {
            for (i, k) in s.kids.iter().enumerate() {
                if let Some(r) = check_entry(k, &format!("{}.kids[{}]", path, i), seen, cell_ty, derived) {
                    return Some(r);
                }
            }
        }
        NodeKindData::Button(b) => {
            if let Some(r) = act_types(&b.act, path, cell_ty, derived) {
                return Some(r);
            }
        }
        NodeKindData::Input(inp) => {
            if !cell_ty.contains_key(inp.cell.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.cell", path), msg: format!("no cell named {:?}", inp.cell) });
            }
            if derived.contains(inp.cell.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.cell", path), msg: format!("cell {:?} is derived", inp.cell) });
            }
            if cell_ty[inp.cell.as_str()] != Ty::Str {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.cell", path), msg: format!("input binds {:?} which is {}, need str", inp.cell, cell_ty[inp.cell.as_str()]) });
            }
        }
        NodeKindData::Each(ea) => {
            if !cell_ty.contains_key(ea.src.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.src", path), msg: format!("no cell named {:?}", ea.src) });
            }
            for (i, k) in ea.kids.iter().enumerate() {
                if let Some(r) = check_entry(k, &format!("{}.kids[{}]", path, i), seen, cell_ty, derived) {
                    return Some(r);
                }
            }
        }
        NodeKindData::Img(img) => {
            if img.alt.is_empty() {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.alt", path), msg: format!("image {:?} has no alt", e.id) });
            }
        }
        NodeKindData::Grid(g) => {
            for (i, k) in g.kids.iter().enumerate() {
                if let Some(r) = check_entry(k, &format!("{}.kids[{}]", path, i), seen, cell_ty, derived) {
                    return Some(r);
                }
            }
        }
        NodeKindData::Screen(s) => {
            for (i, k) in s.kids.iter().enumerate() {
                if let Some(r) = check_entry(k, &format!("{}.kids[{}]", path, i), seen, cell_ty, derived) {
                    return Some(r);
                }
            }
        }
        _ => {}
    }

    style_applies(e.kind, &e.style, path)
}

// ---- action type-checking ----

fn act_types(act: &ActionData, path: &str, cell_ty: &HashMap<&str, Ty>, derived: &HashSet<&str>) -> Option<Refusal> {
    match act {
        ActionData::Set(s) => check_act_cell(&s.cell, &s.to, path, cell_ty, derived),
        ActionData::Incr(incr) => {
            if !cell_ty.contains_key(incr.cell.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.cell", path), msg: format!("no cell named {:?}", incr.cell) });
            }
            if derived.contains(incr.cell.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.cell", path), msg: format!("cell {:?} is derived", incr.cell) });
            }
            if cell_ty[incr.cell.as_str()] != Ty::Int {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.cell", path), msg: format!("incr needs int, {:?} is {}", incr.cell, cell_ty[incr.cell.as_str()]) });
            }
            None
        }
        ActionData::Toggle(t) => {
            let c = &t.path.root;
            if !cell_ty.contains_key(c.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.cell", path), msg: format!("no cell named {:?}", c) });
            }
            if derived.contains(c.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.cell", path), msg: format!("cell {:?} is derived", c) });
            }
            if cell_ty[c.as_str()] != Ty::Bool {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.cell", path), msg: format!("toggle needs bool, {:?} is {}", c, cell_ty[c.as_str()]) });
            }
            None
        }
        ActionData::Append(app) => {
            if !cell_ty.contains_key(app.list.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.list", path), msg: format!("no cell named {:?}", app.list) });
            }
            if !cell_ty.contains_key(app.seq.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.seq", path), msg: format!("no cell named {:?}", app.seq) });
            }
            if cell_ty[app.seq.as_str()] != Ty::Int {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.seq", path), msg: format!("append counts with int, {:?} is {}", app.seq, cell_ty[app.seq.as_str()]) });
            }
            None
        }
        ActionData::Drop(d) => {
            if !cell_ty.contains_key(d.list.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.list", path), msg: format!("no cell named {:?}", d.list) });
            }
            None
        }
        ActionData::Move(m) => {
            if !cell_ty.contains_key(m.from.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.from", path), msg: format!("no cell named {:?}", m.from) });
            }
            if !cell_ty.contains_key(m.to.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.to", path), msg: format!("no cell named {:?}", m.to) });
            }
            None
        }
        ActionData::Patch(p) => {
            if !cell_ty.contains_key(p.path.root.as_str()) {
                return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.path", path), msg: format!("no cell named {:?}", p.path.root) });
            }
            None
        }
    }
}

fn check_act_cell(c: &str, to: &Val, path: &str, cell_ty: &HashMap<&str, Ty>, derived: &HashSet<&str>) -> Option<Refusal> {
    if !cell_ty.contains_key(c) {
        return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.cell", path), msg: format!("no cell named {:?}", c) });
    }
    if derived.contains(c) {
        return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.cell", path), msg: format!("cell {:?} is derived", c) });
    }
    if to.ty_of() != cell_ty[c] {
        return Some(Refusal { gate: Gate::Graph, path: format!("{}.act.to", path), msg: format!("cell {:?} is {}, to holds {}", c, cell_ty[c], to.ty_of()) });
    }
    None
}

// ---- style applicability ----

fn style_applies(k: NodeKind, s: &Style, path: &str) -> Option<Refusal> {
    let text_bearer = matches!(k, NodeKind::Text | NodeKind::Button | NodeKind::Input);
    let interactive = matches!(k, NodeKind::Button | NodeKind::Input);

    if s.fg.is_some() && !text_bearer {
        return Some(Refusal { gate: Gate::Graph, path: format!("{}.style.fg", path), msg: format!("a {} bears no type; fg belongs to text-bearing nodes", k) });
    }
    if s.step.is_some() && !text_bearer {
        return Some(Refusal { gate: Gate::Graph, path: format!("{}.style.step", path), msg: format!("a {} bears no type; step belongs to text-bearing nodes", k) });
    }
    if s.motion.is_some() && !interactive {
        return Some(Refusal { gate: Gate::Graph, path: format!("{}.style.motion", path), msg: format!("a {} has no state flips; motion belongs to interactive nodes", k) });
    }
    None
}

// ---- shared helpers ----

fn slot_ty(s: Slot) -> Ty {
    match s {
        Slot::Text | Slot::Label => Ty::Str,
    }
}

fn owns_slot(k: NodeKind, s: Slot) -> bool {
    match s {
        Slot::Text => matches!(k, NodeKind::Text),
        Slot::Label => matches!(k, NodeKind::Button),
    }
}

fn slot_owner(s: Slot) -> &'static str {
    match s {
        Slot::Text => "text",
        Slot::Label => "button",
    }
}
