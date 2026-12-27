//! What is seen, heard and felt of an eruption.

use crate::config::Config;
use crate::flung::{Arc, Flung};
use crate::mountains::Mountain;
use crate::rng::Rng;
use crate::smoke::{Plume, SEEN, Way};
use flint_plugin::prelude::*;

/// So far away its sparks are seen. (From farther only a few, as each is a message of its own to everybody.)
const NEAR: f64 = 160.0;
/// So far away the ground shakes.
const FELT: f64 = 280.0;

pub struct Scene<'a> {
    pub m: &'a Mountain,
    pub giant: bool,
    pub cfg: &'a Config,
    pub players: &'a [Player],
    /// Blocks a tick, on top of the way everything flies.
    pub wind: (f64, f64),
}

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

impl Scene<'_> {
    pub fn middle(&self) -> (f64, f64, f64) {
        (self.m.x as f64 + 0.5, self.m.y as f64, self.m.z as f64 + 0.5)
    }

    pub fn rim(&self) -> f64 {
        self.m.y as f64 + self.m.kind.pool()
    }

    fn big(&self) -> f64 {
        self.m.kind.crater() / 19.0
    }

    /// How high the smoke rises above the rim.
    pub fn column(&self) -> f64 {
        self.big() * if self.giant { 140.0 } else { 85.0 }
    }

    /// How far round the crater ash falls.
    pub fn ash(&self) -> f64 {
        self.big() * if self.giant { 300.0 } else { 190.0 }
    }

    /// Particles of ours for those between `from` and `to` blocks away. `fly` is blocks a tick for a count of 0, else how
    /// far they are spread.
    fn shown(&self, what: &str, at: Vec3, fly: Vec3, speed: f64, count: u32, (from, to): (f64, f64)) {
        let l = |p: &Player| ((p.location.x - at.x).powi(2) + (p.location.y - at.y).powi(2) + (p.location.z - at.z).powi(2)).sqrt();
        // (A little wider than the command's own look, as they may have moved.)
        if !self.players.iter().any(|p| (from - 8.0..to + 8.0).contains(&l(p)) && p.location.dimension.id() == self.m.dimension) {
            return;
        }
        // (`spawn_particle` reaches 32 blocks. Nobody near enough is no mistake. A command is
        // in the overworld by itself, and one without `execute` is read faster.)
        let there = if self.m.dimension == "minecraft:overworld" { String::new() } else { format!("execute in {} run ", self.m.dimension) };
        let (x, y, z) = (format!("{:.1}", at.x), format!("{:.1}", at.y), format!("{:.1}", at.z));
        let _ = server::run_quietly(&format!(
            "{there}particle {what} {x} {y} {z} {:.3} {:.3} {:.3} {speed} {count} force @a[x={x},y={y},z={z},distance={from}..{to}]",
            fly.x, fly.y, fly.z
        ));
    }

    /// One particle for those who are near.
    fn one(&self, what: &str, at: Vec3, fly: Vec3) {
        self.shown(what, at, fly, 1.0, 0, (0.0, NEAR));
    }

    fn crater(&self, deep: f64) -> Option<Location> {
        let (x, _, z) = self.middle();
        Some(Location::in_dimension(self.m.dimension()?, x, self.rim() - deep, z))
    }

    /// Its smoke goes on. (Also when no more of it comes.)
    pub fn drift(&self, plume: &mut Plume, now: u64) {
        if let Some(at) = self.crater(6.0) {
            plume.beat(now, at, self.wind, self.players);
        }
    }

    /// Steam from a sleeping volcano: `much` new lumps of it.
    pub fn steam(&self, plume: &mut Plume, now: u64, much: f64, rng: &mut Rng) {
        plume.more(now, much, || {
            let high = self.big() * rng.within(26.0, 40.0) * (1.0 + much);
            Way { out: rng.within(0.0, self.m.kind.crater() * 0.35), size: self.big() * rng.within(1.3, 2.2), ..Way::new(true, high, high / 0.36, 24.0, rng) }
        });
    }

    /// The column of smoke, for one beat. `force` from 0 to 1.
    pub fn smoke(&self, plume: &mut Plume, now: u64, force: f64, rng: &mut Rng) {
        plume.more(now, if self.giant { 1.6 } else { 0.9 } * (0.3 + 0.7 * force), || self.lump(force, 0.75, rng));
    }

    /// One lump of the column, that climbs so many blocks a tick.
    fn lump(&self, force: f64, fast: f64, rng: &mut Rng) -> Way {
        let high = self.column() * (0.25 + 0.75 * force) * rng.within(0.8, 1.08);
        // At the top it becomes a cloud that covers the land around, the wider the stronger it comes.
        let (wide, stays, slow) = if self.giant { (230.0, rng.within(650.0, 950.0), 300.0) } else { (115.0, rng.within(380.0, 540.0), 210.0) };
        let wide = rng.unit().powf(0.7) * wide * (0.15 + 0.85 * force) * self.big();
        Way {
            out: rng.within(0.15, 0.6) * self.m.kind.crater(),
            wide,
            slow,
            swells: 0.3 + wide / 260.0,
            size: self.big() * rng.within(5.0, 6.6) * (0.6 + 0.4 * force),
            ..Way::new(false, high, high / fast, stays * (0.4 + 0.6 * force), rng)
        }
    }

    /// The first moment of it.
    pub fn shown_blast(&self, plume: &mut Plume, now: u64, rng: &mut Rng) {
        let (x, _, z) = self.middle();
        self.shown("caldera:ember{scale:2.2}", v(x, self.rim(), z), v(4.0, 2.0, 4.0), 0.9, 60, (0.0, SEEN));
        plume.more(now, if self.giant { 26.0 } else { 16.0 }, || {
            let fast = rng.within(1.0, 2.0);
            self.lump(1.0, fast, rng)
        });
    }

    /// Glowing drops that leap out of the crater.
    pub fn fountain(&self, force: f64, rng: &mut Rng) {
        let (x, _, z) = self.middle();
        self.shown("caldera:ember{scale:1.3}", v(x, self.rim() - 3.0, z), v(3.0, 1.0, 3.0), 0.25 + 0.35 * force, (4.0 + 10.0 * force) as u32, (0.0, NEAR));
        for _ in 0..(3.0 * force + rng.unit()) as u32 {
            let fly = v(rng.within(-0.4, 0.4), rng.within(0.9, 1.9) * (0.5 + 0.5 * force), rng.within(-0.4, 0.4));
            let (what, at) = (format!("caldera:ember{{scale:{:.1}}}", rng.within(1.4, 2.6)), v(x, self.rim() - 4.0, z));
            self.one(&what, at, fly);
            // (At night a few are seen from afar too.)
            if rng.chance(0.2) {
                self.shown(&what, at, fly, 1.0, 0, (NEAR, SEEN));
            }
        }
    }

    /// A leap of the lava: `n` clots of it fly up, the highest so many blocks above the rim.
    pub fn spurt(&self, flung: &mut Flung, dimension: Dimension, now: u64, n: usize, high: f64, rng: &mut Rng) {
        let (x, y, z) = self.middle();
        let high = high * self.big();
        for _ in 0..n {
            let (sin, cos) = rng.within(0.0, std::f64::consts::TAU).sin_cos();
            let (out, r) = (0.06 + 0.5 * rng.unit().powf(1.3), rng.within(0.0, 0.3) * self.m.kind.crater());
            let from = [x + cos * r, self.rim() - 5.0, z + sin * r];
            let up = Arc::leap(5.0 + high * rng.within(0.35, 1.0));
            let size = self.big() * rng.within(2.0, 5.0) * (0.65 + high / 160.0);
            flung.clot(now, dimension, Arc { from, speed: [cos * out, up, sin * out] }, y - 100.0, size, rng);
        }
        self.shown("caldera:ember{scale:1.8}", v(x, self.rim() - 2.0, z), v(3.0, 1.5, 3.0), 0.3 + high / 90.0, 6 + 2 * n as u32, (0.0, NEAR));
    }

    /// A clot of lava comes down.
    pub fn splash(&self, at: Location) {
        self.shown("caldera:ember{scale:1.2}", v(at.x, at.y + 0.6, at.z), v(0.8, 0.3, 0.8), 0.22, 7, (0.0, NEAR * 0.6));
        server::play_sound("minecraft:block.lava.pop", at, 1.0, 0.6, None);
    }

    /// The great rock comes down.
    pub fn crash(&self, at: Location, size: f64) {
        let l = v(at.x, at.y + 2.0, at.z);
        self.shown("minecraft:explosion_emitter", l, v(2.0, 1.0, 2.0), 0.0, 3, (0.0, SEEN));
        self.shown("caldera:ember{scale:2}", l, v(size, 1.0, size), 0.8, 50, (0.0, SEEN));
        self.shown("minecraft:large_smoke", l, v(size * 2.0, 2.0, size * 2.0), 0.12, 90, (0.0, NEAR));
        server::play_sound("caldera:rock", at, 1.0, 0.5, None);
        server::play_sound("caldera:eruption", at, 0.8, 1.4, None);
        for p in self.players {
            let much = 3.0 * (1.0 - p.location.distance(&at) / 170.0) * self.cfg.shaking;
            if much > 0.08 && p.location.dimension.id() == self.m.dimension && !p.flight().flying {
                server::shake_camera(p.id, much as f32, 40);
            }
        }
    }

    /// Lava bursts out of the side of the mountain.
    pub fn burst(&self, at: Location) {
        self.shown("caldera:ember{scale:1.4}", at.point(), v(1.5, 1.0, 1.5), 0.45, 24, (0.0, NEAR));
        self.shown("minecraft:large_smoke", v(at.x, at.y + 3.0, at.z), v(2.0, 2.0, 2.0), 0.05, 20, (0.0, NEAR));
        server::play_sound("caldera:rock", at, 1.0, 0.7, None);
    }

    /// The trail of a rock.
    pub fn trail(&self, at: &Location) {
        self.shown("minecraft:large_smoke", at.point(), v(0.25, 0.25, 0.25), 0.01, 3, (0.0, NEAR));
    }

    pub fn lightning(&self, dimension: Dimension, rng: &mut Rng) {
        let (x, _, z) = self.middle();
        let r = 10.0 + self.column() * 0.25;
        let at = Location::in_dimension(dimension, x + rng.within(-r, r), self.rim() + self.column() * rng.within(0.1, 0.5), z + rng.within(-r, r));
        server::strike_lightning(at, true);
    }

    pub fn sound(&self, dimension: Dimension, what: &str, volume: f32, pitch: f32) {
        let (x, _, z) = self.middle();
        server::play_sound(&format!("caldera:{what}"), Location::in_dimension(dimension, x, self.rim(), z), volume, pitch, None);
    }

    /// Shakes everybody near, those nearer more.
    pub fn shake(&self, strength: f64, ticks: u32) {
        for p in self.players {
            let near = 1.0 - self.m.away(&p.location) / FELT;
            let much = strength * near * self.cfg.shaking;
            // (Nobody in the air feels the ground.)
            if much > 0.08 && p.location.dimension.id() == self.m.dimension && !p.flight().flying {
                server::shake_camera(p.id, much as f32, ticks);
            }
        }
    }

    /// Flakes of ash round those the cloud is over.
    pub fn flakes(&self, force: f64) {
        for p in self.players {
            let near = 1.0 - self.m.away(&p.location) / self.ash();
            if near > 0.0 && p.location.dimension.id() == self.m.dimension {
                let l = p.location.offset(0.0, 6.0, 0.0);
                let _ = server::spawn_particle("caldera:flake", l, 2 + (12.0 * force * near.sqrt()) as u32, v(9.0, 3.5, 9.0), 0.02, Some(p.id));
            }
        }
    }
}
