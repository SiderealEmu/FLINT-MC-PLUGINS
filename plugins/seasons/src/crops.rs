//! Crops under the open sky rest in winter and are slow in autumn. This is only for servers without
//! a farming plugin: one that says it is there looks after all growing itself.

use crate::calendar::Season;

/// What rests.
pub const CROPS: &[&str] = &[
    "#minecraft:crops",
    "minecraft:wheat",
    "minecraft:carrots",
    "minecraft:potatoes",
    "minecraft:beetroots",
    "minecraft:torchflower_crop",
    "minecraft:pitcher_crop",
    "minecraft:melon_stem",
    "minecraft:pumpkin_stem",
    "minecraft:sweet_berry_bush",
];

/// Of a hundred times that a crop would grow, how many it does not.
pub fn rests(season: Season) -> u8 {
    match season {
        Season::Winter => 100,
        Season::Autumn => 35,
        _ => 0,
    }
}

/// Whether it grows this time. `chance` is any number.
pub fn grows(season: Season, chance: u64) -> bool {
    chance % 100 >= rests(season) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winter_stops_them_and_autumn_slows_them() {
        let grown = |s| (0..100).filter(|c| grows(s, *c)).count();
        assert_eq!((grown(Season::Spring), grown(Season::Summer), grown(Season::Autumn), grown(Season::Winter)), (100, 100, 65, 0));
    }
}
