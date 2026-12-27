//! The plugins of the server as the menu needs them.

use flint_plugin::{PluginStanding, PluginState, server};
use std::cell::RefCell;
use std::rc::Rc;

/// How long what is known of the plugins is good for while the same ones run, in ticks. (One may
/// add a command while it runs.)
const GOOD_FOR: u64 = 200;

struct Known {
    read: u64,
    running: Vec<String>,
    all: Rc<Vec<PluginStanding>>,
}

/// How the plugins stood when that was last asked: with all their commands it is much to hand
/// over, and which ones run is far less.
#[derive(Default)]
pub struct Folder(RefCell<Option<Known>>);

impl Folder {
    pub fn standings(&self) -> Rc<Vec<PluginStanding>> {
        let running = server::plugins().into_iter().map(|p| p.id).collect();
        self.kept(server::current_tick(), running, server::plugin_standings)
    }

    fn kept(&self, now: u64, running: Vec<String>, ask: impl FnOnce() -> Vec<PluginStanding>) -> Rc<Vec<PluginStanding>> {
        let mut known = self.0.borrow_mut();
        if let Some(k) = known.as_ref().filter(|k| k.running == running && now.saturating_sub(k.read) < GOOD_FOR) {
            return k.all.clone();
        }
        let all = Rc::new(ask());
        *known = Some(Known { read: now, running, all: all.clone() });
        all
    }
}

pub fn runs(p: &PluginStanding) -> bool {
    matches!(p.state, PluginState::Running)
}

/// Whether a plugin is what another asks for: by its id, or by what it offers.
fn stands_for(p: &PluginStanding, name: &str) -> bool {
    p.info.id == name || p.info.offers.iter().any(|o| o == name)
}

/// The ids of the running plugins that stop when `id` is switched off, since they need it (or
/// one that goes with it) and nothing else that runs will do.
pub fn goes_with(all: &[PluginStanding], id: &str) -> Vec<String> {
    let mut gone = vec![id.to_string()];
    loop {
        let left = |p: &&PluginStanding| runs(p) && !gone.contains(&p.info.id);
        let more: Vec<String> = all
            .iter()
            .filter(left)
            .filter(|p| p.info.needs.iter().any(|n| !n.optional && !all.iter().filter(left).any(|o| stands_for(o, &n.id))))
            .map(|p| p.info.id.clone())
            .collect();
        if more.is_empty() {
            gone.remove(0);
            return gone;
        }
        gone.extend(more);
    }
}

/// The plugin a player means: its id, the name it goes by, or the start of either.
pub fn find<'a>(all: &[&'a PluginStanding], name_of: impl Fn(&'a PluginStanding) -> String, asked: &str) -> Option<&'a PluginStanding> {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let asked = plain(asked);
    if asked.is_empty() {
        return None;
    }
    let names = |p: &'a PluginStanding| [plain(&p.info.id), plain(&name_of(p))];
    let mut each = all.iter().copied();
    each.clone().find(|p| names(p).contains(&asked)).or_else(|| each.find(|p| names(p).iter().any(|n| n.starts_with(&asked))))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use flint_plugin::{Asked, PluginInfo, PluginNeed};

    pub fn plugin(id: &str, state: PluginState, needs: &[&str], offers: &[&str]) -> PluginStanding {
        let need = |n: &&str| PluginNeed { id: n.trim_end_matches('?').into(), versions: "*".into(), optional: n.ends_with('?') };
        PluginStanding {
            info: PluginInfo {
                id: id.into(),
                name: id.into(),
                version: "1.0.0".into(),
                description: format!("What {id} does"),
                authors: vec!["Someone".into()],
                needs: needs.iter().map(need).collect(),
                clashes: vec![],
                offers: offers.iter().map(|o| o.to_string()).collect(),
                asked: Asked::Normally,
                updates: String::new(),
                settings: vec![],
            },
            file: format!("{id}.wasm"),
            state,
            commands: vec![],
        }
    }

    #[test]
    fn the_plugins_are_asked_for_again_when_others_run_or_after_a_while() {
        let (folder, asked) = (Folder::default(), std::cell::Cell::new(0));
        let stand = |now, running: &[&str]| {
            folder.kept(now, running.iter().map(|r| r.to_string()).collect(), || {
                asked.set(asked.get() + 1);
                running.iter().map(|r| plugin(r, PluginState::Running, &[], &[])).collect()
            });
            asked.get()
        };
        assert_eq!([stand(5, &["bank", "maps"]), stand(204, &["bank", "maps"])], [1, 1]);
        assert_eq!([stand(204, &["bank"]), stand(403, &["bank"]), stand(404, &["bank"])], [2, 2, 3]);
    }

    #[test]
    fn what_needs_a_plugin_goes_with_it() {
        use PluginState::*;
        let mut all = vec![
            plugin("bank", Running, &[], &["economy"]),
            plugin("shop", Running, &["economy"], &[]),
            plugin("mall", Running, &["shop"], &[]),
            plugin("maps", Running, &["bank?"], &[]),
            plugin("old", Off, &["bank"], &[]),
        ];
        assert_eq!(goes_with(&all, "bank"), ["shop", "mall"]);
        assert_eq!(goes_with(&all, "maps"), [""; 0]);
        // Another one that offers the same will do.
        all.push(plugin("coins", Running, &[], &["economy"]));
        assert_eq!(goes_with(&all, "bank"), [""; 0]);
    }

    #[test]
    fn plugins_are_found_by_what_people_type() {
        let all = [plugin("uniquemobs", PluginState::Running, &[], &[]), plugin("create", PluginState::Running, &[], &[])];
        let name = |p: &PluginStanding| if p.info.id == "uniquemobs" { "Unique Mobs".to_string() } else { "Create".to_string() };
        let id = |asked: &str| find(&all.each_ref(), name, asked).map(|p| p.info.id.as_str());
        assert_eq!(id("Unique Mobs"), Some("uniquemobs"));
        assert_eq!(id("cre"), Some("create"));
        assert_eq!((id("x"), id("")), (None, None));
    }
}
