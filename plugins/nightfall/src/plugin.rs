//! Who sees what of the night, and what a red moon does to monsters.

use crate::config::Config;
use crate::looks::{self, CLOCKS};
use crate::night::{self, DAY, Kind, Shades};
use flint_plugin::prelude::*;
use flint_plugin::{PlayerTime, SpawnGroup, Spawning, warn};
use peril::Peril;
use serde_json::json;
use std::collections::HashMap;

/// Ticks between two looks at the sky.
const BEAT: u32 = 20;
/// The most a shade changes from one look to the next, when it is not the sun that sets.
const STEP: f64 = 0.09;
/// The game's own number of monsters around a player.
const MONSTERS: f64 = 70.0;
/// On each monster a red moon made stronger.
const TAG: &str = "nightfall.red";
/// What matters only under a red moon.
const HEARD: [&str; 4] = ["on_entity_spawn", "on_damage", "on_entity_drops", "on_sleep"];
/// Who grows stronger, and how fast each is by nature. (An attribute that is asked for has all counted in, a child's haste too.)
const STRONGER: [(&str, f64); 28] = [
    ("minecraft:zombie", 0.23),
    ("minecraft:husk", 0.23),
    ("minecraft:drowned", 0.23),
    ("minecraft:zombie_villager", 0.23),
    ("minecraft:skeleton", 0.25),
    ("minecraft:stray", 0.25),
    ("minecraft:bogged", 0.25),
    ("minecraft:parched", 0.25),
    ("minecraft:spider", 0.3),
    ("minecraft:cave_spider", 0.3),
    ("minecraft:creeper", 0.25),
    ("minecraft:witch", 0.25),
    ("minecraft:enderman", 0.3),
    ("minecraft:pillager", 0.35),
    ("minecraft:vindicator", 0.35),
    ("minecraft:silverfish", 0.25),
    ("minecraft:phantom", 0.0),
    // (Of Unique Mobs, which puts them in the place of spiders, creepers, zombies and skeletons.)
    ("uniquemobs:mosscrawl", 0.3),
    ("uniquemobs:glowspin", 0.32),
    ("uniquemobs:dunestalk", 0.3),
    ("uniquemobs:rimecrawl", 0.3),
    ("uniquemobs:briarfuse", 0.25),
    ("uniquemobs:rimefuse", 0.25),
    ("uniquemobs:emberfuse", 0.23),
    ("uniquemobs:stormfuse", 0.27),
    ("uniquemobs:splitfuse", 0.22),
    ("uniquemobs:gravecrawl", 0.31),
    ("uniquemobs:rattler", 0.27),
];
/// What there may be one more of when such a monster is beaten.
const SPOILS: [&str; 10] = ["rotten_flesh", "bone", "arrow", "string", "gunpowder", "spider_eye", "ender_pearl", "redstone", "glowstone_dust", "phantom_membrane"];
const LOOK_TESTS: &[&str] = &[include_str!("../testbench/red.toml"), include_str!("../testbench/dark.toml"), include_str!("../testbench/bright.toml")];

/// What a player has before their eyes, and what their game was told of it.
#[derive(Default)]
struct Sight {
    shades: Shades,
    clocks: Option<[u32; CLOCKS.len()]>,
    fog: Option<String>,
    /// Days between the world's and the one they are told.
    ahead: u64,
    /// The day whose red moon they were told of.
    warned: Option<u64>,
}

pub struct Nightfall {
    cfg: Config,
    seed: i64,
    day: u64,
    time: u32,
    kind: Kind,
    /// What somebody asked for, and on which day.
    asked: Option<(u64, Kind)>,
    peril: Peril,
    sights: HashMap<i32, Sight>,
    /// A red moon is up, and its monsters are out.
    red: bool,
    told: String,
    dice: u64,
}

/// Tells the other plugins.
fn say(topic: &str, what: &str) {
    if let Err(e) = server::publish(topic, what) {
        warn!("{topic}: {e}");
    }
}

fn toward(from: f64, to: f64) -> f64 {
    from + (to - from).clamp(-STEP, STEP)
}

