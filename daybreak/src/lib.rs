//! Daybreak: one prettier look for both editions.
//!
//! One list of settings (`look.txt`) says how the light, the sky, the mist and the water are.
//! Bedrock players get them as a Vibrant Visuals pack (each turns that on in their video
//! settings), Java players with the Flint companion mod and Iris as shaders. Blocks keep the
//! game's own pictures.

pub mod bedrock;
pub mod leaves;
pub mod look;
pub mod seas;

use flint_plugin::prelude::*;
use look::Look;
use std::collections::{BTreeSet, HashMap};
use std::io::ErrorKind;
use std::path::PathBuf;

/// Ticks between two looks at who sees well under water.
const BEAT: u32 = 10;

/// Looks between two at everybody online. `on_join` tells who comes, but another plugin may keep it
/// from us.
const ROLL_CALL: u32 = 10;

#[derive(Default)]
struct Daybreak {
    /// The Bedrock players online. (Java players need nothing from us while they play.)
    bedrock: BTreeSet<i32>,
    looks: u32,
    /// The fog that lies over the biome's for a Bedrock player, if any.
    clear: HashMap<i32, Option<&'static str>>,
    leaves: leaves::Leaves,
    /// Whether leaves shake harder in a storm, as the owner has it.
    storms: bool,
    /// How long we have been here, in ticks.
    now: u64,
}

/// Whether somebody with these effects sees well under water.
fn sees<'a>(mut effects: impl Iterator<Item = &'a str>) -> bool {
    effects.any(|e| matches!(e.trim_start_matches("minecraft:"), "conduit_power" | "night_vision"))
}

/// Which of the clear fogs they get in this biome and at this height. (`had`: what they have, so
/// that it does not go back and forth at the border between shallow and deep.)
fn clear_fog(biome: &str, y: f64, had: Option<&str>) -> &'static str {
    let was_deep = had.is_some_and(|had| bedrock::CLEAR.iter().any(|c| c[1] == had));
    let deep = y < bedrock::DEEP + if was_deep { 3.0 } else { 0.0 };
    bedrock::CLEAR[seas::kind(biome)][deep as usize]
}

/// Where there is cloud (tools/gen_clouds.py). It is all a Bedrock pack can change about clouds, so
/// it is all we change on Java too.
const CLOUDS: &[u8] = include_bytes!("../assets/clouds.png");

/// The owner's file of settings.
fn file() -> PathBuf {
    flint_plugin::data_dir().join("look.txt")
}

/// There as long as Cumulus is, which draws clouds of its own and leaves the game's picture of them
/// empty. (`content` runs before a plugin can ask who else is there, so it goes by the last start.)
fn others_clouds() -> PathBuf {
    flint_plugin::data_dir().join("clouds-by-cumulus")
}

fn note_others_clouds() {
    let there = server::plugins().iter().any(|p| p.id == "cumulus");
    if there != others_clouds().exists() {
        let done = if there { std::fs::write(others_clouds(), "") } else { std::fs::remove_file(others_clouds()) };
        if let Err(e) = done {
            flint_plugin::warn!("cannot note who draws the clouds: {e}");
        }
    }
}

impl Plugin for Daybreak {
    fn content() -> Content {
        let (look, _) = Look::read(&std::fs::read_to_string(file()).unwrap_or_default());
        let mut c = look.settings().fold(Content::new(), |c, (name, value)| c.look(name, value));
        for (path, json) in bedrock::files(&look) {
            c = c.bedrock_file(&path, json.to_string());
        }
        for sea in seas::WATERS.iter().filter(|s| s.java) {
            c = c.merge_world_file(&format!("minecraft/worldgen/biome/{}.json", sea.name), sea.java_file().to_string());
        }
        if let [calm, storm] = look.leaves()
            && calm + storm > 0.0
        {
            c = c.leaves_in_wind((calm, 4.0), (storm, 2.4));
        }
        if look.plants() > 0.0 {
            c = c.plants_in_wind(look.plants(), 8.0);
        }
        // Lava's bright veins glow with Vibrant Visuals, brighter than glowstone, and its dark spots hardly.
        let glow = |most: f64| (look.number("lava.glow") * most).clamp(0.0, 255.0) as u8;
        if glow(60.0) > 0 {
            c = c.glowing_picture("blocks/lava_still", glow(5.0), glow(60.0)).glowing_picture("blocks/lava_flow", glow(5.0), glow(60.0));
        }
        if others_clouds().exists() {
            return c;
        }
        c.java_file("minecraft/textures/environment/clouds.png", CLOUDS)
            .bedrock_file("textures/environment/clouds.png", CLOUDS)
    }

