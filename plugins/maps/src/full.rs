//! The map over the whole screen: a picture that Flint draws over the game (`show_full_picture`),
//! moved with the walking keys, the stick or the look, and a menu of what else it can do.
//!
//! The player is held still meanwhile, so their keys are free for the map: walking and looking
//! about move it, turning to another slot (the mouse wheel, the shoulder buttons, a tap on the
//! hotbar) zooms, jumping or a click opens the menu, and sneaking closes it. All of that is the
//! same on both editions. The middle of the screen is what one points at.

use crate::colors::{self, Rgb};
use crate::config::{DIMENSIONS, dim_index, dim_name};
use crate::markers::{self, Marker, own};
use crate::minimap::{self, EDGE, FRAME, NOTHING, Picture, WHITE};
use crate::render::{Layer, ZOOMS};
use crate::tile::SIDE;
use crate::Maps;
use flint_plugin::prelude::*;
use flint_plugin::{FormValue, FullPicture};
use panels::{Body, Card, Panel, Press, Tone};
use std::collections::{HashMap, HashSet};

const GOLD: u32 = 0xffe0_b04a;
/// The bars above and below the land.
const BAR: i32 = 12;
/// Java's picture fills any window; its sides are outside of narrow ones, so no words go there.
const JAVA: (i32, i32, i32) = (480, 240, 34);
/// Bedrock's fits on phones, or fills a television. (Flint sends it no larger one than 240x120.)
const BEDROCK: (i32, i32, i32) = (192, 96, 2);
const BEDROCK_LARGE: (i32, i32, i32) = (236, 118, 2);
/// The most colours the land may have, so that there is room for those of the signs.
const COLORS: usize = 90;
/// Zoom steps: pixels to a block, and blocks to a pixel. The last ones are the tiles' own levels.
const NEAREST: i32 = -2;
const FARTHEST: i32 = ZOOMS as i32 - 1;
/// How far a degree of looking about moves the map, in pixels.
const LOOK: f64 = 2.5;
/// So many ticks without a move, and the map is drawn in full detail.
const REST: u32 = 3;

/// Letters: how wide each is, and 11 rows of it (`tools/letters.py`).
const LETTERS: &[u8; 224 * 12] = include_bytes!("../assets/letters.bin");

fn letter(c: char) -> &'static [u8] {
    let n = (c as usize).wrapping_sub(0x20);
    let at = if n < 224 && (n == 0 || LETTERS[n * 12] > 0) { n } else { '?' as usize - 0x20 };
    &LETTERS[at * 12..at * 12 + 12]
}

fn advance(c: char) -> i32 {
    match letter(c)[0] {
        0 => 3,
        w => w as i32 + 1,
    }
}

pub fn wide(text: &str) -> i32 {
    text.chars().map(advance).sum::<i32>() - 1
}

/// The text, cut to so many pixels.
fn cut(text: &str, room: i32) -> String {
    if wide(text) <= room {
        return text.into();
    }
    let mut out = String::new();
    for c in text.chars() {
        if wide(&out) + advance(c) + wide("..") + 1 > room {
            break;
        }
        out.push(c);
    }
    out.trim_end().to_string() + ".."
}

/// Words whose capitals begin at `y`; with `edge`, a dark line around them, readable on any land.
fn write(p: &mut Picture, x: i32, y: i32, text: &str, c: u32, edge: bool) {
    let mut at = x;
    let mut dots = Vec::new();
    for ch in text.chars() {
        let l = letter(ch);
        for (r, bits) in l[1..].iter().enumerate() {
            dots.extend((0..8).filter(|b| bits >> (7 - b) & 1 == 1).map(|b| (at + b, y + r as i32 - 2)));
        }
        at += advance(ch);
    }
    if edge {
        for (x, y) in &dots {
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                p.set(x + dx, y + dy, FRAME);
            }
        }
    }
    dots.iter().for_each(|(x, y)| p.set(*x, *y, c));
}

/// Which land is on the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The block in the middle.
    pub x: f64,
    pub z: f64,
    /// Below 0: a block is 2 or 4 pixels wide; above, a pixel is 2, 4, ... blocks wide.
    pub zoom: i32,
}

impl Place {
    /// Pixels to a block.
    fn dense(&self) -> f64 {
        0.5f64.powi(self.zoom)
    }

    /// Pixels from the world's middle to the picture's left top.
    fn corner(&self, w: i32, h: i32) -> (i32, i32) {
        let d = self.dense();
        ((self.x * d).floor() as i32 - w / 2, (self.z * d).floor() as i32 - h / 2)
    }

    /// Where a block is on a picture.
    pub fn at(&self, w: i32, h: i32, x: i32, z: i32) -> (i32, i32) {
        let (d, (left, top)) = (self.dense(), self.corner(w, h));
        (((x as f64 + 0.5) * d).floor() as i32 - left, ((z as f64 + 0.5) * d).floor() as i32 - top)
    }

    /// The level of the tiles to take, and how many pixels wide one of their cells is.
    fn level(&self, coarse: bool) -> (u8, i32) {
        match self.zoom {
            z if z < 0 => (0, 1 << -z),
            z if coarse && z < FARTHEST => (z as u8 + 1, 2),
            z => (z as u8, 1),
        }
    }
}

