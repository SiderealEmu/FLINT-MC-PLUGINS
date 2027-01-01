//! How far a player is. It knows nothing of the server but what `World` tells, so all of it can
//! be tested.

use crate::goal::{Deed, Goal, Items, Task, counting};
use crate::story::{COURIER, Person, Post, Quest, Show, Story};
use crate::works::House;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What the rules ask about a player and the server.
pub trait World {
    fn runs(&self, plugin: &str) -> bool;
    fn holds(&self, items: &Items) -> u32;
    fn has_advancement(&self, id: &str) -> bool;
    /// Which season it is, if anything has them.
    fn season(&self) -> Option<String>;
    /// What kinds of weather they are out in.
    fn weather(&self) -> Vec<String>;
    /// They look at one of the story's places through a spyglass, from afar.
    fn spies(&self, site: &str) -> bool;
    /// A level of the Skills plugin; `any` is the best one, `total` all together.
    fn skill(&self, name: &str) -> u32;
    fn height(&self) -> i32;
    fn dimension(&self) -> String;
    fn biome(&self) -> String;
    /// The sun is just coming up over them.
    fn sunrise(&self) -> bool;
    fn tagged(&self, id: &str, tag: &str) -> bool;
    /// How much of a part of a house stands, in hundredths.
    fn built(&self, house: &str, part: u32) -> u32;
    /// Whether they have a plot of their own.
    fn plot(&self) -> bool;
    /// Whether they are in their own house, and it has this.
    fn home(&self, what: &str) -> bool;
}

