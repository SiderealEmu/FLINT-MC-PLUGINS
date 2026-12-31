//! `config.toml` in the plugin's folder. Written with its comments on the first start; what
//! is missing from it keeps its default.

use serde::Deserialize;

pub const FILE: &str = "/config.toml";

pub const DEFAULT: &str = r#"# Unique Mobs configuration. Chances range from 0.0 (never) to 1.0 (always).
# Run /uniquemobs reload to apply changes; new custom heads require a server restart.

[looks]
# Chance for zombies, skeletons, and variants to spawn with custom faces and clothing.
face_chance = 0.8
clothes_chance = 0.6
# Chance for a dressed mob to wear a matching themed outfit (cook, builder, prisoner, etc.).
outfit_chance = 0.35
# Chance for each worn piece to drop when killed by a player.
drop_chance = 0.03
# Custom heads: "name = texture", where texture is a base64 texture value, full texture URL,
# or texture hash. Images are downloaded once into plugins/uniquemobs/faces/ and take effect
# on the next restart. Requires network access in flint.toml:
#     [plugins.network]
#     uniquemobs = ["textures.minecraft.net"]
# You can also place .png skin files directly in that folder (faces/skeletons/ for skeletons).
heads = [
#    "old_wizard = http://textures.minecraft.net/texture/0123...",
]
# Share of custom faces that use custom heads once any are available.
custom_share = 0.5

[bosses]
# Base chance for an eligible mob to spawn as a mini-boss.
chance = 0.015
# Multiplier added per 1,000 blocks from world spawn (0.25 = +25% per 1,000 blocks).
chance_per_1000_blocks = 0.25
# Relative spawn weights for tiers: Veteran, Elite, Nightmare.
tiers = [70, 24, 6]
# Maximum active mini-bosses per dimension and minimum spacing (in blocks) between them.
max_alive = 6
spacing = 64
# Grace period (in Minecraft days) and safe radius around world spawn with no mini-bosses.
grace_days = 1
safe_radius = 48
# Allow mobs from monster spawners to become mini-bosses.
from_spawners = false
# Multiplier for mini-boss health and damage.
strength = 1.0
# Multiplier for mini-boss loot drops and XP.
loot = 1.0
# Allow explosions from Walking Bombs and custom creepers to break blocks.
break_blocks = false
# Distance in blocks at which players see a mini-boss's boss bar (0 disables bars).
bar_range = 28
# Broadcast a message when a player defeats a mini-boss of this tier or higher (4 disables).
announce_from_tier = 2

[creatures]
# Chance for natural spiders, creepers, and undead to be replaced by custom creature variants.
spiders = 0.6
creepers = 0.4
undead = 0.08
# Chance for regular zombies and skeletons to gain a special combat behavior.
tricks = 0.25
# Chance for a natural spider to spawn as a Dread Weaver boss (uses [bosses] distance/tier/loot rules).
giant_spider = 0.004
# Minimum spacing (in blocks) between Dread Weavers.
giant_spacing = 300
# Chance for eligible custom creatures to spawn hidden in ambush.
ambush = 0.4
# Custom creature IDs to disable, e.g. ["splitfuse", "gravecrawl"].
off = []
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

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Creatures {
    pub spiders: f64,
    pub creepers: f64,
    pub undead: f64,
    pub tricks: f64,
    pub giant_spider: f64,
    pub giant_spacing: f64,
    pub ambush: f64,
    pub off: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub looks: Looks,
    pub bosses: Bosses,
    pub creatures: Creatures,
}

impl Default for Creatures {
    fn default() -> Creatures {
        Creatures { spiders: 0.6, creepers: 0.4, undead: 0.08, tricks: 0.25, giant_spider: 0.004, giant_spacing: 300.0, ambush: 0.4, off: Vec::new() }
    }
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
        let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        let (l, w) = (&c.looks, &c.creatures);
        for p in [l.face_chance, l.clothes_chance, l.outfit_chance, l.drop_chance, l.custom_share, c.bosses.chance, w.spiders, w.creepers, w.undead, w.tricks, w.giant_spider, w.ambush] {
            if !(0.0..=1.0).contains(&p) {
                return Err(format!("{p} is not a chance from 0.0 to 1.0"));
            }
        }
        if let Some(o) = w.off.iter().find(|o| crate::creatures::named(o).is_none()) {
            return Err(format!("off: there is no creature \"{o}\""));
        }
        if w.giant_spacing.is_nan() || w.giant_spacing < 0.0 {
            return Err("giant_spacing cannot be negative".into());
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
        for bad in ["[looks]\nface_chance = 3.0", "[bosses]\ntiers = [0, 0, 0]", "[bosses]\nchanse = 0.1", "[bosses]\nstrength = -1.0", "[creatures]\noff = [\"cow\"]", "[creatures]\ntricks = 2.0", "x = ["] {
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
