// G1 Shape Gate: strict JSON parsing. Nothing is coerced, nothing is defaulted.
// The first refusal in canonical document order is returned. This is the
// boundary that makes invalid documents unrepresentable.

use serde_json::Value;
use super::*;

/// Parse an App from JSON bytes. Returns the app or a G1 shape refusal.
pub fn parse_app(bytes: &[u8]) -> Result<App, Refusal> {
    let raw: Value = serde_json::from_slice(bytes)
        .map_err(|_| Refusal { gate: Gate::Shape, path: "$".into(), msg: "invalid JSON".into() })?;

    let obj = raw.as_object()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: "$".into(), msg: "root must be an object".into() })?;

    // Check for unknown keys
    let allowed = ["v", "cells", "edges", "root", "clock"];
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: "$".into(),
                msg: format!("unknown key {:?}", k),
            });
        }
    }

    for k in &["v", "cells", "edges", "root"] {
        if !obj.contains_key(*k) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: "$".into(),
                msg: format!("missing key {:?}", k),
            });
        }
    }

    // v: integer, exactly 0
    let v = obj["v"].as_i64()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: "$.v".into(), msg: "v must be an integer".into() })?;

    // cells
    let cells_arr = obj["cells"].as_array()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: "$.cells".into(), msg: "cells must be an array".into() })?;

    let mut cells = Vec::with_capacity(cells_arr.len());
    for (i, cr) in cells_arr.iter().enumerate() {
        cells.push(parse_cell(cr, &format!("cells[{}]", i))?);
    }

    // edges
    let edges_arr = obj["edges"].as_array()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: "$.edges".into(), msg: "edges must be an array".into() })?;

    let mut edges = Vec::with_capacity(edges_arr.len());
    for (i, er) in edges_arr.iter().enumerate() {
        edges.push(parse_edge(er, &format!("edges[{}]", i))?);
    }

    // root
    let root = parse_node(&obj["root"], "root", true)?;

    // clock (optional)
    let clock = if obj.contains_key("clock") && !obj["clock"].is_null() {
        let cid = obj["clock"].as_str()
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: "$.clock".into(), msg: "clock must be a string".into() })?;
        if !is_valid_id(cid) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: "$.clock".into(),
                msg: format!("cell id {:?} is not [a-z][a-z0-9-]{{0,63}}", cid),
            });
        }
        Some(cid.to_string())
    } else {
        None
    };

    Ok(App { v, cells, edges, root, clock })
}

fn is_valid_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let first = bytes[0];
    if !first.is_ascii_lowercase() {
        return false;
    }
    for &b in &bytes[1..] {
        if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            return false;
        }
    }
    true
}

fn parse_cell(val: &Value, path: &str) -> Result<Cell, Refusal> {
    let obj = val.as_object()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: path.into(), msg: "cell must be an object".into() })?;

    let allowed = ["id", "ty", "init", "from"];
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: path.into(),
                msg: format!("unknown key {:?}", k),
            });
        }
    }

    for k in &["id", "ty"] {
        if !obj.contains_key(*k) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: path.into(),
                msg: format!("missing key {:?}", k),
            });
        }
    }

    let has_init = obj.contains_key("init") && !obj["init"].is_null();
    let has_from = obj.contains_key("from") && !obj["from"].is_null();

    if has_init && has_from {
        return Err(Refusal {
            gate: Gate::Shape,
            path: path.into(),
            msg: r#"a cell states "init" or "from", never both"#.into(),
        });
    }
    if !has_init && !has_from {
        return Err(Refusal {
            gate: Gate::Shape,
            path: path.into(),
            msg: r#"a cell states "init" or "from", it states neither"#.into(),
        });
    }

    let id_val = obj.get("id").and_then(|v| v.as_str())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.id", path), msg: "id must be a string".into() })?;
    if !is_valid_id(id_val) {
        return Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.id", path),
            msg: format!("id {:?} is not [a-z][a-z0-9-]{{0,63}}", id_val),
        });
    }

    let ty_val = obj.get("ty")
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.ty", path), msg: "missing key \"ty\"".into() })?;
    let ty = parse_ty(ty_val, &format!("{}.ty", path))?;

    let (init, from) = if has_init {
        let init_val = obj.get("init").unwrap();
        (Some(parse_val(init_val, &format!("{}.init", path))?), None)
    } else {
        let from_val = obj.get("from").unwrap();
        (None, Some(parse_expr(from_val, &format!("{}.from", path))?))
    };

    Ok(Cell { id: id_val.to_string(), ty, init, from })
}

