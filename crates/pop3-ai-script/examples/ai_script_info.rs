//! `cargo run -p pop3-ai-script --example ai_script_info -- path/to/cpscrNNN.dat [--source]`
//! Parses a real file from the user's own install (never committed) and dumps the statement tree, or with
//! `--source` the script as source text (docs/specs/ai-scripts.md "Source language"), as a manual check against real data.
use pop3_ai_script::{RawScript, ast, source};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: ai_script_info <cpscrNNN.dat> [--source]");
    let data = std::fs::read(&path).expect("read file");
    let raw = RawScript::parse(&data).expect("parse raw layout");
    if std::env::args().any(|a| a == "--source") {
        print!("{}", source::print(&raw).expect("parse script"));
        return;
    }
    let script = ast::parse(&raw).expect("parse script");
    println!("version {}, fields {}", script.version, raw.fields.len());
    println!("top-level statements: {}", script.block.0.len());
    println!("{:#?}", script.block);
}