/// Bring a picture down to so many colours: the most common ones, and for the others the nearest.
fn common_colors(pixels: &mut [u32], most: usize) {
    let mut count: HashMap<u32, u32> = HashMap::new();
    pixels.chunk_by(|a, b| a == b).for_each(|run| *count.entry(run[0]).or_default() += run.len() as u32);
    if count.len() <= most {
        return;
    }
    let mut all: Vec<(u32, u32)> = count.into_iter().map(|(c, n)| (n, c)).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    let (kept, rest) = all.split_at(most);
    let far = |a: u32, b: u32| (0..3).map(|i| ((a >> (8 * i) & 255) as i32 - (b >> (8 * i) & 255) as i32).pow(2)).sum::<i32>();
    let to: HashMap<u32, u32> = rest.iter().map(|(_, c)| (*c, kept.iter().map(|k| k.1).min_by_key(|k| far(*k, *c)).unwrap_or(*c))).collect();
    let mut last = (0, 0);
    for p in pixels {
        if last.0 != *p {
            last = (*p, to.get(p).copied().unwrap_or(*p));
        }
        *p = last.1;
    }
}

/// A line of dots, two on and one off. Only what is near the picture is walked.
fn line(p: &mut Picture, a: (i32, i32), b: (i32, i32), c: u32) {
    let (w, h) = (p.width as f64, p.height as f64);
    let (dx, dy) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
    // The part of the way that is inside (Liang and Barsky's way).
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (d, near, far) in [(dx, -a.0 as f64, w - a.0 as f64), (dy, -a.1 as f64, h - a.1 as f64)] {
        if d == 0.0 {
            if near > 0.0 || far < 0.0 {
                return;
            }
            continue;
        }
        let (s, t) = (near / d, far / d);
        from = from.max(s.min(t));
        to = to.min(s.max(t));
    }
    if from > to {
        return;
    }
    let long = dx.abs().max(dy.abs()).max(1.0);
    for n in (from * long) as i64..=(to * long) as i64 {
        if n % 3 < 2 {
            let k = n as f64 / long;
            p.set(a.0 + (dx * k).round() as i32, a.1 + (dy * k).round() as i32, c);
        }
    }
}

/// A place with a sign on the map.
#[derive(Clone, Debug, PartialEq)]
struct Sign {
    name: String,
    x: i32,
    z: i32,
    color: Rgb,
    /// None: a player's dot.
    icon: Option<String>,
    /// The key of their own waypoint.
    own: Option<String>,
}

/// What can be pressed in the menu.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Back,
    Close,
    Menu,
    New,
    Edit(String),
    Places,
    Go(u8, i32, i32),
    Me,
    Zoom(i32),
    Worlds,
    View(u8, Layer),
    Small,
    Web,
    Large,
}

/// A form for a waypoint: a new one at a place, or one there is, by its key.
pub enum Asked {
    New(u8, i32, i32, i32),
    Edit(String),
}

/// The map a player has open.
pub struct Full {
    dim: u8,
    layer: Layer,
    place: Place,
    /// Where they stood and looked when they opened it, and the slot they held.
    from: Location,
    slot: u32,
    held: bool,
    /// Which way they looked last, and until when a look put back is waited for.
    look: (f32, f32),
    settling: u32,
    /// Ticks since it last moved, how fast it goes, and whether it is drawn in full detail.
    rest: u32,
    speed: f64,
    /// How long looking about counts for nothing: a closed menu lets go of the mouse with a jump.
    quiet: u8,
    /// The jump key is down, so it does not count again.
    jump: bool,
    /// The menu, or a form, is over it: what its buttons do.
    menu: Option<HashMap<Press, Act>>,
    shown: Vec<u32>,
    /// Some of its land was still on its way when it was drawn last.
    gaps: bool,
}

/// The events that matter only while somebody has the map open. (Clicks matter with a map in the
/// hand as well.)
const ONLY_OPEN: [&str; 11] = [
    "on_hold_slot", "on_toggle_sneak", "on_swing", "on_block_hit", "on_block_break", "on_interact_entity", "on_swap_hands", "on_drop_item", "on_toggle_flight",
    "on_damage", "on_entity_damage",
];

impl Maps {
    pub fn has_full(&self, id: i32) -> bool {
        self.full.contains_key(&id)
    }

    /// Hear of clicks, blows and the like while a map is open, and not in between: each costs time,
    /// and there are many. To be called whenever one was opened or closed.
    pub fn listen(&mut self) {
        let wanted = !self.full.is_empty();
        if wanted == self.hears {
            return;
        }
        self.hears = wanted;
        let clicks = server::hear_with("on_interact", if wanted { &[] } else { &["minecraft:filled_map"] });
        for e in ONLY_OPEN.iter().map(|e| server::hear(e, wanted)).chain([clicks]).filter_map(Result::err) {
            flint_plugin::warn!("events cannot be switched: {e}");
        }
    }

    /// Opens the map, or closes it when it is open.
    pub fn open_full(&mut self, p: &Player) {
        if self.has_full(p.id) {
            return self.close_full(p.id);
        }
        if p.health <= 0.0 {
            return;
        }
        let dim = dim_index(p.location.dimension).filter(|_| self.render.draws(p.location.dimension));
        let Some(dim) = dim.or_else(|| (0..DIMENSIONS.len() as u8).find(|d| self.render.draws(DIMENSIONS[*d as usize].0))) else {
            return p.send_message("No worlds are enabled for map rendering on this server.");
        };
        // Whoever steers something goes on steering it: for them only the look moves the map.
        let held = server::vehicle(p.id).is_none();
        let (x, z) = if dim_index(p.location.dimension) == Some(dim) { (p.location.x, p.location.z) } else { (0.0, 0.0) };
        let full = Full {
            dim,
            layer: Layer::Surface,
            place: Place { x, z, zoom: 0 },
            from: p.location,
            slot: p.held_slot(),
            held,
            look: (p.location.yaw, p.location.pitch),
            settling: 0,
            rest: REST - 1,
            speed: 0.0,
            quiet: 0,
            jump: true,
            menu: None,
            shown: Vec::new(),
            gaps: false,
        };
        self.full.insert(p.id, full);
        if let Err(e) = self.draw_full(p, false) {
            self.full.remove(&p.id);
            return p.send_message(&e);
        }
        self.listen();
        if held {
            p.hold_still(true);
        }
    }

