//! What a test is, and where they come from: the ones that come with the plugin, files in its
//! folder, and messages of other plugins.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// How many answers one question can have: what a list on Java shows without turning its page.
pub const ANSWERS: usize = 5;

/// A few words to answer about one thing.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// In place of the test's own.
    #[serde(default)]
    pub answers: Vec<String>,
}

/// What is done over and over while the test runs.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Every {
    pub ticks: u32,
    pub run: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Test {
    /// For a message: which of that plugin's tests it is. A file has its name.
    pub id: String,
    pub name: String,
    /// One short line for the list.
    pub about: String,
    /// What to do and what to look for.
    pub look: String,
    /// Commands. The console runs them where the test was started. One with a `/` before it is
    /// run by the player, as if they had typed it.
    pub start: Vec<String>,
    pub stop: Vec<String>,
    pub every: Vec<Every>,
    pub ask: Vec<Ask>,
    pub answers: Vec<String>,
}

impl Test {
    pub fn answers(&self, ask: &Ask) -> Vec<String> {
        let own = if ask.answers.is_empty() { &self.answers } else { &ask.answers };
        if own.is_empty() { ["Yes, all right", "No, something is wrong"].map(String::from).to_vec() } else { own.clone() }
    }

    /// Whether it goes on until someone stops it.
    pub fn stays(&self) -> bool {
        !self.stop.is_empty() || !self.every.is_empty()
    }
}

pub fn read(text: &str) -> Result<Test, String> {
    let t: Test = toml::from_str(text).map_err(|e| e.message().to_string())?;
    if t.name.trim().is_empty() {
        return Err("it has no name".into());
    }
    if t.every.iter().any(|e| e.ticks == 0) {
        return Err("`ticks` has to be 1 or more".into());
    }
    if t.every.iter().flat_map(|e| &e.run).chain(&t.stop).any(|c| c.starts_with('/')) {
        return Err("only `start` can have commands with a / (the player may be gone later)".into());
    }
    if let Some(a) = t.ask.iter().find(|a| t.answers(a).len() > ANSWERS) {
        return Err(format!("{} has more than {ANSWERS} answers", a.name));
    }
    Ok(t)
}

/// A name for a test that can stand in a command.
pub fn plain_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
}

const BUNDLED: [(&str, &str); 3] = [
    ("look3", include_str!("../data/tests/look3.toml")),
    ("pictures", include_str!("../data/tests/pictures.toml")),
    ("chest", include_str!("../data/tests/chest.toml")),
];

/// All tests by their ids, and what is wrong with files that cannot be read.
#[derive(Default)]
pub struct All {
    pub tests: BTreeMap<String, Test>,
    pub broken: Vec<(String, String)>,
}

/// Reads the folder anew each time, so that a new file is there without a reload.
pub fn all(folder: &Path, told: &BTreeMap<String, Test>) -> All {
    let mut all = All::default();
    let mut add = |id: &str, text: Result<String, String>| match text.and_then(|t| read(&t)) {
        Ok(t) => {
            all.tests.insert(id.to_string(), t);
        }
        Err(e) => all.broken.push((id.to_string(), e)),
    };
    for (id, text) in BUNDLED {
        add(id, Ok(text.to_string()));
    }
    let mut files: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    files.sort();
    for file in files.iter().filter(|f| f.extension().is_some_and(|e| e == "toml")) {
        let id = file.file_stem().and_then(|s| s.to_str()).unwrap_or("?");
        if plain_id(id) {
            add(id, std::fs::read_to_string(file).map_err(|e| e.to_string()));
        } else {
            add(id, Err("its name may only have small letters, digits, _ and -".into()));
        }
    }
    all.tests.extend(told.iter().map(|(id, t)| (id.clone(), t.clone())));
    all
}

#[cfg(test)]
mod testing {
    use super::*;

    #[test]
    fn what_comes_along_reads() {
        let a = all(Path::new("/nowhere"), &BTreeMap::new());
        assert!(a.broken.is_empty(), "{:?}", a.broken);
        assert_eq!(a.tests.len(), BUNDLED.len());
        assert_eq!(a.tests["look3"].ask.len(), 8);
        assert!(a.tests["look3"].stays() && !a.tests["chest"].stays());
    }

    /// The tests that other plugins of this repository bring are not refused.
    #[test]
    fn what_other_plugins_bring_reads() {
        let mut n = 0;
        for plugin in std::fs::read_dir("..").unwrap().flatten() {
            for folder in ["data", "assets", "testbench"] {
                for f in std::fs::read_dir(plugin.path().join(folder)).into_iter().flatten().flatten() {
                    let text = std::fs::read_to_string(f.path()).unwrap_or_default();
                    if f.path().extension().is_some_and(|e| e == "toml") && text.contains("[[ask]]") {
                        assert_eq!(read(&text).err(), None, "{}", f.path().display());
                        n += 1;
                    }
                }
            }
        }
        assert!(n >= 12, "only {n} found");
    }

    #[test]
    fn the_folder_counts_first_and_slips_are_told() {
        let dir = std::env::temp_dir().join(format!("testbench-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("look3.toml"), "name = \"Mine\"").unwrap();
        std::fs::write(dir.join("bad.toml"), "nmae = \"Mine\"").unwrap();
        std::fs::write(dir.join("Bad Name.toml"), "name = \"Mine\"").unwrap();
        std::fs::write(dir.join("notes.txt"), "no test").unwrap();
        let told = BTreeMap::from([("heft:drop".to_string(), read("name = \"Drop\"").unwrap())]);
        let a = all(&dir, &told);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(a.tests["look3"].name, "Mine");
        assert_eq!(a.tests["heft:drop"].name, "Drop");
        assert_eq!(a.broken.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["Bad Name", "bad"]);
    }

    #[test]
    fn what_cannot_work_is_refused() {
        for bad in ["about = \"x\"", "name = \"x\"\nstop = [\"/home\"]", "name = \"x\"\n[[every]]\nticks = 0\nrun = []", "name = \"x\"\nanswers = [\"1\",\"2\",\"3\",\"4\",\"5\",\"6\"]\n[[ask]]\nname = \"y\""] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
