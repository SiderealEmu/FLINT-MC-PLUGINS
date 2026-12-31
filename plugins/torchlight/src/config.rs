//! The server owner's settings (`plugins/torchlight/config.toml`).

use serde::Deserialize;
use std::collections::HashMap;

pub const DEFAULT: &str = r#"# Torchlight: dynamic lighting for held torches, dropped items, burning entities, and ships.
#
# Edit settings below, then run: /plugins reload

# Light sources to enable.
hands = true    # items held in either hand or worn on the head by players and mobs
items = true    # glowing items dropped on the ground
fire = true     # burning players and mobs
mobs = true     # naturally glowing mobs (blazes, glow squids, fireballs, etc.)
ships = true    # lamps on moving ships, airships, and contraptions

# Extinguish torches and open flames underwater (lanterns still glow).
water = true

# Maximum distance (in blocks, 16 to 96) at which dynamic lights are shown to a player.
reach = 48
# Maximum simultaneous dynamic lights per player (1 to 200, nearest first).
most = 32
# Update interval in ticks (1 to 20). Higher values reduce server load but look less smooth.
every = 2

# Custom light levels for items (0 to 15). Light-emitting blocks use their placed light level.
[item_light]
# "minecraft:diamond" = 5

# Custom light levels for mobs and entities (0 to 15).
[mob_light]
# "minecraft:allay" = 5
"#;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub hands: bool,
    pub items: bool,
    pub fire: bool,
    pub mobs: bool,
    pub ships: bool,
    pub water: bool,
    pub reach: f64,
    pub most: usize,
    pub every: u32,
    pub item_light: HashMap<String, u8>,
    pub mob_light: HashMap<String, u8>,
}

impl Default for Config {
    fn default() -> Config {
        Config { hands: true, items: true, fire: true, mobs: true, ships: true, water: true, reach: 48.0, most: 32, every: 2, item_light: HashMap::new(), mob_light: HashMap::new() }
    }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    if !(16.0..=96.0).contains(&c.reach) {
        return Err(format!("reach: {} is not between 16 and 96", c.reach));
    }
    if !(1..=200).contains(&c.most) {
        return Err(format!("most: {} is not between 1 and 200", c.most));
    }
    if !(1..=20).contains(&c.every) {
        return Err(format!("every: {} is not between 1 and 20", c.every));
    }
    if let Some((id, level)) = c.item_light.iter().chain(&c.mob_light).find(|(_, l)| **l > 15) {
        return Err(format!("{id}: {level} is more than 15"));
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_says_the_defaults() {
        assert_eq!(parse(DEFAULT).unwrap(), Config::default());
        assert!(parse("most = 0").is_err() && parse("mast = 2").is_err() && parse("reach = 500").is_err() && parse("every = 0").is_err());
        assert!(parse("[item_light]\n\"minecraft:stick\" = 16").is_err());
        assert_eq!(parse("[mob_light]\n\"minecraft:pig\" = 3").unwrap().mob_light["minecraft:pig"], 3);
    }
}
