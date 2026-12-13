//! `cargo run -p pop3-ai-script --example ai_script_info -- path/to/cpscrNNN.dat [--source]`
//! Parses a real file from the user's own install (never committed) and dumps the statement tree, or with
//! `--source` the script as indented PopScript-like text, as a manual check against real data.
use pop3_ai_script::ast::{Block, Cond, Stmt};
use pop3_ai_script::field::Field;
use pop3_ai_script::token::Arg;
use pop3_ai_script::{RawScript, ast};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: ai_script_info <cpscrNNN.dat> [--source]");
    let source = std::env::args().any(|a| a == "--source");
    let data = std::fs::read(&path).expect("read file");
    let raw = RawScript::parse(&data).expect("parse raw layout");
    let script = ast::parse(&raw).expect("parse script");
    println!("version {}, fields {}", script.version, raw.fields.len());
    println!("top-level statements: {}", script.block.0.len());
    if source {
        print_block(&script.block, 0);
    } else {
        println!("{:#?}", script.block);
    }
}

fn field(f: &Field) -> String {
    match f {
        Field::Const(n) => n.to_string(),
        Field::UserVar(v) => format!("${}", v.0),
        Field::Internal(v) => v
            .name()
            .map_or_else(|| format!("INT#{}", v.0), str::to_string),
    }
}

fn arg(a: &Arg) -> String {
    match a {
        Arg::Field(f) => field(f),
        Arg::VarField(v) => format!("${}", v.0),
        Arg::OnOff(on) => if *on { "ON" } else { "OFF" }.to_string(),
        other => format!("{other:?}"),
    }
}

fn cond(c: &Cond) -> String {
    match c {
        Cond::Cmp { op, a, b } => format!("{} {op:?} {}", field(a), field(b)),
        Cond::And(a, b) => format!("({}) AND ({})", cond(a), cond(b)),
        Cond::Or(a, b) => format!("({}) OR ({})", cond(a), cond(b)),
    }
}

fn print_block(block: &Block, depth: usize) {
    let pad = "  ".repeat(depth);
    for stmt in &block.0 {
        match stmt {
            Stmt::Do(call) => println!(
                "{pad}DO {} {}",
                call.id.name(),
                call.args.iter().map(arg).collect::<Vec<_>>().join(" ")
            ),
            Stmt::Every {
                period,
                offset,
                block,
            } => {
                println!(
                    "{pad}EVERY {period}{} {{",
                    offset.map_or(String::new(), |o| format!(" {o}"))
                );
                print_block(block, depth + 1);
                println!("{pad}}}");
            }
            Stmt::Assign { op, dest, src } => {
                println!("{pad}{op:?} {} {}", field(dest), field(src))
            }
            Stmt::AssignBinary { op, dest, a, b } => {
                println!("{pad}{op:?} {} {} {}", field(dest), field(a), field(b))
            }
            Stmt::If {
                cond: c,
                then_,
                else_,
            } => {
                println!("{pad}IF {} {{", cond(c));
                print_block(then_, depth + 1);
                if let Some(e) = else_ {
                    println!("{pad}}} ELSE {{");
                    print_block(e, depth + 1);
                }
                println!("{pad}}}");
            }
            Stmt::Flyby(_) => println!("{pad}FLYBY ..."),
        }
    }
}
