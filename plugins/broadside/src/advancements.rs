//! What the crewed ships earn on the advancements screen.

use crate::ships::CLASSES;
use feats::Feat;
use flint_plugin::prelude::*;

pub fn all() -> Vec<Feat> {
    let feat = Feat::new;
    vec![
        Feat::tab("broadside:ensign", "Broadside", "Naval encounters and sea battles"),
        feat("sails", "root", "minecraft:spyglass", "Sail Ho", "Approach a crewed ship at sea"),
        feat("captain", "sails", "minecraft:writable_book", "Permission to Come Aboard", "Speak with a friendly ship's captain"),
        feat("bones", "sails", "minecraft:bone", "Dead Men Tell No Tales", "Defeat a sailor of the Pale Fleet"),
        feat("ensign", "bones", "broadside:ensign", "Strike the Colors", "Claim an ensign from a Pale Fleet captain"),
        feat("reward", "ensign", "minecraft:emerald", "Services Rendered", "Turn in a Pale Ensign to a captain"),
        feat("aid", "captain", "minecraft:shield", "In the Nick of Time", "Help a friendly vessel defeat the Pale Fleet").goal(),
        feat("escort", "captain", "minecraft:lead", "Safety in Numbers", "Hire a navy vessel as an escort"),
        feat("sunk", "bones", "minecraft:heart_of_the_sea", "Down She Goes", "Sink a ship of the Pale Fleet").goal(),
        feat("prize", "bones", "tidewright:helm", "Prize Vessel", "Clear a ship's crew and claim the helm").goal(),
        feat("lady", "sunk", "powderkeg:cannon", "Farewell, Pale Lady", "Defeat the Pale Admiral").challenge(),
        feat("pirate", "captain", "minecraft:iron_sword", "Wrong Side of the Law", "Provoke a friendly crew into opening fire").hidden(),
        feat("all", "sails", "minecraft:filled_map", "Ship Spotter", "Encounter every class of vessel").goal().steps(CLASSES.iter().map(|c| c.id)),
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
