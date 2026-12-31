//! Repair, Salvage and Smelting.
//!
//! The game does not tell plugins about furnaces, so the ones players open are looked at
//! twice a second: what came out since is what was smelted.

use crate::brewing::Stand;
use crate::data::{Perk, Skill, grow};
use crate::items::{base, durability, made, title};
use crate::plugin::Skills;
use crate::util::{drop_at, hand_slot, number_in, same_pos, sound};
use crate::xp;
use flint_plugin::prelude::*;

/// A furnace someone opened: what it smelts teaches them.
struct Furnace {
    at: BlockPos,
    owner: i32,
    input: u32,
    output: (String, u32),
    cooking: f64,
    lit: f64,
}

#[derive(Default)]
pub struct State {
    furnaces: Vec<Furnace>,
    pub stands: Vec<Stand>,
}

/// Furnaces and stands watched for one player at once; the oldest is let go for a new one.
const WATCHED: usize = 32;

/// The chance (0 to 1) to keep an enchantment, and that it does not get weaker, by rank of
/// Arcane Forging or Arcane Salvage.
pub fn arcane(rank: usize) -> (f32, f32) {
    match rank {
        0 => (0.0, 0.0),
        r => (0.1 + 0.9 * r as f32 / 8.0, 0.25 + 0.75 * (r as f32 - 1.0) / 7.0),
    }
}

/// The largest part of its materials salvage gives back, by rank of Scrap Collector.
pub fn scrap(rank: usize) -> f32 {
    if rank == 0 { 0.0 } else { 0.3 + 0.7 * rank as f32 / 8.0 }
}

/// How much more each material repairs at `level`.
pub fn mastery(level: f32) -> f32 {
    1.0 + grow(level, 100.0, 2.0)
}

impl Skills {
    /// Right-clicks on the repair and salvage blocks, and opening furnaces and stands. True
    /// when the click is used up.
    pub fn crafting_click(&mut self, p: &Player, item: Option<&ItemStack>, at: BlockPos, state: &str) -> bool {
        let b = base(state);
        if matches!(b, "furnace" | "blast_furnace" | "smoker") {
            if self.may(p.id, Skill::Smelting) && !(p.sneaking && item.is_some()) {
                self.watch_furnace(p, at);
            }
            return false;
        }
        if b == "brewing_stand" {
            if self.may(p.id, Skill::Alchemy) && !(p.sneaking && item.is_some()) {
                self.watch_stand(p, at);
            }
            return false;
        }
        let Some(item) = item else { return false };
        // Sneaking places blocks and does everything else as always.
        if p.sneaking || made(&item.id).is_none() {
            return false;
        }
        if b == base(&self.cfg.repair_block) && self.may(p.id, Skill::Repair) {
            self.repair(p, item.clone());
            return true;
        }
        if b == base(&self.cfg.salvage_block) && self.may(p.id, Skill::Salvage) {
            self.salvage(p, item.clone(), at);
            return true;
        }
        false
    }

    /// Asks once more before something is lost. True on the second click.
    fn sure(&mut self, p: &Player, what: &str, warning: &str) -> bool {
        let now = self.now;
        let Some(o) = self.players.get_mut(&p.id) else { return false };
        if o.salvage.take().is_some_and(|(w, until)| w == what && until > now) {
            return true;
        }
        o.salvage = Some((what.to_string(), now + 80));
        p.send_message(warning);
        false
    }

    // ----- Repair -----

