//! Create's processing recipes (milling, pressing, washing, haunting) and the vanilla
//! cooking recipes the fan uses. The tables themselves are generated into `data.rs`.

use crate::data;

/// One possible output of a processing recipe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Out {
    pub item: &'static str,
    pub count: u8,
    /// 1.0 for a sure output, less for a by-product.
    pub chance: f32,
}

/// A Create processing recipe with one ingredient.
#[derive(Debug)]
pub struct Proc {
    pub name: &'static str,
    /// The items it takes (a tag is already expanded).
    pub inputs: &'static [&'static str],
    /// Ticks at 1 RPM's processing speed (`processing_time`; 0 when the machine sets it).
    pub time: u32,
    pub results: &'static [Out],
}

/// How hot a basin must be (`HeatCondition`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Heat {
    None,
    Heated,
    Superheated,
}

/// A recipe the mechanical crafter makes. Cells and ingredients index
/// `data::GRID_INGREDIENTS` from 1 (0: an empty cell).
#[derive(Debug)]
pub enum Grid {
    Shaped { name: &'static str, width: u8, height: u8, cells: &'static [u16], mirrored: bool, result: &'static str, count: u8 },
    Shapeless { name: &'static str, ingredients: &'static [u16], result: &'static str, count: u8 },
}

/// One step of a sequenced assembly: the recipe it runs on the transitional item.
#[derive(Debug)]
pub enum AsmStep {
    /// A deployer holding one of these items.
    Deploy(&'static [&'static str]),
    Press,
    /// A spout with this much of a fluid (millibuckets).
    Fill(&'static str, u32),
    Cut,
}

/// A sequenced assembly recipe (`SequencedAssemblyRecipe`).
#[derive(Debug)]
pub struct Assembly {
    pub name: &'static str,
    pub inputs: &'static [&'static str],
    pub transitional: &'static str,
    pub loops: u32,
    pub steps: &'static [AsmStep],
    /// The result pool with weights; the first is the main result.
    pub results: &'static [(&'static str, f32)],
}

/// A recipe made in a basin: mixing (under a mixer) or compacting (under a press).
#[derive(Debug)]
pub struct Basin {
    pub name: &'static str,
    /// Each ingredient: the items it accepts, and how many it takes.
    pub items: &'static [(&'static [&'static str], u8)],
    /// Fluids it takes, in millibuckets.
    pub fluids: &'static [(&'static str, u32)],
    pub heat: Heat,
    pub results: &'static [Out],
    /// Fluids it makes, in millibuckets.
    pub fluid_results: &'static [(&'static str, u32)],
}

/// A crafting-table recipe.
#[derive(Debug)]
pub enum Craft {
    Shaped { name: &'static str, pattern: &'static [&'static str], keys: &'static [(&'static str, &'static str)], result: &'static str, count: u8 },
    Shapeless { name: &'static str, ingredients: &'static [&'static str], result: &'static str, count: u8 },
}

pub fn find(table: &'static [Proc], item: &str) -> Option<&'static Proc> {
    table.iter().find(|r| r.inputs.contains(&item))
}

pub fn milling(item: &str) -> Option<&'static Proc> {
    find(data::MILLING, item)
}
pub fn pressing(item: &str) -> Option<&'static Proc> {
    if let Some(p) = crate::assembly::pressing(item) {
        return Some(p);
    }
    find(data::PRESSING, item)
}
pub fn splashing(item: &str) -> Option<&'static Proc> {
    find(data::SPLASHING, item)
}
pub fn haunting(item: &str) -> Option<&'static Proc> {
    find(data::HAUNTING, item)
}
/// The crushing wheels' recipe for an item: crushing, else milling
/// (`CrushingWheelControllerBlockEntity.findRecipe`).
pub fn crushing(item: &str) -> Option<&'static Proc> {
    find(data::CRUSHING, item).or_else(|| milling(item))
}

