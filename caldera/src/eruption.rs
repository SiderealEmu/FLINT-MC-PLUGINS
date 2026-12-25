//! One eruption, from the first tremor until its lava is cold.

use crate::config::{Config, Spare};
use crate::feats;
use crate::flow::{Flow, Ground, Top};
use crate::land::{Kind, Land, Paint};
use crate::mountains::Mountain;
use crate::rng::Rng;
use crate::show::Scene;
use flint_plugin::prelude::*;
use flint_plugin::{storage, warn};
use std::f64::consts::TAU;

/// The plugin's beat, in ticks.
pub const BEAT: u64 = 4;
/// How long its smoke takes to go when the blast is over, and its lava to grow cold.
const WANES: u64 = 2400;
const COOLS: u64 = 4800;
/// So many rocks are in the air at a time.
const ROCKS: usize = 24;
/// So many chunks round the crater stay in play.
const HELD: i32 = 7;
/// So many places with lava are written down together.
const PAGE: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The ground trembles.
    Stirs,
    Erupts,
    /// No more lava comes, and the smoke gets less.
    Wanes,
    /// Only the lava is still warm.
    Cools,
}

/// A place that is lava now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    x: i32,
    y: i32,
    z: i32,
    /// It stands in the crater, over the lava that was always there.
    lake: bool,
}

struct Rock {
    entity: i32,
    at: Location,
    born: u64,
}

/// Lava that comes out somewhere, from some moment on.
struct Vent {
    from: u64,
    flow: Flow,
    /// Not in the crater but in the side of the mountain.
    side: Option<(i32, i32)>,
}

pub struct Eruption {
    pub m: Mountain,
    pub giant: bool,
    pub phase: Phase,
    dimension: Dimension,
    /// The ticks at which this phase began and ends.
    from: u64,
    until: u64,
    land: Land,
    vents: Vec<Vent>,
    cells: Vec<Cell>,
    /// So many of them are written down.
    written: usize,
    rocks: Vec<Rock>,
    /// The next tremor, and the next time the sound of it begins.
    tremor: u64,
    rumble: u64,
    lava_a_beat: f64,
    due: f64,
}

pub fn flows(id: u32) -> String {
    format!("flow/{id}/")
}

/// Places as text: seven letters each.
fn pack(m: &Mountain, cells: &[Cell]) -> String {
    let d = |v: i32| char::from_digit(v as u32 % 32, 32).unwrap_or('0');
    let mut out = String::with_capacity(cells.len() * 7);
    for c in cells {
        let (x, z) = (c.x - m.x + 512, c.z - m.z + 512);
        let y = c.y - m.y + 512 + if c.lake { 1024 } else { 0 };
        out.extend([x / 32, x, z / 32, z, y / 1024, y / 32, y].map(d));
    }
    out
}

fn unpack(m: &Mountain, text: &str) -> Vec<Cell> {
    let n: Vec<i32> = text.chars().filter_map(|c| c.to_digit(32).map(|d| d as i32)).collect();
    n.chunks_exact(7).map(|c| Cell { x: c[0] * 32 + c[1] - 512 + m.x, z: c[2] * 32 + c[3] - 512 + m.z, y: c[5] * 32 + c[6] - 512 + m.y, lake: c[4] == 1 }).collect()
}

impl Eruption {
    /// `warn`: for how many ticks the ground trembles before.
    pub fn new(m: Mountain, giant: bool, warn: u64, now: u64, cfg: &Config, spared: Vec<Spare>, rng: &mut Rng) -> Option<Eruption> {
        let dimension = m.dimension()?;
        let mut land = Land::new(dimension, spared, cfg.burn);
        land.look_near(m.y);
        let (cx, cz) = (m.x >> 4, m.z >> 4);
        land.hold((-HELD..=HELD).flat_map(|x| (-HELD..=HELD).map(move |z| (x, z))).filter(|(x, z)| x * x + z * z <= HELD * HELD).map(|(x, z)| (cx + x, cz + z)));
        let _ = rng.next();
        Some(Eruption {
            m,
            giant,
            phase: Phase::Stirs,
            dimension,
            from: now,
            until: now + warn,
            land,
            vents: Vec::new(),
            cells: Vec::new(),
            written: 0,
            rocks: Vec::new(),
            tremor: now,
            rumble: now,
            lava_a_beat: 0.0,
            due: 0.0,
        })
    }

