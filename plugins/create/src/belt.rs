//! Mechanical belts: laid between two shafts with the belt item (`BeltConnectorItem`),
//! turning as one part (`BeltBlockEntity`), carrying items along (`BeltInventory`) and
//! whatever stands on them (`BeltMovementHandler`).
//!
//! A belt is kept by its first segment, the controller, as Create keeps it: its segments
//! from start to end, which way it runs, its slope, and the items on it. Items are at a
//! position along the belt, 0 at the start's far edge to the belt's length at the end's,
//! and are shown as item entities that nothing picks up, moved each tick.

use crate::inv;
use crate::kinetics::{Axis, Dir, Kind, Orient, Part, Pos};
use crate::machines::{item_entities, STACK};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::recipes::{self, FanKind};
use crate::state::{self, Key, State};
use crate::{blocks, world};
use flint_plugin::prelude::*;

pub const CONNECTOR: &str = "create:belt_connector";
/// `maxBeltLength`.
pub const MAX_LENGTH: i32 = 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slope {
    Horizontal,
    Upward,
    Downward,
    Vertical,
    /// Between upright shafts, on its side.
    Sideways,
}

impl Slope {
    fn name(self) -> &'static str {
        match self {
            Slope::Horizontal => "h",
            Slope::Upward => "u",
            Slope::Downward => "d",
            Slope::Vertical => "v",
            Slope::Sideways => "s",
        }
    }
    fn parse(s: &str) -> Slope {
        match s {
            "u" => Slope::Upward,
            "d" => Slope::Downward,
            "v" => Slope::Vertical,
            "s" => Slope::Sideways,
            _ => Slope::Horizontal,
        }
    }
    fn verticality(self) -> i32 {
        match self {
            Slope::Upward => 1,
            Slope::Downward => -1,
            _ => 0,
        }
    }
}

/// `TransportedItemStack`.
#[derive(Clone, Debug)]
pub struct Item {
    pub pos: f32,
    pub id: String,
    pub count: u32,
    /// Held still by a machine working on it (a press, a deployer).
    pub locked: bool,
    pub inserted_at: i32,
    /// The side it came in from (None: from above).
    pub inserted_from: Option<Dir>,
    /// A fan's work on it: what, and ticks left (-1: nothing to do).
    pub fan: Option<(FanKind, i32)>,
    /// The item entity that shows it.
    pub shown: Option<i32>,
}

impl Item {
    fn new(pos: f32, id: &str, count: u32, at: i32, from: Option<Dir>) -> Item {
        Item { pos, id: id.to_string(), count, locked: false, inserted_at: at, inserted_from: from, fan: None, shown: None }
    }
}

#[derive(Clone, Debug)]
pub struct Belt {
    /// From start to end.
    pub segs: Vec<Pos>,
    /// `HORIZONTAL_FACING`: from start to end (for a vertical belt, which way its axis
    /// would run).
    pub facing: Dir,
    pub slope: Slope,
    /// The first entry is furthest along the way the belt moves (`beltMovementPositive`).
    pub items: Vec<Item>,
    pub positive: bool,
    /// Stale item entities from before a restart are cleared once.
    pub cleaned: bool,
    /// Segments in casing (`BeltBlockEntity.casing`), by index: true for brass.
    pub casings: Vec<(i32, bool)>,
}

impl Belt {
    pub fn len(&self) -> i32 {
        self.segs.len() as i32
    }
    /// `canTransportObjects`.
    pub fn carries(&self) -> bool {
        !matches!(self.slope, Slope::Vertical | Slope::Sideways)
    }
    fn index_of(&self, p: Pos) -> Option<i32> {
        self.segs.iter().position(|&s| s == p).map(|i| i as i32)
    }
    /// `BeltHelper.getPositionForOffset`.
    fn position_for(&self, offset: i32) -> Pos {
        if offset >= 0 && offset < self.len() {
            return self.segs[offset as usize];
        }
        if self.slope == Slope::Vertical {
            let up = if self.facing.positive() { 1 } else { -1 };
            return self.segs[0].add(0, offset * up, 0);
        }
        let (nx, _, nz) = self.facing.normal();
        let v = self.slope.verticality();
        self.segs[0].add(offset * nx, offset.clamp(0, self.len() - 1) * v, offset * nz)
    }
    /// `BeltHelper.getVectorForOffset`, raised to the top of the (full cube) segment: where
    /// an item at `offset` rests.
    fn location_for(&self, dim: u8, offset: f32) -> Location {
        let v = self.slope.verticality() as f32;
        let vertical = if offset < 0.5 { 0.0 } else { v * (offset.min(self.len() as f32 - 0.5) - 0.5) };
        let (nx, _, nz) = self.facing.normal();
        let c = state::block_pos(&(dim, self.segs[0])).center();
        c.offset(nx as f64 * (offset as f64 - 0.5), vertical as f64 + 0.5, nz as f64 * (offset as f64 - 0.5))
    }
}

/// `getBeltMovementSpeed`: blocks per tick.
fn movement_speed(rpm: f32) -> f32 {
    rpm / 480.0
}

/// `getDirectionAwareBeltMovementSpeed`.
fn direction_aware(rpm: f32, facing: Dir) -> f32 {
    let mut offset = if facing.positive() { 1.0 } else { -1.0 };
    if facing.axis() == Axis::X {
        offset = -offset;
    }
    movement_speed(rpm) * offset
}

/// The way items move along a belt turning at `rpm` (`getMovementFacing`).
fn movement_facing(rpm: f32, facing: Dir) -> Dir {
    if direction_aware(rpm, facing) >= 0.0 { facing } else { facing.opposite() }
}

// ---------------------------------------------------------------- saving

fn encode(b: &Belt) -> String {
    let segs: Vec<String> = b.segs.iter().map(|p| format!("{},{},{}", p.x, p.y, p.z)).collect();
    let items: Vec<String> = b.items.iter().map(|i| format!("{}*{}@{}", i.id, i.count, i.pos)).collect();
    let casings: Vec<String> = b.casings.iter().map(|(i, brass)| format!("{i}{}", if *brass { "b" } else { "a" })).collect();
    format!("{}|{}|{}|{}|{}|{}", b.facing.name(), b.slope.name(), b.positive as u8, segs.join(";"), items.join(";"), casings.join(";"))
}

pub fn load_belt(data: &str) -> Option<Belt> {
    let mut f = data.split('|');
    let facing = Dir::from_name(f.next()?)?;
    let slope = Slope::parse(f.next()?);
    let positive = f.next()? == "1";
    let segs: Vec<Pos> = f
        .next()?
        .split(';')
        .filter_map(|s| {
            let v: Vec<i32> = s.split(',').filter_map(|x| x.parse().ok()).collect();
            (v.len() == 3).then(|| Pos::new(v[0], v[1], v[2]))
        })
        .collect();
    let items = f
        .next()
        .unwrap_or("")
        .split(';')
        .filter_map(|s| {
            let (id, rest) = s.split_once('*')?;
            let (n, p) = rest.split_once('@')?;
            let pos: f32 = p.parse().ok()?;
            Some(Item::new(pos, id, n.parse().ok()?, pos as i32, None))
        })
        .collect();
    let casings = f
        .next()
        .unwrap_or("")
        .split(';')
        .filter_map(|s| {
            let brass = s.ends_with('b');
            Some((s.trim_end_matches(['a', 'b']).parse().ok()?, brass))
        })
        .collect();
    (segs.len() >= 2).then_some(Belt { segs, facing, slope, items, positive, cleaned: false, casings })
}

pub fn save(c: &Create, k: &Key) {
    if let Some(b) = c.belts.get(k) {
        save_thing(k, "belt", encode(b));
    }
}

