//! Smoke out of a barrel: lumps as somebody would build them of blocks. They shoot out, slow down, drift up and shrink.

use crate::rng::Rng;
use flint_plugin::prelude::*;
use std::collections::HashMap;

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
    /// Entity data of a lump that was just put up, but for its size: by its model and how many quarters it is turned.
    /// (One that comes with all of it costs half of one that is put up and changed at once.)
    drawn: HashMap<(&'static str, u8), String>,
}

/// Has a model glide to a place beside where it stands, in so many ticks, while it grows or shrinks.
fn glide(entity: i32, to: Vec3, size: f64, ticks: u64) {
    let _ = server::merge_entity_data(entity, &glides(to, size, ticks));
}

fn glides(to: Vec3, size: f64, ticks: u64) -> String {
    let mut data = String::with_capacity(140);
    data.push_str("{start_interpolation:0,interpolation_duration:");
    data.push_str(&ticks.to_string());
    data.push_str(",transformation:{translation:");
    numbers(&mut data, &[to.x, to.y, to.z], 2);
    data.push_str(",scale:");
    numbers(&mut data, &[size; 3], 2);
    data.push_str("}}");
    data
}

/// `name:{...}` or `name:[...]` out of an entity's data.
fn part<'a>(data: &'a str, name: &str) -> Option<&'a str> {
    let from = data.match_indices(name).map(|(i, _)| i).find(|i| data[..*i].ends_with(['{', ',']) && data[i + name.len()..].starts_with([':']))?;
    let mut deep = 0;
    for (i, c) in data[from..].char_indices() {
        match c {
            '{' | '[' => deep += 1,
            '}' | ']' if deep == 1 => return Some(&data[from..=from + i]),
            '}' | ']' => deep -= 1,
            _ => {}
        }
    }
    None
}

/// What a lump is put up with, up to its size, out of the data of one that stands there.
/// (Where one part of the transformation is missing, the game takes none of it.)
fn template(data: &str) -> Option<String> {
    Some(format!("{{view_range:3f,{},transformation:{{translation:[0f,0f,0f],{},{},scale:", part(data, "item")?, part(data, "left_rotation")?, part(data, "right_rotation")?))
}

/// `[1.5f,-2f]`: numbers as entity data, with so many digits after the point at most. (Hundreds of these are written each
/// tick, for which Rust's own way is slow, and each needless digit takes the server time to read.)
fn numbers(out: &mut String, all: &[f64], digits: u32) {
    let one = 10_i64.pow(digits);
    out.push('[');
    for (i, v) in all.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        // (Rounded by hand: that is quicker than `round` here.)
        let n = (v * one as f64 + if *v < 0.0 { -0.5 } else { 0.5 }) as i64;
        if n < 0 {
            out.push('-');
        }
        let (mut whole, mut rest) = (n.unsigned_abs() / one as u64, n.unsigned_abs() % one as u64);
        let mut text = [0; 20];
        let mut from = text.len();
        while whole > 0 || from == text.len() {
            from -= 1;
            text[from] = b'0' + (whole % 10) as u8;
            whole /= 10;
        }
        text[from..].iter().for_each(|c| out.push(*c as char));
        let mut place = one as u64 / 10;
        if rest > 0 {
            out.push('.');
        }
        while rest > 0 {
            out.push((b'0' + (rest / place) as u8) as char);
            rest %= place;
            place /= 10;
        }
        out.push('f');
    }
    out.push(']');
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
        let quarters = rng.below(4) as u8;
        // (No two of one size, or sides that lie in one another would flicker.)
        let size = way.size * (0.85 + 0.3 * rng.unit());
        let Some(entity) = self.put(model, quarters, at, size * 0.3) else { return };
        self.puffs.push(Puff { entity, stage: 0, next: now + 1, to: way.to, size, hangs: way.hangs });
    }

    /// Puts a lump up.
    fn put(&mut self, model: &'static str, quarters: u8, at: Location, size: f64) -> Option<i32> {
        let known = self.drawn.get(&(model, quarters));
        let entity = match known {
            Some(d) => {
                let mut data = String::with_capacity(d.len() + 32);
                data.push_str(d);
                numbers(&mut data, &[size; 3], 2);
                data.push_str("}}");
                server::spawn_entity("minecraft:item_display", at, Some(&data)).ok()?
            }
            None => server::spawn_model(model, at, ModelPose::new(0.0, quarters as f32 * 90.0)).ok()?,
        };
        let _ = server::set_saved(entity, false);
        if known.is_none() {
            if let Some(d) = server::entity_data(entity).as_deref().and_then(template) {
                self.drawn.insert((model, quarters), d);
            }
            let _ = server::merge_entity_data(entity, &format!("{{view_range:3f,transformation:{{scale:[{size:.2}f,{size:.2}f,{size:.2}f]}}}}"));
        }
        Some(entity)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_short() {
        let text = |all: &[f64]| {
            let mut out = String::new();
            numbers(&mut out, all, 2);
            out
        };
        assert_eq!(text(&[1.5, -2.0, 0.0, -0.001, 10.05, 120.996]), "[1.5f,-2f,0f,0f,10.05f,121f]");
        let mut rng = Rng::new(9);
        for _ in 0..20_000 {
            let v = (rng.unit() - 0.5) * 40.0;
            let t = text(&[v]);
            assert_eq!(t[1..t.len() - 2].parse::<f32>().unwrap(), format!("{v:.2}").parse::<f32>().unwrap(), "{v}");
        }
        assert_eq!(glides(Vec3::new(1.0, -0.5, 0.0), 4.0, 6), "{start_interpolation:0,interpolation_duration:6,transformation:{translation:[1f,-0.5f,0f],scale:[4f,4f,4f]}}");
    }

    #[test]
    fn a_lump_is_drawn_like_the_one_before_it() {
        let data = r#"{Air:300s,item:{components:{"a:item":[I;1,2]},id:"x:y"},transformation:{left_rotation:[0f,1f,0f,0f],right_rotation:[0f,0f,0f,1f],scale:[1f,1f,1f]}}"#;
        assert_eq!(template(data).unwrap(), r#"{view_range:3f,item:{components:{"a:item":[I;1,2]},id:"x:y"},transformation:{translation:[0f,0f,0f],left_rotation:[0f,1f,0f,0f],right_rotation:[0f,0f,0f,1f],scale:"#);
        assert!(template("{Air:300s}").is_none());
    }
}