    /// One that the server stopped in the middle of: what is left of it is lava that has to grow cold.
    pub fn left_over(m: Mountain, now: u64, cfg: &Config, spared: Vec<Spare>, rng: &mut Rng) -> Option<Eruption> {
        let mut cells: Vec<Cell> = storage::keys(&flows(m.id)).iter().filter_map(|k| storage::get(k)).flat_map(|t| unpack(&m, &t)).collect();
        if cells.is_empty() {
            return None;
        }
        let mut e = Eruption::new(m, false, 0, now, cfg, spared, rng)?;
        e.written = cells.len();
        e.cells.append(&mut cells);
        e.phase = Phase::Wanes;
        e.wane(now, rng);
        e.from = now.saturating_sub(WANES / 2);
        e.until = now + WANES / 2;
        Some(e)
    }

    /// Its strength at this moment, 0 to 1.
    pub fn force(&self, now: u64) -> f64 {
        let part = (now - self.from) as f64 / (self.until - self.from).max(1) as f64;
        match self.phase {
            Phase::Stirs => 0.0,
            // It comes in waves, and gets less towards the end.
            Phase::Erupts => ((1.0 - 0.45 * part) * (0.86 + 0.14 * (now as f64 * 0.012).sin())).clamp(0.0, 1.0),
            Phase::Wanes => 0.45 * (1.0 - part).max(0.0),
            Phase::Cools => 0.0,
        }
    }

    pub fn lava(&self) -> usize {
        self.cells.len()
    }

    /// Where ash falls and how strongly: the middle, the radius, 0 to 1.
    pub fn ash(&self, now: u64) -> Option<(f64, f64)> {
        let up = if self.phase == Phase::Erupts { ((now - self.from) as f64 / 300.0).min(1.0) } else { 1.0 };
        let force = self.force(now) * up;
        let big = self.m.kind.crater() / 19.0;
        (force > 0.03).then_some((big * if self.giant { 300.0 } else { 190.0 }, force * if self.giant { 1.0 } else { 0.7 }))
    }