/// Registers a loaded belt.
pub fn insert(c: &mut Create, k: Key, b: Belt) {
    for &s in &b.segs {
        c.belt_of.insert((k.0, s), k);
    }
    c.belts.insert(k, b);
}

// ---------------------------------------------------------------- laying a belt

/// `BeltConnectorItem.useOn`: the first click picks a shaft, the second lays the belt.
pub fn use_connector(c: &mut Create, player: &Player, k: Key) {
    let shaft_axis = |c: &Create, k: &Key| match c.parts.get(k) {
        Some(e) if e.part.kind == Kind::Shaft => match e.part.orient {
            Orient::Axis(a) => Some(a),
            _ => None,
        },
        _ => None,
    };
    if shaft_axis(c, &k).is_none() {
        return;
    }
    let first = c.belt_first.get(&player.id).copied().filter(|f| f.0 == k.0 && shaft_axis(c, f).is_some());
    let Some(first) = first else {
        c.belt_first.insert(player.id, k);
        server::send_action_bar(player.id, "§7Mechanical Belt: §fclick another shaft to connect");
        return;
    };
    if first == k {
        return;
    }
    c.belt_first.remove(&player.id);
    if let Err(why) = can_connect(c, first, k) {
        server::send_action_bar(player.id, &format!("§cCannot connect: {why}"));
        return;
    }
    create(c, first, k);
    crate::advancements::award(c, &player.name, "belt");
    if player.game_mode != GameMode::Creative {
        server::take_item(player.id, CONNECTOR, 1);
    }
}

/// `BeltConnectorItem.canConnect`.
fn can_connect(c: &Create, first: Key, second: Key) -> Result<(), &'static str> {
    let (a, b) = (first.1, second.1);
    let (x, y, z) = (b.x - a.x, b.y - a.y, b.z - a.z);
    if ((x * x + y * y + z * z) as f64) >= (MAX_LENGTH * MAX_LENGTH) as f64 {
        return Err("shafts are too far apart");
    }
    let axis_of = |k: &Key| match c.parts.get(k).map(|e| e.part.orient) {
        Some(Orient::Axis(a)) => a,
        _ => Axis::Y,
    };
    let axis = axis_of(&first);
    if axis.choose(x, y, z) != 0 {
        return Err("shafts must be aligned parallel");
    }
    let sames = (x.abs() == y.abs()) as i32 + (y.abs() == z.abs()) as i32 + (z.abs() == x.abs()) as i32;
    if sames != 1 {
        return Err("shafts must be straight or at a 45° angle");
    }
    if axis != axis_of(&second) {
        return Err("shafts must share the same axis");
    }
    if axis == Axis::Y && x != 0 && z != 0 {
        return Err("vertical shafts must be in a straight line");
    }
    let (s1, s2) = (c.theory.get(&first).copied().unwrap_or(0.0), c.theory.get(&second).copied().unwrap_or(0.0));
    if s1 != 0.0 && s2 != 0.0 && s1.signum() != s2.signum() {
        return Err("shafts are rotating in opposite directions");
    }
    let step = (x.signum(), y.signum(), z.signum());
    let mut p = a.add(step.0, step.1, step.2);
    let mut limit = 1000;
    while p != b && limit > 0 {
        limit -= 1;
        let k = (first.0, p);
        let ok = match c.parts.get(&k) {
            Some(e) => e.part.kind == Kind::Shaft && e.part.orient == Orient::Axis(axis),
            None => world::is_air(&world::block_at(&k, k.1)) || world::is_passable(&world::block_at(&k, k.1)),
        };
        if !ok {
            return Err("path is blocked");
        }
        p = p.add(step.0, step.1, step.2);
    }
    Ok(())
}

/// Lays a belt between two shafts without an item in hand (rig.rs).
pub fn lay(c: &mut Create, first: Key, second: Key) -> Result<(), &'static str> {
    let shaft = |k: &Key| c.parts.get(k).is_some_and(|e| e.part.kind == Kind::Shaft);
    if first == second || !shaft(&first) || !shaft(&second) {
        return Err("both ends must be shafts");
    }
    can_connect(c, first, second)?;
    create(c, first, second);
    Ok(())
}

/// `BeltConnectorItem.createBelts`.
fn create(c: &mut Create, start: Key, end: Key) {
    let dim = start.0;
    let (a, b) = (start.1, end.1);
    let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
    let slope = if dy != 0 {
        if dx != 0 || dz != 0 {
            if dy > 0 { Slope::Upward } else { Slope::Downward }
        } else {
            Slope::Vertical
        }
    } else {
        Slope::Horizontal
    };
    // `getFacingFromTo`.
    let belt_axis = if a.x == b.x { Axis::Z } else { Axis::X };
    let positive = if dx == 0 && dz == 0 { dy > 0 } else { belt_axis.choose(dx, 0, dz) > 0 };
    let mut facing = dir_of(belt_axis, positive);
    if dx == dz {
        // Straight up or down: the belt runs across the shafts.
        let shaft = match c.parts.get(&start).map(|e| e.part.orient) {
            Some(Orient::Axis(ax)) => ax,
            _ => Axis::X,
        };
        facing = dir_of(if shaft == Axis::X { Axis::Z } else { Axis::X }, positive);
    }
    // `getBeltChainBetween`.
    let mut segs = vec![a];
    let mut cur = a;
    let (nx, _, nz) = facing.normal();
    let mut limit = 1000;
    loop {
        cur = match slope {
            Slope::Vertical => cur.add(0, if positive { 1 } else { -1 }, 0),
            _ => cur.add(nx, slope.verticality(), nz),
        };
        if cur == b || limit == 0 {
            break;
        }
        limit -= 1;
        segs.push(cur);
    }
    segs.push(b);

    // Between upright shafts the belt lies on its side.
    let sideways = matches!(c.parts.get(&start).map(|e| e.part.orient), Some(Orient::Axis(Axis::Y)));
    let slope = if sideways { Slope::Sideways } else { slope };
    let (plain, pulley_kind) = if sideways { (Kind::SideBelt, Kind::SideBeltPulley) } else { (Kind::Belt, Kind::BeltPulley) };
    let ck = (dim, a);
    let belt = Belt { segs: segs.clone(), facing, slope, items: Vec::new(), positive: true, cleaned: true, casings: Vec::new() };
    insert(c, ck, belt);
    save(c, &ck);
    for (i, &p) in segs.iter().enumerate() {
        let k = (dim, p);
        let pulley = i == 0 || i == segs.len() - 1 || c.parts.get(&k).is_some_and(|e| e.part.kind == Kind::Shaft);
        let part = Part::new(if pulley { pulley_kind } else { plain }, Orient::Facing(facing));
        set_part(c, k, part);
    }
    let mid = state::block_pos(&(dim, segs[segs.len() / 2])).center();
    server::play_sound("minecraft:block.wool.place", mid, 0.5, 1.0, None);
}

fn dir_of(axis: Axis, positive: bool) -> Dir {
    match (axis, positive) {
        (Axis::X, true) => Dir::East,
        (Axis::X, false) => Dir::West,
        (Axis::Z, true) => Dir::South,
        (Axis::Z, false) => Dir::North,
        (Axis::Y, true) => Dir::Up,
        (Axis::Y, false) => Dir::Down,
    }
}