/// Something that happened.
#[derive(Clone, Debug)]
pub enum Event<'a> {
    Craft(&'a str, u32),
    Eat(&'a str),
    Place(&'a str),
    Break(&'a str),
    Kill(&'a str, Option<&'a str>),
    Deed(Deed),
    Did(&'a str, u32),
    Run(&'a str),
    /// Came near one of the story's places, or a place in the world that was looked for.
    Came(&'a str),
    Found(&'a str),
    Touched(&'a str),
    Stood(&'a str),
    Talked(&'a str),
    Chose(&'a str, &'a str),
    Won,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Active {
    pub stage: usize,
    pub have: Vec<u32>,
}

/// All that is kept of a player.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    pub done: BTreeSet<String>,
    pub active: BTreeMap<String, Active>,
    pub choices: BTreeMap<String, String>,
    pub echoes: BTreeSet<String>,
    /// Biomes seen since the quest that counts them began.
    pub biomes: BTreeSet<String>,
    pub tracked: Option<String>,
    /// Contracts and the day of the game each was last done on.
    pub contracts: BTreeMap<String, u64>,
    /// The story stays out of the way: nothing begins by itself, nothing is on the screen.
    pub away: bool,
    pub no_board: bool,
    pub no_trail: bool,
    pub welcomed: bool,
    /// They died and came back far from the Hearth: until they are there again the smoke leads.
    pub lost: bool,
}

/// What came of something.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// A task of a quest got further: what it says, how many of how many.
    Further(String, String, u32, u32),
    /// The next step of a quest.
    Next(String),
    /// Everything is done; somebody waits to hear of it.
    Ready(String),
    /// It is over, and what it gives is due.
    Done(String),
}

fn cap(have: u32, task: &Task) -> u32 {
    have.min(task.target())
}

impl Save {
    pub fn is_done(&self, id: &str) -> bool {
        self.done.contains(id)
    }

    /// `quest`, `open:quest` (begun or done) or nothing.
    pub fn past(&self, mark: &str) -> bool {
        match mark.strip_prefix("open:") {
            Some(id) => self.done.contains(id) || self.active.contains_key(id),
            None => mark.is_empty() || self.done.contains(mark),
        }
    }

    /// Whether something of the story is there for them (`Show`).
    pub fn sees(&self, s: &Show) -> bool {
        let reached = |mark: &str| match mark.split_once('@') {
            Some((q, n)) => self.done.contains(q) || self.active.get(q).is_some_and(|a| a.stage >= n.parse().unwrap_or(0)),
            None => self.past(mark),
        };
        // (Asked for every show and player each second, and most are not reached.)
        if !reached(&s.from) {
            return false;
        }
        let gone = match s.until.as_str() {
            "never" => false,
            "" => (s.from.contains('@') || s.from.starts_with("open:")) && self.done.contains(s.from.split('@').next().unwrap_or(&s.from).trim_start_matches("open:")),
            u => reached(u),
        };
        !gone
    }

    /// Whether a quest could begin now.
    pub fn may_begin(&self, q: &Quest, runs: &dyn Fn(&str) -> bool) -> bool {
        !self.done.contains(&q.id)
            && !self.active.contains_key(&q.id)
            && q.after.iter().all(|a| self.past(a))
            && q.when.as_ref().is_none_or(|(k, v)| self.choices.get(k) == Some(v))
            && q.needs.iter().all(|n| runs(n))
    }

    /// Whether the story leads there next: a part of it that could begin, and was not left behind.
    pub fn leads(&self, story: &Story, q: &Quest, runs: &dyn Fn(&str) -> bool) -> bool {
        q.main() && !q.auto && self.may_begin(q, runs) && (!q.aside || self.chapter(story) <= q.chapter)
    }

    /// The chapter the player is in, from 1.
    pub fn chapter(&self, story: &Story) -> u32 {
        story.quests.iter().filter(|q| q.main() && (self.done.contains(&q.id) || self.active.contains_key(&q.id))).map(|q| q.chapter).max().unwrap_or(0)
    }

    /// How many side quests are done.
    pub fn favours(&self, story: &Story) -> u32 {
        self.done.iter().filter(|d| story.quest(d).is_some_and(|q| !q.main() && !q.contract)).count() as u32
    }

    /// What somebody has to offer, the main story first.
    pub fn offers<'s>(&self, story: &'s Story, who: &str, day: u64, runs: &dyn Fn(&str) -> bool) -> Vec<&'s Quest> {
        let mut all: Vec<&Quest> = story.quests.iter().filter(|q| q.giver == who && !q.contract && self.may_begin(q, runs)).collect();
        all.sort_by_key(|q| !q.main());
        if who == COURIER && !self.active.keys().any(|k| k.starts_with("contract/")) {
            let open: Vec<&Quest> =
                story.quests.iter().filter(|q| q.contract && self.may_begin(q, runs) && self.contracts.get(&q.id) != Some(&day) && q.steps.iter().all(|s| s.iter().all(|t| t.counts(runs)))).collect();
            // Three a day, others tomorrow.
            let n = open.len();
            all.extend((0..n.min(3)).map(|i| open[(day as usize * 3 + i) % n]));
        }
        all
    }

    pub fn begin(&mut self, story: &Story, id: &str, world: &dyn World) -> Vec<News> {
        let Some(q) = story.quest(id) else { return Vec::new() };
        if self.active.contains_key(id) || self.done.contains(id) {
            return Vec::new();
        }
        if q.steps.iter().flatten().any(|t| matches!(t.goal, Goal::Biomes(_))) {
            self.biomes.clear();
        }
        self.active.insert(id.into(), Active { stage: 0, have: vec![0; q.steps.first().map_or(0, Vec::len)] });
        if q.main() || self.tracked.is_none() {
            self.tracked = Some(id.into());
        }
        let mut news = Vec::new();
        self.settle(story, q, world, &mut news);
        news
    }

    /// The tasks of the step a quest is at, with how many are done. Those of plugins that do
    /// not run are left out.
    pub fn tasks<'s>(&self, story: &'s Story, id: &str, runs: &dyn Fn(&str) -> bool) -> Vec<(&'s Task, u32)> {
        let (Some(q), Some(a)) = (story.quest(id), self.active.get(id)) else { return Vec::new() };
        q.steps.get(a.stage).map_or(Vec::new(), |s| counting(s, runs)).into_iter().map(|(i, t)| (t, cap(a.have.get(i).copied().unwrap_or(0), t))).collect()
    }

    /// Whether all is done and only the end is missing.
    pub fn ready(&self, q: &Quest) -> bool {
        self.active.get(&q.id).is_some_and(|a| a.stage >= q.steps.len())
    }

    /// Something happened: every quest that waits for it gets further.
    pub fn note(&mut self, story: &Story, event: &Event, world: &dyn World) -> Vec<News> {
        let mut news = Vec::new();
        if let Event::Chose(k, v) = event {
            self.choices.insert(k.to_string(), v.to_string());
        }
        // (Asked for every block somebody breaks or places, which few quests wait for.)
        let waits = |(id, a): (&String, &Active)| story.quest(id).and_then(|q| q.steps.get(a.stage)).is_some_and(|s| s.iter().any(|t| hears(&t.goal, event))).then(|| id.clone());
        for id in self.active.iter().filter_map(waits).collect::<Vec<_>>() {
            let (Some(q), Some(a)) = (story.quest(&id), self.active.get_mut(&id)) else { continue };
            let Some(step) = q.steps.get(a.stage) else { continue };
            a.have.resize(step.len(), 0);
            let mut moved = false;
            for (i, t) in counting(step, &|p| world.runs(p)) {
                let was = a.have[i];
                let now = match counted(&t.goal, event, world) {
                    Some(More::By(n)) => was + n,
                    Some(More::To(n)) => was.max(n),
                    None => continue,
                };
                let now = if matches!(t.goal, Goal::Did { .. }) { now } else { cap(now, t) };
                if cap(now, t) != cap(was, t) {
                    a.have[i] = cap(now, t);
                    moved = true;
                    news.push(News::Further(id.clone(), t.text.clone(), a.have[i], t.target()));
                }
            }
            if moved {
                self.settle(story, q, world, &mut news);
            }
        }
        news
    }

    /// Looks at what is so: things held, levels, heights, places.
    pub fn look(&mut self, story: &Story, world: &dyn World) -> Vec<News> {
        let mut news = Vec::new();
        for id in self.active.keys().cloned().collect::<Vec<_>>() {
            let Some(q) = story.quest(&id) else { continue };
            if !q.main() && story.person(&q.ends).is_some_and(|p| self.gone(p)) {
                self.active.remove(&id);
                continue;
            }
            self.settle(story, q, world, &mut news);
        }
        news
    }

    /// Whether somebody left for good, as far as this player's story goes.
    fn gone(&self, p: &Person) -> bool {
        self.post(p).is_none() && p.posts.iter().any(|o| self.past(&o.from)) && p.posts.iter().all(|o| !o.until.is_empty() && self.past(&o.until) || !o.when.is_empty())
    }

    /// Where somebody stands for this player now.
    pub fn post<'p>(&self, p: &'p Person) -> Option<&'p Post> {
        let chosen = |w: &str| w.is_empty() || w.split_once('=').is_some_and(|(k, v)| self.choices.get(k).is_some_and(|c| c == v));
        p.posts.iter().rev().find(|o| self.past(&o.from) && (o.until.is_empty() || !self.past(&o.until)) && chosen(&o.when))
    }

    /// Fills in what is so already, and goes on to the next step as long as one is done.
    fn settle(&mut self, story: &Story, q: &Quest, world: &dyn World, news: &mut Vec<News>) {
        let runs = |p: &str| world.runs(p);
        loop {
            let (echoes, favours) = (self.echoes.len() as u32, self.favours(story));
            let Some(a) = self.active.get_mut(&q.id) else { return };
            let Some(step) = q.steps.get(a.stage) else { return };
            a.have.resize(step.len(), 0);
            for (i, t) in counting(step, &runs) {
                let was = a.have[i];
                let is = |yes: bool| if yes { 1 } else { was };
                let now = match &t.goal {
                    Goal::Have(items, _) | Goal::Give(items, _, _) => cap(world.holds(items), t),
                    Goal::Advancement(id) => is(was > 0 || world.has_advancement(id)),
                    Goal::Beat(id) => is(was > 0 || id.split_once(':').is_some_and(|(by, b)| ["beaten", "beat"].iter().any(|w| world.has_advancement(&format!("{by}:{w}/{b}"))))),
                    Goal::Find(id) => is(was > 0 || id.split_once(':').is_some_and(|(by, p)| world.has_advancement(&format!("{by}:found/{p}")))),
                    Goal::Advancements(ids, _) => cap(ids.iter().filter(|id| world.has_advancement(id)).count() as u32, t).max(was),
                    Goal::Season(names) => is(was > 0 || world.season().is_some_and(|s| names.contains(&s))),
                    Goal::Weather(kinds) => is(was > 0 || world.weather().iter().any(|w| kinds.contains(w))),
                    Goal::Spy(site) => is(was > 0 || world.spies(site)),
                    Goal::Skill(name, _) => cap(world.skill(name), t).max(was),
                    Goal::Above(y) => is(world.dimension() == "minecraft:overworld" && world.height() >= *y),
                    Goal::Below(y) => is(world.dimension() == "minecraft:overworld" && world.height() <= *y),
                    Goal::Dimension(d) => is(world.dimension() == *d),
                    Goal::Biome(words) => is(words.iter().any(|w| world.biome().contains(w.as_str()))),
                    Goal::Biomes(_) => {
                        self.biomes.insert(world.biome());
                        cap(self.biomes.len() as u32, t)
                    }
                    Goal::Sunrise(y) => is(world.height() >= *y && world.sunrise()),
                    Goal::Echoes(_) => cap(echoes, t),
                    Goal::Favours(_) => cap(favours, t),
                    Goal::Plot => is(was > 0 || world.plot()),
                    Goal::Home(what) => is(was > 0 || world.home(what)),
                    Goal::Build(house, part) => cap(world.built(house, *part), t).max(was),
                    _ => was,
                };
                if now != was {
                    a.have[i] = now;
                    // (Of a house that grows only the end is news.)
                    if now > was && (now >= t.target() || !matches!(t.goal, Goal::Build(..))) {
                        news.push(News::Further(q.id.clone(), t.text.clone(), now, t.target()));
                    }
                }
            }
            // What is brought to somebody is only done once they have it (`deliver`).
            let open = counting(step, &runs).into_iter().any(|(i, t)| a.have[i] < t.target() || matches!(t.goal, Goal::Give(..)));
            if open {
                return;
            }
            self.step(q, news);
        }
    }

    fn step(&mut self, q: &Quest, news: &mut Vec<News>) {
        let Some(a) = self.active.get_mut(&q.id) else { return };
        a.stage += 1;
        a.have = vec![0; q.steps.get(a.stage).map_or(0, Vec::len)];
        if a.stage < q.steps.len() {
            news.push(News::Next(q.id.clone()));
        } else if q.ends.is_empty() {
            self.finish(q, 0);
            news.push(News::Done(q.id.clone()));
        } else {
            news.push(News::Ready(q.id.clone()));
        }
    }

    /// What a player can hand to somebody now: the quest and the items. Only when all of it is there.
    pub fn deliveries<'s>(&self, story: &'s Story, who: &str, runs: &dyn Fn(&str) -> bool) -> Vec<(&'s Quest, Vec<(&'s Items, u32)>)> {
        let mut out = Vec::new();
        for id in self.active.keys() {
            let Some(q) = story.quest(id) else { continue };
            let tasks = self.tasks(story, id, runs);
            let gives: Vec<(&Items, u32)> = tasks.iter().filter_map(|(t, _)| if let Goal::Give(i, n, w) = &t.goal { (w == who).then_some((i, *n)) } else { None }).collect();
            if !gives.is_empty() && tasks.iter().all(|(t, have)| *have >= t.target()) {
                out.push((q, gives));
            }
        }
        out
    }

    /// The items were handed over (or an owner says that this step is done).
    pub fn deliver(&mut self, story: &Story, id: &str, world: &dyn World) -> Vec<News> {
        let mut news = Vec::new();
        if let Some(q) = story.quest(id) {
            self.step(q, &mut news);
            self.settle(story, q, world, &mut news);
        }
        news
    }

    /// For how many parts of a house a player has brought what it takes.
    pub fn paid(&self, story: &Story, h: &House) -> usize {
        if self.done.contains(h.quest) {
            return h.parts();
        }
        let (Some(q), Some(a)) = (story.quest(h.quest), self.active.get(h.quest)) else { return 0 };
        let part = |t: &Task| if let Goal::Build(name, n) = &t.goal { (name == h.name).then_some(*n as usize) } else { None };
        q.steps.iter().take(a.stage + 1).flatten().filter_map(part).max().unwrap_or(0)
    }

    /// The quests in which somebody has something to say now.
    pub fn talks<'s>(&self, story: &'s Story, who: &str, runs: &dyn Fn(&str) -> bool) -> Vec<&'s Quest> {
        self.active
            .keys()
            .filter(|id| self.tasks(story, id, runs).iter().any(|(t, have)| *have == 0 && matches!(&t.goal, Goal::Talk(w) if w == who)))
            .filter_map(|id| story.quest(id))
            .collect()
    }

    /// Ends a quest.
    pub fn finish(&mut self, q: &Quest, day: u64) {
        self.active.remove(&q.id);
        if q.contract {
            self.contracts.insert(q.id.clone(), day);
        } else {
            self.done.insert(q.id.clone());
        }
        if self.tracked.as_deref() == Some(&q.id) {
            self.tracked = None;
        }
    }

    /// Picks what to follow if nothing is: the main story first.
    pub fn follow(&mut self, story: &Story) {
        if self.tracked.as_ref().is_some_and(|t| self.active.contains_key(t)) {
            return;
        }
        let mut ids: Vec<&String> = self.active.keys().collect();
        ids.sort_by_key(|id| story.quest(id).map_or(3, |q| if !q.main() { 2 } else { q.aside as u8 }));
        self.tracked = ids.first().map(|s| s.to_string());
    }
}