    /// One beat. False: all is over.
    pub fn beat(&mut self, now: u64, cfg: &Config, players: &[Player], wind: (f64, f64), rng: &mut Rng) -> bool {
        self.land.at_tick(now);
        let m = self.m.clone();
        let s = Scene { m: &m, giant: self.giant, cfg, players, wind };
        let second = now / BEAT % (20 / BEAT) == 0;
        match self.phase {
            Phase::Stirs => {
                let part = 1.0 - self.until.saturating_sub(now) as f64 / (self.until - self.from).max(1) as f64;
                if now / BEAT % 2 == 0 {
                    s.steam(part, rng);
                }
                if now >= self.tremor {
                    s.shake(0.3 + 0.7 * part, 24 + (24.0 * part) as u32);
                    s.sound(self.dimension, "rumble", (0.35 + 0.5 * part) as f32, rng.within(0.85, 1.1) as f32);
                    self.tremor = now + rng.within(160.0, 300.0) as u64;
                }
                if now >= self.until {
                    self.blast(now, &s, rng);
                }
            }
            Phase::Erupts => {
                let (force, age) = (self.force(now), now - self.from);
                s.smoke(force, age as f64 / 90.0, rng);
                s.fountain(force, rng);
                if now >= self.rumble {
                    s.sound(self.dimension, "rumble", (0.6 + 0.4 * force) as f32, rng.within(0.8, 1.05) as f32);
                    self.rumble = now + 150;
                }
                if now >= self.tremor {
                    s.shake(rng.within(0.5, 1.3) * force, 20 + rng.below(30));
                    self.tremor = now + rng.within(120.0, 340.0) as u64;
                }
                if rng.chance(if self.giant { 0.07 } else { 0.025 } * force) {
                    s.lightning(self.dimension, rng);
                }
                let most = if self.giant { 0.42 } else { 0.2 };
                if self.rocks.len() < ROCKS && rng.chance(most * force * if age < 400 { 1.6 } else { 1.0 }) {
                    self.throw(now, &s, rng);
                }
                if cfg.lava {
                    self.pour(now, &s, rng);
                }
                if second {
                    self.seen(&s);
                }
                if now >= self.until {
                    self.phase = Phase::Wanes;
                    (self.from, self.until) = (now, now + WANES);
                    self.vents.clear();
                    self.wane(now, rng);
                }
            }
            Phase::Wanes => {
                let force = self.force(now);
                if force > 0.2 || now / BEAT % 2 == 0 {
                    s.smoke(force, 1.0, rng);
                }
                self.cool(rng);
                if now >= self.until {
                    self.phase = Phase::Cools;
                }
            }
            Phase::Cools => {
                self.cool(rng);
                if now / BEAT % 6 == 0 {
                    s.steam(0.5, rng);
                }
            }
        }
        if now / BEAT % 3 == 0 {
            if let Some((_, force)) = self.ash(now) {
                s.flakes(force);
            }
        }
        self.fly(now, cfg, &s, rng);
        self.write_down(false);
        self.phase != Phase::Cools || !self.cells.is_empty() || !self.rocks.is_empty()
    }

    /// It begins.
    fn blast(&mut self, now: u64, s: &Scene, rng: &mut Rng) {
        self.phase = Phase::Erupts;
        let lasts = (s.cfg.minutes * 1200.0 * if self.giant { 1.0 } else { 0.65 }) as u64;
        (self.from, self.until) = (now, now + lasts);
        self.rumble = now + 60;
        self.tremor = now + 140;
        s.sound(self.dimension, "eruption", 1.0, if self.giant { 0.85 } else { 1.0 });
        s.shake(if self.giant { 3.2 } else { 2.0 }, 70);
        s.shown_blast(rng);
        for _ in 0..if self.giant { 12 } else { 6 } {
            self.throw(now, s, rng);
        }
        let big = self.m.kind.radius() / 101.0;
        let amount = 7500.0 * s.cfg.amount * big * if self.giant { 1.0 } else { 0.5 };
        let reach = s.cfg.reach;
        let mut vents = vec![Vent { from: now + 60, flow: Flow::new((self.m.x, self.m.z), reach, (amount * 0.55) as i32, 3.4 * big), side: None }];
        let sides = if self.giant { 2 + rng.below(2) } else { rng.below(2) };
        let turn = rng.within(0.0, TAU);
        for k in 0..sides {
            let a = turn + TAU * k as f64 / sides as f64 + rng.within(-0.5, 0.5);
            let r = self.m.kind.radius() * rng.within(0.32, 0.6);
            let at = (self.m.x + (a.cos() * r) as i32, self.m.z + (a.sin() * r) as i32);
            let reach = reach - r as i32;
            let from = now + (lasts as f64 * rng.within(0.05, 0.3)) as u64;
            vents.push(Vent { from, flow: Flow::new(at, reach, (amount * 0.45 / sides as f64) as i32, 2.4), side: Some(at) });
        }
        self.vents = vents;
        self.lava_a_beat = amount / (lasts as f64 * 0.75 / BEAT as f64);
    }

