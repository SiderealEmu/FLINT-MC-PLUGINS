//! Every kinetic part by its place, and by its kind as well: most of what runs each tick looks
//! after one kind of machine, and going through every shaft of a big factory to find a few of
//! them takes longer than what they do.

use crate::kinetics::{Kind, Part};
use crate::plugin::Entry;
use crate::state::{Key, KeyMap, QuickHash};
use std::collections::{HashMap, HashSet};
use std::mem::{Discriminant, discriminant};
use std::ops::Deref;

/// Read like a map of places. What a part is changes only through `insert`, `remove` and
/// `set_part`; `get_mut` is for its state.
#[derive(Default)]
pub struct Parts {
    all: KeyMap<Entry>,
    /// (Valve handles of every colour are of one kind here.)
    places: HashMap<Discriminant<Kind>, HashSet<Key, QuickHash>>,
    version: u64,
}

impl Deref for Parts {
    type Target = KeyMap<Entry>;
    fn deref(&self) -> &KeyMap<Entry> {
        &self.all
    }
}

impl Parts {
    pub fn insert(&mut self, k: Key, e: Entry) {
        self.version += 1;
        let kind = e.part.kind;
        if let Some(old) = self.all.insert(k, e) {
            self.forget(&k, old.part.kind);
        }
        self.places.entry(discriminant(&kind)).or_default().insert(k);
    }

    pub fn remove(&mut self, k: &Key) -> Option<Entry> {
        let e = self.all.remove(k)?;
        self.version += 1;
        self.forget(k, e.part.kind);
        Some(e)
    }

    /// Another number whenever a part came, went or became another.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn get_mut(&mut self, k: &Key) -> Option<&mut Entry> {
        self.all.get_mut(k)
    }

    /// Makes the part at `k` another one that keeps its state.
    pub fn set_part(&mut self, k: &Key, part: Part) {
        let Some(e) = self.all.get_mut(k) else { return };
        self.version += 1;
        let old = std::mem::replace(&mut e.part, part).kind;
        self.forget(k, old);
        self.places.entry(discriminant(&part.kind)).or_default().insert(*k);
    }

    /// Where the parts of these kinds are.
    pub fn of(&self, kinds: &[Kind]) -> impl Iterator<Item = Key> {
        kinds.iter().filter_map(|kind| self.places.get(&discriminant(kind))).flatten().copied()
    }

    fn forget(&mut self, k: &Key, kind: Kind) {
        if let Some(places) = self.places.get_mut(&discriminant(&kind)) {
            places.remove(k);
        }
    }
}

/// The speed of each part that turns, read like a map.
#[derive(Default)]
pub struct Speeds {
    all: KeyMap<f32>,
    version: u64,
}

impl Deref for Speeds {
    type Target = KeyMap<f32>;
    fn deref(&self) -> &KeyMap<f32> {
        &self.all
    }
}

impl Speeds {
    pub fn insert(&mut self, k: Key, speed: f32) {
        if self.all.insert(k, speed) != Some(speed) {
            self.version += 1;
        }
    }

    pub fn remove(&mut self, k: &Key) {
        if self.all.remove(k).is_some() {
            self.version += 1;
        }
    }

    /// Another number whenever a speed is another.
    pub fn version(&self) -> u64 {
        self.version
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinetics::{Axis, Orient, Pos};
    use crate::state::State;

    #[test]
    fn a_part_is_found_by_what_it_is_now() {
        let mut p = Parts::default();
        let (a, b) = ((0, Pos::new(1, 2, 3)), (0, Pos::new(4, 5, 6)));
        let part = |kind| Part::new(kind, Orient::Axis(Axis::X));
        let new = |kind| Entry { part: part(kind), st: State::default() };
        p.insert(a, new(Kind::Shaft));
        p.insert(b, new(Kind::ValveHandle(3)));
        assert_eq!(p.of(&[Kind::Shaft]).collect::<Vec<_>>(), [a]);
        assert_eq!(p.of(&[Kind::ValveHandle(0)]).collect::<Vec<_>>(), [b]);
        // Another part takes the place, or the part becomes another.
        p.insert(a, new(Kind::Cogwheel));
        p.set_part(&b, part(Kind::Shaft));
        assert_eq!(p.of(&[Kind::Shaft, Kind::ValveHandle(0)]).collect::<Vec<_>>(), [b]);
        assert_eq!(p.of(&[Kind::Cogwheel]).collect::<Vec<_>>(), [a]);
        assert!(p.remove(&b).is_some_and(|e| e.part.kind == Kind::Shaft));
        assert!(p.remove(&b).is_none());
        assert_eq!((p.of(&[Kind::Shaft]).count(), p.len()), (0, 1));
    }

    #[test]
    fn versions_change_with_what_is_there() {
        let mut p = Parts::default();
        let k = (0, Pos::new(1, 2, 3));
        let part = |kind| Part::new(kind, Orient::Axis(Axis::X));
        let mut last = p.version();
        let mut other = |now: u64| std::mem::replace(&mut last, now) != now;
        p.insert(k, Entry { part: part(Kind::Shaft), st: State::default() });
        assert!(other(p.version()));
        p.set_part(&k, part(Kind::Cogwheel));
        assert!(other(p.version()));
        p.get_mut(&k).unwrap().st.timer = 3;
        assert!(!other(p.version()));
        p.remove(&k);
        assert!(other(p.version()));
        let mut s = Speeds::default();
        s.insert(k, 16.0);
        let first = s.version();
        s.insert(k, 16.0);
        assert_eq!(s.version(), first);
        s.insert(k, -16.0);
        assert_ne!(s.version(), first);
        let second = s.version();
        s.remove(&k);
        s.remove(&(0, Pos::new(0, 0, 0)));
        assert_eq!((s.version(), s.len()), (second + 1, 0));
    }
}
