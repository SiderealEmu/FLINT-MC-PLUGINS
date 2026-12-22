//! The creative crate and the creative fluid tank: endless supplies for testing builds
//! (`CreativeCrateBlockEntity`, `CreativeFluidTankBlockEntity`). A crate hands out as many
//! of its item as anything asks for and swallows whatever goes in; a tank pours out as much
//! of its fluid as is drawn and takes in any fluid without filling up.

use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key, Stack};
use crate::world;
use flint_plugin::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

pub const CRATE: &str = "create:creative_crate";
pub const TANK: &str = "create:creative_fluid_tank";

thread_local! {
    /// Each creative crate's item, and each creative tank's fluid (None while unset).
    static SUPPLY: RefCell<HashMap<Key, (bool, Option<String>)>> = RefCell::new(HashMap::new());
}

fn get(k: &Key) -> Option<(bool, Option<String>)> {
    SUPPLY.with(|s| s.borrow().get(k).cloned())
}

pub fn is_crate(k: &Key) -> bool {
    get(k).is_some_and(|(tank, _)| !tank)
}

pub fn is_tank(k: &Key) -> bool {
    get(k).is_some_and(|(tank, _)| tank)
}

fn set(k: Key, tank: bool, what: Option<String>) {
    let data = what.clone().unwrap_or_default();
    SUPPLY.with(|s| s.borrow_mut().insert(k, (tank, what)));
    save_thing(&k, if tank { "ctank" } else { "ccrate" }, data);
}

pub fn load(_c: &mut Create, k: Key, kind: &str, data: &str) {
    let what = (!data.is_empty()).then(|| data.to_string());
    SUPPLY.with(|s| s.borrow_mut().insert(k, (kind == "ctank", what)));
}

/// A creative crate or tank was placed or broken.
pub fn block_changed(pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if o == n {
        return;
    }
    if (o == CRATE || o == TANK) && get(&k).is_some() {
        SUPPLY.with(|s| s.borrow_mut().remove(&k));
        delete_thing(&k);
    }
    if n == CRATE || n == TANK {
        set(k, n == TANK, None);
    }
}

/// Makes sure a crate or tank found in the world is known (placed before a restart, or
/// by a command).
fn known(pos: BlockPos) -> Option<Key> {
    let k = state::key(&pos);
    if get(&k).is_some() {
        return Some(k);
    }
    let id = world::id(&server::get_block(pos)).to_string();
    if id == CRATE || id == TANK {
        set(k, id == TANK, None);
        return Some(k);
    }
    None
}

/// A player's use of a crate or tank: an item in hand sets the crate's item (its filter
/// slot), a fluid item sets the tank's fluid and an empty bucket fills from it. True when
/// it was one.
pub fn interact(player: &Player, held: &str, pos: BlockPos) -> bool {
    let id = world::id(&server::get_block(pos)).to_string();
    if id != CRATE && id != TANK {
        return false;
    }
    let Some(k) = known(pos) else { return false };
    let at = pos.center();
    if id == CRATE {
        if held.is_empty() {
            let what = get(&k).and_then(|(_, w)| w);
            player.send_action_bar(&match what {
                Some(w) => format!("§dCreative Crate§7: endless {}", nice(&w)),
                None => "§dCreative Crate§7: use an item on it to choose what it gives".to_string(),
            });
            return true;
        }
        let item = if held == crate::filter::FILTER { None } else { Some(held.to_string()) };
        set(k, false, item.clone());
        player.send_action_bar(&format!("§dCreative Crate§7: {}", item.map(|w| format!("endless {}", nice(&w))).unwrap_or("cleared".into())));
        server::play_sound("minecraft:block.barrel.close", at, 0.6, 1.2, None);
        return true;
    }
    if let Some(((fluid, _), _)) = crate::fluids::emptying(held) {
        // The item is not used up (`FluidTankBlock.useItemOn` for creative tanks).
        set(k, true, Some(fluid.clone()));
        player.send_action_bar(&format!("§dCreative Fluid Tank§7: endless {}", nice(&fluid)));
        server::play_sound("minecraft:item.bucket.empty", at, 1.0, 1.0, None);
        return true;
    }
    let what = get(&k).and_then(|(_, w)| w);
    if held == "minecraft:bucket" {
        if let Some(full) = what.as_deref().and_then(|f| crate::fluids::filling(held, f)).and_then(|(_, _, full)| full) {
            if player.game_mode != GameMode::Creative {
                server::take_item(player.id, held, 1);
                if player.give(full, 1).is_err() {
                    let _ = server::drop_item(&crate::assembly::stack(full, 1), player.location);
                }
            }
            server::play_sound("minecraft:item.bucket.fill", at, 1.0, 1.0, None);
        }
        return true;
    }
    if held.is_empty() {
        player.send_action_bar(&match what {
            Some(w) => format!("§dCreative Fluid Tank§7: endless {}", nice(&w)),
            None => "§dCreative Fluid Tank§7: use a bucket of something on it to choose its fluid".to_string(),
        });
        return true;
    }
    false
}

