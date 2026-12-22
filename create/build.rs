//! Lists the pictures in `assets/shine/` (tools/gen_shine.py makes them) for `src/shine.rs`.

use std::fmt::Write;
use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=assets/shine");
    let assets = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    let mut names: Vec<String> = std::fs::read_dir(assets.join("shine"))
        .unwrap()
        .filter_map(|f| f.unwrap().file_name().to_str()?.strip_suffix("_s.png").map(String::from))
        .collect();
    names.sort();
    let mut out = String::from("static SHINES: &[Shine] = &[\n");
    for name in names {
        let file = |path: String| format!("include_bytes!({:?})", assets.join(path));
        let (picture, java, bedrock) = (file(format!("{name}.png")), file(format!("shine/{name}_s.png")), file(format!("shine/{name}_m.png")));
        writeln!(out, "    Shine {{ name: {name:?}, picture: {picture}, java: {java}, bedrock: {bedrock} }},").unwrap();
    }
    out.push_str("];\n");
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("shines.rs"), out).unwrap();
}
