//! The wand of symmetry (`content/equipment/symmetryWand`).
//!
//! Using the wand on a block puts its mirror beside that face; using it in the air turns
//! the mirror off, and sneaking opens a form to choose the kind of mirror. While a wand
//! with a mirror on is in the hotbar, every block the player places or breaks within 50
//! blocks of the mirror is placed or broken on the mirror's other sides too, turned the
//! way a mirror turns it. In survival each copy takes a block from the inventory.
//!
//! The mirror lives on the wand itself, in its custom data, as Create keeps it in the
//! wand's data components.

use crate::plugin::Create;
use crate::kinetics::{Dir, Pos};
use crate::state;
use crate::world;
use flint_plugin::prelude::*;

pub const WAND: &str = "create:wand_of_symmetry";
const DATA: &str = "create_mirror";
/// `CEquipment.maxSymmetryWandRange`.
const RANGE: f64 = 50.0;

/// The kinds of mirror (`SymmetryMirror`): a plane (XY or YZ), two crossed planes
/// (straight or diagonal) and three planes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    PlaneXY,
    PlaneYZ,
    CrossY,
    CrossD,
    Triple,
}

impl Kind {
    const ALL: [Kind; 5] = [Kind::PlaneXY, Kind::PlaneYZ, Kind::CrossY, Kind::CrossD, Kind::Triple];
    const NAMES: [&'static str; 5] = ["Plane (facing north-south)", "Plane (facing east-west)", "Two planes", "Two planes, diagonal", "Three planes"];

    fn index(self) -> usize {
        Kind::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }

    /// The ways it copies a block: flip x, flip z, swap x and z (the diagonal).
    fn flips(self) -> Vec<(bool, bool, bool)> {
        match self {
            Kind::PlaneXY => vec![(false, true, false)],
            Kind::PlaneYZ => vec![(true, false, false)],
            Kind::CrossY => vec![(true, false, false), (false, true, false), (true, true, false)],
            Kind::CrossD => vec![(false, false, true), (true, true, true), (true, true, false)],
            Kind::Triple => {
                let mut v = Vec::new();
                for s in [false, true] {
                    for x in [false, true] {
                        for z in [false, true] {
                            if x || z || s {
                                v.push((x, z, s));
                            }
                        }
                    }
                }
                v
            }
        }
    }
}

/// A wand's mirror.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mirror {
    pub dim: u8,
    pub at: Pos,
    pub kind: Kind,
    pub on: bool,
}

impl Mirror {
    fn encode(&self) -> String {
        format!("{} {} {} {} {} {}", self.dim, self.at.x, self.at.y, self.at.z, self.kind.index(), self.on as u8)
    }

    fn decode(s: &str) -> Option<Mirror> {
        let n: Vec<i32> = s.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        if n.len() != 6 {
            return None;
        }
        Some(Mirror { dim: n[0] as u8, at: Pos::new(n[1], n[2], n[3]), kind: *Kind::ALL.get(n[4] as usize)?, on: n[5] == 1 })
    }

    /// Where a block at `p` is copied to, and how it is turned.
    pub fn copies(&self, p: Pos) -> Vec<(Pos, (bool, bool, bool))> {
        self.kind
            .flips()
            .into_iter()
            .map(|f| (flip(p, self.at, f), f))
            .filter(|(q, _)| *q != p)
            .collect()
    }
}

fn flip(p: Pos, c: Pos, (fx, fz, swap): (bool, bool, bool)) -> Pos {
    let (mut dx, mut dz) = (p.x - c.x, p.z - c.z);
    if swap {
        (dx, dz) = (dz, dx);
    }
    if fx {
        dx = -dx;
    }
    if fz {
        dz = -dz;
    }
    Pos::new(c.x + dx, p.y, c.z + dz)
}

/// A block state as the mirror shows it (`BlockState.mirror`): sideways facings and axes.
pub fn turn_state(s: &str, (fx, fz, swap): (bool, bool, bool)) -> String {
    let mut out = s.to_string();
    for key in ["facing", "horizontal_facing"] {
        if let Some(v) = world::prop(s, key) {
            let (mut x, mut z) = match v {
                "north" => (0, -1),
                "south" => (0, 1),
                "east" => (1, 0),
                "west" => (-1, 0),
                _ => continue,
            };
            if swap {
                (x, z) = (z, x);
            }
            if fx {
                x = -x;
            }
            if fz {
                z = -z;
            }
            let n = match (x, z) {
                (0, -1) => "north",
                (0, 1) => "south",
                (1, 0) => "east",
                _ => "west",
            };
            out = out.replace(&format!("{key}={v}"), &format!("{key}={n}"));
        }
    }
    if swap {
        if let Some(a) = world::prop(s, "axis") {
            let b = match a {
                "x" => "z",
                "z" => "x",
                o => o,
            };
            out = out.replace(&format!("axis={a}"), &format!("axis={b}"));
        }
    }
    out
}

