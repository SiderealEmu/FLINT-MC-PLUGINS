//! Every kind of village. Written by tools/townsfolk/gen.py.

use crate::towns::{Level, Size::*, Style};

#[rustfmt::skip]
pub static STYLES: &[Style] = &[
    Style { id: "oakstead", code: "oak", name: "Oakstead", about: "Timber-framed houses surrounded by open wheat fields", icon: "minecraft:wheat", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "timberfall", code: "tim", name: "Timberfall", about: "Log cabins built in a forest clearing", icon: "minecraft:iron_axe", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "amberfield", code: "amb", name: "Amberfield", about: "Harvest barns under red and golden poplars", icon: "minecraft:pumpkin", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "petalbrook", code: "pet", name: "Petalbrook", about: "Curved roofs, paper screens, and cherry blossom streams", icon: "minecraft:cherry_sapling", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "longhall", code: "lon", name: "Longhall", about: "Steep timber halls built for northern winters", icon: "minecraft:spruce_log", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "frosthold", code: "fro", name: "Frosthold", about: "Snow-buried houses with steep blue roofs and warm hearths", icon: "minecraft:snowball", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "sunmarket", code: "sun", name: "Sunmarket", about: "White domes, shaded alleys, and bustling desert stalls", icon: "minecraft:cactus", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "redgrass", code: "red", name: "Redgrass", about: "Round earthen huts thatched with dry grass", icon: "minecraft:acacia_sapling", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "claimstake", code: "cla", name: "Claimstake", about: "A dusty prospecting town built around the mines", icon: "minecraft:gold_nugget", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "canopy", code: "can", name: "Canopy", about: "Stilted bamboo walkways suspended high in the jungle", icon: "minecraft:bamboo", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "mirefoot", code: "mir", name: "Mirefoot", about: "Raised boardwalks and timber homes over the marsh", icon: "minecraft:lily_pad", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "duskmere", code: "dus", name: "Duskmere", about: "Steep gables and candlelit lanes beneath the dark canopy", icon: "minecraft:dark_oak_sapling", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "palewatch", code: "pal", name: "Palewatch", about: "Quiet watchtowers and lantern-lit lanes in the pale forest", icon: "minecraft:pale_oak_sapling", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town] },
    Style { id: "capholm", code: "cap", name: "Capholm", about: "Homes carved directly into giant red and brown mushrooms", icon: "minecraft:red_mushroom", level: Level::Land, outpost: false, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "saltquay", code: "sal", name: "Saltquay", about: "Whitewashed harbor cottages and drying fishing nets", icon: "minecraft:cod", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town] },
    Style { id: "driftmoor", code: "dri", name: "Driftmoor", about: "A floating settlement of lashed rafts and boat docks", icon: "minecraft:oak_boat", level: Level::Sea, outpost: false, sizes: &[Hamlet, Village, Town] },
    Style { id: "highcairn", code: "hig", name: "Highcairn", about: "Wind-carved stone dwellings perched on mountain ridges", icon: "minecraft:goat_horn", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town] },
    Style { id: "deepdelve", code: "dee", name: "Deepdelve", about: "Stone-cut streets lit by lanterns deep underground", icon: "minecraft:deepslate_bricks", level: Level::Below, outpost: false, sizes: &[Village, Town] },
];