    fn repair(&mut self, p: &Player, mut item: ItemStack) {
        let (Some(m), Some(max)) = (made(&item.id), durability(&item.id)) else { return };
        if item.damage == 0 {
            p.send_action_bar("§7This item is already at full durability.");
            return;
        }
        let Some(slot) = hand_slot(p, &item) else { return };
        let inv = server::inventory(p.id);
        let Some(mat) = m.of.iter().find(|w| inv.iter().flatten().any(|s| base(&s.id) == **w && s.name.is_none() && s.enchantments.is_empty())) else {
            p.send_message(&format!("§cYou need {} to repair this.", title(m.of[0]).to_lowercase()));
            return;
        };
        let forging = self.rank(p.id, Perk::ArcaneForging);
        let (keep, whole) = arcane(forging);
        if self.cfg.lose_enchantments && !item.enchantments.is_empty() && keep < 1.0 {
            let warning = format!("§eRepairing may cost enchantments: each stays with a chance of §f{:.0}%§e. Click again to go ahead.", keep * 100.0);
            if !self.sure(p, &format!("repair {}", item.id), &warning) {
                return;
            }
        }
        if server::take_item(p.id, &format!("minecraft:{mat}"), 1) == 0 {
            return;
        }
        let level = self.level(p.id, Skill::Repair);
        let mut fix = max as f32 / m.count as f32 * mastery(level);
        let great = self.roll(p.id, Perk::SuperRepair);
        if great {
            fix *= 2.0;
        }
        let fixed = (fix.ceil() as u32).min(item.damage);
        item.damage -= fixed;
        if self.cfg.lose_enchantments && !item.enchantments.is_empty() {
            let before = item.enchantments.len();
            let mut weaker = false;
            let mut kept = Vec::new();
            for mut e in std::mem::take(&mut item.enchantments) {
                if !self.rng.hits(keep) {
                    continue;
                }
                if e.level > 1 && !self.rng.hits(whole) {
                    e.level -= 1;
                    weaker = true;
                }
                kept.push(e);
            }
            p.send_message(match (kept.len(), weaker) {
                (n, false) if n == before => "§aAll enchantments preserved.",
                (0, _) => "§cAll enchantments were lost.",
                (n, _) if n < before => "§eSome enchantments were lost.",
                _ => "§eSome enchantments lost a level.",
            });
            item.enchantments = kept;
        }
        if let Err(e) = server::set_slot(p.id, slot, Some(&item)) {
            flint_plugin::warn!("cannot give a repaired item back: {e}");
            let _ = p.give(&format!("minecraft:{mat}"), 1);
            return;
        }
        if great {
            p.send_message("§aSuper Repair!");
        }
        sound(p, "minecraft:block.anvil.use", 0.5, 1.3);
        self.earn(p, Skill::Repair, m.worth * fixed as f64 / max as f64);
    }

    // ----- Salvage -----

    fn salvage(&mut self, p: &Player, item: ItemStack, at: BlockPos) {
        let (Some(m), Some(max)) = (made(&item.id), durability(&item.id)) else { return };
        let level = self.level(p.id, Skill::Salvage);
        if level < m.salvage_at as f32 {
            p.send_message(&format!("§cYou need Salvage level {} to take this apart.", self.cfg.shown(m.salvage_at)));
            return;
        }
        let rank = self.rank(p.id, Perk::ScrapCollector);
        let left = 1.0 - item.damage as f32 / max as f32;
        // Netherite gear gives its one ingot back, never the four it takes to repair it.
        let whole = if m.of[0] == "netherite_ingot" { 1 } else { m.count };
        let best = (whole as f32 * left * scrap(rank).max(if whole == 1 { 1.0 } else { 0.0 })).floor() as u32;
        if best == 0 {
            p.send_message("§cIt is too worn: nothing useful would be left.");
            return;
        }
        let warning = format!("§eClick again to take your {} apart. It is gone for good.", title(&item.id).to_lowercase());
        if !self.sure(p, &format!("salvage {}", item.id), &warning) {
            return;
        }
        let Some(slot) = hand_slot(p, &item) else { return };
        if server::set_slot(p.id, slot, None).is_err() {
            return;
        }
        let top = at.offset(0, 1, 0);
        let got = self.rng.range(1.max(best / 2), best);
        drop_at(top, m.of[0], got as u8);
        let (keep, full) = arcane(self.rank(p.id, Perk::ArcaneSalvage));
        let mut book = Vec::new();
        for e in &item.enchantments {
            if self.rng.hits(keep) {
                let l = if e.level > 1 && !self.rng.hits(full) { e.level - 1 } else { e.level };
                book.push(format!("\"{}\":{l}", e.id));
            }
        }
        if !book.is_empty() {
            let b = ItemStack::new("minecraft:enchanted_book", 1).components(&format!("{{\"minecraft:stored_enchantments\":{{{}}}}}", book.join(",")));
            let _ = server::drop_item(&b, top.center());
            p.send_message("§aExtracted enchantments into a book.");
        } else if !item.enchantments.is_empty() {
            p.send_message("§7Failed to extract enchantments.");
        }
        sound(p, "minecraft:entity.item.break", 0.8, 1.0);
        self.earn(p, Skill::Salvage, m.worth * left as f64 * got as f64 / m.count as f64);
    }

    // ----- Smelting -----

    fn watch_furnace(&mut self, p: &Player, at: BlockPos) {
        let list = &mut self.crafting.furnaces;
        if let Some(f) = list.iter_mut().find(|f| same_pos(f.at, at)) {
            f.owner = p.id;
            return;
        }
        if list.iter().filter(|f| f.owner == p.id).count() >= WATCHED {
            if let Some(i) = list.iter().position(|f| f.owner == p.id) {
                list.remove(i);
            }
        }
        if let Some(f) = Furnace::look(at, p.id) {
            list.push(f);
        }
    }

