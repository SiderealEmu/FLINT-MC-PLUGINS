//! What one player has of the weather: the colour of the air and how far one sees, what flies by,
//! what is heard, and what it does to them.

use crate::config::Config;
use crate::feats;
use crate::looks::{self, FULL, STEPS};
use crate::storms::{Climate, Dice, Felt, Haze, Kind, Sky, Wind, climate, smooth};
use flint_plugin::prelude::*;
use flint_plugin::{PlayerTime, warn};
use std::cell::RefCell;
use std::collections::HashSet;

/// Every so many ticks a player is seen to.
pub const BEAT: u64 = 4;
/// How long the sounds are that go on and on; each fades into the next.
const LOOP: u64 = 115;
const HAIL_LOOP: u64 = 66;

/// A cloud of ash that another plugin tells of.
#[derive(Clone, Debug)]
pub struct Ash {
    pub x: f64,
    pub z: f64,
    pub radius: f64,
    pub strength: f64,
}

#[derive(Default, Clone, Debug)]
pub struct Season {
    pub name: String,
    pub biomes: HashSet<String>,
    pub foliage: Vec<(String, u32)>,
}

impl Season {
    /// The season as far as a biome has any.
    pub fn of(&self, biome: &str) -> Option<&str> {
        self.biomes.contains(biome).then_some(self.name.as_str())
    }
}

/// What everybody shares at this moment.
pub struct Air<'a> {
    pub cfg: &'a Config,
    pub sky: &'a Sky,
    pub ash: &'a [Ash],
    pub season: &'a Season,
    pub now: u64,
    /// How dark the night is, 0 to 1.
    pub night: f64,
    /// Feet of tornadoes, with how grown they are.
    pub feet: &'a [(Location, f64)],
}

pub struct Person {
    pub land: Climate,
    pub biome: String,
    pub winter: bool,
    /// Something is over their head, and they are deep in the ground.
    pub roof: bool,
    pub deep: bool,
    pub felt: Felt,
    looked: u64,
    haze: Haze,
    level: f64,
    /// What their game was told: the clocks on Java, the step on Bedrock.
    clocks: [i32; 3],
    step: usize,
    chill: u32,
    /// Whether a fire is near, as far as somebody had to know since the last look.
    fire: Option<bool>,
    told: Option<Kind>,
    heard: u64,
    pattered: u64,
    roared: u64,
    gust: u64,
    asked: u64,
}

impl Person {
    pub fn new() -> Person {
        Person {
            land: Climate::Mild,
            biome: String::new(),
            winter: false,
            roof: false,
            deep: false,
            felt: Felt { kind: None, strength: 0.0, wind: Wind::default() },
            looked: 0,
            haze: Haze::Grey,
            level: 0.0,
            clocks: [0; 3],
            step: 0,
            chill: 0,
            fire: None,
            told: None,
            heard: 0,
            pattered: 0,
            roared: 0,
            gust: 0,
            asked: 0,
        }
    }

    fn look(&mut self, p: &Player, air: &Air) {
        let at = p.location.block();
        let biome = server::biome(at);
        // (Most look again at the one they stood in before, and telling its climate takes many searches in its name.)
        if biome != self.biome {
            self.land = climate(&biome);
            self.biome = biome;
        }
        self.winter = air.season.of(&self.biome) == Some("winter");
        let top = server::highest_block(p.location.dimension, at.x, at.z).unwrap_or(at.y);
        self.roof = top > at.y + 1;
        self.deep = top - at.y > 12 && at.light().is_none_or(|l| l.sky == 0);
        self.fire = None;
    }

    /// Out in the open, and somebody the weather can do something to.
    fn exposed(&self, p: &Player) -> bool {
        !self.roof && matches!(p.game_mode, GameMode::Survival | GameMode::Adventure) && p.health > 0.0
    }

    pub fn beat(&mut self, p: &Player, air: &Air, dice: &mut Dice) {
        if self.looked == 0 || air.now >= self.looked + 20 {
            self.looked = air.now;
            self.look(p, air);
        }
        let (x, z) = (p.location.x, p.location.z);
        self.felt = air.sky.felt(x, z, self.land, self.winter);
        self.breathe(p, air);
        if self.deep {
            return;
        }
        self.listen(p, air);
        if !self.roof {
            self.show(p, dice);
        }
        self.bear(p, air, dice);
        self.tell(p, air);
    }

    // ----- the colour of the air -----

