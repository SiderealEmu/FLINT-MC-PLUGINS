//! Every place there is. Written by tools/fathoms/gen.py.

use crate::places::{Place, Size::*};

#[rustfmt::skip]
pub static PLACES: &[Place] = &[
    Place { id: "amphora_field", name: "Amphora Field", about: "A ship went down here with its whole cargo. The jars held.", size: Small, weight: 10, boss: None, icon: "minecraft:decorated_pot" },
    Place { id: "lost_anchor", name: "Lost Anchor", about: "Whatever was at the other end of the chain is not there any more.", size: Small, weight: 8, boss: None, icon: "minecraft:iron_chain" },
    Place { id: "sunken_shrine", name: "Sunken Shrine", about: "Someone still comes to polish the pearl.", size: Small, weight: 8, boss: None, icon: "minecraft:pink_terracotta" },
    Place { id: "drifters_raft", name: "Drifter's Raft", about: "A bed, a sail and a tally of days that stops in the middle.", size: Small, weight: 6, boss: None, icon: "minecraft:oak_boat" },
    Place { id: "bathysphere", name: "Bathysphere", about: "The line went slack at a depth nobody wrote down.", size: Small, weight: 7, boss: None, icon: "minecraft:heavy_core" },
    Place { id: "whale_fall", name: "Whale Fall", about: "One animal fell. A whole town moved in.", size: Medium, weight: 12, boss: None, icon: "minecraft:bone_block" },
    Place { id: "lost_submarine", name: "Lost Submarine", about: "Number seven of six. No harbour admits to having built it.", size: Medium, weight: 12, boss: None, icon: "minecraft:iron_block" },
    Place { id: "drowned_village", name: "Drowned Village", about: "The sea rose one night. The lamps have not noticed.", size: Medium, weight: 11, boss: None, icon: "minecraft:sea_lantern" },
    Place { id: "sea_market", name: "Sea Market", about: "It ties up wherever the fishing is good. Pearls are as good as money here.", size: Medium, weight: 2, boss: None, icon: "minecraft:barrel" },
    Place { id: "deep_station", name: "Deep Station", about: "They were paid by the ton. The last shift never clocked out.", size: Large, weight: 12, boss: None, icon: "minecraft:sea_lantern" },
    Place { id: "krakens_maw", name: "The Kraken's Maw", about: "Ships do not sink here. They are swallowed.", size: Large, weight: 8, boss: Some("kraken"), icon: "minecraft:crying_obsidian" },
    Place { id: "sunken_city", name: "The Sunken City", about: "It did not sink. It was invited.", size: Large, weight: 11, boss: Some("empress"), icon: "minecraft:prismarine_bricks" },
];
