//! Nixie tubes (`content/redstone/nixieTube`).
//!
//! Each tube shows two characters on its front: the redstone signal it gets ("00" to "15"),
//! or its part of a name tag's text spread along a row of tubes facing the same way, read
//! from left to right. A dye colours the whole row.

use crate::kinetics::{Dir, Pos};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;

pub const NIXIE: &str = "create:nixie_tube";
const TAG: &str = "create_nixie";

/// Dye colours as text colours (`DyeColor.getTextColor`), orange first (Create's tube).
const COLORS: [(&str, u32); 16] = [
    ("orange", 0xFF681F),
    ("white", 0xF0F0F0),
    ("magenta", 0xFF00FF),
    ("light_blue", 0x9AC0CD),
    ("yellow", 0xFFFF00),
    ("lime", 0x00FF00),
    ("pink", 0xFF69B4),
    ("gray", 0x808080),
    ("light_gray", 0xD3D3D3),
    ("cyan", 0x00FFFF),
    ("purple", 0xA020F0),
    ("blue", 0x0000FF),
    ("brown", 0x8B4513),
    ("green", 0x00FF00),
    ("red", 0xFF0000),
    ("black", 0x101010),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Tube {
    pub facing: Dir,
    pub power: u8,
    /// The row's text (None: shows the signal), and this tube's place in the row.
    pub text: Option<String>,
    pub index: u32,
    pub color: u8,
    /// The text display showing it (not saved: made again).
    pub shown: Option<i32>,
}

impl Tube {
    fn new(facing: Dir, power: u8) -> Tube {
        Tube { facing, power, text: None, index: 0, color: 0, shown: None }
    }
}

fn encode(t: &Tube) -> String {
    format!("{}|{}|{}|{}|{}", t.facing.name(), t.power, t.index, t.color, t.text.as_deref().map(|s| format!("+{s}")).unwrap_or_default())
}

fn decode(s: &str) -> Option<Tube> {
    let mut p = s.splitn(5, '|');
    Some(Tube {
        facing: Dir::from_name(p.next()?)?,
        power: p.next()?.parse().ok()?,
        index: p.next()?.parse().ok()?,
        color: p.next()?.parse().ok()?,
        text: p.next().and_then(|t| t.strip_prefix('+')).map(|t| t.to_string()),
        shown: None,
    })
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    if let Some(t) = decode(data) {
        c.nixies.insert(k, t);
    }
}

fn save(c: &Create, k: &Key) {
    if let Some(t) = c.nixies.get(k) {
        save_thing(k, "nixie", encode(t));
    }
}

/// The two characters a tube shows (`updateDisplayedStrings`).
pub fn shown(t: &Tube) -> String {
    match &t.text {
        Some(text) => {
            let chars: Vec<char> = text.chars().collect();
            let at = |i: usize| chars.get(i).copied().unwrap_or(' ');
            format!("{}{}", at(t.index as usize * 2), at(t.index as usize * 2 + 1))
        }
        None => format!("{}{}", if t.power < 10 { '0' } else { '1' }, t.power % 10),
    }
}

/// Which way "right" runs along a row, for someone facing the tubes' front.
fn right(facing: Dir) -> Dir {
    facing.ccw()
}

/// The row a tube is in, from the left (`NixieTubeBlock.walkNixies`).
fn row(c: &Create, k: &Key) -> Vec<Key> {
    let Some(f) = c.nixies.get(k).map(|t| t.facing) else { return Vec::new() };
    let same = |p: &Pos| c.nixies.get(&(k.0, *p)).is_some_and(|t| t.facing == f);
    let mut start = k.1;
    while same(&start.offset(right(f).opposite())) {
        start = start.offset(right(f).opposite());
    }
    let mut out = Vec::new();
    let mut p = start;
    while same(&p) && out.len() < 64 {
        out.push((k.0, p));
        p = p.offset(right(f));
    }
    out
}

fn yaw(f: Dir) -> f32 {
    match f {
        Dir::South => 0.0,
        Dir::West => 90.0,
        Dir::North => 180.0,
        _ => -90.0,
    }
}

/// Puts the tube's text display in front of it, showing what it shows now.
fn show(c: &mut Create, k: &Key) {
    let Some(t) = c.nixies.get_mut(k) else { return };
    if let Some(id) = t.shown.take() {
        server::remove_entity(id);
    }
    let text = shown(t).replace('\\', "\\\\").replace('"', "\\\"");
    let color = COLORS[t.color as usize % 16].1;
    let o = Pos::new(0, 0, 0).offset(t.facing);
    let at = state::block_pos(k).center().offset(o.x as f64 * 0.51, -0.25, o.z as f64 * 0.51);
    let data = format!(
        "{{text:{{text:\"{text}\",color:\"#{color:06X}\"}},billboard:\"fixed\",background:0,shadow:1b,Rotation:[{}f,0f],transformation:{{left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f],translation:[0f,0f,0f],scale:[2.4f,2.4f,2.4f]}},brightness:{{sky:15,block:15}},Tags:[\"{TAG}\"]}}",
        yaw(t.facing)
    );
    if let Ok(id) = server::spawn_entity("minecraft:text_display", at, Some(&data)) {
        if let Some(t) = c.nixies.get_mut(k) {
            t.shown = Some(id);
        }
    }
}

/// Text displays left from before a restart.
fn clear_old(k: &Key) {
    for e in server::entities_near(state::block_pos(k).center(), 0.9) {
        if e.kind == "minecraft:text_display" && server::entity_data(e.id).is_some_and(|d| d.contains(TAG)) {
            server::remove_entity(e.id);
        }
    }
}

/// A block changed: tubes come and go.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let (o, n) = (world::id(old), world::id(new));
    if o == NIXIE && n != NIXIE {
        if let Some(id) = c.nixies.remove(&k).and_then(|t| t.shown) {
            server::remove_entity(id);
        }
        clear_old(&k);
        delete_thing(&k);
    }
    if n == NIXIE && !c.nixies.contains_key(&k) {
        let facing = world::prop(new, "facing").and_then(Dir::from_name).unwrap_or(Dir::North);
        let power = server::redstone_power(pos);
        c.nixies.insert(k, Tube::new(facing, power));
        save(c, &k);
        show(c, &k);
    }
}

