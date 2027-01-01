//! Maps for Flint: a minimap in the game, and a map of the world for browsers.
//!
//! - `render` keeps files of the land up to date, a little in every tick (`scan` reads
//!   chunks, `tile` is the flat map's format, `mesh` the 3D map's);
//! - `web/` is the page that shows them; the server itself answers the browsers;
//! - `minimap` draws the small map for players;
//! - `full` is the map over the whole screen;
//! - `markers` are the signs on all of them.

pub mod colors;
pub mod config;
pub mod far;
pub mod fetch;
pub mod files;
mod full;
pub mod markers;
pub mod mesh;
pub mod minimap;
pub mod render;
pub mod scan;
pub mod tile;
#[path = "../../../shared/worlds/src/lib.rs"]
pub mod worlds;

use corner::Place;
use config::{Config, DIMENSIONS, dim_index, dim_name, dim_named};
use flint_plugin::prelude::*;
use flint_plugin::{color, info, permission, storage, warn};
use markers::{Area, Marker, Markers, own};
use minimap::{Made, Mark, View};
use render::{Layer, Renderer, ZOOMS};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::Instant;
use tile::{SIDE, Tile};

const PAGES: [(&str, &str, &str); 6] = [
    ("/", "text/html; charset=utf-8", include_str!("../web/index.html")),
    ("/style.css", "text/css; charset=utf-8", include_str!("../web/style.css")),
    ("/app.js", "text/javascript; charset=utf-8", include_str!("../web/app.js")),
    ("/view3d.js", "text/javascript; charset=utf-8", include_str!("../web/view3d.js")),
    ("/blocks.txt", "text/plain; charset=utf-8", colors::BLOCKS),
    ("/biomes.txt", "text/plain; charset=utf-8", colors::BIOMES),
];

/// What a player chose; kept between visits.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Choice {
    /// Whether they want the minimap (none: what the config says).
    on: Option<bool>,
    size: Option<String>,
    corner: Option<String>,
    /// Whether it turns with them, or north is always up (none: what the config says).
    rotate: Option<bool>,
    zoom: u32,
    /// Without the other players, without the markers.
    no_players: bool,
    no_markers: bool,
    /// Not on the web map or anyone's minimap.
    hidden: bool,
    /// The full map is as large as Bedrock can have it.
    large: bool,
    /// The number of the map drawn for them, once they had one.
    map: Option<i32>,
    /// They were told how to get a map.
    told: bool,
    /// Where they last died: world, x, y, z.
    death: Option<(String, i32, i32, i32)>,
}

struct Visitor {
    uuid: String,
    choice: Choice,
    waypoints: BTreeMap<String, Marker>,
    /// The picture is on their screen.
    shown: bool,
    /// What that picture was made of, and the tick it was sent at.
    made: Option<(Made, u64)>,
    /// The land around that picture, when it turns with them: enough to turn it once more.
    around: Vec<u32>,
    /// Their effects as last asked for (`EFFECTS`).
    effects: Vec<String>,
    /// Where others were told that the minimap is.
    told: Option<Option<Place>>,
    /// The tick they came at.
    joined: u64,
    /// The height their caves were last drawn at.
    feet: i32,
    under: bool,
}

type Slice = (u8, i32, i32, i32);

struct Maps {
    cfg: Config,
    render: Renderer,
    markers: Markers,
    visitors: HashMap<i32, Visitor>,
    /// Settings forms that are open.
    forms: HashMap<u32, i32>,
    /// The full maps players have open, the menus over them, and the forms for waypoints.
    full: HashMap<i32, full::Full>,
    panels: panels::Panels,
    asked: HashMap<u32, (i32, full::Asked)>,
    /// Areas being marked out, by player.
    drafts: HashMap<i32, Area>,
    /// Coloured flat tiles for minimaps; those of the closest zoom are kept up chunk by chunk.
    /// Zoomed out ones have the tile they were made of.
    land: HashMap<(u8, u8, i32, i32), (Option<Rc<Tile>>, Rc<Vec<u32>>, u64)>,
    /// Chunks cut at a height, for minimaps under ground.
    slices: HashMap<Slice, (Rc<Vec<u32>>, u64)>,
    /// Until when minimaps may make new pieces of land in this tick, and whether they made one:
    /// there is always time for the first.
    until: Instant,
    made: bool,
    /// A piece of land for a picture is still on its way.
    gaps: bool,
    tick: u64,
    markers_sent: u64,
    /// News numbers of the last half minute, one a second.
    news_marks: Vec<u64>,
    was_busy: bool,
}

fn error(text: &str) {
    server::reply(&format!("{}{text}", color::RED));
}

fn key_of(uuid: &str) -> String {
    format!("player/{uuid}")
}

/// Players' settings stay in another world, but not where they died or which map was theirs.
fn forget_spots() {
    for k in storage::keys("player/") {
        let Some(mut c) = storage::get(&k).and_then(|t| serde_json::from_str::<Choice>(&t).ok()) else { continue };
        if c.death.take().is_some() | c.map.take().is_some() {
            let _ = storage::set(&k, serde_json::to_string(&c).unwrap_or_default());
        }
    }
}

