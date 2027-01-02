//! The end: a small world of its own past the End. Corvin waits there, and behind him the Quiet.
//! It has no life of its own to lose: it is over when somebody says its name.

use crate::fights::{Fights, can_fight, particles, sound};
use crate::land::{Built, flat};
use flint_plugin::prelude::*;
use sight::Sight;
use std::collections::HashSet;

/// The words of the Verse, each with its line, in the order of the stones.
pub const WORDS: [(&str, &str); 9] = [
    ("Hearth", "Stone for the hearth where the small fire lay"),
    ("Branch", "Root for the branch at the break of the day"),
    ("Hand", "Hand to hold fast when the others let go"),
    ("Snow", "White for the first of her seven winters' snow"),
    ("Sun", "Gold for the sun that she drew on the door"),
    ("Wind", "Wind for the kite that comes down no more"),
    ("Song", "Song for the sleeping, and sleep for the song"),
    ("Road", "Dark for the road, and the road was long"),
    ("Salt", "Salt for the eyes that would not look away"),
];
pub const LAST: &str = "Ilse, my Ilse, come home from your play";

/// What is left of its health when the shield goes up again.
const SHIELDS: [f32; 3] = [0.76, 0.5, 0.25];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    /// Nobody is there.
    Empty,
    /// Corvin stands and waits to be spoken to.
    Corvin,
    Duel(i32),
    /// The Quiet comes at this tick.
    Rising(u64),
    /// It is there; which shield is up.
    Quiet { mob: i32, shields: usize, up: bool },
    /// It kneels.
    Kneeling(i32),
    Over(u64),
}

/// What the plugin has to tell the players there.
pub enum Told {
    /// This player has just come in.
    Came(i32),
    /// The place cannot be made.
    Shut(String),
    /// Corvin is beaten: that is their choice.
    Fought,
    Line(String),
    /// The end of the scene: everybody goes home.
    Home,
}

pub struct Finale {
    world: Option<Dimension>,
    stage: Stage,
    lit: HashSet<usize>,
    since: u64,
    bars: HashSet<i32>,
    /// What the other plugins were told of them.
    told: bars::Told,
    sight: Sight,
    /// Who waits for the land there to be ready, and whether they have settled it with Corvin.
    waiting: Vec<(i32, bool)>,
    held: Vec<ChunkPos>,
    /// Who was inside it all the time.
    child: Option<i32>,
}

impl Finale {
    pub fn new() -> Finale {
        Finale { world: Dimension::named("saga:unwritten"), stage: Stage::Empty, lit: HashSet::new(), since: 0, bars: HashSet::new(), told: bars::Told::new("finale"), sight: Sight::new(200), waiting: Vec::new(), held: Vec::new(), child: None }
    }

    fn built(d: Dimension) -> Built {
        Built::new("unwritten", d.block(0, 80, 0), 0)
    }

    /// Whether the last place is there at all.
    pub fn is_open(&self) -> bool {
        self.world.is_some()
    }

    pub fn is_there(&self, l: &Location) -> bool {
        self.world == Some(l.dimension)
    }

    fn spot(&self, name: &str) -> Option<Location> {
        Finale::built(self.world?).spot(name)
    }

    /// Makes the world, if it is not there, and brings a player into it as soon as its land is
    /// ready (`arrivals`).
    pub fn enter(&mut self, p: &Player, chosen: bool) -> Result<(), String> {
        let d = match self.world {
            Some(d) => d,
            None => {
                let mut w = NewWorld::empty("unwritten");
                w.dimension_type = Some("saga:unwritten".into());
                w.biome = Some("saga:unwritten".into());
                w.open()?
            }
        };
        self.world = Some(d);
        if self.held.is_empty() {
            let (a, b) = Finale::built(d).bounds();
            let held = d.chunks((a.x, a.z), (b.x, b.z));
            server::hold_chunks(&held)?;
            self.held = held;
        }
        if self.waiting.iter().all(|w| w.0 != p.id) {
            self.waiting.push((p.id, chosen));
        }
        Ok(())
    }

