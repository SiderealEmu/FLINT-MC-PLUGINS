//! The settings (`plugins/skills/config.toml`).

use crate::data::{ABILITIES, Ability, COUNT, Skill};
use toml::{Table, Value};

/// Written the first time the plugin runs.
pub const DEFAULT: &str = include_str!("../config.toml");

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Levels per level of the 1 to 100 scale: 1 (`short`) or 10 (`long`).
    pub scale: u32,
    pub exponential: bool,
    pub base: f64,
    pub per_level: f64,
    pub factor: f64,
    pub exponent: f64,
    /// The highest level (0: none), for every skill and for the sum of them.
    pub cap: u32,
    pub power_cap: u32,
    pub rate: f64,
    pub pvp_xp: f64,
    pub skill_rate: [f64; COUNT],
    pub skill_on: [bool; COUNT],
    pub diminishing: bool,
    pub diminishing_after: f64,
    pub spawner_xp: f64,
    pub cooldown: [u32; ABILITIES],
    pub ability_on: [bool; ABILITIES],
    pub max_length: u32,
    pub tree_max: usize,
    pub death_loss: f64,
    pub death_steal: f64,
    pub limit_break_pve: bool,
    pub repair_block: String,
    pub salvage_block: String,
    pub lose_enchantments: bool,
    pub xp_bars: bool,
    pub level_sound: bool,
    pub mob_health: bool,
    /// `/skills` opens drawn screens, not a menu of items.
    pub drawn: bool,
    pub announce_every: u32,
    pub party_max: usize,
    pub party_range: f64,
    pub party_share_bonus: f64,
    pub party_teleport_cooldown: u32,
    pub friendly_fire: bool,
    pub worlds_off: Vec<String>,
}

fn table<'a>(t: &'a Table, k: &str) -> Option<&'a Table> {
    t.get(k)?.as_table()
}

/// Reads values and notes what is wrong with them, keeping the default instead.
struct Reader<'a> {
    root: &'a Table,
    problems: Vec<String>,
}

impl Reader<'_> {
    fn get(&mut self, section: &str, key: &str) -> Option<Value> {
        table(self.root, section)?.get(key).cloned()
    }
    fn num(&mut self, section: &str, key: &str, default: f64, min: f64, max: f64) -> f64 {
        let Some(v) = self.get(section, key) else { return default };
        let n = v.as_float().or(v.as_integer().map(|i| i as f64));
        match n {
            Some(n) if n.is_finite() && (min..=max).contains(&n) => n,
            _ => {
                self.problems.push(format!("[{section}] {key} must be a number from {min} to {max}; using {default}"));
                default
            }
        }
    }
    fn flag(&mut self, section: &str, key: &str, default: bool) -> bool {
        match self.get(section, key) {
            None => default,
            Some(Value::Boolean(b)) => b,
            Some(_) => {
                self.problems.push(format!("[{section}] {key} must be true or false; using {default}"));
                default
            }
        }
    }
    fn text(&mut self, section: &str, key: &str, default: &str) -> String {
        match self.get(section, key) {
            None => default.to_string(),
            Some(Value::String(s)) => s,
            Some(_) => {
                self.problems.push(format!("[{section}] {key} must be text; using \"{default}\""));
                default.to_string()
            }
        }
    }
}

fn block_id(s: String) -> String {
    if s.contains(':') { s } else { format!("minecraft:{s}") }
}

