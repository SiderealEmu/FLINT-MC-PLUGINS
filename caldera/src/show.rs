//! What is seen, heard and felt of an eruption.

use crate::config::Config;
use crate::mountains::Mountain;
use crate::rng::Rng;
use flint_plugin::prelude::*;

/// So far away its smoke is seen (as far as the game shows anything to those who are to see it).
const SEEN: f64 = 500.0;
/// Those further off get the smoke in fewer, larger puffs, which looks the same from there, and no sparks: some twenty
/// particles a second in all, as each is a message of its own to each of them.
const NEAR: f64 = 160.0;
/// So many puffs of smoke are one for those far away, and so much larger it is.
const FAR_ONE_IN: f64 = 0.45;
const FAR_SIZE: f64 = 1.35;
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
        self.big() * if self.giant { 125.0 } else { 80.0 }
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
        // (`spawn_particle` reaches 32 blocks. Nobody near enough is no mistake.)
        let _ = server::run_quietly(&format!(
            "execute in {} positioned {:.1} {:.1} {:.1} run particle caldera:{what} ~ ~ ~ {:.3} {:.3} {:.3} {speed} {count} force @a[distance={from}..{to}]",
            self.m.dimension, at.x, at.y, at.z, fly.x, fly.y, fly.z
        ));
    }

    /// One particle for those who are near.
    fn one(&self, what: &str, at: Vec3, fly: Vec3) {
        self.shown(what, at, fly, 1.0, 0, (0.0, NEAR));
    }

    /// A puff of smoke, also for those far away. `what` makes it of its size.
    fn puff(&self, what: impl Fn(f64) -> String, size: f64, at: Vec3, fly: Vec3, rng: &mut Rng) {
        self.one(&what(size), at, fly);
        if rng.chance(FAR_ONE_IN) {
            self.shown(&what(size * FAR_SIZE), at, fly, 1.0, 0, (NEAR, SEEN));
        }
    }

    /// A puff of steam from a sleeping volcano.
    pub fn steam(&self, much: f64, rng: &mut Rng) {
        let (x, _, z) = self.middle();
        let r = self.m.kind.crater() * 0.4;
        let grey = rng.within(0.62, 0.85);
        let what = format!("steam{{color:[{grey:.2},{grey:.2},{grey:.2}],scale:{:.2}}}", self.big() * rng.within(0.8, 1.4) * (0.7 + much));
        let fly = v(self.wind.0 * 0.4, rng.within(0.18, 0.36) * (1.0 + much), self.wind.1 * 0.4);
        let at = v(x + rng.within(-r, r), self.rim() - 7.0, z + rng.within(-r, r));
        self.shown(&what, at, fly, 1.0, 0, (0.0, SEEN));
    }

    /// The column of smoke, for one beat. `force` from 0 to 1; `up` is how much of its height it has reached.
    pub fn smoke(&self, force: f64, up: f64, rng: &mut Rng) {
        let (x, _, z) = self.middle();
        let (high, big) = (self.column(), self.big());
        let r = self.m.kind.crater() * 0.5;
        let puffs = if self.giant { 3.0 } else { 2.0 } * (0.35 + 0.65 * force);
        for _ in 0..(puffs + rng.unit()) as u32 {
            let grey = rng.within(0.17, 0.33);
            // From below it is lit by the lava.
            let lit = rng.chance(0.3 * force);
            let (kind, color) = if lit {
                let glow = rng.within(0.25, 0.5);
                ("lit_smoke", [glow, glow * 0.45, glow * 0.25])
            } else {
                ("smoke", [grey; 3])
            };
            let what = |size: f64| format!("{kind}{{color:[{:.2},{:.2},{:.2}],scale:{size:.2}}}", color[0], color[1], color[2]);
            let size = big * if lit { rng.within(2.0, 3.6) } else { rng.within(2.8, 4.8) };
            // (It comes to rest after some 73 times its speed.)
            let rise = high / 73.0 * rng.within(0.7, 1.12) * (0.45 + 0.55 * force);
            let fly = v(rng.within(-0.16, 0.16) + self.wind.0 * 0.6, rise, rng.within(-0.16, 0.16) + self.wind.1 * 0.6);
            self.puff(what, size, v(x + rng.within(-r, r), self.rim() - 4.0, z + rng.within(-r, r)), fly, rng);
        }
        // At the top it spreads out.
        if up >= 1.0 {
            let puffs = if self.giant { 4.2 } else { 1.8 } * force;
            for _ in 0..(puffs + rng.unit()) as u32 {
                let (a, far) = (rng.within(0.0, std::f64::consts::TAU), rng.within(0.1, if self.giant { 1.15 } else { 0.55 }));
                let out = rng.within(4.0, 20.0);
                let grey = rng.within(0.20, 0.36);
                let what = |size: f64| format!("smoke{{color:[{grey:.2},{grey:.2},{:.2}],scale:{size:.2}}}", grey * 1.02);
                let at = v(x + a.cos() * out, self.rim() + high * (0.45 + 0.55 * force) * rng.within(0.78, 1.04), z + a.sin() * out);
                self.puff(what, big * rng.within(4.5, 7.5), at, v(a.cos() * far + self.wind.0, 0.03, a.sin() * far + self.wind.1), rng);
            }
        }
    }

    /// The first moment of it.
    pub fn shown_blast(&self, rng: &mut Rng) {
        let (x, _, z) = self.middle();
        self.shown("ember{scale:2.2}", v(x, self.rim(), z), v(4.0, 2.0, 4.0), 0.9, 60, (0.0, SEEN));
        for _ in 0..14 {
            let (a, grey) = (rng.within(0.0, std::f64::consts::TAU), rng.within(0.18, 0.34));
            let what = |size: f64| format!("smoke{{color:[{grey:.2},{grey:.2},{grey:.2}],scale:{size:.2}}}");
            let fly = v(a.cos() * 0.35, rng.within(0.5, 1.7), a.sin() * 0.35);
            self.puff(what, self.big() * rng.within(2.5, 4.5), v(x, self.rim(), z), fly, rng);
        }
    }

    /// Glowing drops that leap out of the crater.
    pub fn fountain(&self, force: f64, rng: &mut Rng) {
        let (x, _, z) = self.middle();
        self.shown("ember{scale:1.3}", v(x, self.rim() - 3.0, z), v(3.0, 1.0, 3.0), 0.25 + 0.35 * force, (4.0 + 10.0 * force) as u32, (0.0, NEAR));
        for _ in 0..(3.0 * force + rng.unit()) as u32 {
            let fly = v(rng.within(-0.4, 0.4), rng.within(0.9, 1.9) * (0.5 + 0.5 * force), rng.within(-0.4, 0.4));
            let (what, at) = (format!("ember{{scale:{:.1}}}", rng.within(1.4, 2.6)), v(x, self.rim() - 4.0, z));
            self.one(&what, at, fly);
            // (At night a few are seen from afar too.)
            if rng.chance(0.2) {
                self.shown(&what, at, fly, 1.0, 0, (NEAR, SEEN));
            }
        }
    }

    /// Lava bursts out of the side of the mountain.
    pub fn burst(&self, at: Location) {
        self.shown("ember{scale:1.4}", at.point(), v(1.5, 1.0, 1.5), 0.45, 24, (0.0, NEAR));
        self.shown("smoke{color:[0.25,0.23,0.22],scale:0.9}", v(at.x, at.y + 3.0, at.z), v(2.0, 2.0, 2.0), 0.05, 4, (0.0, NEAR));
        server::play_sound("caldera:rock", at, 1.0, 0.7, None);
    }

    /// The trail of a rock.
    pub fn trail(&self, at: &Location, rng: &mut Rng) {
        let grey = rng.within(0.15, 0.3);
        self.one(&format!("smoke{{color:[{grey:.2},{grey:.2},{grey:.2}],scale:0.4}}"), at.point(), v(0.0, 0.02, 0.0));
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
