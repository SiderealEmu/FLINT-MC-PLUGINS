//! The creatures of the new lands, and the stronger ones among them.

use flint_plugin::prelude::*;

const ZOMBIE: &str = "minecraft:zombie";

macro_rules! shape {
    ($id:literal) => {
        MobShape::new(include_str!(concat!("../assets/mobs/", $id, ".geo.json")), include_bytes!(concat!("../assets/mobs/", $id, ".png")))
            .animations(include_str!(concat!("../assets/mobs/", $id, ".animation.json")))
            .head("head")
    };
}
macro_rules! mob {
    ($id:literal, $name:literal, $like:expr) => {
        CustomMob::new($id, $name, $like).shape(shape!($id)).egg(include_bytes!(concat!("../assets/mobs/", $id, "_egg.png")))
    };
}

/// One that walks and strikes like a zombie, but is none.
fn walker(m: CustomMob) -> CustomMob {
    m.data("{IsBaby:0b,CanBreakDoors:0b,CanPickUpLoot:0b}").burns_in_daylight(false).attribute("minecraft:spawn_reinforcements", 0.0)
}

/// The creatures; `new_end`: they turn up by themselves in its lands.
pub fn mobs(new_end: bool) -> Vec<CustomMob> {
    let at = |m: CustomMob, spawns: &[(&[&str], u16, u8, u8)]| if new_end { spawns.iter().fold(m, |m, (biomes, weight, min, max)| m.spawns(biomes, *weight, *min, *max)) } else { m };
    vec![
        // ---- gentle ones
        at(
            mob!("stargrazer", "Stargrazer", "minecraft:sniffer")
                .health(26.0)
                .speed(0.12)
                .drops("lastlight:raw_venison", 1, 3)
                .drops("lastlight:void_silk", 0, 1)
                .experience(3)
                .sounds("minecraft:entity.goat.ambient", "minecraft:entity.goat.hurt", "minecraft:entity.goat.death"),
            &[(&["lastlight:moonmoss_meadow"], 14, 2, 4), (&["lastlight:aerie"], 8, 1, 3), (&["lastlight:lumen_hollows"], 5, 1, 2)],
        ),
        at(
            mob!("lanternmoth", "Lanternmoth", "minecraft:allay")
                .health(8.0)
                .size(1.3)
                .data("{CanPickUpLoot:0b}")
                .drops("minecraft:glowstone_dust", 0, 2)
                .experience(1)
                .sounds("minecraft:entity.bat.ambient", "minecraft:entity.bat.hurt", "minecraft:entity.bat.death"),
            &[(&["lastlight:gloamwood"], 12, 1, 3), (&["lastlight:lumen_hollows"], 14, 1, 3), (&["lastlight:moonmoss_meadow"], 6, 1, 2), (&["lastlight:aerie"], 12, 1, 3)],
        ),
        at(
            mob!("drifter", "Drifter", "minecraft:allay")
                .health(20.0)
                .size(2.2)
                .data("{CanPickUpLoot:0b}")
                .drops("lastlight:void_silk", 1, 2)
                .drops("minecraft:phantom_membrane", 0, 1)
                .experience(3)
                .sounds("minecraft:entity.phantom.flap", "minecraft:entity.phantom.hurt", "minecraft:entity.phantom.death"),
            &[(&["lastlight:void_reef"], 14, 1, 3), (&["lastlight:aerie"], 8, 1, 2), (&["lastlight:dust_sea"], 8, 1, 2), (&["lastlight:glass_wastes"], 5, 1, 1), (&["minecraft:small_end_islands"], 6, 1, 1)],
        ),
        // ---- the others
        at(
            walker(mob!("gloamling", "Gloamling", ZOMBIE))
                .health(18.0)
                .damage(4.0)
                .speed(0.31)
                .size(0.75)
                .drops("lastlight:gloam_leaves", 0, 2)
                .drops("minecraft:ender_pearl", 0, 1)
                .experience(5)
                .sounds("minecraft:entity.fox.sniff", "minecraft:entity.fox.hurt", "minecraft:entity.fox.death"),
            &[(&["lastlight:gloamwood"], 34, 2, 4), (&["lastlight:chorus_tangle"], 14, 1, 3)],
        ),
        at(
            mob!("shardback", "Shardback", "minecraft:spider")
                .health(24.0)
                .damage(5.0)
                .speed(0.27)
                .attribute("minecraft:armor", 8.0)
                .drops("minecraft:amethyst_shard", 1, 4)
                .experience(6)
                .sounds("minecraft:block.amethyst_block.step", "minecraft:block.amethyst_block.hit", "minecraft:block.amethyst_cluster.break"),
            &[(&["lastlight:glass_wastes"], 30, 1, 3), (&["lastlight:rimeglass_shelf"], 12, 1, 2), (&["lastlight:lumen_hollows"], 8, 1, 2)],
        ),
        at(
            walker(mob!("riftstalker", "Riftstalker", ZOMBIE))
                .health(26.0)
                .damage(6.0)
                .speed(0.34)
                .attribute("minecraft:follow_range", 28.0)
                .drops("minecraft:ender_pearl", 0, 2)
                .drops("minecraft:bone", 0, 2)
                .experience(8)
                .sounds("minecraft:entity.wolf.growl", "minecraft:entity.wolf.hurt", "minecraft:entity.wolf.death"),
            &[(&["lastlight:dust_sea"], 20, 1, 3), (&["lastlight:starfall_fields"], 16, 1, 2), (&["lastlight:void_reef"], 5, 1, 1)],
        ),
        at(
            walker(mob!("husher", "Husher", ZOMBIE))
                .health(30.0)
                .damage(6.0)
                .speed(0.21)
                .drops("minecraft:paper", 0, 2)
                .drops("minecraft:echo_shard", 0, 1)
                .experience(8)
                .sounds("minecraft:entity.warden.heartbeat", "minecraft:entity.enderman.hurt", "minecraft:entity.warden.sonic_charge"),
            &[(&["lastlight:umbral_reach"], 24, 1, 2)],
        ),
        at(
            mob!("voidwisp", "Voidwisp", "minecraft:blaze")
                .health(16.0)
                .damage(4.0)
                .drops("minecraft:glowstone_dust", 0, 3)
                .drops("minecraft:blaze_powder", 0, 1)
                .experience(8)
                .sounds("minecraft:block.beacon.ambient", "minecraft:entity.allay.hurt", "minecraft:entity.allay.death"),
            &[(&["lastlight:starfall_fields"], 12, 1, 2), (&["lastlight:lumen_hollows"], 10, 1, 2), (&["lastlight:umbral_reach"], 6, 1, 1)],
        ),
    ]
}

