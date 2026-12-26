//! What gunpowder earns on the advancements screen.

use crate::arms::GUNS;
use crate::feats::{self, Feat};
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    vec![
        Feat::tab("powderkeg:powder_keg", "Powderkeg", "Keep away from open flames"),
        Feat::new("first", "root", "powderkeg:musket", "Smoke and Thunder", "Fire a gun of any kind"),
        Feat::new("head", "first", "powderkeg:pistol", "Nothing Personal", "Hit somebody in the head"),
        Feat::new("far", "first", "powderkeg:rifle", "From Over There", "Hit somebody who is 80 blocks away").goal(),
        Feat::new("grenade", "root", "powderkeg:grenade", "Return to Sender", "Throw a grenade"),
        Feat::new("held", "grenade", "powderkeg:smoke_bomb", "Should Have Let Go", "Hold a burning grenade for too long").hidden(),
        Feat::new("cannon", "root", "powderkeg:cannon", "Fire in the Hole", "Fire a cannon"),
        Feat::new("row", "cannon", "powderkeg:round_shot", "Skittles", "Hit three with one cannonball").goal(),
        Feat::new("ship", "cannon", "powderkeg:grape_shot", "Broadside", "Fire a gun aboard a ship").goal(),
        Feat::new("rack", "cannon", "powderkeg:rocket", "Nine at Once", "Empty a full rocket rack"),
        Feat::new("chain", "root", "powderkeg:powder_trail", "One Thing Led to Another", "Set off five powder kegs in a row").goal(),
        Feat::new("famous", "first", "powderkeg:last_word", "A Gun with a Name", "Fire one of the famous guns"),
        Feat::new("famous_all", "famous", "powderkeg:far_thunder", "The Whole Gun Cabinet", "Fire all six famous guns").challenge().steps(GUNS.iter().filter(|g| g.famous()).map(|g| g.name)),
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
