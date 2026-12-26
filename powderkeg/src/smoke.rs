//! Smoke out of a barrel: lumps as somebody would build them of blocks. They shoot out, slow down, drift up and shrink.

use crate::rng::Rng;
use flint_plugin::prelude::*;

/// No more lumps than this at once.
const MOST: usize = 170;

const LIGHT: [&str; 3] = ["powderkeg:puff_a_smoke", "powderkeg:puff_b_smoke", "powderkeg:puff_c_smoke"];
const DARK: [&str; 3] = ["powderkeg:puff_a_soot", "powderkeg:puff_b_soot", "powderkeg:puff_c_soot"];

struct Puff {
    entity: i32,
    stage: u8,
    next: u64,
    /// Where it goes from where it came up, and how large it gets.
    to: Vec3,
    size: f64,
    /// How long it hangs there.
    hangs: u64,
}

/// How a lump goes: `to` is where from its start.
pub struct Way {
    pub to: Vec3,
    pub size: f64,
    pub hangs: u64,
    pub dark: bool,
}

#[derive(Default)]
pub struct Smoke {
    puffs: Vec<Puff>,
}

/// Has a model glide to a place beside where it stands, in so many ticks, while it grows or shrinks.
fn glide(entity: i32, to: Vec3, size: f64, ticks: u64) {
    let data = format!("{{start_interpolation:0,interpolation_duration:{ticks},transformation:{{translation:[{:.2}f,{:.2}f,{:.2}f],scale:[{size:.2}f,{size:.2}f,{size:.2}f]}}}}", to.x, to.y, to.z);
    let _ = server::merge_entity_data(entity, &data);
}

impl Smoke {
    pub fn is_empty(&self) -> bool {
        self.puffs.is_empty()
    }

    pub fn lump(&mut self, now: u64, at: Location, way: Way, rng: &mut Rng) {
        // (When there is much of it already, less is added.)
        if self.puffs.len() >= MOST || (self.puffs.len() > MOST / 2 && rng.chance(0.5)) {
            return;
        }
        let model = if way.dark { DARK } else { LIGHT }[rng.below(3)];
        let at = Location { yaw: 0.0, pitch: 0.0, ..at };
        let Ok(entity) = server::spawn_model(model, at, ModelPose::new(0.0, rng.below(4) as f32 * 90.0)) else { return };
        let _ = server::set_saved(entity, false);
        // (No two of one size, or sides that lie in one another would flicker.)
        let size = way.size * (0.85 + 0.3 * rng.unit());
        let small = size * 0.3;
        let _ = server::merge_entity_data(entity, &format!("{{view_range:3f,transformation:{{scale:[{small:.2}f,{small:.2}f,{small:.2}f]}}}}"));
        self.puffs.push(Puff { entity, stage: 0, next: now + 1, to: way.to, size, hangs: way.hangs });
    }

    /// The smoke of a shot: `n` lumps out of a muzzle, `far` blocks out at most.
    pub fn shot(&mut self, now: u64, at: Location, dir: Vec3, n: u32, size: f64, far: f64, rng: &mut Rng) {
        for i in 0..n {
            let out = far * (i as f64 + 0.6) / n as f64;
            let wide = 0.12 + 0.28 * out;
            let mut off = || (rng.unit() - 0.5) * 2.0 * wide;
            let to = Vec3::new(dir.x * out + off(), dir.y * out + off() * 0.6, dir.z * out + off());
            let hangs = 16 + rng.below(26) as u64;
            self.lump(now, at, Way { to, size: size * (0.7 + 0.5 * out / far.max(0.1)), hangs, dark: i % 4 == 3 }, rng);
        }
    }

    /// The smoke of something that burst.
    pub fn burst(&mut self, now: u64, at: Location, n: u32, size: f64, wide: f64, rng: &mut Rng) {
        for i in 0..n {
            let turn = rng.unit() * std::f64::consts::TAU;
            let out = wide * rng.unit().sqrt();
            let to = Vec3::new(turn.cos() * out, wide * 0.7 * rng.unit(), turn.sin() * out);
            let hangs = 18 + rng.below(30) as u64;
            self.lump(now, at.offset(0.0, 0.3, 0.0), Way { to, size: size * (0.7 + 0.6 * rng.unit()), hangs, dark: i % 3 != 0 }, rng);
        }
    }

    pub fn tick(&mut self, now: u64) {
        self.puffs.retain_mut(|p| {
            if p.next > now {
                return true;
            }
            let (t, up) = (p.to, |v: Vec3, by: f64| Vec3 { y: v.y + by, ..v });
            match p.stage {
                0 => {
                    glide(p.entity, Vec3::new(t.x * 0.8, t.y * 0.8, t.z * 0.8), p.size, 6);
                    p.next = now + 6;
                }
                1 => {
                    glide(p.entity, up(t, 0.5), p.size * 1.25, p.hangs);
                    p.next = now + p.hangs;
                }
                2 => {
                    glide(p.entity, up(t, 0.9), 0.02, 14);
                    p.next = now + 14;
                }
                _ => {
                    server::remove_entity(p.entity);
                    return false;
                }
            }
            p.stage += 1;
            true
        });
    }

    pub fn clear(&mut self) {
        self.puffs.drain(..).for_each(|p| _ = server::remove_entity(p.entity));
    }
}
