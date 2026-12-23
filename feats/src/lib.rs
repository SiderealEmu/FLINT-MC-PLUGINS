//! Advancements of a plugin's own. A plugin lists its [`Feat`]s, hands them to the server with
//! [`content`], and calls [`give`] or [`step`] when a player has done something. Java shows
//! them in the game's own screen; Bedrock has none for them, so the Guide draws one
//! (`/advancements`) and shows Bedrock players the toast.
//!
//! The first feat of a list is the tab itself: everybody has it from the start.

use flint_plugin::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Task,
    Goal,
    /// Said in the chat too.
    Challenge,
}

#[derive(Clone, Debug)]
pub struct Feat {
    pub id: String,
    /// The one it follows on; empty for the first.
    pub parent: String,
    pub icon: String,
    pub title: String,
    pub about: String,
    pub frame: Frame,
    /// Seen only by those who have it.
    pub hidden: bool,
    /// Its steps, all of them needed: a name, and what fulfils it (none: the plugin says so).
    pub steps: Vec<(String, Option<Value>)>,
}

/// The step of a feat that has only one.
const DONE: &str = "done";

impl Feat {
    /// `icon` is an item, the game's or a plugin's own.
    pub fn new(id: &str, parent: &str, icon: &str, title: &str, about: &str) -> Feat {
        let s = str::to_string;
        Feat { id: s(id), parent: s(parent), icon: s(icon), title: s(title), about: s(about), frame: Frame::Task, hidden: false, steps: vec![(s(DONE), None)] }
    }

    /// The first of a list.
    pub fn tab(icon: &str, title: &str, about: &str) -> Feat {
        Feat::new("root", "", icon, title, about).when(json!({"trigger": "minecraft:tick"}))
    }

    pub fn goal(mut self) -> Feat {
        self.frame = Frame::Goal;
        self
    }

    pub fn challenge(mut self) -> Feat {
        self.frame = Frame::Challenge;
        self
    }

    pub fn hidden(mut self) -> Feat {
        self.hidden = true;
        self
    }

    /// Several things to do, each told with [`step`].
    pub fn steps<S: ToString>(mut self, names: impl IntoIterator<Item = S>) -> Feat {
        self.steps = names.into_iter().map(|n| (n.to_string(), None)).collect();
        self
    }

    /// The server itself sees when it is done: a criterion as data packs write it.
    pub fn when(mut self, criterion: Value) -> Feat {
        self.steps = vec![(DONE.into(), Some(criterion))];
        self
    }

    /// The same with several of them, all needed.
    pub fn when_all(mut self, criteria: impl IntoIterator<Item = (String, Value)>) -> Feat {
        self.steps = criteria.into_iter().map(|(n, c)| (n, Some(c))).collect();
        self
    }

    fn json(&self, plugin: &str, background: &str) -> Value {
        // Items of plugins are not the game's, so one of those with that item's look stands in.
        let icon = if self.icon.starts_with("minecraft:") {
            json!({"id": self.icon})
        } else {
            json!({"id": "minecraft:recovery_compass", "components": {"minecraft:item_model": self.icon}})
        };
        let frame = match self.frame {
            Frame::Task => "task",
            Frame::Goal => "goal",
            Frame::Challenge => "challenge",
        };
        let first = self.parent.is_empty();
        let mut display = json!({
            "icon": icon, "title": self.title, "description": self.about, "frame": frame,
            "show_toast": !first, "announce_to_chat": self.frame == Frame::Challenge, "hidden": self.hidden,
        });
        if first {
            display["background"] = background.into();
        }
        let never = json!({"trigger": "minecraft:impossible"});
        let criteria: Map<String, Value> = self.steps.iter().map(|(n, c)| (n.clone(), c.clone().unwrap_or_else(|| never.clone()))).collect();
        let mut out = json!({"display": display, "criteria": criteria});
        if !first {
            out["parent"] = format!("{plugin}:{}", self.parent).into();
        }
        out
    }
}

/// A criterion: the player is somewhere. `place` is a location as data packs' predicates have it.
pub fn at(place: Value) -> Value {
    being(json!({"minecraft:location": place}))
}

/// A criterion: the player is as this predicate of entities says, looked at once a second.
pub fn being(predicate: Value) -> Value {
    json!({"trigger": "minecraft:location", "conditions": {"player": {"type": "minecraft:entity_properties", "entity": "this", "predicate": predicate}}})
}

