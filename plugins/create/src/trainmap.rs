//! The train map (Create's map integrations, `compat/trainmap`): with the Maps plugin on the
//! server, its maps show every station and where each train is and where it is going.
//!
//! The Maps plugin takes places on the topic `maps:marker` (see plugins/maps/README.md) and says
//! `maps:ready` when it starts, as it keeps none over a restart. Markers are sent only when
//! they change, once a second at most.

use std::cell::RefCell;
use std::collections::BTreeMap;

use flint_plugin::server;

use crate::plugin::Create;

thread_local! {
    /// What the maps were last told, by marker id.
    static TOLD: RefCell<BTreeMap<String, String>> = RefCell::new(BTreeMap::new());
}

/// How often the train markers move, in ticks.
pub const EVERY: u64 = 20;

fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// A dimension as the maps name it; None for one the maps do not draw.
fn world(dim: u8) -> Option<&'static str> {
    match dim {
        0 => Some("overworld"),
        1 => Some("the_nether"),
        2 => Some("the_end"),
        _ => None,
    }
}

/// One marker as the maps take it.
pub fn marker(id: &str, name: &str, dim: u8, (x, y, z): (f64, f64, f64), icon: &str, color: &str) -> Option<String> {
    let w = world(dim)?;
    Some(format!(
        "{{\"id\":{},\"name\":{},\"world\":\"{w}\",\"x\":{:.1},\"y\":{:.0},\"z\":{:.1},\"icon\":\"{icon}\",\"color\":\"{color}\"}}",
        quoted(id),
        quoted(name),
        x,
        y.floor(),
        z
    ))
}

/// Every marker the maps should show now.
fn wanted(c: &Create) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (k, s) in &c.stations {
        let id = format!("create-station-{}-{}-{}-{}", k.0, k.1.x, k.1.y, k.1.z);
        let name = if s.name.is_empty() { "Train Station".to_string() } else { format!("Station {}", s.name) };
        let at = (k.1.x as f64 + 0.5, k.1.y as f64, k.1.z as f64 + 0.5);
        out.extend(marker(&id, &name, k.0, at, "flag", "orange").map(|m| (id, m)));
    }
    for (id, name, dim, at) in crate::train::on_map(c) {
        let id = format!("create-train-{id}");
        out.extend(marker(&id, &name, dim, at, "dot", "yellow").map(|m| (id, m)));
    }
    out
}

/// Tells the maps what changed (from the tick, every `EVERY` ticks).
pub fn update(c: &Create) {
    let now = wanted(c);
    TOLD.with(|t| {
        let mut told = t.borrow_mut();
        let gone: Vec<String> = told.keys().filter(|k| !now.contains_key(*k)).cloned().collect();
        for k in gone {
            server::publish("maps:marker", &format!("{{\"id\":{},\"remove\":true}}", quoted(&k)));
            told.remove(&k);
        }
        for (k, m) in now {
            if told.get(&k) != Some(&m) {
                server::publish("maps:marker", &m);
                told.insert(k, m);
            }
        }
    });
}

/// The maps started afresh and know nothing: everything is sent again.
pub fn maps_ready(c: &Create) {
    TOLD.with(|t| t.borrow_mut().clear());
    update(c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_are_json() {
        let m = marker("create-train-5", "Train to \"Xi\"", 1, (10.25, 64.9, -3.0), "dot", "yellow").unwrap();
        assert_eq!(m, r#"{"id":"create-train-5","name":"Train to \"Xi\"","world":"the_nether","x":10.2,"y":64,"z":-3.0,"icon":"dot","color":"yellow"}"#);
        assert!(marker("a", "b", 9, (0.0, 0.0, 0.0), "dot", "red").is_none());
    }
}
