//! Train track through nether portals (`PortalTrackProvider`, `AllPortalTracks`): track
//! laid into a portal goes on from the portal it leads to, and a train running into it
//! comes out there (`Carriage`'s portal crossing).
//!
//! Create asks the game where a portal leads, making one on the other side if there is
//! none. A plugin cannot ask that, so the plugin learns it from players: whoever goes
//! through a portal links the portal they went in by with the one they came out of
//! (saved, both ways). Track laid into a portal nobody has gone through yet says so.

use crate::contraption;
use crate::kinetics::{Dir, Pos};
use crate::processing::save_thing;
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};

pub const PORTAL: &str = "minecraft:nether_portal";

thread_local! {
    /// Portal block (in one portal) -> portal block it leads to, both ways.
    static LINKS: RefCell<HashMap<Key, Key>> = RefCell::new(HashMap::new());
    /// Players on their way through a portal: the portal block they went in by.
    static GOING: RefCell<HashMap<i32, Key>> = RefCell::new(HashMap::new());
}

pub fn is_portal(dim: u8, p: Pos) -> bool {
    world::id(&contraption::block(dim, p)) == PORTAL
}

/// A portal block within `r` blocks of a place, the nearest.
fn portal_near(dim: u8, at: Pos, r: i32) -> Option<Pos> {
    let mut best: Option<(i32, Pos)> = None;
    for dx in -r..=r {
        for dy in -r..=r {
            for dz in -r..=r {
                let p = at.add(dx, dy, dz);
                let d = dx * dx + dy * dy + dz * dz;
                if best.is_some_and(|(b, _)| b <= d) {
                    continue;
                }
                if is_portal(dim, p) {
                    best = Some((d, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// The portal blocks of one portal, from one of them.
fn region(dim: u8, start: Pos) -> HashSet<Pos> {
    let mut seen = HashSet::from([start]);
    let mut q = VecDeque::from([start]);
    while let Some(p) = q.pop_front() {
        if seen.len() > 512 {
            break;
        }
        for d in Dir::ALL {
            let n = p.offset(d);
            if !seen.contains(&n) && is_portal(dim, n) {
                seen.insert(n);
                q.push_back(n);
            }
        }
    }
    seen
}

fn pos_of(l: &Location) -> Pos {
    Pos::new(l.x.floor() as i32, l.y.floor() as i32, l.z.floor() as i32)
}

pub fn load(k: Key, data: &str) {
    let n: Vec<i32> = data.split(',').filter_map(|v| v.parse().ok()).collect();
    if let [d, x, y, z] = n[..] {
        LINKS.with(|l| l.borrow_mut().insert(k, (d as u8, Pos::new(x, y, z))));
    }
}

fn link(a: Key, b: Key) {
    // One link for each portal: forget what either portal led to before.
    let (ra, rb) = (region(a.0, a.1), region(b.0, b.1));
    LINKS.with(|l| {
        let mut l = l.borrow_mut();
        let old: Vec<Key> = l.keys().filter(|k| (k.0 == a.0 && ra.contains(&k.1)) || (k.0 == b.0 && rb.contains(&k.1))).copied().collect();
        for k in old {
            l.remove(&k);
            crate::processing::delete_thing(&k);
        }
        l.insert(a, b);
        l.insert(b, a);
    });
    save_thing(&a, "portal", format!("{},{},{},{}", b.0, b.1.x, b.1.y, b.1.z));
    save_thing(&b, "portal", format!("{},{},{},{}", a.0, a.1.x, a.1.y, a.1.z));
}

/// `on-portal`: a player steps into a portal.
pub fn entering(entity: &Entity) {
    if entity.kind != "minecraft:player" {
        return;
    }
    let dim = state::dim_id(entity.location.dimension);
    if let Some(p) = portal_near(dim, pos_of(&entity.location), 1) {
        GOING.with(|g| g.borrow_mut().insert(entity.id, (dim, p)));
    }
}

/// `on-change-dimension`: a player came out of a portal: the two portals are linked.
pub fn arrived(player: &Player) {
    let Some(from) = GOING.with(|g| g.borrow_mut().remove(&player.id)) else { return };
    let dim = state::dim_id(player.location.dimension);
    if dim == from.0 {
        return;
    }
    if let Some(p) = portal_near(dim, pos_of(&player.location), 2) {
        link(from, (dim, p));
    }
}

/// Where the portal that `portal` belongs to leads: a block of the other portal.
fn leads_to(dim: u8, portal: Pos) -> Option<Key> {
    let r = region(dim, portal);
    LINKS.with(|l| l.borrow().iter().find(|(k, _)| k.0 == dim && r.contains(&k.1)).map(|(_, v)| *v))
}

/// The track piece that goes on from track running into `portal` the way `going`: in the
/// dimension the portal leads to, in front of the other portal (the middle of its bottom
/// row), and the way out of it. Portals standing the other way round turn the track.
pub fn exit(dim: u8, portal: Pos, going: Dir) -> Option<(u8, Pos, Dir)> {
    let (d2, q) = leads_to(dim, portal)?;
    let blocks = region(d2, q);
    let bottom = blocks.iter().map(|p| p.y).min()?;
    let mut row: Vec<Pos> = blocks.iter().filter(|p| p.y == bottom).copied().collect();
    // The portal stands along x when its blocks of one row have different x.
    let along_x = row.iter().any(|p| p.x != row[0].x);
    row.sort_by_key(|p| if along_x { p.x } else { p.z });
    let mid = row[(row.len() - 1) / 2];
    let out = match (along_x, going) {
        (true, Dir::North | Dir::South) | (false, Dir::East | Dir::West) => going,
        _ => going.cw(),
    };
    Some((d2, mid.offset(out), out))
}

/// Track laid into a portal: a first piece goes on from the portal it leads to, as Create's
/// portal track does.
pub fn track_placed(dim: u8, at: Pos, track: &str) {
    let Some(f) = world::prop(track, "facing").and_then(Dir::from_name) else { return };
    for going in [f, f.opposite()] {
        let portal = at.offset(going);
        if !is_portal(dim, portal) {
            continue;
        }
        let near = server::entities_near(state::block_pos(&(dim, at)).center(), 8.0);
        let tell = |text: &str| {
            for e in &near {
                if let Some(p) = server::get_player(e.id) {
                    p.send_action_bar(text);
                }
            }
        };
        match exit(dim, portal, going) {
            Some((d2, piece, out)) => {
                let there = contraption::block(d2, piece);
                if world::is_air(&there) {
                    let _ = server::set_block(state::block_pos(&(d2, piece)), &format!("{}[facing={}]", crate::train::TRACK, out.name()));
                }
                tell("§6Portal Track§7: the track goes on from the other side");
            }
            None => tell("§6Portal Track§7: §cgo through this portal once, so the track knows where it leads"),
        }
    }
}

/// Whether a track piece runs into a linked portal: the way it does, if so.
pub fn runs_into(dim: u8, at: Pos, to_dim: Option<u8>) -> Option<Dir> {
    let s = contraption::block(dim, at);
    let f = world::prop(&s, "facing").and_then(Dir::from_name)?;
    [f, f.opposite()].into_iter().find(|d| {
        let portal = at.offset(*d);
        is_portal(dim, portal) && leads_to(dim, portal).is_some_and(|(d2, _)| to_dim.is_none_or(|t| t == d2))
    })
}
