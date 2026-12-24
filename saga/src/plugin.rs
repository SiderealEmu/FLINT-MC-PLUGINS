//! What happens on the server, handed to the story, and what the story wants of the server.

use crate::advancements;
use crate::config::Config;
use crate::content;
use crate::fights::{Fights, can_fight, particles, sound};
use crate::finale::{Finale, LAST, Told, WORDS};
use crate::goal::{Deed, Goal, Items, Task};
use crate::land::{self, beside, flat};
use crate::people::{People, Wish};
use crate::places::{self, Found, Places};
use crate::progress::{Event, News, Save, World};
use crate::rng::Rng;
use crate::screens::{self, Eyes, NAMES, Pick, TABS, TRUE_NAME, Tab, Then, View, words};
use crate::shop;
use crate::smoke::Smoke;
use crate::story::{Person, Post, Quest, Reward, Story};
use crate::village::{HOUSES, Stands, Village};
use flint_plugin::prelude::*;
use flint_plugin::{LogLevel, log, storage};
use panels::{Panels, Press};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

/// Ticks between two beats of the plugin.
const BEAT: u32 = 2;
const SECOND: u64 = 10;
const ADMIN: &str = "saga.admin";
/// How near others have to be for a kill to count for them too.
const TOGETHER: f64 = 40.0;
/// Seconds between two ways home from the journal.
const HOME_REST: u64 = 600;

/// Seconds between two words on where the smoke comes from.
const HINT: u64 = 120;

/// Something shown or said a little later.
enum Cue {
    Title(String, String),
    Say(String),
    Sound(&'static str, f32),
    Home,
}

pub struct Saga {
    config: Config,
    story: Story,
    saves: HashMap<String, Save>,
    dirty: HashSet<String>,
    village: Village,
    places: Places,
    people: People,
    smoke: Smoke,
    panels: Panels,
    views: HashMap<i32, View>,
    fights: Fights,
    finale: Finale,
    beat: u64,
    /// The plugins that run, and the places this world does not have.
    plugins: HashSet<String>,
    gone: HashSet<String>,
    /// What is on the side of each player's screen now.
    boards: HashMap<i32, Vec<String>>,
    /// The place each player's map shows.
    marks: HashMap<i32, String>,
    cues: Vec<(u64, String, Cue)>,
    /// When a player last went home, in ticks.
    homes: HashMap<String, u64>,
    /// When a player was last hurt.
    hurt: HashMap<i32, u64>,
    /// When they last talked: a click comes for each hand.
    spoke: HashMap<i32, u64>,
    shops: HashSet<u32>,
}

/// A player as the rules see them.
struct Seen<'a> {
    p: &'a Player,
    plugins: &'a HashSet<String>,
    gone: &'a HashSet<String>,
    pockets: OnceCell<Vec<Option<ItemStack>>>,
}

fn runs(plugins: &HashSet<String>, gone: &HashSet<String>, id: &str) -> bool {
    if id.contains(':') { !gone.contains(id) } else { matches!(id, "minecraft" | "saga") || plugins.contains(id) }
}

fn tagged(id: &str, tag: &str) -> bool {
    server::has_tag(TagKind::Item, id, tag) || server::has_tag(TagKind::Block, id, tag)
}

impl World for Seen<'_> {
    fn runs(&self, plugin: &str) -> bool {
        runs(self.plugins, self.gone, plugin)
    }
    fn holds(&self, items: &Items) -> u32 {
        let all = self.pockets.get_or_init(|| server::inventory(self.p.id));
        all.iter().flatten().filter(|i| items.holds(&i.id, &tagged)).map(|i| i.count as u32).sum()
    }
    fn has_advancement(&self, id: &str) -> bool {
        self.p.has_advancement(id)
    }
    fn skill(&self, name: &str) -> u32 {
        server::ask("skills", "level", &format!("{} {name}", self.p.uuid)).ok().flatten().and_then(|n| n.trim().parse().ok()).unwrap_or(0)
    }
    fn height(&self) -> i32 {
        self.p.location.y.floor() as i32
    }
    fn dimension(&self) -> String {
        self.p.location.dimension.id()
    }
    fn biome(&self) -> String {
        server::biome(self.p.block_pos())
    }
    fn sunrise(&self) -> bool {
        let t = server::time_of_day() % 24000;
        self.p.location.dimension == Dimension::Overworld && !(1200..22800).contains(&t) && server::light(self.p.block_pos().offset(0, 1, 0)).is_some_and(|l| l.sky >= 13)
    }
    fn tagged(&self, id: &str, tag: &str) -> bool {
        tagged(id, tag)
    }
}

fn today() -> u64 {
    server::game_time() / 24000
}

/// The place of the world a point is in, asked of the game itself: whether any of these is there.
fn inside(at: &Location, ids: &[&str]) -> bool {
    if ids.is_empty() {
        return false;
    }
    let list: Vec<String> = ids.iter().map(|i| format!("\"{i}\"")).collect();
    let ask = format!(
        "execute in {} positioned {:.1} {:.1} {:.1} if predicate {{type:\"minecraft:location_check\",predicate:{{structures:[{}]}}}}",
        at.dimension.id(),
        at.x,
        at.y,
        at.z,
        list.join(",")
    );
    server::run_command(&ask).iter().any(|l| l.contains("passed"))
}

fn give(p: &Player, id: &str, mut n: u32) {
    while n > 0 {
        let k = n.min(64);
        let stack = ItemStack::new(id, k as u8);
        if let Err(e) = p.give_stack(&stack) {
            log(LogLevel::Debug, &format!("{id} cannot be given: {e}"));
            return;
        }
        n -= k;
    }
}

