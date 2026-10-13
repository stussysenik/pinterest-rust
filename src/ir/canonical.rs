// Canonical JSON serialization: deterministic output for hashing, merkle proofs,
// and ledger integrity. Two equal values always serialize to equal bytes.

use serde_json::Value;

/// Serialize a JSON value to canonical form: object keys sorted by UTF-8 byte
/// order, no insignificant whitespace.
pub fn serialize(val: &Value) -> String {
    let mut out = String::new();
    write(val, &mut out);
    out
}

fn write(val: &Value, out: &mut String) {
    match val {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&n.to_string()),
        Value::String(s) => write_string(s, out),
        Value::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| {
                let a_bytes = a.as_bytes();
                let b_bytes = b.as_bytes();
                let min_len = a_bytes.len().min(b_bytes.len());
                for i in 0..min_len {
                    if a_bytes[i] != b_bytes[i] {
                        return a_bytes[i].cmp(&b_bytes[i]);
                    }
                }
                a_bytes.len().cmp(&b_bytes.len())
            });
            out.push('{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                write(&map[*key], out);
            }
            out.push('}');
        }
    }
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for b in s.bytes() {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b if b < 0x20 => {
                out.push_str(&format!("\\u{:04x}", b));
            }
            _ => out.push(b as char),
        }
    }
    out.push('"');
}