    pub fn close_full(&mut self, id: i32) {
        let Some(f) = self.full.remove(&id) else { return };
        self.listen();
        let _ = server::hide_full_picture(id);
        self.asked.retain(|_, a| a.0 != id);
        let Some(p) = server::online_players().into_iter().find(|p| p.id == id) else { return };
        self.panels.close(&p);
        if f.held {
            p.hold_still(false);
        }
        let _ = p.hold_slot(f.slot);
        // They look where they did, if they are still there.
        let (l, was) = (p.location, f.from);
        let near = l.dimension == was.dimension && (l.x - was.x).abs() + (l.y - was.y).abs() + (l.z - was.z).abs() < 0.1;
        if near && f.held && p.health > 0.0 && (l.yaw, l.pitch) != (was.yaw, was.pitch) {
            p.teleport(Location { yaw: was.yaw, pitch: was.pitch, ..l });
        }
    }

    /// Every tick: what the players with an open map do.
    pub fn full_turn(&mut self, players: &[Player]) {
        if self.full.is_empty() {
            return;
        }
        let gone: Vec<i32> = self.full.iter().filter(|(id, f)| !players.iter().any(|p| p.id == **id && p.health > 0.0 && p.location.dimension == f.from.dimension)).map(|f| *f.0).collect();
        gone.into_iter().for_each(|id| self.close_full(id));
        for p in players {
            if !self.has_full(p.id) {
                continue;
            }
            self.steer(p);
            let Some(f) = self.full.get(&p.id) else { continue };
            let bedrock = p.edition == Edition::Bedrock;
            let turn = self.tick + p.id as u64;
            // Bedrock draws a picture every three ticks at best, and has one size of pixels.
            let due = if f.rest == 0 || f.gaps { turn.is_multiple_of(if bedrock { 3 } else { 2 }) } else { f.rest == REST || turn.is_multiple_of(20) };
            if due {
                let sharp = f.rest >= REST;
                if let Err(e) = self.draw_full(p, sharp) {
                    flint_plugin::warn!("the full map: {e}");
                    self.close_full(p.id);
                }
            }
        }
    }

    fn steer(&mut self, p: &Player) {
        let keys = server::held_keys(p.id);
        let Some(f) = self.full.get_mut(&p.id) else { return };
        let look = (p.location.yaw, p.location.pitch);
        let turned = (((look.0 - f.look.0 + 180.0).rem_euclid(360.0) - 180.0) as f64, (look.1 - f.look.1) as f64);
        f.look = look;
        if f.settling > 0 {
            // They were made to look straight ahead: what comes before that arrives counts for nothing.
            f.settling = if look.1.abs() < 20.0 { 0 } else { f.settling - 1 };
            return;
        }
        if f.menu.is_some() {
            f.jump = true;
            f.quiet = 12;
            f.rest = (f.rest + 1).min(1000);
            return;
        }
        let turned = if f.quiet > 0 { (0.0, 0.0) } else { turned };
        f.quiet = f.quiet.saturating_sub(1);
        let bedrock = p.edition == Edition::Bedrock;
        let size = if bedrock { 0.5 } else { 1.0 };
        let (mut dx, mut dz) = (turned.0 * LOOK * size, turned.1 * LOOK * size);
        let mut open = false;
        if let Some(k) = keys {
            let way = |plus: bool, minus: bool| plus as i32 as f64 - minus as i32 as f64;
            let (x, z) = if f.held { (way(k.right, k.left), way(k.backward, k.forward)) } else { (0.0, 0.0) };
            // Slow at first, to point at something; sprinting is faster.
            f.speed = if (x, z) == (0.0, 0.0) { 0.0 } else { (f.speed + 0.5).clamp(2.0, 9.0) };
            let speed = f.speed * size * if k.sprint { 2.0 } else { 1.0 };
            (dx, dz) = (dx + x * speed, dz + z * speed);
            open = f.held && k.jump && !f.jump;
            f.jump = k.jump;
        }
        if dx.abs() + dz.abs() > 0.2 {
            let blocks = 1.0 / f.place.dense();
            f.place.x = (f.place.x + dx * blocks).clamp(-3e7, 3e7);
            f.place.z = (f.place.z + dz * blocks).clamp(-3e7, 3e7);
            f.rest = 0;
        } else {
            f.rest = (f.rest + 1).min(1000);
            if f.held && f.rest > 1 && look.1.abs() > 60.0 {
                // Nobody can look further down than down: the head goes back while it rests.
                f.settling = 20;
                p.teleport(Location { pitch: 0.0, ..p.location });
            }
        }
        if open {
            self.full_menu(p);
        }
    }

    /// They turned to another slot: the wheel up, or a slot further left, comes nearer.
    pub fn full_slot(&mut self, p: &Player, slot: u32, was: u32) {
        let step = match slot as i32 - was as i32 {
            0 => return,
            8 => -1,
            -8 => 1,
            d => d.signum(),
        };
        self.zoom_full(p.id, step);
    }

