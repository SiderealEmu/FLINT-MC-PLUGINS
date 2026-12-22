//! Create's advancements (`AllAdvancements`): a tab of their own in the advancement screen,
//! brought as data pack files. Each is earned only when this plugin grants it (its one
//! criterion is `minecraft:impossible`), as Create's own triggers do: when the item that
//! stands for it is in a player's inventory, or when something happens near them.

use std::collections::HashSet;

use flint_plugin::prelude::*;

use crate::plugin::Create;
use crate::state::{self, Key};

/// `CreateAdvancement.TaskType`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// No toast and nothing in chat.
    Silent,
    Normal,
    /// Also said in chat.
    Noisy,
    /// A goal.
    Expert,
    /// A goal, hidden until earned.
    Secret,
}

pub struct Adv {
    pub id: &'static str,
    pub icon: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// The one before it in the tree ("" for the root).
    pub parent: &'static str,
    pub kind: Kind,
    /// Earned by having this item (`whenIconCollected`, `whenItemCollected`).
    pub collect: &'static str,
    /// Earned by joining (`awardedForFree`).
    pub free: bool,
}

pub use crate::adv_data::ALL;

/// How far from a machine a player earns what it does (Create gives it to whoever placed
/// the machine; this port to the players near it).
const NEAR: f64 = 16.0;

/// Where some of the icons are called otherwise in this port.
fn icon_item(id: &str) -> &str {
    match id {
        "create:seats" => "create:green_seat",
        "create:table_cloths" => "create:red_table_cloth",
        "create:brass_hand" => "create:brass_ingot",
        "create:chest_minecart_contraption" => "minecraft:chest_minecart",
        other => other,
    }
}

/// An advancement's file, as a data pack writes it.
fn json(a: &Adv) -> String {
    let icon = icon_item(a.icon);
    let icon = match icon.strip_prefix("create:") {
        Some(_) => format!(r#"{{"id":"minecraft:recovery_compass","components":{{"minecraft:item_model":"{icon}"}}}}"#),
        None => format!(r#"{{"id":"{icon}"}}"#),
    };
    let (frame, toast, chat, hidden) = match a.kind {
        Kind::Silent => ("task", false, false, false),
        Kind::Normal => ("task", true, false, false),
        Kind::Noisy => ("task", true, true, false),
        Kind::Expert => ("goal", true, true, false),
        Kind::Secret => ("goal", true, true, true),
    };
    let text = |s: &str| serde_json_str(s);
    let (parent, background) = if a.parent.is_empty() { (String::new(), r#""background":"minecraft:block/andesite","#) } else { (format!(r#""parent":"create:{}","#, a.parent), "") };
    format!(
        r#"{{{parent}"display":{{{background}"icon":{icon},"title":{},"description":{},"frame":"{frame}","show_toast":{toast},"announce_to_chat":{chat},"hidden":{hidden}}},"criteria":{{"create":{{"trigger":"minecraft:impossible"}}}}}}"#,
        text(a.title),
        text(a.description)
    )
}

fn serde_json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The advancement files, for `content`.
pub fn files(mut c: Content) -> Content {
    for a in ALL {
        c = c.world_file(&format!("create/advancement/{}.json", a.id), json(a));
    }
    c
}

/// What this session has granted already, so that each is asked for once.
#[derive(Default)]
pub struct Granted(HashSet<(String, &'static str)>);

/// Grants an advancement to a player.
pub fn award(c: &mut Create, player: &str, id: &'static str) {
    if !ALL.iter().any(|a| a.id == id) || !c.granted.0.insert((player.to_string(), id)) {
        return;
    }
    server::run_command(&format!("advancement grant {player} only create:{id}"));
}

thread_local! {
    /// Things that happened, kept for the next tick: machines note them while they hold
    /// the plugin's state.
    static NOTED: std::cell::RefCell<Vec<(Location, &'static str)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes that something worth an advancement happened at a block: the players near it get
/// it on the next tick.
pub fn note(k: &Key, id: &'static str) {
    note_at(state::block_pos(k).center(), id);
}

pub fn note_at(at: Location, id: &'static str) {
    NOTED.with(|n| {
        let mut n = n.borrow_mut();
        if n.len() < 256 && !n.iter().any(|(_, i)| *i == id) {
            n.push((at, id));
        }
    });
}

/// Grants an advancement to the players near a block.
pub fn award_near(c: &mut Create, k: &Key, id: &'static str) {
    award_at(c, state::block_pos(k).center(), id);
}

fn award_at(c: &mut Create, at: Location, id: &'static str) {
    let names: Vec<String> = server::online_players()
        .into_iter()
        .filter(|p| p.location.dimension == at.dimension && (p.location.x - at.x).powi(2) + (p.location.y - at.y).powi(2) + (p.location.z - at.z).powi(2) <= NEAR * NEAR)
        .map(|p| p.name)
        .collect();
    for n in names {
        award(c, &n, id);
    }
}

/// Earned by having an item, besides the icons Create counts (the casings come from using
/// alloy or ingots on wood, which puts them in the inventory).
const COLLECTED: &[(&str, &str)] = &[
    ("andesite_casing", "create:andesite_casing"),
    ("brass_casing", "create:brass_casing"),
    ("copper_casing", "create:copper_casing"),
    ("train_casing_00", "create:railway_casing"),
    ("extendo_grip", "create:extendo_grip"),
];

fn held_grip(h: &Option<ItemStack>) -> bool {
    h.as_ref().is_some_and(|s| s.id == "create:extendo_grip")
}

/// Every two seconds: the free ones, and those earned by having an item.
pub fn tick(c: &mut Create) {
    for (at, id) in NOTED.with(|n| std::mem::take(&mut *n.borrow_mut())) {
        award_at(c, at, id);
    }
    if c.tick % 40 != 13 {
        return;
    }
    for p in server::online_players() {
        let have: HashSet<String> = server::inventory(p.id).into_iter().flatten().map(|s| crate::assembly::id_of(&s)).collect();
        for a in ALL {
            if a.free || (!a.collect.is_empty() && have.contains(a.collect)) {
                award(c, &p.name, a.id);
            }
        }
        for (id, item) in COLLECTED {
            if have.contains(*item) {
                award(c, &p.name, id);
            }
        }
        // `wrench_goggles`: goggles worn and a wrench held.
        let inv = server::inventory(p.id);
        let worn = inv.get(39).and_then(|s| s.as_ref()).is_some_and(|s| s.id == "create:goggles");
        let held = p.held_item.as_ref().is_some_and(|s| s.id == crate::plugin::WRENCH);
        if worn && held {
            award(c, &p.name, "wrench_goggles");
        }
        // `extendo_grip_dual`: one in each hand.
        if held_grip(&p.held_item) && inv.get(40).and_then(|s| s.as_ref()).is_some_and(|s| s.id == "create:extendo_grip") {
            award(c, &p.name, "extendo_grip_dual");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_parent_is_there_and_comes_first() {
        let mut seen = HashSet::new();
        for a in ALL {
            assert!(a.parent.is_empty() || seen.contains(a.parent), "{} before {}", a.parent, a.id);
            seen.insert(a.id);
        }
    }

    #[test]
    fn files_are_json() {
        for a in ALL {
            let j = json(a);
            assert_eq!(j.matches('{').count(), j.matches('}').count(), "{j}");
        }
    }
}