    /// Which haze there should be, and how much.
    fn wanted(&self, p: &Player, air: &Air) -> (Haze, f64) {
        if self.deep {
            return (self.haze, 0.0);
        }
        let (x, z) = (p.location.x, p.location.z);
        let day = 1.0 - air.night;
        let storm = self.felt.kind.and_then(|k| k.traits().haze.map(|(h, most)| (h, most * self.felt.strength * if h == Haze::Heat { day } else { 1.0 })));
        let ash = air.ash.iter().map(|a| a.strength * smooth((a.radius - (x - a.x).hypot(z - a.z)) / (a.radius * 0.6).max(1.0))).fold(0.0, f64::max);
        let (haze, level) = [storm, Some((Haze::Ash, ash * 0.81))].into_iter().flatten().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((self.haze, 0.0));
        (haze, if self.roof { level * 0.6 } else { level })
    }

    fn breathe(&mut self, p: &Player, air: &Air) {
        if !air.cfg.fog {
            return;
        }
        let (haze, to) = self.wanted(p, air);
        // From one colour to another by way of clear air.
        let to = if haze != self.haze && self.level > 0.0 { 0.0 } else { to };
        if self.level == 0.0 {
            self.haze = haze;
        }
        self.level += (to - self.level).clamp(-0.02, 0.012);
        if self.level < 0.004 && to == 0.0 {
            self.level = 0.0;
        }
        match p.edition {
            Edition::Java => self.java(p, air.night),
            Edition::Bedrock => self.bedrock(p),
        }
    }

    fn java(&mut self, p: &Player, night: f64) {
        let near = (self.level * FULL).round() as i32;
        // The air is coloured long before it is thick.
        // Under a tornado it hardly is, so that one sees it come.
        let coloured = if self.haze == Haze::Murk { 18.0 } else if self.haze == Haze::Grey { 4.5 } else { 2.2 };
        let colour = ((self.level * coloured).min(1.0).powf(0.7) * FULL).round() as i32;
        let dark = (night * colour as f64).round() as i32;
        let names = ["near", self.haze.id(), "night"];
        for ((told, now), name) in self.clocks.iter_mut().zip([near, colour, dark]).zip(names) {
            if *told == now {
                continue;
            }
            *told = now;
            let time = (now > 0).then_some(PlayerTime { ticks: now as u32, moving: false });
            if let Err(e) = p.set_clock(&looks::clock(name), time) {
                warn!("{} sees no fog: {e}", p.name);
            }
        }
    }

    fn bedrock(&mut self, p: &Player) {
        let step = (self.level * STEPS as f64).round() as usize;
        if step == self.step {
            return;
        }
        self.step = step;
        let id = looks::bedrock_fog(self.haze, step);
        let fogs: &[&str] = if step == 0 { &[] } else { &[&id] };
        if let Err(e) = p.set_fogs(fogs) {
            warn!("{} sees no fog: {e}", p.name);
        }
    }

    /// Their game shows none of it any more.
    pub fn clear(&mut self, p: &Player) {
        self.level = 0.0;
        match p.edition {
            Edition::Java => self.java(p, 0.0),
            Edition::Bedrock => self.bedrock(p),
        }
    }

    // ----- what flies by -----

    fn show(&self, p: &Player, dice: &mut Dice) {
        let (wind, s) = (self.felt.wind, self.felt.strength);
        let way = wind.way();
        let strong = wind.strength();
        let mut fly = |name: &str, colour: u32, scale: f64, n: f64, speed: f64, fall: f64| {
            let n = n.floor() as usize + usize::from(dice.part() < n.fract());
            for _ in 0..n {
                let ahead = dice.between((3.0, 11.0));
                let (a, b) = (dice.either() * 10.0, dice.either());
                let at = p.location.offset(-way.0 * ahead - way.1 * a, dice.between((-0.5, 6.0)), -way.1 * ahead + way.0 * a);
                let to = Vec3::new(way.0 - way.1 * b * 0.15, dice.either() * 0.08 - fall, way.1 + way.0 * b * 0.15);
                particle(name, colour, scale * dice.between((0.7, 1.3)), at, to, (speed * dice.between((0.7, 1.2))) as f32, Some(p.id));
            }
        };
        match self.felt.kind {
            Some(Kind::Sandstorm) => {
                // Lighter and darker than the air, or none of it would be seen.
                fly("grain", 0xf6dfb2, 1.1, 7.0 * s, 0.75, 0.02);
                fly("grain", 0x7d5220, 1.0, 7.0 * s, 0.7, 0.02);
                fly("puff", 0xa9793a, 1.3, 1.2 * s, 0.5, 0.01);
                fly("puff", 0xe6c288, 1.2, 1.0 * s, 0.42, 0.01);
            }
            Some(Kind::Blizzard) => {
                fly("flake", 0xffffff, 1.0, 9.0 * s, 0.7, 0.18);
                fly("puff", 0xeef3f8, 1.1, 1.3 * s, 0.5, 0.03);
            }
            Some(Kind::Windstorm | Kind::Tornado | Kind::Thunderstorm) if strong > 0.5 => {
                fly("streak", 0xe8eef2, 1.0, 1.4 * strong * s, 0.95, 0.0);
                fly("grain", 0x8a7a5c, 0.9, 2.5 * strong * s, 0.6, 0.0);
            }
            Some(Kind::Hail) => {
                for _ in 0..(7.0 * s) as usize {
                    let at = p.location.offset(dice.either() * 9.0, dice.between((5.0, 9.0)), dice.either() * 9.0);
                    particle("stone", 0xf2f8ff, dice.between((0.8, 1.7)), at, Vec3::new(way.0 * 0.25, -1.0, way.1 * 0.25), 0.7, Some(p.id));
                }
            }
            _ => {}
        }
    }