/// After a restart, every loaded tube shows its text again.
pub fn tick(c: &mut Create) {
    if c.nixies.is_empty() || c.tick % 20 != 0 {
        return;
    }
    let keys: Vec<Key> = c.nixies.iter().filter(|(_, t)| t.shown.is_none()).map(|(k, _)| *k).collect();
    for k in keys {
        if world::loaded(&k) {
            clear_old(&k);
            show(c, &k);
        }
    }
}

/// `updateRedstoneStrength`: a signal clears custom text and shows the strength.
pub fn redstone(c: &mut Create, k: Key, power: u8) {
    let Some(t) = c.nixies.get_mut(&k) else { return };
    if t.power == power && t.text.is_none() {
        return;
    }
    t.power = power;
    t.text = None;
    save(c, &k);
    show(c, &k);
}

/// Spreads text along the row a tube is in (a name tag, or a display link).
pub fn set_row_text(c: &mut Create, k: Key, text: &str) {
    for (i, r) in row(c, &k).into_iter().enumerate() {
        let changed = c.nixies.get(&r).is_some_and(|t| t.text.as_deref() != Some(text) || t.index != i as u32);
        if !changed {
            continue;
        }
        if let Some(t) = c.nixies.get_mut(&r) {
            t.text = Some(text.to_string());
            t.index = i as u32;
        }
        save(c, &r);
        show(c, &r);
    }
}

/// Right-click with a named name tag (its text along the row) or a dye (the row's colour).
pub fn interact(c: &mut Create, player: &Player, k: Key, item: Option<&ItemStack>) -> bool {
    let Some(it) = item else { return false };
    if it.id == "minecraft:name_tag" {
        let Some(name) = &it.name else { return false };
        let text = strip(name);
        set_row_text(c, k, &text);
        server::play_sound("minecraft:block.amethyst_block.hit", player.location, 0.5, 1.4, Some(player.id));
        return true;
    }
    if let Some(color) = it.id.strip_prefix("minecraft:").and_then(|i| i.strip_suffix("_dye")) {
        let Some(n) = COLORS.iter().position(|(name, _)| *name == color) else { return false };
        for r in row(c, &k) {
            if let Some(t) = c.nixies.get_mut(&r) {
                t.color = n as u8;
            }
            save(c, &r);
            show(c, &r);
        }
        return true;
    }
    false
}

/// A name without its `§` formatting codes.
fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for ch in s.chars() {
        if skip {
            skip = false;
        } else if ch == '§' {
            skip = true;
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn describe(c: &Create, k: &Key) -> Option<String> {
    let t = c.nixies.get(k)?;
    Some(format!("§6Nixie Tube§7: shows §f\"{}\" §7| {}", shown(t), COLORS[t.color as usize % 16].0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_saving() {
        let mut t = Tube::new(Dir::East, 7);
        assert_eq!(shown(&t), "07");
        t.power = 15;
        assert_eq!(shown(&t), "15");
        t.text = Some("Hello".into());
        t.index = 2;
        assert_eq!(shown(&t), "o ");
        t.shown = None;
        assert_eq!(decode(&encode(&t)), Some(t));
        assert_eq!(strip("§6Gold§r!"), "Gold!");
    }
}
