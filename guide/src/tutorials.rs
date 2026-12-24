//! Tutorials: a plugin has lessons, a lesson has steps, and a step is a looping animation with a
//! few words. The words are in data/tutorials, the animations in assets/tutorials.

use crate::screens::{Act, At, Draft, Menu, Shown, icon, picture};
use flint_plugin::prelude::*;
use panels::{Body, Card, Tone};
use serde::Deserialize;

include!(concat!(env!("OUT_DIR"), "/scenes.rs"));

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub scene: String,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub name: String,
    /// One short line, for the list.
    pub about: String,
    /// What `/tutorial` opens it for when a player holds it: ids without the plugin's name.
    #[serde(default)]
    pub items: Vec<String>,
    pub step: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    lesson: Vec<Lesson>,
}

macro_rules! bundled {
    ($($id:literal),* $(,)?) => {
        const BUNDLED: &[(&str, &str)] = &[$(($id, include_str!(concat!("../data/tutorials/", $id, ".toml")))),*];
    };
}
bundled![
    "create",
    "armsmaster",
    "compendium",
    "emberdeep",
    "essentials",
    "fathoms",
    "landmarks",
    "lastlight",
    "maps",
    "saga",
    "skills",
    "skywright",
    "tidewright",
    "uniquemobs",
    "waystones",
];

/// All lessons, by the plugin's id.
pub struct Tutorials(Vec<(&'static str, Vec<Lesson>)>);

impl Tutorials {
    pub fn new() -> Tutorials {
        Tutorials(
            BUNDLED
                .iter()
                .filter_map(|(id, text)| Some((*id, toml::from_str::<File>(text).ok()?.lesson)))
                .collect(),
        )
    }

    pub fn of(&self, plugin: &str) -> &[Lesson] {
        self.0.iter().find(|t| t.0 == plugin).map_or(&[], |t| &t.1)
    }

    /// The lesson about an item (`create:belt_connector`).
    pub fn about(&self, item: &str) -> Option<At> {
        let (plugin, name) = item.split_once(':')?;
        let n = self
            .of(plugin)
            .iter()
            .position(|l| l.items.iter().any(|i| i == name))?;
        Some(At::Lesson(plugin.into(), n, 0))
    }
}

impl Menu<'_> {
    /// The plugins with tutorials this player sees.
    pub fn taught(&self) -> Vec<&PluginStanding> {
        self.seen()
            .into_iter()
            .filter(|p| !self.tutorials.of(&p.info.id).is_empty())
            .collect()
    }

    pub fn all_tutorials(&self) -> Shown {
        let mut d = Draft::rows(
            "TUTORIALS",
            "§7Short moving pictures that show how it works",
        );
        for p in self.taught() {
            let lessons = self.tutorials.of(&p.info.id);
            let names: Vec<&str> = lessons.iter().map(|l| l.name.as_str()).collect();
            let card = Card::new(&picture(&p.info.id), &self.name(p))
                .value(&format!("§7{}", names.join(", ")));
            d.row(card, Act::Go(At::Tutorials(p.info.id.clone(), 0)));
        }
        d.button(Card::new(&icon("home"), "Main menu"), Act::Go(At::Menu));
        d.done()
    }

    /// A plugin's lessons, turned to one of them.
    pub fn tutorials(&self, p: &PluginStanding, n: usize) -> Shown {
        let id = &p.info.id;
        let mut d = Draft::rows(&self.name(p).to_uppercase(), "§7Pick what you want to see");
        d.row = n;
        for (n, l) in self.tutorials.of(id).iter().enumerate() {
            d.row(
                Card::new(&icon("eye"), &l.name).value(&format!("§7{}", l.about)),
                Act::Go(At::Lesson(id.clone(), n, 0)),
            );
        }
        d.button(
            Card::new(&icon("list"), "All tutorials"),
            Act::Go(At::AllTutorials),
        );
        d.button(
            Card::new(&icon("book"), "The plugin").about("§7What it adds"),
            Act::Go(At::Plugin(id.clone())),
        );
        d.done()
    }

    pub fn lesson(&self, p: &PluginStanding, n: usize, at: usize) -> Option<Shown> {
        let id = &p.info.id;
        let lessons = self.tutorials.of(id);
        let lesson = lessons.get(n)?;
        let step = lesson.step.get(at)?;
        let mut d = Draft::new(
            &lesson.name.to_uppercase(),
            Body::Scene {
                name: step.scene.clone(),
                words: step.text.clone(),
            },
        );
        d.panel.right = format!("§7{}/{}", at + 1, lesson.step.len());
        let go = |n, at| Act::Go(At::Lesson(id.clone(), n, at));
        d.button(
            Card::new(&icon("list"), "All lessons"),
            Act::Go(At::Tutorials(id.clone(), n)),
        );
        match at.checked_sub(1) {
            Some(before) => d.button(Card::new(&icon("left"), "Back"), go(n, before)),
            None => d.panel.foot.push(None),
        }
        if at + 1 < lesson.step.len() {
            d.button(
                Card::new(&icon("right"), "Next").tone(Tone::Gold),
                go(n, at + 1),
            );
        } else if let Some(next) = lessons.get(n + 1) {
            d.button(
                Card::new(&icon("right"), "Next lesson").about(&format!("§7{}", next.name)),
                go(n + 1, 0),
            );
        }
        Some(d.done())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_lesson_reads_and_fits() {
        let (mut used, mut long) = (BTreeSet::new(), Vec::new());
        for (id, text) in BUNDLED {
            let file: File = toml::from_str(text).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(crate::pages::BUNDLED.iter().any(|p| p.0 == *id), "{id}");
            for l in &file.lesson {
                assert!(
                    (1..=24).contains(&l.name.chars().count())
                        && (1..=60).contains(&l.about.chars().count()),
                    "{id}: {}",
                    l.name
                );
                for s in &l.step {
                    assert!(
                        SCENES.iter().any(|k| k.name == s.scene),
                        "{id}: there is no {}",
                        s.scene
                    );
                    let mut p = panels::Panel::new(
                        &l.name.to_uppercase(),
                        Body::Scene {
                            name: s.scene.clone(),
                            words: s.text.clone(),
                        },
                    );
                    p.right = "§710/10".into();
                    p.foot = vec![Some(Card::new("a:b", "Next")); 3];
                    if !panels::whole(&p) {
                        long.push(s.text.clone());
                    }
                    used.insert(s.scene.clone());
                }
            }
        }
        assert!(long.is_empty(), "too long: {long:#?}");
        for s in SCENES {
            assert!(used.contains(s.name), "nothing shows {}", s.name);
        }
    }
}
