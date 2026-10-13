// valoric — the interlingua runtime CLI.
// Parse, check, eval, and run valoric documents from the command line.

mod eval;
mod ir;

use clap::{Parser, Subcommand};
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

use ir::{parse_app, check_app};

#[derive(Parser)]
#[command(name = "valoric", about = "Valoric interlingua runtime — parse, check, eval, run")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse a document JSON, run G1 shape gate
    Parse {
        /// Path to the document JSON file (- for stdin)
        file: PathBuf,
    },
    /// Run G2 graph gate (type-check, cycle detection, edge validation)
    Check {
        /// Path to the document JSON file (- for stdin)
        file: PathBuf,
    },
    /// Parse + check + eval: produce the initial runtime snapshot
    Eval {
        /// Path to the document JSON file (- for stdin)
        file: PathBuf,
    },
    /// Run an interactive session: parse, check, eval, then accept press/edit commands
    Run {
        /// Path to the document JSON file (- for stdin)
        file: PathBuf,
    },
    /// Show the corpus of example documents
    Corpus {
        /// Which example to show (counter, kitchen, tip)
        #[arg(default_value = "counter")]
        name: String,
    },
    /// Fold a runtime snapshot back into a document
    Fold {
        /// Path to the document JSON file (- for stdin)
        file: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Parse { file } => cmd_parse(&file),
        Commands::Check { file } => cmd_check(&file),
        Commands::Eval { file } => cmd_eval(&file),
        Commands::Run { file } => cmd_run(&file),
        Commands::Corpus { name } => cmd_corpus(&name),
        Commands::Fold { file } => cmd_fold(&file),
    }
}

fn read_input(file: &PathBuf) -> Result<Vec<u8>, String> {
    if file.to_str() == Some("-") {
        let mut buf = Vec::new();
        io::stdin().read_to_end(&mut buf).map_err(|e| e.to_string())?;
        Ok(buf)
    } else {
        fs::read(file).map_err(|e| format!("read {}: {}", file.display(), e))
    }
}

fn cmd_parse(file: &PathBuf) {
    let bytes = match read_input(file) {
        Ok(b) => b,
        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
    };

    match parse_app(&bytes) {
        Ok(app) => {
            println!("✓ G1 shape gate passed");
            println!("  schema version: {}", app.v);
            println!("  cells: {}", app.cells.len());
            println!("  edges: {}", app.edges.len());
            println!("  root kind: {}", app.root.kind);
            if let Some(ref clock) = app.clock {
                println!("  clock: {}", clock);
            }
        }
        Err(r) => {
            eprintln!("✗ G1 refusal: {}", r);
            std::process::exit(1);
        }
    }
}

fn cmd_check(file: &PathBuf) {
    let bytes = match read_input(file) {
        Ok(b) => b,
        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
    };

    let app = match parse_app(&bytes) {
        Ok(a) => a,
        Err(r) => {
            eprintln!("✗ G1 refusal: {}", r);
            std::process::exit(1);
        }
    };

    match check_app(&app) {
        None => {
            println!("✓ G2 graph gate passed");
            println!("  document is valid");
        }
        Some(r) => {
            eprintln!("✗ G2 refusal: {}", r);
            std::process::exit(1);
        }
    }
}

fn cmd_eval(file: &PathBuf) {
    let bytes = match read_input(file) {
        Ok(b) => b,
        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
    };

    let app = match parse_app(&bytes) {
        Ok(a) => a,
        Err(r) => {
            eprintln!("✗ G1 refusal: {}", r);
            std::process::exit(1);
        }
    };

    if let Some(r) = check_app(&app) {
        eprintln!("✗ G2 refusal: {}", r);
        std::process::exit(1);
    }

    let rt = eval::init(&app);
    println!("✓ Runtime initialized");
    println!("  cells:");
    for (cid, val) in &rt.cells {
        println!("    {} = {}", cid, val_str(val));
    }
    println!("  slots:");
    for (seat, val) in &rt.slots {
        let parts: Vec<&str> = seat.split('\t').collect();
        println!("    node {} slot {} = {:?}", parts[0], parts[1], val);
    }
}

fn cmd_run(file: &PathBuf) {
    let bytes = match read_input(file) {
        Ok(b) => b,
        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
    };

    let app = match parse_app(&bytes) {
        Ok(a) => a,
        Err(r) => {
            eprintln!("✗ G1 refusal: {}", r);
            std::process::exit(1);
        }
    };

    if let Some(r) = check_app(&app) {
        eprintln!("✗ G2 refusal: {}", r);
        std::process::exit(1);
    }

    let mut rt = eval::init(&app);
    println!("✓ Runtime initialized. Commands: press <node-id>, edit <node-id> <text>, show, fold, quit");

    let stdin = io::stdin();
    let mut line = String::new();
    loop {
        print!("> ");
        io::Write::flush(&mut io::stdout()).unwrap();
        line.clear();
        if stdin.read_line(&mut line).is_err() { break; }
        let parts: Vec<&str> = line.trim().split_whitespace().collect();
        if parts.is_empty() { continue; }

        match parts[0] {
            "quit" | "q" | "exit" => break,
            "show" => {
                println!("  cells:");
                for (cid, val) in &rt.cells {
                    println!("    {} = {}", cid, val_str(val));
                }
                println!("  slots:");
                for (seat, val) in &rt.slots {
                    let p: Vec<&str> = seat.split('\t').collect();
                    println!("    node {} slot {} = {:?}", p[0], p[1], val);
                }
            }
            "press" => {
                if parts.len() < 2 {
                    println!("usage: press <node-id>");
                    continue;
                }
                match eval::press(&rt, parts[1]) {
                    Ok(new_rt) => {
                        rt = new_rt;
                        println!("  pressed {}", parts[1]);
                    }
                    Err(r) => println!("  ✗ {}", r),
                }
            }
            "edit" => {
                if parts.len() < 3 {
                    println!("usage: edit <node-id> <text>");
                    continue;
                }
                let text = parts[2..].join(" ");
                match eval::edit(&rt, parts[1], &text) {
                    Ok(new_rt) => {
                        rt = new_rt;
                        println!("  edited {} = {:?}", parts[1], text);
                    }
                    Err(r) => println!("  ✗ {}", r),
                }
            }
            "fold" => {
                let folded = eval::fold(&rt);
                match serde_json::to_string_pretty(&folded) {
                    Ok(json) => println!("{}", json),
                    Err(e) => println!("  serialize error: {}", e),
                }
            }
            _ => println!("  unknown command. Use: press, edit, show, fold, quit"),
        }
    }
}

