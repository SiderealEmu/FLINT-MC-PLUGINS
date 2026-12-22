//! What several of these plugins need alike. Not a plugin itself.

use flint_plugin::{Dimension, server};
use std::sync::OnceLock;

/// What is known of a dimension that a data pack adds. They stay the same until the server
/// stops, so this is asked for once.
struct Other {
    dimension: Dimension,
    code: u8,
    id: String,
    name: String,
}

fn others() -> &'static [Other] {
    static ALL: OnceLock<Vec<Other>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<_> = server::dimensions().into_iter().filter(|d| matches!(d.dimension, Dimension::Other(_))).collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        let codes = codes(all.iter().map(|d| d.id.as_str()));
        all.into_iter().zip(codes).map(|(d, code)| Other { dimension: d.dimension, code, name: title(&d.id), id: d.id }).collect()
    })
}

fn other(d: Dimension) -> Option<&'static Other> {
    others().iter().find(|o| o.dimension == d)
}

/// Numbers from 3 up made from the ids themselves, so that a dimension keeps its number when
/// data packs come and go. The rare second one with the same number takes the next.
fn codes<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<u8> {
    let mut out = Vec::new();
    for id in ids {
        let hash = id.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
        let mut code = 3 + (hash % 253) as u8;
        while out.contains(&code) && out.len() < 253 {
            code = code.checked_add(1).unwrap_or(3);
        }
        out.push(code);
    }
    out
}

/// The number to write down for a dimension: 0 the overworld, 1 the Nether, 2 the End, more
/// for those of data packs. (The number in `Dimension::Other` can change with every start.)
pub fn dimension_code(d: Dimension) -> u8 {
    match d {
        Dimension::Overworld => 0,
        Dimension::Nether => 1,
        Dimension::TheEnd => 2,
        Dimension::Other(_) => other(d).map_or(0, |o| o.code),
    }
}

/// The dimension of a number. One whose data pack is gone counts as the overworld, as
/// everywhere in Flint.
pub fn dimension_from(code: u8) -> Dimension {
    match code {
        0 => Dimension::Overworld,
        1 => Dimension::Nether,
        2 => Dimension::TheEnd,
        _ => others().iter().find(|o| o.code == code).map_or(Dimension::Overworld, |o| o.dimension),
    }
}

/// The lowest and the highest y a block can have in a dimension.
pub fn height(d: Dimension) -> (i32, i32) {
    static ALL: OnceLock<Vec<(Dimension, i32, i32)>> = OnceLock::new();
    let all = ALL.get_or_init(|| server::dimensions().into_iter().map(|d| (d.dimension, d.lowest, d.highest)).collect());
    all.iter().find(|h| h.0 == d).map_or((-64, 319), |h| (h.1, h.2))
}

/// Its id without `minecraft:`: `the_nether`, `mypack:lost_moon`.
pub fn dimension_key(d: Dimension) -> &'static str {
    match d {
        Dimension::Overworld => "overworld",
        Dimension::Nether => "the_nether",
        Dimension::TheEnd => "the_end",
        Dimension::Other(_) => other(d).map_or("overworld", |o| &o.id),
    }
}

/// Its name to read: "the Nether", "Lost Moon".
pub fn dimension_name(d: Dimension) -> &'static str {
    match d {
        Dimension::Overworld => "the Overworld",
        Dimension::Nether => "the Nether",
        Dimension::TheEnd => "the End",
        Dimension::Other(_) => other(d).map_or("the Overworld", |o| &o.name),
    }
}

fn title(id: &str) -> String {
    let words = id.rsplit([':', '/']).next().unwrap_or(id).split('_').filter(|w| !w.is_empty());
    words.map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_with_their_dimensions() {
        let two = codes(["a:moon", "b:deep"].into_iter());
        assert_eq!(codes(["b:deep"].into_iter()), two[1..]);
        assert_ne!(two[0], two[1]);
        let many: Vec<String> = (0..250).map(|i| format!("pack:d{i}")).collect();
        let mut codes = codes(many.iter().map(String::as_str));
        assert!(codes.iter().all(|c| *c >= 3));
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), 250);
        assert_eq!(title("mypack:lost_moon"), "Lost Moon");
    }
}
