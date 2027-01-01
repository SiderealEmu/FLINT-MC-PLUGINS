//! The items, models and recipes.

use crate::art::{self, icon};
use crate::packs::{TIERS, Tier, UPGRADES, Upgrade};
use flint_plugin::prelude::*;

pub fn items() -> Vec<CustomItem> {
    let pack = |t: Tier| {
        let name = format!("{}_backpack", t.id());
        let places = if t == Tier::Leather { "one upgrade".into() } else { format!("{} upgrades", t.places()) };
        let rarity = if t == Tier::Netherite { Rarity::Rare } else { Rarity::Common };
        CustomItem::new(&name, t.name(), icon(&name))
            .max_stack(1)
            .fireproof()
            .rarity(rarity)
            .description(&format!("{} slots, and room for {places}.\nUse it to put it on. Sneak and use it to look inside.", t.slots()))
    };
    let upgrade = |u: Upgrade| CustomItem::new(u.id(), u.name(), icon(u.id())).max_stack(16).description(&format!("Backpack upgrade\n{}", u.about()));
    TIERS.into_iter().map(pack).chain(UPGRADES.into_iter().map(upgrade)).collect()
}

/// The models of a pack on somebody's back: the cloth of its color, and what holds it together.
pub fn models() -> Vec<CustomModel> {
    let cloth = art::CLOTH.iter().map(|(color, png)| CustomModel::new(&format!("cloth_{color}"), art::CLOTH_MODEL).texture("cloth", png));
    let frames = TIERS.iter().zip(art::FRAMES).map(|(t, (model, pictures))| {
        pictures.iter().fold(CustomModel::new(&format!("frame_{}", t.id()), model), |m, (key, png)| m.texture(key, png))
    });
    let straps = TIERS.iter().zip(art::FRAMES).map(|(t, (_, pictures))| {
        let strap = pictures.iter().find(|p| p.0 == "strap").map_or(&[][..], |p| p.1);
        CustomModel::new(&format!("straps_{}", t.id()), art::STRAPS_MODEL).texture("strap", strap)
    });
    cloth.chain(frames).chain(straps).collect()
}

pub fn recipes() -> Vec<CustomRecipe> {
    let pack = |t: Tier, rows: &[&str]| CustomRecipe::shaped(&format!("{}_backpack", t.id()), rows).makes(&t.item(), 1);
    let upgrade = |u: Upgrade, rows: &[&str]| CustomRecipe::shaped(u.id(), rows).makes(&u.item(), 1);
    vec![
        pack(Tier::Leather, &["SLS", "LCL", "LLL"]).key('S', "minecraft:string").key('L', "minecraft:leather").key('C', "minecraft:chest"),
        pack(Tier::Iron, &["ILI", "IPI", "ILI"]).key('I', "minecraft:iron_ingot").key('L', "minecraft:leather").key('P', &Tier::Leather.item()),
        pack(Tier::Diamond, &["DLD", "LPL", "DLD"]).key('D', "minecraft:diamond").key('L', "minecraft:leather").key('P', &Tier::Iron.item()),
        CustomRecipe::smithing("netherite_backpack", Some("minecraft:netherite_upgrade_smithing_template"), &Tier::Diamond.item(), Some("minecraft:netherite_ingot"))
            .makes(&Tier::Netherite.item(), 1),
        upgrade(Upgrade::Magnet, &["I I", "R R", "CRC"]).key('I', "minecraft:iron_ingot").key('R', "minecraft:redstone").key('C', "minecraft:copper_ingot"),
        upgrade(Upgrade::Collector, &["S S", "LHL", " L "]).key('S', "minecraft:string").key('L', "minecraft:leather").key('H', "minecraft:hopper"),
        upgrade(Upgrade::Strap, &["LTL", " E ", "LTL"]).key('L', "minecraft:leather").key('T', "minecraft:tripwire_hook").key('E', "minecraft:ender_pearl"),
        upgrade(Upgrade::LunchBox, &["III", "RBR", "III"]).key('I', "minecraft:iron_nugget").key('R', "minecraft:red_dye").key('B', "minecraft:bread"),
        upgrade(Upgrade::Workbench, &["SCS", " S ", "S S"]).key('S', "minecraft:stick").key('C', "minecraft:crafting_table"),
    ]
}
