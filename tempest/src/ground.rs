//! What the weather does to the land: lightning, crops, snow, and what lies about and blows away.

use crate::config::{Config, Spare};
use crate::feel::particle;
use crate::id_of;
use crate::storms::{Climate, Dice, Kind, Sky, Wind};
use flint_plugin::prelude::*;
use std::collections::VecDeque;

/// How deep a blizzard's snow gets, in layers.
const DEEPEST: u32 = 5;
/// So many places of deep snow are kept in mind.
const KEPT: usize = 6000;
const SNOW: &str = "snow";

/// The first air over the ground of a column, and the block below it.
fn top(dimension: Dimension, x: i32, z: i32) -> Option<(BlockPos, String)> {
    let y = server::highest_block(dimension, x, z)?;
    let at = BlockPos::in_dimension(dimension, x, y, z);
    Some((at, server::get_block(at)))
}

fn beside(at: &Location, reach: f64, dice: &mut Dice) -> (i32, i32) {
    ((at.x + dice.either() * reach).floor() as i32, (at.z + dice.either() * reach).floor() as i32)
}

/// Lightning goes for what stands highest, and one sees it coming.
pub struct Bolts {
    due: Vec<(u64, Location)>,
}

impl Bolts {
    pub fn new() -> Bolts {
        Bolts { due: Vec::new() }
    }

    /// Once a second for each group of players.
    pub fn choose(&mut self, near: &Location, thunder: f64, now: u64, dice: &mut Dice) {
        if dice.part() > thunder / 14.0 {
            return;
        }
        let best = (0..14)
            .filter_map(|_| {
                let (x, z) = beside(near, 70.0, dice);
                Some((x, server::highest_block(near.dimension, x, z)?, z))
            })
            .max_by_key(|(_, y, _)| *y);
        if let Some((x, y, z)) = best {
            self.due.push((now + 30, BlockPos::in_dimension(near.dimension, x, y + 1, z).center().offset(0.0, -0.5, 0.0)));
        }
    }

    /// `spared` says where a flash is only to be seen: no fire, no harm.
    pub fn beat(&mut self, now: u64, spared: impl Fn(&Location) -> bool) {
        self.due.retain(|(when, at)| {
            if now >= *when {
                server::strike_lightning(*at, spared(at));
                return false;
            }
            let _ = server::spawn_particle("minecraft:electric_spark", at.offset(0.0, 0.6, 0.0), 5, Vec3::new(0.3, 0.5, 0.3), 0.05, None);
            true
        });
    }
}

/// Rain on a field: now and then a plant gets one more turn to grow.
pub fn water_crops(near: &Location, rain: f64, dice: &mut Dice) {
    for _ in 0..(8.0 * rain) as usize {
        let (x, z) = beside(near, 40.0, dice);
        if let Some((at, block)) = top(near.dimension, x, z)
            && server::has_tag(TagKind::Block, id_of(&block), "minecraft:crops")
        {
            server::random_tick(at);
        }
    }
}

/// The deep snow blizzards left, so that it goes away again.
#[derive(Default)]
pub struct Snow {
    at: VecDeque<(i32, i32, i32)>,
    changed: bool,
}

fn layers(block: &str) -> Option<u32> {
    (id_of(block) == "minecraft:snow").then(|| block_property(block, "layers").and_then(|n| n.parse().ok()).unwrap_or(1))
}

impl Snow {
    pub fn load() -> Snow {
        let read = |t: &str| -> Option<(i32, i32, i32)> {
            let mut w = t.split(',').map(|n| n.parse().ok());
            Some((w.next()??, w.next()??, w.next()??))
        };
        Snow { at: server::storage_get(SNOW).iter().flat_map(|t| t.split(' ').filter_map(read).collect::<Vec<_>>()).collect(), changed: false }
    }

    pub fn save(&mut self) {
        if std::mem::take(&mut self.changed) {
            let text: Vec<String> = self.at.iter().map(|(x, y, z)| format!("{x},{y},{z}")).collect();
            if let Err(e) = server::storage_set(SNOW, &text.join(" ")) {
                flint_plugin::warn!("where deep snow lies is not kept: {e}");
            }
        }
    }