/// Deep in the ground, where no night is seen.
fn below(p: &Player) -> bool {
    let at = p.location.block();
    at.light().is_some_and(|l| l.sky == 0) && server::highest_block(p.location.dimension, at.x, at.z).is_some_and(|top| top > at.y + 6)
}

impl Nightfall {
    fn look(&mut self) {
        (self.day, self.time) = (server::day(None), server::time_of_day(None));
        if self.asked.is_some_and(|a| a.0 != self.day) {
            self.asked = None;
        }
        self.kind = self.asked.map_or_else(|| night::of(&self.cfg, self.seed, self.day), |a| a.1);
        let red = self.kind == Kind::Red && night::is_night(self.time);
        if red != self.red {
            self.red = red;
            self.rise(red);
        }
        self.tell_others(false);
    }

    /// Monsters come out, or it is over.
    fn rise(&self, red: bool) {
        let more = red.then(|| Spawning { most: (MONSTERS * self.cfg.red.monsters).round() as u32, every: 1 });
        if let Err(e) = server::set_spawning(Dimension::Overworld, SpawnGroup::Monsters, more) {
            warn!("the number of monsters stays: {e}");
        }
        self.listen(red);
    }

    fn listen(&self, on: bool) {
        for event in HEARD {
            if let Err(e) = server::hear(event, on) {
                warn!("{event}: {e}");
            }
        }
    }

    fn tell_others(&mut self, anyway: bool) {
        let kind = if night::is_night(self.time) { self.kind.id() } else { "day" };
        let said = json!({ "now": kind, "tonight": self.kind.id(), "day": self.day }).to_string();
        if anyway || said != self.told {
            say("nightfall:now", &said);
            say(peril::RED, if self.red { "150" } else { "" });
            self.told = said;
        }
    }

    fn show(&mut self, p: &Player, at_once: bool) {
        let out = p.location.dimension == Dimension::Overworld;
        let bedrock = p.edition == Edition::Bedrock;
        let mut to = if out { night::shades(self.kind, self.time) } else { Shades::default() };
        let s = self.sights.entry(p.id).or_default();
        // (A fog does not keep to the open by itself.)
        let hidden = to != Shades::default() && below(p);
        if hidden {
            to = Shades::default();
        }
        s.shades = if at_once || hidden {
            to
        } else {
            Shades { dark: toward(s.shades.dark, to.dark), red: toward(s.shades.red, to.red) }
        };
        let moon = night::moon(self.kind, self.day, self.time);
        if bedrock {
            let fog = looks::fog(s.shades);
            if fog != s.fog {
                if let Err(e) = p.set_fogs(&fog.iter().map(String::as_str).collect::<Vec<_>>()) {
                    warn!("no fog for {}: {e}", p.name);
                }
                s.fog = fog;
            }
            let ahead = if out { looks::told_day(self.day, moon).map_or(0, |d| d - self.day) } else { 0 };
            if ahead != s.ahead {
                let time = (ahead > 0).then(|| PlayerTime { ticks: ((self.day + ahead) % (night::MONTH * 1000) + night::MONTH) as u32 * DAY + self.time, moving: true });
                if let Err(e) = server::set_player_time(p.id, time) {
                    warn!("no moon for {}: {e}", p.name);
                }
                s.ahead = ahead;
            }
        } else {
            let now = looks::clocks(s.shades, moon);
            let told = s.clocks.map_or([None; CLOCKS.len()], |c| c.map(Some));
            for ((clock, now), told) in CLOCKS.iter().zip(now).zip(told) {
                if told != Some(now)
                    && let Err(e) = p.set_clock(clock, Some(PlayerTime { ticks: now, moving: false }))
                {
                    warn!("no night for {}: {e}", p.name);
                }
            }
            s.clocks = Some(now);
        }
        if out && self.kind == Kind::Red && self.time > 12_200 && self.time < 23_000 && s.warned != Some(self.day) {
            s.warned = Some(self.day);
            if self.cfg.red.tell {
                warn_of_it(p);
            }
        }
    }