impl Visitor {
    fn load(p: &Player, tick: u64) -> Visitor {
        let choice = storage::get(&key_of(&p.uuid)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Visitor { uuid: p.uuid.clone(), choice, waypoints: own::load(&p.uuid), shown: false, made: None, around: Vec::new(), effects: effects(p.id), told: None, joined: tick, feet: 0, under: false }
    }

    fn save(&self) {
        if let Err(e) = storage::set(&key_of(&self.uuid), serde_json::to_string(&self.choice).unwrap_or_default()) {
            warn!("cannot keep a player's settings: {e}");
        }
    }
}

/// Whether a stack is one of this plugin's maps.
fn is_ours(i: &ItemStack) -> bool {
    i.id == "minecraft:filled_map" && i.components.as_deref().is_some_and(|c| c.contains("flint_maps"))
}

fn our_slots(id: i32) -> Vec<u8> {
    server::inventory(id).iter().enumerate().filter(|(_, s)| s.as_ref().is_some_and(is_ours)).map(|(i, _)| i as u8).collect()
}

fn effects(id: i32) -> Vec<String> {
    server::effects(id).into_iter().map(|e| e.id).collect()
}

const OFFHAND: u8 = 40;
/// Players' effects are asked for after so many ticks.
const EFFECTS: u64 = 10;
/// So many minimaps are turned in one tick at most, between their usual pictures. When more
/// players look around at once, each of them is turned less often.
const TURNED: usize = 4;
/// After so many ticks a minimap is sent again though it is the same, should the server have lost it.
const AGAIN: u64 = 40;
/// Added to a dimension in `Maps::land` for the map of its caves.
const CAVES: u8 = 0x80;

impl Maps {
    /// The players others may see on the maps.
    fn visible<'a>(&self, players: &'a [Player]) -> Vec<&'a Player> {
        let w = &self.cfg.web;
        players
            .iter()
            .filter(|p| !self.visitors.get(&p.id).is_some_and(|v| v.choice.hidden))
            .filter(|p| !(w.hide_sneaking && p.sneaking || w.hide_spectators && p.game_mode == GameMode::Spectator))
            .filter(|p| !w.hide_invisible || !self.visitors.get(&p.id).is_some_and(|v| v.effects.iter().any(|e| e == "minecraft:invisibility")))
            .collect()
    }

    fn page(path: &str, value: &serde_json::Value) {
        if let Err(e) = server::web_page(path, "application/json", Some(value.to_string().as_bytes())) {
            warn!("web page {path}: {e}");
        }
    }

    fn write_settings(&self) {
        let spawn = server::spawn_location();
        let worlds: Vec<_> = DIMENSIONS
            .iter()
            .zip(0..)
            .filter(|((d, ..), _)| self.render.draws(*d))
            .map(|((d, id, name), i)| {
                let layers: Vec<&str> = self.render.layers(i).into_iter().map(Layer::name).collect();
                json!({ "id": id, "name": name, "layers": layers, "spawn": (*d == spawn.dimension).then(|| [spawn.x.floor(), spawn.y.floor(), spawn.z.floor()]) })
            })
            .collect();
        Self::page("/settings.json", &json!({ "title": self.cfg.title, "zooms": ZOOMS, "three_d": self.cfg.render.three_d, "players": self.cfg.web.players, "worlds": worlds }));
    }

    fn write_markers(&mut self) {
        if self.markers_sent == self.markers.version {
            return;
        }
        self.markers_sent = self.markers.version;
        let (m, a): (Vec<_>, Vec<_>) = (self.markers.all().collect(), self.markers.all_areas().collect());
        Self::page("/markers.json", &json!({ "markers": m, "areas": a }));
    }

    fn write_live(&mut self, players: &[Player]) {
        self.news_marks.push(self.render.news_count);
        if self.news_marks.len() > 30 {
            self.news_marks.remove(0);
        }
        let since = self.news_marks[0];
        let news: Vec<_> = self.render.news().filter(|(n, _)| *n > since).collect();
        let news = &news[news.len().saturating_sub(400)..];
        let list: Vec<_> = if self.cfg.web.players {
            self.visible(players)
                .into_iter()
                .map(|p| {
                    let l = &p.location;
                    let mut v = json!({ "name": p.name, "world": dim_name(l.dimension), "x": round(l.x), "y": round(l.y), "z": round(l.z), "yaw": l.yaw.round() });
                    if self.cfg.web.health {
                        v["health"] = json!(p.health.ceil());
                    }
                    v
                })
                .collect()
        } else {
            Vec::new()
        };
        let weather = match server::get_weather() {
            Weather::Clear => "clear",
            Weather::Rain => "rain",
            Weather::Thunder => "thunder",
        };
        let live = json!({
            "time": server::time_of_day(), "weather": weather, "online": list.len(), "players": list, "markers": self.markers.version,
            // A page that saw news up to `from` has missed nothing.
            "news": { "from": news.first().map_or(self.render.news_count, |n| n.0 - 1), "upto": self.render.news_count, "files": news.iter().map(|n| &n.1).collect::<Vec<_>>() },
        });
        Self::page("/live.json", &live);
    }

    // ---------- minimaps ----------

    /// No time is left in this tick to make a new piece of land for a minimap. The next picture
    /// has it, or the one after.
    fn late(&self) -> bool {
        self.made && Instant::now() >= self.until
    }

    /// The colours of a flat tile, as they were or none at all when there is no time.
    fn land(&mut self, dim: u8, layer: Layer, zoom: u8, x: i32, z: i32) -> Option<Rc<Vec<u32>>> {
        let caves = layer == Layer::Caves;
        let k = (dim + if caves { CAVES } else { 0 }, zoom, x, z);
        // Those of the closest zoom are kept up (`color_painted`), but not the caves.
        let kept = zoom == 0 && !caves;
        if kept
            && let Some((_, c, used)) = self.land.get_mut(&k)
        {
            *used = self.tick;
            return Some(c.clone());
        }
        if self.late() {
            return self.land.get(&k).map(|l| l.1.clone());
        }
        let Some(tile) = self.render.tile((dim, layer, zoom, x, z)) else {
            if !self.render.coming((dim, layer, zoom, x, z)) {
                return None;
            }
            // Until it is here, as it was.
            let before = self.land.get(&k).map(|l| l.1.clone());
            self.gaps |= before.is_none();
            return before;
        };
        if let Some((Some(of), c, used)) = self.land.get_mut(&k)
            && Rc::ptr_eq(of, &tile)
        {
            *used = self.tick;
            return Some(c.clone());
        }
        self.made = true;
        let c = Rc::new(minimap::colored(&tile));
        self.land.insert(k, ((!kept).then_some(tile), c.clone(), self.tick));
        Some(c)
    }

    /// Bring the coloured tiles up to date with the chunks just drawn.
    fn color_painted(&mut self) {
        for (dim, x, z) in self.render.painted() {
            let (tx, tz) = (x.div_euclid(8), z.div_euclid(8));
            let Some((_, colors, _)) = self.land.get_mut(&(dim, 0, tx, tz)) else { continue };
            let k = (dim, Layer::Surface, 0, tx, tz);
            let Some(tile) = self.render.tile(k) else {
                if self.render.coming(k) {
                    self.render.paint_again((dim, x, z));
                }
                continue;
            };
            let (px, pz) = ((x & 7) as usize * 16, (z & 7) as usize * 16);
            // One row more: its shade comes from the land to the north.
            minimap::recolor(&tile, Rc::make_mut(colors).as_mut_slice(), (px, px + 16), (pz, pz + 17));
        }
    }

    fn slice(&mut self, dim: u8, x: i32, z: i32, feet: i32) -> Option<Rc<Vec<u32>>> {
        if let Some((c, used)) = self.slices.get_mut(&(dim, x, z, feet)) {
            *used = self.tick;
            return Some(c.clone());
        }
        if self.late() {
            return None;
        }
        self.made = true;
        let c = self.render.chunk(dim, x, z)?;
        let c = Rc::new(minimap::cave(&c, feet));
        self.slices.insert((dim, x, z, feet), (c.clone(), self.tick));
        Some(c)
    }

    /// The land for a view as a list of colours, row by row.
    fn view_land(&mut self, v: &View, dim: u8, cave: Option<(i32, i32)>) -> Vec<u32> {
        let (x0, z0) = v.corner();
        let mut out = vec![minimap::NOTHING; (v.n * v.n) as usize];
        // Tiles of land, or chunks of caves; `size` blocks each, `scale` blocks to a cell.
        let zoom = v.scale.trailing_zeros() as u8;
        let size = if cave.is_some() { 16 } else { SIDE as i32 * v.scale };
        let (x1, z1) = (x0 + v.n * v.scale - 1, z0 + v.n * v.scale - 1);
        let mut coming = Vec::new();
        for tz in z0.div_euclid(size)..=z1.div_euclid(size) {
            for tx in x0.div_euclid(size)..=x1.div_euclid(size) {
                let land = match cave {
                    // The last height's picture stands in until this one's is drawn.
                    Some((feet, before)) => self.slice(dim, tx, tz, feet).or_else(|| self.slices.get(&(dim, tx, tz, before)).map(|s| s.0.clone())),
                    None => self.land(dim, Layer::Surface, zoom, tx, tz),
                };
                let Some(land) = land else {
                    if cave.is_none() && self.render.coming((dim, Layer::Surface, zoom, tx, tz)) {
                        coming.push((tx, tz));
                    }
                    continue;
                };
                let cell = if cave.is_some() { 1 } else { v.scale };
                let side = size / cell;
                // The pixels of the view that this piece covers.
                let range = |t: i32, from: i32| (((t * size - from) as f32 / v.scale as f32).ceil().max(0.0) as i32, (((t + 1) * size - 1 - from).div_euclid(v.scale) + 1).min(v.n));
                let ((px0, px1), (pz0, pz1)) = (range(tx, x0), range(tz, z0));
                if px0 >= px1 {
                    continue;
                }
                // (A pixel is a cell: caves are never shown zoomed out.)
                for pz in pz0..pz1 {
                    let (to, from) = (pz * v.n + px0, (z0 + pz * v.scale - tz * size) / cell * side + (x0 + px0 * v.scale - tx * size) / cell);
                    let n = (px1 - px0) as usize;
                    out[to as usize..][..n].copy_from_slice(&land[from as usize..][..n]);
                }
            }
        }
        if zoom > 0 && cave.is_none() {
            // The zoomed out tiles come later: until then the closest ones show the new land.
            let mut last = None;
            for (i, c) in out.iter_mut().enumerate().filter(|(_, c)| **c == minimap::NOTHING) {
                let (x, z) = (x0 + i as i32 % v.n * v.scale, z0 + i as i32 / v.n * v.scale);
                if coming.contains(&(x.div_euclid(size), z.div_euclid(size))) {
                    continue;
                }
                let at = (x.div_euclid(SIDE as i32), z.div_euclid(SIDE as i32));
                if last.as_ref().is_none_or(|(l, _)| *l != at) {
                    last = Some((at, self.land(dim, Layer::Surface, 0, at.0, at.1)));
                }
                if let Some((_, Some(land))) = &last {
                    *c = land[z.rem_euclid(SIDE as i32) as usize * SIDE + x.rem_euclid(SIDE as i32) as usize];
                }
            }
        }
        out
    }

    fn marks(&self, p: &Player, visible: &[&Player]) -> Vec<Mark> {
        let Some(v) = self.visitors.get(&p.id) else { return Vec::new() };
        let (x, z) = (p.location.x.floor() as i32, p.location.z.floor() as i32);
        let world = dim_name(p.location.dimension);
        let mut out = Vec::new();
        let own = |m: &Marker, stays| Mark { dx: m.x - x, dz: m.z - z, color: markers::color(&m.color).unwrap_or([255; 3]), icon: Some(m.icon.clone()), stays };
        if !v.choice.no_markers {
            out.extend(self.markers.all().filter(|m| m.world == world).map(|m| own(m, false)));
        }
        out.extend(self.markers.only_for(&p.uuid).filter(|m| m.world == world).map(|m| own(m, true)));
        out.extend(v.waypoints.values().filter(|m| m.world == world).map(|m| own(m, true)));
        if let Some((w, dx, _, dz)) = &v.choice.death
            && w == world
        {
            out.push(Mark { dx: dx - x, dz: dz - z, color: [0xf2; 3], icon: Some("skull".into()), stays: true });
        }
        if self.cfg.minimap.players && !v.choice.no_players {
            for o in visible.iter().filter(|o| o.id != p.id && o.location.dimension == p.location.dimension) {
                out.push(Mark { dx: o.location.x.floor() as i32 - x, dz: o.location.z.floor() as i32 - z, color: [0xf2, 0xc9, 0x3a], icon: None, stays: false });
            }
        }
        out
    }

    /// Whether to show the cave around a player in place of the land above.
    fn under_ground(&mut self, p: &Player, was: bool) -> bool {
        if !self.cfg.minimap.caves {
            return false;
        }
        let l = &p.location;
        if l.dimension == Dimension::Nether {
            return true;
        }
        let (x, y, z) = (l.x.floor() as i32, l.y.floor() as i32 + 1, l.z.floor() as i32);
        // Out in the open there is no need to look at the whole chunk.
        if server::light(l.dimension.block(x, y, z)).is_some_and(|l| l.sky >= 5) {
            return false;
        }
        let Some(c) = dim_index(l.dimension).and_then(|d| self.render.chunk(d, x >> 4, z >> 4)) else { return false };
        let (bx, bz) = ((x & 15) as usize, (z & 15) as usize);
        let covered = c.data.surface[bz * 16 + bx] > y;
        // In a house some light of the sky comes in; between, it stays as it was.
        let sky = c.light_at(bx, y, bz).0;
        covered && (sky == 0 || was && sky < 5)
    }

    fn draw_minimap(&mut self, p: &Player, visible: &[&Player]) {
        if self.has_full(p.id) {
            return; // It covers the small one.
        }
        let Some(v) = self.visitors.get(&p.id) else { return };
        let (choice, shown, feet_before, was) = (v.choice.clone(), v.shown, v.feet, v.under);
        let screen = server::can_show_pictures(p.id);
        let dim = dim_index(p.location.dimension);
        let on = choice.on.unwrap_or(self.cfg.minimap.on_at_first) && screen && dim.is_some();
        if !on && shown {
            server::hide_picture(p.id, "minimap");
            self.visitors.entry(p.id).and_modify(|v| (v.shown, v.made, v.around) = (false, None, Vec::new()));
        }
        if !on {
            self.tell_place(p.id, None);
        }
        let in_hand = choice.map.is_some_and(|_| {
            let hands = server::inventory(p.id);
            hands.get(OFFHAND as usize).into_iter().flatten().chain(p.held_item.as_ref()).any(is_ours)
        });
        if !on && !in_hand {
            return;
        }
        let Some(dim) = dim else { return };
        let l = &p.location;
        let (x, y, z) = (l.x.floor() as i32, l.y.floor() as i32, l.z.floor() as i32);
        let under = self.under_ground(p, was);
        let cave = under.then_some((y, feet_before));
        self.visitors.entry(p.id).and_modify(|v| {
            v.under = under;
            v.feet = y;
        });
        let marks = self.marks(p, visible);
        let scale = if under { 1 } else { minimap::ZOOMS[choice.zoom as usize % minimap::ZOOMS.len()].1 };
        let rotates = self.rotates(&choice);
        // The arrow points up when the land turns.
        let yaw = if rotates { 180.0 } else { l.yaw };
        if on {
            let size = choice.size.as_deref().and_then(minimap::Size::named).or(minimap::Size::named(&self.cfg.minimap.size)).unwrap_or(minimap::Size::Medium);
            let corner = choice.corner.as_deref().and_then(minimap::corner_named).or(minimap::corner_named(&self.cfg.minimap.corner)).unwrap_or(ScreenCorner::TopRight);
            let last = self.visitors.get(&p.id);
            let before = last.and_then(|v| v.made.as_ref()).map(|m| m.0.view.turn);
            let away = corner::away(minimap::corner(corner), p.edition == Edition::Bedrock, last.iter().flat_map(|v| &v.effects).map(String::as_str));
            let v = View { x, z, scale, n: size.pixels(), turn: if rotates { minimap::turn(l.yaw, before) } else { 0 } };
            let whole = if rotates { v.around() } else { v };
            let land = self.view_land(&whole, dim, cave);
            let made = Made { view: v, heading: minimap::heading(yaw), y, marks: minimap::seen(&whole, marks.clone()), land: minimap::sum(&land), corner: corner as u8, away };
            // For someone who stands still it is the same picture again: they have it.
            let have = shown && self.visitors.get(&p.id).and_then(|v| v.made.as_ref()).is_some_and(|(m, at)| *m == made && self.tick < at + AGAIN);
            if !have {
                let sent = if rotates { Self::show(p.id, &made, corner, &v.cut(&land)) } else { Self::show(p.id, &made, corner, &land) };
                if sent {
                    let around = if rotates { land } else { Vec::new() };
                    self.visitors.entry(p.id).and_modify(|v| (v.shown, v.made, v.around) = (true, Some((made, self.tick)), around));
                    // (As high and wide as `minimap::draw` makes it.)
                    self.tell_place(p.id, Some(Place { corner: minimap::corner(corner), x: away.0, y: away.1 as i32, width: v.n + 2, height: v.n + 9 }));
                }
            }
        }
        if let (true, Some(map)) = (in_hand, choice.map) {
            let v = View { x, z, scale, n: 128, turn: if rotates { minimap::turn(l.yaw, None) } else { 0 } };
            let pixels = if rotates { v.cut(&self.view_land(&v.around(), dim, cave)) } else { self.view_land(&v, dim, cave) };
            let mut pic = minimap::Picture { width: 128, height: 128, pixels };
            minimap::draw_marks(&mut pic, &v, 0, &marks);
            if rotates {
                minimap::compass(&mut pic, &v, 128);
            }
            let me = MapMarker { icon: "minecraft:player".into(), x: 64.5, y: 64.5, rotation: minimap::heading(yaw) as f32 * 22.5, label: None };
            if let Err(e) = server::draw_map(map, 0, 0, 128, 128, &pic.pixels).and_then(|()| server::set_map_markers(map, &[me])) {
                // The world lost it (a new world with the old plugin folder): make another.
                warn!("minimap: {e}");
                self.change(p.id, |c| c.map = None);
            }
        }
    }

    /// Say where a player's minimap is, if that is news: others may want to draw beside it.
    fn tell_place(&mut self, id: i32, place: Option<Place>) {
        if let Some(v) = self.visitors.get_mut(&id)
            && v.told != Some(place)
        {
            v.told = Some(place);
            server::publish(corner::PLACE, &corner::say(id, place));
        }
    }

    fn rotates(&self, choice: &Choice) -> bool {
        choice.rotate.unwrap_or(self.cfg.minimap.rotate)
    }

    /// Put a minimap on a player's screen; `land` is that of its view.
    fn show(id: i32, made: &Made, corner: ScreenCorner, land: &[u32]) -> bool {
        let mut pic = minimap::draw(&made.view, made.heading as f32 * 22.5, made.y, &made.marks, land);
        minimap::few_colors(&mut pic, 120);
        let picture = ScreenPicture { width: pic.width as u8, height: pic.height as u8, pixels: pic.pixels, corner, x: made.away.0, y: made.away.1 };
        server::show_picture(id, "minimap", &picture).inspect_err(|e| warn!("minimap: {e}")).is_ok()
    }

    /// Between its usual pictures, turn a minimap whose player looks around: the last picture's
    /// land and marks once more, with another side up. Whether a picture was sent.
    fn turn_minimap(&mut self, p: &Player) -> bool {
        let (tick, wait) = (self.tick, self.cfg.minimap.turning_ticks.max(1) as u64);
        if self.has_full(p.id) {
            return false;
        }
        let Some(v) = self.visitors.get_mut(&p.id) else { return false };
        // (Without land it does not turn.)
        let Some((made, at)) = v.made.as_mut().filter(|(_, at)| v.shown && !v.around.is_empty() && tick >= at + wait) else { return false };
        let turn = minimap::turn(p.location.yaw, Some(made.view.turn));
        if turn == made.view.turn {
            return false;
        }
        let Some(corner) = minimap::CORNERS.iter().map(|c| c.1).find(|c| *c as u8 == made.corner) else { return false };
        made.view.turn = turn;
        *at = tick;
        Self::show(p.id, made, corner, &made.view.cut(&v.around))
    }

    fn change(&mut self, id: i32, f: impl FnOnce(&mut Choice)) {
        if let Some(v) = self.visitors.get_mut(&id) {
            f(&mut v.choice);
            v.save();
        }
    }

    fn give_map(&mut self, p: &Player) -> Result<(), String> {
        let known = self.visitors.get(&p.id).and_then(|v| v.choice.map);
        let map = match known {
            // Maps are kept by the world; one it does not know is made again.
            Some(m) if server::set_map_markers(m, &[]).is_ok() => m,
            _ => server::new_map()?,
        };
        self.change(p.id, |c| c.map = Some(map));
        let item = ItemStack::new("minecraft:filled_map", 1)
            .named(&format!("{}Minimap", color::WHITE))
            .lore(&format!("{}Hold in either hand to view", color::GRAY))
            .components(&format!("{{\"minecraft:map_id\":{map},\"minecraft:custom_data\":{{flint_maps:1b}}}}"));
        let inv = server::inventory(p.id);
        if inv.get(OFFHAND as usize).is_some_and(Option::is_none) {
            server::set_slot(p.id, OFFHAND, Some(&item))
        } else {
            server::give_item(p.id, &item)
        }
    }

    fn take_maps(id: i32) -> bool {
        let slots = our_slots(id);
        slots.iter().for_each(|s| {
            let _ = server::set_slot(id, *s, None);
        });
        !slots.is_empty()
    }

    fn minimap_command(&mut self, p: &Player, what: &str) {
        if !self.cfg.minimap.enabled {
            return error("The minimap is disabled on this server.");
        }
        let screen = server::can_show_pictures(p.id);
        let on = self.visitors.get(&p.id).is_some_and(|v| v.choice.on.unwrap_or(self.cfg.minimap.on_at_first));
        match what {
            "item" => return self.map_item(p),
            "settings" => return self.settings(p),
            "" | "on" | "off" if !screen => {
                let has = !our_slots(p.id).is_empty();
                match (what, has) {
                    ("off", false) => server::reply("You don't have a minimap item."),
                    ("on", true) => server::reply("You already have a minimap. Hold it in either hand."),
                    _ => self.map_item(p),
                }
            }
            "" | "on" | "off" => {
                let want = if what.is_empty() { !on } else { what == "on" };
                self.change(p.id, |c| c.on = Some(want));
                server::reply(if want { "Minimap enabled. Use /minimap settings to customize it." } else { "Minimap disabled." });
            }
            "rotate" | "north" => {
                self.change(p.id, |c| c.rotate = Some(what == "rotate"));
                server::reply(if what == "rotate" { "Your minimap now rotates with you." } else { "Your minimap now always has north at the top." });
            }
            _ => error("Usage: /minimap [on|off|rotate|north|settings|item]"),
        }
    }

    /// Give a player the map to hold, or take it back.
    fn map_item(&mut self, p: &Player) {
        if Self::take_maps(p.id) {
            return server::reply("Removed your minimap item.");
        }
        match self.give_map(p) {
            Ok(()) => {
                let there = server::inventory(p.id).get(OFFHAND as usize).into_iter().flatten().any(is_ours);
                let place = if there { "Placed in your offhand" } else { "Hold it in either hand" };
                server::reply(&format!("Gave you a minimap. {place}. Run /minimap item to remove it or /minimap settings to customize it."));
            }
            Err(e) => error(&e),
        }
    }

    fn settings(&mut self, p: &Player) {
        let Some(c) = self.visitors.get(&p.id).map(|v| v.choice.clone()) else { return };
        let m = &self.cfg.minimap;
        let place = |list: &[&str], v: &str| list.iter().position(|n| *n == v).unwrap_or(0) as u32;
        let sizes = minimap::SIZES.map(|s| s.0);
        let corners = minimap::CORNERS.map(|s| s.0);
        let mut form = Form::input("Minimap Settings")
            .toggle("Show minimap on HUD", c.on.unwrap_or(m.on_at_first))
            .dropdown("Size", &["Small", "Medium", "Large"], place(&sizes, c.size.as_deref().unwrap_or(&m.size)))
            .dropdown("Position", &["Top Right", "Top Left", "Top Center"], place(&corners, c.corner.as_deref().unwrap_or(&m.corner)))
            .dropdown("Zoom", &minimap::ZOOMS.map(|z| z.0), c.zoom)
            .dropdown("Rotation", &["Rotate with me", "North always up"], !self.rotates(&c) as u32)
            .toggle("Show other players", !c.no_players)
            .toggle("Show markers", !c.no_markers)
            .toggle("Hide me from maps", c.hidden);
        // Java's fills any window as it is.
        if p.edition == Edition::Bedrock {
            form = form.toggle("Large fullscreen map (for TVs)", c.large);
        }
        let form = form.submit("Save");
        match panels::show_form(p, &form) {
            Ok(n) => {
                self.forms.insert(n, p.id);
            }
            Err(e) => error(&e),
        }
    }

    // ---------- /map ----------

    fn link(&self, p: Option<&Player>) {
        let url = &self.cfg.public_url;
        if !url.is_empty() {
            match p {
                Some(p) if p.edition == Edition::Java => {
                    let text = json!([{ "text": "Web map: " }, { "text": url, "color": "aqua", "underlined": true, "click_event": { "action": "open_url", "url": url } }]);
                    server::run_command(&format!("tellraw {} {text}", p.name));
                }
                _ => server::reply(&format!("Web map: {}{url}", color::AQUA)),
            }
            return;
        }
        match server::web_address() {
            Some(a) => {
                let port = a.rsplit(':').next().unwrap_or("8123");
                server::reply(&format!("Web map (port {port}): {}http://<server-address>:{port}", color::AQUA));
            }
            None if p.is_none_or(|p| p.is_op(2)) => {
                server::reply("The web map isn't configured yet. Add this to flint.toml and restart:");
                server::reply("[plugins.web]");
                server::reply("maps = \"0.0.0.0:8123\"");
            }
            None => server::reply("The web map is disabled on this server. Use /minimap for the in-game minimap."),
        }
    }

    fn status(&self) {
        let (tiles, chunks, regions, meshes) = self.render.waiting();
        let more = if regions > 0 { format!(" (+{regions} regions queued)") } else { String::new() };
        server::reply(&format!("Rendered {} chunks total. Queue: {chunks} full-world chunks{more}, {tiles} 2D tiles, {meshes} 3D tiles.", self.render.drawn));
    }

    fn render_command(&mut self, p: Option<&Player>, what: &str) {
        if let Some(d) = dim_named(what).or(if what == "all" || what.is_empty() { Some(p.map_or(Dimension::Overworld, |p| p.location.dimension)) } else { None }) {
            if !self.render.draws(d) {
                return error(&format!("{} is not enabled in config.toml.", dim_name(d)));
            }
            if let Some(d) = dim_index(d) {
                self.render.render_all(d);
            }
            return server::reply(&format!("Started full render of {}. Use /map status to check progress or /map cancel to stop.", dim_name(d)));
        }
        let (Some(p), Ok(r)) = (p, what.parse::<i32>()) else { return error("Usage: /map render [radius|overworld|the_nether|the_end]") };
        if !(1..=2000).contains(&r) {
            return error("Radius must be between 1 and 2000 blocks.");
        }
        let Some(d) = dim_index(p.location.dimension).filter(|_| self.render.draws(p.location.dimension)) else {
            return error("This dimension is not enabled in config.toml.");
        };
        let b = p.block_pos();
        let n = self.render.render_around(d, b.x >> 4, b.z >> 4, (r + 15) / 16);
        server::reply(&format!("Queued {n} chunks around you for rendering."));
    }

    /// A marker from words such as `My base red house`: the colour and the sign at the end,
    /// in any order, the rest is the name.
    fn marker_from(p: &Player, words: &[String]) -> Result<Marker, String> {
        let mut words: Vec<&str> = words.iter().map(String::as_str).collect();
        let (mut icon, mut dye) = (None, None);
        while words.len() > 1 {
            let last = words[words.len() - 1].to_lowercase();
            if icon.is_none() && markers::ICONS.contains(&last.as_str()) {
                icon = Some(last);
            } else if dye.is_none() && markers::color(&last).is_some() {
                dye = markers::color(&last);
            } else {
                break;
            }
            words.pop();
        }
        let name = words.join(" ");
        if name.trim().is_empty() || name.chars().count() > 48 {
            return Err("Name must be 1 to 48 characters".into());
        }
        let b = p.block_pos();
        let color = format!("#{:06x}", colors::number(dye.unwrap_or(markers::COLORS[0].1)));
        Ok(Marker { name, world: dim_name(b.dimension).into(), x: b.x, y: b.y, z: b.z, icon: icon.unwrap_or("pin".into()), color })
    }

    fn list(markers: &mut dyn Iterator<Item = &Marker>, empty: &str) {
        let lines: Vec<String> = markers.map(|m| format!("{} {}({}, {} {} {})", m.name, color::GRAY, m.world, m.x, m.y, m.z)).collect();
        if lines.is_empty() {
            return server::reply(empty);
        }
        lines.iter().take(40).for_each(|l| server::reply(l));
        if lines.len() > 40 {
            server::reply(&format!("...and {} more", lines.len() - 40));
        }
    }

    fn marker_command(&mut self, p: Option<&Player>, args: &[String]) {
        match (args.first().map_or("", String::as_str), p) {
            ("list", _) => Self::list(&mut self.markers.all(), "No markers set yet."),
            ("add", Some(p)) if args.len() > 1 => match Self::marker_from(p, &args[1..]).and_then(|m| {
                let name = m.name.clone();
                self.markers.set(m).map(|()| name)
            }) {
                Ok(name) => server::reply(&format!("Added marker \"{name}\".")),
                Err(e) => error(&e),
            },
            ("add", None) => error("Only players can add markers at their current position."),
            ("remove", _) if args.len() > 1 => {
                let name = args[1..].join(" ");
                if self.markers.remove(&name) { server::reply(&format!("Removed marker \"{name}\".")) } else { error(&format!("No marker found named \"{name}\".")) }
            }
            _ => error("Usage: /map marker add <name> [color] [icon] | remove <name> | list"),
        }
    }

    fn area_command(&mut self, p: Option<&Player>, args: &[String]) {
        let what = args.first().map_or("", String::as_str);
        if what == "remove" && args.len() > 1 {
            return self.marker_command(p, args);
        }
        let Some(p) = p else { return error("Only players can define areas.") };
        let b = p.block_pos();
        let world = dim_name(b.dimension);
        match what {
            "start" if args.len() > 1 => match Self::marker_from(p, &args[1..]) {
                Ok(m) => {
                    server::reply(&format!("Started area \"{}\" (corner 1 set). Move to each corner and run /map area point, then /map area finish.", m.name));
                    self.drafts.insert(p.id, Area { name: m.name, world: world.into(), points: vec![(b.x, b.z)], color: m.color });
                }
                Err(e) => error(&e),
            },
            "point" | "finish" => {
                let Some(a) = self.drafts.get_mut(&p.id) else { return error("Start an area first with /map area start <name> [color].") };
                if a.world != world {
                    return error(&format!("You must be in {} to edit this area.", a.world));
                }
                if what == "point" {
                    if a.points.len() >= 200 {
                        return error("Areas can have at most 200 corners.");
                    }
                    if a.points.last() != Some(&(b.x, b.z)) {
                        a.points.push((b.x, b.z));
                    }
                    return server::reply(&format!("Added corner {} at {}, {}.", a.points.len(), b.x, b.z));
                }
                if a.points.len() == 2 {
                    // Two corners make a rectangle.
                    let ((x0, z0), (x1, z1)) = (a.points[0], a.points[1]);
                    a.points = vec![(x0, z0), (x1, z0), (x1, z1), (x0, z1)];
                }
                if a.points.len() < 3 {
                    return error("An area needs at least 2 corners (2 corners create a rectangle).");
                }
                let a = a.clone();
                let name = a.name.clone();
                match self.markers.set_area(a) {
                    Ok(()) => {
                        self.drafts.remove(&p.id);
                        server::reply(&format!("Saved area \"{name}\" to the map."));
                    }
                    Err(e) => error(&e),
                }
            }
            "cancel" => {
                self.drafts.remove(&p.id);
                server::reply("Cancelled area draft.");
            }
            _ => error("Usage: /map area start <name> [color] | point | finish | cancel | remove <name>"),
        }
    }

    fn waypoint_command(&mut self, p: &Player, args: &[String]) {
        let Some(v) = self.visitors.get_mut(&p.id) else { return };
        match args.first().map_or("", String::as_str) {
            "list" | "" => Self::list(&mut v.waypoints.values(), "You have no waypoints. Use /waypoint add <name> to save your current location."),
            "add" if args.len() > 1 => match Self::marker_from(p, &args[1..]).and_then(|m| {
                let name = m.name.clone();
                own::set(&v.uuid, &mut v.waypoints, m).map(|()| name)
            }) {
                Ok(name) => server::reply(&format!("Saved waypoint \"{name}\" (visible only to you).")),
                Err(e) => error(&e),
            },
            "remove" if args.len() > 1 => {
                let name = args[1..].join(" ");
                if own::remove(&v.uuid, &mut v.waypoints, &name) { server::reply(&format!("Removed waypoint \"{name}\".")) } else { error(&format!("No waypoint found named \"{name}\".")) }
            }
            _ => error("Usage: /waypoint add <name> [color] [icon] | remove <name> | list"),
        }
    }

    fn map_command(&mut self, sender: &CommandSender, args: &[String]) {
        let p = sender.player();
        let may = |node: &str| p.is_none_or(|p| p.has_permission(node));
        let what = args.first().map_or("", String::as_str);
        let rest = args.get(1..).unwrap_or_default();
        match what {
            "" => match p {
                // Who cannot see it gets the address of the web map.
                Some(p) if server::can_show_pictures(p.id) => self.open_full(p),
                _ => self.link(p),
            },
            "web" => self.link(p),
            "hide" | "show" => {
                let Some(p) = p else { return error("Only players can hide or show themselves on the map.") };
                if !may("maps.hide") {
                    return error("You don't have permission to hide from the map.");
                }
                self.change(p.id, |c| c.hidden = what == "hide");
                server::reply(if what == "hide" { "You are now hidden from the maps. Run /map show to appear again." } else { "You are now visible on the maps." });
            }
            "status" | "render" | "cancel" if !may("maps.render") => error("You don't have permission to manage map rendering."),
            "status" => self.status(),
            "render" => self.render_command(p, rest.first().map_or("", String::as_str)),
            "cancel" => server::reply(if self.render.cancel() { "Cancelled full-world rendering. Live chunk updates will continue." } else { "No full-world render is running." }),
            "marker" if rest.first().is_some_and(|a| a == "list") => self.marker_command(p, rest),
            "marker" | "area" if !may("maps.markers") => error("You don't have permission to edit server markers. Use /waypoint add <name> for personal waypoints."),
            "marker" => self.marker_command(p, rest),
            "area" => self.area_command(p, rest),
            _ => error("Usage: /map [web|hide|show|marker|area|render|status|cancel]"),
        }
    }
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The words of a list that begin with what was typed.
fn matching(list: &[&str], typed: &str) -> Vec<String> {
    list.iter().filter(|w| w.starts_with(&typed.to_lowercase())).map(|w| w.to_string()).collect()
}

