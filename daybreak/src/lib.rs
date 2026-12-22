//! Daybreak: one prettier look for both editions.
//!
//! One list of settings (`look.txt`) says how the light, the sky, the mist and the water are.
//! Bedrock players get them as a Vibrant Visuals pack (each turns that on in their video
//! settings), Java players with the Flint companion mod and Iris as shaders. The new block
//! pictures are for everyone.

pub mod bedrock;
pub mod look;

use flint_plugin::prelude::*;
use look::Look;

/// A block's pictures (tools/gen_daybreak_textures.py draws them).
pub struct Pictures {
    /// What Java calls the picture.
    pub java: &'static str,
    pub color: &'static [u8],
    /// Slopes and shine for Java (labPBR 1.3).
    pub normal: &'static [u8],
    pub specular: &'static [u8],
    /// What Bedrock calls it, with its heights and its metalness, glow, roughness and subsurface.
    /// (None: Bedrock puts that one together in a way of its own.)
    pub bedrock: Option<(&'static str, &'static [u8], &'static [u8])>,
}

include!(concat!(env!("OUT_DIR"), "/blocks.rs"));

struct Daybreak;

/// The owner's settings.
fn owner() -> (Look, Vec<String>) {
    Look::read(&std::fs::read_to_string(flint_plugin::data_dir().join("look.txt")).unwrap_or_default())
}

impl Plugin for Daybreak {
    fn content() -> Content {
        let (look, _) = owner();
        let mut c = look.settings().fold(Content::new(), |c, (name, value)| c.look(name, value));
        for (path, json) in bedrock::files(&look) {
            c = c.bedrock_file(path, json.to_string());
        }
        for p in BLOCKS {
            let at = format!("minecraft/textures/block/{}", p.java);
            c = c.java_file(&format!("{at}.png"), p.color).java_file(&format!("{at}_n.png"), p.normal).java_file(&format!("{at}_s.png"), p.specular);
            if let Some((name, heights, material)) = p.bedrock {
                let at = format!("textures/blocks/{name}");
                c = c
                    .bedrock_file(&format!("{at}.png"), p.color)
                    .bedrock_file(&format!("{at}_height.png"), heights)
                    .bedrock_file(&format!("{at}_mers.png"), material)
                    .bedrock_file(&format!("{at}.texture_set.json"), bedrock::texture_set(name).to_string());
            }
        }
        c
    }

    fn enable() -> Result<Self, String> {
        let file = flint_plugin::data_dir().join("look.txt");
        if !file.exists() {
            std::fs::write(&file, look::template()).map_err(|e| format!("cannot write look.txt: {e}"))?;
        }
        for problem in owner().1 {
            flint_plugin::warn!("look.txt, {problem}");
        }
        flint_plugin::info!("{} block pictures", BLOCKS.len());
        Ok(Daybreak)
    }
}

flint_plugin::export!(Daybreak);