    /// How dangerous it is to be at a place.
    fn peril_at(&self, at: &Location) -> f64 {
        if self.peril.is_usual() {
            return peril::USUAL;
        }
        let players = server::online_players();
        self.peril.at(players.iter().filter(|p| p.location.dimension == at.dimension).map(|p| (p.uuid.as_str(), p.location.distance(at))))
    }

    /// From 0 to below 1.
    fn chance(&mut self) -> f64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A monster came by itself, or a plugin put it where one did.
    fn came(&self, e: &Entity) {
        if !self.red || e.location.dimension != Dimension::Overworld || self.cfg.red.strength == 0.0 {
            return;
        }
        let Some((_, speed)) = STRONGER.iter().find(|s| e.kind == s.0) else { return };
        let by = self.cfg.red.strength * self.peril_at(&e.location).min(1.5);
        if let Err(why) = self.strengthen(e, *speed, by) {
            warn!("a {} stays as it is: {why}", e.kind);
        }
    }

    fn strengthen(&self, e: &Entity, speed: f64, by: f64) -> Result<(), Error> {
        let health = e.max_health as f64 * (1.0 + 0.5 * by);
        server::set_attribute(e.id, "minecraft:max_health", health)?;
        server::set_health(e.id, health as f32)?;
        if speed > 0.0 {
            server::set_attribute(e.id, "minecraft:movement_speed", speed * (1.0 + 0.12 * by))?;
        }
        server::add_entity_tag(e.id, TAG)?;
        Ok(())
    }

    fn tonight(&self) -> String {
        let night = match self.kind {
            Kind::Red => "§cThe moon is red tonight.§r Monsters are stronger, and there are more of them.".to_string(),
            k => format!(
                "Tonight is {}.",
                match k.id() {
                    "bright" => "bright, with a clear moon",
                    "dark" => "very dark",
                    _ => "a night like most",
                }
            ),
        };
        let full = (night::MONTH - self.day % night::MONTH) % night::MONTH;
        let full = match full {
            0 => "The moon is full.".to_string(),
            1 => "Full moon tomorrow.".to_string(),
            n => format!("Full moon in {n} days."),
        };
        format!("{night} {full}")
    }

    fn ask_for(&mut self, kind: Option<Kind>) {
        self.asked = kind.map(|k| (self.day, k));
        self.sights.values_mut().for_each(|s| s.warned = None);
        self.beat(false);
    }

    fn beat(&mut self, at_once: bool) {
        self.look();
        for p in server::online_players() {
            self.show(&p, at_once);
        }
    }
}

fn warn_of_it(p: &Player) {
    let (name, line) = ("§cRed Moon", "Monsters are stronger tonight");
    // (Biome Titles shows titles one after the other, if it is there.)
    if server::plugins().iter().any(|p| p.id == "biometitles") {
        say("biometitles:title", &format!("{}|{name}|{line}", p.id));
    } else {
        p.send_title(name, line);
    }
    p.play_sound("minecraft:entity.wolf.growl");
}

impl Plugin for Nightfall {
    fn info(info: PluginInfo) -> PluginInfo {
        PluginInfo { name: "Nightfall".into(), ..info }
    }

    fn content() -> Content {
        looks::content()
    }

    fn enable() -> Result<Self, String> {
        let cfg = Config::load()?;
        Command::new("nightfall").description("What kind of night it is").usage("/nightfall [next | red | bright | dark | plain | auto]").register()?;
        let seed = server::get_server_info().seed;
        let mut n = Nightfall {
            cfg,
            seed,
            day: 0,
            time: 0,
            kind: Kind::Plain(1.0),
            asked: None,
            peril: Peril::default(),
            sights: HashMap::new(),
            red: false,
            told: String::new(),
            dice: (seed as u64 ^ server::game_time().rotate_left(17)) | 1,
        };
        n.listen(false);
        say(peril::ASK, "");
        LOOK_TESTS.iter().for_each(|t| say("testbench:test", t));
        server::schedule(BEAT, BEAT);
        n.beat(true);
        Ok(n)
    }