/// Puts a part's block at `k` and keeps the plugin's record of it in step.
fn set_part(c: &mut Create, k: Key, part: Part) {
    let pos = state::block_pos(&k);
    if server::set_block(pos, &blocks::block_id(part)).is_err() {
        return;
    }
    let st = c.parts.get(&k).map(|e| e.st.clone()).unwrap_or_default();
    if c.parts.get(&k).map(|e| e.part) != Some(part) {
        if c.parts.contains_key(&k) {
            c.parts.remove(&k);
            state::delete(&k);
        }
        c.add_part(k, part, State { running: false, ..st });
    }
    c.dirty.insert(k);
}

// ---------------------------------------------------------------- taking a belt apart

/// A segment's block is gone: the whole belt comes apart (`BeltBlock.onRemove`). Its
/// pulleys turn back into shafts and its items drop.
pub fn removed(c: &mut Create, k: Key, was_pulley: bool) {
    let Some(ck) = c.belt_of.get(&k).copied() else { return };
    let Some(b) = c.belts.remove(&ck) else { return };
    delete_thing(&ck);
    for &s in &b.segs {
        c.belt_of.remove(&(ck.0, s));
    }
    // Items fall off where they are.
    for it in &b.items {
        hide(it.shown);
        let at = b.location_for(ck.0, it.pos);
        let mut n = it.count;
        while n > 0 {
            let put = n.min(STACK);
            let _ = server::drop_item(&crate::assembly::stack(&it.id, put as u8), at);
            n -= put;
        }
    }
    let shaft_axis = match b.facing.axis() {
        _ if b.slope == Slope::Sideways => Axis::Y,
        Axis::X => Axis::Z,
        _ => Axis::X,
    };
    for &s in &b.segs {
        let sk = (ck.0, s);
        if sk == k {
            // The broken segment: a pulley leaves its shaft behind as an item.
            if was_pulley {
                let _ = server::drop_item(&ItemStack::new("create:shaft", 1), state::block_pos(&sk).center());
            }
            continue;
        }
        let Some(e) = c.parts.get(&sk) else { continue };
        if matches!(e.part.kind, Kind::BeltPulley | Kind::SideBeltPulley) {
            set_part(c, sk, Part::new(Kind::Shaft, Orient::Axis(shaft_axis)));
        } else if matches!(e.part.kind, Kind::Belt | Kind::SideBelt) {
            c.parts.remove(&sk);
            state::delete(&sk);
            c.dirty.insert(sk);
            let _ = server::set_block(state::block_pos(&sk), "minecraft:air");
        }
    }
}

// ---------------------------------------------------------------- going along with a structure

fn riding_key(uuid: &str) -> String {
    format!("cargobelt/{uuid}")
}

/// Belts whose every segment is lifted go along whole, with what lies on them; one that is
/// only partly on the structure comes apart as when it is broken. `middle` is the block
/// the structure turns round.
pub fn stash(c: &mut Create, dim: u8, blocks: &std::collections::HashSet<Pos>, middle: Pos, uuid: &str) {
    let whole: Vec<Key> = c.belts.iter().filter(|(k, b)| k.0 == dim && b.segs.iter().all(|s| blocks.contains(s))).map(|(k, _)| *k).collect();
    let mut kept = Vec::new();
    for ck in whole {
        let Some(mut b) = c.belts.remove(&ck) else { continue };
        delete_thing(&ck);
        for s in &mut b.segs {
            c.belt_of.remove(&(dim, *s));
            *s = Pos::new(s.x - middle.x, s.y - middle.y, s.z - middle.z);
        }
        for it in &mut b.items {
            hide(it.shown.take());
        }
        kept.push(encode(&b));
    }
    if !kept.is_empty() {
        crate::kept::set(&riding_key(uuid), kept.join("\n"));
    }
}

/// The structure has another entity now.
pub fn moved(old: &str, new: &str) {
    if let Some(v) = crate::kept::get(&riding_key(old)) {
        crate::kept::set(&riding_key(new), v);
    }
}

/// The saved copy of the belts a structure carried goes.
pub fn forget_riding(uuid: &str) {
    crate::kept::delete(&riding_key(uuid));
}

/// The belts a structure carried run again where it was put down; `place` tells where one
/// of its blocks landed.
pub fn land(c: &mut Create, dim: u8, uuid: &str, place: &dyn Fn(Pos) -> Pos) {
    let Some(kept) = crate::kept::get(&riding_key(uuid)) else { return };
    let zero = place(Pos::new(0, 0, 0));
    for mut b in kept.lines().filter_map(load_belt) {
        let turned = |d: Dir| {
            let p = place(Pos::new(0, 0, 0).offset(d));
            Dir::ALL.into_iter().find(|n| zero.offset(*n) == p)
        };
        for s in &mut b.segs {
            *s = place(*s);
        }
        // A belt tipped over, or one with a segment that was lost on the way, does not run.
        let whole = b.segs.iter().all(|s| c.parts.get(&(dim, *s)).is_some_and(|e| e.part.is_belt()));
        let (Some(facing), Some(Dir::Up), true) = (turned(b.facing), turned(Dir::Up), whole) else { continue };
        b.facing = facing;
        let ck = (dim, b.segs[0]);
        if b.segs.iter().any(|s| c.belt_of.contains_key(&(dim, *s))) {
            continue;
        }
        for s in &b.segs {
            c.dirty.insert((dim, *s));
        }
        insert(c, ck, b);
        save(c, &ck);
    }
}

// ---------------------------------------------------------------- showing items

pub fn hide(shown: Option<i32>) {
    if let Some(id) = shown {
        server::remove_entity(id);
        crate::deployer::set_shown(id, false);
    }
}

fn show(dim: u8, b: &mut Belt) {
    for i in 0..b.items.len() {
        let at = b.location_for(dim, b.items[i].pos);
        let it = &mut b.items[i];
        let alive = it.shown.and_then(server::get_entity);
        match alive {
            Some(e) if e.item.as_ref().is_some_and(|s| crate::assembly::id_of(s) == it.id && s.count as u32 == it.count.min(STACK)) => {
                if e.location.distance(&at) > 0.01 {
                    server::teleport(e.id, at);
                    server::set_velocity(e.id, Vec3::new(0.0, 0.0, 0.0));
                }
            }
            _ if !crate::world::in_play(&at) => {}
            _ => {
                hide(it.shown.take());
                if let Ok(id) = server::drop_item(&crate::assembly::stack(&it.id, it.count.min(STACK) as u8), at) {
                    let _ = server::merge_entity_data(id, "{NoGravity:1b,PickupDelay:32767s,Age:-32768s,Invulnerable:1b,Tags:[\"create_belt\"]}");
                    server::set_velocity(id, Vec3::new(0.0, 0.0, 0.0));
                    crate::deployer::set_shown(id, true);
                    it.shown = Some(id);
                }
            }
        }
    }
}

/// Item entities a belt showed before a restart.
fn clean(dim: u8, b: &Belt) {
    for &s in &b.segs {
        let top = state::block_pos(&(dim, s)).center().offset(0.0, 0.5, 0.0);
        for e in server::entities_near(top, 1.0) {
            if e.kind == "minecraft:item" && !crate::deployer::is_shown(e.id) && server::entity_data(e.id).is_some_and(|x| x.contains("create_belt")) {
                server::remove_entity(e.id);
            }
        }
    }
}

// ---------------------------------------------------------------- putting items on

/// `canInsertAtFromSide`.
fn can_insert_at(b: &Belt, rpm: f32, segment: i32, side: Option<Dir>) -> bool {
    let mf = movement_facing(rpm, b.facing);
    let mut seg_pos = segment as f32;
    if side == Some(mf.opposite()) {
        return false;
    }
    if side != Some(mf) {
        seg_pos += 0.5;
    } else if !b.positive {
        seg_pos += 1.0;
    }
    !b.items.iter().any(|s| s.inserted_at == segment && s.inserted_from == side && if b.positive { s.pos <= seg_pos + 1.0 } else { s.pos >= seg_pos - 1.0 })
}