    /// Who comes in now.
    fn arrivals(&mut self, world: Dimension, now: u64) -> Result<Vec<i32>, String> {
        if self.waiting.is_empty() || !self.held.iter().all(|c| server::is_loaded(world.block(c.x * 16, 64, c.z * 16))) {
            return Ok(Vec::new());
        }
        let waiting = std::mem::take(&mut self.waiting);
        let b = Finale::built(world);
        let floor = b.middle().block().offset(0, -1, 0);
        let made = if server::get_block(floor).ends_with("air") { b.build() } else { Ok(()) };
        server::release_chunks(&std::mem::take(&mut self.held));
        made?;
        let door = self.spot("guest").ok_or("no way in")?;
        for (id, chosen) in &waiting {
            let Some(p) = server::get_player(*id) else { continue };
            if self.stage == Stage::Empty {
                self.lit.clear();
                // Whoever has settled it with Corvin before does not have to do it again.
                self.stage = if *chosen { Stage::Rising(now + 120) } else { Stage::Corvin };
            }
            self.since = now;
            p.teleport(door);
        }
        Ok(waiting.into_iter().map(|w| w.0).collect())
    }

    /// Where Corvin stands, while he does.
    pub fn corvin(&self) -> Option<Location> {
        (self.stage == Stage::Corvin).then(|| self.spot("corvin")).flatten()
    }

    /// He was spared, or it comes to a fight.
    pub fn answer(&mut self, spare: bool, fights: &mut Fights, players: usize, now: u64) {
        if self.stage != Stage::Corvin {
            return;
        }
        let Some(at) = self.spot("corvin") else { return };
        let duel = if spare { None } else { fights.spawn("saga:scholar", at, Some("§7Corvin Ashe"), players) };
        self.stage = duel.map_or(Stage::Rising(now + 100), Stage::Duel);
    }

    /// Whether something is one of the last foes, and may be hurt now.
    pub fn may_hurt(&mut self, e: &Entity, amount: f32) -> Option<bool> {
        match self.stage {
            Stage::Quiet { mob, up, .. } if mob == e.id => {
                if up || e.health - amount < 2.0 {
                    if up {
                        particles("minecraft:enchanted_hit", e.location.offset(0.0, 1.8, 0.0), 12, 0.8, 0.1);
                        sound("minecraft:block.amethyst_block.chime", e.location, 1.0, 0.5);
                    } else {
                        self.kneel(e);
                    }
                    return Some(false);
                }
                Some(true)
            }
            Stage::Kneeling(mob) if mob == e.id => Some(false),
            _ => None,
        }
    }

    fn kneel(&mut self, e: &Entity) {
        self.stage = Stage::Kneeling(e.id);
        let _ = server::merge_entity_data(e.id, "{NoAI:1b,Silent:1b}");
        sound("minecraft:block.beacon.deactivate", e.location, 4.0, 0.5);
        for m in server::entities_near(e.location, 60.0) {
            if m.id != e.id && m.kind.starts_with("saga:hush") {
                m.remove();
            }
        }
    }

    pub fn kneels(&self, entity: i32) -> bool {
        self.stage == Stage::Kneeling(entity)
    }

    /// Somebody said a name.
    pub fn named(&mut self, right: bool, fights: &mut Fights, now: u64) -> bool {
        let Stage::Kneeling(mob) = self.stage else { return false };
        let Some(e) = server::get_entity(mob) else { return false };
        if right {
            particles("minecraft:end_rod", e.location.offset(0.0, 1.5, 0.0), 160, 1.4, 0.15);
            sound("minecraft:block.bell.resonate", e.location, 4.0, 1.2);
            sound("minecraft:ui.toast.challenge_complete", e.location, 4.0, 1.0);
            e.remove();
            let at = Location { y: self.spot("quiet").map_or(e.location.y, |l| l.y.max(e.location.y)), pitch: 0.0, ..e.location };
            if let Ok(c) = Npc::new("§6Ilse").skin(NpcSkin::Custom("ilse".into())).watching(20.0).spawn(at) {
                let _ = c.set_saved(false);
                let _ = server::set_attribute(c.id, "minecraft:scale", 0.62);
                self.child = Some(c.id);
            }
            self.stage = Stage::Over(now + 20 * 14);
            return true;
        }
        // It gets up again, but not as strong.
        let _ = server::merge_entity_data(mob, "{NoAI:0b}");
        server::set_health(mob, e.max_health * 0.2);
        sound("minecraft:entity.warden.roar", e.location, 4.0, 0.6);
        let _ = fights.spawn("saga:herald", e.location.offset(3.0, 0.0, 0.0), None, 1);
        self.stage = Stage::Quiet { mob, shields: SHIELDS.len(), up: false };
        false
    }

