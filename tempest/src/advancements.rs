//! What the advancements tab says of it.

use crate::feats::Feat;

pub fn feats() -> Vec<Feat> {
    vec![
        Feat::tab("tempest:barometer", "Tempest", "Weather that is somewhere"),
        Feat::new("vane", "root", "tempest:weather_vane", "Which Way the Wind Blows", "Ask a weather vane about the wind"),
        Feat::new("forecast", "vane", "tempest:barometer", "Forecast", "Ask a barometer what is coming"),
        Feat::new("blizzard", "root", "minecraft:leather_boots", "Dressed for It", "Stand in a blizzard with leather on"),
        Feat::new("sandstorm", "root", "minecraft:sand", "Sand in Everything", "Be out in a sandstorm"),
        Feat::new("hail", "root", "minecraft:iron_helmet", "Glad I Wore That", "Have hail bounce off your helmet"),
        Feat::new("tornado", "root", "minecraft:wind_charge", "Not in Kansas Anymore", "Be picked up by a tornado").challenge(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn they_are_sound() {
        assert_eq!(crate::feats::problems(&super::feats()), Vec::<String>::new());
    }
}
