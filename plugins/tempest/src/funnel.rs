//! Tornadoes: a funnel of turning rings that hangs from the clouds, what it pulls along, and what
//! it tears up where it goes.

use crate::config::{Config, Spare, Tears};
use crate::feats;
use crate::feel::particle;
use crate::ground::spared;
use crate::id_of;
use crate::storms::{Dice, Funnel, smooth};
use flint_plugin::prelude::*;
use flint_plugin::warn;

/// Every so many ticks it moves.
pub const BEAT: u64 = 2;
/// It has a ring for every so many blocks of its height, so that a tall one stays as slender, and so many
/// at least. Each is wider than the one below it and a third as high as wide.
const RING_EACH: f64 = 9.5;
const RINGS: usize = 14;
/// How high it is at least and at most, whatever the clouds do.
const TALL: (f64, f64) = (50.0, 260.0);
/// So far above its picture a ring's entity stands. (Bedrock's stands half a model lower than ours, and
/// draws the picture as dark as it is there: in the ground, black.)
const LIFT: f64 = 8.0;
/// How much of a ring's height the next one leaves in sight.
const SHOWS: f64 = 0.8;
/// How far around its foot it pulls.
const REACH: f64 = 46.0;
/// How high it lifts things, and players.
const HIGH: f64 = 42.0;
const HIGH_PLAYERS: f64 = 13.0;
/// So many blocks fly about at once.
const FLYING: usize = 50;
/// It is only made where somebody is within so many blocks.
pub const SEEN: f64 = 230.0;

pub struct Twister {
    dimension: Dimension,
    ground: f64,
    base: f64,
    /// Those that are down already.
    rings: Vec<Option<i32>>,
    lid: Option<i32>,
    flying: Vec<(u64, i32)>,
    /// Where it is now, as others need it.
    pub at: Location,
    pub grown: f64,
}

/// How many rings a funnel has that reaches so high.
fn count(high: f64) -> usize {
    ((high / RING_EACH).round() as usize).max(RINGS)
}

/// Width and middle of each ring, for a funnel of so many that reaches so high.
fn shape(foot: f64, high: f64, rings: usize) -> Vec<(f64, f64)> {
    let widths = |grows: f64| (0..rings).map(move |n| foot * 1.6 * grows.powi(n as i32));
    let reaches = |grows: f64| widths(grows).map(|w| w / 3.0 * SHOWS).sum::<f64>();
    // Bedrock draws a model at one size on every axis, so none can be stretched: they widen just
    // so quickly that together they reach the clouds.
    let (mut low, mut top) = (1.02, 1.5);
    for _ in 0..30 {
        let grows = (low + top) / 2.0;
        if reaches(grows) < high { low = grows } else { top = grows }
    }
    let pressed = (high / reaches(low)).min(1.0);
    let mut y = 0.0;
    widths(low)
        .map(|w| {
            let tall = w / 3.0 * SHOWS * pressed;
            y += tall;
            (w, y - tall / 2.0)
        })
        .collect()
}

fn put(model: &str, at: Location, scale: f64, spin: f32) -> Result<i32, String> {
    let id = server::spawn_model(model, at.offset(0.0, LIFT, 0.0), ModelPose::new(0.0, 0.0))?;
    server::set_saved(id, false)?;
    server::merge_entity_data(id, &format!("{{transformation:{{translation:[0f,{:.1}f,0f],scale:[{scale:.2}f,{scale:.2}f,{scale:.2}f]}},view_range:12f,brightness:{{sky:12,block:0}}}}", -LIFT))?;
    server::spin_model(id, ModelAxis::Y, spin)?;
    Ok(id)
}

/// Earth and stone: it takes the grass off them, and digs no holes.
fn earth(id: &str) -> bool {
    let n = id.trim_start_matches("minecraft:");
    ["dirt", "grass_block", "podzol", "mycelium", "sand", "gravel", "stone", "clay", "mud", "terracotta", "deepslate", "ice", "snow_block", "sandstone", "farmland", "path", "granite", "diorite", "andesite", "calcite", "tuff", "ore", "bedrock"]
        .iter()
        .any(|w| n == *w || n.strip_suffix(w).is_some_and(|b| b.ends_with('_') && !b.contains("brick") && !b.contains("polished") && !b.contains("cut") && !b.contains("smooth")))
}

