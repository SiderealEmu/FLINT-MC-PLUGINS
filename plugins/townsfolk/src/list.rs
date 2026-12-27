//! Every kind of village. Written by tools/townsfolk/gen.py.

use crate::towns::{Level, Size::*, Style};

#[rustfmt::skip]
pub static STYLES: &[Style] = &[
    Style { id: "oakstead", code: "oak", name: "Oakstead", about: "Timber frames, plaster and wheat as far as you can see", icon: "minecraft:wheat", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "timberfall", code: "tim", name: "Timberfall", about: "Log houses in a clearing, and always somebody sawing", icon: "minecraft:iron_axe", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "amberfield", code: "amb", name: "Amberfield", about: "Harvest barns under red and golden poplars", icon: "minecraft:pumpkin", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "petalbrook", code: "pet", name: "Petalbrook", about: "Curved roofs, paper walls and petals on the water", icon: "minecraft:cherry_sapling", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "longhall", code: "lon", name: "Longhall", about: "Steep roofs down to the ground, and mead for everybody", icon: "minecraft:spruce_log", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "frosthold", code: "fro", name: "Frosthold", about: "Blue roofs in the snow, and a fire in every house", icon: "minecraft:snowball", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "sunmarket", code: "sun", name: "Sunmarket", about: "White domes, shaded lanes, and everything has a price", icon: "minecraft:cactus", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "redgrass", code: "red", name: "Redgrass", about: "Round huts of red earth under roofs of straw", icon: "minecraft:acacia_sapling", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "claimstake", code: "cla", name: "Claimstake", about: "A gold rush that never ended", icon: "minecraft:gold_nugget", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "canopy", code: "can", name: "Canopy", about: "Bamboo houses on stilts, with ropes, birds and rain", icon: "minecraft:bamboo", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "mirefoot", code: "mir", name: "Mirefoot", about: "Boardwalks, frogs, and houses that never touch the water", icon: "minecraft:lily_pad", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "duskmere", code: "dus", name: "Duskmere", about: "Gables and candles where the sun does not reach", icon: "minecraft:dark_oak_sapling", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "palewatch", code: "pal", name: "Palewatch", about: "They keep their lamps burning and do not ask why you came", icon: "minecraft:pale_oak_sapling", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town] },
    Style { id: "capholm", code: "cap", name: "Capholm", about: "People moved into the mushrooms and never left", icon: "minecraft:red_mushroom", level: Level::Land, outpost: false, sizes: &[Hamlet, Village, Town, City] },
    Style { id: "saltquay", code: "sal", name: "Saltquay", about: "Nets, gulls, and white walls with the sea right behind", icon: "minecraft:cod", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town] },
    Style { id: "driftmoor", code: "dri", name: "Driftmoor", about: "A town that floats. Mind the gap", icon: "minecraft:oak_boat", level: Level::Sea, outpost: false, sizes: &[Hamlet, Village, Town] },
    Style { id: "highcairn", code: "hig", name: "Highcairn", about: "Stone houses where the wind has the last word", icon: "minecraft:goat_horn", level: Level::Land, outpost: true, sizes: &[Hamlet, Village, Town] },
    Style { id: "deepdelve", code: "dee", name: "Deepdelve", about: "Streets nobody above has heard of", icon: "minecraft:deepslate_bricks", level: Level::Below, outpost: false, sizes: &[Village, Town] },
];
