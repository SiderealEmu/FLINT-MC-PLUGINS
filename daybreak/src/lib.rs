//! Daybreak: one prettier look for both editions.
//!
//! One list of settings (`look.txt`) says how the light, the sky, the mist and the water are.
//! Bedrock players get them as a Vibrant Visuals pack (each turns that on in their video
//! settings), Java players with the Flint companion mod and Iris as shaders. Blocks keep the
//! game's own pictures.

pub mod bedrock;
pub mod look;

use flint_plugin::prelude::*;
use look::Look;
use std::io::ErrorKind;
use std::path::PathBuf;

struct Daybreak;

/// Where there is cloud (tools/gen_clouds.py). It is all a Bedrock pack can change about clouds, so
/// it is all we change on Java too.
const CLOUDS: &[u8] = include_bytes!("../assets/clouds.png");

/// The owner's file of settings.
fn file() -> PathBuf {
    flint_plugin::data_dir().join("look.txt")
}

impl Plugin for Daybreak {
    fn content() -> Content {
        let (look, _) = Look::read(&std::fs::read_to_string(file()).unwrap_or_default());
        let mut c = look.settings().fold(Content::new(), |c, (name, value)| c.look(name, value));
        for (path, json) in bedrock::files(&look) {
            c = c.bedrock_file(path, json.to_string());
        }
        c.java_file("minecraft/textures/environment/clouds.png", CLOUDS)
            .bedrock_file("textures/environment/clouds.png", CLOUDS)
    }

    fn enable() -> Result<Self, String> {
        let owner = match std::fs::read_to_string(file()) {
            // (The file an owner gets changes nothing, so there is nothing to look over in it.)
            Err(e) if e.kind() == ErrorKind::NotFound => {
                std::fs::write(file(), look::template()).map_err(|e| format!("cannot write look.txt: {e}"))?;
                return Ok(Daybreak);
            }
            read => read.unwrap_or_default(),
        };
        for problem in Look::read(&owner).1 {
            flint_plugin::warn!("look.txt, {problem}");
        }
        Ok(Daybreak)
    }
}

flint_plugin::export!(Daybreak);
