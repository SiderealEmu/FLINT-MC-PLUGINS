//! The doorways that players linked, in the plugin's storage.

use crate::gate::{Along, Opening};
use flint_plugin::{storage, warn};
use serde::{Deserialize, Serialize};

const LINKS: &str = "links";

/// Two linked doorways. In at the front of the first is out at the front of the second, after so many quarter turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub a: Opening,
    pub b: Opening,
    pub quarters: u8,
}

#[derive(Serialize, Deserialize)]
struct Saved(Side, Side, u8);

/// The world, whether it runs along x, where it lies across, and from where to where along and up.
#[derive(Serialize, Deserialize)]
struct Side(u8, bool, i32, i32, i32, i32, i32);

impl From<Opening> for Side {
    fn from(o: Opening) -> Side {
        Side(o.dim, o.along == Along::X, o.at, o.lo, o.hi, o.low, o.high)
    }
}

impl From<Side> for Opening {
    fn from(s: Side) -> Opening {
        Opening { dim: s.0, along: if s.1 { Along::X } else { Along::Z }, at: s.2, lo: s.3, hi: s.4, low: s.5, high: s.6 }
    }
}

pub fn open() -> Vec<Link> {
    worlds::storage(&[LINKS]);
    let Some(text) = storage::get(LINKS) else { return Vec::new() };
    match serde_json::from_str::<Vec<Saved>>(&text) {
        Ok(l) => l.into_iter().map(|Saved(a, b, quarters)| Link { a: a.into(), b: b.into(), quarters }).collect(),
        Err(e) => {
            warn!("the linked doorways cannot be read: {e}");
            Vec::new()
        }
    }
}

pub fn save(links: &[Link]) {
    let list: Vec<Saved> = links.iter().map(|l| Saved(l.a.into(), l.b.into(), l.quarters)).collect();
    let text = serde_json::to_string(&list).unwrap_or_default();
    if let Err(e) = storage::set(LINKS, &text) {
        warn!("the linked doorways cannot be saved: {e}");
    }
}