/// What `/create info` says about a crate or tank.
pub fn describe(k: &Key) -> Option<String> {
    let (tank, what) = get(k)?;
    let name = if tank { "Creative Fluid Tank" } else { "Creative Crate" };
    Some(format!("§d{name}§7: §f{}", what.unwrap_or_else(|| "empty".into())))
}

fn nice(id: &str) -> String {
    let s = id.split(':').nth(1).unwrap_or(id).replace('_', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ---------------------------------------------------------------- items

/// Items going into a crate vanish: nothing is left over.
pub fn insert(k: &Key) -> Option<u32> {
    is_crate(k).then_some(0)
}

/// Items taken from a crate: as many as asked, up to a stack.
pub fn extract(k: &Key, max: u32, accept: &dyn Fn(&str) -> bool) -> Option<Option<Stack>> {
    let (tank, what) = get(k)?;
    if tank {
        return None;
    }
    Some(what.filter(|w| accept(w)).map(|id| Stack { count: max.min(crate::machines::STACK), id }))
}

// ---------------------------------------------------------------- fluids

/// Fluid going into a creative tank is taken in whole without filling it.
pub fn fill(k: &Key, amount: u32) -> Option<u32> {
    is_tank(k).then_some(amount)
}

/// Fluid drawn from a creative tank: as much as asked, of its fluid.
pub fn drain(k: &Key, fluid: Option<&str>, max: u32) -> Option<Option<(String, u32)>> {
    let (tank, what) = get(k)?;
    if !tank {
        return None;
    }
    Some(what.filter(|f| fluid.is_none_or(|x| x == f)).map(|f| (f, max)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k() -> Key {
        (0, crate::kinetics::Pos::new(1, 2, 3))
    }

    #[test]
    fn crate_gives_and_swallows() {
        SUPPLY.with(|s| s.borrow_mut().insert(k(), (false, Some("minecraft:stone".into()))));
        assert_eq!(insert(&k()), Some(0));
        let got = extract(&k(), 200, &|_| true).unwrap().unwrap();
        assert_eq!((got.id.as_str(), got.count), ("minecraft:stone", 64));
        assert!(extract(&k(), 5, &|i| i == "minecraft:dirt").unwrap().is_none());
        assert_eq!(fill(&k(), 100), None);
    }

    #[test]
    fn tank_pours_forever() {
        SUPPLY.with(|s| s.borrow_mut().insert(k(), (true, Some("minecraft:lava".into()))));
        assert_eq!(drain(&k(), None, 1000).unwrap(), Some(("minecraft:lava".to_string(), 1000)));
        assert_eq!(drain(&k(), Some("minecraft:water"), 1000).unwrap(), None);
        assert_eq!(fill(&k(), 250), Some(250));
        assert_eq!(insert(&k()), None);
    }
}
