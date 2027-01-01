//! Items, recipes and tags.

use crate::ID;
use crate::art::art;
use crate::fish::{FISH, Fish, Rarity as Rare};
use crate::gear::{BAITS, Bait, PARTS};
use flint_plugin::prelude::*;
use serde_json::json;

pub const LOG: &str = "creel:log";
/// What stands for a fish nobody has caught yet.
pub const UNKNOWN: &str = "creel:unknown_fish";
/// A loot table that holds something only while the moon is full, as no call tells the day.
pub const FULL_MOON: &str = "creel:full_moon";

/// Words cut into lines for a tooltip.
fn lines(text: &str) -> String {
    let mut out = String::new();
    let mut line = 0;
    for word in text.split(' ') {
        if line > 0 && line + word.len() > 38 {
            out.push('\n');
            line = 0;
        } else if line > 0 {
            out.push(' ');
        }
        out.push_str(word);
        line += word.len() + 1;
    }
    out
}

fn rarity(r: Rare) -> Rarity {
    match r {
        Rare::Common => Rarity::Common,
        Rare::Uncommon => Rarity::Uncommon,
        Rare::Rare => Rarity::Rare,
        Rare::Epic | Rare::Legendary => Rarity::Epic,
    }
}

/// How many fillets one gives: 1, 2 or 5.
fn cut(f: &Fish) -> u8 {
    match f.weight((f.size.0 + f.size.1) / 2) {
        w if w < 1.5 => 1,
        w if w < 15.0 => 2,
        _ => 5,
    }
}

fn of_cut(n: u8) -> Vec<String> {
    FISH.iter().filter(|f| cut(f) == n && f.id != "pufferfish").map(Fish::item).collect()
}

struct Dish {
    id: &'static str,
    name: &'static str,
    food: (u8, f32),
    gives: &'static [(&'static str, u32)],
    bowl: bool,
    from: &'static [&'static str],
    makes: u8,
    about: &'static str,
}

const DISHES: [Dish; 3] = [
    Dish { id: "chowder", name: "Creamy Fish Chowder", food: (9, 12.0), gives: &[("minecraft:regeneration", 6)], bowl: true, from: &["creel:grilled_fillet", "creel:grilled_fillet", "minecraft:baked_potato", "minecraft:milk_bucket", "minecraft:bowl"], makes: 1, about: "Restores a bit of health" },
    Dish { id: "fish_and_chips", name: "Fish and Chips", food: (10, 13.0), gives: &[], bowl: false, from: &["creel:grilled_fillet", "minecraft:baked_potato", "minecraft:baked_potato", "minecraft:paper"], makes: 1, about: "Best eaten by the sea" },
    Dish { id: "anglers_stew", name: "Angler's Stew", food: (10, 14.0), gives: &[("minecraft:luck", 240), ("minecraft:dolphins_grace", 30)], bowl: true, from: &["creel:fillet", "creel:fillet", "creel:fillet", "minecraft:carrot", "minecraft:dried_kelp", "minecraft:bowl"], makes: 1, about: "Brings luck while you fish" },
];

fn item(id: &str, name: &str) -> CustomItem {
    CustomItem::new(id, name, art(id))
}

pub fn items() -> Vec<CustomItem> {
    let fish = FISH.iter().filter(|f| !f.is_games()).map(|f| {
        let food = match cut(f) {
            1 => FoodSpec::new(2, 0.4),
            2 => FoodSpec::new(3, 0.6),
            _ => FoodSpec::new(4, 0.8),
        };
        item(f.id, f.name).food(food).rarity(rarity(f.rarity)).description(&lines(f.about))
    });
    let bait = BAITS.iter().map(|b| item(b.id(), b.name()).description(&format!("{}\n§9Bait: use it to choose it", lines(b.about()))));
    let parts = PARTS.iter().map(|p| item(p.id, p.name).max_stack(1).description(&format!("{}\n§9Use it to fit it to your tackle", lines(p.about))));
    let dishes = DISHES.iter().map(|d| {
        let food = d.gives.iter().fold(FoodSpec::new(d.food.0, d.food.1), |f, (e, s)| f.effect(Effect::new(e, *s, 0), 1.0));
        let i = item(d.id, d.name).food(food).description(d.about);
        if d.bowl { i.leaves_eaten("minecraft:bowl").max_stack(16) } else { i }
    });
    let rest = [
        item("fillet", "Fish Fillet").food(FoodSpec::new(2, 0.6)).description("Grill it, or cut it up for bait"),
        item("grilled_fillet", "Grilled Fillet").food(FoodSpec::new(6, 7.2)),
        item("log", "Angler's Log").max_stack(1).description("All the fish there are, and where\nthey bite. Use it, or type /fish"),
        item("unknown_fish", "Unknown Fish").description("Nobody has told you its name yet"),
    ];
    fish.chain(bait).chain(parts).chain(dishes).chain(rest).collect()
}

