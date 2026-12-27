//! What the crewed ships earn on the advancements screen.

use crate::ships::CLASSES;
use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    let feat = Feat::new;
    vec![
        Feat::tab("broadside:ensign", "Broadside", "Other people have ships too"),
        feat("sails", "root", "minecraft:spyglass", "Sail Ho", "Come near a ship with a crew of her own"),
        feat("captain", "sails", "minecraft:writable_book", "Permission to Come Aboard", "Speak to the captain of a ship"),
        feat("bones", "sails", "minecraft:bone", "No Stomach for It", "Beat a sailor of the Pale Fleet"),
        feat("ensign", "bones", "broadside:ensign", "Lower Your Colours", "Take the ensign of a captain of the Pale Fleet"),
        feat("reward", "ensign", "minecraft:emerald", "Services Rendered", "Hand an ensign over to a captain"),
        feat("aid", "captain", "minecraft:shield", "In the Nick of Time", "Help a ship against the Pale Fleet and see her win").goal(),
        feat("escort", "captain", "minecraft:lead", "Safety in Numbers", "Have a navy ship sail with you"),
        feat("sunk", "bones", "minecraft:heart_of_the_sea", "Down She Goes", "Sink a ship of the Pale Fleet").goal(),
        feat("prize", "bones", "tidewright:helm", "Finders, Keepers", "Beat a whole crew and take the wheel of their ship").goal(),
        feat("lady", "sunk", "powderkeg:cannon", "Farewell, Pale Lady", "Beat the Pale Admiral").challenge(),
        feat("pirate", "captain", "minecraft:iron_sword", "Wrong Side of the Law", "Have the crew of a good ship turn on you").hidden(),
        feat("all", "sails", "minecraft:filled_map", "Ship Spotter", "Come near every kind of ship there is").goal().steps(CLASSES.iter().map(|c| c.id)),
    ]
}

pub fn give(p: &Player, id: &str) {
    feats::give(p, &format!("broadside:{id}"));
}

/// They came near a ship of this class.
pub fn spotted(p: &Player, class: &str) {
    give(p, "sails");
    feats::step(p, "broadside:all", class);
}

/// Tells Saga that a player did something worth a quest.
pub fn did(uuid: &str, what: &str) {
    server::publish("saga:did", &format!("{uuid} broadside:{what} 1"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_right() {
        assert_eq!(feats::problems(&super::all()), [""; 0]);
    }
}