enum More {
    By(u32),
    To(u32),
}

/// Whether an event could count for such a goal, by its kind alone: those `counted` looks at.
fn hears(goal: &Goal, event: &Event) -> bool {
    matches!(
        (goal, event),
        (Goal::Craft(..), Event::Craft(..))
            | (Goal::Eat(..), Event::Eat(..))
            | (Goal::Place(..), Event::Place(..))
            | (Goal::Break(..), Event::Break(..))
            | (Goal::Kill(..), Event::Kill(..))
            | (Goal::Beat(..), Event::Kill(..) | Event::Did(..))
            | (Goal::Find(..), Event::Found(..) | Event::Did(..))
            | (Goal::Go(..), Event::Came(..))
            | (Goal::Touch(..), Event::Touched(..))
            | (Goal::Deed(..), Event::Deed(..))
            | (Goal::Did { .. }, Event::Did(..))
            | (Goal::Run(..), Event::Run(..))
            | (Goal::Stand(..), Event::Stood(..))
            | (Goal::Talk(..), Event::Talked(..))
            | (Goal::Choose(..), Event::Chose(..))
            | (Goal::Finale, Event::Won)
    )
}

/// Whether an event counts for a goal, and how much.
fn counted(goal: &Goal, event: &Event, world: &dyn World) -> Option<More> {
    let tag = |id: &str, tag: &str| world.tagged(id, tag);
    let by = |yes: bool, n: u32| yes.then_some(More::By(n));
    match (goal, event) {
        (Goal::Craft(i, _), Event::Craft(id, n)) => by(i.holds(id, &tag), *n),
        (Goal::Eat(i, _), Event::Eat(id)) | (Goal::Place(i, _), Event::Place(id)) | (Goal::Break(i, _), Event::Break(id)) => by(i.holds(id, &tag), 1),
        (Goal::Kill(f, _), Event::Kill(kind, name)) => by(f.is(kind, *name), 1),
        (Goal::Beat(b), Event::Kill(kind, name)) => by(b == kind || boss_name(b).is_some_and(|n| name.is_some_and(|k| k.contains(n))), 1),
        (Goal::Beat(b), Event::Did(what, _)) => by(b.split_once(':').is_some_and(|(p, x)| *what == format!("{p}:beat/{x}")), 1),
        (Goal::Find(p), Event::Found(q)) => by(p == q, 1),
        (Goal::Find(p), Event::Did(what, _)) => by(p.split_once(':').is_some_and(|(a, x)| *what == format!("{a}:found/{x}")), 1),
        (Goal::Go(s, _), Event::Came(at)) => by(s == at, 1),
        (Goal::Touch(s), Event::Touched(at)) => by(s == at, 1),
        (Goal::Deed(d, _), Event::Deed(e)) => by(d == e, 1),
        (Goal::Did { what, most, .. }, Event::Did(w, n)) => (what == w).then_some(if *most { More::To(*n) } else { More::By(*n) }),
        (Goal::Run(c), Event::Run(r)) => by(c.iter().any(|c| c == r), 1),
        (Goal::Stand(s), Event::Stood(t)) => by(s == t, 1),
        (Goal::Talk(w), Event::Talked(v)) => by(w == v, 1),
        (Goal::Choose(k, _), Event::Chose(c, _)) => by(k == c, 1),
        (Goal::Finale, Event::Won) => by(true, 1),
        _ => None,
    }
}

