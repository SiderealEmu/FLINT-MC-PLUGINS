//! What really stands behind a gate, on the viewer's own side, is not on the other side: whoever looks through the gate
//! does not see it for as long as it is in the picture.

use crate::gate::{Point, Way};
use crate::view::Cone;
use flint_plugin::prelude::*;
use std::collections::{HashMap, HashSet};

/// Stands in the list of who sees something that everybody saw before, so that it is known after a crash whose list that is.
const MARK: &str = "74687265-0000-4000-8000-000000000001";
/// Displays larger or drawn farther from their place than this are clouds, smoke and the like: where they are says nothing.
const VAST: f32 = 6.0;
/// The frame is one block wide: what stands behind it goes too, before any of it comes into the opening.
const FRAME: f64 = 0.7;
/// So far around players things are looked for that were left hidden.
const LEFT: f64 = 32.0;

struct Hidden {
    /// Who saw it before (None: everybody), and who does now.
    was: Option<Vec<String>>,
    now: Vec<String>,
}

#[derive(Default)]
pub struct Behind {
    hidden: HashMap<i32, Hidden>,
    vast: HashMap<i32, bool>,
    /// Players whose body some do not see. (All else of them stays: `keep_out_of_view`.)
    players: HashMap<i32, Vec<String>>,
}

fn is_vast(e: &Entity) -> bool {
    let far = |v: &str| v.split(|c: char| !(c.is_ascii_digit() || c == '.')).any(|n| n.parse::<f32>().is_ok_and(|n| n > VAST));
    e.kind.ends_with("_display") && server::entity_data(e.id).is_some_and(|d| crate::ghosts::value(&d, "transformation").is_some_and(far))
}

/// Who is to see something: those who did, without those it is hidden from. None: it need not be hidden from anybody.
fn left(was: &Option<Vec<String>>, from: &HashSet<String>, online: &[Player]) -> Option<Vec<String>> {
    let mut to: Vec<String> = match was {
        Some(l) if !l.iter().any(|u| from.contains(u)) => return None,
        Some(l) => l.clone(),
        None => online.iter().map(|p| p.uuid.clone()).chain([MARK.to_string()]).collect(),
    };
    to.retain(|u| !from.contains(u));
    to.sort();
    Some(to)
}

impl Behind {
    /// Who saw it before it was hidden from some.
    pub fn seen_by(&self, id: i32) -> Option<Vec<String>> {
        match self.hidden.get(&id) {
            Some(h) => h.was.clone(),
            None => server::seen_by(id),
        }
    }

    /// Whether a viewer sees a player, but for what is hidden here.
    pub fn sees(&self, viewer: &Player, of: i32) -> bool {
        server::can_see(viewer.id, of) || self.players.get(&of).is_some_and(|l| l.contains(&viewer.uuid))
    }

    /// Hides what is in the picture now, and shows again what no longer is.
    pub fn follow<'a>(&mut self, gates: impl Iterator<Item = &'a (Way, Vec<(String, Point)>)>, depth: i32, players: &[Player], likeness: impl Fn(i32) -> bool) {
        let mut from: HashMap<i32, HashSet<String>> = HashMap::new();
        let mut met: HashSet<i32> = HashSet::new();
        let mut bodies: HashMap<i32, Vec<String>> = HashMap::new();
        for (way, viewers) in gates {
            let c = way.from.center();
            let at = Location { dimension: dims::from_code(way.from.dim), x: c[0], y: c[1], z: c[2], yaw: 0.0, pitch: 0.0 };
            let cones: Vec<(&String, Cone)> = viewers.iter().map(|(who, eye)| (who, Cone::new(way, *eye))).collect();
            for e in server::entities_near(at, f64::from(depth) + 4.0) {
                let l = [e.location.x, e.location.y, e.location.z];
                let sees = |c: &Cone| [0.0, 0.9, 1.8].iter().any(|up| c.nearly_sees(way, [l[0], l[1] + up, l[2]], FRAME));
                let mut by = cones.iter().filter(|(_, c)| sees(c)).map(|(who, _)| who.to_string()).peekable();
                if by.peek().is_none() || likeness(e.id) {
                    continue;
                }
                if e.kind == "minecraft:player" {
                    bodies.entry(e.id).or_default().extend(by.filter(|who| *who != e.uuid));
                    continue;
                }
                met.insert(e.id);
                if !*self.vast.entry(e.id).or_insert_with(|| is_vast(&e)) {
                    from.entry(e.id).or_default().extend(by);
                }
            }
        }
        bodies.retain(|_, l| !l.is_empty());
        self.keep_bodies(bodies);
        self.vast.retain(|id, _| met.contains(id));
        for (id, who) in &from {
            let now = server::seen_by(*id).map(|mut l| {
                l.sort();
                l
            });
            // (Another plugin may have changed the list since. Then that is the one to go back to.)
            let was = match self.hidden.remove(id) {
                Some(h) if now.as_ref() == Some(&h.now) => h.was,
                _ => now.clone().filter(|l| !l.iter().any(|u| u == MARK)),
            };
            let Some(to) = left(&was, who, players) else {
                if now != was {
                    let _ = server::set_seen_by(*id, was.as_deref());
                }
                continue;
            };
            if now.as_ref() == Some(&to) || server::set_seen_by(*id, Some(&to)).is_ok() {
                self.hidden.insert(*id, Hidden { was, now: to });
            }
        }
        let gone: Vec<i32> = self.hidden.keys().filter(|id| !from.contains_key(id)).copied().collect();
        gone.into_iter().for_each(|id| self.show(id));
    }

    /// Who is not to see whose body now.
    fn keep_bodies(&mut self, mut now: HashMap<i32, Vec<String>>) {
        for l in now.values_mut() {
            l.sort();
            l.dedup();
        }
        for (id, l) in now.iter().filter(|(id, l)| self.players.get(id) != Some(l)) {
            let _ = server::keep_out_of_view(*id, l);
        }
        for id in self.players.keys().filter(|id| !now.contains_key(id)) {
            let _ = server::keep_out_of_view(*id, &[]);
        }
        self.players = now;
    }

    /// Everybody who saw it sees it again.
    pub fn show(&mut self, id: i32) {
        let Some(h) = self.hidden.remove(&id) else { return };
        let now = server::seen_by(id).map(|mut l| {
            l.sort();
            l
        });
        if now == Some(h.now) {
            let _ = server::set_seen_by(id, h.was.as_deref());
        }
    }

    pub fn show_all(&mut self) {
        self.keep_bodies(HashMap::new());
        let all: Vec<i32> = self.hidden.keys().copied().collect();
        all.into_iter().for_each(|id| self.show(id));
    }

    /// The server may have stopped without a word, or something went to another world, while it was hidden.
    pub fn mend(&self, players: &[Player]) {
        for p in players {
            for e in server::entities_near(p.location, LEFT) {
                if !self.hidden.contains_key(&e.id) && server::seen_by(e.id).is_some_and(|l| l.iter().any(|u| u == MARK)) {
                    let _ = server::set_seen_by(e.id, None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_who_look_through_do_not_see_it() {
        let from: HashSet<String> = ["b".to_string()].into();
        let list = |l: &[&str]| Some(l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(left(&list(&["c", "b", "a"]), &from, &[]), list(&["a", "c"]));
        assert_eq!(left(&list(&["b"]), &from, &[]), list(&[]));
        assert_eq!(left(&list(&["a"]), &from, &[]), None);
        assert_eq!(left(&None, &from, &[]), list(&[MARK]));
    }
}
