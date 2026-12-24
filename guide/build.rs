//! Makes the list of the tutorials' animations out of assets/tutorials/list.txt, which
//! `tools/gen_tutorials.py` writes and explains.

use std::fmt::Write;
use std::path::Path;

fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let dir = Path::new(&root).join("assets/tutorials");
    println!("cargo:rerun-if-changed={}", dir.display());
    let list = std::fs::read_to_string(dir.join("list.txt")).unwrap();
    let mut out = String::from("pub const SCENES: &[panels::Scene] = &[\n");
    for line in list.lines() {
        let [name, ticks, order, places] = line.split('|').collect::<Vec<_>>()[..] else {
            panic!("list.txt: {line}")
        };
        let file = |end: &str| format!("{:?}", dir.join(format!("{name}{end}")));
        let parts: Vec<String> = places
            .split_whitespace()
            .enumerate()
            .map(|(n, p)| format!("([{p}], include_bytes!({}))", file(&format!("_j{n}.png"))))
            .collect();
        writeln!(
            out,
            "panels::Scene {{ name: {name:?}, ticks: {ticks}, order: &[{order}], still: include_bytes!({}), sheet: include_bytes!({}), steps: include_str!({}), parts: &[{}] }},",
            file(".png"),
            file("_b.png"),
            file("_b.json"),
            parts.join(", ")
        )
        .unwrap();
    }
    out.push_str("];\n");
    std::fs::write(
        Path::new(&std::env::var("OUT_DIR").unwrap()).join("scenes.rs"),
        out,
    )
    .unwrap();
}