    // ----- what is heard -----

    fn listen(&mut self, p: &Player, air: &Air) {
        let ear = p.location.offset(0.0, 1.6, 0.0);
        let inside = if self.roof { 0.35 } else { 1.0 };
        let play = |name: &str, volume: f64, pitch: f32| _ = server::play_sound(name, ear, volume as f32, pitch, Some(&[p.id]));
        let strong = self.felt.wind.strength();
        if air.now >= self.heard && strong > 0.3 {
            self.heard = air.now + LOOP;
            let volume = ((strong - 0.25) / 0.75).clamp(0.0, 1.0) * inside;
            match self.felt.kind {
                Some(Kind::Sandstorm) if self.felt.strength > 0.2 => play("tempest:sand", volume * 0.8, 1.0),
                _ if strong > 0.62 => play("tempest:gale", volume * 0.8, 1.0),
                _ => play("tempest:wind", volume * 0.6, 1.0),
            }
        }
        if air.now >= self.pattered && self.felt.kind == Some(Kind::Hail) && self.felt.strength > 0.15 {
            self.pattered = air.now + HAIL_LOOP;
            play("tempest:hail", self.felt.strength * (0.3 + 0.4 * inside), 1.0);
        }
        if air.now >= self.roared
            && let Some(near) = air.feet.iter().filter(|(at, _)| at.dimension == p.location.dimension).map(|(at, g)| (at.x - p.location.x).hypot(at.z - p.location.z) / g.max(0.2)).min_by(f64::total_cmp).filter(|d| *d < 220.0)
        {
            self.roared = air.now + LOOP;
            play("tempest:roar", (1.0 - near / 220.0).powf(0.8), 1.0);
        }
    }

    // ----- what it does to them -----

    fn bear(&mut self, p: &Player, air: &Air, dice: &mut Dice) {
        let Felt { kind, strength, wind } = self.felt;
        let feel = &air.cfg.feel;
        let out = self.exposed(p);
        // Gusts come one by one, stronger ones sooner.
        let strong = wind.strength();
        if strong > 0.6 && air.now >= self.gust {
            let first = self.gust == 0;
            self.gust = air.now + dice.between((70.0, 220.0)) as u64;
            if !first && out && feel.wind_pushes {
                let _ = server::play_sound("tempest:gust", p.location, 0.5 + 0.4 * strong as f32, dice.between((0.85, 1.15)) as f32, Some(&[p.id]));
                let way = wind.way();
                for n in 0..5 {
                    let side = (n as f64 - 2.0) * 1.3;
                    let at = p.location.offset(-way.0 * 6.0 - way.1 * side, 1.0 + dice.part(), -way.1 * 6.0 + way.0 * side);
                    particle("streak", 0xf4f8fa, 1.4, at, Vec3::new(way.0, 0.0, way.1), 1.1, Some(p.id));
                }
                // Who ducks, or sits in something, stays where they are.
                if !p.sneaking && server::vehicle(p.id).is_none() && !server::get_flight(p.id).is_some_and(|f| f.flying) {
                    let by = (strong - 0.45) * 0.8;
                    let _ = server::add_velocity(p.id, Vec3::new(way.0 * by, 0.02, way.1 * by));
                }
            }
        }
        // Cold.
        let biting = out && feel.blizzards_freeze && kind == Some(Kind::Blizzard) && strength > 0.35 && !*self.fire.get_or_insert_with(|| fire_near(p.location.block()));
        if biting || self.chill > 0 {
            let warm = biting && dressed(p.id);
            if warm {
                feats::give(p, "tempest:blizzard");
            }
            self.chill = if biting && !warm { (self.chill + (BEAT as f64 * strength * 0.8) as u32).min(170) } else { self.chill.saturating_sub(BEAT as u32 * 3) };
            let _ = server::set_frozen_ticks(p.id, self.chill);
        }
        if !out || air.now < self.asked + 20 {
            return;
        }
        self.asked = air.now;
        match kind {
            Some(Kind::Hail) if feel.hail_hurts && strength > 0.3 && dice.part() < 0.35 * strength => {
                let helmet = server::inventory(p.id).get(39).cloned().flatten();
                if helmet.is_some() {
                    let _ = server::play_sound("minecraft:item.shield.block", p.location, 0.25, 1.9, None);
                    feats::give(p, "tempest:hail");
                } else {
                    let _ = server::damage(p.id, 1.0, None, None);
                }
            }
            Some(Kind::Sandstorm) if strength > 0.5 => feats::give(p, "tempest:sandstorm"),
            Some(Kind::Heat) if feel.heat_tires && strength > 0.4 && air.night < 0.2 && !in_water(p) => _ = server::add_exhaustion(p.id, 0.12 * strength as f32),
            _ => {}
        }
    }

