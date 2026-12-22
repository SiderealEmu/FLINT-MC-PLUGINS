//! Makes the plugin's data pack files, for `src/made.rs` to hold.
#![allow(dead_code)]

#[path = "src/biome.rs"]
mod biome;
#[path = "src/json.rs"]
mod json;
#[path = "src/list.rs"]
mod list;
#[path = "src/pack.rs"]
mod pack;
#[path = "src/shapes.rs"]
mod shapes;
#[path = "src/tags.rs"]
mod tags;
#[path = "src/trees.rs"]
mod trees;

fn main() {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=build.rs");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("run by cargo"));
    let all = list::all();
    let mut files = Vec::new();
    for f in pack::build(&all) {
        for part in [f.path.as_bytes(), &[f.merge as u8], &f.contents] {
            files.extend((part.len() as u32).to_le_bytes());
            files.extend(part);
        }
    }
    std::fs::write(out.join("files.bin"), files).expect("written");
    let caves: Vec<&str> = list::caves().iter().map(|b| b.id).collect();
    let names: String = all.iter().map(|b| format!("Named {{ id: {:?}, like: {:?}, cave: {} }},\n", b.id, b.like, caves.contains(&b.id))).collect();
    std::fs::write(out.join("names.rs"), format!("pub static BIOMES: &[Named] = &[\n{names}];\n")).expect("written");
}