/// What a stronger one's blow or its death does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trick {
    /// Its blows give this effect: id, seconds, level.
    Hit(&'static str, u32, u8),
    /// It bursts when it dies.
    Burst,
    /// It gives a part of each blow back.
    Thorns,
}

pub struct Elite {
    pub id: &'static str,
    pub name: &'static str,
    /// The biome below `lastlight:` and the monster it comes from.
    pub land: &'static str,
    pub from: &'static str,
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
    pub scale: f64,
    pub tricks: &'static [Trick],
}

use Trick::*;

const GLOAMLING: &str = "lastlight:gloamling";
const SHARDBACK: &str = "lastlight:shardback";
const RIFTSTALKER: &str = "lastlight:riftstalker";
const ENDERMAN: &str = "minecraft:enderman";

pub static ELITES: &[Elite] = &[
    Elite { id: "gloam_elder", name: "Gloam Elder", land: "gloamwood", from: GLOAMLING, health: 60.0, damage: 8.0, speed: 0.32, scale: 1.25, tricks: &[Hit("minecraft:slowness", 4, 1)] },
    Elite { id: "tangle_thief", name: "Tangle Thief", land: "chorus_tangle", from: GLOAMLING, health: 48.0, damage: 7.0, speed: 0.38, scale: 0.95, tricks: &[Hit("minecraft:levitation", 2, 1)] },
    Elite { id: "prismback", name: "Prismback", land: "glass_wastes", from: SHARDBACK, health: 70.0, damage: 9.0, speed: 0.28, scale: 1.6, tricks: &[Thorns, Burst] },
    Elite { id: "rimeback", name: "Rimeback", land: "rimeglass_shelf", from: SHARDBACK, health: 64.0, damage: 8.0, speed: 0.27, scale: 1.5, tricks: &[Thorns, Hit("minecraft:slowness", 5, 1)] },
    Elite { id: "dune_hound", name: "Dune Hound", land: "dust_sea", from: RIFTSTALKER, health: 65.0, damage: 10.0, speed: 0.37, scale: 1.35, tricks: &[Hit("minecraft:weakness", 6, 0)] },
    Elite { id: "starved_hound", name: "Starved Hound", land: "starfall_fields", from: RIFTSTALKER, health: 60.0, damage: 10.0, speed: 0.38, scale: 1.3, tricks: &[Burst] },
    Elite { id: "unspoken", name: "The Unspoken", land: "umbral_reach", from: "lastlight:husher", health: 80.0, damage: 10.0, speed: 0.24, scale: 1.35, tricks: &[Hit("minecraft:blindness", 4, 0)] },
    Elite { id: "hollow_flame", name: "Hollow Flame", land: "lumen_hollows", from: "lastlight:voidwisp", health: 48.0, damage: 7.0, speed: 0.26, scale: 1.7, tricks: &[Burst] },
    Elite { id: "meadow_watcher", name: "Meadow Watcher", land: "moonmoss_meadow", from: ENDERMAN, health: 80.0, damage: 11.0, speed: 0.33, scale: 1.2, tricks: &[Hit("minecraft:mining_fatigue", 6, 0)] },
    Elite { id: "reef_warden", name: "Reef Warden", land: "void_reef", from: ENDERMAN, health: 75.0, damage: 10.0, speed: 0.33, scale: 1.2, tricks: &[Hit("minecraft:levitation", 2, 1)] },
];

