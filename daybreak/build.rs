//! Lists the pictures in `assets/` (tools/gen_daybreak_textures.py draws them) for the plugin.

use std::fmt::Write;
use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=assets");
    let assets = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    let mut out = String::from("pub static BLOCKS: &[Pictures] = &[\n");
    for line in std::fs::read_to_string(assets.join("blocks.txt")).unwrap().lines() {
        let (java, bedrock) = line.split_once(' ').unwrap();
        let file = |suffix: &str| format!("include_bytes!({:?})", assets.join(format!("{java}{suffix}.png")));
        let heights = assets.join(format!("{java}_h.png")).exists();
        let for_bedrock = if heights { format!("Some(({bedrock:?}, {}, {}))", file("_h"), file("_m")) } else { "None".into() };
        writeln!(out, "    Pictures {{ java: {java:?}, color: {}, normal: {}, specular: {}, bedrock: {for_bedrock} }},", file(""), file("_n"), file("_s")).unwrap();
    }
    out.push_str("];\n");
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("blocks.rs"), out).unwrap();
}
