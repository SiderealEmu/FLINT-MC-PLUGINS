//! What gunpowder earns on the advancements screen.

use crate::arms::GUNS;
use crate::feats::{self, Feat};
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("powderkeg:powder_keg", "Powderkeg", "Keep away from open flames"),
        Feat::new("first", "root", "powderkeg:musket", "Smoke and Thunder", "Fire any firearm"),
        Feat::new("head", "first", "powderkeg:pistol", "Nothing Personal", "Land a headshot"),
        Feat::new("far", "first", "powderkeg:rifle", "Long Shot", "Hit a target from 80 blocks away").goal(),
        Feat::new("grenade", "root", "powderkeg:grenade", "Return to Sender", "Throw a grenade"),
        Feat::new("held", "grenade", "powderkeg:smoke_bomb", "Should Have Let Go", "Hold a lit grenade until it detonates").hidden(),
        Feat::new("cannon", "root", "powderkeg:cannon", "Fire in the Hole", "Fire a cannon"),
        Feat::new("row", "cannon", "powderkeg:round_shot", "Skittles", "Hit three targets with a single cannonball").goal(),
        Feat::new("ship", "cannon", "powderkeg:grape_shot", "Broadside", "Fire a cannon aboard a ship").goal(),
        Feat::new("rack", "cannon", "powderkeg:rocket", "Nine at Once", "Empty a full rocket rack"),
        Feat::new("chain", "root", "powderkeg:powder_trail", "Chain Reaction", "Detonate five powder kegs in a chain").goal(),
        Feat::new("famous", "first", "powderkeg:last_word", "Named Iron", "Fire a legendary firearm"),
        Feat::new("famous_all", "famous", "powderkeg:far_thunder", "The Whole Arsenal", "Fire all six legendary firearms").challenge().steps(GUNS.iter().filter(|g| g.famous()).map(|g| g.name)),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("powderkeg:{id}"));
}

pub fn famous(p: &Player, name: &str) {
    give(p, "famous");
    feats::step(p, "powderkeg:famous_all", name);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        assert_eq!(crate::feats::problems(&super::all()), [""; 0]);
    }
}
