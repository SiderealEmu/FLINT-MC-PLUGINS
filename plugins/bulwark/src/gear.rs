//! What there is to show of a player.

use flint_plugin::ItemStack;

/// The places of `server::inventory` for what is worn, head first, as one sees them on a body.
const WORN: [usize; 4] = [39, 38, 37, 36];
const OFF_HAND: usize = 40;
const ARROWS: [&str; 3] = ["minecraft:arrow", "minecraft:spectral_arrow", "minecraft:tipped_arrow"];

/// What a thing says below its picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Says {
    /// It never wears out.
    Nothing,
    /// How many uses are left, of how many.
    Left(u32, u32),
    /// How many there are of it.
    Count(u32),
}

/// A thing to show.
#[derive(Clone, PartialEq, Debug)]
pub struct Thing {
    pub item: ItemStack,
    /// Worn, and not in a hand.
    pub worn: bool,
    pub says: Says,
}

/// `lasts`: how many uses a thing has when it is new, if it wears out.
fn says(item: &ItemStack, lasts: &mut dyn FnMut(&ItemStack) -> Option<u32>) -> Says {
    lasts(item).map_or(Says::Nothing, |all| Says::Left(all.saturating_sub(item.damage), all))
}

fn shoots(item: &ItemStack) -> bool {
    ["minecraft:bow", "minecraft:crossbow"].contains(&item.id.as_str())
}

/// What a player wears, and with `hands` what they hold if it wears out. `all`: all they have with them, as
/// `server::inventory` says it, and `held` what is in their main hand.
pub fn of(all: &[Option<ItemStack>], held: Option<&ItemStack>, hands: bool, lasts: &mut dyn FnMut(&ItemStack) -> Option<u32>) -> Vec<Thing> {
    let at = |i: usize| all.get(i).and_then(Option::as_ref);
    let mut out: Vec<Thing> = WORN.iter().filter_map(|i| at(*i)).map(|i| Thing { item: i.clone(), worn: true, says: says(i, lasts) }).collect();
    if !hands {
        return out;
    }
    let held = [held, at(OFF_HAND)];
    for i in held.into_iter().flatten() {
        let says = says(i, lasts);
        if says != Says::Nothing {
            out.push(Thing { item: i.clone(), worn: false, says });
        }
    }
    if held.into_iter().flatten().any(shoots) {
        let arrows: Vec<&ItemStack> = all.iter().flatten().filter(|i| ARROWS.contains(&i.id.as_str())).collect();
        let n = arrows.iter().map(|a| a.count as u32).sum();
        // (The kind they have; the plain one's picture if they have none left.)
        let item = arrows.first().map_or_else(|| ItemStack::new(ARROWS[0], 1), |a| ItemStack::clone(a));
        out.push(Thing { item: ItemStack { count: 1, ..item }, worn: false, says: Says::Count(n) });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(hands: bool, held: [Option<ItemStack>; 2], carried: Vec<Option<ItemStack>>) -> Vec<(String, Says)> {
        let worn = |id: &str, damage| Some(ItemStack { damage, ..ItemStack::new(id, 1) });
        let [main, off] = held;
        let mut all = vec![None; 36];
        all.iter_mut().zip(carried).for_each(|(to, item)| *to = item);
        all.extend([worn("minecraft:iron_boots", 200), None, worn("regalia:gale_chestplate", 10), worn("create:goggles", 0), off]);
        let mut lasts = |i: &ItemStack| match i.id.as_str() {
            "minecraft:iron_boots" => Some(195),
            "regalia:gale_chestplate" => Some(400),
            "minecraft:bow" => Some(384),
            _ => None,
        };
        of(&all, main.as_ref(), hands, &mut lasts).into_iter().map(|t| (t.item.id, t.says)).collect()
    }

    #[test]
    fn what_is_worn_comes_from_head_to_feet() {
        let got = all(false, [Some(ItemStack::new("minecraft:bow", 1)), None], vec![]);
        assert_eq!(got, [("create:goggles".into(), Says::Nothing), ("regalia:gale_chestplate".into(), Says::Left(390, 400)), ("minecraft:iron_boots".into(), Says::Left(0, 195))]);
    }

    #[test]
    fn hands_show_what_wears_out_and_a_bow_its_arrows() {
        let (bow, bread) = (Some(ItemStack::new("minecraft:bow", 1)), Some(ItemStack::new("minecraft:bread", 9)));
        assert_eq!(all(true, [bread.clone(), None], vec![]).len(), 3, "bread does not wear out");
        let carried = vec![bread, None, Some(ItemStack::new("minecraft:spectral_arrow", 12)), Some(ItemStack::new("minecraft:arrow", 64))];
        let got = all(true, [None, bow.clone()], carried);
        assert_eq!(got[3..], [("minecraft:bow".into(), Says::Left(384, 384)), ("minecraft:spectral_arrow".into(), Says::Count(76))]);
        assert_eq!(all(true, [bow, None], vec![])[4], ("minecraft:arrow".into(), Says::Count(0)));
    }
}
