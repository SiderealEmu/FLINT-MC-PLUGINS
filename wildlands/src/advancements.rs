//! What seeing the new biomes earns on the advancements screen. The server sees all of it by
//! itself.

use crate::config::Choice;
use crate::made::{BIOMES, Named};
use crate::plugin::title;
use feats::{Feat, at};
use serde_json::json;

/// The kinds of land, as `list::all` has them one after the other: a name, the first biome of
/// each, a picture, and the titles for seeing one of them and all.
const LANDS: [(&str, &str, &str, &str, &str); 10] = [
    ("snowy", "frostbloom_meadow", "minecraft:snowball", "Cold Feet", "Winter Person"),
    ("cool", "steppe", "minecraft:spruce_sapling", "Bring a Coat", "North by North"),
    ("temperate", "lavender_fields", "minecraft:allium", "Lovely Weather", "Four Seasons in a Day"),
    ("warm", "chaparral", "minecraft:acacia_sapling", "Out in the Warm", "Long Dry Summer"),
    ("hot", "red_desert", "minecraft:red_sand", "Sand in Everything", "Sunburnt"),
    ("highland", "geyser_basin", "minecraft:mossy_cobblestone", "Uphill from Here", "Highlander"),
    ("craggy", "frostspire_crags", "minecraft:pointed_dripstone", "Watch the Edge", "Head for Heights"),
    ("wet", "peat_bog", "minecraft:lily_pad", "Squelch", "Wet Socks"),
    ("coastal", "pebble_beach", "minecraft:sea_pickle", "Sea Breeze", "Along the Shore"),
    ("underground", "", "minecraft:glow_berries", "Down the Hole", "Seen Every Cave"),
];

/// The biomes of one of the lands.
fn of(n: usize) -> &'static [Named] {
    let start = |n: usize| match LANDS.get(n) {
        Some(l) if l.1.is_empty() => BIOMES.iter().position(|b| b.cave),
        Some(l) => BIOMES.iter().position(|b| b.id == l.1),
        None => None,
    };
    &BIOMES[start(n).unwrap_or(BIOMES.len())..start(n + 1).unwrap_or(BIOMES.len())]
}

pub fn all(choice: &Choice) -> Vec<Feat> {
    let there = |b: &Named| at(json!({"biomes": format!("wildlands:{}", b.id)}));
    let mut v = vec![Feat::tab("minecraft:grass_block", "Wildlands", "Ninety-four new places to be lost in")];
    for (n, (id, _, icon, one, every)) in LANDS.iter().enumerate() {
        let on: Vec<&Named> = of(n).iter().filter(|b| !choice.off.contains(b.id)).collect();
        if on.is_empty() {
            continue;
        }
        let ids: Vec<String> = on.iter().map(|b| format!("wildlands:{}", b.id)).collect();
        v.push(Feat::new(id, "root", icon, one, &format!("Come into one of the new {id} biomes")).when(at(json!({"biomes": ids}))));
        v.push(Feat::new(&format!("all_{id}"), id, icon, every, &format!("See all {} of the new {id} biomes", on.len())).goal().when_all(on.iter().map(|b| (title(b.id), there(b)))));
    }
    let on: Vec<&Named> = BIOMES.iter().filter(|b| !choice.off.contains(b.id)).collect();
    if !on.is_empty() {
        v.push(Feat::new("everything", "root", "minecraft:filled_map", "Been Everywhere", &format!("See all {} of the new biomes", on.len())).challenge().when_all(on.iter().map(|b| (title(b.id), there(b)))));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_right() {
        let mut c = Choice::default();
        assert_eq!(feats::problems(&all(&c)), [""; 0]);
        assert_eq!(all(&c).len(), 22);
        assert_eq!((0..LANDS.len()).map(|n| of(n).len()).sum::<usize>(), BIOMES.len());
        assert!((0..LANDS.len()).all(|n| of(n).len() >= 5 && of(n).iter().all(|b| b.cave == (n == 9))));
        // Without the caves nobody is asked to see one.
        c.off.extend(of(9).iter().map(|b| b.id.to_string()));
        assert_eq!(all(&c).len(), 20);
        assert!(!all(&c).iter().any(|f| f.steps.iter().any(|s| s.0 == title(of(9)[0].id))));
    }
}