    pub fn crafting_tick(&mut self) {
        self.stands_tick();
        let mut list = std::mem::take(&mut self.crafting.furnaces);
        list.retain_mut(|f| {
            let Some(p) = server::get_player(f.owner).filter(|_| self.players.contains_key(&f.owner)) else { return false };
            // Out of play it stands still: what it holds is the same when it is back.
            if !server::is_loaded(f.at) {
                return true;
            }
            let Some(now) = Furnace::look(f.at, f.owner) else { return false };
            self.smelted(&p, f, &now);
            // The fuel may have been stretched, or a second item put out.
            if let Some(after) = Furnace::look(f.at, f.owner) {
                let last = if after.output.1 == 0 { std::mem::take(&mut f.output.0) } else { after.output.0.clone() };
                *f = after;
                f.output.0 = last;
            }
            true
        });
        self.crafting.furnaces = list;
    }

    fn smelted(&mut self, p: &Player, was: &Furnace, now: &Furnace) {
        let mult = 1.0 + self.rank(p.id, Perk::FuelEfficiency) as f64;
        if mult > 1.0 && now.lit > was.lit + 1.0 {
            // New fuel went in: it burns longer. (The game's own window counts to 32767.)
            let lit = (now.lit * mult).min(32000.0) as i32;
            let _ = server::merge_block_data(now.at, &format!("{{lit_time_remaining:{lit},lit_total_time:{lit}}}"));
        }
        let more = if now.output.0 == was.output.0 || was.output.1 == 0 { now.output.1.saturating_sub(was.output.1) } else { 0 };
        let used = was.input.saturating_sub(now.input);
        // A hopper below may have taken the result already: then what went in counts.
        let drained = used > more && was.cooking > 0.0 && base(&server::get_block(now.at.offset(0, -1, 0))) == "hopper";
        let done = if drained { used.min(2) } else { more };
        let result = if now.output.1 > 0 { &now.output.0 } else { &was.output.0 };
        if done > 0 {
            self.earn(p, Skill::Smelting, xp::smelting(result) * done as f64);
            let mut extra = 0;
            for _ in 0..done {
                extra += self.roll(p.id, Perk::SecondSmelt) as u32;
            }
            if extra > 0 && now.output.1 > 0 {
                if let Some(Some(mut out)) = server::container(now.at).and_then(|c| c.into_iter().nth(2)) {
                    out.count = (out.count as u32 + extra).min(64) as u8;
                    let _ = server::set_container_slot(now.at, 2, Some(&out));
                }
            }
        }
        // Understanding the Art: more experience when the owner takes the result out.
        let taken = if now.output.1 < was.output.1 { was.output.1 - now.output.1 } else { 0 };
        let art = self.rank(p.id, Perk::UnderstandingTheArt);
        if taken > 0 && art > 0 && p.location.dimension == now.at.dimension && p.location.distance(&now.at.center()) < 8.0 {
            let each = match base(&was.output.0) {
                "gold_ingot" | "diamond" | "emerald" => 1.0,
                "iron_ingot" | "copper_ingot" | "redstone" => 0.7,
                "netherite_scrap" => 2.0,
                "stone" | "glass" | "smooth_stone" => 0.1,
                _ => 0.35,
            };
            // Half as much again for each rank.
            let points = each * taken as f32 * art as f32 * 0.5;
            let whole = points as i32 + self.rng.hits(points.fract()) as i32;
            if whole > 0 {
                server::give_experience(p.id, whole);
            }
        }
    }
}

impl Furnace {
    fn look(at: BlockPos, owner: i32) -> Option<Furnace> {
        let slots = server::container(at)?;
        if slots.len() != 3 {
            return None;
        }
        let data = server::block_data(at)?;
        let count = |i: usize| slots[i].as_ref().map_or(0, |s| s.count as u32);
        Some(Furnace {
            at,
            owner,
            input: count(0),
            output: (slots[2].as_ref().map(|s| s.id.clone()).unwrap_or_default(), count(2)),
            cooking: number_in(&data, "cooking_time_spent").unwrap_or(0.0),
            lit: number_in(&data, "lit_time_remaining").unwrap_or(0.0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_help() {
        assert_eq!(arcane(0), (0.0, 0.0));
        assert_eq!(arcane(8), (1.0, 1.0));
        assert_eq!((scrap(0), scrap(8)), (0.0, 1.0));
        for r in 0..8 {
            assert!(arcane(r).0 < arcane(r + 1).0 && scrap(r) < scrap(r + 1));
        }
        assert_eq!((mastery(0.0), mastery(100.0), mastery(500.0)), (1.0, 3.0, 3.0));
    }
}