/// A cooking recipe from vanilla's table or Create's own (crushed ores into ingots,
/// dough into bread: Create's smoking of dough is its smelting one).
fn cook(table: &'static [(&str, &str, u8)], item: &str) -> Option<(&'static str, u8)> {
    if let Some(r) = table.iter().find(|r| r.0 == item) {
        return Some((r.1, r.2));
    }
    let own = if std::ptr::eq(table, data::BLASTING) { data::CREATE_BLASTING } else { data::CREATE_SMELTING };
    if std::ptr::eq(table, data::SMOKING) && item != "create:dough" {
        return None;
    }
    own.iter().find(|r| r.1 == item).map(|r| (r.2, r.3))
}

/// Whether a furnace (or blast furnace) can cook an item.
/// Whether a campfire cooks an item (vanilla's campfire recipes are its smoking ones).
pub fn campfire_cooks(item: &str) -> bool {
    item.starts_with("minecraft:") && cook(data::SMOKING, item).is_some()
}

pub fn smelting(item: &str) -> bool {
    cook(data::SMELTING, item).is_some() || cook(data::BLASTING, item).is_some()
}

/// What the fan does to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FanKind {
    /// Through water: Create's washing.
    Splashing,
    /// Through fire or a lit campfire: vanilla smoking.
    Smoking,
    /// Through lava: smelting or blasting, and anything else burns.
    Blasting,
    /// Through soul fire: Create's haunting.
    Haunting,
}

/// The fan's result for one item: `None` when it leaves the item alone, `Some(vec![])`
/// when the item burns away.
pub fn fan_process(kind: FanKind, item: &str, roll: &mut impl FnMut() -> f32) -> Option<Vec<(&'static str, u8)>> {
    match kind {
        FanKind::Splashing => splashing(item).map(|r| roll_results(r, roll)),
        FanKind::Haunting => haunting(item).map(|r| roll_results(r, roll)),
        FanKind::Smoking => cook(data::SMOKING, item).map(|(i, c)| vec![(i, c)]),
        FanKind::Blasting => {
            // `AllFanProcessingTypes.BlastingType`: smelt it (smelting first, then
            // blasting), unless smoking would make the same thing, in which case it burns;
            // items with no recipe burn too, except fire-resistant ones.
            let smelt = cook(data::SMELTING, item).or_else(|| cook(data::BLASTING, item));
            match smelt {
                Some((result, count)) => {
                    let smoked = cook(data::SMOKING, item);
                    if smoked.map(|s| s.0) == Some(result) { Some(vec![]) } else { Some(vec![(result, count)]) }
                }
                None if fire_resistant(item) => None,
                None => Some(vec![]),
            }
        }
    }
}

/// Items with vanilla's `fire_resistant` component.
pub fn fire_resistant(item: &str) -> bool {
    item.starts_with("minecraft:netherite_") || item == "minecraft:ancient_debris"
}

/// Rolls a recipe's outputs: sure ones always, by-products by their chance.
pub fn roll_results(r: &Proc, roll: &mut impl FnMut() -> f32) -> Vec<(&'static str, u8)> {
    let mut out: Vec<(&'static str, u8)> = Vec::new();
    for o in r.results {
        // Create rolls each unit of a by-product separately (`ProcessingOutput.rollOutput`).
        let mut n = 0;
        for _ in 0..o.count {
            if o.chance >= 1.0 || roll() < o.chance {
                n += 1;
            }
        }
        if n > 0 {
            match out.iter_mut().find(|(i, _)| *i == o.item) {
                Some(e) => e.1 += n,
                None => out.push((o.item, n)),
            }
        }
    }
    out
}

/// Item application: the block `target` becomes when `held` is used on it.
pub fn item_application(target: &str, held: &str) -> Option<&'static str> {
    data::ITEM_APPLICATION.iter().find(|(t, h, _)| t.contains(&target) && h.contains(&held)).map(|r| r.2)
}

