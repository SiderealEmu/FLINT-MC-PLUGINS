//! Tutorials: a plugin has lessons, a lesson has steps, and a step is a looping animation with a
//! few words. The words are in data/tutorials, the animations in assets/tutorials.

use crate::screens::{Act, At, Draft, Menu, Shown, icon, picture};
use flint_plugin::prelude::*;
use panels::looks::CHALK;
use panels::{Body, Card, Press, Tone};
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
    "armsmaster", "compendium", "create", "emberdeep", "essentials", "fathoms", "haversack", "landmarks", "lastlight", "maps", "saga", "skills", "skywright", "tidewright", "uniquemobs", "waystones",
];

/// All lessons, by the plugin's id.
pub struct Tutorials(Vec<(&'static str, Vec<Lesson>)>);

impl Tutorials {
    pub fn new() -> Tutorials {
        Tutorials(BUNDLED.iter().filter_map(|(id, text)| Some((*id, toml::from_str::<File>(text).ok()?.lesson))).collect())
    }

    pub fn of(&self, plugin: &str) -> &[Lesson] {
        self.0.iter().find(|t| t.0 == plugin).map_or(&[], |t| &t.1)
    }

    /// The lesson about an item (`create:belt_connector`).
    pub fn about(&self, item: &str) -> Option<At> {
        let (plugin, name) = item.split_once(':')?;
        let n = self.of(plugin).iter().position(|l| l.items.iter().any(|i| i == name))?;
        Some(At::Lesson(plugin.into(), n, 0))
    }
}

impl Menu<'_> {
    /// The plugins with tutorials this player sees.
    pub fn taught(&self) -> Vec<&PluginStanding> {
        self.seen().into_iter().filter(|p| self.teaches(p)).collect()
    }

    pub fn teaches(&self, p: &PluginStanding) -> bool {
        !self.tutorials.of(&p.info.id).is_empty()
    }

    pub fn all_tutorials(&self) -> Shown {
        let mut d = Draft::rows("Tutorials", "§7Short animated guides for server features");
        d.panel.look = Some(&CHALK);
        for p in self.taught() {
            let lessons = self.tutorials.of(&p.info.id);
            let names: Vec<&str> = lessons.iter().map(|l| l.name.as_str()).collect();
            let card = Card::new(&picture(&p.info.id), &self.name(p)).value(&format!("§7{}", names.join(", ")));
            d.row(card, Act::Go(At::Lesson(p.info.id.clone(), 0, 0)));
        }
        d.button(Card::new(&icon("home"), "Main menu"), Act::Go(At::Menu));
        d.done()
    }

    /// A step of a lesson on the blackboard. The lessons of all plugins are written beside it.
    pub fn lesson(&self, p: &PluginStanding, n: usize, at: usize) -> Option<Shown> {
        let id = &p.info.id;
        let own = self.tutorials.of(id);
        let lesson = own.get(n)?;
        let step = lesson.step.get(at)?;
        let (mut lessons, mut acts, mut this) = (Vec::new(), Vec::new(), 0);
        for q in self.taught() {
            for (m, l) in self.tutorials.of(&q.info.id).iter().enumerate() {
                if q.info.id == *id && m == n {
                    this = lessons.len();
                }
                acts.push((Press::Card(lessons.len()), Act::Go(At::Lesson(q.info.id.clone(), m, 0))));
                lessons.push(Card::new(&picture(&q.info.id), &l.name).about(&format!("§7{}", l.about)));
            }
        }
        // (Whoever manages the plugins can look at one that does not run.)
        if let Some(l) = lessons.get_mut(this) {
            l.tone = Tone::Gold;
        }
        let next = acts.get(this + 1).map(|a| a.1.clone()).zip(lessons.get(this + 1).map(|l| l.name.clone()));
        let mut d = Draft::new(&self.name(p), Body::Scene { name: step.scene.clone(), words: step.text.clone(), lessons, step: (at, lesson.step.len()) });
        d.panel.look = Some(&CHALK);
        d.acts = acts;
        d.button(Card::new(&icon("list"), "All tutorials"), Act::Go(At::AllTutorials));
        d.button(Card::new(&icon("book"), "Plugin page").about("§7View plugin details"), Act::Go(At::Plugin(id.clone())));
        match at.checked_sub(1) {
            Some(before) => d.button(Card::new(&icon("left"), "Back"), Act::Go(At::Lesson(id.clone(), n, before))),
            None => d.panel.foot.push(None),
        }
        if at + 1 < lesson.step.len() {
            d.button(Card::new(&icon("right"), "Next").tone(Tone::Gold), Act::Go(At::Lesson(id.clone(), n, at + 1)));
        } else if let Some((act, name)) = next {
            d.button(Card::new(&icon("right"), "Next lesson").about(&format!("§7{name}")), act);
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
                assert!((1..=24).contains(&l.name.chars().count()) && (1..=60).contains(&l.about.chars().count()), "{id}: {}", l.name);
                for s in &l.step {
                    assert!(SCENES.iter().any(|k| k.name == s.scene), "{id}: there is no {}", s.scene);
                    let mut p = panels::Panel::new(&l.name, Body::Scene { name: s.scene.clone(), words: s.text.clone(), lessons: Vec::new(), step: (9, 10) });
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