impl Saga {
    fn read_story(folder: &str) -> Result<Story, String> {
        let mut story = Story::load()?;
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "toml"));
        let mut files: Vec<_> = files.collect();
        files.sort();
        for f in files {
            let done = std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| story.add(&t));
            match done {
                Ok(n) => log(LogLevel::Info, &format!("{n} quests from {}", f.display())),
                Err(e) => log(LogLevel::Warn, &format!("{}: {e}", f.display())),
            }
        }
        for p in story.problems() {
            log(LogLevel::Warn, &p);
        }
        Ok(story)
    }

    fn save_of(&mut self, uuid: &str) -> &mut Save {
        self.saves.entry(uuid.to_string()).or_insert_with(|| match storage::get(&format!("player/{uuid}")).map(|t| serde_json::from_str(&t)) {
            Some(Ok(s)) => s,
            Some(Err(e)) => {
                // It is kept aside, so that nothing is lost for good.
                log(LogLevel::Error, &format!("the progress of {uuid} cannot be read: {e}"));
                if let Some(t) = storage::get(&format!("player/{uuid}")) {
                    let _ = storage::set(&format!("broken/{uuid}"), t);
                }
                Save::default()
            }
            None => Save::default(),
        })
    }

    fn write_down(&mut self) {
        self.village.taken.save();
        for uuid in std::mem::take(&mut self.dirty) {
            let Some(s) = self.saves.get(&uuid) else { continue };
            if let Err(e) = serde_json::to_string(s).map_err(|e| e.to_string()).and_then(|t| storage::set(&format!("player/{uuid}"), t)) {
                log(LogLevel::Error, &format!("the progress of {uuid} cannot be saved: {e}"));
                self.dirty.insert(uuid);
                return;
            }
        }
    }

    fn look_round(&mut self) {
        self.plugins = server::plugins().into_iter().map(|p| p.id).collect();
        self.gone = self.places.gone();
    }

    fn runs(&self, id: &str) -> bool {
        runs(&self.plugins, &self.gone, id)
    }

    /// Something happened to a player.
    fn note(&mut self, p: &Player, event: &Event) {
        self.save_of(&p.uuid);
        let Some(save) = self.saves.get_mut(&p.uuid).filter(|s| !s.active.is_empty() || matches!(event, Event::Chose(..))) else { return };
        let seen = Seen { p, plugins: &self.plugins, gone: &self.gone, pockets: OnceCell::new() };
        let news = save.note(&self.story, event, &seen);
        if !news.is_empty() || matches!(event, Event::Chose(..)) {
            self.dirty.insert(p.uuid.clone());
            self.tell(p, news);
        }
    }

    fn begin(&mut self, p: &Player, id: &str) {
        let Some(q) = self.story.quest(id).cloned() else { return };
        self.save_of(&p.uuid);
        let seen = Seen { p, plugins: &self.plugins, gone: &self.gone, pockets: OnceCell::new() };
        let Some(save) = self.saves.get_mut(&p.uuid) else { return };
        let before = save.chapter(&self.story);
        let news = save.begin(&self.story, id, &seen);
        self.dirty.insert(p.uuid.clone());
        self.reward(p, &q.gift);
        let icon = if q.main() { content::LANTERN } else { "minecraft:writable_book" };
        let _ = p.show_toast(&Toast::new(&format!("§6{}", q.title)).message(if q.main() { "A new part of the story" } else { "A new quest" }).icon(icon));
        p.play_sound("minecraft:item.book.page_turn");
        if q.chapter > before
            && let Some(c) = self.story.chapters.get(q.chapter as usize - 1)
        {
            let (name, title) = (format!("Chapter {}", q.chapter), c.title.clone());
            let wait = if q.scene.is_empty() { 40 } else { 200 };
            self.cue(p, wait, Cue::Title(name, title));
            self.cue(p, wait, Cue::Sound("minecraft:block.bell.resonate", 0.8));
        }
        self.scene(p, &q.scene, &q);
        self.tell(p, news);
        self.boards.remove(&p.id);
    }

    /// Says what came of something.
    fn tell(&mut self, p: &Player, news: Vec<News>) {
        for n in news {
            match n {
                News::Further(_, text, have, of) => {
                    let done = have >= of;
                    let count = if of > 1 { format!(" §7{have}/{of}") } else { String::new() };
                    p.send_action_bar(&format!("{}{text}{count}", if done { "§a" } else { "§e" }));
                    if done {
                        server::play_sound("minecraft:entity.experience_orb.pickup", p.location, 0.6, 1.4, Some(p.id));
                    }
                }
                News::Next(id) => {
                    let Some(q) = self.story.quest(&id) else { continue };
                    let stage = self.saves.get(&p.uuid).and_then(|s| s.active.get(&id)).map_or(0, |a| a.stage);
                    let voice = q.say.get(&format!("voice{stage}")).cloned().unwrap_or_default();
                    let title = q.title.clone();
                    let _ = p.show_toast(&Toast::new(&format!("§6{title}")).message("There is more to do").icon(content::LANTERN));
                    self.voice(p, &voice);
                }
                News::Ready(id) => {
                    let Some(q) = self.story.quest(&id).cloned() else { continue };
                    let who = self.story.person(&q.ends).map_or("", |w| w.name.as_str());
                    let _ = p.show_toast(&Toast::new(&format!("§a{}", q.title)).message(&format!("Go and tell {who}")).icon(content::LANTERN));
                    p.play_sound("minecraft:entity.player.levelup");
                    let voice = q.say.get(&format!("voice{}", q.steps.len())).cloned().unwrap_or_default();
                    self.voice(p, &voice);
                }
                News::Done(id) => {
                    let Some(q) = self.story.quest(&id).cloned() else { continue };
                    self.end(p, &q);
                    self.voice(p, &q.done);
                }
            }
        }
    }

    fn voice(&mut self, p: &Player, lines: &[String]) {
        for (i, l) in lines.iter().enumerate() {
            self.cue(p, 20 + i as u64 * 90, Cue::Say(format!("§7§o{}", words(l, &p.name))));
        }
    }

    fn cue(&mut self, p: &Player, wait: u64, cue: Cue) {
        self.cues.push((server::current_tick() + wait, p.uuid.clone(), cue));
    }

    /// A quest is over: what it gives, and what is seen.
    fn end(&mut self, p: &Player, q: &Quest) {
        if let Some(s) = self.saves.get_mut(&p.uuid) {
            s.finish(q, today());
            s.follow(&self.story);
            advancements::give(p, &self.story, s);
            self.dirty.insert(p.uuid.clone());
        }
        self.reward(p, &q.reward);
        let given: Vec<String> = q.reward.iter().filter(|r| screens::given(r, &|i| self.runs(i))).map(screens::reward).collect();
        let _ = p.show_toast(&Toast::new(&format!("§a{}", q.title)).message("Done").icon("minecraft:emerald"));
        if !given.is_empty() {
            p.send_message(&format!("§6{} §7- you got: §f{}", q.title, given.join("§7, §f")));
        }
        server::play_sound("minecraft:ui.toast.challenge_complete", p.location, 0.7, 1.0, Some(p.id));
        self.scene(p, &q.end_scene, q);
        for (house, after) in HOUSES {
            if after == q.id {
                self.village.want_house(house);
            }
        }
        self.write_down();
        self.boards.remove(&p.id);
    }

    fn reward(&self, p: &Player, all: &[Reward]) {
        for r in all.iter().filter(|r| screens::given(r, &|i| self.runs(i))) {
            match r {
                Reward::Item(id, n) => give(p, id, *n),
                Reward::Money(n) => server::publish("essentials:economy", &serde_json::json!({ "id": "saga", "do": "give", "player": p.uuid, "amount": n * 100 }).to_string()),
                Reward::Experience(n) => server::give_experience(p.id, *n),
                Reward::Skill(skill, n) => server::publish("skills:add_xp", &format!("{} {skill} {n}", p.uuid)),
                Reward::Potion(effect, splash, n) => {
                    let mut stack = ItemStack::new(if *splash { "minecraft:splash_potion" } else { "minecraft:potion" }, 1);
                    stack.components = Some(format!("{{\"minecraft:potion_contents\":{{potion:\"minecraft:{effect}\"}}}}"));
                    for _ in 0..*n {
                        let _ = p.give_stack(&stack);
                    }
                }
            }
        }
    }

    /// The great moments.
    fn scene(&mut self, p: &Player, key: &str, q: &Quest) {
        if let Some(k) = key.strip_prefix("word").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=9).contains(n)) {
            let (word, line) = WORDS[k - 1];
            self.cue(p, 60, Cue::Title(word.into(), format!("Word {k} of nine")));
            self.cue(p, 60, Cue::Sound("minecraft:block.bell.resonate", 1.0));
            self.cue(p, 80, Cue::Say(format!("§6{line}.")));
            return;
        }
        match key {
            "wake" => {
                p.add_effect("minecraft:darkness", 6, 0);
                p.add_effect("minecraft:slowness", 5, 1);
                self.cue(p, 30, Cue::Sound("minecraft:block.bell.resonate", 0.6));
                self.cue(p, 60, Cue::Title("The Long Quiet".into(), "You wake up, and you do not know where".into()));
                for (i, l) in ["Your head hurts. You have never seen this place before.", "You try to think of your own name, and nothing comes.", "There is smoke going over. Somebody has a fire lit. Walk against the wind and you will find it."].iter().enumerate() {
                    self.cue(p, 100 + i as u64 * 80, Cue::Say(format!("§7§o{l}")));
                }
            }
            "chapter" => {
                let title = self.story.chapters.get(q.chapter.max(1) as usize - 1).map_or(String::new(), |c| c.title.clone());
                self.cue(p, 60, Cue::Title(title, format!("Chapter {} is over", q.chapter)));
                self.cue(p, 60, Cue::Sound("minecraft:block.beacon.activate", 1.0));
            }
            "flight" => {
                self.cue(p, 40, Cue::Title("Airborne".into(), "The road goes up from here".into()));
                self.cue(p, 40, Cue::Sound("minecraft:item.elytra.flying", 1.0));
            }
            "dawn" => {
                self.cue(p, 40, Cue::Title("Dawn".into(), "Every name in the book is still here".into()));
                self.cue(p, 40, Cue::Sound("minecraft:block.bell.resonate", 1.3));
            }
            "epilogue" => {
                let mut at = 80;
                for (word, line) in WORDS {
                    self.cue(p, at, Cue::Say(format!("§6{word}. §e{line}")));
                    at += 50;
                }
                self.cue(p, at, Cue::Say(format!("§6Ilse. §e{LAST}.")));
                self.cue(p, at + 60, Cue::Title("The Long Quiet".into(), "The end. The last page is empty, for whoever comes next".into()));
                self.cue(p, at + 60, Cue::Sound("minecraft:ui.toast.challenge_complete", 1.0));
            }
            _ => {}
        }
    }

    fn play_cues(&mut self, now: u64) {
        for (_, uuid, cue) in self.cues.extract_if(.., |c| c.0 <= now).collect::<Vec<_>>() {
            let Some(p) = server::player_by_uuid(&uuid) else { continue };
            match cue {
                Cue::Title(name, line) => {
                    if !titles::show_now(&p, &name, &line) {
                        p.send_title(&format!("§6{name}"), &format!("§e{line}"));
                    }
                }
                Cue::Say(text) => p.send_message(&text),
                Cue::Sound(id, pitch) => server::play_sound(id, p.location, 1.0, pitch, Some(p.id)),
                Cue::Home => self.send_home(&p),
            }
        }
    }

    fn send_home(&mut self, p: &Player) {
        let to = self.village.plaza().and_then(|b| b.spot("guest")).unwrap_or_else(server::spawn_location);
        p.teleport(to);
        particles("minecraft:enchant", to.offset(0.0, 1.0, 0.0), 40, 0.5, 0.3);
    }

    // ---------- where things are ----------

    /// Whether a place can still be there: its plugin runs, and the world has it.
    fn place_can_be(&self, id: &str) -> bool {
        self.runs(places::name_of_plugin(id)) && self.runs(id)
    }

    fn post_place<'p>(&self, post: &'p Post) -> &'p str {
        let world = !matches!(post.at.split(':').next(), Some("hearth" | "site" | "gate"));
        if world && !post.or_at.is_empty() && !self.place_can_be(&post.at) { &post.or_at } else { &post.at }
    }

    /// Where somebody stands, if that is known already.
    fn post_spot(&self, post: &Post, who: &str) -> Option<Location> {
        let at = self.post_place(post);
        match at.split(':').next() {
            Some("hearth" | "site") => self.village.spot(at, who),
            _ => self.people.spots.get(&format!("{at}/{who}")).copied(),
        }
    }

    /// Where to go to talk to somebody.
    fn person_at(&self, save: &Save, who: &Person) -> Option<Location> {
        let post = save.post(who)?;
        self.post_spot(post, &who.id).or_else(|| self.places.at(self.post_place(post)).map(|b| b.center()))
    }

    fn stand_at(&self, id: &str, p: &Player) -> Option<Location> {
        let s = self.story.stand(id)?;
        match s.at.as_str() {
            "hearth" => self.village.plaza().map(|b| b.middle()),
            "here" => Some(p.location),
            at if at.starts_with("site:") => Some(self.village.kept.sites.get(&at[5..])?.middle()),
            at => self.places.at(at).map(|b| b.center()),
        }
    }

    fn site_at(&self, id: &str) -> Option<Location> {
        if id == "hearth" {
            return self.village.plaza().map(|b| b.middle());
        }
        self.village.kept.sites.get(id).map(|b| b.middle())
    }

    /// Where the followed quest leads now, and what is there. No place: words that help.
    fn aim(&self, p: &Player) -> Option<(Option<Location>, String)> {
        let save = self.saves.get(&p.uuid)?;
        let r = |i: &str| self.runs(i);
        let to_person = |who: &str| {
            let w = self.story.person(who)?;
            Some((self.person_at(save, w), w.name.clone()))
        };
        let Some(id) = save.tracked.as_ref().filter(|t| save.active.contains_key(*t)) else {
            let q = self.story.quests.iter().find(|q| q.main() && !q.auto && save.may_begin(q, &r))?;
            return to_person(&q.giver);
        };
        let q = self.story.quest(id)?;
        if save.ready(q) {
            return to_person(&q.ends);
        }
        for (t, have) in save.tasks(&self.story, id, &r) {
            let full = have >= t.target();
            let found = match &t.goal {
                Goal::Talk(who) if !full => to_person(who),
                Goal::Give(_, _, who) if full => to_person(who),
                Goal::Find(place) if !full => Some((self.places.at(place).map(|b| b.center()), screens::title_of(place))),
                Goal::Beat(b) if !full => crate::goal::home_of(b).map(|h| (self.places.at(h).map(|b| b.center()), screens::title_of(h))),
                Goal::Go(s, _) if !full => Some((self.site_at(s), self.story.site(s).map_or("The Hearth".into(), |s| s.name.clone()))),
                Goal::Touch(s) if !full => {
                    let b = self.village.kept.sites.get(s);
                    Some((b.and_then(|b| b.spot("touch")), self.story.site(s).map_or(String::new(), |s| s.name.clone())))
                }
                Goal::Stand(s) if !full && self.story.stand(s).is_some_and(|s| s.at != "here") => Some((self.stand_at(s, p), self.story.stand(s).map_or(String::new(), |s| s.name.clone()))),
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// Has whatever the story needs soon looked for or built.
    fn prepare(&mut self, p: &Player) {
        let Some(save) = self.saves.get(&p.uuid) else { return };
        let r = |i: &str| self.runs(i);
        let mut sites = HashSet::new();
        let mut wanted = HashSet::new();
        let mut want = |at: &str| match at.split_once(':') {
            Some(("site", s)) => drop(sites.insert(s.to_string())),
            Some(("hearth" | "gate", _)) | None => {}
            Some((plugin, _)) if r(plugin) => drop(wanted.insert(at.to_string())),
            _ => {}
        };
        // Those one is at, and the next ones.
        let near = self.story.quests.iter().filter(|q| save.active.contains_key(&q.id) || q.main() && !save.is_done(&q.id) && q.after.iter().all(|a| save.past(&format!("open:{}", a.strip_prefix("open:").unwrap_or(a)))));
        for q in near {
            for t in q.steps.iter().flatten().filter(|t| t.needs.as_ref().is_none_or(|(n, there)| *there == r(n) || !there)) {
                if let Some(place) = t.place() {
                    want(&place);
                }
                match &t.goal {
                    Goal::Go(s, _) | Goal::Touch(s) if s != "hearth" => want(&format!("site:{s}")),
                    Goal::Stand(s) => {
                        if let Some(s) = self.story.stand(s) {
                            want(&s.at);
                        }
                    }
                    _ => {}
                }
            }
            for post in self.story.people.iter().filter(|w| w.id == q.ends || w.id == q.giver).filter_map(|w| save.post(w)) {
                want(self.post_place(post));
            }
        }
        for post in self.story.people.iter().filter_map(|w| save.post(w)) {
            want(self.post_place(post));
        }
        let done: Vec<&str> = HOUSES.iter().filter(|(_, after)| save.is_done(after)).map(|h| h.0).collect();
        for h in done {
            self.village.want_house(h);
        }
        for s in sites {
            self.village.want_site(&s);
        }
        for w in wanted {
            self.places.want(&w);
        }
    }

    // ---------- the beat ----------

    /// Once a second, for each player.
    fn look(&mut self, p: &Player, second: u64, now: u64) {
        let save = self.save_of(&p.uuid);
        if save.away {
            return;
        }
        if !save.welcomed && p.health > 0.0 {
            // Not before there is somewhere to go.
            if self.village.plaza().is_none() {
                return;
            }
            let save = self.save_of(&p.uuid);
            save.welcomed = true;
            self.dirty.insert(p.uuid.clone());
        }
        let r = |i: &str| runs(&self.plugins, &self.gone, i);
        let Some(save) = self.saves.get(&p.uuid) else { return };
        let auto: Vec<String> = self.story.quests.iter().filter(|q| q.auto && save.may_begin(q, &r)).map(|q| q.id.clone()).collect();
        for q in auto {
            self.begin(p, &q);
        }
        let Some(save) = self.saves.get_mut(&p.uuid) else { return };
        save.follow(&self.story);
        let seen = Seen { p, plugins: &self.plugins, gone: &self.gone, pockets: OnceCell::new() };
        let before = (save.active.clone(), save.biomes.len());
        let news = save.look(&self.story, &seen);
        if (&before.0, before.1) != (&save.active, save.biomes.len()) {
            self.dirty.insert(p.uuid.clone());
        }
        if !news.is_empty() {
            self.tell(p, news);
        }
        self.arrive(p, second, now);
        if (second + p.id as u64).is_multiple_of(5) {
            self.prepare(p);
        }
        self.guide(p, second);
    }

    /// Whether the player has come somewhere the story waits for them.
    fn arrive(&mut self, p: &Player, second: u64, now: u64) {
        let r = |i: &str| runs(&self.plugins, &self.gone, i);
        let Some(save) = self.saves.get(&p.uuid) else { return };
        let open: Vec<Task> = save.active.keys().flat_map(|q| save.tasks(&self.story, q, &r)).filter(|(t, have)| *have < t.target()).map(|(t, _)| t.clone()).collect();
        let mut waits: Vec<(String, String)> = Vec::new();
        for w in &self.story.people {
            if let Some(post) = save.post(w) {
                let at = self.post_place(post);
                let key = format!("{at}/{}", w.id);
                if !at.starts_with("hearth:") && !at.starts_with("site:") && !self.people.spots.contains_key(&key) {
                    waits.push((at.to_string(), w.id.clone()));
                }
            }
        }
        let mut came = Vec::new();
        for t in &open {
            match &t.goal {
                Goal::Go(s, n) => {
                    if let Some(l) = self.site_at(s)
                        && l.dimension == p.location.dimension
                        && flat(&l, &p.location) <= *n as f64
                    {
                        came.push(s.clone());
                    }
                }
                Goal::Stand(id) => {
                    if let (Some(at), Some(s)) = (self.stand_at(id, p), self.story.stand(id).cloned())
                        && (s.at != "here" || p.location.dimension == Dimension::Nether)
                    {
                        self.fights.come(&s, at, p, now);
                    }
                }
                _ => {}
            }
        }
        for s in came {
            self.note(p, &Event::Came(&s));
        }
        // Places of the world.
        let mut look: Vec<String> = open.iter().filter_map(|t| if let Goal::Find(id) = &t.goal { Some(id.clone()) } else { None }).collect();
        look.extend(waits.iter().map(|w| w.0.clone()).filter(|w| !w.starts_with("gate:")));
        look.sort();
        look.dedup();
        for id in look {
            if places::dimension_of(&id) != p.location.dimension {
                continue;
            }
            let near = self.places.at(&id).is_some_and(|b| flat(&b.center(), &p.location) < 18.0) && !places::under(&id);
            if near || second.is_multiple_of(3) && inside(&p.location, &[&id]) {
                if self.places.at(&id).is_none_or(|b| flat(&b.center(), &p.location) > 150.0) {
                    self.places.set(&id, Found::At(p.block_pos()));
                }
                self.note(p, &Event::Found(&id));
                for (at, who) in waits.iter().filter(|w| w.0 == id) {
                    if let Some(l) = beside(&p.location, 5.0) {
                        self.people.settle(&format!("{at}/{who}"), l);
                    }
                }
            }
        }
        for (at, who) in waits.iter().filter(|w| w.0 == "gate:nether") {
            if p.location.dimension == Dimension::Nether
                && let Some(l) = beside(&p.location, 6.0)
            {
                self.people.settle(&format!("{at}/{who}"), l);
            }
        }
        // What the old places still say.
        let lantern = p.held_item.as_ref().is_some_and(|i| i.id == content::LANTERN);
        if lantern && second.is_multiple_of(3) {
            let Some(save) = self.saves.get(&p.uuid) else { return };
            let open: Vec<&str> = self.story.echoes.keys().map(String::as_str).filter(|k| !save.echoes.contains(*k) && self.runs(places::name_of_plugin(k)) && places::dimension_of(k) == p.location.dimension).collect();
            if inside(&p.location, &open)
                && let Some(id) = open.iter().find(|k| inside(&p.location, &[k])).map(|k| k.to_string())
            {
                self.hear(p, &id);
            }
        }
    }

    fn hear(&mut self, p: &Player, id: &str) {
        let Some(line) = self.story.echoes.get(id).cloned() else { return };
        let all = self.story.echoes.keys().filter(|k| self.runs(places::name_of_plugin(k))).count();
        let Some(save) = self.saves.get_mut(&p.uuid) else { return };
        if !save.echoes.insert(id.into()) {
            return;
        }
        let n = save.echoes.len();
        advancements::give(p, &self.story, save);
        self.dirty.insert(p.uuid.clone());
        p.send_message(&format!("§6Echo §7({n} of {all}) §e{}§7: §f§o{line}", screens::title_of(id)));
        server::play_sound("minecraft:block.amethyst_block.resonate", p.location, 1.0, 0.7, Some(p.id));
        particles("minecraft:end_rod", p.location.offset(0.0, 1.4, 0.0), 14, 0.8, 0.02);
    }

    /// The board at the side, the light trail, and the mark on the map.
    fn guide(&mut self, p: &Player, second: u64) {
        let aim = self.aim(p);
        let Some(save) = self.saves.get(&p.uuid) else { return };
        // The smoke leads, and no number.
        let smoke = self.follows_smoke(&p.uuid);
        let here = aim.as_ref().and_then(|a| a.0).filter(|l| l.dimension == p.location.dimension);
        let away = here.map(|l| flat(&l, &p.location));
        let lantern = p.held_item.as_ref().is_some_and(|i| i.id == content::LANTERN);
        let there = |l: &Location| match l.dimension {
            Dimension::Overworld => "in the Overworld",
            Dimension::Nether => "in the Nether",
            Dimension::TheEnd => "in the End",
            _ => "somewhere else",
        };
        let whereto = match (&aim, away) {
            (Some((_, name)), Some(d)) => Some(format!("§b{name}§7, {} blocks {}", d as i32, here.map_or("", |l| compass(&p.location, &l)))),
            (Some((Some(l), name)), None) => Some(format!("§b{name}§7, {}", there(l))),
            (Some((None, name)), None) => Some(format!("§b{name}§7, still looking")),
            _ => None,
        };
        // The board.
        let mut lines: Vec<String> = Vec::new();
        if !save.no_board {
            let r = |i: &str| self.runs(i);
            let eyes = Eyes { story: &self.story, save, runs: &r, name: &p.name };
            match save.tracked.as_ref().and_then(|t| self.story.quest(t)).filter(|q| save.active.contains_key(&q.id)) {
                Some(q) => {
                    lines.push(format!("§e{}", q.title));
                    for t in screens::tasks(&eyes, &q.id) {
                        let code: String = t.chars().take(4).collect();
                        for (i, l) in screens::cut(&t, 30).into_iter().enumerate() {
                            lines.push(if i == 0 { format!("{}{l}", if code.starts_with("§a") { "§a" } else { "§f" }) } else { format!("  {}{l}", if code.starts_with("§a") { "§a" } else { "§f" }) });
                        }
                    }
                }
                None => {
                    if let Some((_, name)) = &aim {
                        lines.push(format!("§fTalk to {name}"));
                    }
                }
            }
            if let Some(w) = whereto.as_ref().filter(|_| !smoke) {
                // Ten blocks more or less do not matter there.
                let w = match away {
                    Some(d) if d < 5.0 => "§bright here".into(),
                    Some(d) => format!("§b{} blocks {}", (d as i32 / 5) * 5, here.map_or("", |l| compass(&p.location, &l))),
                    None => w.clone(),
                };
                lines.push(w);
            }
            lines.truncate(13);
        }
        if self.boards.get(&p.id) != Some(&lines) {
            if lines.is_empty() {
                p.clear_sidebar();
            } else {
                p.set_sidebar("§6The Long Quiet", &lines.iter().map(String::as_str).collect::<Vec<_>>());
            }
            self.boards.insert(p.id, lines);
        }
        // The lantern shows the way.
        if lantern && let Some(w) = &whereto {
            p.send_action_bar(w);
            if let (Some(to), Some(d), false) = (here, away, save.no_trail)
                && d > 4.0
            {
                let (dx, dz) = ((to.x - p.location.x) / d, (to.z - p.location.z) / d);
                for k in 1..=9 {
                    let r = 1.2 + k as f64 * 1.1;
                    if r > d {
                        break;
                    }
                    let at = p.location.offset(dx * r, 0.0, dz * r);
                    let y = (-3..=4).rev().map(|h| at.offset(0.0, h as f64, 0.0)).find(|l| land::open(&server::get_block(l.block())) && !land::open(&server::get_block(l.block().offset(0, -1, 0)))).map_or(at.y, |l| l.y.floor());
                    let _ = server::spawn_particle("minecraft:small_flame", Location { y: y + 0.35, ..at }, 2, Vec3::new(0.06, 0.03, 0.06), 0.002, Some(p.id));
                }
            }
        }
        // The map.
        if second.is_multiple_of(2) && self.plugins.contains("maps") {
            let mark = match &aim {
                Some((Some(l), name)) => format!("{}|{}|{}|{}|{name}", l.dimension.id(), l.x as i32, l.y as i32, l.z as i32),
                _ => String::new(),
            };
            if self.marks.get(&p.id) != Some(&mark) {
                let id = format!("quest-{}", p.uuid);
                let body = match &aim {
                    Some((Some(l), name)) => {
                        let world = l.dimension.id();
                        serde_json::json!({ "id": id, "for": p.uuid, "name": name, "world": world.strip_prefix("minecraft:").unwrap_or(&world), "x": l.x as i32, "y": l.y as i32, "z": l.z as i32, "icon": "star", "color": "yellow" })
                    }
                    _ => serde_json::json!({ "id": id, "remove": true }),
                };
                server::publish("maps:marker", &body.to_string());
                self.marks.insert(p.id, mark);
            }
        }
    }

    /// Whether the smoke is what leads a player now: they have not found the Hearth yet.
    fn follows_smoke(&self, uuid: &str) -> bool {
        self.saves.get(uuid).is_some_and(|s| !s.away && s.active.contains_key("wake"))
    }

    fn blow(&mut self, players: &[Player], now: u64) {
        let fire = self.village.plaza().map(|b| b.middle());
        let seekers: HashSet<String> = players.iter().filter(|p| self.follows_smoke(&p.uuid)).map(|p| p.uuid.clone()).collect();
        if let Some(fire) = &fire
            && self.beat.is_multiple_of(SECOND)
        {
            let second = self.beat / SECOND;
            for p in players.iter().filter(|p| seekers.contains(&p.uuid)) {
                self.smoke.wisps(fire, p, second, dark());
                // For whoever cannot make it out.
                if second.is_multiple_of(HINT) && p.location.dimension == fire.dimension {
                    p.send_message(&format!("§7§oThe wind brings the smoke from the {}.", compass(&p.location, fire)));
                }
            }
        }
        self.smoke.beat(now, fire, players, &seekers, dark());
    }

    fn arrange(&mut self, players: &[Player]) {
        let mut wishes = Vec::new();
        let day = today();
        for p in players {
            let Some(save) = self.saves.get(&p.uuid).filter(|s| s.welcomed || !s.done.is_empty()) else { continue };
            let r = |i: &str| self.runs(i);
            let last = if self.finale.is_there(&p.location) { self.finale.corvin() } else { None };
            for w in &self.story.people {
                let at = if w.id == "corvin" && last.is_some() { last } else { save.post(w).and_then(|o| self.post_spot(o, &w.id)) };
                let Some(at) = at.filter(|l| l.dimension == p.location.dimension && flat(l, &p.location) < 90.0) else { continue };
                let marked = last.is_some() && w.id == "corvin"
                    || !save.offers(&self.story, &w.id, day, &r).iter().all(|q| q.contract)
                    || self.story.quests.iter().any(|q| q.ends == w.id && save.ready(q))
                    || !save.deliveries(&self.story, &w.id, &r).is_empty()
                    || !save.talks(&self.story, &w.id, &r).is_empty();
                wishes.push(Wish { person: w.id.clone(), at, player: p.uuid.clone(), marked });
            }
        }
        let story = &self.story;
        self.people.arrange(wishes, players, &|id| story.person(id).cloned());
    }

    fn second(&mut self, players: &[Player], now: u64) {
        let second = self.beat / SECOND;
        if second.is_multiple_of(10) {
            self.look_round();
            self.write_down();
        }
        if self.config.story.begins_by_itself || self.saves.values().any(|s| s.welcomed) {
            self.village.look_for_home(&self.config);
        }
        match self.village.work(&self.story) {
            Some(Stands::Hearth) => {
                self.raise_stone();
                for (h, after) in HOUSES {
                    if self.saves.values().any(|s| s.is_done(after)) {
                        self.village.want_house(h);
                    }
                }
            }
            Some(Stands::House(name)) => {
                if let Some(b) = self.village.kept.houses.get(&name) {
                    let at = b.middle();
                    sound("minecraft:block.anvil.use", at, 2.0, 0.8);
                    particles("minecraft:campfire_cosy_smoke", at, 40, 5.0, 0.02);
                }
            }
            Some(Stands::Site) | None => {}
        }
        if let Some(home) = self.village.plaza().map(|b| b.middle()) {
            self.places.work(&home, &self.village.taken);
            let gone = self.places.gone();
            if gone != self.gone {
                self.gone = gone;
            }
        }
        for p in players {
            self.look(p, second, now);
        }
        self.arrange(players);
        if second.is_multiple_of(2) {
            self.people.marks(players);
        }
        if second.is_multiple_of(10) {
            self.night(players);
        }
    }

    fn night(&mut self, players: &[Player]) {
        let t = server::time_of_day() % 24000;
        if !(13500..22500).contains(&t) || self.config.fights.hushed_at_night == 0.0 {
            return;
        }
        for p in players.iter().filter(|p| can_fight(p) && p.location.dimension == Dimension::Overworld) {
            let far_enough = self.saves.get(&p.uuid).is_some_and(|s| !s.away && s.is_done("first_word") && !s.is_done("finale"));
            let sky = server::light(p.block_pos().offset(0, 1, 0)).is_some_and(|l| l.sky >= 12);
            if far_enough && sky && !self.village.near(&p.location, 90.0) {
                self.fights.night(p);
            }
        }
    }

    /// The stone on the plaza belongs to the waystones, if they are there.
    fn raise_stone(&mut self) {
        let Some(l) = self.village.plaza().and_then(|b| b.spot("stone")) else { return };
        let at = l.block();
        let words = format!("{} {} {} {} The Hearth", at.dimension.id(), at.x, at.y, at.z);
        if self.plugins.contains("waystones") && matches!(server::ask("waystones", "raise", &words), Ok(Some(_))) {
            return;
        }
        let _ = server::set_block(at, "minecraft:lodestone");
    }

    // ---------- talking ----------

    fn show(&mut self, p: &Player, view: View) {
        let save = self.save_of(&p.uuid).clone();
        let r = |i: &str| self.runs(i);
        let eyes = Eyes { story: &self.story, save: &save, runs: &r, name: &p.name };
        let panel = match &view {
            View::Talk { who, pages, at, then } => {
                let name = self.story.person(who).map_or("Echo", |w| w.name.as_str());
                let icon = if who.is_empty() { "saga:echo".to_string() } else { format!("saga:{who}") };
                let yes = if let Then::Offer(q) = then { self.story.quest(q).map_or("Yes", |q| q.yes.as_str()) } else { "" };
                screens::talk(name, &icon, &words(pages.get(*at).map_or("", String::as_str), &p.name), *at + 1 >= pages.len(), then, yes)
            }
            View::Ask { who, picks } => screens::ask(&eyes, who, picks),
            View::Journal(tab) => screens::journal(&eyes, *tab),
            View::Quest(id) => screens::quest(&eyes, id),
            View::Person(id) => screens::person(&eyes, id),
            View::Name => screens::name_it(),
        };
        match self.panels.show(p, panel) {
            Ok(()) => drop(self.views.insert(p.id, view)),
            Err(e) => {
                log(LogLevel::Warn, &format!("no screen for {}: {e}", p.name));
                self.views.remove(&p.id);
            }
        }
    }

    fn close(&mut self, p: &Player) {
        self.views.remove(&p.id);
        self.panels.close(p);
    }

    /// Somebody is spoken to: first what is owed, then what is new, then small talk.
    fn approach(&mut self, p: &Player, who: &str) {
        if who == "corvin" && self.finale.is_there(&p.location) {
            let pages = CORVIN.iter().map(|s| s.to_string()).collect();
            return self.show(p, View::Talk { who: who.into(), pages, at: 0, then: Then::Corvin });
        }
        self.save_of(&p.uuid);
        let r = |i: &str| runs(&self.plugins, &self.gone, i);
        let Some(save) = self.saves.get(&p.uuid) else { return };
        // What was asked for.
        let bring: Vec<(String, Vec<(Items, u32)>)> = save.deliveries(&self.story, who, &r).into_iter().map(|(q, l)| (q.id.clone(), l.into_iter().map(|(i, n)| (i.clone(), n)).collect())).collect();
        for (id, items) in bring {
            if !take(p, &items) {
                continue;
            }
            let seen = Seen { p, plugins: &self.plugins, gone: &self.gone, pockets: OnceCell::new() };
            let Some(save) = self.saves.get_mut(&p.uuid) else { return };
            let news = save.deliver(&self.story, &id, &seen);
            self.dirty.insert(p.uuid.clone());
            p.play_sound("minecraft:entity.villager.yes");
            self.tell(p, news);
        }
        let Some(save) = self.saves.get(&p.uuid) else { return };
        // What is done.
        let ready = self.story.quests.iter().find(|q| q.ends == who && save.ready(q)).cloned();
        if let Some(q) = ready {
            self.end(p, &q);
            if !q.done.is_empty() {
                return self.show(p, View::Talk { who: who.into(), pages: q.done, at: 0, then: Then::More });
            }
        }
        // What somebody was sent to them for.
        let r = |i: &str| runs(&self.plugins, &self.gone, i);
        let Some(save) = self.saves.get(&p.uuid) else { return };
        let pages: Vec<String> = save.talks(&self.story, who, &r).iter().filter_map(|q| q.say.get(who)).flatten().cloned().collect();
        if !pages.is_empty() {
            self.note(p, &Event::Talked(who));
            return self.show(p, View::Talk { who: who.into(), pages, at: 0, then: Then::More });
        }
        self.pick(p, who, true);
    }

    /// What else they have to talk about. `first`: the conversation begins with it.
    fn pick(&mut self, p: &Player, who: &str, first: bool) {
        let r = |i: &str| self.runs(i);
        let Some(save) = self.saves.get(&p.uuid) else { return self.close(p) };
        let Some(person) = self.story.person(who) else { return self.close(p) };
        let offers: Vec<String> = save.offers(&self.story, who, today(), &r).iter().map(|q| q.id.clone()).collect();
        let talk = self.story.quests.iter().any(|q| q.ends == who && save.ready(q)) || !save.talks(&self.story, who, &r).is_empty();
        if talk {
            return self.approach(p, who);
        }
        let sells = !self.wares(save, person).is_empty();
        if !first && offers.is_empty() {
            return self.close(p);
        }
        // One thing of the story to say: they say it.
        if let [one] = &offers[..]
            && self.story.quest(one).is_some_and(Quest::main)
        {
            return self.offer(p, who, one);
        }
        if offers.is_empty() && !sells {
            return self.chat(p, who);
        }
        let mut picks: Vec<Pick> = offers.into_iter().map(Pick::Quest).collect();
        if sells {
            picks.push(Pick::Trade);
        }
        picks.push(Pick::Chat);
        picks.push(Pick::Bye);
        self.show(p, View::Ask { who: who.into(), picks });
    }

    fn offer(&mut self, p: &Player, who: &str, id: &str) {
        let Some(q) = self.story.quest(id) else { return };
        let pages = if q.offer.is_empty() { vec![q.about.clone()] } else { q.offer.clone() };
        self.show(p, View::Talk { who: who.into(), pages, at: 0, then: Then::Offer(id.into()) });
    }

    fn chat(&mut self, p: &Player, who: &str) {
        let (Some(save), Some(w)) = (self.saves.get(&p.uuid), self.story.person(who)) else { return };
        // The page is lost sometimes.
        let lacks = |id: &str| server::inventory(p.id).iter().flatten().all(|i| i.id != id);
        if who == "maren" && save.active.contains_key("finale") && !save.ready(self.story.quest("finale").expect("the finale")) && lacks(content::PAGE) {
            give(p, content::PAGE, 1);
            let pages = vec!["You lost it. Of course you did. Here, I made two. I made four, if you must know. I know you by now.".to_string()];
            return self.show(p, View::Talk { who: who.into(), pages, at: 0, then: Then::Close });
        }
        let during = self.story.quests.iter().filter(|q| q.giver == who && save.active.contains_key(&q.id) && !q.during.is_empty()).map(|q| q.during.clone()).next();
        let open: Vec<&str> = w.chat.iter().filter(|c| save.past(&c.after) && (c.until.is_empty() || !save.past(&c.until))).map(|c| c.say.as_str()).collect();
        // Mostly what is newest.
        let say = match during {
            Some(d) if self.fights.rng.chance(0.6) => d,
            _ if open.is_empty() => "...".into(),
            _ if self.fights.rng.chance(0.5) => open[open.len() - 1].to_string(),
            _ => self.fights.rng.pick(&open).map_or(String::new(), |s| s.to_string()),
        };
        self.show(p, View::Talk { who: who.into(), pages: vec![say], at: 0, then: Then::Close });
    }

    fn wares(&self, save: &Save, w: &Person) -> Vec<shop::Offer> {
        w.sells.iter().filter_map(|s| shop::read(s)).filter(|o| save.past(&o.after) && [&o.gives.0, &o.wants.0].iter().all(|i| self.runs(places::name_of_plugin(i)))).collect()
    }

    fn trade(&mut self, p: &Player, who: &str) {
        let (Some(save), Some(w)) = (self.saves.get(&p.uuid), self.story.person(who)) else { return };
        let offers: Vec<TradeOffer> = self.wares(save, w).iter().map(|o| TradeOffer::new(ItemStack::new(&o.wants.0, o.wants.1 as u8), ItemStack::new(&o.gives.0, o.gives.1 as u8))).collect();
        let name = w.name.clone();
        self.close(p);
        match p.open_trades(&name, &offers) {
            Ok(menu) => drop(self.shops.insert(menu)),
            Err(e) => log(LogLevel::Warn, &format!("{name} cannot trade: {e}")),
        }
    }

    fn pressed(&mut self, p: &Player, press: Press) {
        let Some(view) = self.views.get(&p.id).cloned() else { return };
        if press == Press::Closed {
            self.views.remove(&p.id);
            return;
        }
        match view {
            View::Talk { who, pages, at, then } => {
                let Press::Foot(k) = press else { return };
                if at + 1 < pages.len() {
                    return self.show(p, View::Talk { who, pages, at: at + 1, then });
                }
                match (then, k) {
                    (Then::Offer(q), 0) => {
                        self.close(p);
                        self.begin(p, &q);
                        // Whatever they want may be in the player's pockets already.
                        let r = |i: &str| runs(&self.plugins, &self.gone, i);
                        if self.saves.get(&p.uuid).is_some_and(|s| !s.talks(&self.story, &who, &r).is_empty()) {
                            self.approach(p, &who);
                        }
                    }
                    (Then::Offer(_), _) | (Then::Close, _) => self.close(p),
                    (Then::More, _) if who.is_empty() => self.show(p, View::Journal(Tab::Echoes)),
                    (Then::More, _) => self.pick(p, &who, false),
                    (Then::Corvin, k) => {
                        self.close(p);
                        self.settle_corvin(k == 0);
                    }
                }
            }
            View::Ask { who, picks } => {
                let Press::Card(k) = press else { return };
                match picks.get(k) {
                    Some(Pick::Quest(q)) => self.offer(p, &who, &q.clone()),
                    Some(Pick::Chat) => self.chat(p, &who),
                    Some(Pick::Trade) => self.trade(p, &who),
                    Some(Pick::Bye) | None => self.close(p),
                }
            }
            View::Journal(tab) => match press {
                Press::Tab(k) => {
                    if let Some((t, ..)) = TABS.get(k) {
                        self.show(p, View::Journal(*t));
                    }
                }
                Press::Card(k) if tab == Tab::Options => self.option(p, k),
                Press::Card(k) => {
                    let save = self.save_of(&p.uuid).clone();
                    let r = |i: &str| self.runs(i);
                    let eyes = Eyes { story: &self.story, save: &save, runs: &r, name: &p.name };
                    let to = screens::rows(&eyes, tab).into_iter().nth(k).and_then(|r| r.1);
                    self.show(p, to.unwrap_or(View::Journal(tab)));
                }
                _ => self.show(p, View::Journal(tab)),
            },
            View::Quest(id) => {
                let main = self.story.quest(&id).is_some_and(Quest::main);
                let tab = if main { Tab::Story } else { Tab::Side };
                match press {
                    Press::Foot(1) => {
                        let s = self.save_of(&p.uuid);
                        if s.active.contains_key(&id) {
                            s.tracked = Some(id.clone());
                        }
                        self.dirty.insert(p.uuid.clone());
                        self.show(p, View::Quest(id));
                    }
                    Press::Foot(2) if !main => {
                        let s = self.save_of(&p.uuid);
                        s.active.remove(&id);
                        s.tracked = s.tracked.take().filter(|t| *t != id);
                        self.dirty.insert(p.uuid.clone());
                        self.show(p, View::Journal(tab));
                    }
                    _ => self.show(p, View::Journal(tab)),
                }
            }
            View::Person(_) => self.show(p, View::Journal(Tab::People)),
            View::Name => {
                let Press::Foot(k) = press else { return };
                self.close(p);
                self.say_name(p, k);
            }
        }
    }

    fn option(&mut self, p: &Player, k: usize) {
        let now = server::current_tick();
        self.dirty.insert(p.uuid.clone());
        match screens::OPTIONS.get(k) {
            Some(&"board") => {
                let s = self.save_of(&p.uuid);
                s.no_board = !s.no_board;
            }
            Some(&"trail") => {
                let s = self.save_of(&p.uuid);
                s.no_trail = !s.no_trail;
            }
            Some(&"away") => {
                let s = self.save_of(&p.uuid);
                s.away = !s.away;
                p.clear_sidebar();
                self.boards.remove(&p.id);
            }
            Some(&"lantern") => {
                self.close(p);
                return self.lantern(p);
            }
            Some(&"home") => {
                self.close(p);
                let last = self.homes.get(&p.uuid).copied();
                let rest = last.map_or(0, |l| (l + HOME_REST * 20).saturating_sub(now) / 20);
                let fighting = self.hurt.get(&p.id).is_some_and(|t| now < t + 200) || self.finale.is_there(&p.location);
                if self.village.plaza().is_none() {
                    p.send_message("§7The Hearth is not there yet.");
                } else if fighting {
                    p.send_message("§7Not from a fight.");
                } else if rest > 0 {
                    p.send_message(&format!("§7The road is long. Try again in {} minutes.", rest.div_ceil(60)));
                } else {
                    self.homes.insert(p.uuid.clone(), now);
                    self.send_home(p);
                }
                return;
            }
            _ => {}
        }
        self.show(p, View::Journal(Tab::Options));
    }

    fn lantern(&mut self, p: &Player) {
        if !self.save_of(&p.uuid).is_done("wake") {
            return p.send_message("§7Maren will give you one. Follow the smoke.");
        }
        if server::inventory(p.id).iter().flatten().any(|i| i.id == content::LANTERN) {
            return p.send_message("§7You have it with you.");
        }
        give(p, content::LANTERN, 1);
    }

    // ---------- the end ----------

    fn there(&self) -> Vec<Player> {
        server::online_players().into_iter().filter(|p| self.finale.is_there(&p.location)).collect()
    }

    fn settle_corvin(&mut self, spare: bool) {
        let now = server::current_tick();
        let there = self.there();
        if self.finale.corvin().is_none() {
            return;
        }
        self.finale.answer(spare, &mut self.fights, there.len().max(1), now);
        for p in &there {
            if spare {
                self.chose(p, "spare");
                p.send_message("§7Corvin Ashe closes the book. §f'Lio,' §7he says. §f'Lio. Lio Ashe. She was four.' §7He puts the book into your hands, and stands aside.");
            } else {
                p.send_message("§7Corvin Ashe: §f'Then you will have to take it from me. I am sorry. I am so tired of being sorry.'");
            }
        }
    }

    fn chose(&mut self, p: &Player, what: &str) {
        if !self.save_of(&p.uuid).choices.contains_key("corvin") {
            self.note(p, &Event::Chose("corvin", what));
            if let Some(s) = self.saves.get(&p.uuid) {
                advancements::give(p, &self.story, s);
            }
        }
    }

    fn say_name(&mut self, p: &Player, k: usize) {
        let now = server::current_tick();
        let name = NAMES.get(k).copied().unwrap_or("");
        let there = self.there();
        for q in &there {
            q.send_message(&format!("§6{}: §e{name}.", p.name));
        }
        if !self.finale.named(k == TRUE_NAME, &mut self.fights, now) {
            for q in &there {
                q.send_message("§7It shakes its head, and gets up. §oI and L, on a door. S and E, on a kite.");
            }
            return;
        }
        for q in &there {
            self.cue(q, 20, Cue::Title("Ilse".into(), LAST.into()));
            self.cue(q, 30, Cue::Say("§7§oIt has a face. It had one all the time. It is seven years old, and it is late for supper.".into()));
            self.cue(q, 110, Cue::Say("§7§oSomewhere a woman you never met puts down a very heavy thing, and calls a name over a wall.".into()));
            self.cue(q, 190, Cue::Say("§7§oAnd all over the world people sit up, and look at their hands, and know whose they are.".into()));
            self.cue(q, 180, Cue::Sound("minecraft:block.bell.resonate", 1.2));
            if can_fight(q) || q.game_mode == GameMode::Creative {
                self.note(q, &Event::Won);
            }
        }
    }

    fn read_page(&mut self, p: &Player) {
        let ready = self.saves.get(&p.uuid).is_some_and(|s| s.active.contains_key("finale") || s.is_done("finale"));
        if !ready {
            return p.send_message("§7Your own handwriting. It is not time to read it yet.");
        }
        if p.location.dimension != Dimension::TheEnd {
            return p.send_message("§7Not here. Read it at the end of the world.");
        }
        let chosen = self.saves.get(&p.uuid).is_some_and(|s| s.choices.contains_key("corvin"));
        p.play_sound("minecraft:item.book.page_turn");
        if let Err(e) = self.finale.enter(p, chosen) {
            log(LogLevel::Error, &format!("the end cannot be opened: {e}"));
            p.send_message("§cThe page stays silent. Tell the server's owner to look at the log.");
        }
    }

    /// Somebody stands in the last place.
    fn arrived(&mut self, p: &Player) {
        self.cue(p, 20, Cue::Title("The Unwritten".into(), "Where names go".into()));
        if self.finale.corvin().is_some() {
            self.cue(p, 80, Cue::Say("§7§oA man sits on the steps with a very large book on his knees. He does not look up.".into()));
        }
    }

    /// Whether a block is not this player's to change.
    fn keeps_out(&self, p: &Player, at: &BlockPos) -> bool {
        let owner = p.game_mode == GameMode::Creative && p.has_permission(ADMIN);
        !owner && (self.finale.is_there(&at.center()) || self.config.village.protected && self.village.owns(at))
    }

    /// Whatever the story names and this server does not know.
    fn check(&self) -> String {
        let items: HashSet<String> = server::items().into_iter().map(|i| i.id).collect();
        let advancements: HashSet<String> = server::advancements().into_iter().map(|a| a.id).collect();
        let mut bad: Vec<String> = self.story.problems();
        let mut item = |at: &str, id: &str| {
            if !self.runs(places::name_of_plugin(id.trim_start_matches('#'))) {
                return;
            }
            let known = match (id.strip_prefix('#'), id.strip_suffix('*')) {
                (Some(tag), _) => items.iter().any(|i| tagged(i, tag)),
                (_, Some(start)) => items.iter().any(|i| i.starts_with(start)),
                _ => items.contains(id) || server::get_block_info(id).is_some(),
            };
            if !known {
                bad.push(format!("{at}: no item {id}"));
            }
        };
        for q in &self.story.quests {
            for r in q.reward.iter().chain(&q.gift) {
                if let Reward::Item(id, _) = r {
                    item(&q.id, id);
                }
            }
            for t in q.steps.iter().flatten() {
                if let Goal::Have(i, _) | Goal::Give(i, ..) | Goal::Craft(i, _) | Goal::Eat(i, _) | Goal::Place(i, _) | Goal::Break(i, _) = &t.goal {
                    i.0.iter().for_each(|i| item(&q.id, i));
                }
            }
        }
        for w in &self.story.people {
            for o in w.sells.iter().filter_map(|s| shop::read(s)) {
                item(&w.id, &o.gives.0);
                item(&w.id, &o.wants.0);
            }
        }
        for (q, t) in self.story.quests.iter().flat_map(|q| q.steps.iter().flatten().map(move |t| (q, t))) {
            if let Goal::Advancement(a) = &t.goal
                && self.runs(places::name_of_plugin(a))
                && !advancements.contains(a)
            {
                bad.push(format!("{}: no advancement {a}", q.id));
            }
        }
        for b in &bad {
            log(LogLevel::Warn, b);
        }
        format!("§7{} quests, {} things that this server does not know{}", self.story.quests.len(), bad.len(), if bad.is_empty() { "." } else { ": see the log." })
    }

    fn command(&mut self, sender: &CommandSender, args: &[String]) -> Result<String, String> {
        let me = match sender {
            CommandSender::Player(p) => Some(p.clone()),
            _ => None,
        };
        let who = |name: Option<&String>| match name {
            Some(n) => server::find_player(n).ok_or(format!("{n} is not here")),
            None => me.clone().ok_or_else(|| "say which player".to_string()),
        };
        let word = |i: usize| args.get(i).map(String::as_str);
        let admin = me.as_ref().is_none_or(|p| p.has_permission(ADMIN));
        match (word(0), &me) {
            (None | Some("journal"), Some(p)) => {
                self.show(p, View::Journal(Tab::Story));
                return Ok(String::new());
            }
            (Some("lantern"), Some(p)) => {
                self.lantern(p);
                return Ok(String::new());
            }
            (Some("begin"), Some(p)) => {
                let s = self.save_of(&p.uuid);
                s.away = false;
                s.welcomed = true;
                self.dirty.insert(p.uuid.clone());
                self.village.look_for_home(&self.config);
                return Ok("§6The story begins. §7If there is no Hearth yet, it takes a moment.".into());
            }
            _ if !admin => return Err("§7/saga: your journal. /saga lantern: a new lantern. /saga begin: begin the story.".into()),
            _ => {}
        }
        match word(0) {
            Some("reload") => {
                self.config = Config::load()?;
                self.story = Saga::read_story("/quests")?;
                self.fights.rules = self.config.fights.clone();
                self.look_round();
                Ok(format!("§aRead again: {} quests.", self.story.quests.len()))
            }
            Some("hearth") if word(1) == Some("here") => {
                let p = me.ok_or("only in the game")?;
                self.village.move_to(&p.location, word(2) == Some("anyway"))?;
                self.people.clear();
        self.smoke.clear();
                self.raise_stone();
                Ok("§aThe Hearth is here now. Its houses follow.".into())
            }
            Some("hearth") => match self.village.plaza() {
                Some(b) => Ok(format!("§7The Hearth is at {} {} {}. /saga hearth here puts it where you stand; the old one stays.", b.x, b.y, b.z)),
                None => Ok("§7The Hearth is not built yet.".into()),
            },
            Some("skip") => {
                let p = who(args.get(1))?;
                let id = self.saves.get(&p.uuid).and_then(|s| s.tracked.clone()).ok_or("they follow no quest")?;
                let q = self.story.quest(&id).cloned().ok_or("no such quest")?;
                self.end(&p, &q);
                Ok(format!("§a{} is done for {}.", q.title, p.name))
            }
            // Past whatever somebody is stuck at.
            Some("step") => {
                let p = who(args.get(1))?;
                let id = self.saves.get(&p.uuid).and_then(|s| s.tracked.clone()).ok_or("they follow no quest")?;
                let seen = Seen { p: &p, plugins: &self.plugins, gone: &self.gone, pockets: OnceCell::new() };
                let save = self.saves.get_mut(&p.uuid).ok_or("they are not here")?;
                if self.story.quest(&id).is_some_and(|q| save.ready(q)) {
                    return Err("the quest only has to be ended with somebody".into());
                }
                let news = save.deliver(&self.story, &id, &seen);
                self.dirty.insert(p.uuid.clone());
                self.tell(&p, news);
                Ok(format!("§a{} is one step further in {id}.", p.name))
            }
            Some("talk") => {
                let p = me.ok_or("only in the game")?;
                let w = word(1).ok_or("to whom?")?.to_string();
                self.approach(&p, &w);
                Ok(String::new())
            }
            Some("reset") => {
                let p = who(args.get(1))?;
                self.saves.insert(p.uuid.clone(), Save::default());
                self.dirty.insert(p.uuid.clone());
                self.boards.remove(&p.id);
                self.write_down();
                Ok(format!("§aThe story begins anew for {}.", p.name))
            }
            Some("goto") => {
                let id = word(1).ok_or("which quest?")?.to_string();
                let p = who(args.get(2))?;
                if self.story.quest(&id).is_none() {
                    return Err(format!("there is no quest {id}"));
                }
                // All that comes before it is done.
                let mut before = Vec::new();
                let mut open = vec![id.clone()];
                while let Some(q) = open.pop().and_then(|q| self.story.quest(&q)) {
                    for a in &q.after {
                        let a = a.strip_prefix("open:").unwrap_or(a).to_string();
                        if !before.contains(&a) {
                            before.push(a.clone());
                            open.push(a);
                        }
                    }
                }
                let s = self.save_of(&p.uuid);
                s.welcomed = true;
                s.active.clear();
                s.done.remove(&id);
                s.done.extend(before);
                s.tracked = None;
                self.begin(&p, &id);
                self.prepare(&p);
                Ok(format!("§a{} is at {id}.", p.name))
            }
            Some("where") => {
                let id = word(1).ok_or("which place?")?;
                let l = if id.contains(':') { self.places.at(id).map(|b| b.center()) } else { self.site_at(id) };
                match l {
                    Some(l) => Ok(format!("§7{id}: {} {} {} ({})", l.x as i32, l.y as i32, l.z as i32, l.dimension.id())),
                    None if self.gone.contains(id) => Ok(format!("§7{id}: this world has none")),
                    None => {
                        if id.contains(':') { self.places.want(id) } else { self.village.want_site(id) }
                        Ok(format!("§7{id}: not known yet, being looked for"))
                    }
                }
            }
            Some("check") => Ok(self.check()),
            Some("done") => {
                let p = who(args.get(1))?;
                Ok(serde_json::json!(self.save_of(&p.uuid).done).to_string())
            }
            Some("status") => {
                let p = who(args.get(1))?;
                let aim = self.aim(&p).map(|(l, name)| (l.map(|l| (l.dimension.id(), l.x as i32, l.y as i32, l.z as i32)), name));
                let s = self.save_of(&p.uuid);
                Ok(serde_json::json!({ "aim": aim, "done": s.done.len(), "active": s.active, "tracked": s.tracked, "choices": s.choices, "echoes": s.echoes.len() }).to_string())
            }
            _ => Err("§7/saga | lantern | begin | hearth [here] | where <place> | goto <quest> [player] | step [player] | skip [player] | talk <person> | reset [player] | status [player] | done [player] | check | reload".into()),
        }
    }
}

/// What Corvin says at the end.
const CORVIN: [&str; 4] = [
    "You came. I hoped that you would. I hoped that you would not. One gets used to hoping both, up here.",
    "I read it the whole book. Every name. And after each one it was a little quieter. I thought: when I reach the end, it will be quiet enough to hear her. That is what it promised me. Four thousand pages, and I cannot hear her.",
    "I had a daughter, {name}. I know that I did. There is a room in my house that I do not go into, and a line of marks on the door. I gave it her name first, you see. As a sign of good faith. I have been trying to remember it ever since.",
    "It is behind me. It is always behind me. Go through me, if you like. I would not blame you. Or... you were in my house. You read the marks. Do you know it? Do you know what she was called?",
];

fn dark() -> bool {
    (13500..22500).contains(&(server::time_of_day() % 24000))
}

fn compass(from: &Location, to: &Location) -> &'static str {
    let a = (to.x - from.x).atan2(-(to.z - from.z)).to_degrees().rem_euclid(360.0);
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][((a + 22.5) / 45.0) as usize % 8]
}