    pub fn pile(&mut self, near: &Location, strength: f64, dice: &mut Dice) {
        for _ in 0..(10.0 * strength) as usize {
            let (x, z) = beside(near, 36.0, dice);
            let Some((at, block)) = top(near.dimension, x, z) else { continue };
            // Flint lays the first layer itself, where snow falls and may lie.
            let Some(n) = layers(&block).filter(|n| *n < DEEPEST) else { continue };
            // It leans against what stands beside it.
            let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| server::get_block_info(&server::get_block(at.offset(*dx, 0, *dz))).is_some_and(|b| b.solid) || layers(&server::get_block(at.offset(*dx, 0, *dz))).is_some_and(|m| m > n));
            if (n < 2 || beside) && server::set_block_property(at, "layers", &(n + 1).to_string()).is_ok() && n == 1 {
                self.at.push_back((at.x, at.y, at.z));
                if self.at.len() > KEPT {
                    self.at.pop_front();
                }
                self.changed = true;
            }
        }
    }

    /// Some of it melts, down to the layer the game itself would have there. `keeps` says where it
    /// is not ours to melt, or snows still.
    pub fn melt(&mut self, dice: &mut Dice, keeps: impl Fn(BlockPos) -> bool) {
        for _ in 0..self.at.len().min(6) {
            let n = dice.next() as usize % self.at.len();
            let (x, y, z) = self.at[n];
            let at = BlockPos::new(x, y, z);
            if !server::is_loaded(at) || keeps(at) {
                continue;
            }
            match layers(&server::get_block(at)) {
                Some(l) if l > 1 => {
                    let _ = server::set_block_property(at, "layers", &(l - 1).to_string());
                }
                _ => {
                    self.at.swap_remove_back(n);
                    self.changed = true;
                    if self.at.is_empty() {
                        return;
                    }
                }
            }
        }
    }
}

/// What lies about or floats is carried along: items, empty boats, and what flies by itself.
pub fn carry(near: &Location, reach: f64, wind: Wind) {
    let strong = wind.strength();
    if strong < 0.5 {
        return;
    }
    for e in server::entities_near(*near, reach) {
        let by = match e.kind.as_str() {
            "minecraft:item" => 0.07,
            k if k.ends_with("_boat") || k.ends_with("_raft") => 0.05,
            "minecraft:chicken" | "minecraft:parrot" | "minecraft:bee" | "minecraft:bat" | "minecraft:butterfly" => 0.06,
            _ => continue,
        };
        let at = e.location.block();
        if server::highest_block(near.dimension, at.x, at.z).is_none_or(|y| y > at.y) || by == 0.05 && !server::passengers(e.id).is_empty() {
            continue;
        }
        let by = by * (strong - 0.35) / 0.65;
        server::add_velocity(e.id, Vec3::new(wind.x / strong * by, if e.item.is_some() { 0.03 } else { 0.0 }, wind.z / strong * by));
    }
}

/// Dust devils: small, harmless and only in dry land by day.
pub fn devil(near: &Location, dice: &mut Dice) -> Option<Location> {
    let (x, z) = beside(near, 30.0, dice);
    let (at, block) = top(near.dimension, x, z)?;
    ["sand", "terracotta", "coarse_dirt"].iter().any(|w| id_of(&block).ends_with(w)).then(|| at.offset(0, 1, 0).center())
}

pub fn whirl(at: &Location, now: u64) {
    for n in 0..5 {
        let h = n as f64 * 0.8;
        let a = now as f64 * 0.35 + n as f64 * 1.9;
        let r = 0.4 + h * 0.3;
        particle("grain", 0xdcb479, 1.3, at.offset(a.cos() * r, h, a.sin() * r), Vec3::new(-a.sin(), 0.35, a.cos()), 0.22, None);
    }
}

/// How the kinds count for the land around a group of players.
pub struct Around {
    pub rain: f64,
    pub thunder: f64,
    pub blizzard: f64,
}

pub fn around(sky: &Sky, at: &Location, land: Climate, winter: bool) -> Around {
    let mut out = Around { rain: 0.0, thunder: 0.0, blizzard: 0.0 };
    for s in &sky.storms {
        let much = s.share(at.x, at.z) * s.strength();
        let k = s.over_land(land, winter);
        let t = k.traits();
        out.rain = out.rain.max(t.rain as f64 * much);
        out.thunder = out.thunder.max(if t.thunder > 0.7 { much } else { 0.0 });
        out.blizzard = out.blizzard.max(if k == Kind::Blizzard { much } else { 0.0 });
    }
    out
}

/// Whether the owner's settings, or another plugin, want a place left alone.
pub fn spared(cfg: &Config, spawn: &Location, others: &[Spare], x: f64, z: f64) -> bool {
    (spawn.x - x).hypot(spawn.z - z) < cfg.tornado.spare_spawn || cfg.tornado.spare.iter().chain(others).any(|s| (s.x - x).hypot(s.z - z) < s.radius)
}