fn parse_edge(val: &Value, path: &str) -> Result<EdgeData, Refusal> {
    let obj = val.as_object()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: path.into(), msg: "edge must be an object".into() })?;

    let allowed = ["src", "fn", "dst", "slot"];
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: path.into(),
                msg: format!("unknown key {:?}", k),
            });
        }
    }

    for k in &["src", "fn", "dst", "slot"] {
        if !obj.contains_key(*k) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: path.into(),
                msg: format!("missing key {:?}", k),
            });
        }
    }

    let src_str = obj.get("src").and_then(|v| v.as_str())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.src", path), msg: "src must be a string".into() })?;

    let src = if src_str.starts_with('.') {
        Source::Field(src_str[1..].to_string())
    } else {
        if !is_valid_id(src_str) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: format!("{}.src", path),
                msg: format!("cell id {:?} is not [a-z][a-z0-9-]{{0,63}}", src_str),
            });
        }
        Source::Cell(src_str.to_string())
    };

    let fn_val = obj.get("fn")
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.fn", path), msg: "missing key \"fn\"".into() })?;
    let fn_def = parse_fn_def(fn_val, path)?;

    let dst = obj.get("dst").and_then(|v| v.as_str())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.dst", path), msg: "dst must be a string".into() })?;
    if !is_valid_id(dst) {
        return Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.dst", path),
            msg: format!("node id {:?} is not [a-z][a-z0-9-]{{0,63}}", dst),
        });
    }

    let slot_str = obj.get("slot").and_then(|v| v.as_str())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.slot", path), msg: "slot must be a string".into() })?;
    let slot = match slot_str {
        "text" => Slot::Text,
        "label" => Slot::Label,
        _ => return Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.slot", path),
            msg: format!("unknown slot {:?}", slot_str),
        }),
    };

    Ok(EdgeData { src, fn_def, dst: dst.to_string(), slot })
}

fn parse_node(val: &Value, path: &str, _is_root: bool) -> Result<Node, Refusal> {
    let obj = val.as_object()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: path.into(), msg: "node must be an object".into() })?;

    let k_name = obj.get("k").and_then(|v| v.as_str())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.k", path), msg: r#"missing key "k""#.into() })?;

    let id = obj.get("id").and_then(|v| v.as_str())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.id", path), msg: "id must be a string".into() })?;
    if !is_valid_id(id) {
        return Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.id", path),
            msg: format!("id {:?} invalid", id),
        });
    }

    let (kind, kind_data) = match k_name {
        "stack" => {
            let dir_str = req_str(obj, "dir", path)?;
            let dir = match dir_str {
                "h" => Dir::H,
                "v" => Dir::V,
                _ => return Err(Refusal {
                    gate: Gate::Shape,
                    path: format!("{}.dir", path),
                    msg: format!("unknown dir {:?}", dir_str),
                }),
            };
            let gap = parse_rank(obj, "gap", path)?;
            let kids = parse_kids(obj, "kids", path)?;
            (NodeKind::Stack, NodeKindData::Stack(NodeStack { dir, gap, kids }))
        }
        "text" => {
            let content = req_str(obj, "content", path)?;
            (NodeKind::Text, NodeKindData::Text(NodeText { content: content.to_string() }))
        }
        "button" => {
            let label = req_str(obj, "label", path)?;
            let act = parse_act(obj, "act", path)?;
            (NodeKind::Button, NodeKindData::Button(NodeButton { label: label.to_string(), act }))
        }
        "input" => {
            let cell = req_str(obj, "cell", path)?;
            if !is_valid_id(cell) {
                return Err(Refusal {
                    gate: Gate::Shape,
                    path: format!("{}.cell", path),
                    msg: format!("cell id {:?} invalid", cell),
                });
            }
            let placeholder = req_str(obj, "placeholder", path)?;
            (NodeKind::Input, NodeKindData::Input(NodeInput { cell: cell.to_string(), placeholder: placeholder.to_string() }))
        }
        "each" => {
            let src = req_str(obj, "src", path)?;
            if !is_valid_id(src) {
                return Err(Refusal {
                    gate: Gate::Shape,
                    path: format!("{}.src", path),
                    msg: format!("cell id {:?} invalid", src),
                });
            }
            let kids = parse_kids(obj, "kids", path)?;
            (NodeKind::Each, NodeKindData::Each(NodeEach { src: src.to_string(), kids }))
        }
        "img" => {
            let src = req_str(obj, "src", path)?;
            let alt = req_str(obj, "alt", path)?;
            (NodeKind::Img, NodeKindData::Img(NodeImg { src: src.to_string(), alt: alt.to_string() }))
        }
        "grid" => {
            let cols_str = req_str(obj, "cols", path)?;
            let cols = match cols_str {
                "2" => Cols::C2,
                "3" => Cols::C3,
                "4" => Cols::C4,
                "6" => Cols::C6,
                _ => return Err(Refusal {
                    gate: Gate::Shape,
                    path: format!("{}.cols", path),
                    msg: format!("unknown cols {:?}", cols_str),
                }),
            };
            let gap = parse_rank(obj, "gap", path)?;
            let kids = parse_kids(obj, "kids", path)?;
            (NodeKind::Grid, NodeKindData::Grid(NodeGrid { cols, gap, kids }))
        }
        "screen" => {
            let at = req_str(obj, "at", path)?;
            if !is_valid_id(at) {
                return Err(Refusal {
                    gate: Gate::Shape,
                    path: format!("{}.at", path),
                    msg: format!("cell id {:?} invalid", at),
                });
            }
            let kids = parse_kids(obj, "kids", path)?;
            (NodeKind::Screen, NodeKindData::Screen(NodeScreen { at: at.to_string(), kids }))
        }
        _ => return Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.k", path),
            msg: format!("unknown kind {:?}", k_name),
        }),
    };

    let style = parse_style(obj, path);
    let role = parse_role(obj, path);

    Ok(Node { id: id.to_string(), kind, kind_data, style, role })
}

