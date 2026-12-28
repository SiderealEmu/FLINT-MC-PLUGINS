//! The move that sorts: a whole stack is picked up and put straight back where it was.

use flint_plugin::prelude::*;

/// How long the stack may be in the air, in ticks.
pub const SOON: u64 = 25;

/// What is sorted: what the stack lies in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    Inventory,
    /// The chest whose screen is open.
    Chest,
}

/// A stack that was picked up.
#[derive(Debug, Clone, PartialEq)]
pub struct Lifted {
    slot: ScreenSlot,
    item: ItemStack,
    at: u64,
}

/// The slot a whole stack leaves for the pointer (`true`), or comes back to from there (`false`).
fn whole(changes: &[SlotChange]) -> Option<(ScreenSlot, &ItemStack, bool)> {
    let [a, b] = changes else { return None };
    let (slot, pointer) = match (a.slot, b.slot) {
        (_, ScreenSlot::Cursor) => (a, b),
        (ScreenSlot::Cursor, _) => (b, a),
        _ => return None,
    };
    match (&slot.before, &slot.after, &pointer.before, &pointer.after) {
        (Some(x), None, None, Some(y)) if x == y => Some((slot.slot, x, true)),
        (None, Some(x), Some(y), None) if x == y => Some((slot.slot, x, false)),
        _ => None,
    }
}

/// Something was moved. Says what to sort if that was the second half of the move.
pub fn moved(lifted: &mut Option<Lifted>, changes: &[SlotChange], now: u64) -> Option<What> {
    let before = lifted.take();
    let (slot, item, up) = whole(changes)?;
    if up {
        *lifted = Some(Lifted { slot, item: item.clone(), at: now });
        return None;
    }
    before.filter(|l| l.slot == slot && l.item == *item && now.saturating_sub(l.at) <= SOON)?;
    match slot {
        ScreenSlot::Inventory(0..=35) => Some(What::Inventory),
        ScreenSlot::Screen(_) => Some(What::Chest),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(slot: ScreenSlot, before: u8, after: u8) -> SlotChange {
        let stack = |n: u8| (n > 0).then(|| ItemStack::new("minecraft:stone", n));
        SlotChange { slot, before: stack(before), after: stack(after) }
    }

    fn play(moves: &[(u64, ScreenSlot, [u8; 4])]) -> Vec<Option<What>> {
        let mut lifted = None;
        moves.iter().map(|&(at, slot, [a, b, c, d])| moved(&mut lifted, &[change(slot, a, b), change(ScreenSlot::Cursor, c, d)], at)).collect()
    }

    #[test]
    fn up_and_straight_back_sorts() {
        let (mine, chest) = (ScreenSlot::Inventory(12), ScreenSlot::Screen(3));
        assert_eq!(play(&[(0, mine, [9, 0, 0, 9]), (10, mine, [0, 9, 9, 0])]), [None, Some(What::Inventory)]);
        assert_eq!(play(&[(0, chest, [9, 0, 0, 9]), (10, chest, [0, 9, 9, 0])]), [None, Some(What::Chest)]);
    }

    #[test]
    fn other_moves_do_not() {
        let (a, b) = (ScreenSlot::Inventory(12), ScreenSlot::Inventory(13));
        let up = (0, a, [9, 0, 0, 9]);
        for (why, back) in [
            ("too late", (SOON + 1, a, [0, 9, 9, 0])),
            ("somewhere else", (5, b, [0, 9, 9, 0])),
            ("only some of it", (5, a, [0, 1, 9, 8])),
            ("onto others", (5, a, [2, 11, 9, 0])),
        ] {
            assert_eq!(play(&[up, back]), [None, None], "{why}");
        }
        assert_eq!(play(&[(0, a, [9, 4, 0, 5]), (5, a, [4, 9, 5, 0])]), [None, None], "half a stack");
        assert_eq!(play(&[up, (3, b, [0, 9, 9, 0]), (6, a, [0, 9, 9, 0])]), [None; 3], "with another move between");
    }
}