    /// The lava goes on.
    fn pour(&mut self, now: u64, s: &Scene, rng: &mut Rng) {
        let open = self.vents.iter().filter(|v| v.from <= now && !v.flow.over()).count();
        if open == 0 {
            return;
        }
        self.due = (self.due + self.lava_a_beat).min(60.0);
        let each = (self.due / open as f64) as usize;
        if each == 0 {
            return;
        }
        let mut paint = Paint::default();
        for v in self.vents.iter_mut().filter(|v| v.from <= now && !v.flow.over()) {
            if let Some((x, z)) = v.side.take() {
                self.land.look_near(self.m.y - 20);
                let Some(c) = self.land.at(x, z).filter(|c| c.top != Top::Kept) else {
                    v.flow.left = 0;
                    continue;
                };
                let at = Location::in_dimension(self.dimension, x as f64 + 0.5, c.y as f64 + 1.0, z as f64 + 0.5);
                server::explode(at, 3.0, false, s.cfg.rocks_break);
                s.burst(at);
                self.land.forget(x, z);
            }
            self.land.look_near(v.flow.head().map_or(self.m.y, |h| h.1));
            let spills = v.flow.go(&mut self.land, each, rng);
            self.due -= spills.len() as f64;
            for spill in &spills {
                self.land.take(spill, &mut paint, rng);
                if !spill.quenched {
                    self.cells.extend((spill.from..=spill.to).map(|y| Cell { x: spill.x, y, z: spill.z, lake: spill.lake }));
                } else if rng.chance(0.12) {
                    let at = Location::in_dimension(self.dimension, spill.x as f64 + 0.5, spill.to as f64 + 1.2, spill.z as f64 + 0.5);
                    let _ = server::spawn_particle("caldera:steam{color:[0.9,0.9,0.9],scale:0.6}", at, 1, Vec3 { x: 0.3, y: 0.2, z: 0.3 }, 0.03, None);
                    server::play_sound("minecraft:block.lava.extinguish", at, 0.8, rng.within(0.7, 1.1) as f32, None);
                }
            }
        }
        self.due = self.due.max(0.0);
        paint.put(self.dimension, false);
    }

    /// Brings the lava into the order it grows cold in: the farthest first.
    fn wane(&mut self, _now: u64, rng: &mut Rng) {
        let (x, z) = (self.m.x, self.m.z);
        let mut order: Vec<(i64, Cell)> = self.cells.drain(..).map(|c| ((((c.x - x) as f64).hypot((c.z - z) as f64) * 100.0 * rng.within(0.75, 1.25)) as i64, c)).collect();
        order.sort_unstable_by_key(|(far, _)| *far);
        // (The end of the list goes first.)
        self.cells = order.into_iter().map(|(_, c)| c).collect();
        self.lava_a_beat = (self.cells.len() as f64 / ((WANES + COOLS) as f64 / 2.0 / BEAT as f64)).max(0.5);
        self.due = 0.0;
        // In the new order, so that a restart goes on from here.
        self.written = 0;
        self.write_down(true);
    }

    /// Some of the lava turns to rock.
    fn cool(&mut self, rng: &mut Rng) {
        self.due += self.lava_a_beat;
        let n = (self.due as usize).min(self.cells.len());
        if n == 0 {
            return;
        }
        self.due -= n as f64;
        let mut paint = Paint::default();
        for c in self.cells.split_off(self.cells.len() - n) {
            // After a restart its land may not be back yet.
            if !server::is_loaded(self.land.pos(c.x, c.y, c.z)) {
                self.land.hold([(c.x >> 4, c.z >> 4)]);
                self.cells.push(c);
                continue;
            }
            // Somebody may have poured water over it, or built there.
            if server::get_block(self.land.pos(c.x, c.y, c.z)).split('[').next() != Some("minecraft:lava") {
                continue;
            }
            let rock = match (c.lake, rng.below(1000)) {
                (true, _) => "minecraft:air",
                (_, 0..=439) => "minecraft:basalt",
                (_, 440..=679) => "minecraft:blackstone",
                (_, 680..=849) => "minecraft:smooth_basalt",
                (_, 850..=934) => "minecraft:magma_block",
                (_, 935..=969) => "minecraft:tuff",
                (_, 970..=984) => "minecraft:obsidian",
                (_, 985..=996) => "minecraft:gold_ore",
                _ => "minecraft:diamond_ore",
            };
            paint.set(c.x, c.y, c.z, rock);
        }
        paint.put(self.dimension, true);
    }

