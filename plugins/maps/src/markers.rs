//! Markers and areas on the maps: those made with `/map`, players' own waypoints, and those
//! other plugins send.

use crate::colors::{self, Rgb};
use crate::config;
use flint_plugin::storage;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The signs a marker can have. The web page and the minimap each draw their own.
pub const ICONS: [&str; 13] = ["pin", "house", "star", "flag", "skull", "portal", "waystone", "shop", "sword", "tower", "mine", "dot", "storm"];

pub const COLORS: [(&str, Rgb); 12] = [
    ("red", [0xe5, 0x48, 0x4d]), ("orange", [0xf0, 0x8c, 0x2e]), ("yellow", [0xf2, 0xc9, 0x3a]), ("lime", [0x7f, 0xc9, 0x3f]),
    ("green", [0x2f, 0x9e, 0x5b]), ("cyan", [0x2f, 0xb5, 0xb5]), ("blue", [0x3d, 0x7d, 0xe8]), ("purple", [0x8e, 0x5c, 0xe0]),
    ("pink", [0xe8, 0x6f, 0xb0]), ("brown", [0x94, 0x62, 0x3c]), ("white", [0xf2, 0xf2, 0xf2]), ("gray", [0x8a, 0x8f, 0x98]),
];

pub fn color(name: &str) -> Option<Rgb> {
    COLORS.iter().find(|c| c.0 == name).map(|c| c.1).or_else(|| colors::hex(name.strip_prefix('#')?))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub name: String,
    pub world: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub icon: String,
    /// `#rrggbb`.
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub name: String,
    pub world: String,
    /// The corners, in order.
    pub points: Vec<(i32, i32)>,
    pub color: String,
}

/// What another plugin says (topic `maps:marker` or `maps:area`).
#[derive(Deserialize)]
struct Told {
    id: String,
    #[serde(default)]
    remove: bool,
    name: Option<String>,
    world: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    icon: Option<String>,
    color: Option<String>,
    points: Option<Vec<(i32, i32)>>,
    /// The UUID of the only player who sees it, on their minimap.
    #[serde(rename = "for")]
    only: Option<String>,
}

/// A stone as the Waystones plugin tells of it.
#[derive(Deserialize)]
struct Stone {
    id: i64,
    kind: String,
    name: String,
    dimension: String,
    x: i32,
    y: i32,
    z: i32,
    global: bool,
    gone: bool,
}

/// Names of markers as keys: letters and digits of any script, `-` and `_`.
pub fn key(name: &str) -> String {
    let mut out: String = name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    out.truncate(out.char_indices().nth(48).map_or(out.len(), |c| c.0));
    out
}

#[derive(Default)]
pub struct Markers {
    pub markers: BTreeMap<String, Marker>,
    pub areas: BTreeMap<String, Area>,
    /// Of other plugins, by plugin and id; they send them again when the maps start.
    told: BTreeMap<String, Marker>,
    told_areas: BTreeMap<String, Area>,
    /// For one player each: their UUID and the marker.
    private: BTreeMap<String, (String, Marker)>,
    /// Counts changes, for the web page.
    pub version: u64,
}

const MOST: usize = 2000;

fn load<T: serde::de::DeserializeOwned>(prefix: &str) -> BTreeMap<String, T> {
    storage::keys(prefix).into_iter().filter_map(|k| Some((k[prefix.len()..].to_string(), serde_json::from_str(&storage::get(&k)?).ok()?))).collect()
}

fn keep<T: Serialize>(key: &str, v: &T) -> Result<(), String> {
    Ok(storage::set(key, serde_json::to_string(v).map_err(|e| e.to_string())?)?)
}

impl Markers {
    pub fn load() -> Markers {
        Markers { markers: load("marker/"), areas: load("area/"), version: 1, ..Default::default() }
    }