/// The items of others that do something to blocks when they are used on them.
pub fn applied_items() -> impl Iterator<Item = &'static str> {
    let mut all: Vec<&str> = data::ITEM_APPLICATION.iter().flat_map(|r| r.1).copied().filter(|i| !i.starts_with("create:")).collect();
    all.sort_unstable();
    all.dedup();
    all.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_hold_the_known_recipes() {
        let wheat = milling("minecraft:wheat").unwrap();
        assert_eq!(wheat.time, 150);
        assert_eq!(wheat.results[0].item, "create:wheat_flour");
        assert_eq!(pressing("minecraft:iron_ingot").unwrap().results[0].item, "create:iron_sheet");
        assert!(splashing("minecraft:gravel").is_some());
        // #minecraft:sand covers red sand too.
        assert_eq!(haunting("minecraft:red_sand").unwrap().results[0].item, "minecraft:soul_sand");
        assert_eq!(item_application("minecraft:stripped_oak_log", "create:andesite_alloy"), Some("create:andesite_casing"));
        assert_eq!(item_application("minecraft:stripped_oak_log", "minecraft:copper_ingot"), Some("create:copper_casing"));
        assert!(applied_items().any(|i| i == "minecraft:copper_ingot"));
    }

    #[test]
    fn blasting_smelts_and_burns() {
        let mut never = || 1.0;
        assert_eq!(fan_process(FanKind::Blasting, "minecraft:raw_iron", &mut never), Some(vec![("minecraft:iron_ingot", 1)]));
        // Raw beef smokes into steak, so blasting burns it instead.
        assert_eq!(fan_process(FanKind::Blasting, "minecraft:beef", &mut never), Some(vec![]));
        assert_eq!(fan_process(FanKind::Smoking, "minecraft:beef", &mut never), Some(vec![("minecraft:cooked_beef", 1)]));
        assert_eq!(fan_process(FanKind::Blasting, "minecraft:netherite_ingot", &mut never), None);
        assert_eq!(fan_process(FanKind::Smoking, "minecraft:stone", &mut never), None);
    }

    #[test]
    fn by_products_roll() {
        let wheat = milling("minecraft:wheat").unwrap();
        let mut always = || 0.0;
        assert_eq!(roll_results(wheat, &mut always), vec![("create:wheat_flour", 3), ("minecraft:wheat_seeds", 1)]);
        let mut never = || 1.0;
        assert_eq!(roll_results(wheat, &mut never), vec![("create:wheat_flour", 1)]);
    }
}

/// What the saw makes of an item: Create's cutting recipes, its wood rules (a log is
/// stripped, a stripped log is sawn into six planks: `CuttingRecipeGen`'s wood types),
/// then the stonecutter's first option. Returns the result and the recipe's time.
pub fn cutting(item: &str) -> Option<((String, u8), u32)> {
    if let Some(r) = crate::assembly::cutting(item) {
        return Some(r);
    }
    if let Some(r) = find(data::CUTTING, item) {
        return Some(((r.results[0].item.to_string(), r.results[0].count), r.time));
    }
    let name = item.strip_prefix("minecraft:")?;
    for (suffix, planks_suffix) in [("_log", "_planks"), ("_wood", "_planks"), ("_stem", "_planks"), ("_hyphae", "_planks")] {
        if let Some(wood) = name.strip_suffix(suffix) {
            return Some(match wood.strip_prefix("stripped_") {
                Some(w) => ((format!("minecraft:{w}{planks_suffix}"), 6), 50),
                None => ((format!("minecraft:stripped_{wood}{suffix}"), 1), 50),
            });
        }
    }
    if name == "bamboo_block" {
        return Some((("minecraft:stripped_bamboo_block".into(), 1), 50));
    }
    if name == "stripped_bamboo_block" {
        return Some((("minecraft:bamboo_planks".into(), 6), 50));
    }
    data::STONECUTTING
        .iter()
        .find(|r| r.0 == item)
        .map(|r| ((r.1.to_string(), r.2), 100))
        // The palettes of Create's own stones, which Flint's stonecutter cannot take.
        .or_else(|| crate::palette::CUTTING.iter().find(|r| r.1 == item).map(|r| ((r.2.to_string(), r.3), 100)))
}
