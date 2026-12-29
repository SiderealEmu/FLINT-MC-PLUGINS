//! Sequenced assembly (`SequencedAssemblyRecipe`): an item goes through a sequence of
//! deploying, pressing, filling and cutting steps, a number of loops, and comes out as one
//! of a weighted pool of results.
//!
//! An item part way through keeps its step in its id inside the plugin
//! (`create:incomplete_precision_mechanism@4`) and in its `custom_data` as a real item
//! (`create_step`), with Create's tooltip as lore.

use crate::data;
use crate::recipes::{AsmStep, Assembly, Out, Proc};
use flint_plugin::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

const MARK: char = '@';
const KEY: &str = "create_step";

thread_local! {
    static RNG: RefCell<u64> = const { RefCell::new(0x2545_f491_4f6c_dd1d) };
    static PROCS: RefCell<HashMap<String, &'static Proc>> = RefCell::new(HashMap::new());
}

fn random() -> f32 {
    RNG.with(|r| {
        let mut x = *r.borrow();
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        *r.borrow_mut() = x;
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u64 << 24) as f32
    })
}

/// An item id and the assembly step it is at (0 when it has none).
pub fn split(id: &str) -> (&str, u32) {
    match id.split_once(MARK) {
        Some((base, step)) => (base, step.parse().unwrap_or(0)),
        None => (id, 0),
    }
}

/// The sequenced assembly an item is in or can start, and its step (`appliesTo`, `getStep`).
pub fn find(item: &str) -> Option<(&'static Assembly, u32)> {
    let (base, step) = split(item);
    if item.contains(MARK) {
        return data::SEQUENCED.iter().find(|a| a.transitional == base).map(|a| (a, step));
    }
    data::SEQUENCED.iter().find(|a| a.inputs.contains(&item)).map(|a| (a, 0))
}

/// The step an item waits for next (`getNextRecipe`).
pub fn next(item: &str) -> Option<(&'static Assembly, u32, &'static AsmStep)> {
    let (a, step) = find(item)?;
    Some((a, step, &a.steps[step as usize % a.steps.len()]))
}

/// What a step makes of the item (`advance`): the transitional item one step on, or at the
/// end of the last loop a result picked from the pool by weight (`rollResult`).
pub fn advance(a: &Assembly, step: u32, roll: f32) -> String {
    let len = a.steps.len() as u32;
    if (step + 1) / len >= a.loops {
        let total: f32 = a.results.iter().map(|r| r.1).sum();
        let mut n = roll * total;
        for (item, w) in a.results {
            n -= w;
            if n < 0.0 {
                return item.to_string();
            }
        }
        return a.results[0].0.to_string();
    }
    format!("{}{MARK}{}", a.transitional, step + 1)
}

/// A processing recipe making one of `result`, kept for the plugin's life so the machines
/// can treat it as one of the generated ones.
fn proc(result: String, time: u32) -> &'static Proc {
    PROCS.with(|p| {
        let key = format!("{result}#{time}");
        *p.borrow_mut().entry(key).or_insert_with(|| {
            let item: &'static str = Box::leak(result.into_boxed_str());
            let results: &'static [Out] = Box::leak(vec![Out { item, count: 1, chance: 1.0 }].into_boxed_slice());
            Box::leak(Box::new(Proc { name: "sequenced_assembly", inputs: &[], time, results }))
        })
    })
}

/// The pressing step an item is at, as a pressing recipe.
pub fn pressing(item: &str) -> Option<&'static Proc> {
    match next(item)? {
        (a, step, AsmStep::Press) => Some(proc(advance(a, step, random()), 0)),
        _ => None,
    }
}

/// The cutting step an item is at: the result and the time.
pub fn cutting(item: &str) -> Option<((String, u8), u32)> {
    match next(item)? {
        (a, step, AsmStep::Cut) => Some(((advance(a, step, random()), 1), 100)),
        _ => None,
    }
}

/// The deploying step an item is at, when the deployer holds what it needs: what it makes.
/// The held item is used up.
pub fn deploying(item: &str, held: &str) -> Option<&'static [Out]> {
    match next(item)? {
        (a, step, AsmStep::Deploy(need)) if need.contains(&held) => Some(proc(advance(a, step, random()), 0).results),
        _ => None,
    }
}

/// The filling step an item is at, for a spout holding `fluid`: how much it takes and what
/// it makes.
pub fn filling(item: &str, fluid: &str) -> Option<(u32, &'static [Out])> {
    match next(item)? {
        (a, step, AsmStep::Fill(f, n)) if *f == fluid => Some((*n, proc(advance(a, step, random()), 0).results)),
        _ => None,
    }
}

/// "create:large_cogwheel" as "Large Cogwheel".
pub fn title(id: &str) -> String {
    let path = id.split_once(':').map_or(id, |p| p.1);
    path.split('_').map(|w| {
        let mut c = w.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
    }).collect::<Vec<_>>().join(" ")
}

fn describe(s: &AsmStep) -> String {
    match s {
        AsmStep::Deploy(items) => format!("Deploy {}", title(items[0])),
        AsmStep::Press => "Pressing".into(),
        AsmStep::Fill(f, _) => format!("Filling with {}", title(f)),
        AsmStep::Cut => "Cutting".into(),
    }
}

