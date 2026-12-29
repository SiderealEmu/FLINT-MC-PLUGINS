//! Which item goes where: the order of the creative inventory, with stacks that belong together joined.

use flint_plugin::{ItemInfo, ItemStack};
use std::collections::HashMap;

type Slots = Vec<Option<ItemStack>>;

/// Every item's place in the order, and how many fit in a slot.
pub struct Order(HashMap<String, (usize, u8)>);

impl Order {
    /// From what the server lists: blocks, then tools, food and so on, and the plugins' own things last.
    pub fn new(items: Vec<ItemInfo>) -> Order {
        Order(items.into_iter().enumerate().map(|(n, i)| (i.id, (n, i.max_stack))).collect())
    }

    /// How many of it fit in a slot. An item that says so itself, or that nobody knows, is left as it is.
    fn most(&self, item: &ItemStack) -> u8 {
        let own = item.components.as_ref().is_some_and(|c| c.contains("max_stack_size"));
        self.0.get(&item.id).filter(|_| !own).map_or(item.count, |i| i.1.max(item.count))
    }

    /// The same things in order, from the first slot on, with the empty slots at the end.
    pub fn sorted(&self, slots: &[Option<ItemStack>]) -> Slots {
        let mut all: Vec<ItemStack> = slots.iter().flatten().cloned().collect();
        all.sort_by_cached_key(|i| {
            let place = self.0.get(&i.id).map_or(usize::MAX, |p| p.0);
            // (What two of a kind differ in: their names, enchantments, contents.)
            let rest = format!("{:?}", one(i));
            (place, i.id.clone(), i.damage, rest, std::cmp::Reverse(i.count))
        });
        let mut out: Vec<ItemStack> = Vec::with_capacity(all.len());
        for mut item in all {
            let most = self.most(&item);
            if let Some(last) = out.last_mut().filter(|l| l.count < most && one(l) == one(&item)) {
                let goes = item.count.min(most - last.count);
                last.count += goes;
                item.count -= goes;
            }
            if item.count > 0 {
                out.push(item);
            }
        }
        let mut out: Slots = out.into_iter().map(Some).collect();
        out.resize(slots.len(), None);
        out
    }
}

fn one(item: &ItemStack) -> ItemStack {
    ItemStack { count: 1, ..item.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order() -> Order {
        let known = [("minecraft:stone", 64), ("minecraft:oak_log", 64), ("minecraft:iron_sword", 1), ("minecraft:ender_pearl", 16), ("gems:ruby", 64)];
        Order::new(known.map(|(id, max_stack)| ItemInfo { id: id.into(), name: String::new(), max_stack, tab: None, food: None }).into())
    }

    fn slots(text: &str) -> Slots {
        let read = |s: &str| {
            let (n, id) = s.split_once(' ')?;
            Some(ItemStack::new(id, n.parse().unwrap()))
        };
        text.split(", ").map(read).collect()
    }

    fn told(slots: &[Option<ItemStack>]) -> String {
        slots.iter().map(|s| s.as_ref().map_or("-".into(), |i| format!("{} {}", i.count, i.id))).collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn things_go_in_the_games_order_with_stacks_joined() {
        let messy = slots("-, 3 gems:ruby, 40 minecraft:stone, -, 1 minecraft:oak_log, 30 minecraft:stone, 1 minecraft:iron_sword, 1 minecraft:iron_sword");
        let want = "64 minecraft:stone, 6 minecraft:stone, 1 minecraft:oak_log, 1 minecraft:iron_sword, 1 minecraft:iron_sword, 3 gems:ruby, -, -";
        let tidy = order().sorted(&messy);
        assert_eq!(told(&tidy), want);
        assert_eq!(order().sorted(&tidy), tidy, "sorting again changes nothing");
    }

    #[test]
    fn small_stacks_stay_small() {
        assert_eq!(told(&order().sorted(&slots("10 minecraft:ender_pearl, 10 minecraft:ender_pearl, 1 minecraft:ender_pearl"))), "16 minecraft:ender_pearl, 5 minecraft:ender_pearl, -");
    }

    #[test]
    fn what_differs_is_not_joined() {
        let named = ItemStack::new("minecraft:stone", 5).named("Rosetta");
        let own = ItemStack::new("minecraft:stone", 5).components(r#"{"minecraft:max_stack_size":10}"#);
        let odd = ItemStack::new("gone:thing", 2);
        let messy = [odd.clone(), named.clone(), ItemStack::new("minecraft:stone", 5), own.clone(), odd.clone(), own.clone(), named.clone()].map(Some);
        let tidy: Vec<ItemStack> = order().sorted(&messy).into_iter().flatten().collect();
        let count = |like: &ItemStack| tidy.iter().filter(|i| one(i) == one(like)).map(|i| i.count).collect::<Vec<_>>();
        assert_eq!((count(&named), count(&own), count(&odd)), (vec![10], vec![5, 5], vec![2, 2]));
        assert_eq!(count(&ItemStack::new("minecraft:stone", 1)), [5]);
        assert_eq!(tidy.last(), Some(&odd), "what nobody knows comes last");
    }

    #[test]
    fn nothing_is_lost() {
        let ids = ["minecraft:stone", "minecraft:oak_log", "minecraft:iron_sword", "minecraft:ender_pearl", "gems:ruby", "gone:thing"];
        let mut dice = 12345u32;
        for _ in 0..200 {
            let mut roll = |n: u32| {
                dice = dice.wrapping_mul(1103515245).wrapping_add(12345);
                dice / 65536 % n
            };
            let messy: Slots = (0..27)
                .map(|_| {
                    let id = ids[roll(6) as usize];
                    let most = [64, 64, 1, 16, 64, 64][ids.iter().position(|i| *i == id).unwrap()];
                    (roll(3) > 0).then(|| ItemStack::new(id, 1 + roll(most) as u8))
                })
                .collect();
            let tidy = order().sorted(&messy);
            let sum = |s: &Slots, id: &str| s.iter().flatten().filter(|i| i.id == id).map(|i| i.count as u32).sum::<u32>();
            assert_eq!(tidy.len(), 27);
            for id in ids {
                assert_eq!(sum(&messy, id), sum(&tidy, id), "{id}");
            }
        }
    }
}
