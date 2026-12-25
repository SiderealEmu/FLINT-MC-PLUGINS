//! Small questions about the world that several parts ask, chance, and how things look and sound.

use flint_plugin::prelude::*;

/// A small random number generator (xorshift64*).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// 0.0 up to 1.0.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    /// 0 up to `n` (0 when there is nothing to pick from).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() >> 33) as usize % n }
    }
    /// `lo` up to and including `hi`.
    pub fn between(&mut self, lo: u32, hi: u32) -> u32 {
        lo + self.below(hi.saturating_sub(lo) as usize + 1) as u32
    }
    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
        from.get(self.below(from.len()))
    }
}

pub fn id_of(block: &str) -> &str {
    block.split('[').next().unwrap_or(block)
}

pub fn is_water(p: BlockPos) -> bool {
    server::get_fluid(p).is_some_and(|f| f.id == "minecraft:water")
}

/// Whether a player can be hurt.
pub fn fights(p: &Player) -> bool {
    matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
}

pub fn particles(id: &str, at: Location, count: u32, spread: f64, speed: f32) {
    let _ = server::spawn_particle(id, at, count, Vec3::new(spread, spread, spread), speed, None);
}

pub fn sound(id: &str, at: Location, volume: f32, pitch: f32) {
    if !id.is_empty() {
        server::play_sound(id, at, volume, pitch, None);
    }
}

pub fn effect(p: &Player, id: &str, seconds: u32, amplifier: u8) {
    p.add_effect(&format!("minecraft:{id}"), seconds, amplifier);
}

/// Whether it holds this in its main hand.
pub fn held(p: &Player) -> &str {
    p.held_item.as_ref().map_or("", |i| i.id.as_str())
}

/// What animals that hunt are afraid of.
pub fn is_fire(item: &str) -> bool {
    matches!(item.trim_start_matches("minecraft:"), "torch" | "soul_torch" | "copper_torch" | "lantern" | "soul_lantern" | "copper_lantern" | "campfire" | "soul_campfire" | "lava_bucket" | "fire_charge" | "flint_and_steel" | "blaze_rod")
}

/// What stands here to walk on, of the kinds that nobody builds with: ground an animal comes to.
fn is_ground(block: &str) -> bool {
    let id = id_of(block);
    let name = id.split_once(':').map_or(id, |b| b.1);
    server::has_tag(TagKind::Block, id, "minecraft:dirt")
        || matches!(
            name,
            "grass_block" | "podzol" | "mycelium" | "sand" | "red_sand" | "gravel" | "snow_block" | "stone" | "calcite" | "andesite" | "diorite" | "granite" | "tuff" | "sandstone" | "red_sandstone" | "terracotta" | "packed_ice" | "ice" | "mud" | "clay" | "coarse_dirt" | "moss_block" | "pale_moss_block" | "end_stone"
        )
        || (name.ends_with("_terracotta") && !name.contains("glazed"))
}

/// Whether feet and heads may be here: air, grass, flowers, a little snow.
pub fn is_open(block: &str) -> bool {
    server::get_block_info(block).is_some_and(|i| !i.solid) && !block.starts_with("minecraft:lava") && !id_of(block).ends_with("fire")
}

/// The ground under the sky in a column, below trees; or the water, if `water`. None: nothing
/// loaded, or something somebody built.
pub fn surface(dimension: Dimension, x: i32, z: i32, water: bool) -> Option<Location> {
    let top = server::highest_block(dimension, x, z)?;
    let at = |y: i32| BlockPos { dimension, x, y, z };
    let mut open = 0;
    for y in (top - 34..=top).rev() {
        let block = server::get_block(at(y));
        if block.starts_with("minecraft:water") {
            return (water && open >= 1).then_some(Location { dimension, x: x as f64 + 0.5, y: y as f64 + 0.9, z: z as f64 + 0.5, yaw: 0.0, pitch: 0.0 });
        }
        if is_open(&block) {
            open += 1;
        } else if server::has_tag(TagKind::Block, id_of(&block), "minecraft:leaves") || server::has_tag(TagKind::Block, id_of(&block), "minecraft:logs") || id_of(&block).ends_with("bamboo") {
            open = 0;
        } else if is_ground(&block) {
            // (At the very top there is nothing but air above.)
            return (!water && (open >= 2 || y + open == top)).then_some(Location { dimension, x: x as f64 + 0.5, y: y as f64 + 1.0, z: z as f64 + 0.5, yaw: 0.0, pitch: 0.0 });
        } else {
            return None;
        }
    }
    None
}

/// The floor of a cave near a height: where there is no sky.
pub fn cave_floor(from: Location) -> Option<Location> {
    let b = from.block();
    let mut open = 0;
    for dy in (-14..=10).rev() {
        let block = server::get_block(b.offset(0, dy, 0));
        if block.starts_with("minecraft:lava") {
            open = 0;
        } else if is_open(&block) {
            open += 1;
        } else if open >= 2 {
            return Some(Location { y: (b.y + dy + 1) as f64, ..from });
        } else {
            open = 0;
        }
    }
    None
}

/// Whether there is water around a spot at the height of its ground.
pub fn by_water(l: &Location) -> bool {
    let b = l.block();
    [(4, 0), (-4, 0), (0, 4), (0, -4), (8, 0), (-8, 0), (0, 8), (0, -8)].iter().any(|(x, z)| is_water(b.offset(*x, -1, *z)) || is_water(b.offset(*x, -2, *z)))
}

pub fn peaceful() -> bool {
    server::run_command("difficulty").iter().any(|l| l.contains("Peaceful"))
}

pub fn is_night() -> bool {
    (12_600..23_400).contains(&server::time_of_day())
}

/// Tell the story plugin (if there is one) that a player did something worth a quest.
pub fn did(uuid: &str, what: &str) {
    server::publish("saga:did", &format!("{uuid} wilderkin:{what} 1"));
}

/// Something small in a player's hands, or at their feet if those are full.
pub fn give(p: &Player, item: &ItemStack) {
    if p.give_stack(item).is_err() {
        let _ = server::drop_item(item, p.location);
    }
}

pub fn is_air(block: &str) -> bool {
    matches!(id_of(block), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}
