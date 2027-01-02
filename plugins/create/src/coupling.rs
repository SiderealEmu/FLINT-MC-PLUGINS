//! Minecart couplings (`MinecartCouplingItem`, `CouplingPhysics`): the coupling used on one
//! cart and then on another ties the two, and from then on each keeps the other within the
//! length they had, pulling it along on the rails.

use std::cell::RefCell;
use std::collections::HashMap;

use flint_plugin::prelude::*;

use crate::plugin::Create;

pub const ITEM: &str = "create:minecart_coupling";
/// `CKinetics.maxCartCouplingLength`.
const LONGEST: f64 = 32.0;
const SHORTEST: f64 = 1.5;

/// One cart of a pair. Its number changes when it comes back with its land; its uuid does not.
#[derive(Clone, Debug)]
struct End {
    id: i32,
    uuid: String,
    last: Location,
}

#[derive(Clone, Debug)]
struct Tie {
    a: End,
    b: End,
    length: f64,
    /// Kept at its length both ways, as when the two carry one load.
    rigid: bool,
    /// For how long one cart was missing with players about.
    missing: u32,
    /// Both carts have been there since the server started.
    met: bool,
}

/// What the names of the couplings' rows begin with (rides.rs).
pub const ROW: &str = "tie ";
/// How long a cart may be missing with players about before the coupling drops, in ticks.
const PATIENCE: u32 = 20;
/// The same for one that has not turned up since the server started.
const LONG: u32 = 1200;
/// A cart that has not been met yet.
const UNMET: i32 = i32::MIN;

thread_local! {
    static TIES: RefCell<Vec<Tie>> = const { RefCell::new(Vec::new()) };
    /// The cart each player used a coupling on first.
    static FIRST: RefCell<HashMap<i32, i32>> = RefCell::new(HashMap::new());
}

impl End {
    fn of(e: &Entity) -> End {
        End { id: e.id, uuid: e.uuid.clone(), last: e.location }
    }

    /// The cart, if it is here.
    fn find(&mut self, wide: bool) -> Option<Entity> {
        let here = server::get_entity(self.id).filter(|e| e.uuid == self.uuid).or_else(|| {
            let near = |at: Location, r: f64| server::entities_near(at, r).into_iter().find(|e| e.uuid == self.uuid);
            // (After a crash it may be some way from where it was noted.)
            near(self.last, 4.0).or_else(|| wide.then(|| server::online_players().iter().find_map(|p| near(p.location, 96.0))).flatten())
        })?;
        (self.id, self.last) = (here.id, here.location);
        Some(here)
    }
}

/// The couplings' rows: names and what to save.
pub fn rows() -> Vec<(String, String)> {
    let end = |e: &End| format!("{} {} {} {} {}", e.uuid, crate::state::dim_id(e.last.dimension), e.last.x, e.last.y, e.last.z);
    TIES.with(|t| t.borrow().iter().map(|t| (format!("{ROW}{} {}", t.a.uuid, t.b.uuid), format!("{} {} {} {}", t.length, t.rigid as u8, end(&t.a), end(&t.b)))).collect())
}

fn read(data: &str) -> Option<Tie> {
    let w: Vec<&str> = data.split(' ').collect();
    let end = |w: &[&str]| {
        let n = |i: usize| w[i].parse::<f64>().ok();
        Some(End { id: UNMET, uuid: w[0].to_string(), last: Location { x: n(2)?, y: n(3)?, z: n(4)?, yaw: 0.0, pitch: 0.0, dimension: crate::state::dimension(w[1].parse().ok()?) } })
    };
    (w.len() == 12).then_some(())?;
    Some(Tie { length: w[0].parse().ok()?, rigid: w[1] == "1", a: end(&w[2..7])?, b: end(&w[7..])?, missing: 0, met: false })
}

/// A coupling from before the restart.
pub fn load(data: &str) {
    if let Some(t) = read(data) {
        TIES.with(|all| all.borrow_mut().push(t));
    }
}

fn is_cart(kind: &str) -> bool {
    kind.ends_with("minecart")
}

fn say(player: &Player, s: &str) {
    server::send_action_bar(player.id, &format!("§6Minecart Coupling§7: {s}"));
}

/// How many couplings a cart has (each cart takes at most two, one at either end).
fn ties_of(cart: i32) -> usize {
    TIES.with(|t| t.borrow().iter().filter(|x| x.a.id == cart || x.b.id == cart).count())
}

