//! Leaves that move. Tufts of leaves stand on the crowns near players and sway, the more the
//! stronger the wind, and in a real wind single leaves fly off. The trees themselves stay as they are.

use crate::feel::{Season, particle};
use crate::id_of;
use crate::looks::LEAVES;
use crate::storms::{Climate, Dice, Sky, climate};
use flint_plugin::prelude::*;
use std::collections::HashMap;

/// Every so many ticks they are seen to.
pub const BEAT: u64 = 2;
/// How far from a player there are any, how far they stay, and how many for each group of players.
const REACH: f64 = 34.0;
const LEAVE: f64 = 42.0;
const MOST: usize = 110;
/// Columns looked at for each group in one look.
const LOOKS: usize = 60;

struct Tuft {
    entity: i32,
    look: usize,
    /// When it swings the other way, and which way it swings now.
    turn: u64,
    back: bool,
    heading: f32,
}

#[derive(Default)]
pub struct Trees {
    tufts: HashMap<(i32, i32, i32), Tuft>,
}

/// Which of the looks a leaf block has.
pub fn look(block: &str, biome: &str, season: &Season) -> Option<usize> {
    let n = id_of(block);
    let name = n.rsplit_once(':').map_or(n, |(_, n)| n);
    if !name.ends_with("leaves") {
        return None;
    }
    let of = |id: &str| LEAVES.iter().position(|(n, _)| *n == id).expect("one of them");
    let tinted = ["oak_leaves", "jungle_leaves", "acacia_leaves", "dark_oak_leaves", "mangrove_leaves"].contains(&name);
    if tinted && let Some((_, colour)) = season.foliage.iter().find(|(b, _)| b == biome) {
        return LEAVES.iter().enumerate().take(7).min_by_key(|(_, (_, c))| apart(*c, *colour)).map(|(n, _)| n);
    }
    Some(match name {
        "cherry_leaves" => of("pink"),
        "birch_leaves" | "pale_oak_leaves" => of("pale"),
        "spruce_leaves" => of("deep"),
        "azalea_leaves" | "flowering_azalea_leaves" => of("green"),
        _ if biome == "minecraft:swamp" => of("olive"),
        _ => match climate(biome) {
            Climate::Dry => of("dry"),
            Climate::Wet => of("lush"),
            Climate::Cold => of("deep"),
            _ => of("green"),
        },
    })
}

fn apart(a: u32, b: u32) -> i32 {
    [16, 8, 0].iter().map(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).pow(2)).sum()
}

impl Trees {
    pub fn clear(&mut self) {
        self.tufts.drain().for_each(|(_, t)| _ = server::remove_entity(t.entity));
    }

    /// Once a second: new ones where players went, none where they left.
    pub fn look_around(&mut self, groups: &[(Location, f64)], season: &Season, sky: &Sky, dice: &mut Dice) {
        let gone: Vec<(i32, i32, i32)> = self
            .tufts
            .iter()
            .filter(|((x, y, z), t)| {
                let at = Location::new(*x as f64 + 0.5, *y as f64, *z as f64 + 0.5);
                !groups.iter().any(|(g, r)| g.distance(&at) < LEAVE + r) || !id_of(&server::get_block(at.block())).ends_with("leaves") || server::get_entity(t.entity).is_none()
            })
            .map(|(at, _)| *at)
            .collect();
        for at in gone {
            if let Some(t) = self.tufts.remove(&at) {
                server::remove_entity(t.entity);
            }
        }
        for (g, r) in groups {
            // None stir in dead calm air.
            if sky.wind_at(g.x, g.z).strength() < 0.06 {
                continue;
            }
            let reach = REACH + r;
            let there = self.tufts.keys().filter(|(x, y, z)| g.distance(&Location::new(*x as f64, *y as f64, *z as f64)) < reach + 4.0).count();
            if there >= MOST {
                continue;
            }
            let mut room = (MOST - there).min(16);
            for _ in 0..LOOKS {
                let (x, z) = ((g.x + dice.either() * reach).floor() as i32, (g.z + dice.either() * reach).floor() as i32);
                let Some(y) = server::highest_block(g.dimension, x, z) else { continue };
                let top = BlockPos::in_dimension(g.dimension, x, y, z);
                if !id_of(&server::get_block(top)).ends_with("leaves") {
                    continue;
                }
                // From the top of the crown or its underside, whichever is nearer to who looks up at it.
                let mut at = top;
                if (y as f64) > g.y + 2.0 {
                    for _ in 0..6 {
                        let below = at.offset(0, -1, 0);
                        if !id_of(&server::get_block(below)).ends_with("leaves") {
                            break;
                        }
                        at = below;
                    }
                }
                // Only where a side of it is in the open.
                let open: Vec<BlockPos> = Direction::ALL.iter().map(|d| at.next(*d)).filter(|n| server::get_block(*n) == "minecraft:air").collect();
                if open.is_empty() || self.tufts.contains_key(&(at.x, at.y, at.z)) || g.distance(&at.center()) > reach {
                    continue;
                }
                let Some(look) = look(&server::get_block(at), &server::biome(at), season) else { continue };
                let heading = (dice.next() % 4) as f32 * 90.0;
                // It leans out of the crown on the open sides, where it gets their light.
                let mut stands = at.center();
                for side in &open {
                    stands = stands.offset((side.x - at.x) as f64 * 0.32, (side.y - at.y) as f64 * 0.32, (side.z - at.z) as f64 * 0.32);
                }
                let made = server::spawn_model(&format!("tempest:tuft_{}", LEAVES[look].0), stands, ModelPose::new(0.0, heading)).and_then(|id| server::set_saved(id, false).map(|_| id));
                match made {
                    Ok(entity) => _ = self.tufts.insert((at.x, at.y, at.z), Tuft { entity, look, turn: 0, back: dice.next() % 2 == 0, heading }),
                    Err(e) => return flint_plugin::warn!("leaves do not move: {e}"),
                }
                room -= 1;
                if room == 0 {
                    break;
                }
            }
        }
    }