    fn tell(&mut self, p: &Player, air: &Air) {
        let Felt { kind, strength, .. } = self.felt;
        let kind = kind.filter(|_| strength > if self.told == kind { 0.1 } else { 0.35 });
        if kind == self.told {
            return;
        }
        self.told = kind;
        let words = match kind {
            Some(Kind::Hail) => "§bIt's starting to hail. Put on a helmet or get under cover.",
            Some(Kind::Blizzard) => "§bBlizzard! Wear leather armor or stay near a fire to keep warm.",
            Some(Kind::Sandstorm) => "§6A sandstorm is rolling in.",
            Some(Kind::Heat) => "§6It's getting hot. Find shade or water.",
            Some(Kind::Windstorm) => "§7High winds! Sneak to hold your ground.",
            Some(Kind::Tornado) => "§cThe sky is turning green—a tornado is forming!",
            _ => return,
        };
        if air.cfg.tell {
            p.send_action_bar(words);
        }
    }
}

/// Hundreds are made each second, and `{:.2}` took a quarter of the whole plugin's time.
fn particle_id(id: &mut String, name: &str, colour: u32, scale: f64) {
    id.clear();
    id.extend(["tempest:", name, "{color:["]);
    for (n, shift) in [16, 8, 0].into_iter().enumerate() {
        if n > 0 {
            id.push(',');
        }
        // A part of 255, in hundredths.
        hundredths(id, (((colour >> shift) & 255) * 200 + 255) / 510);
    }
    id.push_str("],scale:");
    hundredths(id, (scale * 100.0).round() as u32);
    id.push('}');
}

thread_local! {
    /// Where the name of each particle is written, one after the other.
    static NAME: RefCell<String> = const { RefCell::new(String::new()) };
}

fn hundredths(to: &mut String, n: u32) {
    match n / 100 {
        whole @ 0..10 => to.push((b'0' + whole as u8) as char),
        whole => to.push_str(&whole.to_string()),
    }
    to.extend(['.', (b'0' + (n / 10 % 10) as u8) as char, (b'0' + (n % 10) as u8) as char]);
}

/// One of ours that flies a way.
pub fn particle(name: &str, colour: u32, scale: f64, at: Location, to: Vec3, speed: f32, only: Option<i32>) {
    NAME.with_borrow_mut(|id| {
        particle_id(id, name, colour, scale);
        if let Err(e) = server::spawn_particle(id, at, 0, to, speed, only.as_ref().map(std::slice::from_ref)) {
            warn!("no {name}: {e}");
        }
    });
}

/// Whether they wear a piece of leather, which keeps the cold out as it does in powder snow, or Emberdeep's whole Rime
/// armor, which no cold gets through.
fn dressed(id: i32) -> bool {
    let worn: Vec<_> = server::inventory(id).into_iter().skip(36).take(4).flatten().collect();
    worn.iter().any(|i| i.id.starts_with("minecraft:leather_")) || worn.iter().filter(|i| i.id.starts_with("emberdeep:rime_")).count() == 4
}

fn in_water(p: &Player) -> bool {
    server::block(p.location.block()).starts_with("minecraft:water")
}

fn fire_near(at: BlockPos) -> bool {
    let Ok(area) = server::read_blocks(at.offset(-4, -2, -4), at.offset(4, 2, 4)) else { return false };
    let warm: Vec<bool> = area
        .palette
        .iter()
        .map(|b| {
            let id = crate::id_of(b);
            matches!(id, "minecraft:fire" | "minecraft:soul_fire" | "minecraft:lava" | "minecraft:magma_block") || block_property(b, "lit") == Some("true") && ["campfire", "furnace", "smoker"].iter().any(|w| id.ends_with(w))
        })
        .collect();
    warm.contains(&true) && area.blocks.iter().any(|b| warm[*b as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_are_named_as_format_would() {
        // (One after the other in the same place, as in the game.)
        let mut id = String::new();
        for c in 0..256 {
            for scale in [0.05, 0.734, 1.0, 2.599, 12.346] {
                let part = c as f32 / 255.0;
                particle_id(&mut id, "leaf", c << 16 | c, scale);
                assert_eq!(id, format!("tempest:leaf{{color:[{part:.2},0.00,{part:.2}],scale:{scale:.2}}}"));
            }
        }
    }
}