    /// Writes down where lava is, so that it grows cold after a restart too.
    fn write_down(&mut self, all: bool) {
        if self.phase == Phase::Erupts || all {
            while self.cells.len() - self.written >= if all { 1 } else { PAGE } {
                let end = (self.written + PAGE).min(self.cells.len());
                let key = format!("{}{:04}", flows(self.m.id), self.written / PAGE);
                if let Err(e) = storage::set(&key, pack(&self.m, &self.cells[self.written..end])) {
                    warn!("where the lava is cannot be written down: {e}");
                }
                self.written = end;
            }
        } else if self.cells.len().div_ceil(PAGE) < self.written.div_ceil(PAGE) {
            // (What is cold on the last page is looked at again, and is no lava any more.)
            for page in self.cells.len().div_ceil(PAGE)..self.written.div_ceil(PAGE) {
                storage::delete(&format!("{}{page:04}", flows(self.m.id)));
            }
            self.written = self.cells.len();
        }
    }

    fn throw(&mut self, now: u64, s: &Scene, rng: &mut Rng) {
        let (x, _, z) = s.middle();
        let a = rng.within(0.0, TAU);
        // (The air takes its speed: it gets some fifty times as far as it goes in the first tick.)
        let far = rng.within(0.5, if self.giant { 3.1 } else { 2.0 });
        let up = rng.within(1.3, 2.4);
        let at = Location::in_dimension(self.dimension, x + a.cos() * 3.0, s.rim() + 2.0, z + a.sin() * 3.0);
        let block = ["magma_block", "magma_block", "blackstone", "basalt"][rng.below(4) as usize];
        // (`spawn_entity` makes falling blocks by a command that tells the operators of each.)
        let made = server::run_quietly(&format!(
            "execute in {} run summon minecraft:falling_block {:.2} {:.2} {:.2} {{Tags:[\"caldera.rock\"],BlockState:{{Name:\"minecraft:{block}\"}},Motion:[{:.3}d,{up:.3}d,{:.3}d],Time:1,DropItem:0b,CancelDrop:1b,HasVisualFire:1b,HurtEntities:1b,FallHurtAmount:1.0f,FallHurtMax:12}}",
            self.m.dimension,
            at.x,
            at.y,
            at.z,
            a.cos() * far,
            a.sin() * far
        ));
        if let Err(e) = made {
            warn!("a rock does not fly: {e}");
            return;
        }
        let near = server::select("@e[type=minecraft:falling_block,tag=caldera.rock,distance=..1]", at, None).unwrap_or_default();
        for e in near.into_iter().filter(|e| self.rocks.iter().all(|r| r.entity != e.id)).collect::<Vec<_>>() {
            let _ = server::set_saved(e.id, false);
            self.rocks.push(Rock { entity: e.id, at, born: now });
        }
    }

    /// Looks where the rocks are. One that is gone has come down.
    fn fly(&mut self, now: u64, cfg: &Config, s: &Scene, rng: &mut Rng) {
        for mut r in std::mem::take(&mut self.rocks) {
            match server::get_entity(r.entity) {
                Some(e) if now < r.born + 400 => {
                    r.at = e.location;
                    if rng.chance(0.5) {
                        s.trail(&r.at, rng);
                    }
                    self.rocks.push(r);
                }
                Some(_) => _ = server::remove_entity(r.entity),
                None => self.lands(&r.at, cfg, s, rng),
            }
        }
    }

