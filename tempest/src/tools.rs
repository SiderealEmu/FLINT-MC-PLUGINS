//! The weather vane and the barometer: what is and what comes, in the world and as redstone.

use crate::feats;
use crate::feel::Season;
use crate::id_of;
use crate::looks::{BAROMETER, VANE};
use crate::storms::{Kind, Sky, Wind, climate};
use flint_plugin::prelude::*;
use flint_plugin::{BlockNews, FollowedBlock};
use std::collections::HashMap;

/// How far ahead a barometer knows, in seconds.
const AHEAD: f64 = 480.0;

#[derive(Default)]
pub struct Tools {
    vanes: HashMap<(i32, i32, i32), (BlockPos, Option<i32>, f32, u8)>,
    glasses: HashMap<(i32, i32, i32), (BlockPos, u8)>,
}

/// Which way wind comes from, as people say it.
pub fn from(wind: Wind) -> &'static str {
    let (x, z) = wind.way();
    let turn = (-x).atan2(z).to_degrees().rem_euclid(360.0);
    ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"][(turn / 45.0).round() as usize % 8]
}

pub fn words(strength: f64) -> &'static str {
    match strength {
        s if s < 0.05 => "No wind at all",
        s if s < 0.2 => "A light breeze",
        s if s < 0.4 => "A breeze",
        s if s < 0.6 => "A strong wind",
        s if s < 0.85 => "A gale",
        _ => "A storm",
    }
}

fn soon(seconds: f64) -> String {
    match (seconds / 60.0).round() as u32 {
        0 => "in less than a minute".into(),
        1 => "in about a minute".into(),
        n => format!("in about {n} minutes"),
    }
}

/// Fair weather is no news on a barometer's dial.
fn dial(kind: Option<Kind>) -> &'static str {
    match kind {
        None | Some(Kind::Heat | Kind::Calm) => "fair",
        Some(Kind::Fog | Kind::Drizzle) => "change",
        Some(Kind::Rain | Kind::Downpour) => "rain",
        Some(_) => "storm",
    }
}

impl Tools {
    pub fn follow() -> Result<(), String> {
        server::follow_blocks(&[VANE, BAROMETER], false)
    }

    pub fn news(&mut self, b: &FollowedBlock) {
        let key = (b.pos.x, b.pos.y, b.pos.z);
        let here = matches!(b.news, BlockNews::Here | BlockNews::Turned);
        if id_of(&b.block) == VANE {
            match self.vanes.remove(&key) {
                Some((_, Some(arrow), ..)) if !here => _ = server::remove_entity(arrow),
                Some(old) if here => _ = self.vanes.insert(key, old),
                _ if here => _ = self.vanes.insert(key, (b.pos, None, -1.0, 0)),
                _ => {}
            }
        } else if here {
            self.glasses.entry(key).or_insert((b.pos, 255));
        } else {
            self.glasses.remove(&key);
        }
    }

    pub fn clear(&mut self) {
        self.vanes.drain().for_each(|(_, v)| _ = v.1.map(server::remove_entity));
    }