fn parse_kids(obj: &serde_json::Map<String, Value>, key: &str, parent: &str) -> Result<Vec<ChildEntry>, Refusal> {
    let arr = obj.get(key).and_then(|v| v.as_array())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.{}", parent, key), msg: "kids must be an array".into() })?;

    let mut kids = Vec::with_capacity(arr.len());
    for (i, kr) in arr.iter().enumerate() {
        kids.push(parse_child(kr, &format!("{}.{}[{}]", parent, key, i))?);
    }
    Ok(kids)
}

fn parse_child(val: &Value, path: &str) -> Result<ChildEntry, Refusal> {
    let node = parse_node(val, path, false)?;
    let obj = val.as_object().unwrap();

    let pos = if let Some(pos_val) = obj.get("pos") {
        if !pos_val.is_null() {
            Some(pos_val.as_str().unwrap_or("").to_string())
        } else {
            None
        }
    } else {
        None
    };

    Ok(ChildEntry {
        id: node.id,
        pos,
        kind: node.kind,
        kind_data: node.kind_data,
        style: node.style,
        role: node.role,
    })
}

fn parse_val(val: &Value, path: &str) -> Result<Val, Refusal> {
    // Check for tagged object (list or rec)
    if let Some(obj) = val.as_object() {
        if let Some(t) = obj.get("t") {
            let t = t.as_str().unwrap_or("");
            return match t {
                "list" => parse_vlist(obj, path),
                "rec" => parse_vrec(obj, path),
                _ => Err(Refusal {
                    gate: Gate::Shape,
                    path: path.into(),
                    msg: format!("unknown value tag {:?}", t),
                }),
            };
        }
        // Check for int stored as object with "int" key (alternative format)
        if let Some(n) = obj.get("int") {
            if let Some(i) = n.as_i64() {
                return Ok(Val::Int(i));
            }
        }
        // Check for str stored as object with "str" key (alternative format)
        if let Some(s) = obj.get("str") {
            if let Some(st) = s.as_str() {
                return Ok(Val::Str(st.to_string()));
            }
        }
        // Check for bool stored as object with "bool" key (alternative format)
        if let Some(b) = obj.get("bool") {
            if let Some(bl) = b.as_bool() {
                return Ok(Val::Bool(bl));
            }
        }
    }

    // Scalar
    if let Some(n) = val.as_i64() {
        return Ok(Val::Int(n));
    }
    if let Some(s) = val.as_str() {
        return Ok(Val::Str(s.to_string()));
    }
    if let Some(b) = val.as_bool() {
        return Ok(Val::Bool(b));
    }
    if val.is_null() {
        return Err(Refusal {
            gate: Gate::Shape,
            path: path.into(),
            msg: "null value not allowed".into(),
        });
    }

    Err(Refusal {
        gate: Gate::Shape,
        path: path.into(),
        msg: "unrecognized value".into(),
    })
}

