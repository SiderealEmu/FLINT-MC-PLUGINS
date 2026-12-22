//! Metal that shines. Next to the pictures of the blocks go files that say which parts of
//! them are metal: Java reads them with shaders (the Flint companion mod's, for one), Bedrock
//! with Vibrant Visuals. The pictures stay as they are, and other players see no difference.

use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

struct Shine {
    name: &'static str,
    /// The picture it belongs to.
    picture: &'static [u8],
    java: &'static [u8],
    bedrock: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/shines.rs"));

/// Adds the files for all blocks in `c` whose pictures have metal in them.
pub fn add(mut c: Content) -> Content {
    let by_picture: HashMap<&[u8], &Shine> = SHINES.iter().map(|s| (s.picture, s)).collect();
    let names: HashSet<&str> = c.blocks.iter().map(|b| b.name.as_str()).collect();
    let mut found: Vec<(String, &Shine)> = Vec::new();
    for b in &c.blocks {
        let sides = [("top", &b.top), ("bottom", &b.bottom), ("front", &b.front), ("back", &b.back), ("left", &b.left), ("right", &b.right)];
        let sides = sides.into_iter().filter_map(|(side, picture)| {
            // As Flint names them: `crate-top` where another block is called `crate_top`.
            let plain = format!("{}_{side}", b.name);
            let file = if names.contains(plain.as_str()) { format!("{}-{side}", b.name) } else { plain };
            picture.as_ref().map(|p| (file, p))
        });
        for (file, picture) in std::iter::once((b.name.clone(), &b.texture)).chain(sides) {
            if let Some(&shine) = by_picture.get(picture.as_slice()) {
                found.push((file, shine));
            }
        }
    }
    let mut sent = HashSet::new();
    for (file, shine) in found {
        // Bedrock's files name the picture they mean, so blocks with the same one share it.
        let shared = format!("shine_{}", shine.name);
        if sent.insert(shine.name) {
            c = c.bedrock_file(&format!("textures/blocks/create/{shared}.png"), shine.bedrock);
        }
        let set = format!(
            r#"{{"format_version":"1.21.30","minecraft:texture_set":{{"color":"{file}","metalness_emissive_roughness_subsurface":"{shared}"}}}}"#
        );
        c = c
            .java_file(&format!("create/textures/block/{file}_s.png"), shine.java)
            .bedrock_file(&format!("textures/blocks/create/{file}.texture_set.json"), set);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metal_blocks_shine_and_wool_does_not() {
        let c = crate::content::content();
        let has = |path: &str| c.pack_files.iter().filter(|f| f.path == path).count();
        assert_eq!(has("create/textures/block/brass_block_s.png"), 1);
        assert_eq!(has("textures/blocks/create/brass_block.texture_set.json"), 1);
        assert_eq!(has("textures/blocks/create/shine_brass_casing.png"), 1);
        assert_eq!(has("create/textures/block/white_sail_s.png"), 0);
        let long = c.pack_files.iter().map(|f| f.path.len()).max();
        assert!(long <= Some(80), "consoles take no longer paths: {long:?}");
        let pictures: HashSet<&str> = c.pack_files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(pictures.len(), c.pack_files.len(), "each file once");
    }
}
