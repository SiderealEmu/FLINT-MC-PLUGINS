//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Unique Mobs. Chances are 0.0 (never) to 1.0 (always).
# /uniquemobs reload reads this again; new custom heads need a server restart.

[looks]
# How many zombies, skeletons and their kin get a face of their own, and clothes.
face_chance = 0.8
clothes_chance = 0.6
# The share of dressed mobs in a whole matching outfit (a cook, a builder, a prisoner).
outfit_chance = 0.35
# How likely each piece drops when a player kills the mob, for players to wear.
drop_chance = 0.03
# Custom heads: "a name = the head", where the head is its texture value, its texture link
# or the long code at the end of that link, as head websites give them. The plugin fetches
# each picture once into plugins/uniquemobs/faces/ and uses it from the next start on. For
# that, flint.toml needs:
#     [plugins.network]
#     uniquemobs = ["textures.minecraft.net"]
# You can also put skin pictures (.png) into that folder yourself. Pictures in
# faces/skeletons/ are for skeletons, the others for zombies.
heads = [
#    "old_wizard = http://textures.minecraft.net/texture/0123...",
]
# The share of faces that are custom heads, once there are any.
custom_share = 0.5

[bosses]
# How many of the monsters that could be a mini-boss are one.
chance = 0.015
# How much likelier each 1000 blocks from the world's spawn make it (0.25: a quarter).
chance_per_1000_blocks = 0.25
# The share of tiers: Veteran, Elite, Nightmare.
tiers = [70, 24, 6]
# At most this many in a dimension at once, and never two this close to each other.
max_alive = 6
spacing = 64
# No mini-bosses during the world's first days, or near its spawn point.
grace_days = 1
safe_radius = 48
# Mobs from monster spawners can be mini-bosses too.
from_spawners = false
# Multiplies their health and damage.
strength = 1.0
# Multiplies what they drop.
loot = 1.0
# Whether explosions of the Walking Bomb break blocks.
break_blocks = false
# A boss bar for players within this many blocks (0: none).
bar_range = 28
# Tell everyone when a player beats a mini-boss of this tier or a higher one (4: never).
announce_from_tier = 2
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Looks {
    pub face_chance: f64,
    pub clothes_chance: f64,
    pub outfit_chance: f64,
    pub drop_chance: f64,
    pub heads: Vec<String>,
    pub custom_share: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bosses {
    pub chance: f64,
    pub chance_per_1000_blocks: f64,
    pub tiers: [u32; 3],
    pub max_alive: usize,
    pub spacing: f64,
    pub grace_days: u64,
    pub safe_radius: f64,
    pub from_spawners: bool,
    pub strength: f64,
    pub loot: f64,
    pub break_blocks: bool,
    pub bar_range: f64,
    pub announce_from_tier: u8,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub looks: Looks,
    pub bosses: Bosses,
}

impl Default for Looks {
    fn default() -> Looks {
        Looks { face_chance: 0.8, clothes_chance: 0.6, outfit_chance: 0.35, drop_chance: 0.03, heads: Vec::new(), custom_share: 0.5 }
    }
}

impl Default for Bosses {
    fn default() -> Bosses {
        Bosses {
            chance: 0.015,
            chance_per_1000_blocks: 0.25,
            tiers: [70, 24, 6],
            max_alive: 6,
            spacing: 64.0,
            grace_days: 1,
            safe_radius: 48.0,
            from_spawners: false,
            strength: 1.0,
            loot: 1.0,
            break_blocks: false,
            bar_range: 28.0,
            announce_from_tier: 2,
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        let l = &mut c.looks;
        for p in [&mut l.face_chance, &mut l.clothes_chance, &mut l.outfit_chance, &mut l.drop_chance, &mut l.custom_share, &mut c.bosses.chance] {
            if !(0.0..=1.0).contains(p) {
                return Err(format!("{p} is not a chance from 0.0 to 1.0"));
            }
        }
        let b = &c.bosses;
        if !(0.1..=100.0).contains(&b.strength) {
            return Err("strength must be 0.1 to 100".into());
        }
        if !(0.0..=20.0).contains(&b.loot) {
            return Err("loot must be 0 to 20".into());
        }
        if !(0.0..=128.0).contains(&b.bar_range) {
            return Err("bar_range must be 0 to 128".into());
        }
        if !(b.chance_per_1000_blocks >= 0.0 && b.spacing >= 0.0 && b.safe_radius >= 0.0) {
            return Err("chance_per_1000_blocks, spacing and safe_radius cannot be negative".into());
        }
        if b.tiers.iter().all(|t| *t == 0) || b.tiers.iter().any(|t| *t > 1_000_000) {
            return Err("tiers needs three shares, not all 0".into());
        }
        Ok(c)
    }

    /// Read the file; write it first if there is none.
    pub fn load() -> Result<Config, String> {
        match std::fs::read_to_string(FILE) {
            Ok(text) => Config::parse(&text).map_err(|e| format!("config.toml: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(FILE, DEFAULT).map_err(|e| format!("config.toml cannot be written: {e}"))?;
                Ok(Config::default())
            }
            Err(e) => Err(format!("config.toml cannot be read: {e}")),
        }
    }
}

/// A custom head of the config: its name and the code its picture has on Mojang's server.
pub fn head(entry: &str) -> Result<(String, String), String> {
    let (name, value) = entry.split_once('=').ok_or("it must be \"name = texture\"")?;
    let (name, value) = (name.trim().to_lowercase().replace([' ', '-'], "_"), value.trim());
    if name.is_empty() || name.len() > 32 || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
        return Err(format!("\"{name}\" is not a name: up to 32 letters, digits and _"));
    }
    let code = |s: &str| {
        let c: String = s.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        (32..=64).contains(&c.len()).then_some(c)
    };
    let in_link = |s: &str| s.split_once("/texture/").and_then(|(_, rest)| code(rest));
    // A texture value is JSON with the link in it, in base64.
    let found = in_link(value)
        .or_else(|| code(value).filter(|c| c.len() == value.len()))
        .or_else(|| in_link(&String::from_utf8(base64(value)?).ok()?));
    found.map(|c| (name.clone(), c)).ok_or_else(|| format!("what stands after \"{name} =\" is not a head's texture"))
}

fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut bits, mut n) = (0u32, 0);
    for b in s.trim_end_matches('=').bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_it_writes_says_the_defaults() {
        let c = Config::parse(DEFAULT).unwrap();
        assert_eq!(format!("{c:?}"), format!("{:?}", Config::default()));
        assert_eq!(Config::parse("[bosses]\nchance = 0.5").unwrap().bosses.max_alive, 6);
    }

    #[test]
    fn nonsense_is_refused() {
        for bad in ["[looks]\nface_chance = 3.0", "[bosses]\ntiers = [0, 0, 0]", "[bosses]\nchanse = 0.1", "[bosses]\nstrength = -1.0", "x = ["] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn heads_come_in_three_forms() {
        let code = "ab12".repeat(16);
        let want = Ok(("old_wizard".to_string(), code.clone()));
        assert_eq!(head(&format!("old_wizard = {code}")), want);
        assert_eq!(head(&format!("Old Wizard = http://textures.minecraft.net/texture/{code}")), want);
        // {"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/<code>"}}}
        let value = "eyJ0ZXh0dXJlcyI6eyJTS0lOIjp7InVybCI6Imh0dHA6Ly90ZXh0dXJlcy5taW5lY3JhZnQubmV0L3RleHR1cmUvYWIxMmFiMTJhYjEyYWIxMmFiMTJhYjEyYWIxMmFiMTIifX19";
        assert_eq!(head(&format!("wizard={value}")), Ok(("wizard".to_string(), "ab12".repeat(8))));
        assert!(head("wizard").is_err() && head("wi/zard = abc").is_err() && head("wizard = nothing").is_err());
    }
}