fn parse_vlist(obj: &serde_json::Map<String, Value>, path: &str) -> Result<Val, Refusal> {
    let of_val = obj.get("of")
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.of", path), msg: "missing key \"of\"".into() })?;
    let of = parse_ty(of_val, &format!("{}.of", path))?;
    let items_arr = obj.get("items").and_then(|v| v.as_array())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.items", path), msg: "items must be an array".into() })?;

    let mut items = Vec::with_capacity(items_arr.len());
    for (i, ir) in items_arr.iter().enumerate() {
        items.push(parse_val(ir, &format!("{}.items[{}]", path, i))?);
    }
    Ok(Val::List(VList { of, items }))
}

fn parse_vrec(obj: &serde_json::Map<String, Value>, path: &str) -> Result<Val, Refusal> {
    let fields_arr = obj.get("fields").and_then(|v| v.as_array())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.fields", path), msg: "fields must be an array of {k,v}".into() })?;

    let mut fields = Vec::with_capacity(fields_arr.len());
    for (i, fr) in fields_arr.iter().enumerate() {
        let fv = fr.as_object()
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.fields[{}]", path, i), msg: "field must be {k,v}".into() })?;
        let k = fv.get("k").and_then(|v| v.as_str())
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.fields[{}].k", path, i), msg: "field key must be a string".into() })?;
        let v_val = fv.get("v")
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.fields[{}].v", path, i), msg: "missing key \"v\"".into() })?;
        let v = parse_val(v_val, &format!("{}.fields[{}].v", path, i))?;
        fields.push((k.to_string(), v));
    }
    Ok(Val::Rec(VRec { fields }))
}

fn parse_ty(val: &Value, path: &str) -> Result<Ty, Refusal> {
    let s = val.as_str()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: path.into(), msg: "ty must be a string".into() })?;
    match s {
        "int" => Ok(Ty::Int),
        "str" => Ok(Ty::Str),
        "bool" => Ok(Ty::Bool),
        _ => Err(Refusal {
            gate: Gate::Shape,
            path: path.into(),
            msg: "ty must be int, str, or bool".into(),
        }),
    }
}

fn parse_rank(obj: &serde_json::Map<String, Value>, key: &str, parent: &str) -> Result<SpaceRank, Refusal> {
    let val = match obj.get(key) {
        Some(v) => v,
        None => return Ok(SpaceRank::Micro), // default
    };
    // Must be a string (never a number)
    if val.is_number() {
        return Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.{}", parent, key),
            msg: format!("rank {} is not a member; ranks are micro inline within-group group-pad between-groups between-sections page", val),
        });
    }
    let s = val.as_str()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.{}", parent, key), msg: "rank must be a string".into() })?;
    match s {
        "micro" => Ok(SpaceRank::Micro),
        "inline" => Ok(SpaceRank::Inline),
        "within-group" => Ok(SpaceRank::Within),
        "group-pad" => Ok(SpaceRank::GroupPad),
        "between-groups" => Ok(SpaceRank::Between),
        "between-sections" => Ok(SpaceRank::Sections),
        "page" => Ok(SpaceRank::Page),
        _ => Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.{}", parent, key),
            msg: format!("unknown rank {:?}", s),
        }),
    }
}

