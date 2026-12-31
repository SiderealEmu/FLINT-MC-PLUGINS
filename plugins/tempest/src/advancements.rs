//! What the advancements tab says of it.

use crate::feats::Feat;

pub fn feats() -> Vec<Feat> {
    vec![
        Feat::tab("tempest:barometer", "Tempest", "Localized storms and changing winds"),
        Feat::new("vane", "root", "tempest:weather_vane", "Which Way the Wind Blows", "Check a weather vane for the wind"),
        Feat::new("forecast", "vane", "tempest:barometer", "Forecast", "Check a barometer for the forecast"),
        Feat::new("blizzard", "root", "minecraft:leather_boots", "Dressed for It", "Weather a blizzard in leather armor"),
        Feat::new("sandstorm", "root", "minecraft:sand", "Sand in Everything", "Get caught in a sandstorm"),
        Feat::new("hail", "root", "minecraft:iron_helmet", "Glad I Wore That", "Have hail bounce off your helmet"),
        Feat::new("tornado", "root", "minecraft:wind_charge", "Not in Kansas Anymore", "Get swept up by a tornado").challenge(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(crate::feats::problems(&super::feats()), Vec::<String>::new());
    }
}