impl Plugin for Maps {
    fn content() -> Content {
        // This runs before the plugin starts: the config decides whether the pack is needed.
        let cfg = config::parse(&flint_plugin::config_text(config::DEFAULT)).unwrap_or_default();
        if cfg.minimap.enabled { panels::content(Content::new().pictures(), "maps", &[], &panels::looks::ATLAS) } else { Content::new() }
    }

    fn enable() -> Result<Self, String> {
        let cfg = config::parse(&flint_plugin::config_text(config::DEFAULT)).map_err(|e| format!("config.toml: {e}"))?;
        permission::declare("maps.hide", "Hide from maps with /map hide", 0)?;
        permission::declare("maps.render", "Re-render maps and view render status with /map render", 2)?;
        permission::declare("maps.markers", "Manage public map markers and areas", 2)?;
        Command::new("map").description("Open the fullscreen world map or web map link").usage("/map [web|hide|show|marker|area|render|status|cancel]").permission("maps.map").register()?;
        Command::new("minimap").description("Toggle or configure the in-game minimap").usage("/minimap [on|off|rotate|north|settings|item]").permission("maps.minimap").register()?;
        Command::new("waypoint").alias("wp").description("Manage personal waypoints on your minimap").usage("/waypoint [add|remove|list]").permission("maps.waypoint").register()?;

        for (path, kind, text) in PAGES {
            server::web_page(path, kind, Some(text.as_bytes()))?;
        }
        if worlds::storage(&["marker/", "area/", "waypoint/"]) != worlds::World::Same {
            files::begin_anew("/web/tiles");
            forget_spots();
        }
        files::clear_old();
        std::fs::create_dir_all("/web/tiles").map_err(|e| format!("cannot make the folder for the tiles: {e}"))?;
        server::web_folder("/tiles", "web/tiles")?;
        match server::web_address() {
            Some(a) => info!("the web map is on http://{a}"),
            None => info!("the web map is off: to turn it on, add to flint.toml   [plugins.web]   maps = \"0.0.0.0:8123\""),
        }
        let mut maps = Maps {
            render: Renderer::new(&cfg),
            markers: Markers::load(),
            visitors: HashMap::new(),
            forms: HashMap::new(),
            full: HashMap::new(),
            panels: Default::default(),
            asked: HashMap::new(),
            drafts: HashMap::new(),
            land: HashMap::new(),
            slices: HashMap::new(),
            until: Instant::now(),
            made: false,
            gaps: false,
            tick: 0,
            markers_sent: 0,
            news_marks: Vec::new(),
            was_busy: false,
            cfg,
        };
        for p in server::online_players() {
            maps.visitors.insert(p.id, Visitor::load(&p, 0));
        }
        maps.write_settings();
        maps.write_markers();
        maps.write_live(&[]);
        server::schedule(1, 1);
        Ok(maps)
    }