    fn disable(&mut self) {
        say(peril::RED, "");
        say("nightfall:now", r#"{"gone":true}"#);
    }

    fn on_timer(&mut self, _task: u32) {
        self.beat(false);
    }

    fn on_join(&mut self, player: Player) {
        self.sights.remove(&player.id);
        self.show(&player, true);
    }

    fn on_quit(&mut self, player: Player) {
        self.sights.remove(&player.id);
    }

    fn on_message(&mut self, _from: String, topic: String, payload: String) {
        match topic.as_str() {
            peril::TOPIC => self.peril.hear(&payload),
            peril::RED_ASK => self.tell_others(true),
            peril::RED_CAME => {
                if let Some(e) = payload.parse().ok().and_then(server::get_entity) {
                    self.came(&e);
                }
            }
            "testbench:tests?" => LOOK_TESTS.iter().for_each(|t| say("testbench:test", t)),
            _ => {}
        }
    }

    // ---------- under a red moon ----------

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        if self.red && matches!(server::spawn_reason(entity.id).as_deref(), Some("natural" | "reinforcement" | "jockey" | "patrol")) {
            self.came(&entity);
        }
        Outcome::Allow
    }

    fn on_damage(&mut self, player: Player, amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        if !self.red || !attacker.is_some_and(|a| server::has_entity_tag(a, TAG)) {
            return DamageOutcome::Allow;
        }
        let by = self.cfg.red.strength * self.peril.of(&player.uuid).min(1.5);
        DamageOutcome::Change(amount * (1.0 + 0.33 * by as f32))
    }

    fn on_entity_drops(&mut self, entity: Entity, killer: Option<i32>, mut drops: Drops) -> DropsOutcome {
        if killer.is_none() || !server::has_entity_tag(entity.id, TAG) {
            return DropsOutcome::Allow;
        }
        drops.experience *= 2;
        for i in &mut drops.items {
            if i.count < 16 && SPOILS.iter().any(|s| i.id.strip_prefix("minecraft:") == Some(s)) && self.chance() < 0.5 {
                i.count += 1;
            }
        }
        DropsOutcome::Change(drops)
    }

    fn on_sleep(&mut self, player: Player, _bed: BlockPos) -> Outcome {
        // (Who has only begun Saga's story is spared.)
        if !self.red || self.cfg.red.sleep || player.location.dimension != Dimension::Overworld || self.peril.of(&player.uuid) < peril::USUAL {
            return Outcome::Allow;
        }
        player.send_action_bar("§cYou can't sleep under a red moon.");
        Outcome::Cancel
    }

    // ---------- commands ----------

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if args.is_empty() {
            server::reply(&self.tonight());
            return Outcome::Allow;
        }
        if sender.player().is_some_and(|p| !p.has_permission("nightfall.admin")) {
            server::reply("§cYou don't have permission to change the night.");
            return Outcome::Allow;
        }
        let kind = match args[..] {
            ["red"] => Kind::Red,
            ["bright"] => Kind::Plain(1.0),
            ["dark"] => Kind::Plain(-1.0),
            ["plain"] => Kind::Plain(0.0),
            ["auto"] => {
                self.ask_for(None);
                server::reply("The night follows the moon again.");
                return Outcome::Allow;
            }
            ["next"] => {
                server::reply(&match night::next_red(&self.cfg, self.seed, self.day) {
                    Some(d) if d == self.day => "The next red moon is tonight.".to_string(),
                    Some(d) => format!("The next red moon is in {} days.", d - self.day),
                    None => "No red moon is coming.".to_string(),
                });
                return Outcome::Allow;
            }
            _ => return Outcome::Cancel,
        };
        self.ask_for(Some(kind));
        server::reply(&format!("Tonight is {} until the next sunrise.", args[0]));
        Outcome::Allow
    }

    fn on_complete(&mut self, _sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        Some(if args.len() > 1 { Vec::new() } else { ["next", "red", "bright", "dark", "plain", "auto"].map(String::from).to_vec() })
    }
}