    pub fn beat(&mut self, sky: &Sky, now: u64, dice: &mut Dice) {
        for ((x, y, z), t) in &mut self.tufts {
            if now < t.turn {
                continue;
            }
            let wind = sky.wind_at(*x as f64, *z as f64);
            let strong = wind.strength();
            // Quick and wide in a storm, slow and small in a breeze.
            let ticks = (26.0 - 20.0 * strong) * dice.between((0.8, 1.2));
            let degrees = 2.5 + 20.0 * strong * strong;
            t.back = !t.back;
            let first = t.turn == 0;
            t.turn = now + (ticks.max(4.0) as u64);
            let speed = degrees / (t.turn - now) as f64 * if first { 0.5 } else { 1.0 };
            if t.back && !first {
                // So that it never turns round bit by bit.
                let _ = server::pose_model(t.entity, ModelPose::new(0.0, t.heading));
            }
            let _ = server::spin_model(t.entity, ModelAxis::X, if t.back { -speed } else { speed } as f32);
            let at = Location::new(*x as f64 + 0.5, *y as f64 + 0.5, *z as f64 + 0.5);
            if strong > 0.3 && dice.part() < strong * strong {
                let (wx, wz) = wind.way();
                particle("leaf", LEAVES[t.look].1, dice.between((0.8, 1.4)), at.offset(wx * 0.7, -0.4, wz * 0.7), Vec3::new(wx + dice.either() * 0.3, dice.either() * 0.2, wz + dice.either() * 0.3), (0.1 + 0.5 * strong) as f32, None);
            }
            if strong > 0.35 && dice.part() < 0.012 {
                server::play_sound("tempest:rustle", at, 0.5 * strong as f32 + 0.2, dice.between((0.85, 1.2)) as f32, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_have_the_colour_of_their_land_and_season() {
        let none = Season::default();
        let name = |b: &str, biome: &str, s: &Season| look(b, biome, s).map(|n| LEAVES[n].0);
        assert_eq!(name("minecraft:oak_leaves[distance=1]", "minecraft:plains", &none), Some("green"));
        assert_eq!(name("minecraft:jungle_leaves", "minecraft:jungle", &none), Some("lush"));
        assert_eq!(name("minecraft:oak_leaves", "minecraft:swamp", &none), Some("olive"));
        assert_eq!(name("minecraft:cherry_leaves", "minecraft:cherry_grove", &none), Some("pink"));
        assert_eq!(name("minecraft:oak_log", "minecraft:plains", &none), None);
        let autumn = Season { foliage: vec![("minecraft:plains".into(), 0xc8702a)], ..Season::default() };
        assert!(matches!(name("minecraft:oak_leaves", "minecraft:plains", &autumn), Some("gold" | "rust")));
        assert_eq!(name("minecraft:spruce_leaves", "minecraft:plains", &autumn), Some("deep"));
    }
}
