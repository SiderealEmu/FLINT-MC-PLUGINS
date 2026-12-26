//! The story as it is written: `story/*.toml`, and whatever quests other plugins and the server's
//! owner add. Nothing here talks to the server.

use crate::goal::{Goal, Task};
use crate::works::{HOUSES, House, house};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    chapter: Vec<Chapter>,
    person: Vec<Person>,
    quest: Vec<Written>,
    site: Vec<Site>,
    stand: Vec<Stand>,
    show: Vec<Show>,
    echo: BTreeMap<String, Echo>,
    contract: Vec<Contract>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    pub title: String,
    /// What the journal says of it.
    pub about: String,
}

/// Somebody to talk to.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// The line under the name.
    pub line: String,
    /// What the journal says of them.
    pub about: String,
    pub posts: Vec<Post>,
    /// What they say when there is nothing to do, each with the quest after which they may.
    #[serde(default)]
    pub chat: Vec<Chat>,
    /// What they sell: `minecraft:bread 4 for minecraft:emerald 1`, and after a bar the quest it
    /// takes.
    #[serde(default)]
    pub sells: Vec<String>,
    /// How they fight monsters that come near the Hearth. Nothing: they do not.
    pub defends: Option<Defends>,
}

/// How somebody fights.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defends {
    /// What they take in their hand for it.
    pub with: String,
    /// What a blow or an arrow takes, in half hearts.
    pub damage: f32,
    /// They shoot, as long as it is not right in front of them.
    #[serde(default)]
    pub shoots: bool,
    /// What they call out.
    #[serde(default)]
    pub says: Vec<String>,
}

/// Where somebody stands, and between which quests.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Post {
    /// A spot of the village's (`hearth:forge`), one of the story's places (`site:camp`), or a
    /// place in the world (`landmarks:windmill`).
    pub at: String,
    /// Where instead, when the world has no such place.
    #[serde(default, rename = "or")]
    pub or_at: String,
    /// A choice that must have been made: `corvin=spare`.
    #[serde(default)]
    pub when: String,
    /// Seen once this quest is open (`open:id`) or done.
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub until: String,
    /// How far from the spot: to the right, up, to the front.
    #[serde(default)]
    pub shift: [f64; 3],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chat {
    #[serde(default)]
    pub after: String,
    #[serde(default)]
    pub until: String,
    /// Only with this plugin.
    #[serde(default)]
    pub needs: String,
    pub say: String,
}

/// A place the story builds for itself.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub id: String,
    pub name: String,
    /// The template below `saga:`.
    pub build: String,
    /// How far from the village, and which way (degrees; 0 is north, 90 east).
    pub far: f64,
    pub way: f64,
}

/// What an old place still says.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Echo {
    /// What is said, each speaker's words in quotes, or what is heard.
    pub line: String,
    /// Who stands there, one or two of them: `m`, `w`, `c` (a child). They take turns.
    pub who: String,
    pub sound: String,
}

impl Echo {
    /// The lines that somebody says.
    pub fn spoken(&self) -> Vec<String> {
        self.line.split('"').skip(1).step_by(2).map(str::to_string).collect()
    }
}