    pub fn set(&mut self, m: Marker) -> Result<(), String> {
        let k = key(&m.name);
        if k.is_empty() {
            return Err("Please enter a name".into());
        }
        if self.markers.len() >= MOST && !self.markers.contains_key(&k) {
            return Err(format!("Maximum of {MOST} markers reached"));
        }
        keep(&format!("marker/{k}"), &m)?;
        self.markers.insert(k, m);
        self.version += 1;
        Ok(())
    }

    pub fn set_area(&mut self, a: Area) -> Result<(), String> {
        let k = key(&a.name);
        keep(&format!("area/{k}"), &a)?;
        self.areas.insert(k, a);
        self.version += 1;
        Ok(())
    }

    /// Take a marker or an area away.
    pub fn remove(&mut self, name: &str) -> bool {
        let k = key(name);
        let gone = self.markers.remove(&k).is_some() | self.areas.remove(&k).is_some();
        if gone {
            storage::delete(&format!("marker/{k}"));
            storage::delete(&format!("area/{k}"));
            self.version += 1;
        }
        gone
    }

    /// What the Waystones plugin says of one of its stones (topic `waystones:stone`).
    pub fn stone(&mut self, payload: &str, only_global: bool) -> Result<(), String> {
        let s: Stone = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        let id = format!("waystones/{}", s.id);
        if s.gone || only_global && !s.global {
            if self.told.remove(&id).is_some() {
                self.version += 1;
            }
            return Ok(());
        }
        let color = if s.kind == "sharestone" { "purple" } else { "cyan" };
        let said = serde_json::json!({ "id": s.id.to_string(), "name": s.name, "world": s.dimension, "x": s.x, "y": s.y, "z": s.z, "icon": "waystone", "color": color });
        self.tell("waystones", "maps:marker", &said.to_string())
    }

    /// A message of another plugin.
    pub fn tell(&mut self, from: &str, topic: &str, payload: &str) -> Result<(), String> {
        let t: Told = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        let id = format!("{from}/{}", t.id);
        if t.remove {
            self.private.remove(&id);
            if self.told.remove(&id).is_some() | self.told_areas.remove(&id).is_some() {
                self.version += 1;
            }
            return Ok(());
        }
        let world = t.world.as_deref().map_or(Some(config::dim_name(flint_plugin::Dimension::Overworld)), |w| config::dim_named(w).map(config::dim_name));
        let world = world.ok_or("unknown world")?.to_string();
        let name = t.name.unwrap_or(t.id);
        let c = t.color.as_deref().map_or(Some(COLORS[6].1), color).ok_or("unknown color")?;
        let color = format!("#{:06x}", colors::number(c));
        let known = self.private.contains_key(&id) || self.told.contains_key(&id) || self.told_areas.contains_key(&id);
        if !known && self.told.len() + self.told_areas.len() + self.private.len() >= 2 * MOST {
            return Err("marker limit reached".into());
        }
        if topic == "maps:area" {
            let points = t.points.filter(|p| p.len() >= 3 && p.len() <= 500).ok_or("areas must have between 3 and 500 points")?;
            let a = Area { name, world, points, color };
            if self.told_areas.insert(id, a.clone()) != Some(a) {
                self.version += 1;
            }
            return Ok(());
        }
        let (Some(x), Some(z)) = (t.x, t.z) else { return Err("missing x and z coordinates".into()) };
        let icon = t.icon.filter(|i| ICONS.contains(&i.as_str())).unwrap_or_else(|| "pin".into());
        let m = Marker { name, world, x: x.floor() as i32, y: t.y.unwrap_or(64.0).floor() as i32, z: z.floor() as i32, icon, color };
        if let Some(player) = t.only {
            self.private.insert(id, (player, m));
            return Ok(());
        }
        if self.told.insert(id, m.clone()) != Some(m) {
            self.version += 1;
        }
        Ok(())
    }

    pub fn all(&self) -> impl Iterator<Item = &Marker> {
        self.markers.values().chain(self.told.values())
    }