    fn zoom_full(&mut self, id: i32, step: i32) {
        if let Some(f) = self.full.get_mut(&id).filter(|f| f.menu.is_none()) {
            let zoom = (f.place.zoom + step).clamp(NEAREST, FARTHEST);
            if zoom != f.place.zoom {
                f.place.zoom = zoom;
                f.rest = 0;
            }
        }
    }

    // ---------- the picture ----------

    fn large(&self, id: i32) -> bool {
        self.visitors.get(&id).is_some_and(|v| v.choice.large)
    }

    fn sheet(&self, p: &Player) -> (i32, i32, i32) {
        match p.edition {
            Edition::Java => JAVA,
            Edition::Bedrock if self.large(p.id) => BEDROCK_LARGE,
            Edition::Bedrock => BEDROCK,
        }
    }

    /// The land for a picture, row by row.
    fn full_land(&mut self, dim: u8, layer: Layer, place: &Place, w: i32, h: i32, coarse: bool) -> Vec<u32> {
        let mut out = vec![NOTHING; (w * h) as usize];
        let (level, big) = place.level(coarse);
        let (left, top) = place.corner(w, h);
        let side = SIDE as i32 * big;
        for tz in top.div_euclid(side)..=(top + h - 1).div_euclid(side) {
            for tx in left.div_euclid(side)..=(left + w - 1).div_euclid(side) {
                let Some(land) = self.land(dim, layer, level, tx, tz) else { continue };
                let (x0, x1) = ((tx * side - left).max(0), ((tx + 1) * side - left).min(w));
                for y in (tz * side - top).max(0)..((tz + 1) * side - top).min(h) {
                    let from = &land[((y + top - tz * side) / big) as usize * SIDE..][..SIDE];
                    let to = &mut out[(y * w + x0) as usize..(y * w + x1) as usize];
                    let first = x0 + left - tx * side;
                    if big == 1 {
                        to.copy_from_slice(&from[first as usize..][..to.len()]);
                    } else {
                        to.iter_mut().zip(first..).for_each(|(c, x)| *c = from[(x / big) as usize]);
                    }
                }
            }
        }
        out
    }

    /// Everything with a sign in the world on the map, what matters most to the player first.
    fn signs(&self, p: &Player, dim: u8) -> Vec<Sign> {
        let world = dim_name(DIMENSIONS[dim as usize].0);
        let Some(v) = self.visitors.get(&p.id) else { return Vec::new() };
        let of = |m: &Marker, own: Option<&String>| Sign { name: m.name.clone(), x: m.x, z: m.z, color: markers::color(&m.color).unwrap_or([255; 3]), icon: Some(m.icon.clone()), own: own.cloned() };
        let mut out: Vec<Sign> = v.waypoints.iter().filter(|m| m.1.world == world).map(|(k, m)| of(m, Some(k))).collect();
        out.extend(v.choice.death.iter().filter(|d| d.0 == world).map(|(_, x, _, z)| Sign { name: "Death Point".into(), x: *x, z: *z, color: [0xf2; 3], icon: Some("skull".into()), own: None }));
        out.extend(self.markers.only_for(&p.uuid).filter(|m| m.world == world).map(|m| of(m, None)));
        out.extend(self.markers.all().filter(|m| m.world == world).map(|m| of(m, None)));
        if self.cfg.minimap.players {
            let players = server::online_players();
            for o in self.visible(&players).into_iter().filter(|o| o.id != p.id && dim_index(o.location.dimension) == Some(dim)) {
                out.push(Sign { name: o.name.clone(), x: o.location.x.floor() as i32, z: o.location.z.floor() as i32, color: [0xf2, 0xc9, 0x3a], icon: None, own: None });
            }
        }
        out
    }

    fn draw_full(&mut self, p: &Player, sharp: bool) -> Result<(), String> {
        let Some(f) = self.full.get(&p.id) else { return Ok(()) };
        let (dim, layer, place, from, held) = (f.dim, f.layer, f.place, f.from, f.held);
        let (w, h, side) = self.sheet(p);
        let bedrock = p.edition == Edition::Bedrock;
        self.gaps = false;
        let mut land = self.full_land(dim, layer, &place, w, h, !sharp && !bedrock);
        let gaps = self.gaps;
        if gaps && sharp && !bedrock {
            // Better all of it in less detail for now.
            land = self.full_land(dim, layer, &place, w, h, true);
        }
        self.full.entry(p.id).and_modify(|f| f.gaps = gaps);
        common_colors(&mut land, COLORS);
        let mut pic = Picture { width: w, height: h, pixels: land };
        let world = dim_name(DIMENSIONS[dim as usize].0);
        for a in self.markers.all_areas().filter(|a| a.world == world) {
            let c = 0xff00_0000 | colors::number(markers::color(&a.color).unwrap_or([255; 3]));
            let at: Vec<(i32, i32)> = a.points.iter().map(|(x, z)| place.at(w, h, *x, *z)).collect();
            (0..at.len()).for_each(|i| line(&mut pic, at[i], at[(i + 1) % at.len()], c));
        }
        let signs = self.signs(p, dim);
        draw_signs(&mut pic, &place, &signs);
        if dim_index(from.dimension) == Some(dim) {
            let (x, y) = place.at(w, h, p.location.x.floor() as i32, p.location.z.floor() as i32);
            minimap::arrow(&mut pic, x, y, if held { from.yaw } else { p.location.yaw });
        }
        let pointed = pointed(&signs, &place, w, h).map(|s| s.name.clone());
        let name = match layer {
            Layer::Caves => "Caves",
            Layer::Surface => DIMENSIONS[dim as usize].2,
        };
        let hint = match (bedrock, held) {
            (false, true) => "Move: WASD or mouse    Zoom: wheel    Menu: Space or click    Close: Shift",
            (false, false) => "Move: mouse    Zoom: wheel    Menu: click",
            (true, true) => "Jump: menu   Hotbar: zoom   Sneak: close",
            (true, false) => "Look: move   Hotbar: zoom   Hit: menu",
        };
        dress(&mut pic, &place, side, name, pointed.as_deref(), hint);
        minimap::few_colors(&mut pic, 128);
        let Some(f) = self.full.get_mut(&p.id) else { return Ok(()) };
        if f.shown == pic.pixels {
            return Ok(());
        }
        let picture = FullPicture { width: w as u16, height: h as u16, scale: if bedrock { 2 } else { 1 }, pixels: pic.pixels };
        server::show_full_picture(p.id, &picture)?;
        f.shown = picture.pixels;
        Ok(())
    }

