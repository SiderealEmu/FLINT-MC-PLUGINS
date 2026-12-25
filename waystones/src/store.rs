//! Every stone, and what each player knows of them. Kept in memory and written through to
//! the plugin's database.

use crate::content::Part;
use crate::names;
use flint_plugin::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// A block's place: dimension (0 overworld, 1 nether, 2 end, then those of data packs), x, y, z.
pub type Spot = (u8, i32, i32, i32);

pub fn dim_of(d: u8) -> Dimension {
    dims::from_code(d)
}

pub fn dim_code(d: Dimension) -> u8 {
    dims::code(d)
}

pub fn dim_name(d: u8) -> &'static str {
    match d {
        0 => "§aOverworld",
        1 => "§cNether",
        2 => "§eThe End",
        d => dims::id(dims::from_code(d)),
    }
}

pub fn spot(p: BlockPos) -> Spot {
    (dim_code(p.dimension), p.x, p.y, p.z)
}

pub fn pos(s: Spot) -> BlockPos {
    BlockPos::in_dimension(dim_of(s.0), s.1, s.2, s.3)
}

pub fn up(s: Spot, n: i32) -> Spot {
    (s.0, s.1, s.2 + n, s.3)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Whoever has found it may go there.
    Found,
    /// Everyone may go there, found or not.
    Global,
    /// Only its owner and the players they invited.
    Private,
}

impl Access {
    fn code(self) -> i64 {
        self as i64
    }
    fn from(v: i64) -> Access {
        [Access::Found, Access::Global, Access::Private][v.clamp(0, 2) as usize]
    }
    pub fn title(self) -> &'static str {
        match self {
            Access::Found => "§aAnyone who has found it",
            Access::Global => "§bGlobal: everyone",
            Access::Private => "§cPrivate: only you and those you invite",
        }
    }
}

/// How a plate picks among several shards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    First,
    Turns,
    Random,
    Ask,
}

impl Pick {
    pub fn next(self) -> Pick {
        [Pick::Turns, Pick::Random, Pick::Ask, Pick::First][self as usize]
    }
    pub fn title(self) -> &'static str {
        ["the first shard", "each shard in turn", "a random shard", "the traveller picks"][self as usize]
    }
}

/// What redstone does to a plate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Ignore,
    Stops,
    Needs,
}

impl Power {
    pub fn next(self) -> Power {
        [Power::Stops, Power::Needs, Power::Ignore][self as usize]
    }
    pub fn title(self) -> &'static str {
        ["ignored", "a signal stops it", "works only with a signal"][self as usize]
    }
}