impl Config {
    /// The settings in `text`, and what was wrong with it. A file that is not TOML at all
    /// gives the defaults.
    pub fn parse(text: &str) -> (Config, Vec<String>) {
        let (root, mut first) = match text.parse::<Table>() {
            Ok(t) => (t, Vec::new()),
            Err(e) => (Table::new(), vec![format!("config.toml cannot be read, using the defaults: {}", e.message())]),
        };
        let mut r = Reader { root: &root, problems: Vec::new() };
        let long = match r.text("levels", "scale", "short").as_str() {
            "short" => false,
            "long" => true,
            other => {
                r.problems.push(format!("[levels] scale must be \"short\" or \"long\", not \"{other}\"; using \"short\""));
                false
            }
        };
        let exponential = match r.text("levels", "curve", "linear").as_str() {
            "linear" => false,
            "exponential" => true,
            other => {
                r.problems.push(format!("[levels] curve must be \"linear\" or \"exponential\", not \"{other}\"; using \"linear\""));
                false
            }
        };
        const BIG: f64 = 1e9;
        let mut skill_rate = [1.0; COUNT];
        let mut skill_on = [true; COUNT];
        for s in Skill::ALL {
            skill_rate[s.i()] = r.num("rates", &s.key(), 1.0, 0.0, 1000.0);
            skill_on[s.i()] = r.flag("skills", &s.key(), true);
        }
        let mut cooldown = [0; ABILITIES];
        let mut ability_on = [true; ABILITIES];
        for a in Ability::ALL {
            cooldown[a.i()] = r.num("cooldowns", &a.key(), a.cooldown() as f64, 0.0, 86400.0) as u32;
            ability_on[a.i()] = r.flag("abilities", &a.key(), true);
        }
        let worlds_off = match r.get("general", "disabled_dimensions") {
            None => Vec::new(),
            Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str()).map(str::to_string).collect(),
            Some(_) => {
                r.problems.push("[general] disabled_dimensions must be a list of names".into());
                Vec::new()
            }
        };
        let c = Config {
            scale: if long { 10 } else { 1 },
            exponential,
            base: r.num("levels", "base", 1000.0, 1.0, BIG),
            per_level: r.num("levels", "per_level", 20.0, 0.0, BIG),
            factor: r.num("levels", "factor", 0.1, 0.0, BIG),
            exponent: r.num("levels", "exponent", 1.8, 0.0, 10.0),
            cap: r.num("levels", "cap", 0.0, 0.0, 1e6) as u32,
            power_cap: r.num("levels", "power_cap", 0.0, 0.0, 1e8) as u32,
            rate: r.num("experience", "rate", 1.0, 0.0, 1000.0),
            pvp_xp: r.num("experience", "pvp", 1.0, 0.0, 1000.0),
            skill_rate,
            skill_on,
            diminishing: r.flag("experience", "diminishing_returns", false),
            diminishing_after: r.num("experience", "diminishing_after", 20000.0, 1.0, BIG),
            spawner_xp: r.num("experience", "spawner_mobs", 0.0, 0.0, 1000.0),
            cooldown,
            ability_on,
            max_length: r.num("abilities", "max_seconds", 0.0, 0.0, 3600.0) as u32,
            tree_max: r.num("abilities", "tree_feller_max_blocks", 1000.0, 1.0, 5000.0) as usize,
            death_loss: r.num("death", "levels_lost_percent", 0.0, 0.0, 100.0),
            death_steal: r.num("death", "levels_stolen_percent", 0.0, 0.0, 100.0),
            limit_break_pve: r.flag("combat", "limit_break_on_all_mobs", false),
            repair_block: block_id(r.text("blocks", "repair", "minecraft:iron_block")),
            salvage_block: block_id(r.text("blocks", "salvage", "minecraft:gold_block")),
            lose_enchantments: r.flag("repair", "may_lose_enchantments", true),
            xp_bars: r.flag("display", "experience_bars", true),
            level_sound: r.flag("display", "level_up_sound", true),
            mob_health: r.flag("display", "mob_health", true),
            drawn: r.flag("display", "drawn_screens", true),
            announce_every: r.num("display", "announce_every", 100.0, 0.0, 1e6) as u32,
            party_max: r.num("party", "max_members", 8.0, 2.0, 100.0) as usize,
            party_range: r.num("party", "share_range", 75.0, 0.0, 10000.0),
            party_share_bonus: r.num("party", "share_bonus", 1.1, 1.0, 10.0),
            party_teleport_cooldown: r.num("party", "teleport_cooldown", 120.0, 0.0, 86400.0) as u32,
            friendly_fire: r.flag("party", "friendly_fire", false),
            worlds_off,
        };
        first.append(&mut r.problems);
        (c, first)
    }

    /// A level on the 1 to 100 scale the perks use.
    pub fn eff(&self, level: u32) -> f32 {
        level as f32 / self.scale as f32
    }

    /// The level players see for a level of the 1 to 100 scale.
    pub fn shown(&self, level: u16) -> u32 {
        // Rank 1 of a perk everyone starts with stays at level 1.
        if level <= 1 { level as u32 } else { level as u32 * self.scale }
    }

    fn step(&self, l: f64) -> f64 {
        if self.exponential { self.base + self.factor * (l * 1.0).powf(self.exponent) } else { self.base + self.per_level * l }
    }

    /// Experience from `level` to the next one. The numbers in the config are for the
    /// long scale; a level of the short scale takes as much as the ten it stands for.
    pub fn needed(&self, level: u32) -> f64 {
        if self.scale == 10 {
            self.step(level as f64)
        } else {
            (0..10).map(|i| self.step(level as f64 * 10.0 + i as f64)).sum()
        }
    }
}

impl Default for Config {
    fn default() -> Config {
        Config::parse("").0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_says_the_defaults() {
        let (c, problems) = Config::parse(DEFAULT);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(c, Config::default());
        // Every skill and ability is in the file for owners to find.
        let t: Table = DEFAULT.parse().unwrap();
        for s in Skill::ALL {
            assert!(t["rates"].get(s.key()).is_some() && t["skills"].get(s.key()).is_some(), "{}", s.name());
        }
        for a in Ability::ALL {
            assert!(t["cooldowns"].get(a.key()).is_some() && t["abilities"].get(a.key()).is_some(), "{}", a.name());
        }
    }

    #[test]
    fn mistakes_keep_the_default_and_are_told() {
        let (c, p) = Config::parse("[levels]\nscale = \"huge\"\nbase = -4\n[rates]\nmining = \"fast\"\n[skills]\naxes = false");
        assert_eq!(p.len(), 3, "{p:?}");
        assert_eq!((c.scale, c.base, c.skill_rate[Skill::Mining.i()]), (1, 1000.0, 1.0));
        assert!(!c.skill_on[Skill::Axes.i()]);
        let (c, p) = Config::parse("not toml at all");
        assert_eq!((c, p.len()), (Config::default(), 1));
    }

    #[test]
    fn both_scales_take_as_long() {
        let short = Config::default();
        let (long, _) = Config::parse("[levels]\nscale = \"long\"");
        let a: f64 = (0..100).map(|l| short.needed(l)).sum();
        let b: f64 = (0..1000).map(|l| long.needed(l)).sum();
        assert!((a - b).abs() < 1.0);
        assert_eq!((long.needed(0), long.needed(1)), (1000.0, 1020.0));
        assert_eq!((long.eff(500), long.shown(50), long.shown(1)), (50.0, 500, 1));
    }
}