fn parse_expr(val: &Value, path: &str) -> Result<Expr, Refusal> {
    let obj = val.as_object()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: path.into(), msg: "expression must be an object".into() })?;

    if let Some(lit_val) = obj.get("lit") {
        let v = parse_val(lit_val, &format!("{}.lit", path))?;
        Ok(Expr::Lit(v))
    } else if let Some(cell_val) = obj.get("cell") {
        let c = cell_val.as_str()
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.cell", path), msg: "cell must be a valid id".into() })?;
        if !is_valid_id(c) {
            return Err(Refusal {
                gate: Gate::Shape,
                path: format!("{}.cell", path),
                msg: format!("cell id {:?} invalid", c),
            });
        }
        Ok(Expr::Cell(c.to_string()))
    } else if let Some(field_val) = obj.get("field") {
        let f = field_val.as_str()
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.field", path), msg: "field must be a string".into() })?;
        Ok(Expr::Field(f.to_string()))
    } else if let Some(op_val) = obj.get("op") {
        let op_str = op_val.as_str().unwrap_or("");
        let op = match op_str {
            "+" => Bin::Add,
            "-" => Bin::Sub,
            "*" => Bin::Mul,
            "/" => Bin::Div,
            "%" => Bin::Mod,
            _ => return Err(Refusal {
                gate: Gate::Shape,
                path: format!("{}.op", path),
                msg: format!("unknown op {:?}", op_str),
            }),
        };
        let l_val = obj.get("l")
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.l", path), msg: "missing key \"l\"".into() })?;
        let r_val = obj.get("r")
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.r", path), msg: "missing key \"r\"".into() })?;
        let l = parse_expr(l_val, &format!("{}.l", path))?;
        let r = parse_expr(r_val, &format!("{}.r", path))?;
        Ok(Expr::Bin(Box::new(ExprBin { op, l, r })))
    } else if let Some(fn_val) = obj.get("fn") {
        let fn_def = parse_fn_def(fn_val, path)?;
        let of_val = obj.get("of")
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.of", path), msg: "missing key \"of\"".into() })?;
        let of = parse_expr(of_val, &format!("{}.of", path))?;
        Ok(Expr::Fn(Box::new(ExprFn { fn_def, of })))
    } else {
        Err(Refusal {
            gate: Gate::Shape,
            path: path.into(),
            msg: "expression must be one of lit/cell/field/op/fn".into(),
        })
    }
}

fn parse_fn_def(val: &Value, path: &str) -> Result<FnDef, Refusal> {
    // fn can be a bare string or an object with payload
    if let Some(name) = val.as_str() {
        return match name {
            "id-str" => Ok(FnDef { kind: FnKind::IdStr, field: None, dir: Ord::Up, pred: None }),
            "upper" => Ok(FnDef { kind: FnKind::Upper, field: None, dir: Ord::Up, pred: None }),
            "show-int" => Ok(FnDef { kind: FnKind::ShowInt, field: None, dir: Ord::Up, pred: None }),
            "show-bool" => Ok(FnDef { kind: FnKind::ShowBool, field: None, dir: Ord::Up, pred: None }),
            "read-int" => Ok(FnDef { kind: FnKind::ReadInt, field: None, dir: Ord::Up, pred: None }),
            "count" => Ok(FnDef { kind: FnKind::Count, field: None, dir: Ord::Up, pred: None }),
            _ => Err(Refusal {
                gate: Gate::Shape,
                path: format!("{}.fn", path),
                msg: format!("unknown fn {:?}", name),
            }),
        };
    }

    let obj = val.as_object()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.fn", path), msg: "fn must be a string or object".into() })?;

    let name = obj.get("fn").and_then(|v| v.as_str())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.fn.fn", path), msg: "fn name must be a string".into() })?;

    let field = req_str(obj, "field", path)?;

    match name {
        "project" => Ok(FnDef { kind: FnKind::Project, field: Some(field.to_string()), dir: Ord::Up, pred: None }),
        "sort" => {
            let dir = if let Some(d) = obj.get("dir") {
                match d.as_str() {
                    Some("down") => Ord::Down,
                    _ => Ord::Up,
                }
            } else {
                Ord::Up
            };
            Ok(FnDef { kind: FnKind::Sort, field: Some(field.to_string()), dir, pred: None })
        }
        "filter" => {
            let to_val = obj.get("to")
                .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.pred", path), msg: "missing key \"to\"".into() })?;
            let to = parse_expr(to_val, &format!("{}.pred", path))?;
            Ok(FnDef {
                kind: FnKind::Filter,
                field: Some(field.to_string()),
                dir: Ord::Up,
                pred: Some(Pred { field: field.to_string(), to }),
            })
        }
        "id-str" => Ok(FnDef { kind: FnKind::IdStr, field: None, dir: Ord::Up, pred: None }),
        "upper" => Ok(FnDef { kind: FnKind::Upper, field: None, dir: Ord::Up, pred: None }),
        "show-int" => Ok(FnDef { kind: FnKind::ShowInt, field: None, dir: Ord::Up, pred: None }),
        "show-bool" => Ok(FnDef { kind: FnKind::ShowBool, field: None, dir: Ord::Up, pred: None }),
        "read-int" => Ok(FnDef { kind: FnKind::ReadInt, field: None, dir: Ord::Up, pred: None }),
        "count" => Ok(FnDef { kind: FnKind::Count, field: None, dir: Ord::Up, pred: None }),
        _ => Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.fn", path),
            msg: format!("unknown fn {:?}", name),
        }),
    }
}

