//! What the old places still say: pale people who were there once stand there again for a
//! moment, and one hears them. Only whoever carries the lantern sees them.

use crate::land::{beside, facing};
use crate::story::Echo;
use flint_plugin::prelude::*;

/// Ticks a line stays up, and how much longer for each letter of it.
const LINE: u64 = 34;
const LETTER: f64 = 1.1;

enum Do {
    /// Somebody's words come up over their head.
    Say(Location, String, u64),
    Sound(String, Location),
    /// Something goes, in a little light or none.
    Gone(String, bool),
}

#[derive(Default)]
pub struct Echoes {
    next: Vec<(u64, i32, Do)>,
}

fn figure(kind: char, at: Location, p: &Player) -> Option<String> {
    let skin = match kind {
        'c' => "echo_child",
        'w' => "echo_woman",
        _ => "echo_man",
    };
    let e = Npc::new("").skin(NpcSkin::Custom(skin.into())).spawn(at).ok()?;
    let _ = e.set_saved(false);
    let _ = server::set_seen_by(e.id, Some(std::slice::from_ref(&p.uuid)));
    if kind == 'c' {
        let _ = server::set_attribute(e.id, "minecraft:scale", 0.62);
    }
    server::spawn_particle("minecraft:end_rod", at.offset(0.0, 1.0, 0.0), 16, Vec3::new(0.3, 0.7, 0.3), 0.01, Some(p.id)).ok();
    Some(e.uuid)
}

impl Echoes {
    pub fn begin(&mut self, p: &Player, echo: &Echo) {
        let now = server::current_tick();
        let lines = echo.spoken();
        let mut at = now + 24;
        // Two stand and talk to each other; one looks at whoever listens.
        let spot = beside(&p.location, 5.0).unwrap_or_else(|| {
            let d = p.location.direction();
            let mut l = p.location.offset(d.x * 4.0, 0.0, d.z * 4.0);
            l.yaw = facing(&l, &p.location);
            l.pitch = 0.0;
            l
        });
        let a = (spot.yaw as f64).to_radians();
        let mut who: Vec<(char, Location, Option<String>)> = Vec::new();
        for (k, c) in echo.who.chars().take(2).enumerate() {
            let two = echo.who.len() > 1;
            let side = if !two { 0.0 } else if k == 0 { -1.1 } else { 1.1 };
            let mut l = spot.offset(a.cos() * side, 0.0, a.sin() * side);
            if two {
                l.yaw += if k == 0 { -60.0 } else { 60.0 };
            }
            who.push((c, l, figure(c, l, p)));
        }
        if !echo.sound.is_empty() {
            for k in 0..3 {
                self.next.push((now + 10 + k * 40, p.id, Do::Sound(echo.sound.clone(), spot)));
            }
        }
        for (k, l) in lines.iter().enumerate() {
            let Some((c, place, _)) = who.get(k % who.len().max(1)) else { break };
            let long = LINE + (l.chars().count() as f64 * LETTER) as u64;
            let head = place.offset(0.0, if *c == 'c' { 1.55 } else { 2.2 }, 0.0);
            self.next.push((at, p.id, Do::Say(head, l.clone(), long)));
            at += long + 6;
        }
        for (_, _, uuid) in who {
            self.next.extend(uuid.map(|u| (at.max(now + 130) + 16, p.id, Do::Gone(u, true))));
        }
    }

    pub fn beat(&mut self, now: u64) {
        if self.next.iter().all(|n| n.0 > now) {
            return;
        }
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.next).into_iter().partition(|n| n.0 <= now);
        self.next = rest;
        for (_, id, what) in due {
            match what {
                Do::Say(at, words, long) => {
                    let Some(p) = server::get_player(id) else { continue };
                    let data = format!("{{text:{{text:{}}},billboard:\"center\",line_width:180,background:0,see_through:1b}}", serde_json::json!(format!("§b§o{words}")));
                    let Ok(e) = server::spawn_entity("minecraft:text_display", at, Some(&data)) else { continue };
                    let _ = server::set_saved(e, false);
                    let _ = server::set_seen_by(e, Some(std::slice::from_ref(&p.uuid)));
                    server::play_sound("minecraft:block.amethyst_block.chime", at, 0.7, 0.6, Some(id));
                    if let Some(e) = server::get_entity(e) {
                        self.next.push((now + long, id, Do::Gone(e.uuid, false)));
                    }
                }
                Do::Sound(sound, at) => server::play_sound(&sound, at, 1.0, 0.8, Some(id)),
                Do::Gone(uuid, light) => {
                    if let Some(e) = server::entity_by_uuid(&uuid) {
                        if light {
                            server::spawn_particle("minecraft:end_rod", e.location.offset(0.0, 1.0, 0.0), 24, Vec3::new(0.3, 0.7, 0.3), 0.03, Some(id)).ok();
                        }
                        server::remove_entity(e.id);
                    }
                }
            }
        }
    }

    /// Nobody is there any more.
    pub fn clear(&mut self) {
        for (_, _, what) in self.next.drain(..) {
            if let Do::Gone(uuid, _) = what
                && let Some(e) = server::entity_by_uuid(&uuid)
            {
                server::remove_entity(e.id);
            }
        }
    }
}