    /// The markers only this player sees.
    pub fn only_for<'a>(&'a self, player: &'a str) -> impl Iterator<Item = &'a Marker> {
        self.private.values().filter(move |(p, _)| p == player).map(|(_, m)| m)
    }

    pub fn all_areas(&self) -> impl Iterator<Item = &Area> {
        self.areas.values().chain(self.told_areas.values())
    }
}

/// A player's own waypoints, seen by them alone.
pub mod own {
    use super::*;

    const MOST: usize = 50;

    pub fn load(uuid: &str) -> BTreeMap<String, Marker> {
        super::load(&format!("waypoint/{uuid}/"))
    }

    pub fn set(uuid: &str, list: &mut BTreeMap<String, Marker>, m: Marker) -> Result<(), String> {
        let k = key(&m.name);
        if k.is_empty() {
            return Err("Please enter a name".into());
        }
        if list.len() >= MOST && !list.contains_key(&k) {
            return Err(format!("You have reached the limit of {MOST} waypoints"));
        }
        keep(&format!("waypoint/{uuid}/{k}"), &m)?;
        list.insert(k, m);
        Ok(())
    }

    pub fn remove(uuid: &str, list: &mut BTreeMap<String, Marker>, name: &str) -> bool {
        let k = key(name);
        storage::delete(&format!("waypoint/{uuid}/{k}"));
        list.remove(&k).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_plugins_set_markers() {
        let mut m = Markers::default();
        m.tell("waystones", "maps:marker", r#"{"id":"a","name":"Home","x":-0.5,"z":9,"icon":"waystone","color":"cyan"}"#).unwrap();
        let v = m.version;
        m.tell("waystones", "maps:marker", r#"{"id":"a","name":"Home","x":-0.5,"z":9,"icon":"waystone","color":"cyan"}"#).unwrap();
        assert_eq!(v, m.version, "the same again changes nothing");
        let a = m.all().next().unwrap();
        assert_eq!((a.x, a.y, a.z, a.world.as_str(), a.color.as_str()), (-1, 64, 9, "overworld", "#2fb5b5"));
        assert!(m.tell("x", "maps:marker", r#"{"id":"b","world":"mars","x":1,"z":1}"#).is_err());
        assert!(m.tell("x", "maps:area", r#"{"id":"b","points":[[0,0],[1,1]]}"#).is_err());
        m.tell("x", "maps:area", r#"{"id":"b","points":[[0,0],[1,1],[0,1]]}"#).unwrap();
        m.tell("waystones", "maps:marker", r#"{"id":"a","remove":true}"#).unwrap();
        assert_eq!((m.all().count(), m.all_areas().count()), (0, 1));
    }

    #[test]
    fn waystones_are_places() {
        let mut m = Markers::default();
        let stone = |global: bool, gone: bool| format!(r#"{{"id":4,"kind":"waystone","block":"waystones:waystone","name":"Old Mill","dimension":"minecraft:the_nether","x":-3,"y":70,"z":8,"global":{global},"gone":{gone}}}"#);
        m.stone(&stone(false, false), true).unwrap();
        assert_eq!(m.all().count(), 0, "only the global ones");
        m.stone(&stone(false, false), false).unwrap();
        let a = m.all().next().unwrap();
        assert_eq!((a.name.as_str(), a.world.as_str(), a.x, a.y, a.z, a.icon.as_str()), ("Old Mill", "the_nether", -3, 70, 8, "waystone"));
        m.stone(&stone(false, true), false).unwrap();
        assert_eq!(m.all().count(), 0);
    }

    #[test]
    fn names_make_keys() {
        assert_eq!((key(" My Base! "), key("Ünï"), key("a/b")), ("my-base-".into(), "ünï".into(), "a-b".into()));
        assert_eq!(key(&"é".repeat(90)).chars().count(), 48);
    }
}