/// Something the story speaks of that is in the world, for those whose story has come to it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Show {
    pub id: String,
    /// From when on it is there: `quest@2` (two steps of it are done), `open:quest` or `quest`.
    pub from: String,
    /// The quest after which it is gone. Empty: the one it comes with, if that is still open
    /// then; `never`: it stays.
    pub until: String,
    /// Only with this plugin.
    pub needs: String,
    /// A spot of the village (`hearth:fire`), one of the story's places (`site:bell2`, or
    /// `site:study/touch`), a place in the world, where it stands near whoever comes, or
    /// `here`: wherever they are just then.
    pub at: String,
    /// Where instead, when the world has no such place.
    #[serde(rename = "or")]
    pub or_at: String,
    /// How far from a spot of the village's or the story's: to the right, up, to the front.
    pub shift: [f64; 3],
    /// By how many degrees it is turned there. (Words then hang just there, on no wall sought.)
    pub turn: f32,
    /// Blocks and items: `minecraft:lantern 1 0 0`, `item:minecraft:paper` (lies flat),
    /// `minecraft:bell*3` is three times as large; `model:saga:hand` is one of our own models;
    /// `hung:minecraft:leather_chestplate#aa3322 0 1 0` (upright, dyed). In a block's state `{front}`,
    /// `{back}` and `{along}` are the sides seen from it.
    pub things: Vec<String>,
    /// What can be read when it is used.
    pub title: String,
    pub pages: Vec<String>,
    /// Lines written on the nearest wall.
    pub wall: Vec<String>,
    pub size: f64,
    pub colour: String,
    /// `minecraft:block.bell.use 0.5 1.2 4`: how loud, how high, every how many seconds.
    pub sound: Vec<String>,
    /// A particle over it.
    pub glow: String,
    /// Words that rise out of it, one after the other.
    pub names: Vec<String>,
    /// A circle of lights in the sky: how wide, how high, how far to the front.
    pub ring: Option<[f64; 3]>,
    /// Only from dusk to dawn.
    pub night: bool,
    /// Who of the village dances meanwhile.
    pub dance: Vec<String>,
    /// Who of the village stands round it in a ring meanwhile, hand in hand.
    pub round: Vec<String>,
}

/// A fight that comes in waves.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    pub id: String,
    pub name: String,
    /// `hearth`, `site:...`, a place in the world, or `here`.
    pub at: String,
    /// Each wave: `saga:hushed*4 minecraft:zombie*3`. `starred:butcher:2` is a mini-boss of
    /// Unique Mobs.
    pub waves: Vec<String>,
    /// What everyone near reads as it begins, wave by wave.
    #[serde(default)]
    pub calls: Vec<String>,
}

/// Work from the notice board, as often as one likes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub id: String,
    pub title: String,
    pub about: String,
    pub task: String,
    pub reward: Vec<String>,
    #[serde(default)]
    pub after: String,
}

/// Who hands out the contracts.
pub const COURIER: &str = "tobin";