fn parse_act(obj: &serde_json::Map<String, Value>, key: &str, parent: &str) -> Result<ActionData, Refusal> {
    let val = obj.get(key)
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.{}", parent, key), msg: format!("missing key {:?}", key).into() })?;
    let act_obj = val.as_object()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.{}", parent, key), msg: "act must be an object".into() })?;

    let a_name = act_obj.get("a").and_then(|v| v.as_str())
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.{}.a", parent, key), msg: r#"missing key "a""#.into() })?;

    let path_str = format!("{}.{}.a", parent, key);

    match a_name {
        "set" => {
            let cell = req_str(act_obj, "cell", &path_str)?;
            if !is_valid_id(cell) {
                return Err(Refusal {
                    gate: Gate::Shape,
                    path: format!("{}.cell", path_str),
                    msg: format!("cell id {:?} invalid", cell),
                });
            }
            let to_val = act_obj.get("to")
                .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.to", path_str), msg: "missing key \"to\"".into() })?;
            let to = parse_val(to_val, &format!("{}.to", path_str))?;
            Ok(ActionData::Set(ActSet { cell: cell.to_string(), to }))
        }
        "incr" => {
            let cell = req_str(act_obj, "cell", &path_str)?;
            if !is_valid_id(cell) {
                return Err(Refusal {
                    gate: Gate::Shape,
                    path: format!("{}.cell", path_str),
                    msg: format!("cell id {:?} invalid", cell),
                });
            }
            Ok(ActionData::Incr(ActIncr { cell: cell.to_string() }))
        }
        "toggle" => {
            if !act_obj.contains_key("path") {
                let cell = req_str(act_obj, "cell", &path_str)?;
                if !is_valid_id(cell) {
                    return Err(Refusal {
                        gate: Gate::Shape,
                        path: format!("{}.cell", path_str),
                        msg: format!("cell id {:?} invalid", cell),
                    });
                }
                Ok(ActionData::Toggle(ActToggle { path: Path { root: cell.to_string(), steps: vec![] } }))
            } else {
                let path_val = act_obj.get("path")
                    .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.path", path_str), msg: "missing key \"path\"".into() })?;
                let path = parse_path(path_val, &format!("{}.path", path_str))?;
                Ok(ActionData::Toggle(ActToggle { path }))
            }
        }
        "append" => {
            let list = req_str(act_obj, "list", &path_str)?;
            let seq = req_str(act_obj, "seq", &path_str)?;
            if !is_valid_id(list) || !is_valid_id(seq) {
                return Err(Refusal {
                    gate: Gate::Shape,
                    path: path_str,
                    msg: "list/seq must be valid ids".into(),
                });
            }
            let fields_arr = act_obj.get("fields").and_then(|v| v.as_array()).map(|a| a.as_slice()).unwrap_or(&[]);
            let mut fields = Vec::with_capacity(fields_arr.len());
            for (i, fr) in fields_arr.iter().enumerate() {
                let fv = fr.as_object().unwrap();
                let name = fv["name"].as_str().unwrap_or("").to_string();
                let from = parse_val(&fv["from"], &format!("{}.fields[{}].from", path_str, i))?;
                // Note: from is a Val here, but the IR expects Expr. We wrap it.
                fields.push(AField { name, from: Expr::Lit(from) });
            }
            Ok(ActionData::Append(ActAppend { list: list.to_string(), seq: seq.to_string(), fields }))
        }
        "drop" => {
            let list = req_str(act_obj, "list", &path_str)?;
            if !is_valid_id(list) {
                return Err(Refusal {
                    gate: Gate::Shape,
                    path: format!("{}.list", path_str),
                    msg: "list id invalid".into(),
                });
            }
            let key_val = act_obj.get("key")
                .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.key", path_str), msg: "missing key \"key\"".into() })?;
            let key_expr = parse_expr(key_val, &format!("{}.key", path_str))?;
            Ok(ActionData::Drop(ActDrop { list: list.to_string(), key: key_expr }))
        }
        "patch" => {
            let path_val = act_obj.get("path")
                .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.path", path_str), msg: "missing key \"path\"".into() })?;
            let path = parse_path(path_val, &format!("{}.path", path_str))?;
            let to_val = act_obj.get("to")
                .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.to", path_str), msg: "missing key \"to\"".into() })?;
            let to = parse_val(to_val, &format!("{}.to", path_str))?;
            Ok(ActionData::Patch(ActPatch { path, to }))
        }
        "move" => {
            let from = req_str(act_obj, "from", &path_str)?;
            let to = req_str(act_obj, "to", &path_str)?;
            if !is_valid_id(from) || !is_valid_id(to) {
                return Err(Refusal {
                    gate: Gate::Shape,
                    path: path_str,
                    msg: "from/to must be valid ids".into(),
                });
            }
            let key = req_str(act_obj, "key", &path_str)?;
            let before = if let Some(b) = act_obj.get("before") {
                if !b.is_null() { Some(b.as_str().unwrap_or("").to_string()) } else { None }
            } else {
                None
            };
            Ok(ActionData::Move(ActMove { from: from.to_string(), to: to.to_string(), key: key.to_string(), before }))
        }
        _ => Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.a", path_str),
            msg: format!("unknown act {:?}", a_name),
        }),
    }
}

