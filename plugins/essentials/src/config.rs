//! `config.toml`, with a default for everything it leaves out.

use crate::text::parse_duration;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

pub const DEFAULT: &str = include_str!("../data/config.toml");

fn secs<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum S {
        Text(String),
        Number(i64),
    }
    match S::deserialize(d)? {
        S::Number(n) if n >= 0 => Ok(n),
        S::Number(n) => Err(serde::de::Error::custom(format!("invalid duration: {n}"))),
        S::Text(s) => parse_duration(&s).ok_or_else(|| serde::de::Error::custom(format!("invalid duration \"{s}\" (use e.g. 30s, 10m, 1d)"))),
    }
}

/// A kit's cooldown: -1 for "once".
fn cooldown<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    let s = String::deserialize(d)?;
    if s == "once" { Ok(-1) } else { parse_duration(&s).ok_or_else(|| serde::de::Error::custom(format!("invalid cooldown \"{s}\" (use a duration or \"once\")"))) }
}

fn durations<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, i64>, D::Error> {
    #[derive(Deserialize)]
    struct S(#[serde(deserialize_with = "secs")] i64);
    Ok(BTreeMap::<String, S>::deserialize(d)?.into_iter().map(|(k, v)| (k, v.0)).collect())
}

macro_rules! section {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty = $d:expr,)* }) => {
        #[derive(Clone, Debug, Deserialize)]
        #[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
        $(#[$m])*
        pub struct $name { $($(#[$fm])* pub $f: $t,)* }
        impl Default for $name {
            fn default() -> Self { $name { $($f: $d,)* } }
        }
    };
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| s.to_string()).collect()
}

section!(Config {
    general: General = General::default(),
    teleport: Teleport = Teleport::default(),
    homes: Homes = Homes::default(),
    spawn: Spawn = Spawn::default(),
    random_teleport: Rtp = Rtp::default(),
    newcomers: Newcomers = Newcomers::default(),
    messages: Messages = Messages::default(),
    chat: Chat = Chat::default(),
    afk: Afk = Afk::default(),
    economy: Economy = Economy::default(),
    commands: Commands = Commands::default(),
    worth: BTreeMap<String, f64> = BTreeMap::new(),
    kits: BTreeMap<String, KitSpec> = BTreeMap::new(),
    moderation: Moderation = Moderation::default(),
    protect: Protect = Protect::default(),
    signs: Signs = Signs::default(),
    discord: Discord = Discord::default(),
});

section!(General {
    nick_prefix: String = "~".into(),
    nick_max_length: usize = 16,
    near_radius: f64 = 200.0,
    disabled_commands: Vec<String> = Vec::new(),
});

section!(Teleport {
    #[serde(deserialize_with = "secs")]
    delay: i64 = 0,
    #[serde(deserialize_with = "secs")]
    cooldown: i64 = 0,
    #[serde(deserialize_with = "secs")]
    request_timeout: i64 = 120,
    back_on_death: bool = true,
    safe: bool = true,
    between_dimensions: bool = true,
});

section!(Homes {
    limits: BTreeMap<String, u32> = BTreeMap::from([("default".to_string(), 3)]),
});

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Respawn {
    Bed,
    Spawn,
    Vanilla,
}

section!(Spawn {
    respawn: Respawn = Respawn::Bed,
    on_join: bool = false,
});

section!(Rtp {
    min_range: i32 = 500,
    max_range: i32 = 5000,
    #[serde(deserialize_with = "secs")]
    cooldown: i64 = 60,
});

section!(Newcomers {
    announce: String = String::new(),
    kit: String = String::new(),
});

section!(Messages {
    motd: Vec<String> = Vec::new(),
    rules: Vec<String> = Vec::new(),
    info: Vec<String> = Vec::new(),
    join: String = "{MESSAGE}".into(),
    quit: String = "{MESSAGE}".into(),
    death: String = "{MESSAGE}".into(),
    announcements: Vec<String> = Vec::new(),
    #[serde(deserialize_with = "secs")]
    announcement_interval: i64 = 600,
    commands: BTreeMap<String, Vec<String>> = BTreeMap::new(),
});

section!(Chat {
    enabled: bool = true,
    format: String = "{PREFIX}&f<{DISPLAYNAME}&f> {MESSAGE}".into(),
    player_list: String = "{STATE}{PREFIX}&f{DISPLAYNAME}".into(),
    radius: f64 = 0.0,
    ranks: Vec<Rank> = Vec::new(),
});

section!(Rank {
    name: String = String::new(),
    prefix: String = String::new(),
    level: u8 = 4,
});

section!(Afk {
    #[serde(deserialize_with = "secs")]
    after: i64 = 300,
    #[serde(deserialize_with = "secs")]
    kick_after: i64 = 0,
    announce: bool = true,
    protect: bool = false,
});

section!(Economy {
    symbol: String = "$".into(),
    starting_balance: f64 = 0.0,
    min_pay: f64 = 0.01,
    max_balance: f64 = 1e10,
    min_balance: f64 = 0.0,
});

section!(Commands {
    cost: BTreeMap<String, f64> = BTreeMap::new(),
    #[serde(deserialize_with = "durations")]
    cooldown: BTreeMap<String, i64> = BTreeMap::new(),
});

section!(KitSpec {
    description: String = String::new(),
    #[serde(deserialize_with = "cooldown")]
    cooldown: i64 = 0,
    cost: f64 = 0.0,
    level: u8 = 2,
    items: Vec<String> = Vec::new(),
    commands: Vec<String> = Vec::new(),
});

section!(Moderation {
    muted_commands: Vec<String> = words(&["msg", "tell", "w", "r", "reply", "me", "mail", "teammsg", "tm", "helpop"]),
    jail_commands: Vec<String> = words(&["msg", "tell", "w", "r", "reply", "rules", "info", "motd", "helpop", "list", "mail"]),
    jail_radius: f64 = 8.0,
    notify: bool = true,
});

section!(Protect {
    creeper_block_damage: bool = false,
    tnt_block_damage: bool = false,
    fireball_block_damage: bool = false,
    fire_spread: bool = false,
    lava_flow: bool = false,
    water_flow: bool = false,
    enderman_grief: bool = false,
    crop_trample: bool = false,
    no_damage: Vec<String> = Vec::new(),
    no_spawn: Vec<String> = Vec::new(),
    no_place: Vec<String> = Vec::new(),
    no_break: Vec<String> = Vec::new(),
    no_use: Vec<String> = Vec::new(),
    build_permission: bool = false,
});

section!(Signs {
    enabled: bool = true,
});

section!(Discord {
    webhook: String = String::new(),
    chat: bool = true,
    joins: bool = true,
    deaths: bool = true,
    moderation: bool = false,
});

/// A config amount in cents.
pub fn cents(v: f64) -> i64 {
    (v * 100.0).round() as i64
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| format!("config.toml: {e}"))?;
        let bad = |n: &str| n.is_empty() || !n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        let names = c.kits.keys().chain(c.homes.limits.keys()).chain(c.chat.ranks.iter().map(|r| &r.name)).chain(c.messages.commands.keys());
        for n in names {
            if bad(n) {
                return Err(format!("config.toml: \"{n}\" can only contain lowercase letters, digits, '-' and '_'"));
            }
        }
        let t = &c.random_teleport;
        if t.min_range < 0 || t.max_range <= t.min_range || t.max_range > 29_000_000 {
            return Err("config.toml: random-teleport requires 0 <= min-range < max-range".into());
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file() {
        let c = Config::parse(DEFAULT).unwrap();
        assert_eq!(c.kits["tools"].cooldown, 600);
        assert_eq!(c.homes.limits["vip"], 10);
        assert_eq!(c.chat.ranks[0].name, "admin");
        for (name, k) in &c.kits {
            for i in &k.items {
                crate::items::parse_line(i).unwrap_or_else(|e| panic!("kit {name}: {i}: {e}"));
            }
        }
        for id in c.worth.keys() {
            assert!(crate::items::info(id).is_some(), "{id}");
        }
    }

    #[test]
    fn mistakes_are_named() {
        assert!(Config::parse("").is_ok());
        assert!(Config::parse("[teleport]\ndelay = \"3 parsecs\"").unwrap_err().contains("parsecs"));
        assert!(Config::parse("[telport]\ndelay = 3").unwrap_err().contains("telport"));
        assert!(Config::parse("[kits.x]\ncooldown = \"once\"").unwrap().kits["x"].cooldown == -1);
        assert!(Config::parse("[kits.\"Bad Name\"]").is_err());
        assert_eq!(Config::parse("[commands.cooldown]\nheal = \"1m\"").unwrap().commands.cooldown["heal"], 60);
    }
}