/// The mirror a wand carries.
pub fn mirror_of(stack: &ItemStack) -> Option<Mirror> {
    let comps = stack.components.as_deref()?;
    let at = comps.find(DATA)?;
    let rest = &comps[at + DATA.len()..];
    let open = rest.find('"')?;
    let close = rest[open + 1..].find('"')?;
    Mirror::decode(&rest[open + 1..open + 1 + close])
}

fn wand_with(m: &Mirror) -> ItemStack {
    let names = Kind::NAMES[m.kind.index()];
    let mut s = ItemStack::new(WAND, 1).components(&format!("{{\"minecraft:custom_data\":{{{DATA}:\"{}\"}}}}", m.encode()));
    s.lore = vec![format!("§7Mirror: §f{names}{}", if m.on { "" } else { " §8(off)" }), format!("§7At §f{} {} {}", m.at.x, m.at.y, m.at.z)];
    s
}

/// Puts a changed wand back in the slot the player holds it in.
fn set_held(player: &Player, m: &Mirror) {
    let inv = server::inventory(player.id);
    let held = player.held_item.as_ref();
    let slot = (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| held.is_some_and(|h| h.id == s.id && h.components == s.components))).or_else(|| (0..9u8).find(|i| inv.get(*i as usize).and_then(|s| s.as_ref()).is_some_and(|s| s.id == WAND)));
    if let Some(slot) = slot {
        let _ = server::set_slot(player.id, slot, Some(&wand_with(m)));
    }
}

/// The wand used on a block (`SymmetryWandItem.useOn`): the mirror goes beside the clicked
/// face, a plane turned the way the player faces.
pub fn use_on(player: &Player, pos: BlockPos, face: Direction) {
    let k = state::key(&pos);
    let f = crate::contraption::direction_name(face);
    let at = Dir::from_name(f).map(|d| k.1.offset(d)).unwrap_or(k.1);
    let old = player.held_item.as_ref().and_then(mirror_of);
    let yaw = player.location.yaw.rem_euclid(360.0);
    let north_south = !(45.0..135.0).contains(&yaw) && !(225.0..315.0).contains(&yaw);
    let kind = match old.map(|m| m.kind) {
        None | Some(Kind::PlaneXY) | Some(Kind::PlaneYZ) => {
            if north_south {
                Kind::PlaneXY
            } else {
                Kind::PlaneYZ
            }
        }
        Some(Kind::CrossY) | Some(Kind::CrossD) => {
            let a = yaw % 90.0;
            if a > 22.0 && a < 67.0 {
                Kind::CrossD
            } else {
                Kind::CrossY
            }
        }
        Some(Kind::Triple) => Kind::Triple,
    };
    set_held(player, &Mirror { dim: k.0, at, kind, on: true });
}

/// The wand used in the air: off (`SymmetryWandItem.use`), or with sneaking the form to
/// choose the kind of mirror.
pub fn use_air(c: &mut Create, player: &Player) {
    let Some(m) = player.held_item.as_ref().and_then(mirror_of) else { return };
    if player.sneaking {
        let form = Form::input("Wand of Symmetry")
            .dropdown("Mirror", &Kind::NAMES, m.kind.index() as u32)
            .submit("Done");
        if let Ok(id) = panels::show_form(player, &form) {
            c.wand_forms.insert(id, ());
        }
        return;
    }
    set_held(player, &Mirror { on: false, ..m });
}

pub fn form(player: &Player, values: Vec<FormValue>) {
    let Some(m) = player.held_item.as_ref().and_then(mirror_of) else { return };
    if let Some(FormValue::Choice(i)) = values.into_iter().next() {
        if let Some(k) = Kind::ALL.get(i as usize) {
            set_held(player, &Mirror { kind: *k, on: true, ..m });
        }
    }
}

/// Sets the kind of mirror on the held wand (the form's choice, for operators).
pub fn set_kind(player: &Player, index: usize) -> bool {
    let Some(m) = player.held_item.as_ref().and_then(mirror_of) else { return false };
    let Some(k) = Kind::ALL.get(index) else { return false };
    set_held(player, &Mirror { kind: *k, on: true, ..m });
    true
}