    fn disable(&mut self) {
        let open: Vec<i32> = self.full.keys().copied().collect();
        open.into_iter().for_each(|id| self.close_full(id));
        self.render.save(true);
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        self.visitors.insert(player.id, Visitor::load(&player, self.tick));
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.full.remove(&player.id);
        self.asked.retain(|_, a| a.0 != player.id);
        self.panels.forget(player.id);
        self.visitors.remove(&player.id);
        self.drafts.remove(&player.id);
        self.forms.retain(|_, id| *id != player.id);
        Outcome::Allow
    }

    fn on_death(&mut self, player: Player, _message: String) -> Outcome {
        let b = player.block_pos();
        self.change(player.id, |c| c.death = Some((dim_name(b.dimension).into(), b.x, b.y, b.z)));
        Outcome::Allow
    }

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if topic == "waystones:stone" && from == "waystones" && self.cfg.waystones != "none" {
            if let Err(e) = self.markers.stone(&payload, self.cfg.waystones == "global") {
                warn!("{topic}: {e}");
            }
        }
        if topic == corner::ASK {
            for (id, place) in self.visitors.iter().filter_map(|(id, v)| Some((id, v.told?))) {
                server::publish(corner::PLACE, &corner::say(*id, place));
            }
        }
        if topic == "maps:marker" || topic == "maps:area" {
            if let Err(e) = self.markers.tell(&from, &topic, &payload) {
                warn!("{topic} from {from}: {e}");
            }
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.tick += 1;
        let t = self.tick;
        // As much for the minimaps as the land near players may take.
        (self.until, self.made) = (Instant::now() + 2 * self.render.near_budget, false);
        if t == 1 {
            // Now that every plugin is there: they may have markers to send.
            server::publish("maps:ready", "");
            if self.cfg.waystones != "none" {
                server::publish("waystones:list", "");
            }
        }
        if t % 4 == 0 {
            for (d, x, z) in self.render.look_for_changes() {
                self.slices.retain(|k, _| (k.0, k.1, k.2) != (d, x, z));
            }
        }
        let every = self.cfg.minimap.every_ticks.clamp(1, 200) as u64;
        let players = server::online_players();
        let at: Vec<(u8, i32, i32)> = players.iter().filter_map(|p| Some((dim_index(p.location.dimension)?, p.location.x.floor() as i32 >> 4, p.location.z.floor() as i32 >> 4))).collect();
        self.render.work(&at);
        self.color_painted();
        self.full_turn(&players);
        for p in players.iter().filter(|p| (t + p.id as u64) % EFFECTS == 0) {
            self.visitors.entry(p.id).and_modify(|v| v.effects = effects(p.id));
        }
        if self.cfg.minimap.enabled {
            let (now, others): (Vec<&Player>, Vec<&Player>) = players.iter().partition(|p| (t + p.id as u64) % every == 0);
            if !now.is_empty() {
                let visible = self.visible(&players);
                now.iter().for_each(|p| self.draw_minimap(p, &visible));
            }
            // Another one begins each time, so that all have their turn.
            let first = t as usize % others.len().max(1);
            let mut left = TURNED;
            for p in others[first..].iter().chain(&others[..first]) {
                if left == 0 {
                    break;
                }
                left -= self.turn_minimap(p) as usize;
            }
        }
        if t % 20 == 0 {
            self.write_markers();
            self.write_live(&players);
            for p in &players {
                self.each_second(p);
            }
            let (_, chunks, regions, _) = self.render.waiting();
            let busy = chunks > 0 || regions > 0;
            if self.was_busy && !busy {
                info!("the worlds are drawn ({} chunks)", self.render.drawn);
            }
            self.was_busy = busy;
        }
        if t % 1200 == 0 {
            self.write_settings();
            self.render.save(false);
            // Pictures nobody looked at for a while.
            self.land.retain(|_, l| l.2 + 600 > t);
        }
        self.render.fetch();
        if self.slices.len() > 4000 {
            self.slices.retain(|_, s| s.1 + 100 > t);
        }
        if self.land.len() > 100 {
            self.land.retain(|_, l| l.2 + 40 > t);
        }
        Outcome::Allow
    }