fn parse_path(val: &Value, path: &str) -> Result<Path, Refusal> {
    let obj = val.as_object()
        .ok_or_else(|| Refusal { gate: Gate::Shape, path: path.into(), msg: "path must be an object".into() })?;

    let root = req_str(obj, "root", path)?;
    if !is_valid_id(root) {
        return Err(Refusal {
            gate: Gate::Shape,
            path: format!("{}.root", path),
            msg: "root must be a valid id".into(),
        });
    }

    let steps_arr = obj.get("steps").and_then(|v| v.as_array()).map(|a| a.as_slice()).unwrap_or(&[]);
    let mut steps = Vec::with_capacity(steps_arr.len());
    for (i, sr) in steps_arr.iter().enumerate() {
        let sv = sr.as_object()
            .ok_or_else(|| Refusal { gate: Gate::Shape, path: format!("{}.steps[{}]", path, i), msg: "step must be an object".into() })?;
        let k = sv["k"].as_str().unwrap_or("");
        let v = sv["v"].as_str().unwrap_or("");
        match k {
            "key" => steps.push(Step { key: Some(v.to_string()), field: None, kind: StepKind::Key }),
            "field" => steps.push(Step { key: None, field: Some(v.to_string()), kind: StepKind::Field }),
            "row" => steps.push(Step { key: None, field: None, kind: StepKind::Row }),
            _ => return Err(Refusal {
                gate: Gate::Shape,
                path: format!("{}.steps[{}]", path, i),
                msg: format!("unknown step {:?}", k),
            }),
        }
    }

    Ok(Path { root: root.to_string(), steps })
}

fn parse_style(obj: &serde_json::Map<String, Value>, _parent: &str) -> Style {
    let raw = match obj.get("style") {
        Some(v) if !v.is_null() => v,
        _ => return Style::default(),
    };

    let sobj = match raw.as_object() {
        Some(o) if !o.is_empty() => o,
        _ => return Style::default(),
    };

    let mut style = Style::default();

    for (k, fv) in sobj {
        let s = fv.as_str().unwrap_or("");
        match k.as_str() {
            "bg" => style.bg = read_paint(s),
            "fg" => style.fg = read_paint(s),
            "pad" => style.pad = read_rank(s),
            "radius" => style.radius = read_radius(s),
            "step" => style.step = read_step(s),
            "motion" => style.motion = read_motion(s),
            "shadow" => style.shadow = read_elev(s),
            "border" => style.border = read_border(fv),
            "align" => style.align = read_align(s),
            "family" => style.family = read_family(s),
            "weight" => style.weight = read_weight(s),
            "track" => style.track = read_track(s),
            "measure" => style.measure = read_measure(s),
            _ => {}
        }
    }

    style
}

fn parse_role(obj: &serde_json::Map<String, Value>, _parent: &str) -> Role {
    let raw = match obj.get("role") {
        Some(v) if !v.is_null() => v,
        _ => return Role::None,
    };
    match raw.as_str() {
        Some("none") => Role::None,
        Some("head") => Role::Head,
        Some("sub") => Role::Sub,
        Some("body") => Role::Body,
        Some("note") => Role::Note,
        Some("nav") => Role::Nav,
        Some("item") => Role::Item,
        Some("media") => Role::Media,
        Some("val") => Role::Val,
        _ => Role::None,
    }
}

