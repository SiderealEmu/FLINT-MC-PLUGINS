//! The plugins of the server as the menu needs them.

use flint_plugin::{PluginStanding, PluginState};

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
        let more: Vec<String> =
            all.iter()
                .filter(left)
                .filter(|p| {
                    p.info.needs.iter().any(|n| {
                        !n.optional && !all.iter().filter(left).any(|o| stands_for(o, &n.id))
                    })
                })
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
pub fn find<'a>(
    all: &'a [PluginStanding],
    name_of: impl Fn(&'a PluginStanding) -> String,
    asked: &str,
) -> Option<&'a PluginStanding> {
    let plain = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let asked = plain(asked);
    if asked.is_empty() {
        return None;
    }
    let names = |p: &'a PluginStanding| [plain(&p.info.id), plain(&name_of(p))];
    all.iter().find(|p| names(p).contains(&asked)).or_else(|| {
        all.iter()
            .find(|p| names(p).iter().any(|n| n.starts_with(&asked)))
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use flint_plugin::{Asked, PluginInfo, PluginNeed};

    pub fn plugin(id: &str, state: PluginState, needs: &[&str], offers: &[&str]) -> PluginStanding {
        let need = |n: &&str| PluginNeed {
            id: n.trim_end_matches('?').into(),
            versions: "*".into(),
            optional: n.ends_with('?'),
        };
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
            },
            file: format!("{id}.wasm"),
            state,
            commands: vec![],
        }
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
        let all = [
            plugin("uniquemobs", PluginState::Running, &[], &[]),
            plugin("create", PluginState::Running, &[], &[]),
        ];
        let name = |p: &PluginStanding| {
            if p.info.id == "uniquemobs" {
                "Unique Mobs".to_string()
            } else {
                "Create".to_string()
            }
        };
        let id = |asked: &str| find(&all, name, asked).map(|p| p.info.id.as_str());
        assert_eq!(id("Unique Mobs"), Some("uniquemobs"));
        assert_eq!(id("cre"), Some("create"));
        assert_eq!((id("x"), id("")), (None, None));
    }
}