pub fn recipes() -> Vec<CustomRecipe> {
    use CustomRecipe as R;
    let bait = |b: Bait| format!("creel:{}", b.id());
    let mut all: Vec<R> = [(1, "small"), (2, "middling"), (5, "large")].iter().map(|(n, size)| R::shapeless(&format!("fillet_{size}"), &[&format!("#creel:{size}_fish")]).makes("creel:fillet", *n)).collect();
    all.extend(DISHES.iter().map(|d| R::shapeless(d.id, d.from).makes(&format!("creel:{}", d.id), d.makes)));
    all.extend([
        R::cooking("grilled_fillet", "creel:fillet").stations(&[CookingStation::Furnace, CookingStation::Smoker, CookingStation::Campfire]).cook_ticks(200).experience(0.35).makes("creel:grilled_fillet", 1),
        R::shapeless("log", &["minecraft:book", "#minecraft:fishes"]).makes(LOG, 1),
        // Bait.
        R::shapeless("worm", &["minecraft:dirt", "minecraft:bone_meal", "minecraft:rotten_flesh"]).makes(&bait(Bait::Worm), 3),
        R::shapeless("dough", &["minecraft:wheat", "minecraft:sugar"]).makes(&bait(Bait::Dough), 4),
        R::shapeless("tin_minnow", &["minecraft:iron_nugget", "minecraft:iron_nugget", "minecraft:feather"]).makes(&bait(Bait::Minnow), 4),
        R::shapeless("cut_bait", &["creel:fillet"]).makes(&bait(Bait::CutBait), 4),
        R::shapeless("glow_grub", &["minecraft:glow_berries", "minecraft:slime_ball"]).makes(&bait(Bait::Grub), 4),
        R::shaped("golden_spinner", &[" G ", "GMG", " F "]).key('G', "minecraft:gold_nugget").key('M', "creel:tin_minnow").key('F', "minecraft:feather").makes(&bait(Bait::Spinner), 2),
        // Tackle.
        R::shaped("silk_line", &["SSS", "SBS", "SSS"]).key('S', "minecraft:string").key('B', "minecraft:slime_ball").makes("creel:silk_line", 1),
        R::shaped("steel_line", &["ISI", "SLS", "ISI"]).key('I', "minecraft:iron_ingot").key('S', "minecraft:string").key('L', "creel:silk_line").makes("creel:steel_line", 1),
        R::shaped("iron_reel", &["III", "IRI", " IS"]).key('I', "minecraft:iron_ingot").key('R', "minecraft:redstone").key('S', "minecraft:stick").makes("creel:iron_reel", 1),
        R::shaped("diamond_reel", &[" D ", "DRD", " D "]).key('D', "minecraft:diamond").key('R', "creel:iron_reel").makes("creel:diamond_reel", 1),
        R::shaped("barbed_hook", &["  N", "N N", "FN "]).key('N', "minecraft:iron_nugget").key('F', "minecraft:flint").makes("creel:barbed_hook", 1),
        R::shaped("golden_hook", &[" G ", "GHG", " G "]).key('G', "minecraft:gold_ingot").key('H', "creel:barbed_hook").makes("creel:golden_hook", 1),
    ]);
    all
}

pub fn content() -> Content {
    let c = feats::content(Content::new(), ID, "minecraft:block/dark_prismarine", &crate::advancements::all());
    let c = panels::content(c, ID, &[], &panels::looks::ATLAS);
    let c = items().into_iter().fold(c, Content::item);
    let c = recipes().into_iter().fold(c, Content::recipe);
    let tag = |c: Content, name: &str, items: &[String]| c.tag(TagKind::Item, name, &items.iter().map(String::as_str).collect::<Vec<_>>());
    let c = [(1, "small"), (2, "middling"), (5, "large")].iter().fold(c, |c, (n, size)| tag(c, &format!("creel:{size}_fish"), &of_cut(*n)));
    let own: Vec<String> = FISH.iter().filter(|f| !f.is_games()).map(Fish::item).collect();
    let c = ["minecraft:fishes", "minecraft:cat_food", "minecraft:ocelot_food"].iter().fold(c, |c, t| tag(c, t, &own));
    let moon = json!({"pools": [{"rolls": 1, "entries": [{"type": "minecraft:item", "name": "minecraft:stone"}],
        "conditions": [{"condition": "minecraft:time_check", "clock": "minecraft:overworld", "period": 192_000, "value": {"min": 0, "max": 23_999}}]}]});
    c.world_file("creel/loot_table/full_moon.json", moon.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_is_named_is_there() {
        let items = items();
        assert_eq!(items.len(), FISH.len() - 4 + BAITS.len() + PARTS.len() + DISHES.len() + 4);
        let known = |id: &str| id.strip_prefix("creel:").is_none_or(|i| items.iter().any(|n| n.name == i));
        for r in recipes() {
            assert!(known(&r.output), "{}", r.output);
        }
        assert!(FISH.iter().all(|f| known(&f.item())));
        assert!(DISHES.iter().all(|d| d.from.iter().all(|i| known(i))));
        assert!(crate::log::GIFTS.iter().all(|g| known(g.1)));
        // Every picture is of something.
        assert!(crate::art::ART.iter().all(|a| known(&format!("creel:{}", a.0))));
        // Each fish but the poisonous one can be cut up, into more or less.
        assert_eq!([1, 2, 5].iter().map(|n| of_cut(*n).len()).sum::<usize>(), FISH.len() - 1);
        assert!([1, 2, 5].iter().all(|n| of_cut(*n).len() > 12));
    }
}