/// The mirrors that are on in a player's hotbar.
fn mirrors(player: &Player) -> Vec<Mirror> {
    // (Asked for every block that anybody places or breaks, and hardly anyone has a wand.)
    if server::count_items(player.id, WAND) == 0 {
        return Vec::new();
    }
    server::inventory(player.id).into_iter().take(9).flatten().filter(|s| s.id == WAND).filter_map(|s| mirror_of(&s)).filter(|m| m.on).collect()
}

fn near(m: &Mirror, dim: u8, p: Pos) -> bool {
    let (dx, dy, dz) = ((p.x - m.at.x) as f64, (p.y - m.at.y) as f64, (p.z - m.at.z) as f64);
    m.dim == dim && (dx * dx + dy * dy + dz * dz).sqrt() <= RANGE
}

/// A block placed near a mirror is placed on its other sides too (`SymmetryWandItem.apply`).
pub fn placed(c: &mut Create, player: &Player, pos: BlockPos, block: &str) {
    if c.mirroring {
        return;
    }
    let ms = mirrors(player);
    if ms.is_empty() {
        return;
    }
    let k = state::key(&pos);
    let creative = player.game_mode == GameMode::Creative;
    let item = world::id(block).to_string();
    c.mirroring = true;
    for m in ms.iter().filter(|m| near(m, k.0, k.1)) {
        for (q, f) in m.copies(k.1) {
            let at = state::block_pos(&(k.0, q));
            let here = server::get_block(at);
            let free = world::is_air(&here) || server::get_block_info(&here).is_some_and(|i| i.replaceable);
            if !free || !claims::player(&player.uuid, at) {
                continue;
            }
            if !creative && server::take_item(player.id, &item, 1) == 0 {
                continue;
            }
            let new = turn_state(block, f);
            if server::set_block(at, &new).is_ok() {
                c.changed(at, &here, &new);
            }
        }
    }
    c.mirroring = false;
}

/// A block broken near a mirror goes on its other sides too (`SymmetryWandItem.remove`).
pub fn broken(c: &mut Create, player: &Player, pos: BlockPos, block: &str) {
    if c.mirroring {
        return;
    }
    let ms = mirrors(player);
    if ms.is_empty() {
        return;
    }
    let k = state::key(&pos);
    let creative = player.game_mode == GameMode::Creative;
    c.mirroring = true;
    for m in ms.iter().filter(|m| near(m, k.0, k.1)) {
        for (q, _) in m.copies(k.1) {
            let at = state::block_pos(&(k.0, q));
            let here = server::get_block(at);
            if world::is_air(&here) || !claims::player(&player.uuid, at) || (!creative && world::id(&here) != world::id(block)) {
                continue;
            }
            if server::get_block_info(&here).is_some_and(|i| i.hardness < 0.0) {
                continue;
            }
            server::break_block(at, !creative);
        }
    }
    c.mirroring = false;
}

pub fn describe_held(stack: &ItemStack) -> Option<String> {
    let m = mirror_of(stack)?;
    Some(format!("{} at {} {} {}{}", Kind::NAMES[m.kind.index()], m.at.x, m.at.y, m.at.z, if m.on { "" } else { " (off)" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies() {
        let m = Mirror { dim: 0, at: Pos::new(10, 64, 10), kind: Kind::PlaneXY, on: true };
        assert_eq!(m.copies(Pos::new(12, 65, 13)), vec![(Pos::new(12, 65, 7), (false, true, false))]);
        let m = Mirror { kind: Kind::Triple, ..m };
        assert_eq!(m.copies(Pos::new(12, 64, 13)).len(), 7);
        let m = Mirror { kind: Kind::CrossD, ..m };
        let qs: Vec<Pos> = m.copies(Pos::new(12, 64, 13)).into_iter().map(|(q, _)| q).collect();
        assert!(qs.contains(&Pos::new(13, 64, 12)) && qs.contains(&Pos::new(7, 64, 8)) && qs.contains(&Pos::new(8, 64, 7)));
    }

    #[test]
    fn states() {
        assert_eq!(turn_state("minecraft:furnace[facing=north,lit=false]", (false, true, false)), "minecraft:furnace[facing=south,lit=false]");
        assert_eq!(turn_state("minecraft:oak_log[axis=x]", (false, false, true)), "minecraft:oak_log[axis=z]");
        assert_eq!(turn_state("minecraft:furnace[facing=east]", (false, true, false)), "minecraft:furnace[facing=east]");
    }

    #[test]
    fn data() {
        let m = Mirror { dim: 1, at: Pos::new(-3, 70, 12), kind: Kind::CrossY, on: true };
        assert_eq!(mirror_of(&wand_with(&m)), Some(m));
    }
}