    /// The stones a player has to touch now, for the light that leads there.
    fn wanted(shields: usize) -> std::ops::Range<usize> {
        let first = shields.saturating_sub(1) * 3;
        first..(first + 3).min(9)
    }

    pub fn beat(&mut self, beat: u64, now: u64, players: &[Player], fights: &mut Fights) -> Vec<Told> {
        let Some(world) = self.world else { return Vec::new() };
        let here: Vec<&Player> = players.iter().filter(|p| p.location.dimension == world).collect();
        let mut told = match self.arrivals(world, now) {
            Ok(came) => came.into_iter().map(Told::Came).collect(),
            Err(e) => vec![Told::Shut(e)],
        };
        let floor = Finale::built(world).middle();
        for p in here.iter().filter(|p| p.location.y < floor.y - 16.0) {
            if let Some(l) = self.spot("guest") {
                p.teleport(l);
                if can_fight(p) && self.stage != Stage::Corvin {
                    server::damage(p.id, 5.0, None);
                }
                p.send_action_bar("§7You can't leave yet. Finish what you started.");
            }
        }
        if here.iter().any(|p| p.health > 0.0) {
            self.since = now;
        } else if self.stage != Stage::Empty && now > self.since + 200 {
            self.reset();
        }
        if !beat.is_multiple_of(5) {
            return told;
        }
        match self.stage {
            Stage::Duel(mob) if server::get_entity(mob).is_none_or(|e| e.health <= 0.0) => {
                told.push(Told::Fought);
                self.stage = Stage::Rising(now + 140);
            }
            Stage::Rising(due) => {
                if let Some(l) = self.spot("quiet") {
                    particles("minecraft:sculk_soul", l.offset(0.0, 1.0, 0.0), 20, 1.6, 0.05);
                    particles("minecraft:reverse_portal", l.offset(0.0, 1.5, 0.0), 40, 1.0, 0.3);
                    if due <= now {
                        let many = here.iter().filter(|p| can_fight(p)).count().max(1);
                        if let Some(mob) = fights.spawn("saga:quiet", l, Some("§5The Quiet"), many) {
                            sound("minecraft:entity.warden.emerge", l, 5.0, 0.6);
                            told.push(Told::Line("§5The Quiet has no voice, yet you hear it anyway: §7\"...but he asked me to.\"".into()));
                            self.stage = Stage::Quiet { mob, shields: 0, up: false };
                        }
                    }
                }
            }
            Stage::Quiet { mob, shields, up } => match server::get_entity(mob).filter(|e| e.health > 0.0) {
                None => self.stage = Stage::Rising(now + 60),
                Some(e) => self.fight(e, shields, up, beat, now, &here, fights, &mut told),
            },
            Stage::Kneeling(mob) => {
                if let Some(e) = server::get_entity(mob) {
                    particles("minecraft:end_rod", e.location.offset(0.0, 3.4, 0.0), 3, 0.3, 0.01);
                    if beat.is_multiple_of(20) {
                        for p in &here {
                            p.send_action_bar("§6The Quiet kneels! Approach and interact with it to speak its name.");
                        }
                    }
                } else {
                    self.stage = Stage::Rising(now + 60);
                }
            }
            Stage::Over(due) if due <= now => {
                told.push(Told::Home);
                self.reset();
            }
            _ => {}
        }
        self.show(now, &here);
        told
    }

