//! The stronger monsters: each new biome has a kind of its own.

use flint_plugin::prelude::*;

/// What an elite's blow or its death does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trick {
    /// Its blows give this effect: id, seconds, level.
    Hit(&'static str, u32, u8),
    /// Its blows set alight for so many ticks.
    Ignite(u32),
    /// It bursts when it dies.
    Burst,
    /// It leaves a cloud of poison when it dies.
    Cloud,
    /// It gives a part of each blow back.
    Thorns,
}

pub struct Elite {
    pub id: &'static str,
    pub name: &'static str,
    /// The biome below `emberdeep:` and the monster it comes from.
    pub biome: &'static str,
    pub from: &'static str,
    /// Times the monster's health and speed; added to its damage.
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
    pub scale: f64,
    pub particle: &'static str,
    pub tricks: &'static [Trick],
    /// What it holds and wears: slot and item.
    pub gear: &'static [(EquipmentSlot, &'static str)],
    /// The shard it may leave.
    pub shard: &'static str,
}

use EquipmentSlot::{Chest, Feet, Head, Legs, MainHand};
use Trick::*;

pub static ELITES: &[Elite] = &[
    Elite { id: "prism_piglin", name: "Prism Piglin", biome: "quartz_steppe", from: "piglin", health: 40.0, damage: 6.0, speed: 0.36, scale: 1.15, particle: "minecraft:end_rod", tricks: &[Thorns], gear: &[(Head, "minecraft:diamond_helmet"), (Chest, "minecraft:iron_chestplate"), (MainHand, "minecraft:golden_sword")], shard: "rime_shard" },
    Elite { id: "ash_stalker", name: "Ash Stalker", biome: "ashfall", from: "wither_skeleton", health: 45.0, damage: 5.0, speed: 0.3, scale: 1.1, particle: "minecraft:white_ash", tricks: &[Hit("minecraft:blindness", 3, 0)], gear: &[(MainHand, "emberdeep:ash_reaper")], shard: "ember_shard" },
    Elite { id: "fen_stinger", name: "Fen Stinger", biome: "sulfur_fens", from: "bogged", health: 36.0, damage: 4.0, speed: 0.27, scale: 1.1, particle: "minecraft:item_slime", tricks: &[Cloud], gear: &[(MainHand, "minecraft:bow"), (Head, "minecraft:turtle_helmet")], shard: "ember_shard" },
    Elite { id: "dune_reaver", name: "Dune Reaver", biome: "red_dunes", from: "husk", health: 50.0, damage: 6.0, speed: 0.3, scale: 1.2, particle: "minecraft:ash", tricks: &[Hit("minecraft:weakness", 6, 0)], gear: &[(MainHand, "minecraft:iron_axe"), (Chest, "minecraft:golden_chestplate"), (Legs, "minecraft:golden_leggings")], shard: "ember_shard" },
    Elite { id: "charwood_burner", name: "Charwood Burner", biome: "charwood", from: "wither_skeleton", health: 40.0, damage: 5.0, speed: 0.28, scale: 1.05, particle: "minecraft:flame", tricks: &[Ignite(80), Burst], gear: &[(MainHand, "minecraft:stone_axe"), (Head, "minecraft:leather_helmet")], shard: "ember_shard" },
    Elite { id: "silkweaver", name: "Silkweaver", biome: "hanging_gardens", from: "cave_spider", health: 30.0, damage: 3.0, speed: 0.34, scale: 1.7, particle: "minecraft:spore_blossom_air", tricks: &[Hit("minecraft:slowness", 4, 2)], gear: &[], shard: "rime_shard" },
    Elite { id: "rift_spawn", name: "Rift Spawn", biome: "magma_rifts", from: "magma_cube", health: 40.0, damage: 7.0, speed: 0.45, scale: 1.0, particle: "minecraft:lava", tricks: &[Ignite(60), Burst], gear: &[], shard: "ember_shard" },
    Elite { id: "rimebound", name: "Rimebound", biome: "soulfrost", from: "stray", health: 40.0, damage: 4.0, speed: 0.27, scale: 1.15, particle: "minecraft:snowflake", tricks: &[Hit("minecraft:slowness", 5, 1)], gear: &[(MainHand, "minecraft:bow"), (Head, "emberdeep:rime_helmet"), (Chest, "emberdeep:rime_chestplate"), (Legs, "emberdeep:rime_leggings"), (Feet, "emberdeep:rime_boots")], shard: "rime_shard" },
    Elite { id: "gilded_champion", name: "Gilded Champion", biome: "gilded_hollows", from: "piglin", health: 55.0, damage: 7.0, speed: 0.36, scale: 1.25, particle: "minecraft:wax_on", tricks: &[], gear: &[(Head, "minecraft:golden_helmet"), (Chest, "minecraft:golden_chestplate"), (Legs, "minecraft:golden_leggings"), (Feet, "minecraft:golden_boots"), (MainHand, "minecraft:golden_axe")], shard: "ember_shard" },
    Elite { id: "spire_watcher", name: "Spire Watcher", biome: "weeping_spires", from: "enderman", health: 60.0, damage: 8.0, speed: 0.32, scale: 1.15, particle: "minecraft:portal", tricks: &[Hit("minecraft:levitation", 2, 1)], gear: &[], shard: "rime_shard" },
];

pub fn named(id: &str) -> Option<&'static Elite> {
    ELITES.iter().find(|e| e.id == id)
}

/// The elite that a monster in a biome can be.
pub fn elite_for(mob: &str, biome: &str) -> Option<&'static Elite> {
    let (mob, biome) = (mob.strip_prefix("minecraft:")?, biome.strip_prefix("emberdeep:")?);
    ELITES.iter().find(|e| e.from == mob && e.biome == biome)
}

/// Whether any elite comes from this monster: a quick look before asking for more.
pub fn may_be(mob: &str) -> bool {
    mob.strip_prefix("minecraft:").is_some_and(|m| ELITES.iter().any(|e| e.from == m))
}

impl Elite {
    /// The monster's data (SNBT) that makes it one.
    pub fn data(&self, strength: f64) -> String {
        let health = (self.health * strength).clamp(1.0, 1024.0);
        let attrs: Vec<String> = [("max_health", health), ("attack_damage", self.damage * strength), ("movement_speed", self.speed), ("scale", self.scale), ("follow_range", 32.0), ("knockback_resistance", 0.3)]
            .iter()
            .map(|(n, v)| format!("{{id:\"minecraft:{n}\",base:{v:.3}d}}"))
            .collect();
        let size = if self.from == "magma_cube" { ",Size:2" } else { "" };
        format!("{{CustomName:\"§c{}\",CanPickUpLoot:0b{size},attributes:[{}],Health:{health:.1}f}}", self.name, attrs.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;

    #[test]
    fn elites_come_from_what_lives_in_their_biome() {
        for e in ELITES {
            let path = format!("emberdeep/worldgen/biome/{}.json", e.biome);
            let (_, bytes) = FILES.iter().find(|(f, _)| *f == path).unwrap_or_else(|| panic!("{path}"));
            assert!(std::str::from_utf8(bytes).unwrap().contains(&format!("\"minecraft:{}\"", e.from)), "{} never spawns in {}", e.from, e.biome);
            assert!(elite_for(&format!("minecraft:{}", e.from), &format!("emberdeep:{}", e.biome)).is_some_and(|f| f.id == e.id));
        }
        assert!(elite_for("minecraft:piglin", "minecraft:crimson_forest").is_none() && !may_be("minecraft:cow"));
    }
}
