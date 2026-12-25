//! Small questions about the world that several parts ask, and how things look and sound.

use flint_plugin::prelude::*;
use std::collections::HashSet;

pub fn up(l: &Location, h: f64) -> Location {
    l.offset(0.0, h, 0.0)
}

pub fn is_water(p: BlockPos) -> bool {
    server::get_fluid(p).is_some_and(|f| f.id == "minecraft:water")
}

pub fn solid(p: BlockPos) -> bool {
    server::get_block_info(&server::get_block(p)).is_none_or(|i| i.solid)
}

/// Everything `known` that is at most `reach` from one of the places, each once, and what it is known
/// as. A crowd costs one look, not one for everybody in it.
pub fn around<T>(places: &[Location], reach: f64, known: impl Fn(&Entity) -> Option<T>) -> Vec<(Entity, T)> {
    let mut seen = HashSet::new();
    let mut all = Vec::new();
    for b in crowd::balls(places, reach) {
        let near = |e: &Entity| places.iter().any(|p| p.distance(&e.location) <= reach);
        for e in server::entities_near(b.middle, b.radius) {
            if let Some(k) = known(&e).filter(|_| near(&e) && seen.insert(e.id)) {
                all.push((e, k));
            }
        }
    }
    all
}

/// Whether there is water over a player's eyes.
pub fn under_water(p: &Player) -> bool {
    is_water(p.eyes().block())
}

/// Whether a player is in water at all.
pub fn wet(p: &Player) -> bool {
    is_water(p.location.block()) || under_water(p)
}

/// Whether a player can be hurt.
pub fn fights(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

/// The ground below a point, at most `deep` blocks down: where feet would be.
pub fn floor(l: &Location, deep: i32) -> Option<Location> {
    let b = l.block();
    // Most of the way down is the same water.
    let mut last = String::new();
    let mut ground = |p: BlockPos| {
        let block = server::get_block(p);
        let new = block != last && server::get_block_info(&block).is_none_or(|i| i.solid);
        last = block;
        new
    };
    (0..=deep).find(|k| ground(b.offset(0, -k - 1, 0))).map(|k| Location { y: (b.y - k) as f64, ..*l })
}

pub fn particles(id: &str, at: &Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, *at, count, Vec3::new(spread, spread, spread), speed, None);
}

pub fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    server::play_sound(id, at, volume, pitch, None);
}

/// The direction from one point to another, of length 1, and how far it is.
pub fn way(a: &Location, b: &Location) -> (Vec3, f64) {
    let (x, y, z) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let far = (x * x + y * y + z * z).sqrt().max(0.001);
    (Vec3::new(x / far, y / far, z / far), far)
}

pub fn times(v: Vec3, k: f64) -> Vec3 {
    Vec3::new(v.x * k, v.y * k, v.z * k)
}

pub fn peaceful() -> bool {
    server::run_command("difficulty").iter().any(|l| l.contains("Peaceful"))
}

/// A mob that a player's weapon may reach by its power, beyond the one it hit.
pub fn hostile(e: &Entity) -> bool {
    const FRIENDS: &[&str] = &[
        "player", "villager", "wandering_trader", "iron_golem", "copper_golem", "snow_golem", "armor_stand", "mannequin", "wolf", "cat", "parrot", "horse", "donkey", "mule", "camel", "llama",
        "trader_llama", "allay", "happy_ghast", "strider", "skeleton_horse", "zombie_horse", "mooshroom", "axolotl", "fox", "nautilus", "zombie_nautilus", "bee", "cow", "sheep", "pig", "chicken",
        "goat", "rabbit", "turtle", "panda", "sniffer", "dolphin", "frog", "cod", "salmon", "tropical_fish", "pufferfish", "squid", "glow_squid", "tadpole",
    ];
    if e.health <= 0.0 {
        return false;
    }
    if let Some(own) = e.kind.strip_prefix("fathoms:") {
        return own != "pearlmonger" && crate::creatures::named(own).is_none_or(|c| c.is_monster());
    }
    // Townsfolk has people and guards of its own.
    !e.kind.starts_with("townsfolk:") && !FRIENDS.contains(&e.kind.strip_prefix("minecraft:").unwrap_or(&e.kind))
}

/// Tell the story plugin (if there is one) that a player did something worth a quest.
pub fn did(uuid: &str, what: &str) {
    server::publish("saga:did", &format!("{uuid} ocean:{what} 1"));
}
