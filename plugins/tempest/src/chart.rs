//! The storms on the maps of the plugin Maps: a ring where each one is, and its sign and name in the middle.

use crate::storms::{Kind, Storm};
use flint_plugin::server;
use serde_json::json;
use std::collections::HashMap;

/// Ticks between two looks at where the storms have got to: the maps draw anew for each change.
const BEAT: u64 = 200;
const CORNERS: usize = 32;

/// What the maps show of each storm, by its number: what it is and where, to the nearest 8 blocks.
#[derive(Default)]
pub struct Chart {
    shown: HashMap<u64, (Kind, i32, i32, i32)>,
    next: u64,
}

/// What it is called there, and its colour. A dead calm is nothing to look out for.
fn look(kind: Kind) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        Kind::Drizzle => ("Drizzle", "#8fb6d8"),
        Kind::Rain => ("Rain", "#5a93d6"),
        Kind::Downpour => ("Heavy Rain", "#3d6fd0"),
        Kind::Thunderstorm => ("Thunderstorm", "#8e5ce0"),
        Kind::Fog => ("Fog", "#a9b0b8"),
        Kind::Hail => ("Hail", "#7fd6e0"),
        Kind::Blizzard => ("Blizzard", "#f2f2f2"),
        Kind::Sandstorm => ("Sandstorm", "#d9a441"),
        Kind::Heat => ("Heat Wave", "#f08c2e"),
        Kind::Windstorm => ("Windstorm", "#5fc9a8"),
        Kind::Tornado => ("Tornado", "#e5484d"),
        Kind::Calm => return None,
    })
}

fn ring(x: i32, z: i32, radius: i32) -> Vec<(i32, i32)> {
    (0..CORNERS)
        .map(|k| {
            let (sin, cos) = (k as f64 / CORNERS as f64 * std::f64::consts::TAU).sin_cos();
            (x + (radius as f64 * cos).round() as i32, z + (radius as f64 * sin).round() as i32)
        })
        .collect()
}

/// As seen from above, the weather is where at least half of it is: a third of the edge inside the rim or so.
fn reach(s: &Storm) -> f64 {
    s.radius - s.edge() * 0.5
}

fn gone(id: u64) {
    // (That takes both its ring and its sign away.)
    let _ = server::publish("maps:marker", &json!({ "id": format!("storm-{id}"), "remove": true }).to_string());
}

impl Chart {
    pub fn draw(&mut self, storms: &[Storm], now: u64) {
        // (At once when one comes or goes.)
        let seen = |s: &&Storm| s.strength() > 0.05 && look(s.kind).is_some();
        let ids: Vec<u64> = storms.iter().filter(seen).map(|s| s.id).collect();
        if now < self.next && ids.len() == self.shown.len() && ids.iter().all(|i| self.shown.contains_key(i)) {
            return;
        }
        self.next = now + BEAT;
        self.shown.retain(|id, _| {
            let stays = ids.contains(id);
            if !stays {
                gone(*id);
            }
            stays
        });
        for s in storms.iter().filter(seen) {
            let Some((name, color)) = look(s.kind) else { continue };
            let to = |v: f64| (v / 8.0).round() as i32 * 8;
            let here = (s.kind, to(s.x), to(s.z), to(reach(s)));
            if self.shown.insert(s.id, here) == Some(here) {
                continue;
            }
            let (_, x, z, radius) = here;
            let id = format!("storm-{}", s.id);
            // (The name is the sign's: twice in one place would be too much.)
            let _ = server::publish("maps:area", &json!({ "id": id, "name": "", "world": "overworld", "color": color, "points": ring(x, z, radius) }).to_string());
            let _ = server::publish("maps:marker", &json!({ "id": id, "name": name, "world": "overworld", "x": x, "y": 120, "z": z, "icon": "storm", "color": color }).to_string());
        }
    }

    pub fn clear(&mut self) {
        self.shown.drain().for_each(|(id, _)| gone(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_goes_round_it() {
        let r = ring(100, -50, 200);
        assert_eq!((r.len(), r[0]), (CORNERS, (300, -50)));
        assert!(r.iter().all(|(x, z)| (((x - 100) as f64).hypot((z + 50) as f64) - 200.0).abs() < 1.5));
    }
}
