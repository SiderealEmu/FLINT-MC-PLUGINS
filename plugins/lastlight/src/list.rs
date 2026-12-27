//! Every place there is. Written by tools/lastlight/gen.py.

use crate::places::{Group::*, Place, Size::*};

#[rustfmt::skip]
pub static PLACES: &[Place] = &[
    Place { id: "wayfarers_rest", name: "Wayfarer's Rest", about: "A fire that still burns, a bed, and a stone that remembers the way home.", group: Wayside, size: Medium, weight: 22, boss: None, icon: "minecraft:lodestone" },
    Place { id: "star_shrine", name: "Star Shrine", about: "They left a piece of the sky on a stone, and gifts beside it.", group: Wayside, size: Small, weight: 12, boss: None, icon: "minecraft:end_rod" },
    Place { id: "waylight", name: "The Waylight", about: "Lit so that somebody would find the way back. Nobody put it out.", group: Land, size: Medium, weight: 9, boss: None, icon: "minecraft:soul_lantern" },
    Place { id: "silent_stones", name: "The Silent Stones", about: "Every stone has a plate for a name. Every plate is empty.", group: Wayside, size: Small, weight: 10, boss: None, icon: "minecraft:pale_oak_sign" },
    Place { id: "voidfarer", name: "The Voidfarer", about: "She sailed where there is no sea. One day there was a shore.", group: Land, size: Medium, weight: 9, boss: None, icon: "minecraft:purple_banner" },
    Place { id: "dragon_graveyard", name: "The First Dragon", about: "Before the one everybody knows there was another. Something still herds what is left of her.", group: Land, size: Large, weight: 13, boss: None, icon: "minecraft:bone_block" },
    Place { id: "observatory", name: "The Blind Observatory", about: "Its glass still follows a star that went out. So does the one who watches.", group: Land, size: Medium, weight: 9, boss: None, icon: "minecraft:spyglass" },
    Place { id: "glass_garden", name: "The Glass Garden", about: "The gardener is gone. The garden did not notice.", group: Land, size: Medium, weight: 8, boss: None, icon: "minecraft:magenta_stained_glass" },
    Place { id: "rime_vault", name: "The Rime Vault", about: "What they could not carry they froze.", group: Land, size: Medium, weight: 26, boss: None, icon: "minecraft:blue_ice" },
    Place { id: "gloam_lodge", name: "Gloam Lodge", about: "Somebody lived among the dark trees, and liked it.", group: Wayside, size: Medium, weight: 22, boss: None, icon: "minecraft:pale_oak_door" },
    Place { id: "unwritten_archive", name: "The Unwritten Archive", about: "Every name there ever was had a place here. The shelves are still standing.", group: Land, size: Large, weight: 12, boss: Some("nameless"), icon: "minecraft:chiseled_bookshelf" },
    Place { id: "shattered_court", name: "The Shattered Court", about: "A queen of glass sits very still here. It would be polite to do the same.", group: Land, size: Large, weight: 12, boss: Some("shardqueen"), icon: "minecraft:amethyst_cluster" },
    Place { id: "starfall_crown", name: "The Starfall Crown", about: "Here the stars were brought down, one after another. Something ate them.", group: Land, size: Colossal, weight: 10, boss: Some("vesper"), icon: "minecraft:nether_star" },
    Place { id: "cloud_cloister", name: "The Cloud Cloister", about: "Quiet, and not the bad kind.", group: Sky, size: Medium, weight: 10, boss: None, icon: "minecraft:quartz_pillar" },
    Place { id: "lost_vault", name: "The Lost Vault", about: "It was hidden so well that even they forgot it.", group: Under, size: Medium, weight: 10, boss: None, icon: "minecraft:crying_obsidian" },
];