/// A waystone, a sharestone or a warp plate.
#[derive(Clone, Debug)]
pub struct Point {
    pub id: i64,
    pub part: Part,
    /// Its (lower) block.
    pub at: Spot,
    /// Which way its front looks: 0 south, 1 west, 2 north, 3 east.
    pub front: u8,
    pub name: String,
    pub owner: Option<String>,
    pub owner_name: String,
    pub access: Access,
    /// The world made it: nobody's to break or close.
    pub natural: bool,
    /// Picked up: it is an item somewhere, and remembers its name until placed again.
    pub packed: bool,
    /// Items that do something to whoever arrives.
    pub mods: Vec<String>,
    /// Where a plate's shards lead.
    pub shards: Vec<i64>,
    pub pick: Pick,
    pub power: Power,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Known {
    pub favourite: bool,
    pub hidden: bool,
    /// When they last went there (a counter, bigger is later).
    pub last: i64,
}

#[derive(Clone, Debug)]
pub struct Portal {
    pub id: i64,
    /// Where its middle floats.
    pub at: Location,
    pub to: i64,
    /// Game time it closes at.
    pub until: i64,
}

#[derive(Clone, Debug)]
pub struct Memorial {
    pub at: Location,
    pub until: i64,
}

#[derive(Default)]
pub struct Store {
    pub points: BTreeMap<i64, Point>,
    pub by_spot: HashMap<Spot, i64>,
    by_chunk: HashMap<(u8, i32, i32), Vec<i64>>,
    /// The warp plates that lie somewhere.
    pub plates: BTreeSet<i64>,
    pub known: HashMap<String, HashMap<i64, Known>>,
    pub guests: HashMap<i64, HashMap<String, String>>,
    pub portals: Vec<Portal>,
    pub memorials: HashMap<String, Memorial>,
    /// Tethers: number -> the two players (uuid, name).
    pub tethers: HashMap<i64, [(String, String); 2]>,
    /// Models to take away once their chunk is back.
    pub leftovers: HashSet<Spot>,
    clock: i64,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS points (
    id INTEGER PRIMARY KEY AUTOINCREMENT, block TEXT NOT NULL, dim INTEGER NOT NULL, x INTEGER NOT NULL, y INTEGER NOT NULL, z INTEGER NOT NULL,
    front INTEGER NOT NULL, name TEXT NOT NULL, owner TEXT, owner_name TEXT NOT NULL, access INTEGER NOT NULL, is_natural INTEGER NOT NULL,
    packed INTEGER NOT NULL, mods TEXT NOT NULL, shards TEXT NOT NULL, pick INTEGER NOT NULL, power INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS known (player TEXT NOT NULL, point INTEGER NOT NULL, favourite INTEGER NOT NULL, hidden INTEGER NOT NULL, last INTEGER NOT NULL, PRIMARY KEY (player, point));
CREATE TABLE IF NOT EXISTS guests (point INTEGER NOT NULL, player TEXT NOT NULL, name TEXT NOT NULL, PRIMARY KEY (point, player));
CREATE TABLE IF NOT EXISTS portals (id INTEGER PRIMARY KEY AUTOINCREMENT, dim INTEGER, x REAL, y REAL, z REAL, yaw REAL, dest INTEGER, until INTEGER);
CREATE TABLE IF NOT EXISTS memorials (player TEXT PRIMARY KEY, dim INTEGER, x REAL, y REAL, z REAL, until INTEGER);
CREATE TABLE IF NOT EXISTS tethers (id INTEGER PRIMARY KEY AUTOINCREMENT, a TEXT, a_name TEXT, b TEXT, b_name TEXT);
CREATE TABLE IF NOT EXISTS leftovers (dim INTEGER, x INTEGER, y INTEGER, z INTEGER, PRIMARY KEY (dim, x, y, z));
";

fn list(ids: &[i64]) -> String {
    ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
}

fn int(v: &DbValue) -> i64 {
    v.as_i64().unwrap_or(0)
}

fn text(v: &DbValue) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn place(row: &[DbValue], yaw: f32) -> Location {
    let f = |i: usize| row[i].as_f64().unwrap_or(0.0);
    Location { dimension: dim_of(int(&row[0]) as u8), x: f(1), y: f(2), z: f(3), yaw, pitch: 0.0 }
}

/// Runs a write; a database that fails is worth a line in the log, not a lost event.
fn write(sql: &str, params: &[DbValue]) {
    if let Err(e) = db::execute(sql, params) {
        flint_plugin::error!("the database refused a change: {e}");
    }
}

impl Store {
    pub fn open() -> Result<Store, String> {
        db::batch(SCHEMA)?;
        let mut s = Store::default();
        let q = "SELECT id, block, dim, x, y, z, front, name, owner, owner_name, access, is_natural, packed, mods, shards, pick, power FROM points";
        for r in db::query(q, &[])?.rows {
            let Some(part) = Part::parse(r[1].as_str().unwrap_or("")) else { continue };
            s.index(Point {
                id: int(&r[0]),
                part,
                at: (int(&r[2]) as u8, int(&r[3]) as i32, int(&r[4]) as i32, int(&r[5]) as i32),
                front: (int(&r[6]) & 3) as u8,
                name: text(&r[7]),
                owner: r[8].as_str().map(str::to_string),
                owner_name: text(&r[9]),
                access: Access::from(int(&r[10])),
                natural: int(&r[11]) != 0,
                packed: int(&r[12]) != 0,
                mods: text(&r[13]).split(',').filter(|m| !m.is_empty()).map(str::to_string).collect(),
                shards: text(&r[14]).split(',').filter_map(|m| m.parse().ok()).collect(),
                pick: [Pick::First, Pick::Turns, Pick::Random, Pick::Ask][int(&r[15]).clamp(0, 3) as usize],
                power: [Power::Ignore, Power::Stops, Power::Needs][int(&r[16]).clamp(0, 2) as usize],
            });
        }
        for r in db::query("SELECT player, point, favourite, hidden, last FROM known", &[])?.rows {
            let k = Known { favourite: int(&r[2]) != 0, hidden: int(&r[3]) != 0, last: int(&r[4]) };
            s.clock = s.clock.max(k.last);
            s.known.entry(text(&r[0])).or_default().insert(int(&r[1]), k);
        }
        for r in db::query("SELECT point, player, name FROM guests", &[])?.rows {
            s.guests.entry(int(&r[0])).or_default().insert(text(&r[1]), text(&r[2]));
        }
        for r in db::query("SELECT dim, x, y, z, id, yaw, dest, until FROM portals", &[])?.rows {
            s.portals.push(Portal { id: int(&r[4]), at: place(&r, r[5].as_f64().unwrap_or(0.0) as f32), to: int(&r[6]), until: int(&r[7]) });
        }
        for r in db::query("SELECT dim, x, y, z, player, until FROM memorials", &[])?.rows {
            s.memorials.insert(text(&r[4]), Memorial { at: place(&r, 0.0), until: int(&r[5]) });
        }
        for r in db::query("SELECT id, a, a_name, b, b_name FROM tethers", &[])?.rows {
            s.tethers.insert(int(&r[0]), [(text(&r[1]), text(&r[2])), (text(&r[3]), text(&r[4]))]);
        }
        for r in db::query("SELECT dim, x, y, z FROM leftovers", &[])?.rows {
            s.leftovers.insert((int(&r[0]) as u8, int(&r[1]) as i32, int(&r[2]) as i32, int(&r[3]) as i32));
        }
        Ok(s)
    }

    fn index(&mut self, p: Point) {
        if !p.packed {
            self.by_spot.insert(p.at, p.id);
            self.by_chunk.entry((p.at.0, p.at.1 >> 4, p.at.3 >> 4)).or_default().push(p.id);
            if p.part == Part::Plate {
                self.plates.insert(p.id);
            }
        }
        self.points.insert(p.id, p);
    }

    fn unindex(&mut self, id: i64) {
        self.plates.remove(&id);
        let Some(p) = self.points.get(&id) else { return };
        if self.by_spot.get(&p.at) == Some(&id) {
            self.by_spot.remove(&p.at);
        }
        if let Some(l) = self.by_chunk.get_mut(&(p.at.0, p.at.1 >> 4, p.at.3 >> 4)) {
            l.retain(|&i| i != id);
        }
    }

    pub fn in_chunk(&self, dim: u8, x: i32, z: i32) -> Vec<i64> {
        self.by_chunk.get(&(dim, x, z)).cloned().unwrap_or_default()
    }

    /// The stone a block belongs to, whichever half it is.
    pub fn at(&self, s: Spot) -> Option<&Point> {
        if let Some(p) = self.by_spot.get(&s).and_then(|i| self.points.get(i)) {
            return Some(p);
        }
        self.by_spot.get(&up(s, -1)).and_then(|i| self.points.get(i)).filter(|p| p.part.tall())
    }

    /// Adds a stone; `p.id` is ignored. Returns its number.
    pub fn add(&mut self, mut p: Point) -> Result<i64, String> {
        // Whatever the plugin thought stood there is gone.
        if let Some(&old) = self.by_spot.get(&p.at) {
            self.remove(old);
        }
        db::execute(
            "INSERT INTO points (block, dim, x, y, z, front, name, owner, owner_name, access, is_natural, packed, mods, shards, pick, power) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            &Self::row(&p),
        )?;
        p.id = db::last_insert_id();
        let id = p.id;
        self.index(p);
        Ok(id)
    }

    fn row(p: &Point) -> Vec<DbValue> {
        vec![
            p.part.id().into(),
            (p.at.0 as i64).into(),
            p.at.1.into(),
            p.at.2.into(),
            p.at.3.into(),
            (p.front as i64).into(),
            p.name.as_str().into(),
            p.owner.clone().into(),
            p.owner_name.as_str().into(),
            p.access.code().into(),
            p.natural.into(),
            p.packed.into(),
            p.mods.join(",").into(),
            list(&p.shards).into(),
            (p.pick as i64).into(),
            (p.power as i64).into(),
        ]
    }

    /// Changes a stone and saves it.
    pub fn change(&mut self, id: i64, f: impl FnOnce(&mut Point)) {
        let Some(mut p) = self.points.get(&id).cloned() else { return };
        self.unindex(id);
        f(&mut p);
        if !p.packed {
            if let Some(&old) = self.by_spot.get(&p.at) {
                self.remove(old);
            }
        }
        let mut row = Self::row(&p);
        row.push(id.into());
        write(
            "UPDATE points SET block=?, dim=?, x=?, y=?, z=?, front=?, name=?, owner=?, owner_name=?, access=?, is_natural=?, packed=?, mods=?, shards=?, pick=?, power=? WHERE id=?",
            &row,
        );
        self.index(p);
    }

    /// Forgets a stone for good, and everyone's memory of it.
    pub fn remove(&mut self, id: i64) {
        self.unindex(id);
        self.points.remove(&id);
        self.guests.remove(&id);
        for k in self.known.values_mut() {
            k.remove(&id);
        }
        for sql in ["DELETE FROM points WHERE id=?", "DELETE FROM known WHERE point=?", "DELETE FROM guests WHERE point=?"] {
            write(sql, &[id.into()]);
        }
    }

    pub fn known(&self, player: &str, id: i64) -> Option<Known> {
        self.known.get(player)?.get(&id).copied()
    }

    /// How many points a player knows.
    pub fn knows(&self, player: &str) -> usize {
        self.known.get(player).map_or(0, HashMap::len)
    }

    pub fn set_known(&mut self, player: &str, id: i64, k: Known) {
        self.known.entry(player.to_string()).or_default().insert(id, k);
        write(
            "INSERT OR REPLACE INTO known (player, point, favourite, hidden, last) VALUES (?,?,?,?,?)",
            &[player.into(), id.into(), k.favourite.into(), k.hidden.into(), k.last.into()],
        );
    }

    /// Notes that a player went to a stone.
    pub fn visited(&mut self, player: &str, id: i64) {
        self.clock += 1;
        let k = self.known(player, id).unwrap_or_default();
        self.set_known(player, id, Known { last: self.clock, ..k });
    }

    pub fn is_guest(&self, id: i64, player: &str) -> bool {
        self.guests.get(&id).is_some_and(|g| g.contains_key(player))
    }

    /// Invites a player to a private stone, or takes the invitation back.
    pub fn set_guest(&mut self, id: i64, player: &str, name: &str, welcome: bool) {
        let g = self.guests.entry(id).or_default();
        if welcome {
            g.insert(player.to_string(), name.to_string());
            write("INSERT OR REPLACE INTO guests (point, player, name) VALUES (?,?,?)", &[id.into(), player.into(), name.into()]);
        } else {
            g.remove(player);
            write("DELETE FROM guests WHERE point=? AND player=?", &[id.into(), player.into()]);
        }
    }

    /// Whether a player may go to (and use) a stone at all.
    pub fn may_use(&self, p: &Point, player: &str) -> bool {
        p.access != Access::Private || p.owner.as_deref() == Some(player) || self.is_guest(p.id, player)
    }

    /// The waystones a player can travel to: those they have found, and the global ones.
    pub fn reachable(&self, player: &str) -> Vec<(&Point, Known)> {
        let known = self.known.get(player);
        self.points
            .values()
            .filter(|p| matches!(p.part, Part::Way { .. }) && !p.packed && self.may_use(p, player))
            .filter_map(|p| match known.and_then(|k| k.get(&p.id)) {
                Some(k) => Some((p, *k)),
                None => (p.access == Access::Global || self.is_guest(p.id, player)).then(|| (p, Known::default())),
            })
            .collect()
    }

    /// Whether a player has a stone of their own standing nearby, or how many in all.
    pub fn owned(&self, player: &str) -> usize {
        self.points.values().filter(|p| p.part.tall() && !p.packed && !p.natural && p.owner.as_deref() == Some(player)).count()
    }

    pub fn free_name(&self, seed: u64) -> String {
        names::pick(seed, |n| self.points.values().any(|p| p.name == n))
    }

    pub fn add_portal(&mut self, at: Location, to: i64, until: i64) -> Result<(), String> {
        db::execute(
            "INSERT INTO portals (dim, x, y, z, yaw, dest, until) VALUES (?,?,?,?,?,?,?)",
            &[(dim_code(at.dimension) as i64).into(), at.x.into(), at.y.into(), at.z.into(), (at.yaw as f64).into(), to.into(), until.into()],
        )?;
        self.portals.push(Portal { id: db::last_insert_id(), at, to, until });
        Ok(())
    }

    pub fn remove_portal(&mut self, id: i64) {
        self.portals.retain(|p| p.id != id);
        write("DELETE FROM portals WHERE id=?", &[id.into()]);
    }

    pub fn set_memorial(&mut self, player: &str, m: Memorial) {
        write(
            "INSERT OR REPLACE INTO memorials (player, dim, x, y, z, until) VALUES (?,?,?,?,?,?)",
            &[player.into(), (dim_code(m.at.dimension) as i64).into(), m.at.x.into(), m.at.y.into(), m.at.z.into(), m.until.into()],
        );
        self.memorials.insert(player.to_string(), m);
    }

    pub fn take_memorial(&mut self, player: &str) -> Option<Memorial> {
        write("DELETE FROM memorials WHERE player=?", &[player.into()]);
        self.memorials.remove(player)
    }

    pub fn add_tether(&mut self, a: (&str, &str), b: (&str, &str)) -> Result<i64, String> {
        db::execute("INSERT INTO tethers (a, a_name, b, b_name) VALUES (?,?,?,?)", &[a.0.into(), a.1.into(), b.0.into(), b.1.into()])?;
        let id = db::last_insert_id();
        let own = |p: (&str, &str)| (p.0.to_string(), p.1.to_string());
        self.tethers.insert(id, [own(a), own(b)]);
        Ok(id)
    }

    /// Cuts every tether of a player; how many there were.
    pub fn cut_tethers(&mut self, player: &str) -> usize {
        let before = self.tethers.len();
        self.tethers.retain(|_, t| t.iter().all(|p| p.0 != player));
        write("DELETE FROM tethers WHERE a=? OR b=?", &[player.into(), player.into()]);
        before - self.tethers.len()
    }

    pub fn add_leftover(&mut self, s: Spot) {
        if self.leftovers.insert(s) {
            write("INSERT OR IGNORE INTO leftovers VALUES (?,?,?,?)", &[(s.0 as i64).into(), s.1.into(), s.2.into(), s.3.into()]);
        }
    }

    pub fn clear_leftover(&mut self, s: Spot) {
        if self.leftovers.remove(&s) {
            write("DELETE FROM leftovers WHERE dim=? AND x=? AND y=? AND z=?", &[(s.0 as i64).into(), s.1.into(), s.2.into(), s.3.into()]);
        }
    }
}
