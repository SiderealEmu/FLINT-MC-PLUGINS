//! Writes the plugin's world generation as an ordinary data pack, to look at the files or to
//! try them on a server without plugins:
//!
//!     cargo run -p wildlands --example pack -- <folder> <vanilla data folder>
//!
//! The second folder is `data/minecraft` of the game's own data: a data pack cannot change
//! single keys of a file, so the files the plugin merges are written out whole.

use serde_json::Value;
use std::path::Path;

fn merge(into: &mut Value, from: Value) {
    match (into, from) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                if v.is_null() {
                    a.remove(&k);
                } else {
                    merge(a.entry(k).or_insert(Value::Null), v);
                }
            }
        }
        (a, b) => *a = b,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, vanilla] = &args[..] else { panic!("pack <folder> <vanilla data folder>") };
    let off = std::env::var("OFF").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
    let choice = wildlands::config::Choice { off, ..Default::default() };
    let dimension = wildlands::climate::dimension(&|b| choice.stand_in(b), false).into_bytes();
    let made = wildlands::made::files().map(|f| (f.path, f.merge, f.contents.to_vec()));
    for (file, merged, mut contents) in made.chain([("minecraft/dimension/overworld.json", true, dimension)]) {
        if merged {
            let path = file.trim_start_matches("minecraft/");
            let mut base: Value = if path == "dimension/overworld.json" {
                let preset: Value = serde_json::from_slice(&std::fs::read(Path::new(vanilla).join("worldgen/world_preset/normal.json")).unwrap()).unwrap();
                preset["dimensions"]["minecraft:overworld"].clone()
            } else {
                serde_json::from_slice(&std::fs::read(Path::new(vanilla).join(path)).unwrap()).unwrap()
            };
            merge(&mut base, serde_json::from_slice(&contents).unwrap());
            contents = base.to_string().into_bytes();
        }
        let path = Path::new(out).join("data").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    std::fs::write(Path::new(out).join("pack.mcmeta"), r#"{"pack": {"description": "Wildlands", "min_format": 129, "max_format": 129}}"#).unwrap();
}