impl Contract {
    fn quest(self) -> Result<Quest, String> {
        let mut q = Quest::of(Written {
            id: format!("contract/{}", self.id),
            title: self.title,
            giver: COURIER.into(),
            after: if self.after.is_empty() { Vec::new() } else { vec![self.after] },
            minutes: 10,
            offer: vec![self.about.clone()],
            about: self.about,
            yes: "I will take it".into(),
            steps: vec![vec![self.task]],
            reward: self.reward,
            ..Written::default()
        })?;
        q.contract = true;
        Ok(q)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Written {
    id: String,
    title: String,
    chapter: u32,
    giver: String,
    ends: String,
    after: Vec<String>,
    aside: bool,
    when: String,
    needs: Vec<String>,
    auto: bool,
    minutes: u32,
    about: String,
    offer: Vec<String>,
    yes: String,
    stood: Vec<String>,
    during: String,
    done: Vec<String>,
    say: BTreeMap<String, Vec<String>>,
    steps: Vec<Vec<String>>,
    reward: Vec<String>,
    gift: Vec<String>,
    scene: String,
    end_scene: String,
}

#[derive(Clone, Debug)]
pub struct Quest {
    pub id: String,
    pub title: String,
    /// 0: a side quest.
    pub chapter: u32,
    /// Who offers it (empty: it begins by itself), and who hears that it is done.
    pub giver: String,
    pub ends: String,
    pub after: Vec<String>,
    /// A part of its chapter that nothing waits for. Once a later chapter has begun the story does
    /// not lead there any more, but whoever has it to give still does.
    pub aside: bool,
    /// A choice that must have been made: `mercy=spare`.
    pub when: Option<(String, String)>,
    pub needs: Vec<String>,
    /// It begins by itself as soon as it can.
    pub auto: bool,
    pub minutes: u32,
    pub about: String,
    pub offer: Vec<String>,
    pub yes: String,
    /// What they say instead when the house it is about stands already. Then it is over.
    pub stood: Vec<String>,
    pub during: String,
    pub done: Vec<String>,
    /// What people say in the middle of it. `voice1` is nobody: it is heard as the step after the
    /// first begins, `voice2` after the second, and so on.
    pub say: BTreeMap<String, Vec<String>>,
    pub steps: Vec<Vec<Task>>,
    pub reward: Vec<Reward>,
    /// What they get as it begins.
    pub gift: Vec<Reward>,
    pub scene: String,
    pub end_scene: String,
    /// Work from Tobin's list: it can be done again another day.
    pub contract: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reward {
    Item(String, u32),
    /// In whole coins of the Essentials plugin.
    Money(i64),
    Experience(i32),
    /// Experience in a skill of the Skills plugin.
    Skill(String, u32),
    /// A potion by its effect (`strong_healing`), one to throw or not.
    Potion(String, bool, u32),
}

impl Reward {
    pub fn read(line: &str) -> Result<Reward, String> {
        let w: Vec<&str> = line.split_whitespace().collect();
        let bad = || format!("the reward \"{line}\" cannot be read");
        let n = |i: usize| w.get(i).map_or(Ok(1), |n| n.parse::<u32>().map_err(|_| bad()));
        Ok(match w[..] {
            ["money", _] => Reward::Money(n(1)? as i64),
            ["xp", _] => Reward::Experience(n(1)? as i32),
            [kind @ ("potion" | "splash"), what, _] => Reward::Potion(what.into(), kind == "splash", n(2)?),
            ["skill", skill, _] => Reward::Skill(skill.into(), n(2)?),
            [id] | [id, _] if id.contains(':') => Reward::Item(id.into(), n(1)?),
            _ => return Err(bad()),
        })
    }
}

impl Quest {
    fn of(w: Written) -> Result<Quest, String> {
        let at = |e: String| format!("quest {}: {e}", w.id);
        if w.id.is_empty() || w.title.is_empty() {
            return Err(at("it needs an id and a title".into()));
        }
        let mut steps = Vec::new();
        for s in &w.steps {
            steps.push(s.iter().map(|l| Task::read(l)).collect::<Result<Vec<_>, _>>().map_err(at)?);
        }
        let when = match w.when.split_once('=') {
            Some((k, v)) => Some((k.to_string(), v.to_string())),
            None if w.when.is_empty() => None,
            None => return Err(at("`when` is `choice=answer`".into())),
        };
        let reward = w.reward.iter().map(|l| Reward::read(l)).collect::<Result<_, _>>().map_err(at)?;
        let gift = w.gift.iter().map(|l| Reward::read(l)).collect::<Result<_, _>>().map_err(at)?;
        Ok(Quest {
            ends: if w.ends.is_empty() { w.giver.clone() } else { w.ends },
            id: w.id,
            title: w.title,
            chapter: w.chapter,
            giver: w.giver,
            after: w.after,
            aside: w.aside,
            when,
            needs: w.needs,
            auto: w.auto,
            minutes: w.minutes,
            about: w.about,
            offer: w.offer,
            yes: if w.yes.is_empty() { "I will do it".into() } else { w.yes },
            stood: w.stood,
            during: w.during,
            done: w.done,
            say: w.say,
            steps,
            reward,
            gift,
            scene: w.scene,
            end_scene: w.end_scene,
            contract: false,
        })
    }

    pub fn main(&self) -> bool {
        self.chapter > 0
    }

    /// The house of the Hearth it builds.
    pub fn builds(&self) -> Option<&'static House> {
        HOUSES.iter().find(|h| h.quest == self.id)
    }
}

/// All there is to play.
#[derive(Default)]
pub struct Story {
    pub chapters: Vec<Chapter>,
    pub people: Vec<Person>,
    pub quests: Vec<Quest>,
    pub sites: Vec<Site>,
    pub stands: Vec<Stand>,
    pub shows: Vec<Show>,
    pub echoes: BTreeMap<String, Echo>,
    index: HashMap<String, usize>,
}

/// The files the plugin carries.
pub const FILES: &[(&str, &str)] = &[
    ("people", include_str!("../story/people.toml")),
    ("places", include_str!("../story/places.toml")),
    ("chapter01", include_str!("../story/chapter01.toml")),
    ("chapter02", include_str!("../story/chapter02.toml")),
    ("chapter03", include_str!("../story/chapter03.toml")),
    ("chapter04", include_str!("../story/chapter04.toml")),
    ("chapter05", include_str!("../story/chapter05.toml")),
    ("chapter06", include_str!("../story/chapter06.toml")),
    ("chapter07", include_str!("../story/chapter07.toml")),
    ("chapter08", include_str!("../story/chapter08.toml")),
    ("chapter09", include_str!("../story/chapter09.toml")),
    ("chapter10", include_str!("../story/chapter10.toml")),
    ("chapter11", include_str!("../story/chapter11.toml")),
    ("side_village", include_str!("../story/side_village.toml")),
    ("side_makers", include_str!("../story/side_makers.toml")),
    ("side_roads", include_str!("../story/side_roads.toml")),
    ("side_wanderers", include_str!("../story/side_wanderers.toml")),
    ("echoes", include_str!("../story/echoes.toml")),
    ("contracts", include_str!("../story/contracts.toml")),
];

impl Story {
    /// The story as it comes with the plugin.
    pub fn load() -> Result<Story, String> {
        let mut s = Story::default();
        for (name, text) in FILES {
            s.add(text).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(s)
    }

    /// Takes in a file. Either all of it counts or none.
    pub fn add(&mut self, text: &str) -> Result<usize, String> {
        let f: File = toml::from_str(text).map_err(|e| e.to_string())?;
        let quests = f.quest.into_iter().map(Quest::of).chain(f.contract.into_iter().map(Contract::quest)).collect::<Result<Vec<_>, _>>()?;
        // The same file once more: its plugin was started again.
        if !quests.is_empty() && quests.iter().all(|q| self.index.contains_key(&q.id)) {
            return Ok(0);
        }
        let mut new = HashSet::new();
        for q in &quests {
            if self.index.contains_key(&q.id) || !new.insert(q.id.clone()) {
                return Err(format!("there are two quests {}", q.id));
            }
        }
        let n = quests.len();
        for q in quests {
            self.index.insert(q.id.clone(), self.quests.len());
            self.quests.push(q);
        }
        self.chapters.extend(f.chapter);
        self.people.extend(f.person);
        self.sites.extend(f.site);
        self.stands.extend(f.stand);
        self.shows.extend(f.show);
        self.echoes.extend(f.echo);
        Ok(n)
    }

    pub fn quest(&self, id: &str) -> Option<&Quest> {
        self.index.get(id).map(|i| &self.quests[*i])
    }

    pub fn person(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    pub fn site(&self, id: &str) -> Option<&Site> {
        self.sites.iter().find(|s| s.id == id)
    }

    pub fn stand(&self, id: &str) -> Option<&Stand> {
        self.stands.iter().find(|s| s.id == id)
    }

    /// What does not fit together: words that name nothing.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let quest = |id: &str| self.index.contains_key(id.strip_prefix("open:").unwrap_or(id)) || id.is_empty();
        for p in &self.people {
            for o in &p.posts {
                if !quest(&o.from) || !quest(&o.until) {
                    out.push(format!("{} stands at {} between quests that are not there", p.id, o.at));
                }
                if let Some(s) = o.at.strip_prefix("site:").or(o.or_at.strip_prefix("site:")) && self.site(s).is_none() {
                    out.push(format!("{} stands at {s}, which is no site", p.id));
                }
            }
            out.extend(p.chat.iter().filter(|c| !quest(&c.after) || !quest(&c.until)).map(|c| format!("{} says \"{}\" after nothing", p.id, c.say)));
            out.extend(p.sells.iter().filter(|s| crate::shop::read(s).is_none_or(|o| !quest(&o.after))).map(|s| format!("{} sells \"{s}\"", p.id)));
        }
        // How the talk with Corvin ends is asked in the last fight.
        let mut choices: HashSet<(String, String)> = ["spare", "fight"].map(|o| ("corvin".to_string(), o.to_string())).into();
        for q in &self.quests {
            for t in q.steps.iter().flatten() {
                if let Goal::Choose(k, o) = &t.goal {
                    choices.extend(o.iter().map(|o| (k.clone(), o.0.clone())));
                }
            }
        }
        for q in &self.quests {
            let mut bad = |what: String| out.push(format!("quest {}: {what}", q.id));
            for who in [&q.giver, &q.ends].into_iter().filter(|w| !w.is_empty()).chain(q.say.keys().filter(|k| !k.starts_with("voice"))) {
                if self.person(who).is_none() {
                    bad(format!("there is nobody called {who}"));
                }
            }
            for a in q.after.iter().filter(|a| !quest(a)) {
                bad(format!("comes after {a}, which is not there"));
            }
            if q.aside && !q.main() {
                bad("only a part of the story can be beside it".into());
            }
            for a in q.after.iter().filter_map(|a| self.quest(a.strip_prefix("open:").unwrap_or(a))).filter(|a| a.aside && !q.aside && q.main()) {
                bad(format!("the story waits for {}, which not everybody has", a.id));
            }
            if q.when.as_ref().is_some_and(|w| !choices.contains(w)) {
                bad("nobody can choose that".into());
            }
            if q.chapter as usize > self.chapters.len() {
                bad("no such chapter".into());
            }
            if q.giver.is_empty() && !q.auto {
                bad("nobody offers it".into());
            }
            for t in q.steps.iter().flatten() {
                match &t.goal {
                    Goal::Talk(w) | Goal::Give(_, _, w) if self.person(w).is_none() => bad(format!("there is nobody called {w}")),
                    Goal::Talk(w) if !q.say.contains_key(w) => bad(format!("{w} has nothing to say")),
                    Goal::Go(s, _) | Goal::Touch(s) | Goal::Spy(s) if s != "hearth" && self.site(s).is_none() => bad(format!("there is no site {s}")),
                    Goal::Build(h, n) if house(h).is_none_or(|h| h.quest != q.id || !(1..=h.parts()).contains(&(*n as usize))) => bad(format!("there is no part {n} of {h} to build here")),
                    Goal::Stand(s) if self.stand(s).is_none() => bad(format!("there is no fight {s}")),
                    _ => {}
                }
            }
        }
        let mut ids = HashSet::new();
        for s in &self.shows {
            let mut bad = |what: &str| out.push(format!("show {}: {what}", s.id));
            if s.id.is_empty() || !ids.insert(&s.id) {
                bad("it needs an id of its own");
            }
            let (from, step) = s.from.split_once('@').unwrap_or((&s.from, "0"));
            let steps = self.quest(from.strip_prefix("open:").unwrap_or(from)).map(|q| q.steps.len());
            if steps.is_none_or(|n| step.parse::<usize>().map_or(true, |k| k > n)) {
                bad("it comes at no quest's step");
            }
            if s.until != "never" && !quest(s.until.split('@').next().unwrap_or(&s.until)) {
                bad("it goes after no quest");
            }
            if [&s.at, &s.or_at].iter().filter_map(|a| a.strip_prefix("site:")).any(|a| self.site(a.split('/').next().unwrap_or(a)).is_none()) {
                bad("there is no such site");
            }
            if s.things.iter().any(|t| crate::shows::thing(t).is_none()) || s.sound.iter().any(|t| crate::shows::noise(t).is_none()) {
                bad("its things or sounds cannot be read");
            }
            if s.dance.iter().chain(&s.round).any(|w| self.person(w).is_none()) {
                bad("somebody in it is not there");
            }
            if s.pages.iter().any(|p| p.chars().count() > 700) {
                bad("a page of it is too long");
            }
        }
        for (id, e) in &self.echoes {
            if e.line.is_empty() || e.line.matches('"').count() % 2 != 0 || e.spoken().is_empty() != e.who.is_empty() || e.who.chars().any(|c| !"mwc".contains(c)) {
                out.push(format!("echo {id}: nobody says it"));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_in_the_story_fits_together() {
        let story = Story::load().unwrap();
        assert_eq!(story.problems(), Vec::<String>::new());
    }

    #[test]
    fn quests_of_other_plugins_fit_in_once() {
        let mut story = Story::load().unwrap();
        for quests in [include_str!("../../wilderkin/data/quests.toml"), include_str!("../../broadside/data/quests.toml")] {
            assert!(story.add(quests).unwrap() > 0);
            assert_eq!(story.add(quests), Ok(0));
        }
        assert_eq!(story.problems(), Vec::<String>::new());
    }

    #[test]
    fn nothing_is_in_a_house_before_it_stands() {
        let story = Story::load().unwrap();
        // Whether a quest cannot be done, or begun, before another one is.
        fn behind(story: &Story, id: &str, first: &str) -> bool {
            id == first || story.quest(id).is_some_and(|q| q.after.iter().any(|a| behind(story, a.trim_start_matches("open:"), first)))
        }
        for h in &HOUSES {
            let q = story.quest(h.quest).unwrap();
            assert!(q.main() && !q.stood.is_empty() && behind(&story, h.quest, h.after), "{}", h.name);
            assert_eq!(story.quests.iter().find(|q| q.after.iter().any(|a| a == h.quest)).map(|q| q.main()), Some(true), "nothing of the story waits for {}", h.name);
            let at = format!("hearth:{}", h.name);
            for s in story.shows.iter().filter(|s| s.at == at) {
                let from = s.from.trim_start_matches("open:").split('@').next().unwrap();
                assert!(behind(&story, from, h.quest), "{} is in the {} before it stands", s.id, h.name);
            }
            // Its people come no sooner than its plot.
            for o in story.people.iter().flat_map(|p| &p.posts).filter(|o| o.at == at) {
                assert!(behind(&story, &o.from, h.after), "{at} from {}", o.from);
            }
        }
    }

    #[test]
    fn the_main_story_takes_forty_hours() {
        let story = Story::load().unwrap();
        let minutes: u32 = story.quests.iter().filter(|q| q.main()).map(|q| q.minutes).sum();
        assert!(minutes >= 40 * 60, "{} hours", minutes as f32 / 60.0);
        assert!(story.quests.iter().all(|q| q.contract || q.minutes > 0));
    }

    #[test]
    fn places_and_bosses_are_those_of_landmarks() {
        let (list, foes) = (include_str!("../../landmarks/src/list.rs"), include_str!("../../landmarks/src/foes.rs"));
        let story = Story::load().unwrap();
        let mut bad = Vec::new();
        for t in story.quests.iter().flat_map(|q| q.steps.iter().flatten()) {
            if let Goal::Beat(b) = &t.goal
                && let Some(b) = b.strip_prefix("landmarks:")
                && !foes.contains(&format!("\"{b}\""))
            {
                bad.push(b.to_string());
            }
        }
        let places = story.quests.iter().flat_map(|q| q.steps.iter().flatten()).filter_map(Task::place).chain(story.echoes.keys().cloned()).chain(story.people.iter().flat_map(|p| p.posts.iter().map(|o| o.at.clone())));
        for p in places {
            if let Some(p) = p.strip_prefix("landmarks:")
                && !list.contains(&format!("id: \"{p}\""))
            {
                bad.push(p.to_string());
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }
}