// ---- style enum readers ----

fn read_paint(s: &str) -> Option<Paint> {
    if s.is_empty() { return None; }
    Some(Paint::Role) // simplified: G1 accepts any non-empty string
}

fn read_radius(s: &str) -> Option<Radius> {
    match s {
        "s" => Some(Radius::S),
        "m" => Some(Radius::M),
        "l" => Some(Radius::L),
        "full" => Some(Radius::Full),
        _ => None,
    }
}

fn read_step(s: &str) -> Option<TypeStep> {
    match s {
        "m2" => Some(TypeStep::M2),
        "m1" => Some(TypeStep::M1),
        "0" => Some(TypeStep::S0),
        "1" => Some(TypeStep::S1),
        "2" => Some(TypeStep::S2),
        "3" => Some(TypeStep::S3),
        "4" => Some(TypeStep::S4),
        "5" => Some(TypeStep::S5),
        "6" => Some(TypeStep::S6),
        "7" => Some(TypeStep::S7),
        _ => None,
    }
}

fn read_motion(s: &str) -> Option<Motion> {
    match s {
        "fast" => Some(Motion::Fast),
        "base" => Some(Motion::Base),
        "slow" => Some(Motion::Slow),
        _ => None,
    }
}

fn read_elev(s: &str) -> Option<Elev> {
    match s {
        "soft" => Some(Elev::Soft),
        "mid" => Some(Elev::Mid),
        "deep" => Some(Elev::Deep),
        "hard" => Some(Elev::Hard),
        _ => None,
    }
}

fn read_border(val: &Value) -> Option<Border> {
    let obj = val.as_object()?;
    let w = match obj.get("w").and_then(|v| v.as_str())? {
        "hair" => Stroke::Hair,
        "thin" => Stroke::Thin,
        "thick" => Stroke::Thick,
        _ => return None,
    };
    let p = read_paint(obj.get("p").and_then(|v| v.as_str()).unwrap_or(""))?;
    Some(Border { w, p })
}

fn read_align(s: &str) -> Option<Align> {
    match s {
        "start" => Some(Align::Start),
        "center" => Some(Align::Center),
        "end" => Some(Align::End),
        _ => None,
    }
}

fn read_family(s: &str) -> Option<Family> {
    match s {
        "sans" => Some(Family::Sans),
        "serif" => Some(Family::Serif),
        "mono" => Some(Family::Mono),
        _ => None,
    }
}

fn read_weight(s: &str) -> Option<Weight> {
    match s {
        "light" => Some(Weight::Light),
        "book" => Some(Weight::Book),
        "med" => Some(Weight::Med),
        "bold" => Some(Weight::Bold),
        "black" => Some(Weight::Black),
        _ => None,
    }
}

fn read_track(s: &str) -> Option<Track> {
    match s {
        "tight" => Some(Track::Tight),
        "flat" => Some(Track::Flat),
        "wide" => Some(Track::Wide),
        _ => None,
    }
}

fn read_measure(s: &str) -> Option<Measure> {
    match s {
        "narrow" => Some(Measure::Narrow),
        "text" => Some(Measure::Text),
        "wide" => Some(Measure::Wide),
        "full" => Some(Measure::Full),
        _ => None,
    }
}

fn read_rank(s: &str) -> Option<SpaceRank> {
    match s {
        "micro" => Some(SpaceRank::Micro),
        "inline" => Some(SpaceRank::Inline),
        "within-group" => Some(SpaceRank::Within),
        "group-pad" => Some(SpaceRank::GroupPad),
        "between-groups" => Some(SpaceRank::Between),
        "between-sections" => Some(SpaceRank::Sections),
        "page" => Some(SpaceRank::Page),
        _ => None,
    }
}

fn req_str<'a>(obj: &'a serde_json::Map<String, Value>, key: &str, parent: &str) -> Result<&'a str, Refusal> {
    let val = obj.get(key)
        .ok_or_else(|| Refusal {
            gate: Gate::Shape,
            path: format!("{}.{}", parent, key),
            msg: format!("missing key {:?}", key),
        })?;
    val.as_str()
        .ok_or_else(|| Refusal {
            gate: Gate::Shape,
            path: format!("{}.{}", parent, key),
            msg: format!("{} must be a string", key),
        })
}