    // ---------- the menu ----------

    fn show_over(&mut self, p: &Player, panel: Panel, acts: HashMap<Press, Act>) {
        let Some(f) = self.full.get_mut(&p.id) else { return };
        f.menu = Some(acts);
        if let Err(e) = self.panels.show(p, panel) {
            f.menu = None;
            p.send_message(&e);
        }
    }

    pub fn full_menu(&mut self, p: &Player) {
        let Some(f) = self.full.get(&p.id) else { return };
        if f.menu.is_some() {
            return;
        }
        let (w, h, _) = self.sheet(p);
        let signs = self.signs(p, f.dim);
        let near = pointed(&signs, &f.place, w, h).and_then(|s| Some((s.name.clone(), s.own.clone()?)));
        let icon = |name: &str| format!("flint_panels:{name}");
        let (x, z) = (f.place.x.floor() as i32, f.place.z.floor() as i32);
        let mut all = Vec::new();
        if let Some((name, key)) = near {
            all.push((Card::new(&icon("tag"), "Edit Waypoint").tone(Tone::Gold).about(&format!("§7Edit or delete {name}")), Act::Edit(key)));
        }
        all.push((Card::new(&icon("plus"), "New Waypoint").tone(Tone::Green).about(&format!("§7Add a waypoint at {x}, {z}")), Act::New));
        all.push((Card::new(&icon("list"), "Markers").about("§7Jump to a waypoint or server marker"), Act::Places));
        all.push((Card::new(&icon("home"), "Center on Me").about("§7Return to your current position"), Act::Me));
        all.push((Card::new(&icon("compass"), "Dimensions").about("§7Switch dimension or cave view"), Act::Worlds));
        all.push((Card::new(&icon("find"), "Zoom In").about("§7Or switch hotbar slots"), Act::Zoom(-1)));
        all.push((Card::new(&icon("eye"), "Zoom Out").about("§7Or switch hotbar slots"), Act::Zoom(1)));
        all.push((Card::new(&icon("gear"), "Minimap").about("§7Configure minimap settings"), Act::Small));
        if p.edition == Edition::Bedrock {
            let (name, about) = if self.large(p.id) { ("Compact Size", "§7Sized for smaller screens") } else { ("Large Size", "§7Sized for TVs and monitors") };
            all.push((Card::new(&icon("sort"), name).about(about), Act::Large));
        }
        if server::web_address().is_some() || !self.cfg.public_url.is_empty() {
            all.push((Card::new(&icon("book"), "Web Map").about("§7Show the web map link in chat"), Act::Web));
        }
        let mut panel = Panel::new("Map", Body::Text(String::new()));
        let mut acts = HashMap::new();
        acts.extend(all.iter().enumerate().map(|(n, a)| (Press::Card(n), a.1.clone())));
        panel.body = Body::Wide(all.into_iter().map(|a| a.0).collect());
        panel.foot = vec![Some(Card::new(&icon("left"), "Back")), Some(Card::new(&icon("close"), "Close Map").tone(Tone::Red))];
        acts.extend([(Press::Foot(0), Act::Back), (Press::Foot(1), Act::Close)]);
        self.show_over(p, panel, acts);
    }

    fn places(&mut self, p: &Player) {
        let Some(f) = self.full.get(&p.id) else { return };
        let here = (f.dim, f.place.x, f.place.z);
        let mut all: Vec<(u8, Sign)> = (0..DIMENSIONS.len() as u8).filter(|d| self.render.draws(DIMENSIONS[*d as usize].0)).flat_map(|d| self.signs(p, d).into_iter().map(move |s| (d, s))).collect();
        let far = |d: u8, s: &Sign| (s.x as f64 - here.1).hypot(s.z as f64 - here.2) + if d == here.0 { 0.0 } else { 1e9 };
        // Their own first, then what is nearest.
        all.sort_by(|(a, s), (b, t)| t.own.is_some().cmp(&s.own.is_some()).then(far(*a, s).total_cmp(&far(*b, t))));
        all.truncate(200);
        let rows = all.iter().map(|(d, s)| {
            let way = if *d == here.0 { format!("{} blocks away", far(*d, s) as i64) } else { DIMENSIONS[*d as usize].2.into() };
            let icon = match (&s.icon, s.own.is_some()) {
                (None, _) => "people",
                (_, true) => "tag",
                _ => "compass",
            };
            Card::new(&format!("flint_panels:{icon}"), &s.name).value(&format!("{} {}   {way}", s.x, s.z))
        });
        let mut panel = Panel::new("Markers", Body::Rows(rows.collect()));
        panel.note = if all.is_empty() { "§7No markers yet. Use New Waypoint to add one.".into() } else { "§7Select a marker to center the map on it".into() };
        panel.foot = vec![Some(Card::new("flint_panels:left", "Back"))];
        let mut acts: HashMap<Press, Act> = all.iter().enumerate().map(|(n, (d, s))| (Press::Card(n), Act::Go(*d, s.x, s.z))).collect();
        acts.insert(Press::Foot(0), Act::Menu);
        self.show_over(p, panel, acts);
    }