/// `BeltInventory.insert`: keep the list ordered, furthest along first.
fn add(b: &mut Belt, it: Item) {
    let at = b.items.iter().position(|s| if b.positive { s.pos < it.pos } else { s.pos > it.pos }).unwrap_or(b.items.len());
    b.items.insert(at, it);
}

/// Puts items on the belt segment at `k` (`ItemHandlerBeltSegment.insertItem`, and
/// `BeltBlockEntity.tryInsertingFromSide` for `side`): what does not fit.
pub fn insert_at(c: &mut Create, k: &Key, side: Option<Dir>, id: &str, count: u32, simulate: bool) -> u32 {
    let Some(ck) = c.belt_of.get(k).copied() else { return count };
    let rpm = c.speed_at(&ck);
    let Some(b) = c.belts.get_mut(&ck) else { return count };
    if !b.carries() {
        return count;
    }
    let Some(index) = b.index_of(k.1) else { return count };
    if !can_insert_at(b, rpm, index, side) {
        return count;
    }
    let put = count.min(STACK);
    if simulate {
        return count - put;
    }
    let sign = direction_aware(rpm, b.facing).signum();
    let mut pos = index as f32 + 0.5 - sign / 16.0;
    let mf = movement_facing(rpm, b.facing);
    if let Some(s) = side.filter(|s| s.axis() == mf.axis()) {
        // From the back end: it starts at the edge (`tryInsertingFromSide`).
        let _ = s;
        pos = if direction_aware(rpm, b.facing) > 0.0 { index as f32 } else { index as f32 + 1.0 };
    }
    add(b, Item::new(pos, id, put, index, side));
    save(c, &ck);
    count - put
}

/// What is on the segment at `k` (`getStackAtOffset`).
pub fn stack_at(c: &Create, k: &Key) -> Option<(String, u32)> {
    let ck = c.belt_of.get(k)?;
    let b = c.belts.get(ck)?;
    let index = b.index_of(k.1)? as f32;
    b.items.iter().find(|s| s.pos > index && s.pos <= index + 1.0).map(|s| (s.id.clone(), s.count))
}

/// Takes up to `max` of the item on the segment at `k` that `accept` likes.
pub fn extract_at(c: &mut Create, k: &Key, max: u32, accept: &dyn Fn(&str) -> bool, simulate: bool) -> Option<(String, u32)> {
    let ck = *c.belt_of.get(k)?;
    let b = c.belts.get_mut(&ck)?;
    let index = b.index_of(k.1)? as f32;
    let i = b.items.iter().position(|s| s.pos > index && s.pos <= index + 1.0 && accept(&s.id))?;
    let take = b.items[i].count.min(max);
    let id = b.items[i].id.clone();
    if !simulate {
        b.items[i].count -= take;
        if b.items[i].count == 0 {
            let it = b.items.remove(i);
            hide(it.shown);
        }
        save(c, &ck);
    }
    Some((id, take))
}

/// Whether a block is a belt segment that carries items.
pub fn is_belt(c: &Create, k: &Key) -> bool {
    c.belt_of.get(k).and_then(|ck| c.belts.get(ck)).is_some_and(|b| b.carries())
}

// ---------------------------------------------------------------- using a belt