/// What grew by itself, as far as one can tell.
fn grown(id: &str) -> bool {
    let n = id.trim_start_matches("minecraft:");
    ["_leaves", "_log", "_wood", "_stem", "_sapling", "grass", "fern", "flower", "_tulip", "bush", "vine", "mushroom", "cactus", "bamboo", "sugar_cane", "snow", "_orchid", "daisy", "poppy", "dandelion", "allium", "wheat", "carrots", "potatoes", "pumpkin", "melon", "roots", "petals", "litter"]
        .iter()
        .any(|w| n.ends_with(w))
}

/// A block state as SNBT.
fn state(block: &str) -> String {
    let props: Vec<String> = block
        .split_once('[')
        .map(|(_, p)| p.trim_end_matches(']').split(',').filter_map(|kv| kv.split_once('=')).map(|(k, v)| format!("{k}:\"{v}\"")).collect())
        .unwrap_or_default();
    format!("{{Name:\"{}\",Properties:{{{}}}}}", id_of(block), props.join(","))
}

impl Twister {
    pub fn new(dimension: Dimension, base: f64) -> Twister {
        Twister { dimension, ground: f64::NAN, base, rings: Vec::new(), lid: None, flying: Vec::new(), at: Location::in_dimension(dimension, 0.0, 0.0, 0.0), grown: 0.0 }
    }

    /// Take it out of the world.
    pub fn gone(&mut self) {
        for r in self.rings.iter_mut().filter_map(Option::take) {
            server::remove_entity(r);
        }
        if let Some(l) = self.lid.take() {
            server::remove_entity(l);
        }
    }

    pub fn beat(&mut self, f: &Funnel, cfg: &Config, (spawn, others): (&Location, &[Spare]), griefing: bool, now: u64, dice: &mut Dice) {
        let Some(y) = server::highest_block(self.dimension, f.x.floor() as i32, f.z.floor() as i32) else {
            return self.gone();
        };
        // Over trees and houses it does not hop: the ground is what most of its foot stands on.
        let y = y as f64 + 1.0;
        self.ground = if self.ground.is_nan() { y } else { self.ground + (y - self.ground).clamp(-0.15, 0.08) };
        self.at = Location::in_dimension(self.dimension, f.x, self.ground, f.z);
        self.grown = f.grown;
        self.draw(f, cfg, now);
        self.dust(f, cfg, now, dice);
        if f.grown > 0.95 {
            self.pull(cfg, (spawn, others), dice);
            if griefing && cfg.tornado.tears != Tears::Nothing {
                self.tear(cfg, (spawn, others), now, dice);
            }
        }
        self.flying.retain(|(until, id)| {
            let there = server::get_entity(*id).is_some();
            if there && now >= *until {
                server::remove_entity(*id);
            }
            there && now < *until
        });
    }

    fn draw(&mut self, f: &Funnel, cfg: &Config, now: u64) {
        let high = (self.base - self.ground).clamp(TALL.0, TALL.1);
        let t = now as f64 / 20.0;
        let place = |h: f64| {
            // It bends like a rope, most in the middle.
            let bend = (h / high * std::f64::consts::PI).sin() * high * 0.07;
            self.at.offset((t * 0.31 + h * 0.035).sin() * bend, h, (t * 0.27 + h * 0.028).cos() * bend)
        };
        if self.rings.is_empty() {
            self.rings = vec![None; count(high)];
        }
        let rings = shape(cfg.tornado.foot, high, self.rings.len());
        let (at_lid, widest) = (place(high), rings[rings.len() - 1].0);
        if now % 40 < BEAT {
            // Those that were taken away (/kill) come back.
            for r in self.rings.iter_mut().chain([&mut self.lid]) {
                *r = r.filter(|id| server::get_entity(*id).is_some());
            }
        }
        let mut trouble = None;
        for (n, (width, height)) in rings.into_iter().enumerate() {
            // It comes down from the clouds.
            let there = height > high * (1.0 - f.grown);
            match self.rings[n] {
                Some(r) if there => _ = server::teleport(r, place(height).offset(0.0, LIFT, 0.0)),
                Some(r) => {
                    server::remove_entity(r);
                    self.rings[n] = None;
                }
                None if there => {
                    let spin = 34.0 / (1.0 + n as f32 * 0.22);
                    // Rings are wide enough to hide where one ends: each is a little higher than its share.
                    match put("tempest:ring", place(height), width / 3.0, spin) {
                        Ok(r) => self.rings[n] = Some(r),
                        Err(e) => trouble = Some(e),
                    }
                }
                None => {}
            }
        }
        match self.lid {
            Some(l) => _ = server::teleport(l, at_lid.offset(0.0, LIFT, 0.0)),
            None if f.grown > 0.0 => match put("tempest:lid", at_lid, widest * 2.4 / 3.0, 1.6) {
                Ok(l) => self.lid = Some(l),
                Err(e) => trouble = Some(e),
            },
            None => {}
        }
        if let Some(e) = trouble {
            warn!("a tornado cannot be drawn: {e}");
        }
    }