    /// Every second.
    pub fn beat(&mut self, sky: &Sky, season: &Season, now: u64) {
        for (pos, arrow, heading, power) in self.vanes.values_mut() {
            let c = pos.center();
            let fair = pos.dimension == Dimension::Overworld;
            let wind = if fair { sky.wind_at(c.x, c.z) } else { Wind::default() };
            // One that was taken away (/kill) comes back.
            if arrow.is_none_or(|id| server::get_entity(id).is_none()) {
                *arrow = server::spawn_model("tempest:vane_arrow", c, ModelPose::new(0.0, 0.0)).ok().filter(|id| server::set_saved(*id, false).is_ok());
                *heading = 0.0;
            }
            // It points to where the wind comes from, and trembles in a strong one.
            let strong = wind.strength();
            if strong > 0.04 && let Some(id) = arrow {
                let (x, z) = wind.way();
                let to = ((-x).atan2(z).to_degrees() + (now as f64 * 0.9).sin() * 9.0 * strong) as f32;
                if (to - *heading).abs() > 1.5 {
                    *heading = to;
                    let _ = server::pose_model(*id, ModelPose::new(0.0, to.rem_euclid(360.0)));
                }
            }
            let now = (strong * 15.0).round() as u8;
            if now != *power && server::set_redstone_output(*pos, now).is_ok() {
                *power = now;
            }
        }
        for (pos, power) in self.glasses.values_mut() {
            // A few each second are plenty.
            if (pos.x as u64 ^ pos.z as u64 ^ now / 20) % 5 != 0 && *power != 255 {
                continue;
            }
            let c = pos.center();
            let biome = server::biome(*pos);
            let (land, winter) = (climate(&biome), season.of(&biome) == Some("winter"));
            let here = sky.felt(c.x, c.z, land, winter);
            let comes = here.kind.filter(|_| here.strength > 0.3).map(|k| (k, 0.0)).or_else(|| sky.forecast(c.x, c.z, land, winter, AHEAD));
            let says = if pos.dimension == Dimension::Overworld { dial(comes.map(|c| c.0)) } else { "change" };
            let now = match says {
                "fair" => 0,
                "change" => 5,
                "rain" => 10,
                _ => 15,
            };
            if now != *power {
                *power = now;
                let _ = server::set_block_property(*pos, "says", says);
                let _ = server::set_redstone_output(*pos, now);
            }
        }
    }

    /// Somebody asks one of them. False when it is neither.
    pub fn asked(&self, p: &Player, pos: BlockPos, sky: &Sky, season: &Season) -> bool {
        let known = (pos.x, pos.y, pos.z);
        // Most clicks are at something else: those in the overworld are known without a look.
        if pos.dimension == Dimension::Overworld && !self.vanes.contains_key(&known) && !self.glasses.contains_key(&known) {
            return false;
        }
        let id = server::get_block(pos);
        let c = pos.center();
        if pos.dimension != Dimension::Overworld {
            if matches!(id_of(&id), VANE | BAROMETER) {
                p.send_action_bar("§7There is no weather here");
                return true;
            }
            return false;
        }
        match id_of(&id) {
            VANE => {
                let wind = sky.wind_at(c.x, c.z);
                let strong = wind.strength();
                p.send_action_bar(&if strong < 0.05 { format!("§f{}", words(strong)) } else { format!("§f{} from the {}", words(strong), from(wind)) });
                server::play_sound("minecraft:block.copper.hit", c, 0.6, 1.4, None);
                feats::give(p, "tempest:vane");
                true
            }
            BAROMETER => {
                let biome = server::biome(pos);
                let (land, winter) = (climate(&biome), season.of(&biome) == Some("winter"));
                let here = sky.felt(c.x, c.z, land, winter);
                let now = here.kind.filter(|_| here.strength > 0.3);
                let next = sky.forecast(c.x, c.z, land, winter, AHEAD);
                let line = match (now, next) {
                    (None, None) => "§eFair, and it stays that way for a while".to_string(),
                    (None, Some((k, t))) => format!("§f{} is coming, {}", k.title(), soon(t)),
                    (Some(k), Some((n, t))) => format!("§f{} now, then {} {}", k.title(), n.title().to_lowercase(), soon(t)),
                    (Some(k), None) => format!("§f{} now, nothing worse to come", k.title()),
                };
                p.send_action_bar(&line);
                server::play_sound("minecraft:block.wood.hit", c, 0.5, 1.6, None);
                feats::give(p, "tempest:forecast");
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winds_are_named_by_where_they_come_from() {
        assert_eq!(from(Wind { x: 0.0, z: 1.0 }), "north");
        assert_eq!(from(Wind { x: -1.0, z: 0.0 }), "east");
        assert_eq!(from(Wind { x: 1.0, z: 0.0 }), "west");
        assert_eq!(from(Wind { x: 0.7, z: -0.7 }), "southwest");
        assert_eq!((soon(10.0), soon(70.0), soon(200.0)), ("in less than a minute".into(), "in about a minute".into(), "in about 3 minutes".into()));
    }
}
