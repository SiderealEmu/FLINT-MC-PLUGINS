//! Claimed land (the plugin Homestead), for plugins that change blocks themselves. Flint tells no plugin of what
//! another one changes, so whoever does has to ask. Without Homestead everything is allowed.
//!
//! The claims are kept here and asked for again at most once a second, so asking for every single block is cheap.

use flint_plugin::prelude::*;
use std::cell::RefCell;

/// So long, in ticks, what we know of the claims is good.
const FRESH: u64 = 20;

/// One claim, as Homestead tells it (`land`, see its README.md).
#[derive(Debug, PartialEq)]
struct Land {
    dimension: String,
    /// West, north, east, south; all of them belong to it.
    area: [i32; 4],
    owner: String,
    /// Explosions may break blocks.
    explosions: bool,
    /// Everybody may build.
    open: bool,
    builders: Vec<String>,
}

#[derive(Default)]
struct Known {
    asked: Option<u64>,
    /// What Homestead calls this state of its claims.
    stamp: String,
    lands: Vec<Land>,
    /// Admins who may build everywhere for now.
    free: Vec<String>,
}

thread_local! {
    static KNOWN: RefCell<Known> = RefCell::new(Known::default());
}

impl Land {
    fn read(line: &str) -> Option<Land> {
        let w: Vec<&str> = line.split(' ').collect();
        let [dimension, west, north, east, south, owner, rules, builders @ ..] = &w[..] else { return None };
        let n = |s: &str| s.parse().ok();
        Some(Land {
            dimension: dimension.to_string(),
            area: [n(west)?, n(north)?, n(east)?, n(south)?],
            owner: owner.to_string(),
            explosions: rules.contains('e'),
            open: rules.contains('o'),
            builders: builders.iter().map(|b| b.to_string()).collect(),
        })
    }
    fn meets(&self, [west, north, east, south]: [i32; 4]) -> bool {
        self.area[0] <= east && self.area[2] >= west && self.area[1] <= south && self.area[3] >= north
    }
    fn lets(&self, uuid: &str) -> bool {
        self.open || self.owner == uuid || self.builders.iter().any(|b| b == uuid)
    }
}

impl Known {
    /// Homestead's answer: its stamp, and if that is new to us, `free` with the admins and a line for each claim.
    fn take(&mut self, answer: &str) {
        let mut lines = answer.lines();
        let stamp = lines.next().unwrap_or_default();
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp.to_string();
        self.free = lines.next().unwrap_or_default().split(' ').skip(1).map(str::to_string).collect();
        self.lands = lines.filter_map(Land::read).collect();
    }
    fn renew(&mut self) {
        let now = server::current_tick();
        if self.asked.is_some_and(|t| now >= t && now - t < FRESH) {
            return;
        }
        self.asked = Some(now);
        match server::ask("homestead", "land", &self.stamp) {
            Ok(Some(answer)) => self.take(&answer),
            Ok(None) => *self = Known { asked: self.asked, ..Known::default() },
            // (It is busy with something that led here. What we know is still good.)
            Err(_) => {}
        }
    }
    fn at(&self, x: i32, z: i32, dimension: &str) -> Option<&Land> {
        self.lands.iter().find(|l| l.meets([x, z, x, z]) && l.dimension == dimension)
    }
    fn player(&self, uuid: &str, x: i32, z: i32, dimension: &str) -> bool {
        self.at(x, z, dimension).is_none_or(|l| l.lets(uuid)) || self.free.iter().any(|f| f == uuid)
    }
    /// From land with the same owner, or whose owner builds there.
    fn machine(&self, from: (i32, i32), to: (i32, i32), dimension: &str) -> bool {
        let Some(there) = self.at(to.0, to.1, dimension) else { return true };
        there.open || self.at(from.0, from.1, dimension).is_some_and(|here| there.lets(&here.owner))
    }

    fn closed(&self, from: (i32, i32), reach: i32, dimension: &str) -> Vec<[i32; 4]> {
        let here = self.at(from.0, from.1, dimension);
        let area = [from.0 - reach, from.1 - reach, from.0 + reach, from.1 + reach];
        self.lands.iter().filter(|l| l.meets(area) && l.dimension == dimension && !l.open && !here.is_some_and(|h| l.lets(&h.owner))).map(|l| l.area).collect()
    }
    fn blast(&self, x: f64, z: f64, reach: f64, by: Option<&str>, dimension: &str) -> bool {
        let area = [x - reach, z - reach, x + reach, z + reach].map(|v| v.floor() as i32);
        let free = by.is_some_and(|by| self.free.iter().any(|f| f == by));
        self.lands.iter().filter(|l| l.meets(area) && l.dimension == dimension).all(|l| l.explosions && (free || l.open || by.is_none_or(|by| l.lets(by))))
    }
}

