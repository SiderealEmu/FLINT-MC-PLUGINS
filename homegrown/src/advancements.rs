//! What the advancements tab says of it.

use crate::content::DISHES;
use crate::crops::{CROPS, OWN};
use feats::Feat;

pub fn feats() -> Vec<Feat> {
    vec![
        Feat::tab("homegrown:almanac", "Homegrown", "There is more to grow than wheat"),
        Feat::new("seeds", "root", "homegrown:tomato_seeds", "What Will You Be?", "Find seeds of a new crop, in grass or growing wild"),
        Feat::new("harvest", "seeds", "homegrown:tomato", "First Pick", "Harvest a new crop when it is ripe"),
        Feat::new("every", "harvest", "homegrown:corn", "Greengrocer", "Harvest all fifteen new crops").steps(CROPS[..OWN].iter().map(|c| c.short())).challenge(),
        Feat::new("compost", "harvest", "homegrown:compost", "Give Something Back", "Work compost into the soil"),
        Feat::new("tired", "harvest", "minecraft:coarse_dirt", "Same Again?", "Tire the soil with the same crop over and over"),
        Feat::new("greenhouse", "harvest", "homegrown:weather_glass", "People in Glass Houses", "Build a greenhouse that keeps the weather out"),
        Feat::new("winter", "greenhouse", "homegrown:strawberry", "Strawberries in December", "Harvest something out of its season in a greenhouse").goal(),
        Feat::new("coffee", "greenhouse", "homegrown:coffee", "Don't Talk to Me Yet", "Drink a cup of coffee"),
        Feat::new("sprinkler", "harvest", "homegrown:sprinkler", "Rain on Demand", "Put up a sprinkler"),
        Feat::new("dish", "harvest", "homegrown:garden_salad", "Farm to Table", "Eat a dish made of what you grew"),
        Feat::new("dishes", "dish", "homegrown:pizza", "The Whole Menu", "Eat every dish there is").steps(DISHES.iter().map(|d| d.id)).challenge(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(feats::problems(&super::feats()), Vec::<String>::new());
    }
}