pub fn elite(id: &str) -> Option<&'static Elite> {
    ELITES.iter().find(|e| e.id == id)
}

/// The stronger one that a monster in a biome can be.
pub fn elite_for(mob: &str, biome: &str) -> Option<&'static Elite> {
    let land = biome.strip_prefix("lastlight:")?;
    ELITES.iter().find(|e| e.from == mob && e.land == land)
}

/// Whether any comes from this monster: a quick look before asking for more.
pub fn may_be(mob: &str) -> bool {
    ELITES.iter().any(|e| e.from == mob)
}

impl Elite {
    /// The monster's data (SNBT) that makes it one.
    pub fn data(&self, strength: f64) -> String {
        let health = (self.health * strength).clamp(1.0, 1024.0);
        let attrs: Vec<String> = [("max_health", health), ("attack_damage", self.damage * strength), ("movement_speed", self.speed), ("scale", self.scale), ("follow_range", 32.0), ("knockback_resistance", 0.4)]
            .iter()
            .map(|(n, v)| format!("{{id:\"minecraft:{n}\",base:{v:.3}d}}"))
            .collect();
        format!("{{CustomName:\"§c{}\",attributes:[{}],Health:{health:.1}f}}", self.name, attrs.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FILES;

    #[test]
    fn stronger_ones_come_from_what_lives_in_their_land() {
        let ours = mobs(true);
        for e in ELITES {
            let path = format!("lastlight/worldgen/biome/{}.json", e.land);
            let (_, bytes) = FILES.iter().find(|(f, _)| *f == path).unwrap_or_else(|| panic!("{path}"));
            let of_the_game = std::str::from_utf8(bytes).unwrap().contains(&format!("\"{}\"", e.from));
            let own = ours.iter().any(|m| format!("lastlight:{}", m.name) == e.from && m.spawns.iter().any(|s| s.biomes.contains(&format!("lastlight:{}", e.land))));
            assert!(of_the_game || own, "{} never spawns in {}", e.from, e.land);
            assert!(elite_for(e.from, &format!("lastlight:{}", e.land)).is_some_and(|f| f.id == e.id));
        }
        assert!(elite_for(ENDERMAN, "minecraft:the_end").is_none() && !may_be("minecraft:cow"));
    }

    #[test]
    fn creatures_live_in_lands_there_are() {
        for m in mobs(true) {
            assert!(!m.spawns.is_empty() && m.name.len() <= 11, "{}", m.name);
            for b in m.spawns.iter().flat_map(|s| &s.biomes) {
                assert!(b.starts_with("minecraft:") || crate::land::named(b).is_some(), "{b}");
            }
        }
        assert!(mobs(false).iter().all(|m| m.spawns.is_empty()));
    }
}