fn ask<R>(what: impl FnOnce(&Known) -> R) -> R {
    KNOWN.with(|k| {
        let mut k = k.borrow_mut();
        k.renew();
        what(&k)
    })
}

/// Whether a player may build and dig there.
pub fn player(uuid: &str, at: BlockPos) -> bool {
    ask(|k| k.lands.is_empty() || k.player(uuid, at.x, at.z, &at.dimension.id()))
}

/// Whether something that stands (or was built) at `from` may change what is at `to`: not over the border of
/// somebody's land. (Both in one dimension; what comes from another one is a stranger.)
pub fn machine(from: BlockPos, to: BlockPos) -> bool {
    ask(|k| {
        k.lands.is_empty() || {
            let id = to.dimension.id();
            let from = if from.dimension == to.dimension { (from.x, from.z) } else { (i32::MAX, i32::MAX) };
            k.machine(from, (to.x, to.z), &id)
        }
    })
}

/// The land (west, north, east, south) round `from`, as far as `reach`, that what was built at `from` must not
/// change: `machine` for many blocks at once.
pub fn closed(from: BlockPos, reach: i32) -> Vec<[i32; 4]> {
    ask(|k| if k.lands.is_empty() { Vec::new() } else { k.closed((from.x, from.z), reach, &from.dimension.id()) })
}

/// Whether an explosion of this power (4 is TNT) may break blocks: not when it reaches land where none may, or
/// where the player who made it may not build.
pub fn blast(at: Location, power: f32, by: Option<&str>) -> bool {
    // (Through nothing but air it breaks blocks about 1.75 times as far as its power says.)
    ask(|k| k.lands.is_empty() || k.blast(at.x, at.z, power as f64 * 1.75 + 1.0, by, &at.dimension.id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const O: &str = "minecraft:overworld";

    fn known() -> Known {
        let mut k = Known::default();
        k.take(&format!("1\nfree adm\n{O} 0 0 9 9 ann - bob\n{O} 10 0 19 9 bob e\n{O} -20 0 -11 9 ann eo\nminecraft:the_nether 0 0 9 9 cat e"));
        k
    }

    #[test]
    fn land_closed_to_what_stands_somewhere() {
        let k = known();
        assert_eq!(k.closed((30, 5), 50, O), [[0, 0, 9, 9], [10, 0, 19, 9]]);
        assert_eq!(k.closed((30, 5), 12, O), [[10, 0, 19, 9]], "only what is near");
        assert_eq!(k.closed((12, 5), 50, O), [[0i32; 4]; 0], "bob builds at ann's");
    }

    #[test]
    fn it_reads_what_homestead_says() {
        let mut k = known();
        assert_eq!((k.lands.len(), k.free.len()), (4, 1));
        assert_eq!(k.lands[0], Land { dimension: O.into(), area: [0, 0, 9, 9], owner: "ann".into(), explosions: false, open: false, builders: vec!["bob".into()] });
        // The same stamp: nothing else comes, and nothing changes.
        k.take("1");
        assert_eq!(k.lands.len(), 4);
        k.take("2\nfree");
        assert!(k.lands.is_empty() && k.free.is_empty());
    }

    #[test]
    fn players_build_where_they_may() {
        let k = known();
        let may = |who: &str, x: i32| k.player(who, x, 5, O);
        assert!(may("ann", 9) && may("bob", 9) && may("adm", 9) && !may("cat", 9));
        assert!(!may("ann", 10) && may("cat", 20) && may("cat", -15));
        assert!(!k.player("ann", 5, 5, "minecraft:the_nether"));
    }

    #[test]
    fn machines_stay_on_their_side() {
        let k = known();
        let may = |from: i32, to: i32| k.machine((from, 5), (to, 5), O);
        // Within one's own land, out of it, and nowhere near any.
        assert!(may(1, 8) && may(1, 30) && may(30, 40));
        assert!(!may(30, 19) && !may(-1, 0));
        // Bob builds on Ann's land, she does not on his.
        assert!(may(11, 9) && !may(9, 10));
        assert!(may(30, -15));
    }

    #[test]
    fn blasts_break_nothing_where_they_may_not() {
        let k = known();
        assert!(!k.blast(-3.0, 5.0, 4.0, None, O) && k.blast(-5.5, 5.0, 4.0, None, O));
        assert!(k.blast(18.0, 5.0, 4.0, None, O) && k.blast(18.0, 5.0, 4.0, Some("bob"), O) && !k.blast(18.0, 5.0, 4.0, Some("ann"), O));
        assert!(k.blast(18.0, 5.0, 4.0, Some("adm"), O) && !k.blast(12.0, 5.0, 4.0, Some("bob"), O));
    }
}