    fn run_job(name: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        match name.as_str() {
            files::JOB => files::run(&input),
            files::CLEAR => files::clear(),
            fetch::JOB => fetch::run(&input),
            _ => Err(format!("maps has no job {name}")),
        }
    }

    fn on_job_done(&mut self, job: u32, name: String, end: Result<Vec<u8>, String>) -> Outcome {
        if name == files::CLEAR {
            if let Err(e) = end {
                warn!("the maps of another world are not all cleared away yet: {e}");
            }
            return Outcome::Allow;
        }
        self.render.job_over(job, end);
        Outcome::Allow
    }

    fn on_hold_slot(&mut self, player: Player, slot: u32, was: u32) -> Outcome {
        self.full_slot(&player, slot, was);
        Outcome::Allow
    }

    fn on_toggle_sneak(&mut self, player: Player, sneaking: bool) -> Outcome {
        if sneaking {
            self.close_full(player.id);
        }
        Outcome::Allow
    }

    // While the map is open, clicks are the map's and nothing happens in the world. (None of these
    // may answer `Unhandled`: Flint would never tell of the next one.)

    fn on_swing(&mut self, player: Player, _item: Option<ItemStack>) -> Outcome {
        self.full_click(&player);
        Outcome::Allow
    }

    fn on_block_hit(&mut self, player: Player, _pos: BlockPos, _block: String, _face: Direction) -> Outcome {
        if self.full_click(&player) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_block_break(&mut self, player: Player, _pos: BlockPos, _block: String) -> Outcome {
        if self.has_full(player.id) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_interact(&mut self, player: Player, _hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if self.full_click(&player) {
            return Outcome::Cancel;
        }
        // The map in the hand opens the large one, but not in place of a chest.
        if block.is_none() && item.as_ref().is_some_and(is_ours) && server::can_show_pictures(player.id) && player.has_permission("maps.map") {
            self.open_full(&player);
            return Outcome::Cancel;
        }
        Outcome::Allow
    }

    fn on_interact_entity(&mut self, player: Player, _entity: Entity, _hand: Hand) -> Outcome {
        if self.full_click(&player) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_swap_hands(&mut self, player: Player) -> Outcome {
        if self.has_full(player.id) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_drop_item(&mut self, player: Player, _item: ItemStack) -> Outcome {
        if self.has_full(player.id) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_toggle_flight(&mut self, player: Player, _flying: bool) -> Outcome {
        if self.has_full(player.id) { Outcome::Cancel } else { Outcome::Allow }
    }

    fn on_damage(&mut self, player: Player, _amount: f32, _cause: String, _attacker: Option<i32>) -> DamageOutcome {
        // Somebody hits them: they have to see it.
        self.close_full(player.id);
        DamageOutcome::Allow
    }

    fn on_entity_damage(&mut self, _entity: Entity, _amount: f32, cause: String, attacker: Option<i32>) -> DamageOutcome {
        let theirs = cause.contains("player") && attacker.is_some_and(|a| self.has_full(a));
        if theirs { DamageOutcome::Cancel } else { DamageOutcome::Allow }
    }

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        let Some((form, response)) = panels::filled(&player, form, response) else { return Outcome::Allow };
        if let Some(press) = self.panels.answered(&player, form, &response) {
            self.full_pressed(&player, press);
            return Outcome::Allow;
        }
        if let Some((_, what)) = self.asked.remove(&form) {
            self.full_answered(&player, what, &response);
            return Outcome::Allow;
        }
        if self.forms.remove(&form).is_none() {
            return Outcome::Allow;
        }
        let FormResponse::Values(v) = response else { return Outcome::Allow };
        if let [FormValue::Toggle(on), FormValue::Choice(size), FormValue::Choice(corner), FormValue::Choice(zoom), FormValue::Choice(north), FormValue::Toggle(players), FormValue::Toggle(marks), FormValue::Toggle(hidden), rest @ ..] = v.as_slice() {
            let may_hide = player.has_permission("maps.hide");
            self.change(player.id, |c| {
                c.on = Some(*on);
                c.size = minimap::SIZES.get(*size as usize).map(|s| s.0.into());
                c.corner = minimap::CORNERS.get(*corner as usize).map(|s| s.0.into());
                c.zoom = *zoom % minimap::ZOOMS.len() as u32;
                c.rotate = Some(*north == 0);
                c.no_players = !players;
                c.no_markers = !marks;
                c.hidden = *hidden && may_hide;
                if let [FormValue::Toggle(large)] = rest {
                    c.large = *large;
                }
            });
            player.send_message("Minimap settings saved.");
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Outcome {
        match (command.as_str(), sender.player()) {
            ("map", _) => self.map_command(&sender, &args),
            ("minimap", Some(p)) => self.minimap_command(p, args.first().map_or("", String::as_str)),
            ("waypoint", Some(p)) => self.waypoint_command(p, &args),
            _ => error("Only players can use this command."),
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, command: String, args: Vec<String>) -> Option<Vec<String>> {
        let typed = args.last().map_or("", String::as_str);
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let names = |list: Vec<&String>| list.into_iter().filter(|n| n.starts_with(&typed.to_lowercase())).cloned().collect();
        let looks: Vec<&str> = markers::COLORS.iter().map(|c| c.0).chain(markers::ICONS).collect();
        Some(match (command.as_str(), words.as_slice()) {
            ("map", [_]) => matching(&["web", "hide", "show", "marker", "area", "render", "status", "cancel"], typed),
            ("map", ["render", _]) => matching(&["200", "overworld", "the_nether", "the_end"], typed),
            ("map", ["marker", _]) => matching(&["add", "remove", "list"], typed),
            ("map", ["area", _]) => matching(&["start", "point", "finish", "cancel", "remove"], typed),
            ("map", ["marker", "remove", _]) => names(self.markers.markers.keys().collect()),
            ("map", ["area", "remove", _]) => names(self.markers.areas.keys().collect()),
            ("map", ["marker" | "area", "add" | "start", _, _, ..]) | ("waypoint" | "wp", ["add", _, _, ..]) => matching(&looks, typed),
            ("minimap", [_]) => matching(&["on", "off", "rotate", "north", "settings", "item"], typed),
            ("waypoint" | "wp", [_]) => matching(&["add", "remove", "list"], typed),
            ("waypoint" | "wp", ["remove", _]) => names(sender.player().and_then(|p| self.visitors.get(&p.id)).map(|v| v.waypoints.keys().collect()).unwrap_or_default()),
            _ => Vec::new(),
        })
    }
}

impl Maps {
    fn each_second(&mut self, p: &Player) {
        let Some(v) = self.visitors.get(&p.id) else { return };
        // Back at the place of their last death: no more need to show the way.
        if let Some((w, x, y, z)) = &v.choice.death
            && w == dim_name(p.location.dimension)
            && p.health > 0.0
            && (p.location.x - *x as f64).abs() < 4.0
            && (p.location.y - *y as f64).abs() < 6.0
            && (p.location.z - *z as f64).abs() < 4.0
        {
            self.change(p.id, |c| c.death = None);
            return;
        }
        // Who cannot see the map on their screen hears once how to get one to hold.
        if self.cfg.minimap.enabled && !v.choice.told && self.tick > v.joined + 100 && v.choice.map.is_none() && !server::can_show_pictures(p.id) {
            p.send_message(&format!("{}Tip: Run {}/minimap{} to get a handheld minimap.", color::GRAY, color::WHITE, color::GRAY));
            self.change(p.id, |c| c.told = true);
        }
    }
}

flint_plugin::export!(Maps);
impact::stated!();