    fn worlds_menu(&mut self, p: &Player) {
        let Some(f) = self.full.get(&p.id) else { return };
        let now = (f.dim, f.layer);
        let mut all = Vec::new();
        for (d, (_, _, name)) in (0..).zip(DIMENSIONS.iter()).filter(|(_, d)| self.render.draws(d.0)) {
            for layer in self.render.layers(d) {
                let name = if layer == Layer::Caves { "Caves" } else { name };
                let card = Card::new("flint_panels:compass", name).tone(if (d, layer) == now { Tone::Gold } else { Tone::Grey });
                all.push((card, Act::View(d, layer)));
            }
        }
        let acts = all.iter().enumerate().map(|(n, a)| (Press::Card(n), a.1.clone())).chain([(Press::Foot(0), Act::Menu)]).collect();
        let mut panel = Panel::new("Dimensions", Body::Wide(all.into_iter().map(|a| a.0).collect()));
        panel.foot = vec![Some(Card::new("flint_panels:left", "Back"))];
        self.show_over(p, panel, acts);
    }

    /// Something in the menu was pressed, or it was closed.
    pub fn full_pressed(&mut self, p: &Player, press: Press) {
        let Some(f) = self.full.get_mut(&p.id) else { return };
        let act = f.menu.take().and_then(|m| m.get(&press).cloned()).unwrap_or(Act::Back);
        // (A form on Bedrock is gone from the screen once it is answered, a menu on Java is not.)
        self.panels.close(p);
        f.rest = 0;
        match act {
            Act::Back => {}
            Act::Close => self.close_full(p.id),
            Act::Menu => self.full_menu(p),
            Act::Places => self.places(p),
            Act::Worlds => self.worlds_menu(p),
            Act::Zoom(step) => self.zoom_full(p.id, step),
            Act::Go(dim, x, z) => {
                (f.dim, f.layer) = (dim, if dim == f.dim { f.layer } else { Layer::Surface });
                (f.place.x, f.place.z) = (x as f64 + 0.5, z as f64 + 0.5);
            }
            Act::Me => {
                if let Some(dim) = dim_index(p.location.dimension) {
                    (f.dim, f.layer) = (dim, if dim == f.dim { f.layer } else { Layer::Surface });
                    (f.place.x, f.place.z) = (p.location.x, p.location.z);
                }
            }
            Act::View(dim, layer) => {
                // A block of the Nether stands for eight of the overworld.
                let nether = |d: u8| DIMENSIONS[d as usize].0 == Dimension::Nether;
                let times = match (nether(f.dim), nether(dim)) {
                    (false, true) if f.dim == 0 => 0.125,
                    (true, false) if dim == 0 => 8.0,
                    _ => 1.0,
                };
                (f.dim, f.layer) = (dim, layer);
                (f.place.x, f.place.z) = (f.place.x * times, f.place.z * times);
            }
            Act::Small => {
                self.close_full(p.id);
                self.settings(p);
            }
            Act::Web => {
                self.close_full(p.id);
                let url = &self.cfg.public_url;
                let port = server::web_address().and_then(|a| Some(a.rsplit(':').next()?.to_string())).unwrap_or_default();
                p.send_message(&if url.is_empty() { format!("Web map (port {port}): http://<server-address>:{port}") } else { format!("Web map: §b{url}") });
            }
            Act::Large => {
                let large = !self.large(p.id);
                self.change(p.id, |c| c.large = large);
            }
            Act::New => {
                let (dim, x, z) = (f.dim, f.place.x.floor() as i32, f.place.z.floor() as i32);
                let y = self.height(dim, x, z).unwrap_or(p.location.y.floor() as i32);
                let own = self.visitors.get(&p.id).map(|v| v.waypoints.keys().cloned().collect::<HashSet<_>>()).unwrap_or_default();
                let name = (1..).map(|n| format!("Waypoint {n}")).find(|n| !own.contains(&markers::key(n))).unwrap_or_default();
                self.ask(p, Asked::New(dim, x, y, z), &name, "pin", markers::COLORS[0].1);
            }
            Act::Edit(key) => {
                let Some(m) = self.visitors.get(&p.id).and_then(|v| v.waypoints.get(&key)).cloned() else { return };
                self.ask(p, Asked::Edit(key), &m.name, &m.icon, markers::color(&m.color).unwrap_or(markers::COLORS[0].1));
            }
        }
    }

    /// The height of the land at a place, where it is drawn.
    fn height(&mut self, dim: u8, x: i32, z: i32) -> Option<i32> {
        let side = SIDE as i32;
        // While the closest tile is on its way, one farther out does: they show it already.
        (0..ZOOMS).find_map(|zoom| {
            let (x, z) = (x >> zoom, z >> zoom);
            let k = (dim, Layer::Surface, zoom, x.div_euclid(side), z.div_euclid(side));
            let t = if zoom == 0 { self.render.tile(k) } else { self.render.in_memory(k) }?;
            let c = t.cells[z.rem_euclid(side) as usize * SIDE + x.rem_euclid(side) as usize];
            (c.block > 0).then_some(c.height as i32 + 1)
        })
    }

