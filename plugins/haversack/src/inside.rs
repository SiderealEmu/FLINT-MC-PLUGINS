//! What is in a pack, and what goes in and out of it by itself.

use crate::packs::{Tier, Upgrade, color_of};
use flint_plugin::ItemInfo;
use flint_plugin::prelude::*;
use flint_plugin::warn;
use std::collections::HashMap;

type Slots = Vec<Option<ItemStack>>;

/// The first place for an upgrade on the upgrades' screen, and in their stash.
pub const FITTED: u32 = 10;
/// The place for a dye there.
pub const DYE: u32 = 16;

pub fn things(number: &str) -> String {
    format!("pack-{number}")
}

pub fn kit(number: &str) -> String {
    format!("kit-{number}")
}

/// The pack on somebody's back.
pub fn back(uuid: &str) -> String {
    format!("worn-{uuid}")
}

pub fn slots(stash: &str, many: u32) -> Slots {
    let mut all = vec![None; many as usize];
    for MenuItem { slot, item } in stash::items(stash).unwrap_or_default() {
        if let Some(s) = all.get_mut(slot as usize) {
            *s = Some(item);
        }
    }
    all
}

/// A pack that is there to look into: on somebody's back or in their hand.
#[derive(Clone, Debug)]
pub struct Pack {
    pub item: ItemStack,
    pub tier: Tier,
    pub number: String,
    pub fitted: Vec<Upgrade>,
    /// The cloth's color, by its dye.
    pub color: Option<&'static str>,
}

impl Pack {
    pub fn read(item: ItemStack) -> Option<Pack> {
        let (tier, number) = (Tier::of(&item.id)?, crate::packs::number(&item)?);
        let mut p = Pack { item, tier, number, fitted: Vec::new(), color: None };
        p.look_at_kit();
        Some(p)
    }

    pub fn look_at_kit(&mut self) {
        let kit = slots(&kit(&self.number), 27);
        let places = FITTED..FITTED + self.tier.places();
        self.fitted = places.filter_map(|s| Upgrade::of(&kit[s as usize].as_ref()?.id)).collect();
        self.color = kit[DYE as usize].as_ref().and_then(|d| color_of(&d.id));
    }

    pub fn has(&self, u: Upgrade) -> bool {
        self.fitted.contains(&u)
    }

    pub fn slots(&self) -> Slots {
        slots(&things(&self.number), self.tier.slots())
    }

    /// Whether there is some of this in it already.
    pub fn knows(&self, item: &ItemStack) -> bool {
        self.slots().iter().flatten().any(|i| i.id == item.id)
    }

    /// Whether all of this stack would go in.
    pub fn fits(&self, item: &ItemStack, most: u32) -> bool {
        let one = alike(item);
        let room: u32 = self.slots().iter().map(|s| s.as_ref().map_or(most, |i| if alike(i) == one { most.saturating_sub(i.count.into()) } else { 0 })).sum();
        room >= item.count.into()
    }

    /// Puts something in, and returns what found no place.
    pub fn add(&self, item: &ItemStack) -> Option<ItemStack> {
        stash::add(&things(&self.number), self.tier.slots(), item).unwrap_or_else(|e| {
            warn!("nothing goes into pack {}: {e}", self.number);
            Some(item.clone())
        })
    }

    /// Takes out what is to follow something that was used up: the same again, or for a worn out
    /// tool another one like it, the most worn first.
    pub fn another(&self, was: &ItemStack) -> Option<ItemStack> {
        let all = self.slots();
        let like = alike(was);
        let same = all.iter().position(|s| s.as_ref().is_some_and(|i| alike(i) == like));
        let tools = || all.iter().enumerate().filter_map(|(n, s)| s.as_ref().filter(|i| i.id == was.id).map(|i| (n, i.damage))).max_by_key(|t| t.1).map(|t| t.0);
        let slot = same.or_else(tools)?;
        let item = all[slot].clone()?;
        stash::set(&things(&self.number), slot as u32, None).ok()?;
        Some(item)
    }

