//! What the menu tells about a plugin. The owner's own page counts first, then what the plugin
//! says itself (topic `guide:page`), then the page that comes with this plugin. A plugin with
//! none of them still has its description and its commands.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Text the player asks for before it is shown.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spoiler {
    pub title: String,
    pub text: String,
}

/// A button in the main menu: one of the plugin's commands that shows something.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// Without the slash.
    pub command: String,
    /// A picture of the panels', such as `flint_panels:home`. None: the plugin's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    pub name: String,
    /// One short line, for the list.
    pub summary: String,
    pub about: String,
    /// What it adds, one line each.
    pub adds: Vec<String>,
    /// How to begin with it.
    pub start: String,
    /// What the owner should know before switching it off.
    pub owner: String,
    pub open: Vec<Open>,
    pub spoilers: Vec<Spoiler>,
}

pub fn read(text: &str) -> Result<Page, String> {
    toml::from_str(text).map_err(|e| e.message().to_string())
}

macro_rules! bundled {
    ($($id:literal),* $(,)?) => {
        /// The pages of the official plugins.
        pub const BUNDLED: &[(&str, &str)] = &[$(($id, include_str!(concat!("../data/pages/", $id, ".toml")))),*];
    };
}
bundled!["armsmaster", "biometitles", "broadside", "bulwark", "byways", "caldera", "compendium", "create", "creel", "daybreak", "earshot", "emberdeep", "embody", "emotes", "essentials", "farsight", "fathoms", "gravestones", "groundswell", "guide", "handiwork", "haversack", "heft", "homegrown", "homestead", "horizons", "joinery", "landmarks", "lastlight", "maps", "mobwright", "nightfall", "pangaea", "pastimes", "powderkeg", "regalia", "relish", "saga", "seamless", "seasons", "skills", "skywright", "tempest", "testbench", "threshold", "tidewright", "tidy", "torchlight", "townsfolk", "undergrowth", "uniquemobs", "waystones", "whatsit", "wilderkin", "wildlands"];

macro_rules! measured {
    ($($id:literal),* $(,)?) => {
        /// How heavy the official plugins are, as their own files say it too.
        const IMPACTS: &[(&str, &str)] = &[$(($id, include_str!(concat!("../../", $id, "/impact.txt")))),*];
    };
}
// (Not the Test Bench, which is only for trying things out.)
measured!["armsmaster", "biometitles", "broadside", "bulwark", "byways", "caldera", "compendium", "create", "creel", "cumulus", "daybreak", "earshot", "emberdeep", "embody", "emotes", "essentials", "farsight", "fathoms", "gravestones", "groundswell", "guide", "handiwork", "haversack", "heft", "homegrown", "homestead", "horizons", "joinery", "landmarks", "lastlight", "maps", "mobwright", "nightfall", "pangaea", "pastimes", "powderkeg", "regalia", "relish", "saga", "seamless", "seasons", "skills", "skywright", "tempest", "threshold", "tidewright", "tidy", "torchlight", "townsfolk", "undergrowth", "uniquemobs", "waystones", "whatsit", "wilderkin", "wildlands"];

/// How heavy a plugin is, from 1 to 10.
pub fn impact(id: &str) -> Option<u8> {
    IMPACTS.iter().find(|i| i.0 == id).map(|i| impact::level(i.1.as_bytes()))
}

/// All pages, by the plugin's id.
#[derive(Default)]
pub struct Pages {
    bundled: BTreeMap<String, Page>,
    told: BTreeMap<String, Page>,
    owners: BTreeMap<String, Page>,
}

impl Pages {
    pub fn new() -> Pages {
        let bundled = BUNDLED.iter().filter_map(|(id, text)| Some((id.to_string(), read(text).ok()?))).collect();
        Pages { bundled, ..Pages::default() }
    }

    pub fn tell(&mut self, id: &str, page: Page) {
        self.told.insert(id.to_string(), page);
    }

    pub fn set_owners(&mut self, id: &str, page: Page) {
        self.owners.insert(id.to_string(), page);
    }

    /// The main menu's buttons of the pages that come with this plugin.
    pub fn all_open(&self) -> Vec<Open> {
        let mut open: Vec<Open> = self.bundled.values().flat_map(|p| p.open.clone()).collect();
        open.sort_by_key(|o| o.name.to_lowercase());
        open
    }

    pub fn get(&self, id: &str) -> Option<&Page> {
        [&self.owners, &self.told, &self.bundled].into_iter().find_map(|p| p.get(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_page_reads_and_fits() {
        for (id, text) in BUNDLED {
            let p = read(text).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(!p.name.is_empty() && !p.about.is_empty() && !p.start.is_empty(), "{id}");
            // It stands on one line of a button.
            assert!((1..=60).contains(&p.summary.chars().count()), "{id}: {}", p.summary);
            for o in &p.open {
                assert!((1..=12).contains(&o.name.chars().count()) && o.about.chars().count() <= 40 && !o.command.starts_with('/'), "{id}: {}", o.name);
            }
            for s in &p.spoilers {
                assert!(!s.title.is_empty() && s.title.chars().count() <= 60, "{id}: {}", s.title);
                assert!((1..3500).contains(&s.text.chars().count()), "{id}: {}", s.title);
            }
        }
    }

    #[test]
    fn every_plugin_has_its_impact() {
        for (id, _) in BUNDLED.iter().filter(|b| b.0 != "testbench") {
            assert!(impact(id).is_some_and(|n| (1..=10).contains(&n)), "{id}: {:?}", impact(id));
        }
        assert_eq!(impact("nobody"), None);
    }

    #[test]
    fn the_owners_page_counts_first() {
        let mut p = Pages::new();
        let named = |name: &str| Page { name: name.into(), ..Page::default() };
        assert_eq!(p.get("maps").unwrap().name, "Maps");
        p.tell("maps", named("told"));
        assert_eq!(p.get("maps").unwrap().name, "told");
        p.set_owners("maps", named("owner's"));
        assert_eq!(p.get("maps").unwrap().name, "owner's");
        assert!(p.get("nobody").is_none());
        assert!(read("nmae = \"x\"").is_err(), "a slip is told, not swallowed");
    }
}