/// An item stack as the world holds it: a transitional item gets its step as data and
/// Create's tooltip as lore.
pub fn stack(id: &str, count: u8) -> ItemStack {
    if let Some(n) = crate::packages::number_of_id(id) {
        return crate::packages::stack(n);
    }
    // Potions carry their kind after a `#` (`minecraft:potion#swiftness`); a plain
    // `minecraft:potion` is a water bottle (the spout's).
    if let Some(bottle) = POTIONS.iter().find(|b| id == **b || id.strip_prefix(**b).is_some_and(|r| r.starts_with('#'))) {
        let kind = id.split_once('#').map(|x| x.1).unwrap_or("water");
        let kind = if kind.contains(':') { kind.to_string() } else { format!("minecraft:{kind}") };
        return ItemStack::new(bottle, count).components(&format!(r#"{{"minecraft:potion_contents":{{"potion":"{kind}"}}}}"#));
    }
    if !id.contains(MARK) {
        return ItemStack::new(id, count);
    }
    let (base, step) = split(id);
    let mut s = ItemStack::new(base, count).components(&format!("{{\"minecraft:custom_data\":{{{KEY}:{step}}}}}"));
    if let Some((a, _)) = find(id) {
        let len = a.steps.len() as u32;
        let total = len * a.loops;
        s = s.lore("§7Sequenced Assembly").lore(&format!("§8Progress: {step}/{total}"));
        for i in 0..len.min(total - step.min(total)) {
            let d = describe(&a.steps[((step + i) % len) as usize]);
            s = s.lore(&if i == 0 { format!("§bNext: {d}") } else { format!("§3-> {d}") });
        }
    }
    s
}

/// The id the plugin uses for an item stack from the world: with its step when it is part
/// way through an assembly.
/// The bottles a potion comes in.
pub const POTIONS: [&str; 3] = ["minecraft:potion", "minecraft:splash_potion", "minecraft:lingering_potion"];

/// The kind of potion in a stack's `potion_contents` (`minecraft:swiftness`), if any.
fn potion_kind(components: &str) -> Option<String> {
    let at = components.find("potion_contents")?;
    let rest = &components[at..];
    let p = rest.find("potion\"").or_else(|| rest.find("potion:")).map(|i| i + 7).or_else(|| rest.find("\"potion\"").map(|i| i + 9))?;
    let tail = rest[p..].trim_start_matches([':', ' ', '"']);
    let kind: String = tail.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '.' | '-' | '/')).collect();
    (!kind.is_empty()).then_some(kind)
}

pub fn id_of(s: &ItemStack) -> String {
    if let Some(n) = crate::packages::number(s) {
        return crate::packages::id_for(n);
    }
    if POTIONS.contains(&s.id.as_str()) {
        let kind = s.components.as_deref().and_then(potion_kind).unwrap_or_else(|| "minecraft:water".into());
        let short = kind.strip_prefix("minecraft:").unwrap_or(&kind);
        return if short == "water" && s.id == "minecraft:potion" { s.id.clone() } else { format!("{}#{short}", s.id) };
    }
    let step = s.components.as_deref().and_then(|c| {
        let at = c.find(KEY)? + KEY.len();
        let digits: String = c[at..].trim_start_matches([':', ' ', '"']).chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse::<u32>().ok()
    });
    match step {
        Some(n) if data::SEQUENCED.iter().any(|a| a.transitional == s.id) => format!("{}{MARK}{n}", s.id),
        _ => s.id.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potions_keep_their_kind() {
        let s = stack("minecraft:potion#swiftness", 1);
        assert_eq!(s.id, "minecraft:potion");
        assert_eq!(id_of(&s), "minecraft:potion#swiftness");
        assert_eq!(id_of(&stack("minecraft:potion", 1)), "minecraft:potion");
        assert_eq!(id_of(&stack("minecraft:splash_potion#healing", 1)), "minecraft:splash_potion#healing");
        let snbt = ItemStack::new("minecraft:potion", 1).components("{potion_contents: {potion: \"minecraft:long_night_vision\"}}");
        assert_eq!(id_of(&snbt), "minecraft:potion#long_night_vision");
    }

    #[test]
    fn steps_and_results() {
        let (a, step) = find("create:golden_sheet").unwrap();
        assert_eq!((a.name, step), ("precision_mechanism", 0));
        assert!(deploying("create:golden_sheet", "create:cogwheel").is_some());
        assert!(deploying("create:golden_sheet", "create:large_cogwheel").is_none());
        assert_eq!(advance(a, 0, 0.0), "create:incomplete_precision_mechanism@1");
        let at = "create:incomplete_precision_mechanism@4";
        assert!(matches!(next(at).unwrap().2, AsmStep::Deploy(i) if i[0] == "create:large_cogwheel"));
        // Five loops of three steps: the fifteenth step rolls the result.
        assert_eq!(advance(a, 13, 0.0), "create:incomplete_precision_mechanism@14");
        assert_eq!(advance(a, 14, 0.0), "create:precision_mechanism");
        assert_eq!(advance(a, 14, 0.999), "minecraft:clock");
        let sheet = find("create:powdered_obsidian").unwrap().0;
        assert_eq!(filling("create:powdered_obsidian", "minecraft:lava").unwrap().0, 500);
        assert!(filling("create:powdered_obsidian", "minecraft:water").is_none());
        assert_eq!(advance(sheet, 2, 0.5), "create:sturdy_sheet");
        assert!(pressing("create:unprocessed_obsidian_sheet@1").is_some());
        assert!(pressing("create:unprocessed_obsidian_sheet@0").is_none());
        let s = stack(at, 1);
        assert_eq!(id_of(&s), at);
        assert_eq!(id_of(&ItemStack::new("create:golden_sheet", 1)), "create:golden_sheet");
    }
}