/// Takes all of these out of somebody's pockets, or none.
fn take(p: &Player, items: &[(Items, u32)]) -> bool {
    let pockets = server::inventory(p.id);
    let mut take: Vec<(String, u32)> = Vec::new();
    let mut left: Vec<(String, u32)> = pockets.iter().flatten().map(|i| (i.id.clone(), i.count as u32)).collect();
    for (what, n) in items {
        let mut n = *n;
        for (id, there) in left.iter_mut().filter(|(id, _)| what.holds(id, &tagged)) {
            let k = n.min(*there);
            *there -= k;
            n -= k;
            if k > 0 {
                take.push((id.clone(), k));
            }
        }
        if n > 0 {
            return false;
        }
    }
    for (id, n) in take {
        server::take_item(p.id, &id, n);
    }
    true
}

impl Plugin for Saga {
    fn content() -> Content {
        match Story::load() {
            Ok(story) => feats::content(content::content(), "saga", "minecraft:block/bookshelf", &advancements::all(&story)),
            Err(_) => content::content(), // `enable` says what is wrong with it.
        }
    }

    fn enable() -> Result<Saga, String> {
        let config = Config::load()?;
        let _ = std::fs::create_dir_all("/quests");
        let story = Saga::read_story("/quests")?;
        permission::declare(ADMIN, "Move the Hearth, set players' progress in the story, reload its settings", 2)?;
        Command::new("saga").alias("quests").alias("journal").description("Your journal of the story: The Long Quiet").usage("/saga [lantern|begin]").register()?;
        server::schedule(BEAT, BEAT);
        let rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        let mut saga = Saga {
            fights: Fights::new(config.fights.clone(), rng),
            config,
            story,
            saves: HashMap::new(),
            dirty: HashSet::new(),
            village: Village::load(),
            places: Places::load(),
            people: People::load(),
            smoke: Smoke::new(),
            panels: Panels::default(),
            views: HashMap::new(),
            finale: Finale::new(),
            beat: 0,
            plugins: HashSet::new(),
            gone: HashSet::new(),
            boards: HashMap::new(),
            marks: HashMap::new(),
            cues: Vec::new(),
            homes: HashMap::new(),
            hurt: HashMap::new(),
            spoke: HashMap::new(),
            shops: HashSet::new(),
        };
        saga.look_round();
        Ok(saga)
    }