    #[allow(clippy::too_many_arguments)]
    fn fight(&mut self, e: Entity, shields: usize, up: bool, beat: u64, now: u64, here: &[&Player], fights: &mut Fights, told: &mut Vec<Told>) {
        let mob = e.id;
        // It does not leave its ground.
        if let Some(l) = self.spot("quiet").filter(|l| flat(l, &e.location) > 24.0 || e.location.y < l.y - 6.0) {
            e.teleport(l);
        }
        if !up {
            if let Some(at) = SHIELDS.get(shields).filter(|s| e.health / e.max_health.max(1.0) < **s) {
                let _ = at;
                self.stage = Stage::Quiet { mob, shields: shields + 1, up: true };
                sound("minecraft:block.beacon.activate", e.location, 4.0, 0.5);
                let words: Vec<&str> = Finale::wanted(shields + 1).map(|k| WORDS[k].0).collect();
                told.push(Told::Line(format!("§5The Quiet raises a shield of silence! §6Activate the glowing stones: §e{}", words.join(", "))));
                for k in 0..(3 + here.len()).min(8) {
                    let a = k as f64 * 1.9;
                    let _ = fights.spawn(if k % 3 == 2 { "saga:hushed_archer" } else { "saga:hushed" }, e.location.offset(a.cos() * 5.0, 0.0, a.sin() * 5.0), None, 1);
                }
            }
            return;
        }
        for k in 0..12 {
            let a = k as f64 * 0.52 + now as f64 * 0.05;
            particles("minecraft:enchant", e.location.offset(a.cos() * 2.0, 1.0 + (k % 4) as f64 * 0.7, a.sin() * 2.0), 2, 0.05, 0.0);
        }
        let mut open = 0;
        for k in Finale::wanted(shields) {
            if self.lit.contains(&k) {
                continue;
            }
            let Some(l) = self.spot(&format!("word{}", k + 1)) else { continue };
            for h in 0..6 {
                particles("minecraft:end_rod", l.offset(0.0, h as f64 * 1.6, 0.0), 1, 0.1, 0.0);
            }
            if here.iter().any(|p| can_fight(p) && flat(&p.location, &l) < 3.2) {
                self.lit.insert(k);
                sound("minecraft:block.bell.use", l, 4.0, 0.8 + k as f32 * 0.08);
                told.push(Told::Line(format!("§6{}. §e{}", WORDS[k].0, WORDS[k].1)));
            } else {
                open += 1;
            }
        }
        if open == 0 {
            self.stage = Stage::Quiet { mob, shields, up: false };
            particles("minecraft:flash", e.location.offset(0.0, 2.0, 0.0), 1, 0.0, 0.0);
            sound("minecraft:block.glass.break", e.location, 4.0, 0.5);
            told.push(Told::Line("§aThe shield shatters! The Quiet is vulnerable again.".into()));
        } else if beat.is_multiple_of(50) {
            for p in here {
                p.send_action_bar(&format!("§6Activate the glowing stones: §e{open} remaining"));
            }
        }
    }

    fn show(&mut self, now: u64, here: &[&Player]) {
        let mut shown = HashSet::new();
        let (mob, name) = match self.stage {
            Stage::Duel(m) => (m, "§7Corvin Ashe"),
            Stage::Quiet { mob, up: true, .. } => (mob, "§5The Quiet §7(Shielded)"),
            Stage::Quiet { mob, .. } => (mob, "§5The Quiet"),
            _ => (-1, ""),
        };
        if let Some(e) = server::get_entity(mob).filter(|_| mob >= 0) {
            let mut bar = BossBar::new(name, (e.health / e.max_health.max(1.0)).clamp(0.0, 1.0));
            bar.color = BarColor::Purple;
            for p in here {
                if self.sight.sees(p, mob, &e.location, now) {
                    p.set_boss_bar("finale", &bar);
                    shown.insert(p.id);
                }
            }
        }
        for p in self.bars.difference(&shown) {
            server::remove_boss_bar(*p, "finale");
        }
        self.bars = shown;
        if let Some(said) = self.told.news(now, self.bars.iter().map(|p| (*p, Some(mob)))) {
            server::publish(bars::TOPIC, &said);
        }
    }

    /// Nobody is there any more: what is left of the fight goes.
    pub fn reset(&mut self) {
        self.stage = Stage::Empty;
        if let Some(c) = self.child.take() {
            server::remove_entity(c);
        }
        self.lit.clear();
        for p in self.bars.drain() {
            server::remove_boss_bar(p, "finale");
        }
        if let Some(said) = self.told.news(server::current_tick(), []) {
            server::publish(bars::TOPIC, &said);
        }
        if let Some(d) = self.world {
            for e in server::entities(d) {
                if e.kind.starts_with("saga:") {
                    e.remove();
                }
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.stage == Stage::Empty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_shield_takes_three_words() {
        let all: Vec<usize> = (1..=SHIELDS.len()).flat_map(Finale::wanted).collect();
        assert_eq!(all, (0..WORDS.len()).collect::<Vec<_>>());
    }
}