    fn lands(&mut self, last: &Location, cfg: &Config, s: &Scene, rng: &mut Rng) {
        // (It went on for up to a beat after it was last seen.)
        let (x, z) = (last.x.floor() as i32, last.z.floor() as i32);
        if self.m.away(last) < self.m.kind.crater() {
            return;
        }
        self.land.look_near(last.y as i32);
        let y = self.land.at(x, z).filter(|c| c.top != Top::Kept && (c.y as f64 - last.y).abs() < 12.0).map_or(last.y, |c| c.y as f64 + 1.0);
        let at = Location { y, ..*last };
        let off = self.land.off(x, z);
        let near = |far: f64| s.players.iter().filter(move |p| p.location.distance(&at) < far);
        let close: Vec<Player> = near(9.0).cloned().collect();
        server::explode(at, rng.within(1.8, 3.4) as f32, cfg.burn && off > 14, cfg.rocks_break && off > 8);
        server::play_sound("caldera:rock", at, 0.9, rng.within(0.8, 1.15) as f32, None);
        self.land.forget(x, z);
        if cfg.rocks_break && off > 8 {
            // What is left of the rock. (Fire on magma never goes out, so there is little of that.)
            let mut paint = Paint::default();
            for _ in 0..7 {
                let (x, z) = (x + rng.below(3) as i32 - 1, z + rng.below(3) as i32 - 1);
                if let Some(c) = self.land.at(x, z).filter(|c| c.top == Top::Solid && (c.y as f64 - y).abs() < 6.0) {
                    if self.land.kind_at(x, c.y + 1, z) == Some(Kind::Air) {
                        paint.set(x, c.y + rng.below(2) as i32, z, ["minecraft:basalt", "minecraft:blackstone", "minecraft:basalt", "minecraft:blackstone", "minecraft:magma_block"][rng.below(5) as usize]);
                    }
                }
            }
            paint.put(self.dimension, false);
            self.land.forget(x, z);
        }
        for p in close {
            if server::get_player(p.id).is_some_and(|p| p.health > 0.0) {
                feats::give(&p, "caldera:rock");
            }
        }
    }

    /// Who sees it.
    fn seen(&self, s: &Scene) {
        for p in s.players.iter().filter(|p| p.location.dimension == self.dimension) {
            let away = self.m.away(&p.location);
            if away < 260.0 {
                feats::give(p, "caldera:witness");
                if self.giant {
                    feats::give(p, "caldera:giant");
                }
                if away < self.m.kind.crater() + 7.0 && p.location.y > s.rim() - 14.0 && p.location.y < s.rim() + 12.0 {
                    feats::give(p, "caldera:brave");
                }
            }
        }
    }

    /// It is to stop now: only the lava still has to grow cold.
    pub fn calm(&mut self, now: u64, rng: &mut Rng) {
        if matches!(self.phase, Phase::Stirs | Phase::Erupts) {
            self.phase = Phase::Wanes;
            (self.from, self.until) = (now, now + WANES / 4);
            self.vents.clear();
            self.wane(now, rng);
        }
    }

    /// The server or the plugin stops.
    pub fn stop(&mut self) {
        for r in self.rocks.drain(..) {
            server::remove_entity(r.entity);
        }
        if self.phase == Phase::Erupts {
            self.write_down(true);
        }
        self.land.let_go();
    }

    pub fn end(mut self) {
        self.stop();
        storage::keys(&flows(self.m.id)).iter().for_each(|k| storage::delete(k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mountains;

    #[test]
    fn lava_is_read_as_it_was_written() {
        let m = Mountain { id: 1, kind: mountains::Kind::Great, dimension: "minecraft:overworld".into(), x: -1000, y: 150, z: 777, rests: 0 };
        let cells = vec![Cell { x: -1000, y: 151, z: 777, lake: true }, Cell { x: -1320, y: -60, z: 1097, lake: false }, Cell { x: -680, y: 300, z: 457, lake: false }];
        assert_eq!(unpack(&m, &pack(&m, &cells)), cells);
        assert_eq!(pack(&m, &cells).len(), 21);
    }
}
