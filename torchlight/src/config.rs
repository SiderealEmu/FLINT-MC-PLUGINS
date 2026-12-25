//! The server owner's settings (`plugins/torchlight/config.toml`).

use serde::Deserialize;
use std::collections::HashMap;

pub const DEFAULT: &str = r#"# Torchlight: what is carried, thrown or on fire lights up what is around it.
#
# Change something here, then: /plugins reload

# What gives light.
hands = true    # what players and mobs hold in either hand or wear on the head
items = true    # what lies on the ground
fire = true     # whoever is burning
mobs = true     # those that glow by themselves, such as blazes and glow squids, and fireballs
ships = true    # lamps on ships, airships and machines that move

# Torches and other open flames give no light under water. Lanterns do.
water = true

# How far away from a player, in blocks, lights are shown to them (16 to 96).
reach = 48
# At most this many for one player at a time (1 to 200). The nearest come first.
most = 32
# Lights follow every so many ticks (1 to 20). More is less work for server and players, and
# less smooth.
every = 2

# How bright single items are, 0 to 15. Blocks give what they give when they stand in the world.
[item_light]
# "minecraft:diamond" = 5

# The same for mobs and other things that move.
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
