//! The screens: the list, a test's own page, one question at a time, and all the answers.

use crate::tests::{All, Test};
use panels::{Body, Card, Panel, Press, Tone};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum At {
    List,
    Test(String),
    Ask(String, usize),
    Answers(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Go(At),
    Start(String),
    Stop(String),
    StopAll,
    Answer(String, usize, String),
    Item,
}

/// What a player has answered, by the question's name.
pub type Answers = BTreeMap<String, String>;

pub struct Shown {
    pub panel: Panel,
    pub acts: Vec<(Press, Act)>,
}

fn icon(name: &str) -> String {
    format!("flint_panels:{name}")
}

impl Shown {
    fn new(title: &str, body: Body) -> Shown {
        Shown { panel: Panel::new(&format!("§6{title}"), body), acts: Vec::new() }
    }
    /// The next button below.
    fn button(&mut self, card: Card, act: Act) {
        self.acts.push((Press::Foot(self.panel.foot.len()), act));
        self.panel.foot.push(Some(card));
    }
}

/// The first question that has no answer yet.
pub fn open_question(test: &Test, given: &Answers) -> Option<usize> {
    test.ask.iter().position(|a| !given.contains_key(&a.name))
}

/// `runs` are the ids of the tests that run, `done` those of the tests this player has answered.
pub fn list(all: &All, runs: &[String], done: &[String]) -> Shown {
    let mut rows = Vec::new();
    let mut acts = Vec::new();
    // What runs is on top, then what has no answer yet, each by its name: a new test is not lost among the old ones.
    let mut tests: Vec<_> = all.tests.iter().collect();
    tests.sort_by_key(|(id, t)| (!runs.contains(id), done.contains(id), t.name.to_lowercase()));
    for (id, t) in tests {
        let runs = runs.contains(id);
        acts.push((Press::Card(rows.len()), Act::Go(At::Test(id.to_string()))));
        let line = match done.contains(id) {
            _ if runs => "§aRunning".into(),
            true => format!("§2Answered §8- {}", t.about),
            false => format!("§7{}", t.about),
        };
        rows.push(Card::new(&icon(if runs { "power" } else { "eye" }), &t.name).value(&line).tone(if runs { Tone::Green } else { Tone::Grey }));
    }
    for (id, wrong) in &all.broken {
        rows.push(Card::new(&icon("warn"), id).value(&format!("§c{wrong}")).tone(Tone::Red));
    }
    let mut s = Shown::new("Tests", Body::Rows(rows));
    s.acts = acts;
    s.panel.note = "§7Select a test for details".into();
    if runs.is_empty() {
        s.button(Card::new(&icon("plus"), "Get Test Item"), Act::Item);
    } else {
        s.button(Card::new(&icon("close"), "Stop All").tone(Tone::Red), Act::StopAll);
    }
    s
}

pub fn test(id: &str, t: &Test, runs: bool, given: &Answers) -> Shown {
    let mut words = t.look.trim().to_string();
    if words.is_empty() {
        words = t.about.clone();
    }
    if !t.ask.is_empty() {
        let done = t.ask.iter().filter(|a| given.contains_key(&a.name)).count();
        words += &match done {
            0 if runs => "\n\n§aRunning.§r Close this screen to inspect the test, then use the Tests item to submit your answers.".to_string(),
            0 => "\n\n§7Start the test, inspect it, then use the Tests item again to submit your answers.".to_string(),
            n if n == t.ask.len() => "\n\n§aAll questions answered.§r Your responses have been saved.".to_string(),
            n => format!("\n\n§e{n} of {} answered.", t.ask.len()),
        };
    }
    let mut s = Shown::new(&t.name, Body::Text(words));
    s.button(Card::new(&icon("power"), if runs { "Restart" } else { "Start" }).tone(Tone::Green), Act::Start(id.into()));
    if !t.ask.is_empty() {
        let (name, at) = match open_question(t, given) {
            Some(n) => ("Answer", At::Ask(id.into(), n)),
            None => ("My Answers", At::Answers(id.into())),
        };
        s.button(Card::new(&icon("scroll"), name).tone(Tone::Gold), Act::Go(at));
    }
    if runs {
        s.button(Card::new(&icon("close"), "Stop").tone(Tone::Red), Act::Stop(id.into()));
    }
    s.button(Card::new(&icon("list"), "All Tests"), Act::Go(At::List));
    s
}

pub fn ask(id: &str, t: &Test, n: usize, given: &Answers) -> Option<Shown> {
    let q = t.ask.get(n)?;
    let was = given.get(&q.name);
    let answers = t.answers(q);
    let rows = answers.iter().map(|a| Card::new(&icon(if was == Some(a) { "star" } else { "right" }), a).tone(if was == Some(a) { Tone::Gold } else { Tone::Grey })).collect();
    let mut s = Shown::new(&q.name, Body::Rows(rows));
    s.panel.right = format!("§7{} of {}", n + 1, t.ask.len());
    s.panel.note = format!("§7{}", q.about);
    s.acts = answers.into_iter().enumerate().map(|(k, a)| (Press::Card(k), Act::Answer(id.into(), n, a))).collect();
    s.button(Card::new(&icon("info"), "Test Details"), Act::Go(At::Test(id.into())));
    s.button(Card::new(&icon("list"), "My Answers"), Act::Go(At::Answers(id.into())));
    Some(s)
}

/// Every question with its answer, to change one.
pub fn answers(id: &str, t: &Test, given: &Answers) -> Shown {
    let rows = t.ask.iter().map(|q| match given.get(&q.name) {
        Some(a) => Card::new(&icon("star"), &q.name).value(&format!("§e{a}")),
        None => Card::new(&icon("scroll"), &q.name).value("§7Not answered").tone(Tone::Dark),
    });
    let mut s = Shown::new("My Answers", Body::Rows(rows.collect()));
    s.panel.note = "§7Select a question to edit".into();
    s.acts = (0..t.ask.len()).map(|n| (Press::Card(n), Act::Go(At::Ask(id.into(), n)))).collect();
    s.button(Card::new(&icon("info"), "Test Details"), Act::Go(At::Test(id.into())));
    s
}

#[cfg(test)]
mod testing {
    use super::*;
    use std::path::Path;

    fn bundled() -> All {
        crate::tests::all(Path::new("/nowhere"), &BTreeMap::new())
    }

    #[test]
    fn all_that_comes_along_fits() {
        let mut all = bundled();
        assert!(panels::whole(&list(&all, &[], &[]).panel));
        assert!(panels::whole(&list(&all, &["look3".into()], &[]).panel));
        all.broken.push(("x".into(), "no".into()));
        assert_eq!(list(&all, &[], &[]).acts.iter().filter(|a| matches!(a.0, Press::Card(_))).count(), all.tests.len(), "a broken one opens nothing");
        for (id, t) in &all.tests {
            for runs in [false, true] {
                let s = test(id, t, runs, &Answers::new());
                assert!(panels::whole(&s.panel) && s.panel.foot.len() <= panels::FOOT, "{id}");
            }
            let mut given = Answers::new();
            for (n, q) in t.ask.iter().enumerate() {
                assert_eq!(open_question(t, &given), Some(n));
                assert!(panels::whole(&ask(id, t, n, &given).unwrap().panel), "{id}: {}", q.name);
                given.insert(q.name.clone(), t.answers(q)[0].clone());
            }
            assert_eq!(open_question(t, &given), None);
            assert!(panels::whole(&answers(id, t, &given).panel), "{id}");
            assert!(ask(id, t, t.ask.len(), &given).is_none());
        }
    }

    #[test]
    fn what_runs_is_on_top_and_can_be_stopped() {
        let all = bundled();
        let s = list(&all, &["pictures".into()], &[]);
        assert_eq!(s.acts[0], (Press::Card(0), Act::Go(At::Test("pictures".into()))));
        assert!(s.acts.contains(&(Press::Foot(0), Act::StopAll)));
        // What is answered already is below what is not.
        let first = &all.tests.iter().min_by_key(|(_, t)| t.name.to_lowercase()).unwrap().0;
        assert_eq!(list(&all, &[], &[]).acts[0].1, Act::Go(At::Test(first.to_string())));
        assert_eq!(list(&all, &[], &[first.to_string()]).acts[all.tests.len() - 1].1, Act::Go(At::Test(first.to_string())));
        let s = test("look3", &all.tests["look3"], true, &Answers::new());
        assert!(s.acts.iter().any(|a| a.1 == Act::Stop("look3".into())));
    }
}