    fn disable(&mut self) {
        self.write_down();
        self.fights.clear();
        self.finale.reset();
        self.people.clear();
        for p in self.boards.keys() {
            server::clear_sidebar(*p);
        }
    }

    fn on_join(&mut self, player: Player) -> Outcome {
        let begins = self.config.story.begins_by_itself;
        let fresh = storage::get(&format!("player/{}", player.uuid)).is_none();
        let s = self.save_of(&player.uuid);
        if fresh && !begins {
            s.away = true;
        }
        if let Some(s) = self.saves.get(&player.uuid) {
            advancements::give(&player, &self.story, s);
        }
        // Whoever left in the middle of the end comes back to the fire.
        if self.finale.is_there(&player.location) && self.finale.is_empty() {
            self.cue(&player, 20, Cue::Home);
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.write_down();
        self.saves.remove(&player.uuid);
        self.panels.forget(player.id);
        self.fights.quit(player.id);
        self.views.remove(&player.id);
        self.boards.remove(&player.id);
        self.marks.remove(&player.id);
        self.hurt.remove(&player.id);
        self.spoke.remove(&player.id);
        self.cues.retain(|c| c.1 != player.uuid);
        if self.plugins.contains("maps") {
            server::publish("maps:marker", &serde_json::json!({ "id": format!("quest-{}", player.uuid), "remove": true }).to_string());
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        let now = server::current_tick();
        let players = server::online_players();
        self.play_cues(now);
        for held in self.fights.beat(self.beat, now, &players) {
            for p in players.iter().filter(|p| held.fighters.contains(&p.uuid)) {
                self.note(p, &Event::Stood(&held.stand));
            }
        }
        for told in self.finale.beat(self.beat, now, &players, &mut self.fights) {
            if let Told::Shut(e) = &told {
                log(LogLevel::Error, &format!("the last place cannot be made: {e}"));
            }
            let there: Vec<&Player> = players.iter().filter(|p| self.finale.is_there(&p.location)).collect();
            for p in there {
                match &told {
                    Told::Came(id) if *id == p.id => self.arrived(p),
                    Told::Came(_) | Told::Shut(_) => {}
                    Told::Fought => {
                        self.chose(p, "fight");
                        p.send_message("§7Corvin Ashe: §f'Lio,' §7he says, very clearly. §f'There. There you are.' §7And then the book lies on the steps, and nobody is holding it.");
                    }
                    Told::Line(l) => p.send_message(l),
                    Told::Home => self.send_home(p),
                }
            }
        }
        self.blow(&players, now);
        if self.beat.is_multiple_of(SECOND) {
            self.second(&players, now);
        }
        Outcome::Allow
    }

    fn on_place_found(&mut self, request: u32, found: Option<FoundPlace>) -> Outcome {
        if let Some(home) = self.village.plaza().map(|b| b.middle()) {
            self.places.answer(request, found, &home, &self.config);
        }
        Outcome::Allow
    }

    fn on_command(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Outcome {
        let text = match self.command(&sender, &args) {
            Ok(t) => t,
            Err(e) if e.starts_with('§') => e,
            Err(e) => format!("§c{e}"),
        };
        if !text.is_empty() {
            match &sender {
                CommandSender::Player(p) => p.send_message(&text),
                _ => log(LogLevel::Info, &crate::goal::plain(&text)),
            }
        }
        Outcome::Allow
    }

    fn on_complete(&mut self, sender: CommandSender, _command: String, args: Vec<String>) -> Option<Vec<String>> {
        let admin = !matches!(&sender, CommandSender::Player(p) if !p.has_permission(ADMIN));
        let last = args.last().cloned().unwrap_or_default();
        let all: Vec<String> = match (args.len(), args.first().map(String::as_str)) {
            (0 | 1, _) if admin => ["journal", "lantern", "begin", "hearth", "where", "goto", "step", "skip", "talk", "reset", "status", "done", "check", "reload"].map(str::to_string).into(),
            (0 | 1, _) => ["journal", "lantern", "begin"].map(str::to_string).into(),
            (2, Some("goto")) if admin => self.story.quests.iter().map(|q| q.id.clone()).collect(),
            (2, Some("talk")) if admin => self.story.people.iter().map(|p| p.id.clone()).collect(),
            (2, Some("where")) if admin => self.story.sites.iter().map(|s| s.id.clone()).chain(self.places.known.keys().cloned()).collect(),
            (2, Some("hearth")) if admin => vec!["here".into()],
            _ if admin => server::online_players().into_iter().map(|p| p.name).collect(),
            _ => Vec::new(),
        };
        Some(all.into_iter().filter(|a| a.starts_with(&last)).collect())
    }

    // ---------- screens ----------

    fn on_form_response(&mut self, player: Player, form: u32, response: FormResponse) -> Outcome {
        if let Some(press) = self.panels.answered(&player, form, &response) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_menu_click(&mut self, player: Player, menu: u32, slot: u32, _click: MenuClick) -> Outcome {
        if let Some(press) = self.panels.clicked(&player, menu, slot) {
            self.pressed(&player, press);
        }
        Outcome::Cancel
    }

    fn on_menu_close(&mut self, player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        self.shops.remove(&menu);
        if let Some(press) = self.panels.closed(&player, menu) {
            self.pressed(&player, press);
        }
        Outcome::Allow
    }

    fn on_offer_taken(&mut self, player: Player, menu: u32, _offer: u32) -> Outcome {
        if self.shops.contains(&menu) {
            self.note(&player, &Event::Deed(Deed::Trade));
        }
        Outcome::Allow
    }

    // ---------- what players do ----------

    fn on_interact_entity(&mut self, player: Player, entity: Entity, _hand: Hand) -> Outcome {
        let now = server::current_tick();
        let talks = self.people.who(entity.id).map(str::to_string);
        let kneels = self.finale.kneels(entity.id);
        if talks.is_none() && !kneels {
            return Outcome::Allow;
        }
        if self.spoke.insert(player.id, now).is_some_and(|t| now < t + 6) {
            return Outcome::Cancel;
        }
        match talks {
            Some(who) => self.approach(&player, &who),
            None => self.show(&player, View::Name),
        }
        Outcome::Cancel
    }

    fn on_interact(&mut self, player: Player, hand: Hand, item: Option<ItemStack>, block: Option<BlockPos>) -> Outcome {
        if let Some(at) = block
            && hand == Hand::MainHand
        {
            let touched = self.village.kept.sites.iter().find(|(_, b)| b.dim() == at.dimension && b.spot("touch").is_some_and(|l| l.distance(&at.center()) < 2.6)).map(|(id, _)| id.clone());
            if let Some(id) = touched {
                let kind = self.village.kept.sites[&id].plan.clone();
                self.note(&player, &Event::Touched(&id));
                if kind == "bell" {
                    sound("minecraft:block.bell.use", at.center(), 2.0, 1.0);
                }
            }
            // The notice board is Tobin's.
            let board = self.village.plaza().and_then(|b| b.spot("board")).is_some_and(|l| l.distance(&at.center()) < 2.2);
            if board && server::get_block(at).contains("sign") {
                self.approach(&player, "tobin");
                return Outcome::Cancel;
            }
        }
        let Some(item) = item.filter(|_| hand == Hand::MainHand) else { return Outcome::Allow };
        match item.id.as_str() {
            content::PAGE => {
                self.read_page(&player);
                Outcome::Cancel
            }
            content::LANTERN if block.is_none() || !panels::answers_clicks(&server::get_block(block.unwrap_or(player.block_pos()))) => {
                self.show(&player, View::Journal(Tab::Story));
                Outcome::Cancel
            }
            content::RECKONING => {
                let mut book = Book::new("The Reckoning", "Maren");
                let name = player.name.clone();
                book.pages = vec![
                    "They came out of the dark with nothing, not even a name, and sat down at my fire. Everything after that is written here.".into(),
                    WORDS.iter().map(|w| w.1).collect::<Vec<_>>().join("\n"),
                    format!("{LAST}\n\n\nThe Keepers: nine, and\n{name}, the Tenth."),
                    "(The last page is empty. It is for whoever comes next.)".into(),
                ];
                let _ = player.show_book(&book);
                Outcome::Cancel
            }
            _ => Outcome::Allow,
        }
    }

    fn on_block_break(&mut self, player: Player, pos: BlockPos, block: String) -> Outcome {
        if self.keeps_out(&player, &pos) {
            player.send_action_bar("§7This belongs to the Hearth.");
            return Outcome::Cancel;
        }
        if self.village.watches(&pos) && !land::above_ground(land::short(&block)) {
            self.village.taken.touch(&pos);
        }
        self.note(&player, &Event::Break(id_of(&block)));
        Outcome::Allow
    }

    fn on_block_place(&mut self, player: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        if self.keeps_out(&player, &pos) {
            player.send_action_bar("§7This belongs to the Hearth.");
            return Outcome::Cancel;
        }
        if self.village.watches(&pos) {
            self.village.taken.touch(&pos);
        }
        self.note(&player, &Event::Place(id_of(&block)));
        Outcome::Allow
    }

    fn on_explode(&mut self, at: Location, power: f32, _source: Option<Entity>) -> ExplodeOutcome {
        let kept = self.config.village.protected && self.village.kept.houses.values().chain(self.village.kept.sites.values()).any(|b| b.holds(&at.block(), power as i32 * 2 + 2));
        if kept || self.finale.is_there(&at) { ExplodeOutcome::KeepBlocks } else { ExplodeOutcome::Allow }
    }

    fn on_craft(&mut self, player: Player, item: ItemStack, _recipe: String) -> Outcome {
        self.note(&player, &Event::Craft(&item.id, item.count as u32));
        Outcome::Allow
    }

    fn on_consume(&mut self, player: Player, item: ItemStack) -> Outcome {
        self.note(&player, &Event::Eat(&item.id));
        Outcome::Allow
    }

    fn on_fish(&mut self, player: Player, _at: Location, _item: ItemStack) -> FishOutcome {
        self.note(&player, &Event::Deed(Deed::Fish));
        FishOutcome::Allow
    }

    fn on_breed(&mut self, player: Option<Player>, _parent: Entity, _other: Entity, _child: Option<Entity>) -> Outcome {
        if let Some(p) = player {
            self.note(&p, &Event::Deed(Deed::Breed));
        }
        Outcome::Allow
    }

    fn on_tame(&mut self, player: Player, _entity: Entity) -> Outcome {
        self.note(&player, &Event::Deed(Deed::Tame));
        Outcome::Allow
    }

    fn on_enchant(&mut self, player: Player, _item: ItemStack, _levels: u32) -> Outcome {
        self.note(&player, &Event::Deed(Deed::Enchant));
        Outcome::Allow
    }

    fn on_trade(&mut self, player: Player, _trader: Entity, _item: ItemStack) -> Outcome {
        self.note(&player, &Event::Deed(Deed::Trade));
        Outcome::Allow
    }

    fn on_wake(&mut self, player: Player, _bed: BlockPos) -> Outcome {
        // Only a whole night counts.
        if server::time_of_day() % 24000 < 6000 {
            self.note(&player, &Event::Deed(Deed::Sleep));
        }
        Outcome::Allow
    }

    fn on_player_command(&mut self, player: Player, line: String) -> Outcome {
        let word = line.split_whitespace().next().unwrap_or("").rsplit(':').next().unwrap_or("").to_lowercase();
        self.note(&player, &Event::Run(&word));
        Outcome::Allow
    }

    fn on_advancement(&mut self, player: Player, advancement: String, _title: Option<String>) -> Outcome {
        if let Some((by, place)) = advancement.split_once(":found/") {
            self.note(&player, &Event::Found(&format!("{by}:{place}")));
        }
        Outcome::Allow
    }

    // ---------- fights ----------

    fn on_damage(&mut self, player: Player, _amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        if attacker.is_some() {
            self.hurt.insert(player.id, server::current_tick());
        }
        DamageOutcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        if self.people.who(entity.id).is_some() {
            return DamageOutcome::Cancel;
        }
        if let Some(by) = attacker {
            self.fights.hurt(entity.id, by);
        }
        match self.finale.may_hurt(&entity, amount) {
            Some(false) => DamageOutcome::Cancel,
            _ => DamageOutcome::Allow,
        }
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        let Some(by) = killer.and_then(server::get_player) else { return Outcome::Allow };
        for p in server::online_players() {
            if p.id == by.id || p.location.dimension == entity.location.dimension && p.location.distance(&entity.location) < TOGETHER && can_fight(&p) {
                self.note(&p, &Event::Kill(&entity.kind, entity.name.as_deref()));
            }
        }
        // The dead still have something with a name on it.
        let dead = crate::goal::Foe::Dead.is(&entity.kind, None);
        if dead && self.saves.get(&by.uuid).is_some_and(|s| s.past("open:graveyard")) && self.fights.rng.chance(0.3) {
            let _ = server::drop_item(&ItemStack::new(content::RIBBON, 1), entity.location.offset(0.0, 0.5, 0.0));
        }
        Outcome::Allow
    }

    fn on_entity_spawn(&mut self, entity: Entity) -> Outcome {
        let hostile = entity.max_health > 0.0 && self.config.village.safe && self.village.near(&entity.location, 48.0) && server::spawn_reason(entity.id).as_deref() == Some("natural") && MONSTERS.contains(&land::short(&entity.kind));
        if hostile { Outcome::Cancel } else { Outcome::Allow }
    }

    // ---------- other plugins ----------

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        match topic.as_str() {
            "maps:ready" => self.marks.clear(),
            "saga:quests" => match self.story.add(&payload) {
                Ok(n) => log(LogLevel::Info, &format!("{n} quests from {from}")),
                Err(e) => log(LogLevel::Warn, &format!("quests from {from}: {e}")),
            },
            "saga:did" => {
                let mut w = payload.split_whitespace();
                let (Some(who), Some(what)) = (w.next().and_then(server::player_by_uuid), w.next()) else { return Outcome::Allow };
                let n = w.next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(1.0).max(0.0) as u32;
                if what == "waystones:found" {
                    self.note(&who, &Event::Deed(Deed::Stone));
                }
                self.note(&who, &Event::Did(what, n));
            }
            _ => {}
        }
        Outcome::Allow
    }

    fn on_ask(&mut self, _from: String, question: String, details: String) -> Reply {
        let mut w = details.split_whitespace();
        match question.as_str() {
            // A boss that sleeps wakes for whoever has to beat it.
            "may_wake" => {
                let (Some(who), Some(foe)) = (w.next(), w.next()) else { return Reply::Answer("no".into()) };
                let r = |i: &str| self.runs(i);
                let wants = self.saves.get(who).is_some_and(|s| s.active.keys().any(|q| s.tasks(&self.story, q, &r).iter().any(|(t, have)| *have == 0 && matches!(&t.goal, Goal::Beat(b) if places::name_of(b) == foe))));
                Reply::Answer(if wants { "yes" } else { "no" }.into())
            }
            "chapter" => Reply::Answer(w.next().and_then(|u| self.saves.get(u)).map_or(0, |s| s.chapter(&self.story)).to_string()),
            "hearth" => Reply::Answer(self.village.plaza().map_or(String::new(), |b| format!("{} {} {} {}", b.dimension, b.x, b.y, b.z))),
            _ => Reply::Pass,
        }
    }
}

/// Monsters that stay away from the Hearth.
const MONSTERS: [&str; 16] = ["zombie", "zombie_villager", "husk", "drowned", "skeleton", "stray", "bogged", "parched", "spider", "cave_spider", "creeper", "enderman", "witch", "slime", "phantom", "pillager"];

fn id_of(block: &str) -> &str {
    block.split(['[', '{']).next().unwrap_or(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compass_is_right() {
        let o = Location::new(0.0, 0.0, 0.0);
        assert_eq!(compass(&o, &Location::new(0.0, 0.0, -9.0)), "north");
        assert_eq!(compass(&o, &Location::new(9.0, 0.0, 9.0)), "south-east");
        assert_eq!(compass(&o, &Location::new(-9.0, 0.0, 0.0)), "west");
    }
}