    fn enable() -> Result<Self, String> {
        server::schedule(BEAT, BEAT);
        note_others_clouds();
        let mut here = Daybreak::default();
        let owner = match std::fs::read_to_string(file()) {
            // (The file an owner gets changes nothing, so there is nothing to look over in it.)
            Err(e) if e.kind() == ErrorKind::NotFound => {
                std::fs::write(file(), look::template()).map_err(|e| format!("cannot write look.txt: {e}"))?;
                String::new()
            }
            read => read.unwrap_or_default(),
        };
        let (look, problems) = Look::read(&owner);
        for problem in problems {
            flint_plugin::warn!("look.txt, {problem}");
        }
        here.storms = look.leaves()[1] > 0.0;
        if here.storms {
            server::publish(leaves::ASK, "");
        }
        Ok(here)
    }

    /// Diving gear, a conduit and night vision clear the water: on Bedrock with a fog of their own,
    /// on Java the shaders see to it.
    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.now += BEAT as u64;
        if self.storms {
            self.leaves.look(self.now);
        }
        if self.looks % ROLL_CALL == 0 {
            self.bedrock = server::online_players().iter().filter(|p| p.edition == Edition::Bedrock).map(|p| p.id).collect();
        }
        self.looks = self.looks.wrapping_add(1);
        for &id in &self.bedrock {
            let had = self.clear.get(&id).copied();
            let mut fog = None;
            if sees(server::effects(id).iter().map(|e| e.id.as_str())) {
                let Some(p) = server::get_player(id) else { continue };
                let l = &p.location;
                let biome = server::biome(BlockPos { x: l.x.floor() as i32, y: l.y.floor() as i32, z: l.z.floor() as i32, dimension: l.dimension.clone() });
                fog = Some(clear_fog(&biome, l.y, had.flatten()));
            }
            // (The first time also when there is none: after a reload they may have one of before.)
            if had != Some(fog) {
                match server::set_fogs(id, &fog.map(String::from).into_iter().collect::<Vec<_>>()) {
                    Ok(()) => _ = self.clear.insert(id, fog),
                    Err(e) => flint_plugin::warn!("no clear water for player {id}: {e}"),
                }
            }
        }
        Outcome::Allow
    }

    /// How the wind blows, if the weather plugin is there.
    fn on_message(&mut self, _from: String, topic: String, payload: String) -> Outcome {
        if topic == leaves::TOPIC
            && let Err(e) = self.leaves.hear(&payload, self.now)
        {
            flint_plugin::warn!("cannot read the wind that the weather plugin tells of: {e}");
        }
        Outcome::Allow
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        if player.edition == Edition::Bedrock {
            self.bedrock.insert(player.id);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.bedrock.remove(&player.id);
        self.clear.remove(&player.id);
        self.leaves.left(player.id);
        Outcome::Allow
    }
}

flint_plugin::export!(Daybreak);
impact::stated!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_sees_under_water_gets_the_clear_fog() {
        let has = |effects: &[&str]| sees(effects.iter().copied());
        assert!(!has(&[]) && !has(&["minecraft:speed"]));
        assert!(has(&["minecraft:speed", "minecraft:conduit_power"]) && has(&["night_vision"]));
        for (biome, clear) in [("minecraft:plains", 0), ("minecraft:warm_ocean", 1), ("fathoms:frost_deep", 4)] {
            let [top, deep] = bedrock::CLEAR[clear];
            assert_eq!((clear_fog(biome, 50.0, None), clear_fog(biome, 10.0, None)), (top, deep));
            // It stays as it is a little past the border.
            assert_eq!((clear_fog(biome, 39.0, Some(deep)), clear_fog(biome, 39.0, Some(top))), (deep, top));
        }
        // From one deep sea into another.
        assert_eq!(clear_fog("minecraft:warm_ocean", 39.0, Some(bedrock::CLEAR[0][1])), bedrock::CLEAR[1][1]);
        let files = bedrock::files(&Look::read("").0);
        for id in bedrock::CLEAR.concat() {
            assert!(files.iter().any(|f| f.1.pointer("/minecraft:fog_settings/description/identifier").is_some_and(|i| i == id)), "{id}");
        }
    }
}
