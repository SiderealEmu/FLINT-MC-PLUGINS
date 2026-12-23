//! What the shape of the land earns on the advancements screen. The server sees all of it by
//! itself.

use feats::{Feat, at, being};
use serde_json::json;

pub fn all() -> Vec<Feat> {
    let above = |y: i32| being(json!({"minecraft:location": {"dimension": "minecraft:overworld", "position": {"y": {"min": y}}}, "minecraft:flags": {"is_on_ground": true}}));
    let boat = json!({
        "minecraft:location": {"dimension": "minecraft:overworld", "biomes": "#minecraft:is_river", "position": {"y": {"min": 55, "max": 66}}, "can_see_sky": false, "light": {"light": {"max": 7}}},
        "minecraft:vehicle": {"minecraft:entity_type": "#minecraft:boat"},
    });
    vec![
        Feat::tab("minecraft:stone", "Pangaea", "The land goes on, and on, and on"),
        Feat::new("mountain", "root", "minecraft:goat_horn", "Fresh Air", "Stand on a mountain above height 180").when(above(180)),
        Feat::new("peak", "mountain", "minecraft:snow_block", "Top of the World", "Stand on a peak above height 240").when(above(240)).goal(),
        Feat::new("tunnel", "root", "minecraft:oak_boat", "Under the Mountain", "Take a boat down a river that runs through the dark").when(being(boat)).goal(),
        Feat::new("trench", "root", "minecraft:prismarine_shard", "No Bottom in Sight", "Dive in the open ocean below height -20").when(at(json!({"biomes": "#minecraft:is_ocean", "fluid": {"fluids": "#minecraft:water"}, "position": {"y": {"max": -20}}}))).goal(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        assert_eq!(feats::problems(&super::all()), [""; 0]);
    }
}