    fn ask(&mut self, p: &Player, what: Asked, name: &str, icon: &str, color: Rgb) {
        let colors = markers::COLORS.map(|c| c.0);
        let dye = markers::COLORS.iter().position(|c| c.1 == color).unwrap_or(0) as u32;
        let sign = markers::ICONS.iter().position(|i| *i == icon).unwrap_or(0) as u32;
        let edit = matches!(what, Asked::Edit(_));
        let mut form = Form::input(if edit { "Edit Waypoint" } else { "New Waypoint" }).text("Name", "My Base", name).dropdown("Color", &colors, dye).dropdown("Icon", &markers::ICONS, sign);
        if edit {
            form = form.toggle("Delete waypoint", false);
        }
        match panels::show_form(p, &form.submit("Save")) {
            Ok(n) => {
                self.asked.insert(n, (p.id, what));
                if let Some(f) = self.full.get_mut(&p.id) {
                    f.menu = Some(HashMap::new());
                }
            }
            Err(e) => p.send_message(&e),
        }
    }

    /// A waypoint's form was answered, or closed.
    pub fn full_answered(&mut self, p: &Player, what: Asked, response: &FormResponse) {
        if let Some(f) = self.full.get_mut(&p.id) {
            f.menu = None;
            f.rest = 0;
        }
        let FormResponse::Values(values) = response else { return };
        let [FormValue::Text(name), FormValue::Choice(dye), FormValue::Choice(sign), more @ ..] = values.as_slice() else { return };
        let name = name.trim();
        let Some(v) = self.visitors.get_mut(&p.id) else { return };
        let old = match &what {
            Asked::Edit(key) => v.waypoints.get(key).cloned(),
            Asked::New(..) => None,
        };
        if let (Some(m), [FormValue::Toggle(true)]) = (&old, more) {
            own::remove(&v.uuid, &mut v.waypoints, &m.name);
            return;
        }
        let (world, x, y, z) = match (&what, &old) {
            (Asked::New(dim, x, y, z), _) => (dim_name(DIMENSIONS[*dim as usize].0).to_string(), *x, *y, *z),
            (_, Some(m)) => (m.world.clone(), m.x, m.y, m.z),
            _ => return,
        };
        let taken = v.waypoints.contains_key(&markers::key(name)) && old.as_ref().is_none_or(|m| markers::key(&m.name) != markers::key(name));
        let told = if name.is_empty() || name.chars().count() > 48 {
            Err("Name must be 1 to 48 characters".into())
        } else if taken {
            Err(format!("You already have a waypoint named \"{name}\""))
        } else {
            let color = markers::COLORS.get(*dye as usize).unwrap_or(&markers::COLORS[0]).1;
            let icon = markers::ICONS.get(*sign as usize).unwrap_or(&"pin").to_string();
            // The old one goes first, so that there is room for it under its new name.
            old.iter().for_each(|m| {
                own::remove(&v.uuid, &mut v.waypoints, &m.name);
            });
            own::set(&v.uuid, &mut v.waypoints, Marker { name: name.into(), world, x, y, z, icon, color: format!("#{:06x}", colors::number(color)) })
        };
        if let Err(e) = told {
            p.send_message(&format!("{}{e}", flint_plugin::color::RED));
        }
    }

    /// Whether what a player does now is the map's: a click opens its menu.
    pub fn full_click(&mut self, p: &Player) -> bool {
        let open = self.has_full(p.id);
        if open {
            self.full_menu(p);
        }
        open
    }
}

/// The place one points at: the nearest to the middle, of those near it.
fn pointed<'a>(signs: &'a [Sign], place: &Place, w: i32, h: i32) -> Option<&'a Sign> {
    let far = |s: &Sign| {
        let (x, y) = place.at(w, h, s.x, s.z);
        (x - w / 2).abs().max((y - h / 2).abs())
    };
    signs.iter().filter(|s| far(s) <= 6).min_by_key(|s| far(s))
}

/// Signs, and their names where there is room: those that matter most take it first.
fn draw_signs(pic: &mut Picture, place: &Place, signs: &[Sign]) {
    let (w, h) = (pic.width, pic.height);
    let there: Vec<(&Sign, i32, i32)> = signs.iter().map(|s| (s, place.at(w, h, s.x, s.z))).filter(|(_, (x, y))| (-4..w + 4).contains(x) && (BAR..h - BAR).contains(y)).map(|(s, (x, y))| (s, x, y)).collect();
    let mut taken: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut names = Vec::new();
    for (s, x, y) in &there {
        let name = cut(&s.name, 90);
        let long = wide(&name);
        let place = (x - long / 2 - 1, y + 5, x + long / 2 + 2, y + 13);
        if place.3 < h - BAR && taken.iter().all(|t| place.2 < t.0 || place.0 > t.2 || place.3 < t.1 || place.1 > t.3) {
            taken.push(place);
            names.push((name, place.0 + 1, place.1 + 1));
        }
    }
    // The most important on top.
    for (s, x, y) in there.iter().rev() {
        minimap::sign_at(pic, *x, *y, s.icon.as_deref(), 0xff00_0000 | colors::number(s.color));
    }
    names.iter().for_each(|(name, x, y)| write(pic, *x, *y, name, WHITE, true));
}