fn cmd_corpus(name: &str) {
    let doc = match name {
        "counter" => counter_doc(),
        "kitchen" => kitchen_doc(),
        "tip" => tip_doc(),
        _ => {
            eprintln!("unknown corpus example: {}. Available: counter, kitchen, tip", name);
            std::process::exit(1);
        }
    };

    println!("{}", doc);
}

fn cmd_fold(file: &PathBuf) {
    let bytes = match read_input(file) {
        Ok(b) => b,
        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
    };

    let app = match parse_app(&bytes) {
        Ok(a) => a,
        Err(r) => {
            eprintln!("✗ G1 refusal: {}", r);
            std::process::exit(1);
        }
    };

    if let Some(r) = check_app(&app) {
        eprintln!("✗ G2 refusal: {}", r);
        std::process::exit(1);
    }

    let rt = eval::init(&app);
    let folded = eval::fold(&rt);
    match serde_json::to_string_pretty(&folded) {
        Ok(json) => println!("{}", json),
        Err(e) => {
            eprintln!("serialize error: {}", e);
            std::process::exit(1);
        }
    }
}

fn val_str(v: &ir::Val) -> String {
    match v {
        ir::Val::Int(n) => format!("{}", n),
        ir::Val::Str(s) => format!("{:?}", s),
        ir::Val::Bool(b) => format!("{}", b),
        ir::Val::List(l) => format!("list({} items)", l.items.len()),
        ir::Val::Rec(r) => format!("rec({} fields)", r.fields.len()),
    }
}

// ---- Corpus example documents ----

fn counter_doc() -> String {
    r#"{
  "v": 0,
  "cells": [
    { "id": "count", "ty": "int", "init": 0 }
  ],
  "edges": [
    { "src": "count", "fn": "show-int", "dst": "count-text", "slot": "text" }
  ],
  "root": {
    "id": "root", "k": "stack", "dir": "v",
    "kids": [
      { "id": "count-text", "k": "text", "content": "0" },
      { "id": "inc-btn", "k": "button", "label": "Increment",
        "act": { "a": "incr", "cell": "count" } }
    ]
  }
}"#.to_string()
}

fn kitchen_doc() -> String {
    r#"{
  "v": 0,
  "cells": [
    { "id": "items", "ty": "str", "init": { "t": "list", "of": "str", "items": [
      { "t": "rec", "fields": [
        { "k": "name", "v": "Pasta" },
        { "k": "price", "v": 12 }
      ]},
      { "t": "rec", "fields": [
        { "k": "name", "v": "Salad" },
        { "k": "price", "v": 8 }
      ]}
    ]}},
    { "id": "total", "ty": "int", "from": { "fn": "count", "of": { "cell": "items" } } }
  ],
  "edges": [
    { "src": "total", "fn": "show-int", "dst": "total-text", "slot": "text" }
  ],
  "root": {
    "id": "root", "k": "stack", "dir": "v",
    "kids": [
      { "id": "total-text", "k": "text", "content": "0" },
      { "id": "list", "k": "each", "src": "items",
        "kids": [
          { "id": "item-name", "k": "text", "content": "" }
        ]
      }
    ]
  }
}"#.to_string()
}

fn tip_doc() -> String {
    r#"{
  "v": 0,
  "cells": [
    { "id": "bill", "ty": "int", "init": 50 },
    { "id": "tip-pct", "ty": "int", "init": 20 },
    { "id": "tip-amt", "ty": "int", "from": { "op": "*", "l": { "cell": "bill" }, "r": { "cell": "tip-pct" } } },
    { "id": "total", "ty": "int", "from": { "op": "+", "l": { "cell": "bill" }, "r": { "cell": "tip-amt" } } }
  ],
  "edges": [
    { "src": "bill", "fn": "show-int", "dst": "bill-text", "slot": "text" },
    { "src": "tip-amt", "fn": "show-int", "dst": "tip-text", "slot": "text" },
    { "src": "total", "fn": "show-int", "dst": "total-text", "slot": "text" }
  ],
  "root": {
    "id": "root", "k": "stack", "dir": "v",
    "kids": [
      { "id": "bill-text", "k": "text", "content": "0" },
      { "id": "tip-text", "k": "text", "content": "0" },
      { "id": "total-text", "k": "text", "content": "0" },
      { "id": "inc-bill", "k": "button", "label": "+ Bill",
        "act": { "a": "incr", "cell": "bill" } }
    ]
  }
}"#.to_string()
}
