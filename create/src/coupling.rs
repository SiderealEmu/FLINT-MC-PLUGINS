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

#[derive(Clone, Copy)]
struct Tie {
    a: i32,
    b: i32,
    length: f64,
    /// Kept at its length both ways, as when the two carry one load.
    rigid: bool,
}

thread_local! {
    static TIES: RefCell<Vec<Tie>> = const { RefCell::new(Vec::new()) };
    /// The cart each player used a coupling on first.
    static FIRST: RefCell<HashMap<i32, i32>> = RefCell::new(HashMap::new());
}

fn is_cart(kind: &str) -> bool {
    kind.ends_with("minecart")
}

fn say(player: &Player, s: &str) {
    server::send_action_bar(player.id, &format!("§6Minecart Coupling§7: {s}"));
}

/// How many couplings a cart has (each cart takes at most two, one at either end).
fn ties_of(cart: i32) -> usize {
    TIES.with(|t| t.borrow().iter().filter(|x| x.a == cart || x.b == cart).count())
}

/// The coupling used on a cart.
pub fn used(_c: &mut Create, player: &Player, cart: &Entity) -> bool {
    if !is_cart(&cart.kind) {
        return false;
    }
    let first = FIRST.with(|f| f.borrow_mut().remove(&player.id));
    let Some(first) = first.filter(|f| *f != cart.id) else {
        FIRST.with(|f| f.borrow_mut().insert(player.id, cart.id));
        say(player, "now use it on the cart to couple this one to");
        return true;
    };
    let Some(other) = server::get_entity(first) else {
        say(player, "§cthe first cart is gone");
        return true;
    };
    let length = other.location.distance(&cart.location);
    if length > LONGEST {
        say(player, &format!("§cthe carts are too far apart (at most {LONGEST} blocks)"));
        return true;
    }
    let already = TIES.with(|t| t.borrow().iter().any(|x| (x.a == first && x.b == cart.id) || (x.b == first && x.a == cart.id)));
    if already {
        say(player, "§cthose carts are coupled already");
        return true;
    }
    if ties_of(first) >= 2 || ties_of(cart.id) >= 2 {
        say(player, "§ca cart takes at most two couplings");
        return true;
    }
    TIES.with(|t| t.borrow_mut().push(Tie { a: first, b: cart.id, length: length.max(SHORTEST), rigid: false }));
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
            let hit = x.a == cart.id || x.b == cart.id;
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
pub fn tick() {
    let ties: Vec<Tie> = TIES.with(|t| t.borrow().clone());
    if ties.is_empty() {
        return;
    }
    let mut keep = Vec::with_capacity(ties.len());
    for tie in ties {
        let (Some(a), Some(b)) = (server::get_entity(tie.a), server::get_entity(tie.b)) else {
            // One end is gone: the coupling drops where the other is.
            let left = server::get_entity(tie.a).or_else(|| server::get_entity(tie.b));
            if let Some(e) = left {
                let _ = server::drop_item(&ItemStack::new(ITEM, 1), e.location);
            }
            continue;
        };
        let (la, lb) = (a.location, b.location);
        let d = la.distance(&lb);
        if d > LONGEST * 1.5 {
            let _ = server::drop_item(&ItemStack::new(ITEM, 1), la);
            continue;
        }
        keep.push(tie);
        if d < 1e-3 {
            continue;
        }
        let n = Vec3::new((lb.x - la.x) / d, (lb.y - la.y) / d, (lb.z - la.z) / d);
        let va = server::velocity(tie.a).unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        let vb = server::velocity(tie.b).unwrap_or(Vec3::new(0.0, 0.0, 0.0));
        let along = |v: Vec3| v.x * n.x + v.y * n.y + v.z * n.z;
        let rel = along(vb) - along(va);
        let shortest = if tie.rigid { tie.length } else { SHORTEST };
        // How fast the gap should change this tick: half the stretch closed each tick.
        let want = if d > tie.length {
            -((d - tie.length) * 0.5).min(1.0)
        } else if d < shortest - 0.05 {
            ((shortest - d) * 0.5).min(1.0)
        } else {
            continue;
        };
        let fix = if d > tie.length { (want - rel).min(0.0) } else { (want - rel).max(0.0) };
        if fix.abs() < 1e-4 {
            continue;
        }
        let half = fix / 2.0;
        server::set_velocity(tie.a, Vec3::new(va.x - n.x * half, va.y, va.z - n.z * half));
        server::set_velocity(tie.b, Vec3::new(vb.x + n.x * half, vb.y, vb.z + n.z * half));
    }
    TIES.with(|t| *t.borrow_mut() = keep);
}

/// The cart coupled to this one, if any.
pub fn partner(cart: i32) -> Option<i32> {
    TIES.with(|t| t.borrow().iter().find_map(|x| if x.a == cart { Some(x.b) } else if x.b == cart { Some(x.a) } else { None }))
}

/// Two coupled carts carry one load: the coupling becomes rigid at its length now.
pub fn carrying(a: i32, b: i32) {
    TIES.with(|t| {
        for x in t.borrow_mut().iter_mut() {
            if (x.a == a && x.b == b) || (x.a == b && x.b == a) {
                x.rigid = true;
            }
        }
    })
}