    /// Takes one thing to eat out of it, for somebody who lacks so much hunger, and says what it gives.
    /// What fits best goes first, so that nothing is wasted.
    pub fn meal(&self, menu: &Meals, lacks: u8) -> Option<(u8, f32)> {
        let all = self.slots();
        let eats = |s: &Option<ItemStack>| s.as_ref().and_then(|i| menu.0.get(&i.id)).copied().filter(|m| m.0 <= lacks);
        let (slot, meal) = all.iter().enumerate().filter_map(|(n, s)| Some((n, eats(s)?))).max_by_key(|(_, m)| m.0)?;
        let mut item = all[slot].clone()?;
        item.count -= 1;
        stash::set(&things(&self.number), slot as u32, Some(&item).filter(|i| i.count > 0)).ok()?;
        Some(meal)
    }
}

/// A stack but for how many there are.
pub fn alike(item: &ItemStack) -> ItemStack {
    ItemStack { count: 1, ..item.clone() }
}

/// How many of each item fit in a slot.
pub struct Stacks(HashMap<String, u8>);

impl Stacks {
    pub fn new(items: &[ItemInfo]) -> Stacks {
        Stacks(items.iter().map(|i| (i.id.clone(), i.max_stack)).collect())
    }

    /// (An item that says so itself is left as it is.)
    pub fn most(&self, item: &ItemStack) -> u32 {
        let own = item.components.as_ref().is_some_and(|c| c.contains("max_stack_size"));
        self.0.get(&item.id).filter(|_| !own).copied().unwrap_or(item.count).into()
    }
}

/// What a lunch box serves: the hunger and the saturation that each food gives.
pub struct Meals(HashMap<String, (u8, f32)>);

impl Meals {
    pub fn new(items: &[ItemInfo]) -> Meals {
        // What does more than fill, for good or ill, and what leaves a bowl behind is left to the player.
        const NOT: [&str; 11] =
            ["golden_apple", "rotten_flesh", "spider_eye", "poisonous_potato", "pufferfish", "chorus_fruit", "chicken", "stew", "soup", "bottle", "bowl"];
        let plain = |i: &ItemInfo| i.max_stack > 1 && (i.id == "minecraft:cooked_chicken" || !NOT.iter().any(|n| i.id.contains(n)));
        Meals(items.iter().filter(|i| plain(i)).filter_map(|i| Some((i.id.clone(), i.food.as_ref()?))).map(|(id, f)| (id, (f.nutrition, f.saturation))).collect())
    }
}

/// How much saturation goes with a meal when the game gives it: `hunger` first, and then an effect that
/// gives as much hunger as it says and twice that in saturation.
pub fn served((nutrition, saturation): (u8, f32)) -> (u8, u8) {
    let effect = ((saturation / 2.0).round() as u8).min(nutrition);
    (nutrition - effect, effect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meals() {
        let food = |id: &str, max_stack, nutrition, saturation| ItemInfo { id: id.into(), name: String::new(), max_stack, tab: None, food: Some(ItemFood { nutrition, saturation, always_edible: false }) };
        let all = [
            food("minecraft:bread", 64, 5, 6.0),
            food("minecraft:chicken", 64, 2, 1.2),
            food("minecraft:cooked_chicken", 64, 6, 7.2),
            food("minecraft:enchanted_golden_apple", 64, 4, 9.6),
            food("minecraft:rabbit_stew", 1, 10, 12.0),
            food("minecraft:golden_carrot", 64, 6, 14.4),
        ];
        let mut ids: Vec<_> = Meals::new(&all).0.into_keys().collect();
        ids.sort();
        assert_eq!(ids, ["minecraft:bread", "minecraft:cooked_chicken", "minecraft:golden_carrot"]);
        assert_eq!((served((5, 6.0)), served((6, 14.4)), served((1, 0.2))), ((2, 3), (0, 6), (1, 0)));
    }
}