/// The cross in the middle, and the bars above and below. No words nearer to the sides than `side`.
fn dress(pic: &mut Picture, place: &Place, side: i32, world: &str, pointed: Option<&str>, hint: &str) {
    let (w, h) = (pic.width, pic.height);
    let (cx, cy) = (w / 2, h / 2);
    for (grow, c) in [(1, FRAME), (0, WHITE)] {
        for d in (2 - grow)..=(4 + grow) {
            for s in -grow..=grow {
                [(d, s), (-d, s), (s, d), (s, -d)].into_iter().for_each(|(x, y)| pic.set(cx + x, cy + y, c));
            }
        }
    }
    pic.rect(0, 0, w, BAR - 1, FRAME);
    pic.rect(0, h - BAR + 1, w, BAR - 1, FRAME);
    pic.rect(0, BAR - 1, w, 1, GOLD);
    pic.rect(0, h - BAR, w, 1, GOLD);
    let spot = format!("{} {}", place.x.floor() as i32, place.z.floor() as i32);
    write(pic, side, 2, world, GOLD, false);
    write(pic, w - side - wide(&spot), 2, &spot, EDGE, false);
    if let Some(name) = pointed {
        let name = cut(name, w - 2 * side - 2 * wide(&spot).max(wide(world)) - 12);
        write(pic, cx - wide(&name) / 2, 2, &name, WHITE, false);
    }
    write(pic, cx - wide(hint) / 2, h - BAR + 3, hint, EDGE, false);
    // How far is far: a bar of a round number of blocks.
    let blocks = [10, 20, 50, 100, 200, 500, 1000, 2000].into_iter().rev().find(|b| *b as f64 * place.dense() <= 60.0).unwrap_or(10);
    let long = (blocks as f64 * place.dense()) as i32;
    let y = h - BAR - 5;
    pic.rect(side + 1, y - 1, long + 2, 4, FRAME);
    pic.rect(side + 2, y, long, 2, WHITE);
    write(pic, side + long + 6, y - 4, &format!("{blocks}"), WHITE, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_where_it_should_be_at_every_zoom() {
        for zoom in NEAREST..=FARTHEST {
            let p = Place { x: -100.0, z: 37.0, zoom };
            let (x, y) = p.at(480, 240, -100, 37);
            assert!((x - 240).abs() <= 2 && (y - 120).abs() <= 2, "{zoom}: {x} {y}");
            let far = p.at(480, 240, -100 + 64, 37).0 - x;
            assert_eq!(far, (64.0 * p.dense()) as i32, "{zoom}");
        }
        let near = Place { x: 0.0, z: 0.0, zoom: -2 };
        assert_eq!((near.level(true), near.level(false)), ((0, 4), (0, 4)));
        let far = Place { zoom: 3, ..near };
        assert_eq!((far.level(true), far.level(false)), ((4, 2), (3, 1)));
        assert_eq!(Place { zoom: FARTHEST, ..near }.level(true), (ZOOMS - 1, 1));
    }

    #[test]
    fn words_are_cut_to_fit() {
        assert_eq!(cut("Home", 90), "Home");
        let long = cut("The old lighthouse by the northern sea", 60);
        assert!(long.ends_with("..") && wide(&long) <= 60, "{long}");
        assert_eq!(wide("\u{4e2d}"), wide("?"));
        let hint = "Move: WASD or mouse    Zoom: wheel    Menu: Space or click    Close: Shift";
        assert!(wide(hint) <= JAVA.0 - 2 * JAVA.2, "{}", wide(hint));
        for hint in ["Jump: menu   Hotbar: zoom   Sneak: close", "Look: move   Hotbar: zoom   Hit: menu"] {
            assert!(wide(hint) <= BEDROCK.0 - 4, "{}", wide(hint));
        }
    }

    #[test]
    fn colours_come_down_to_the_common_ones() {
        let mut p: Vec<u32> = (0..1000).map(|i| 0xff00_0000 | if i % 4 == 0 { i } else { 0x80_0000 + i % 3 }).collect();
        common_colors(&mut p, 5);
        assert!(p.iter().collect::<HashSet<_>>().len() <= 5);
        assert_eq!(p[1], 0xff80_0001);
    }

    #[test]
    fn lines_from_far_away_are_cut_to_the_picture() {
        let mut p = Picture::new(30, 20, 0);
        line(&mut p, (-1_000_000, 10), (1_000_000, 10), 7);
        assert!(p.pixels[300..330].iter().filter(|c| **c == 7).count() >= 18);
        line(&mut p, (-50, -50), (-5, 90), 9);
        assert!(!p.pixels.contains(&9));
    }

    #[test]
    fn signs_and_bars_are_on_the_picture() {
        let place = Place { x: 0.0, z: 0.0, zoom: 0 };
        let sign = |name: &str, x, own: Option<&str>| Sign { name: name.into(), x, z: 0, color: [1, 2, 3], icon: Some("house".into()), own: own.map(String::from) };
        let signs = [sign("Base", 2, Some("base")), sign("Far", 80, None)];
        assert_eq!(pointed(&signs, &place, 192, 96).unwrap().name, "Base");
        assert!(pointed(&signs[1..], &place, 192, 96).is_none());
        let mut p = Picture::new(192, 96, NOTHING);
        draw_signs(&mut p, &place, &signs);
        dress(&mut p, &place, 2, "Overworld", Some("Base"), "Jump: menu");
        let show: String = p.pixels.chunks(192).map(|r| r.iter().map(|c| match *c { WHITE => '#', FRAME => ' ', GOLD => '=', EDGE => '+', NOTHING => '.', _ => 'o' }).collect::<String>() + "\n").collect();
        println!("{show}");
        assert!(p.pixels.contains(&0xff01_0203) && p.pixels.contains(&GOLD));
    }
}
