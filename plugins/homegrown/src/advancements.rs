//! What the advancements tab says of it.

use crate::content::DISHES;
use crate::crops::{CROPS, OWN};
use feats::Feat;

pub fn feats() -> Vec<Feat> {
    vec![
        Feat::tab("homegrown:almanac", "Homegrown", "There's more to grow than wheat"),
        Feat::new("seeds", "root", "homegrown:tomato_seeds", "Wild Seeds", "Find seeds for a custom crop in grass or the wild"),
        Feat::new("harvest", "seeds", "homegrown:tomato", "First Harvest", "Harvest a ripe custom crop"),
        Feat::new("every", "harvest", "homegrown:corn", "Greengrocer", "Harvest all 15 custom crops").steps(CROPS[..OWN].iter().map(|c| c.short())).challenge(),
        Feat::new("compost", "harvest", "homegrown:compost", "Give Something Back", "Apply compost to farmland"),
        Feat::new("tired", "harvest", "minecraft:coarse_dirt", "Same Again?", "Deplete soil by planting the same crop repeatedly"),
        Feat::new("greenhouse", "harvest", "homegrown:weather_glass", "People in Glass Houses", "Build a sealed greenhouse"),
        Feat::new("winter", "greenhouse", "homegrown:strawberry", "Strawberries in December", "Harvest an out-of-season crop in a greenhouse").goal(),
        Feat::new("coffee", "greenhouse", "homegrown:coffee", "Don't Talk to Me Yet", "Drink a cup of coffee"),
        Feat::new("sprinkler", "harvest", "homegrown:sprinkler", "Rain on Demand", "Place a sprinkler"),
        Feat::new("dish", "harvest", "homegrown:garden_salad", "Farm to Table", "Eat a homegrown dish"),
        Feat::new("dishes", "dish", "homegrown:pizza", "The Whole Menu", "Eat every homegrown dish").steps(DISHES.iter().map(|d| d.id)).challenge(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(feats::problems(&super::feats()), Vec::<String>::new());
    }
}