/// Brings the advancements. `background` is the picture behind the tab on Java: a block's
/// (`minecraft:block/andesite`) or one of the game's own for this.
pub fn content(content: Content, plugin: &str, background: &str, feats: &[Feat]) -> Content {
    feats.iter().fold(content, |c, f| c.world_file(&format!("{plugin}/advancement/{}.json", f.id), f.json(plugin, background).to_string()))
}

/// Gives a player a feat (`skills:first_level`). It does no harm if they have it already.
pub fn give(p: &Player, id: &str) {
    if let Err(e) = p.grant_advancement(id) {
        flint_plugin::warn!("{id} cannot be given: {e}");
    }
}

/// Gives a player one step of a feat; the last one that is missing completes it.
pub fn step(p: &Player, id: &str, name: &str) {
    if let Err(e) = server::grant_advancement(p.id, id, Some(name)) {
        flint_plugin::warn!("{name} of {id} cannot be given: {e}");
    }
}

/// How many steps of a feat a player has.
pub fn count(p: &Player, id: &str) -> usize {
    p.advancement(id).map_or(0, |a| a.has.len())
}

/// Adds to a number kept for a player (blocks flown) and gives what it is enough for.
pub fn add(p: &Player, key: &str, more: u32, goals: &[(u32, &str)]) {
    let key = format!("feats/{key}/{}", p.uuid);
    let was: u32 = flint_plugin::storage::get_as(&key).unwrap_or(0);
    let now = was.saturating_add(more);
    if let Err(e) = flint_plugin::storage::set(&key, now) {
        return flint_plugin::warn!("{key} is not kept: {e}");
    }
    for (_, id) in goals.iter().filter(|(n, _)| was < *n && now >= *n) {
        give(p, id);
    }
}

/// What is wrong with a list, for the plugins' tests.
pub fn problems(feats: &[Feat]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut titles = HashSet::new();
    for (i, f) in feats.iter().enumerate() {
        let mut wrong = |what: &str| out.push(format!("{}: {what}", f.id));
        if f.id.is_empty() || !f.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '/') {
            wrong("not an id");
        }
        if (i == 0) != f.parent.is_empty() || (i > 0 && !seen.contains(f.parent.as_str())) {
            wrong("its parent has to come before it, and only the first has none");
        }
        if !seen.insert(f.id.as_str()) || !titles.insert(f.title.as_str()) {
            wrong("there is another of that name");
        }
        if !(1..=32).contains(&f.title.chars().count()) || !(1..=90).contains(&f.about.chars().count()) {
            wrong("its words are too long, or missing");
        }
        if !f.icon.contains(':') {
            wrong("its icon needs the part before the colon");
        }
        let names: HashSet<&str> = f.steps.iter().map(|s| s.0.as_str()).collect();
        if names.is_empty() || names.len() != f.steps.len() {
            wrong("two steps have one name, or there are none");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feat_is_written_as_data_packs_have_it() {
        let f = Feat::new("master", "root", "skills:tonic", "Master", "Be \"it\"").challenge().steps(["a", "b"]);
        let j = f.json("skills", "minecraft:block/stone");
        assert_eq!(j["parent"], "skills:root");
        assert_eq!(j["display"]["icon"]["components"]["minecraft:item_model"], "skills:tonic");
        assert!(j["display"]["announce_to_chat"] == true && j["display"].get("background").is_none());
        assert_eq!(j["criteria"]["b"]["trigger"], "minecraft:impossible");
        let tab = Feat::tab("minecraft:stone", "Skills", "x").json("skills", "minecraft:block/stone");
        assert!(tab.get("parent").is_none() && tab["display"]["show_toast"] == false && tab["display"]["background"] == "minecraft:block/stone");
    }

    #[test]
    fn slips_in_a_list_are_found() {
        let tab = Feat::tab("minecraft:stone", "Tab", "x");
        let one = Feat::new("one", "root", "minecraft:stone", "One", "x");
        assert!(problems(&[tab.clone(), one.clone()]).is_empty());
        assert_eq!(problems(&[one.clone(), tab]).len(), 2);
        assert_eq!(problems(&[Feat::tab("minecraft:stone", "Tab", "x"), one.clone(), one]).len(), 1);
    }
}