    /// Dust and bits that go round its foot.
    fn dust(&self, f: &Funnel, cfg: &Config, now: u64, dice: &mut Dice) {
        let foot = cfg.tornado.foot;
        for n in 0..(9.0 * f.grown) as usize {
            let a = now as f64 * 0.21 + n as f64 * 0.7 + dice.part();
            let r = foot * dice.between((0.5, 1.7));
            let h = dice.part().powi(2) * 16.0;
            let at = self.at.offset(a.cos() * r, h, a.sin() * r);
            let to = Vec3::new(-a.sin() - 0.25 * a.cos(), dice.between((0.05, 0.4)), a.cos() - 0.25 * a.sin());
            if n % 3 == 0 {
                particle("bit", 0x6b5a42, dice.between((0.8, 1.8)), at, to, 0.75, None);
            } else {
                particle("clod", 0x7d7468, dice.between((1.2, 2.6)), at, to, 0.5, None);
            }
        }
    }

    /// Whatever moves is drawn in, round and up.
    fn pull(&self, cfg: &Config, (spawn, others): (&Location, &[Spare]), dice: &mut Dice) {
        if !cfg.tornado.throws {
            return;
        }
        let ours: Vec<i32> = self.rings.iter().flatten().copied().chain(self.lid).collect();
        for e in server::entities_near(self.at, REACH) {
            let k = e.kind.as_str();
            if ours.contains(&e.id) || ["_display", ":marker", ":interaction", "item_frame", ":painting", "leash_knot", ":lightning_bolt", "end_crystal", "ender_dragon", ":wither", ":warden"].iter().any(|w| k.ends_with(w)) {
                continue;
            }
            let player = server::get_player(e.id);
            if player.as_ref().is_some_and(|p| matches!(p.game_mode, GameMode::Creative | GameMode::Spectator)) {
                continue;
            }
            // Who lives in a place that stays whole stays too.
            if player.is_none() && spared(cfg, spawn, others, e.location.x, e.location.z) {
                continue;
            }
            let (dx, dz) = (e.location.x - self.at.x, e.location.z - self.at.z);
            let d = dx.hypot(dz).max(0.5);
            let h = e.location.y - self.at.y;
            if d > REACH || h < -6.0 {
                continue;
            }
            // A roof of stone keeps it off, one of leaves does not last.
            let b = e.location.block();
            if d > cfg.tornado.foot * 1.5 && server::highest_block(self.dimension, b.x, b.z).is_some_and(|y| y > b.y + 1) {
                continue;
            }
            let near = smooth(1.0 - d / REACH);
            let (ix, iz) = (-dx / d, -dz / d);
            let (to_middle, round) = (0.05 + 0.16 * near, 0.03 + 0.2 * near);
            let limit = if player.is_some() { HIGH_PLAYERS } else { HIGH };
            let core = d < cfg.tornado.foot * 1.4;
            let up = match core {
                true if h < limit => 0.25 + 0.06 * dice.part(),
                true => 0.08,
                false => 0.0,
            };
            // Out at the edge one can still get away.
            let hold = if player.as_ref().is_some_and(|p| p.sneaking) { 0.4 } else { 1.0 };
            let inward = if d < cfg.tornado.foot * 0.6 { -0.3 } else { 1.0 };
            let _ = server::add_velocity(e.id, Vec3::new((ix * to_middle * inward - iz * round) * hold * 0.6, up, (iz * to_middle * inward + ix * round) * hold * 0.6));
            if core && let Some(p) = &player && h > 3.0 {
                feats::give(p, "tempest:tornado");
            }
        }
    }

