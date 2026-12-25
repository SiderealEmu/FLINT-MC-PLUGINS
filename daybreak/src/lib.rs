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
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::PathBuf;

/// Ticks between two looks at who sees well under water.
const BEAT: u32 = 10;

#[derive(Default)]
struct Daybreak {
    /// The fog that lies over the biome's for a Bedrock player, if any.
    clear: HashMap<i32, Option<&'static str>>,
}

/// Which of the clear fogs somebody gets with these effects, at this height. (`had`: what they have,
/// so that it does not go back and forth at the border between the two.)
fn clear_fog<'a>(mut effects: impl Iterator<Item = &'a str>, y: f64, had: Option<&str>) -> Option<&'static str> {
    let sees = effects.any(|e| matches!(e.trim_start_matches("minecraft:"), "conduit_power" | "night_vision"));
    let deep = y < bedrock::DEEP + if had == Some(bedrock::CLEAR[1]) { 3.0 } else { 0.0 };
    sees.then_some(bedrock::CLEAR[deep as usize])
}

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
        server::schedule(BEAT, BEAT);
        let owner = match std::fs::read_to_string(file()) {
            // (The file an owner gets changes nothing, so there is nothing to look over in it.)
            Err(e) if e.kind() == ErrorKind::NotFound => {
                std::fs::write(file(), look::template()).map_err(|e| format!("cannot write look.txt: {e}"))?;
                return Ok(Daybreak::default());
            }
            read => read.unwrap_or_default(),
        };
        for problem in Look::read(&owner).1 {
            flint_plugin::warn!("look.txt, {problem}");
        }
        Ok(Daybreak::default())
    }

    /// Diving gear, a conduit and night vision clear the water: on Bedrock with a fog of their own,
    /// on Java the shaders see to it.
    fn on_timer(&mut self, _task: u32) -> Outcome {
        for p in server::online_players().iter().filter(|p| p.edition == Edition::Bedrock) {
            let had = self.clear.get(&p.id).copied();
            let effects = server::effects(p.id);
            let fog = clear_fog(effects.iter().map(|e| e.id.as_str()), p.location.y, had.flatten());
            // (The first time also when there is none: after a reload they may have one of before.)
            if had != Some(fog) {
                match p.set_fogs(fog.as_slice()) {
                    Ok(()) => _ = self.clear.insert(p.id, fog),
                    Err(e) => flint_plugin::warn!("no clear water for {}: {e}", p.name),
                }
            }
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.clear.remove(&player.id);
        Outcome::Allow
    }
}

flint_plugin::export!(Daybreak);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_sees_under_water_gets_the_clear_fog() {
        let [top, deep] = bedrock::CLEAR.map(Some);
        let of = |effect: &str, y, had| clear_fog([effect].into_iter(), y, had);
        assert_eq!((of("minecraft:speed", 50.0, None), clear_fog([].into_iter(), 50.0, top)), (None, None));
        assert_eq!((of("minecraft:conduit_power", 50.0, None), of("minecraft:night_vision", 10.0, None)), (top, deep));
        // It stays as it is a little past the border.
        assert_eq!((of("night_vision", 39.0, deep), of("night_vision", 39.0, top)), (deep, top));
        let files = bedrock::files(&Look::read("").0);
        for id in bedrock::CLEAR {
            assert!(files.iter().any(|f| f.1.pointer("/minecraft:fog_settings/description/identifier").is_some_and(|i| i == id)), "{id}");
        }
    }
}
