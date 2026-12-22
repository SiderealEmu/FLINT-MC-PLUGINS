//! Sand paper in hand (`SandPaperItem`): held in use for a moment it polishes what the other
//! hand holds (rose quartz, say), and used on copper it scrapes off a stage of weathering or
//! the wax, as an axe does. Eight uses before it is worn through.

use flint_plugin::prelude::*;

use crate::data;
use crate::world;

pub const PAPERS: [&str; 2] = ["create:sand_paper", "create:red_sand_paper"];
/// Uses before it wears through (`SandPaperItem`, `durability(8)`).
pub const USES: u16 = 8;
/// Ticks held in use to polish (`getUseDuration`).
pub const TIME: u32 = 32;
const OFF_HAND: u8 = 40;

pub fn is_paper(id: &str) -> bool {
    PAPERS.contains(&id)
}

/// The slot of the hand that is not `hand` (the hotbar slot of the held item, found by
/// what it holds).
fn other_slot(player: &Player, hand: Hand) -> Option<u8> {
    match hand {
        Hand::MainHand => Some(OFF_HAND),
        Hand::OffHand => {
            let inv = server::inventory(player.id);
            let held = player.held_item.as_ref()?;
            (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == held.id && s.components == held.components))
        }
    }
}

/// Polishing starts only with something to polish in the other hand.
pub fn can_polish(player: &Player, hand: Hand) -> bool {
    let Some(slot) = other_slot(player, hand) else { return false };
    server::inventory(player.id).get(slot as usize).and_then(|s| s.as_ref()).is_some_and(|s| polish_of(&s.id).is_some())
}

fn polish_of(id: &str) -> Option<&'static [crate::recipes::Out]> {
    data::POLISHING.iter().find(|r| r.inputs.contains(&id)).map(|r| r.results)
}

/// The player held the paper long enough: one of what the other hand holds is polished.
pub fn release(player: &Player, item: &ItemStack, hand: Hand, ticks: u32, finished: bool) -> bool {
    if !is_paper(&item.id) {
        return false;
    }
    if !finished && ticks < TIME {
        return true;
    }
    let Some(slot) = other_slot(player, hand) else { return true };
    let Some(mut stack) = server::inventory(player.id).get(slot as usize).cloned().flatten() else { return true };
    let Some(results) = polish_of(&stack.id) else { return true };
    stack.count -= 1;
    let _ = server::set_slot(player.id, slot, if stack.count == 0 { None } else { Some(&stack) });
    for o in results.iter().filter(|o| o.chance >= 1.0) {
        let _ = server::give_item(player.id, &ItemStack::new(o.item, o.count));
    }
    server::play_sound("minecraft:item.brush.brushing.generic", player.location, 1.0, 1.2, None);
    let _ = server::wear_item(player.id, hand, 1);
    true
}

/// A copper block one stage of weathering or its wax lighter (`AXE_SCRAPE`, `AXE_WAX_OFF`),
/// with its sound and particle.
pub fn scraped(state: &str) -> Option<(String, &'static str, &'static str)> {
    let id = world::id(state);
    if !id.contains("copper") {
        return None;
    }
    if id.contains("waxed_") {
        return Some((state.replacen("waxed_", "", 1), "minecraft:item.axe.wax_off", "minecraft:wax_off"));
    }
    // Vanilla's plain block is `copper_block`, its weathered ones `exposed_copper` and so on.
    if matches!(id, "minecraft:exposed_copper") {
        return Some((state.replacen("exposed_copper", "copper_block", 1), "minecraft:item.axe.scrape", "minecraft:scrape"));
    }
    for (from, to) in [("oxidized_", "weathered_"), ("weathered_", "exposed_"), ("exposed_", "")] {
        if id.contains(from) {
            return Some((state.replacen(from, to, 1), "minecraft:item.axe.scrape", "minecraft:scrape"));
        }
    }
    None
}

/// Sand paper used on a vanilla copper block (the port's own go through `copper::interact`).
pub fn scrape(player: &Player, hand: Hand, held: &ItemStack, at: BlockPos) -> bool {
    if !is_paper(&held.id) {
        return false;
    }
    let s = server::get_block(at);
    if !s.starts_with("minecraft:") {
        return false;
    }
    let Some((to, sound, particle)) = scraped(&s) else { return false };
    if server::set_block(at, &to).is_err() {
        return false;
    }
    // A door's other half goes with it.
    if let Some(half) = world::prop(&s, "half").filter(|_| world::id(&s).ends_with("_door")) {
        let other = BlockPos { y: if half == "lower" { at.y + 1 } else { at.y - 1 }, ..at };
        let o = server::get_block(other);
        if world::id(&o) == world::id(&s) {
            let _ = server::set_block(other, &o.replacen(world::id(&s), world::id(&to), 1));
        }
    }
    server::play_sound(sound, at.center(), 1.0, 1.0, None);
    let _ = server::spawn_particle(particle, at.center(), 8, Vec3::new(0.4, 0.4, 0.4), 0.0, None);
    let _ = server::wear_item(player.id, hand, 1);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scraping() {
        assert_eq!(scraped("minecraft:oxidized_cut_copper").unwrap().0, "minecraft:weathered_cut_copper");
        assert_eq!(scraped("minecraft:exposed_copper").unwrap().0, "minecraft:copper_block");
        assert_eq!(scraped("minecraft:weathered_copper").unwrap().0, "minecraft:exposed_copper");
        assert_eq!(scraped("minecraft:waxed_exposed_copper_door[half=lower]").unwrap().0, "minecraft:exposed_copper_door[half=lower]");
        assert!(scraped("minecraft:copper_block").is_none());
        assert!(scraped("minecraft:stone").is_none());
    }
}