    fn tear(&mut self, cfg: &Config, (spawn, others): (&Location, &[Spare]), now: u64, dice: &mut Dice) {
        let foot = cfg.tornado.foot;
        for _ in 0..(foot * 1.8) as usize {
            let (a, r) = (dice.part() * std::f64::consts::TAU, foot * dice.part().sqrt() * 1.15);
            let (x, z) = ((self.at.x + a.cos() * r).floor(), (self.at.z + a.sin() * r).floor());
            if spared(cfg, spawn, others, x, z) {
                continue;
            }
            let Some(y) = server::highest_block(self.dimension, x as i32, z as i32) else { continue };
            let at = BlockPos::in_dimension(self.dimension, x as i32, y, z as i32);
            let block = server::block(at);
            let id = id_of(&block);
            if matches!(id, "minecraft:water" | "minecraft:lava") {
                if id.ends_with("water") {
                    particle("puff", 0xdfe9f0, 1.6, at.center().offset(0.0, 0.8, 0.0), Vec3::new(-a.sin(), 1.2, a.cos()), 0.5, None);
                }
                continue;
            }
            if earth(id) {
                let bare = match id {
                    "minecraft:grass_block" | "minecraft:podzol" | "minecraft:mycelium" | "minecraft:farmland" | "minecraft:dirt_path" => "minecraft:coarse_dirt",
                    _ => continue,
                };
                if dice.part() < 0.3 && server::set_block(at, bare).is_ok() && dice.part() < 0.3 {
                    self.fling(&block, at, now, dice);
                }
                continue;
            }
            if cfg.tornado.tears == Tears::Nature && !grown(id) {
                continue;
            }
            // Nobody's chest is emptied, and nothing solid as rock comes loose.
            if server::block_hardness(id).is_none_or(|h| h < 0.0 || h > cfg.tornado.hardest) || server::block_data(at).is_some() {
                continue;
            }
            let _ = server::break_block(at, dice.part() < 0.12);
            if server::get_block_info(&block).is_some_and(|b| b.full_cube) || dice.part() < 0.2 {
                self.fling(&block, at, now, dice);
            }
        }
    }

    /// A block goes flying. One in eight lands somewhere; the others break to pieces.
    fn fling(&mut self, block: &str, at: BlockPos, now: u64, dice: &mut Dice) {
        if self.flying.len() >= FLYING {
            return;
        }
        let lands = dice.part() < 0.12;
        let (dx, dz) = (at.x as f64 - self.at.x, at.z as f64 - self.at.z);
        let d = dx.hypot(dz).max(1.0);
        let data = format!(
            "{{BlockState:{},Time:1,DropItem:0b,CancelDrop:{}b,Motion:[{:.2}d,{:.2}d,{:.2}d]}}",
            state(block),
            u8::from(!lands),
            -dz / d * 0.6,
            dice.between((0.5, 0.95)),
            dx / d * 0.6
        );
        // (`spawn_entity` makes falling blocks by a command that tells the operators of each, in the chat.)
        let from = at.center().offset(0.0, 0.1, 0.0);
        let made = server::run_quietly(&format!("execute in {} run summon minecraft:falling_block {:.2} {:.2} {:.2} {data}", self.dimension.id(), from.x, from.y, from.z));
        match made {
            // The newest one there is it.
            Ok(_) => {
                let id = server::entities_near(from, 1.0).into_iter().filter(|e| e.kind == "minecraft:falling_block").map(|e| e.id).max();
                self.flying.extend(id.map(|id| (now + 260, id)));
            }
            Err(e) => warn!("{block} does not fly: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reaches_from_the_ground_to_the_clouds() {
        for high in [60.0, 120.0, 194.0, 240.0] {
            let n = count(high);
            let s = shape(9.0, high, n);
            assert!(s.windows(2).all(|w| w[1].0 > w[0].0 && w[1].1 > w[0].1));
            assert!(s[0].1 < 4.0 && s[n - 1].0 < 90.0 && s[n - 1].1 > high * 0.75 && s[n - 1].1 < high);
        }
    }

    #[test]
    fn it_takes_houses_and_leaves_the_ground() {
        for id in ["dirt", "grass_block", "coarse_dirt", "stone", "red_sand", "sandstone", "iron_ore", "deepslate_iron_ore", "white_terracotta", "packed_ice"] {
            assert!(earth(&format!("minecraft:{id}")), "{id}");
        }
        for id in ["oak_planks", "stone_bricks", "oak_log", "glass", "cut_sandstone", "polished_andesite", "white_wool", "short_grass"] {
            assert!(!earth(&format!("minecraft:{id}")), "{id}");
        }
        assert!(grown("minecraft:oak_leaves") && grown("minecraft:short_grass") && !grown("minecraft:oak_planks"));
        assert_eq!(state("minecraft:oak_log[axis=y]"), "{Name:\"minecraft:oak_log\",Properties:{axis:\"y\"}}");
        assert_eq!(state("minecraft:glass"), "{Name:\"minecraft:glass\",Properties:{}}");
    }
}
