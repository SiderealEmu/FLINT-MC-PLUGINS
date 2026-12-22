//! Numbers for dimensions that a plugin can save. The number in `Dimension::Other` only holds
//! until the server stops, so a data pack's dimension gets one of the plugin's own, kept with
//! its id in the plugin's storage. Vanilla's three are 0, 1 and 2, as they always were.

use flint_plugin::{Dimension, storage, warn};
use std::cell::RefCell;

/// A data pack's dimension that this plugin has met.
#[derive(Clone, Copy)]
struct Known {
    dimension: Dimension,
    id: &'static str,
    code: u8,
}

thread_local! {
    static KNOWN: RefCell<Vec<Known>> = const { RefCell::new(Vec::new()) };
}

/// For a dimension that is not in the world any more: Flint takes it for the overworld.
const GONE: Dimension = Dimension::Other(u32::MAX);

fn known(is: impl Fn(&Known) -> bool) -> Option<Known> {
    KNOWN.with_borrow(|k| k.iter().find(|k| is(k)).copied())
}

fn key(code: u8) -> String {
    format!("dimension/{code}")
}

/// The lowest number from 3 up that `taken` does not have.
fn free(taken: impl Fn(u8) -> bool) -> Option<u8> {
    (3..=u8::MAX).find(|c| !taken(*c))
}

fn meet(d: Dimension) -> Known {
    if let Some(k) = known(|k| k.dimension == d) {
        return k;
    }
    let id = d.id();
    let saved = (3..=u8::MAX).map_while(|c| Some((c, storage::get(&key(c))?))).find(|(_, v)| *v == id);
    let code = saved.map(|(c, _)| c).unwrap_or_else(|| {
        let code = free(|c| storage::get(&key(c)).is_some()).unwrap_or(u8::MAX);
        if let Err(e) = storage::set(&key(code), &id) {
            warn!("cannot save the number of the dimension {id}: {e}");
        }
        code
    });
    // Kept for good: a world has only a few dimensions.
    let k = Known { dimension: d, id: id.leak(), code };
    KNOWN.with_borrow_mut(|all| all.push(k));
    k
}

/// The number to save for a dimension.
pub fn code(d: Dimension) -> u8 {
    match d {
        Dimension::Overworld => 0,
        Dimension::Nether => 1,
        Dimension::TheEnd => 2,
        d => meet(d).code,
    }
}

/// The dimension with a saved number.
pub fn from_code(code: u8) -> Dimension {
    match code {
        0 => Dimension::Overworld,
        1 => Dimension::Nether,
        2 => Dimension::TheEnd,
        c => known(|k| k.code == c).map(|k| k.dimension).or_else(|| Dimension::named(&storage::get(&key(c))?)).unwrap_or(GONE),
    }
}

/// The id of a dimension: `minecraft:the_nether`, `mypack:moon`.
pub fn id(d: Dimension) -> &'static str {
    match d {
        Dimension::Overworld => "minecraft:overworld",
        Dimension::Nether => "minecraft:the_nether",
        Dimension::TheEnd => "minecraft:the_end",
        d => meet(d).id,
    }
}

/// The lowest and highest y of a block, those of the overworld being `overworld`.
pub fn heights(d: Dimension, overworld: (i32, i32)) -> (i32, i32) {
    match d {
        Dimension::Overworld => overworld,
        Dimension::Nether | Dimension::TheEnd => (0, 255),
        d => d.info().map_or(overworld, |i| (i.lowest, i.highest)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanillas_numbers_stay() {
        for (n, d) in [Dimension::Overworld, Dimension::Nether, Dimension::TheEnd].into_iter().enumerate() {
            assert_eq!(code(d), n as u8);
            assert!(from_code(n as u8) == d);
        }
    }

    #[test]
    fn numbers_are_given_out_once() {
        assert_eq!(free(|_| false), Some(3));
        assert_eq!(free(|c| c < 6), Some(6));
        assert_eq!(free(|_| true), None);
    }
}