/// A right-click on a segment. Returns whether the belt used it.
pub fn interact(c: &mut Create, player: &Player, k: Key, held: Option<&ItemStack>) -> bool {
    let Some(ck) = c.belt_of.get(&k).copied() else { return false };
    match held {
        // An empty hand takes what is on the segment (`BeltBlock.useItemOn`).
        None => {
            let Some(b) = c.belts.get_mut(&ck) else { return false };
            let Some(index) = b.index_of(k.1) else { return false };
            let center = index as f32 + 0.5;
            let mut taken = Vec::new();
            b.items.retain(|it| {
                if (it.pos - center).abs() < 0.55 {
                    taken.push(it.clone());
                    false
                } else {
                    true
                }
            });
            for it in &taken {
                hide(it.shown);
                let mut n = it.count;
                while n > 0 {
                    let put = n.min(STACK);
                    if player.give_stack(&crate::assembly::stack(&it.id, put as u8)).is_err() {
                        let _ = server::drop_item(&crate::assembly::stack(&it.id, put as u8), player.location);
                    }
                    n -= put;
                }
            }
            if !taken.is_empty() {
                server::play_sound("minecraft:entity.item.pickup", state::block_pos(&k).center(), 0.2, 1.2, None);
                save(c, &ck);
            }
            true
        }
        // Andesite or brass casing encases the segment (`BeltBlock.useItemOn`).
        Some(s) if s.id == "create:andesite_casing" || s.id == "create:brass_casing" => {
            let brass = s.id == "create:brass_casing";
            let Some(b) = c.belts.get_mut(&ck) else { return false };
            let Some(index) = b.index_of(k.1) else { return false };
            b.casings.retain(|(i, _)| *i != index);
            b.casings.push((index, brass));
            save(c, &ck);
            server::play_sound(if brass { "minecraft:block.wood.place" } else { "minecraft:block.stone.place" }, state::block_pos(&k).center(), 0.75, 0.8, None);
            true
        }
        // A shaft on a plain segment makes it a pulley.
        Some(s) if s.id == "create:shaft" => {
            let Some(e) = c.parts.get(&k) else { return false };
            let pulley = match e.part.kind {
                Kind::Belt => Kind::BeltPulley,
                Kind::SideBelt => Kind::SideBeltPulley,
                _ => return false,
            };
            let part = Part::new(pulley, e.part.orient);
            set_part(c, k, part);
            if player.game_mode != GameMode::Creative {
                server::take_item(player.id, "create:shaft", 1);
            }
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- the belt at work

#[derive(Clone, Copy, PartialEq)]
enum Ending {
    Eject,
    Insert,
    Blocked,
}

impl Ending {
    fn margin(self) -> f32 {
        match self {
            Ending::Eject => 0.0,
            Ending::Insert => 0.25,
            Ending::Blocked => 0.45,
        }
    }
}

/// Where items go off the end: `DirectBeltInputBehaviour` blocks take them (another belt,
/// depots, chutes, basins, millstones, a funnel facing the belt), a solid block stops
/// them, and otherwise they fly off (`resolveEnding`).
fn resolve_ending(c: &Create, dim: u8, next: Pos, mf: Dir) -> Ending {
    let nk = (dim, next);
    if takes_from_belt(c, &nk, mf) {
        return Ending::Insert;
    }
    let s = world::block_at(&nk, nk.1);
    if world::is_air(&s) || world::is_passable(&s) {
        Ending::Eject
    } else {
        Ending::Blocked
    }
}

fn takes_from_belt(c: &Create, k: &Key, mf: Dir) -> bool {
    if is_belt(c, k) || c.depots.contains_key(k) || c.chutes.contains_key(k) || c.basins.contains_key(k) {
        return true;
    }
    if c.parts.get(k).is_some_and(|e| e.part.kind == Kind::Millstone) {
        return true;
    }
    // A funnel whose open side faces the belt passes items into what it is on.
    if let Some(f) = c.funnels.get(k) {
        return !f.extracting && crate::funnel::facing_of(k) == mf.opposite();
    }
    false
}

/// Hands an item to the block past the belt's end: what does not fit.
fn insert_into(c: &mut Create, k: &Key, mf: Dir, id: &str, count: u32) -> u32 {
    if is_belt(c, k) {
        return insert_at(c, k, Some(mf), id, count, false);
    }
    if c.funnels.contains_key(k) {
        return crate::funnel::insert_through(c, k, id, count);
    }
    let left = inv::insert(c, k, id, count, false);
    if left < count {
        crate::fluids::entered_drain(c, k, mf);
    }
    left
}

/// A machine above the segment wants to hold the item still and work on it
/// (`BeltProcessingBehaviour` two blocks up: a press or a deployer).
fn holds(c: &Create, dim: u8, seg: Pos, item: &str) -> bool {
    // An arm reaching for the segment (`BeltPoint.keepAlive`).
    if c.arm_locks.contains(&(dim, seg)) {
        return true;
    }
    let above = (dim, seg.add(0, 2, 0));
    // A spout with the fluid to fill it (`SpoutBlockEntity.onItemReceived`).
    if crate::fluids::spout_wants(c, &above, item) {
        return true;
    }
    let Some(e) = c.parts.get(&above) else { return false };
    if c.speed_at(&above) == 0.0 {
        return false;
    }
    match (e.part.kind, e.part.orient) {
        (Kind::Press, _) => recipes::pressing(item).is_some(),
        (Kind::Deployer, Orient::Facing(Dir::Down)) => crate::deployer::wants_on_belt(c, &above, item),
        _ => false,
    }
}

pub const ANDESITE_TUNNEL: &str = "create:andesite_tunnel";

/// What beside a belt takes items handed to it from `d`'s way (`DirectBeltInputBehaviour`,
/// `canInsertFromSide`): None when nothing there does, else what does not fit.
pub fn direct_insert(c: &mut Create, out: &Key, d: Dir, id: &str, count: u32, simulate: bool) -> Option<u32> {
    if let Some(ck) = c.belt_of.get(out).copied() {
        let b = c.belts.get(&ck)?;
        let rpm = c.speed_at(&ck);
        if !b.carries() || rpm == 0.0 || movement_facing(rpm, b.facing) == d.opposite() {
            return None;
        }
        return Some(insert_at(c, out, Some(d), id, count, simulate));
    }
    if let Some(f) = c.funnels.get(out) {
        if crate::funnel::facing_of(out) != d.opposite() || f.extracting {
            return None;
        }
        if !crate::funnel::passes(f, id) || world::powered(out) {
            return Some(count);
        }
        let behind: Key = (out.0, out.1.offset(d));
        return Some(inv::insert(c, &behind, id, count, simulate));
    }
    if c.depots.contains_key(out) || c.chutes.contains_key(out) || c.basins.contains_key(out) {
        let left = inv::insert(c, out, id, count, simulate);
        if !simulate && left < count {
            crate::fluids::entered_drain(c, out, d);
        }
        return Some(left);
    }
    None
}

fn side_output(c: &mut Create, out: &Key, d: Dir, id: &str, simulate: bool) -> bool {
    if let Some(b) = c.belt_of.get(out).and_then(|ck| c.belts.get(ck)) {
        if b.facing.axis() != d.axis() {
            return false;
        }
    }
    direct_insert(c, out, d, id, 1, simulate) == Some(0)
}

/// `flapTunnelsAndCheckIfStuck` for andesite tunnels: a stack coming under a tunnel that
/// has outputs on its sides leaves one item for each side. True when an output on a side
/// is full and the stack must wait.
enum TunnelHit {
    Pass,
    /// It waits at the end of its segment.
    Stuck,
    /// A brass tunnel took it to hand out.
    Taken,
}

fn tunnel_enter(c: &mut Create, ck: Key, i: usize, pos: f32, next: f32, positive: bool, mf: Dir) -> TunnelHit {
    let cur = pos as i32;
    let mut up = next as i32;
    if !positive && next == 0.0 {
        up = -1;
    }
    if cur == up || up < 0 || up >= c.belts[&ck].len() {
        return TunnelHit::Pass;
    }
    let dim = ck.0;
    let seg = c.belts[&ck].segs[up as usize];
    let tk = (dim, seg.add(0, 1, 0));
    let id = c.belts[&ck].items[i].id.clone();
    if c.tunnels.contains_key(&tk) {
        let count = c.belts[&ck].items[i].count;
        return match crate::tunnel::accept(c, &tk, mf.opposite(), &id, count) {
            Some(true) => TunnelHit::Taken,
            Some(false) => TunnelHit::Stuck,
            None => TunnelHit::Pass,
        };
    }
    if world::id(&server::get_block(state::block_pos(&tk))) != ANDESITE_TUNNEL {
        return TunnelHit::Pass;
    }
    for d in [mf.cw(), mf.ccw()] {
        if c.belts[&ck].items[i].count <= 1 {
            break;
        }
        // Another tunnel beside it closes that side.
        if is_tunnel(c, &(dim, tk.1.offset(d))) {
            continue;
        }
        let out = (dim, seg.offset(d));
        if !side_output(c, &out, d, &id, true) {
            // A side that takes items but is full holds the stack back.
            if has_side_output(c, &out, d) {
                return TunnelHit::Stuck;
            }
            continue;
        }
        side_output(c, &out, d, &id, false);
        c.belts.get_mut(&ck).unwrap().items[i].count -= 1;
    }
    TunnelHit::Pass
}

/// Whether a tunnel of either kind stands there.
pub fn is_tunnel(c: &Create, k: &Key) -> bool {
    c.tunnels.contains_key(k) || world::id(&server::get_block(state::block_pos(k))) == ANDESITE_TUNNEL
}

/// For a block standing on a flat belt: the segment under it, the way the belt carries
/// items, and its speed.
pub fn under(c: &Create, k: &Key) -> Option<(Key, Dir, f32)> {
    let seg = (k.0, k.1.add(0, -1, 0));
    let ck = c.belt_of.get(&seg)?;
    let b = c.belts.get(ck)?;
    if b.slope != Slope::Horizontal {
        return None;
    }
    let rpm = c.speed_at(ck);
    Some((seg, movement_facing(rpm, b.facing), rpm))
}

/// The axis of the belt under a block.
pub fn axis_under(c: &Create, k: &Key) -> Option<Axis> {
    let seg = (k.0, k.1.add(0, -1, 0));
    c.belt_of.get(&seg).and_then(|ck| c.belts.get(ck)).map(|b| b.facing.axis())
}

/// Whether there is an output on that side at all, full or not.
pub fn has_side_output(c: &Create, out: &Key, d: Dir) -> bool {
    if let Some(b) = c.belt_of.get(out).and_then(|ck| c.belts.get(ck)) {
        return b.facing.axis() == d.axis();
    }
    c.funnels.contains_key(out) || c.depots.contains_key(out) || c.chutes.contains_key(out) || c.basins.contains_key(out)
}

enum FunnelHit {
    Pass,
    /// A funnel facing against the flow holds the item at its entry.
    Stop(f32),
    /// The item went into the funnel.
    Gone,
}

/// `BeltFunnelInteractionHandler.checkForFunnels`: funnels standing on the segments the
/// item crosses this tick put it into what they are on.
fn check_funnels(c: &mut Create, ck: Key, i: usize, pos: f32, next: f32, positive: bool, mf: Dir) -> FunnelHit {
    let dim = ck.0;
    let len = c.belts[&ck].len();
    let step = if positive { 1 } else { -1 };
    let mut seg = (pos.floor() as i32).clamp(0, len - 1);
    while (if positive { seg as f32 <= next } else { seg as f32 + 1.0 >= next }) && seg >= 0 && seg < len {
        let here = seg;
        seg += step;
        let fk = (dim, c.belts[&ck].segs[here as usize].add(0, 1, 0));
        let Some(f) = c.funnels.get(&fk).cloned() else { continue };
        let ff = crate::funnel::facing_of(&fk);
        if matches!(ff, Dir::Up | Dir::Down) || ff == mf {
            continue;
        }
        // A funnel across the belt that was set to extract pushes items on instead.
        if ff.axis() != mf.axis() && f.extracting {
            continue;
        }
        let blocking = ff == mf.opposite();
        let mut entry = here as f32 + 0.5;
        if f.extended {
            entry += if positive { -0.499 } else { 0.499 };
        }
        let crossed = if positive { next > entry } else { next < entry };
        if !crossed {
            return FunnelHit::Pass;
        }
        let stop = if blocking { FunnelHit::Stop(entry) } else { FunnelHit::Pass };
        let (id, count) = {
            let it = &c.belts[&ck].items[i];
            (it.id.clone(), it.count)
        };
        if world::powered(&fk) || !crate::funnel::passes(&f, &id) {
            if blocking {
                return stop;
            }
            continue;
        }
        let behind: Key = (dim, fk.1.offset(ff.opposite()));
        let left = inv::insert(c, &behind, &id, count, false);
        if left == count {
            if blocking {
                return stop;
            }
            continue;
        }
        server::play_sound("minecraft:block.wooden_trapdoor.open", state::block_pos(&fk).center(), 0.3, 1.6, None);
        let b = c.belts.get_mut(&ck).unwrap();
        if left == 0 {
            let it = b.items.remove(i);
            hide(it.shown);
            return FunnelHit::Gone;
        }
        b.items[i].count = left;
        if blocking {
            return stop;
        }
    }
    FunnelHit::Pass
}

/// For a funnel standing on a belt: the segment under it and the way the belt carries
/// items (`BeltFunnelBlock.isOnValidBelt`, `getMovementFacing`).
pub fn under_funnel(c: &Create, fk: &Key) -> Option<(Key, Dir)> {
    let seg = (fk.0, fk.1.add(0, -1, 0));
    let ck = c.belt_of.get(&seg)?;
    let b = c.belts.get(ck)?;
    if b.slope != Slope::Horizontal {
        return None;
    }
    Some((seg, movement_facing(c.speed_at(ck), b.facing)))
}

/// The property of a belt's blocks that says which way its rubber is seen to go: `still`, `ahead` (the
/// way the block faces) or `back`.
pub const MOVING: &str = "moving";

thread_local! {
    /// Which way each belt near players was last shown to go.
    static LOOKS: std::cell::RefCell<state::KeyMap<Option<Dir>>> = std::cell::RefCell::default();
}

/// Has the blocks of the belts near players look the way they go.
fn show_moving(c: &Create) {
    let every_block = c.tick % 100 == 3;
    LOOKS.with(|l| {
        let mut looks = l.borrow_mut();
        looks.retain(|ck, _| c.belts.contains_key(ck));
        for (ck, b) in c.belts.iter().filter(|(ck, _)| world::loaded(ck) && world::in_play(&state::block_pos(ck).center())) {
            let rpm = c.speed_at(ck);
            let way = (rpm != 0.0 && b.carries()).then(|| movement_facing(rpm, b.facing));
            // (Blocks are also set anew one by one, as when a casing goes on: a look at each now and then.)
            if looks.insert(*ck, way) == Some(way) && !every_block {
                continue;
            }
            for s in &b.segs {
                set_moving(&(ck.0, *s), way);
            }
        }
    });
}

pub fn set_moving(k: &Key, way: Option<Dir>) {
    if !world::loaded(k) {
        return;
    }
    let pos = state::block_pos(k);
    let now = server::get_block(pos);
    if world::prop(&now, MOVING).is_none() || !now.starts_with("create:belt") {
        return;
    }
    let value = match way {
        None => "still",
        Some(d) if world::prop(&now, "facing") == Some(d.name()) => "ahead",
        Some(_) => "back",
    };
    let want = world::with_prop(&now, MOVING, value);
    if want != now {
        let _ = server::set_block(pos, &want);
    }
}

/// One tick of every belt (`BeltInventory.tick`, `BeltMovementHandler`).
pub fn tick(c: &mut Create) {
    if c.tick % 5 == 3 {
        show_moving(c);
    }
    let keys: Vec<Key> = c.belts.keys().copied().collect();
    for ck in keys {
        if !world::loaded(&ck) {
            continue;
        }
        let rpm = c.speed_at(&ck);
        let dim = ck.0;
        if !c.belts[&ck].cleaned {
            clean(dim, &c.belts[&ck]);
            c.belts.get_mut(&ck).unwrap().cleaned = true;
        }
        let carries = c.belts[&ck].carries();
        if carries {
            catch_items(c, ck, rpm);
            if rpm.abs() >= 1.0 {
                carry_entities(c, ck, rpm);
            }
        }
        let mut changed = false;
        if rpm != 0.0 && carries {
            changed = move_items(c, ck, rpm);
        }
        if let Some(b) = c.belts.get_mut(&ck) {
            show(dim, b);
        }
        if changed && c.tick % 20 == 0 {
            save(c, &ck);
        }
    }
}

fn move_items(c: &mut Create, ck: Key, rpm: f32) -> bool {
    let dim = ck.0;
    let speed = direction_aware(rpm, c.belts[&ck].facing);
    let positive = speed > 0.0;
    {
        let b = c.belts.get_mut(&ck).unwrap();
        if b.positive != positive {
            b.positive = positive;
            b.items.reverse();
        }
    }
    let horizontal = c.belts[&ck].slope == Slope::Horizontal;
    let mf = movement_facing(rpm, c.belts[&ck].facing);
    let len = c.belts[&ck].len() as f32;
    let mut ending: Option<Ending> = None;
    let mut changed = false;
    let mut i = 0;
    while i < c.belts[&ck].items.len() {
        let front = if i > 0 { Some(c.belts[&ck].items[i - 1].pos) } else { None };
        let (pos, locked, id) = {
            let it = &c.belts[&ck].items[i];
            (it.pos, it.locked, it.id.clone())
        };
        if locked {
            // Let go when the machine above is gone or done with it.
            let seg = c.belts[&ck].position_for(pos as i32);
            if !holds(c, dim, seg, &id) {
                c.belts.get_mut(&ck).unwrap().items[i].locked = false;
            }
            i += 1;
            continue;
        }
        let mut movement = speed;
        let mut no_movement = false;
        if let Some(fp) = front {
            let diff = fp - pos;
            if diff.abs() <= 1.0 {
                no_movement = true;
            }
            movement = if positive { movement.min(diff - 1.0) } else { movement.max(diff + 1.0) };
        }
        let mut to_end = if positive { len - pos } else { -pos };
        if to_end.abs() < movement.abs() + 1.0 {
            let e = *ending.get_or_insert_with(|| {
                let b = &c.belts[&ck];
                resolve_ending(c, dim, b.position_for(if positive { b.len() } else { -1 }), mf)
            });
            to_end += if positive { -e.margin() } else { e.margin() };
        }
        let limited = if positive { movement.min(to_end) } else { movement.max(to_end) };
        let next = pos + limited;

        // Tunnels split stacks as they come in (`BeltTunnelInteractionHandler`).
        if horizontal && !no_movement {
            match tunnel_enter(c, ck, i, pos, next, positive, mf) {
                TunnelHit::Pass => {}
                TunnelHit::Stuck => {
                    let b = c.belts.get_mut(&ck).unwrap();
                    b.items[i].pos = pos.floor() + if positive { 0.99 } else { 0.01 };
                    changed = true;
                    i += 1;
                    continue;
                }
                TunnelHit::Taken => {
                    let b = c.belts.get_mut(&ck).unwrap();
                    let it = b.items.remove(i);
                    hide(it.shown);
                    changed = true;
                    continue;
                }
            }
        }

        // Funnels on the belt take it as it passes (`BeltFunnelInteractionHandler`).
        if horizontal && !no_movement {
            match check_funnels(c, ck, i, pos, next, positive, mf) {
                FunnelHit::Pass => {}
                FunnelHit::Gone => {
                    changed = true;
                    continue;
                }
                FunnelHit::Stop(entry) => {
                    c.belts.get_mut(&ck).unwrap().items[i].pos = entry;
                    changed = true;
                    i += 1;
                    continue;
                }
            }
        }

        // Machines above catch it as it passes a segment's middle.
        if horizontal && !no_movement && (pos > 0.5 || positive) {
            let first = (pos + if positive { 0.5 } else { -0.5 }) as i32;
            let step = if positive { 1 } else { -1 };
            let mut seg = first;
            let mut caught = false;
            while if positive { seg as f32 + 0.5 <= next } else { seg as f32 + 0.5 >= next } {
                let sp = c.belts[&ck].position_for(seg);
                if seg >= 0 && seg < len as i32 && holds(c, dim, sp, &id) {
                    let it = &mut c.belts.get_mut(&ck).unwrap().items[i];
                    it.pos = seg as f32 + 0.5 + if positive { 1.0 / 512.0 } else { -1.0 / 512.0 };
                    it.locked = true;
                    caught = true;
                    changed = true;
                    break;
                }
                seg += step;
            }
            if caught {
                i += 1;
                continue;
            }
        }
        if no_movement {
            i += 1;
            continue;
        }
        c.belts.get_mut(&ck).unwrap().items[i].pos += limited;
        changed = true;
        if limited == movement {
            i += 1;
            continue;
        }
        // The end is reached.
        let b = &c.belts[&ck];
        let next_pos = b.position_for(if positive { b.len() } else { -1 });
        match ending.unwrap_or(Ending::Eject) {
            Ending::Insert => {
                let (iid, n) = (b.items[i].id.clone(), b.items[i].count);
                let left = insert_into(c, &(dim, next_pos), mf, &iid, n);
                if left == n {
                    i += 1;
                    continue;
                }
                let b = c.belts.get_mut(&ck).unwrap();
                if left == 0 {
                    let it = b.items.remove(i);
                    hide(it.shown);
                    continue;
                }
                b.items[i].count = left;
                i += 1;
            }
            Ending::Blocked => i += 1,
            Ending::Eject => {
                let b = c.belts.get_mut(&ck).unwrap();
                let it = b.items.remove(i);
                eject(dim, b, &it, rpm, mf);
                hide(it.shown);
            }
        }
    }
    changed
}

/// `BeltInventory.eject`: off the end, with the belt's speed and a little lift.
fn eject(dim: u8, b: &Belt, it: &Item, rpm: f32, mf: Dir) {
    let at = b.location_for(dim, it.pos);
    let speed = movement_speed(rpm).abs().max(1.0 / 8.0) as f64;
    let (nx, ny, nz) = mf.normal();
    let out = at.offset(0.0, 6.0 / 16.0 - 0.5 + 0.5, 0.0);
    let mut n = it.count;
    while n > 0 {
        let put = n.min(STACK);
        if let Ok(id) = server::drop_item(&crate::assembly::stack(&it.id, put as u8), out) {
            server::set_velocity(id, Vec3::new(nx as f64 * speed, ny as f64 * speed + 1.0 / 8.0, nz as f64 * speed));
        }
        n -= put;
    }
}

/// Items dropped on the belt go onto it (`BeltBlock.entityInside`).
fn catch_items(c: &mut Create, ck: Key, rpm: f32) {
    let dim = ck.0;
    let segs = c.belts[&ck].segs.clone();
    let mid = state::block_pos(&(dim, segs[segs.len() / 2])).center();
    let reach = segs.len() as f64 / 2.0 + 1.5;
    for it in item_entities(mid, reach) {
        if server::velocity(it.id).is_some_and(|v| v.y > 0.0) {
            continue;
        }
        let Some(&seg) = segs.iter().find(|s| {
            it.at.x >= s.x as f64 && it.at.x < s.x as f64 + 1.0 && it.at.z >= s.z as f64 && it.at.z < s.z as f64 + 1.0 && it.at.y >= s.y as f64 + 0.75 && it.at.y < s.y as f64 + 1.4
        }) else {
            continue;
        };
        let _ = rpm;
        let left = insert_at(c, &(dim, seg), None, &it.item, it.count, false);
        if left == it.count {
            continue;
        }
        crate::machines::replace_item(&it, left, &[]);
    }
}

/// Entities standing on the belt ride along (`BeltMovementHandler.transportEntity`).
fn carry_entities(c: &mut Create, ck: Key, rpm: f32) {
    let dim = ck.0;
    let b = &c.belts[&ck];
    let mid = state::block_pos(&(dim, b.segs[b.segs.len() / 2])).center();
    let reach = b.segs.len() as f64 / 2.0 + 2.0;
    let axis = b.facing.axis();
    let ms = movement_speed(rpm) as f64;
    // `movementDirection`: negative along x, positive along z.
    let (mx, mz) = if axis == Axis::X { (-ms, 0.0) } else { (0.0, ms) };
    let players = world::players();
    for e in server::entities_near(mid, reach) {
        if e.kind == "minecraft:item" || crate::deployer::is_shown(e.id) {
            continue;
        }
        let player = players.iter().find(|p| p.id == e.id);
        if player.is_some_and(|p| p.sneaking || p.game_mode == GameMode::Spectator) {
            continue;
        }
        let bx = e.location.x.floor() as i32;
        let bz = e.location.z.floor() as i32;
        let Some(&seg) = b.segs.iter().find(|s| s.x == bx && s.z == bz && e.location.y >= s.y as f64 + 0.75 && e.location.y < s.y as f64 + 1.5) else {
            continue;
        };
        // Keep to the middle of the belt.
        let diff = if axis == Axis::Z { seg.x as f64 + 0.5 - e.location.x } else { seg.z as f64 + 0.5 - e.location.z };
        if diff.abs() > 48.0 / 64.0 {
            continue;
        }
        let centering = diff * ms.abs().min(0.1) * 4.0;
        let (cx, cz) = if axis == Axis::Z { (centering, 0.0) } else { (0.0, centering) };
        let mut dy = 0.0;
        if b.slope != Slope::Horizontal {
            // Up or down the slope with the belt.
            let mf = movement_facing(rpm, b.facing);
            let up = (b.slope == Slope::Upward) == (mf == b.facing);
            dy = if up { ms.abs() } else { -ms.abs() };
        }
        if player.is_some() {
            server::set_velocity(e.id, Vec3::new(mx + cx, dy.max(0.0), mz + cz));
        } else {
            let to = e.location.offset(mx + cx, dy, mz + cz);
            server::teleport(e.id, to);
        }
    }
}

// ---------------------------------------------------------------- machines on belts

/// The item a machine above the segment holds still, if any.
pub fn held_item(c: &Create, k: &Key) -> Option<String> {
    let ck = c.belt_of.get(k)?;
    let b = c.belts.get(ck)?;
    let index = b.index_of(k.1)? as f32;
    b.items.iter().find(|s| s.locked && s.pos > index && s.pos <= index + 1.0).map(|s| s.id.clone())
}

/// The items on a belt segment within `within` of its middle (`handleCenteredProcessingOnAllItems`);
/// None when the block is no belt.
pub fn items_near_middle(c: &Create, k: &Key, within: f32) -> Option<Vec<String>> {
    let ck = c.belt_of.get(k)?;
    let b = c.belts.get(ck)?;
    let mid = b.index_of(k.1)? as f32 + 0.5;
    Some(b.items.iter().filter(|s| (s.pos - mid).abs() <= within).map(|s| s.id.clone()).collect())
}

/// A machine turns one of the held items into `made` (`TransportedResult`): the rest stay
/// held, the results go on along the belt, and the item is let go.
pub fn process_held(c: &mut Create, k: &Key, made: Vec<(String, u32)>) {
    let Some(ck) = c.belt_of.get(k).copied() else { return };
    let Some(b) = c.belts.get_mut(&ck) else { return };
    let Some(index) = b.index_of(k.1) else { return };
    let index = index as f32;
    let Some(i) = b.items.iter().position(|s| s.locked && s.pos > index && s.pos <= index + 1.0) else { return };
    let pos = b.items[i].pos;
    let from = b.items[i].inserted_from;
    let at = b.items[i].inserted_at;
    if b.items[i].count > 1 {
        b.items[i].count -= 1;
    } else {
        let it = b.items.remove(i);
        hide(it.shown);
    }
    // What was made goes in front and moves on; the rest stays held for the next go.
    for (id, n) in made.into_iter().rev() {
        b.items.insert(i, Item::new(pos, &id, n, at, from));
    }
    save(c, &ck);
}

/// A fan's air over a segment (`AirCurrent.tickAffectedHandlers`): every item on it is
/// processed (`FanProcessing.applyProcessing` for transported items).
pub fn fan_over(c: &mut Create, k: &Key, kind: FanKind) {
    let Some(ck) = c.belt_of.get(k).copied() else { return };
    let rpm = c.speed_at(&ck);
    let _ = rpm;
    let Some(index) = c.belts.get(&ck).and_then(|b| b.index_of(k.1)) else { return };
    let index = index as f32;
    let mut changed = false;
    let n = c.belts[&ck].items.len();
    for i in 0..n {
        let (id, count, pos, fan) = {
            let it = &c.belts[&ck].items[i];
            (it.id.clone(), it.count, it.pos, it.fan)
        };
        if !(pos > index && pos <= index + 1.0) {
            continue;
        }
        match fan {
            Some((k2, t)) if k2 == kind => {
                if t < 0 {
                    continue;
                }
                if t > 0 {
                    c.belts.get_mut(&ck).unwrap().items[i].fan = Some((kind, t - 1));
                    continue;
                }
            }
            _ => {
                let mut none = || 1.0;
                let t = if recipes::fan_process(kind, &id, &mut none).is_some() { 150 * ((count as i32 - 1) / 16 + 1) + 1 } else { -1 };
                c.belts.get_mut(&ck).unwrap().items[i].fan = Some((kind, t));
                continue;
            }
        }
        // Done: the whole stack turns.
        crate::advancements::note(k, "fan_processing");
        let mut made: Vec<(String, u32)> = Vec::new();
        for _ in 0..count {
            let out = recipes::fan_process(kind, &id, &mut || c.random()).unwrap_or_default();
            for (o, m) in out {
                match made.iter_mut().find(|(x, _)| x == o) {
                    Some(e) => e.1 += m as u32,
                    None => made.push((o.to_string(), m as u32)),
                }
            }
        }
        let b = c.belts.get_mut(&ck).unwrap();
        let it = &mut b.items[i];
        hide(it.shown.take());
        if let Some((first, rest)) = made.split_first() {
            it.id = first.0.clone();
            it.count = first.1;
            it.fan = None;
            let extra: Vec<Item> = rest.iter().map(|(o, m)| Item::new(pos, o, *m, it.inserted_at, it.inserted_from)).collect();
            for e in extra {
                add(b, e);
            }
        } else {
            it.count = 0;
        }
        changed = true;
    }
    if changed {
        c.belts.get_mut(&ck).unwrap().items.retain(|it| it.count > 0);
        save(c, &ck);
    }
}

/// `/create info` on a segment.
/// `BeltBlock.onWrenched`: a wrench takes a segment's casing off. False if it had none.
pub fn uncase(c: &mut Create, k: Key) -> bool {
    let Some(ck) = c.belt_of.get(&k).copied() else { return false };
    let Some(b) = c.belts.get_mut(&ck) else { return false };
    let Some(index) = b.index_of(k.1) else { return false };
    let before = b.casings.len();
    b.casings.retain(|(i, _)| *i != index);
    if b.casings.len() == before {
        return false;
    }
    save(c, &ck);
    server::play_sound("minecraft:block.wood.hit", state::block_pos(&k).center(), 0.7, 1.2, None);
    true
}

pub fn describe(c: &Create, k: &Key) -> String {
    let Some(ck) = c.belt_of.get(k) else { return String::new() };
    let Some(b) = c.belts.get(ck) else { return String::new() };
    let mut s = format!(" §7| {} long", b.len());
    if let Some((_, brass)) = b.index_of(k.1).and_then(|i| b.casings.iter().find(|(j, _)| *j == i)) {
        s += if *brass { " §7| §fbrass casing" } else { " §7| §fandesite casing" };
    }
    if let Some((id, n)) = stack_at(c, k) {
        s += &format!(" §7| holds §f{id} x{n}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn belt(len: i32, facing: Dir, slope: Slope) -> Belt {
        let (nx, _, nz) = facing.normal();
        let segs = (0..len).map(|i| Pos::new(i * nx, i * slope.verticality(), i * nz)).collect();
        Belt { segs, facing, slope, items: Vec::new(), positive: true, cleaned: true, casings: Vec::new() }
    }

    #[test]
    fn positions_along_a_belt() {
        let b = belt(4, Dir::East, Slope::Horizontal);
        assert_eq!(b.position_for(0), Pos::new(0, 0, 0));
        assert_eq!(b.position_for(4), Pos::new(4, 0, 0));
        assert_eq!(b.position_for(-1), Pos::new(-1, 0, 0));
        let up = belt(3, Dir::South, Slope::Upward);
        assert_eq!(up.position_for(2), Pos::new(0, 2, 2));
        // Past the top the next block is level with it.
        assert_eq!(up.position_for(3), Pos::new(0, 2, 3));
    }

    #[test]
    fn items_keep_their_spacing() {
        let mut b = belt(4, Dir::South, Slope::Horizontal);
        assert!(can_insert_at(&b, 16.0, 0, None));
        add(&mut b, Item::new(0.5, "minecraft:stone", 1, 0, None));
        assert!(!can_insert_at(&b, 16.0, 0, None));
        assert!(can_insert_at(&b, 16.0, 2, None));
        // From the side the belt moves away from, nothing goes in.
        let mf = movement_facing(16.0, Dir::South);
        assert!(!can_insert_at(&b, 16.0, 3, Some(mf.opposite())));
    }

    #[test]
    fn saved_and_loaded() {
        let mut b = belt(3, Dir::West, Slope::Downward);
        add(&mut b, Item::new(1.25, "minecraft:iron_ingot", 5, 1, None));
        b.casings = vec![(0, true), (2, false)];
        let back = load_belt(&encode(&b)).unwrap();
        assert_eq!(back.casings, b.casings);
        assert_eq!(back.segs, b.segs);
        assert_eq!(back.facing, Dir::West);
        assert_eq!(back.slope, Slope::Downward);
        assert_eq!((back.items[0].id.as_str(), back.items[0].count, back.items[0].pos), ("minecraft:iron_ingot", 5, 1.25));
        // Belts saved before casings still load.
        let old = "west|d|1|0,0,0;-1,-1,0|";
        assert!(load_belt(old).is_some_and(|b| b.casings.is_empty()));
    }
}