/// Bosses that are the game's own mobs go by their names.
fn boss_name(id: &str) -> Option<&'static str> {
    Some(match id {
        "emberdeep:cinder_king" => "The Cinder King",
        "emberdeep:pale_abbot" => "The Pale Abbot",
        "emberdeep:slagbeast" => "The Slagbeast",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Pretend {
        items: RefCell<BTreeMap<String, u32>>,
        plugins: Vec<&'static str>,
        built: std::cell::Cell<u32>,
        season: RefCell<String>,
        weather: RefCell<Vec<String>>,
    }

    impl World for Pretend {
        fn runs(&self, plugin: &str) -> bool {
            plugin.starts_with("hearth:") || self.plugins.contains(&plugin)
        }
        fn holds(&self, items: &Items) -> u32 {
            self.items.borrow().iter().filter(|(id, _)| items.holds(id, &|_, _| false)).map(|i| i.1).sum()
        }
        fn has_advancement(&self, _: &str) -> bool {
            false
        }
        fn season(&self) -> Option<String> {
            Some(self.season.borrow().clone())
        }
        fn weather(&self) -> Vec<String> {
            self.weather.borrow().clone()
        }
        fn spies(&self, _: &str) -> bool {
            false
        }
        fn skill(&self, _: &str) -> u32 {
            0
        }
        fn height(&self) -> i32 {
            64
        }
        fn dimension(&self) -> String {
            "minecraft:overworld".into()
        }
        fn biome(&self) -> String {
            "minecraft:plains".into()
        }
        fn sunrise(&self) -> bool {
            false
        }
        fn tagged(&self, _: &str, _: &str) -> bool {
            false
        }
        fn built(&self, _: &str, _: u32) -> u32 {
            self.built.get()
        }
        fn plot(&self) -> bool {
            false
        }
        fn home(&self, _: &str) -> bool {
            false
        }
    }

    const TOLD: &str = r#"
        [[chapter]]
        title = "One"
        about = ""
        [[person]]
        id = "ann"
        name = "Ann"
        line = ""
        about = ""
        posts = []
        [[quest]]
        id = "a"
        title = "A"
        chapter = 1
        giver = "ann"
        steps = [["give minecraft:bread 2 ann | Bread", "?create adv create:root | Machines"], ["kill dead 2 | Fight", "place minecraft:torch | Light"]]
        [[quest]]
        id = "b"
        title = "B"
        after = ["a"]
        auto = true
        steps = [["choose k x=X; y=Y | Pick"]]
    "#;

    #[test]
    fn the_story_does_not_go_back_for_what_is_beside_it() {
        let mut story = Story::default();
        story
            .add(
                r#"
                [[chapter]]
                title = "One"
                about = ""
                [[chapter]]
                title = "Two"
                about = ""
                [[person]]
                id = "ann"
                name = "Ann"
                line = ""
                about = ""
                posts = []
                [[quest]]
                id = "a"
                title = "A"
                chapter = 1
                giver = "ann"
                [[quest]]
                id = "beside"
                title = "Beside"
                chapter = 1
                aside = true
                giver = "ann"
                after = ["a"]
                needs = ["farm"]
                [[quest]]
                id = "b"
                title = "B"
                chapter = 2
                giver = "ann"
                after = ["a"]
            "#,
            )
            .unwrap();
        assert!(story.problems().is_empty(), "{:?}", story.problems());
        let leads = |s: &Save, farm: bool| story.quests.iter().filter(|q| s.leads(&story, q, &|p| farm && p == "farm")).map(|q| q.id.clone()).collect::<Vec<_>>();
        let mut s = Save { done: ["a".to_string()].into(), ..Save::default() };
        assert_eq!((leads(&s, true), leads(&s, false)), (vec!["beside".into(), "b".into()], vec!["b".to_string()]));
        // Somebody who was past it before it came into the story.
        s.done.insert("b".into());
        assert!(leads(&s, true).is_empty());
        assert_eq!(s.offers(&story, "ann", 0, &|_| true).len(), 1, "Ann still has it");
        let mut waits = Story::default();
        waits.add("[[chapter]]\ntitle = \"One\"\nabout = \"\"\n[[quest]]\nid = \"x\"\ntitle = \"X\"\nchapter = 1\naside = true\nauto = true\n[[quest]]\nid = \"y\"\ntitle = \"Y\"\nchapter = 1\nauto = true\nafter = [\"x\"]").unwrap();
        assert_eq!(waits.problems().len(), 1);
    }

    #[test]
    fn weather_and_seasons_count_once_they_were_there() {
        let mut story = Story::default();
        story.add("[[quest]]\nid = \"s\"\ntitle = \"S\"\nauto = true\nsteps = [[\"season winter | Winter\", \"weather hail,blizzard | A storm\"]]").unwrap();
        let world = Pretend { plugins: vec!["seasons", "tempest"], ..Pretend::default() };
        let mut s = Save::default();
        *world.weather.borrow_mut() = vec!["rain".into(), "hail".into()];
        s.begin(&story, "s", &world);
        assert_eq!(s.active["s"].have, [0, 1]);
        // It is over by the time winter comes.
        world.weather.borrow_mut().clear();
        *world.season.borrow_mut() = "winter".into();
        s.look(&story, &world);
        assert!(s.is_done("s"));
        // Without either nobody waits for them.
        let mut s = Save::default();
        s.begin(&story, "s", &Pretend::default());
        assert!(s.is_done("s"));
    }

    /// The main story as it was before other plugins' parts were added: whoever is in the middle of
    /// a step finds what they did where it was.
    #[test]
    fn a_step_may_have_grown() {
        let story = Story::load().unwrap();
        let world = Pretend { plugins: vec!["wilderkin"], ..Pretend::default() };
        let mut s = Save::default();
        s.active.insert("twelve_lands".into(), Active { stage: 0, have: vec![7, 1, 2] });
        s.look(&story, &world);
        assert_eq!(s.active["twelve_lands"].have[1..], [1, 2, 0]);
    }

    #[test]
    fn a_quest_goes_from_step_to_step() {
        let mut story = Story::default();
        story.add(TOLD).unwrap();
        assert!(story.problems().is_empty(), "{:?}", story.problems());
        let world = Pretend::default();
        let mut s = Save::default();
        let none = |_: &str| false;
        assert_eq!(s.offers(&story, "ann", 0, &none).len(), 1);
        s.begin(&story, "a", &world);
        assert_eq!(s.tasks(&story, "a", &none).len(), 1, "the machine is not asked for without its plugin");
        assert!(s.deliveries(&story, "ann", &none).is_empty());
        world.items.borrow_mut().insert("minecraft:bread".into(), 5);
        s.look(&story, &world);
        assert_eq!(s.active["a"].stage, 0, "she does not have it yet");
        assert_eq!(s.deliveries(&story, "ann", &none)[0].1[0].1, 2);
        assert_eq!(s.deliver(&story, "a", &world), [News::Next("a".into())]);
        s.note(&story, &Event::Kill("minecraft:zombie", None), &world);
        s.note(&story, &Event::Place("minecraft:torch"), &world);
        let news = s.note(&story, &Event::Kill("minecraft:husk", None), &world);
        assert_eq!(news.last(), Some(&News::Ready("a".into())));
        let q = story.quest("a").unwrap();
        assert!(s.ready(q) && !s.may_begin(story.quest("b").unwrap(), &none));
        s.finish(q, 0);
        s.begin(&story, "b", &world);
        assert_eq!(s.note(&story, &Event::Chose("k", "y"), &world).last(), Some(&News::Done("b".into())));
        assert_eq!(s.choices["k"], "y");
        assert!(s.is_done("b") && s.active.is_empty());
    }

    #[test]
    fn a_house_waits_for_its_material() {
        let story = Story::load().unwrap();
        let world = Pretend::default();
        let wants = |_: &str| true;
        for h in &crate::works::HOUSES {
            let q = story.quest(h.quest).unwrap();
            let mut s = Save::default();
            assert_eq!(s.paid(&story, h), 0);
            s.begin(&story, h.quest, &world);
            assert_eq!(s.paid(&story, h), 0, "{} begins with nothing", h.name);
            world.built.set(100);
            for part in 1..=h.parts() {
                s.deliver(&story, h.quest, &world);
                assert_eq!(s.paid(&story, h), part, "{}", h.name);
                // Each part but the last asks for what the next one takes.
                let asks = q.steps[part - 1].iter().any(|t| matches!(t.goal, Goal::Give(..)) && t.needs == Some((format!("hearth:{}:{part}", h.name), true)));
                assert!(asks, "{} part {part}", h.name);
            }
            s.look(&story, &world);
            assert!(s.ready(q), "{}", h.name);
            s.finish(q, 0);
            assert_eq!(s.paid(&story, h), h.parts());
            world.built.set(0);
            // Whoever comes when others have brought it all has nothing left to bring.
            let mut late = Save::default();
            late.begin(&story, h.quest, &world);
            assert!(late.tasks(&story, h.quest, &wants).iter().any(|t| matches!(t.0.goal, Goal::Give(..))));
            assert!(late.tasks(&story, h.quest, &|n: &str| !n.starts_with("hearth:")).iter().all(|t| !matches!(t.0.goal, Goal::Give(..))));
        }
    }

    #[test]
    fn whatever_counts_is_heard() {
        let world = Pretend::default();
        let story = Story::load().unwrap();
        let goals: Vec<&Goal> = story.quests.iter().flat_map(|q| q.steps.iter().flatten()).map(|t| &t.goal).collect();
        // What each goal names, told as every kind of thing that can happen.
        let mut heard = 0;
        for goal in &goals {
            let words = format!("{goal:?}");
            let words: Vec<String> = words.split('"').skip(1).step_by(2).flat_map(|w| [w.to_string(), w.replacen(':', ":beat/", 1), w.replacen(':', ":found/", 1)]).collect();
            for w in words.iter().map(String::as_str).chain(["minecraft:zombie"]) {
                let mut events = vec![Event::Craft(w, 1), Event::Eat(w), Event::Place(w), Event::Break(w), Event::Kill(w, None), Event::Did(w, 1), Event::Run(w), Event::Came(w)];
                events.extend([Event::Found(w), Event::Touched(w), Event::Stood(w), Event::Talked(w), Event::Chose(w, w), Event::Won]);
                events.extend(goals.iter().filter_map(|g| if let Goal::Deed(d, _) = g { Some(Event::Deed(*d)) } else { None }));
                for e in events.iter().filter(|e| counted(goal, e, &world).is_some()) {
                    assert!(hears(goal, e), "{goal:?}");
                    heard += 1;
                }
            }
        }
        assert!(heard > goals.len() / 2, "{heard} of {}", goals.len());
    }

    #[test]
    fn with_the_plugin_there_its_task_counts() {
        let mut story = Story::default();
        story.add(TOLD).unwrap();
        let world = Pretend { plugins: vec!["create"], ..Pretend::default() };
        world.items.borrow_mut().insert("minecraft:bread".into(), 5);
        let mut s = Save::default();
        s.begin(&story, "a", &world);
        assert_eq!(s.tasks(&story, "a", &|p| p == "create").len(), 2);
        assert!(s.deliveries(&story, "ann", &|p| p == "create").is_empty(), "the machine is still missing");
        s.note(&story, &Event::Craft("x", 1), &world);
        assert_eq!(s.active["a"].stage, 0);
    }
}