/// The coupling used on a cart.
pub fn used(_c: &mut Create, player: &Player, cart: &Entity) -> bool {
    if !is_cart(&cart.kind) {
        return false;
    }
    let first = FIRST.with(|f| f.borrow_mut().remove(&player.id));
    let Some(first) = first.filter(|f| *f != cart.id) else {
        FIRST.with(|f| f.borrow_mut().insert(player.id, cart.id));
        say(player, "click a second minecart to couple them");
        return true;
    };
    let Some(other) = server::get_entity(first) else {
        say(player, "§cfirst minecart no longer exists");
        return true;
    };
    let length = other.location.distance(&cart.location);
    if length > LONGEST {
        say(player, &format!("§ccarts are too far apart (max {LONGEST} blocks)"));
        return true;
    }
    let already = TIES.with(|t| t.borrow().iter().any(|x| (x.a.id == first && x.b.id == cart.id) || (x.b.id == first && x.a.id == cart.id)));
    if already {
        say(player, "§cthose carts are already coupled");
        return true;
    }
    if ties_of(first) >= 2 || ties_of(cart.id) >= 2 {
        say(player, "§ca cart can only have two couplings");
        return true;
    }
    TIES.with(|t| t.borrow_mut().push(Tie { a: End::of(&other), b: End::of(cart), length: length.max(SHORTEST), rigid: false, missing: 0, met: true }));
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, ITEM, 1);
    }
    say(player, "§acoupled");
    true
}

/// A wrench on a coupled cart takes its couplings off again.
pub fn undo(cart: &Entity) -> bool {
    let mut n = 0;
    TIES.with(|t| {
        t.borrow_mut().retain(|x| {
            let hit = x.a.id == cart.id || x.b.id == cart.id;
            n += hit as usize;
            !hit
        })
    });
    if n > 0 {
        let _ = server::drop_item(&ItemStack::new(ITEM, n as u8), cart.location);
    }
    n > 0
}

/// Every tick: each coupled pair is pulled together when it is stretched past its length,
/// and pushed apart when it bumps closer than a cart's length.
pub fn tick(now: u64) {
    let ties: Vec<Tie> = TIES.with(|t| std::mem::take(&mut *t.borrow_mut()));
    if ties.is_empty() {
        return;
    }
    let mut keep = Vec::with_capacity(ties.len());
    for mut tie in ties {
        let wide = !tie.met && now % 20 == 0;
        let (a, b) = (tie.a.find(wide), tie.b.find(wide));
        let (Some(a), Some(b)) = (&a, &b) else {
            // Put away with its land, or gone: then the coupling drops where the other is.
            let lost = if a.is_none() { &tie.a } else { &tie.b };
            tie.missing += crate::world::in_play(&lost.last) as u32;
            match a.or(b) {
                Some(e) if tie.missing > if tie.met { PATIENCE } else { LONG } => {
                    let _ = server::drop_item(&ItemStack::new(ITEM, 1), e.location);
                }
                None if tie.met && tie.missing > PATIENCE => {}
                _ => keep.push(tie),
            }
            continue;
        };
        (tie.missing, tie.met) = (0, true);
        let (ida, idb) = (a.id, b.id);
        let (la, lb) = (a.location, b.location);
        let d = la.distance(&lb);
        if d > LONGEST * 1.5 {
            let _ = server::drop_item(&ItemStack::new(ITEM, 1), la);
            continue;
        }
        let (length, rigid) = (tie.length, tie.rigid);
        keep.push(tie);
        if d < 1e-3 {
            continue;
        }
        let n = Vec3::new((lb.x - la.x) / d, (lb.y - la.y) / d, (lb.z - la.z) / d);
        let va = server::velocity(ida).unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        let vb = server::velocity(idb).unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        let along = |v: Vec3| v.x * n.x + v.y * n.y + v.z * n.z;
        let rel = along(vb) - along(va);
        let shortest = if rigid { length } else { SHORTEST };
        // How fast the gap should change this tick: half the stretch closed each tick.
        let want = if d > length {
            -((d - length) * 0.5).min(1.0)
        } else if d < shortest - 0.05 {
            ((shortest - d) * 0.5).min(1.0)
        } else {
            continue;
        };
        let fix = if d > length { (want - rel).min(0.0) } else { (want - rel).max(0.0) };
        if fix.abs() < 1e-4 {
            continue;
        }
        let half = fix / 2.0;
        server::set_velocity(ida, Vec3::new(va.x - n.x * half, va.y, va.z - n.z * half));
        server::set_velocity(idb, Vec3::new(vb.x + n.x * half, vb.y, vb.z + n.z * half));
    }
    TIES.with(|t| *t.borrow_mut() = keep);
}

/// The cart coupled to this one, if any (one that is away has a number nobody has).
pub fn partner(cart: i32) -> Option<i32> {
    TIES.with(|t| t.borrow().iter().find_map(|x| if x.a.id == cart { Some(x.b.id) } else if x.b.id == cart { Some(x.a.id) } else { None }))
}

/// Two coupled carts carry one load: the coupling becomes rigid at its length now.
pub fn carrying(a: i32, b: i32) {
    TIES.with(|t| {
        for x in t.borrow_mut().iter_mut() {
            if (x.a.id == a && x.b.id == b) || (x.a.id == b && x.b.id == a) {
                x.rigid = true;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_read_as_they_are_written() {
        load("3.5 1 aa 1 2.5 -3 4.25 bb 0 1 2 3");
        let all = rows();
        assert_eq!(all, [("tie aa bb".to_string(), "3.5 1 aa 1 2.5 -3 4.25 bb 0 1 2 3".to_string())]);
        assert!(read("3.5 1 aa 1 2.5").is_none());
    }
}
