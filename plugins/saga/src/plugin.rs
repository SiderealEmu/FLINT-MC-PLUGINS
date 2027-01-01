//! What happens on the server, handed to the story, and what the story wants of the server.

use crate::advancements;
use crate::calm::{self, Calm};
use crate::config::Config;
use crate::content;
use crate::doors::Doors;
use crate::echoes::Echoes;
use crate::fights::{Fights, can_fight, particles, sound};
use crate::guard::Guards;
use crate::homes::{self, Room};
use crate::finale::{Finale, LAST, Told, WORDS};
use crate::goal::{Deed, Goal, Items, Task};
use crate::land::{self, beside, flat};
use crate::people::{People, Wish};
use crate::places::{self, Found, Places};
use crate::progress::{Event, News, Save, World};
use crate::rng::Rng;
use crate::screens::{self, Eyes, NAMES, Pick, TABS, TRUE_NAME, Tab, Then, View, words};
use crate::shop;
use crate::shows::{self, Shows, Wanted};
use crate::sky::{self, Sky};
use crate::smoke::Smoke;
use crate::story::{Person, Post, Quest, Reward, Show, Story};
use crate::village::{Stands, Village};
use crate::works::{HOUSES, House};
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

/// The quest in which a player builds a house of their own.
const OWN_HOUSE: &str = "own_house";

/// The Long Verse is a lullaby, and one hears it: the ten lines, in half tones over the lowest
/// note. Each goes long, short, short.
const TUNE: [[i32; 10]; 10] = {
    const A: [i32; 10] = [7, 9, 7, 4, 5, 4, 2, 4, 2, 0];
    const B: [i32; 10] = [7, 9, 7, 4, 5, 7, 9, 7, 5, 4];
    const C: [i32; 10] = [9, 11, 9, 7, 9, 7, 5, 7, 5, 2];
    const D: [i32; 10] = [9, 11, 9, 7, 9, 11, 12, 11, 9, 7];
    [A, B, A, B, C, D, C, D, A, [12, 11, 9, 7, 9, 7, 4, 2, -1, 0]]
};
/// How long a line of it takes, in ticks.
const LINE: u64 = 66;

/// Something shown or said a little later.
enum Cue {
    Title(String, String),
    Say(String),
    Sound(&'static str, f32),
    /// The same from somewhere behind them.
    Far(&'static str, f32),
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
    shows: Shows,
    echoes: Echoes,
    /// Where each player's people stood when it was last looked: who is somewhere new walks there.
    stood: HashMap<(String, String), Option<(i32, i32, i32)>>,
    /// The dead who have been dressed.
    dressed: HashSet<i32>,
    panels: Panels,
    views: HashMap<i32, View>,
    fights: Fights,
    guards: Guards,
    /// How dangerous the land is.
    calm: Calm,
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
    /// When they last lent a hand.
    hands: HashMap<i32, u64>,
    /// When they last talked: a click comes for each hand.
    spoke: HashMap<i32, u64>,
    shops: HashSet<u32>,
    doors: Doors,
    /// What of the story's things the dead get back.
    kept: HashMap<String, HashSet<&'static str>>,
    sky: Sky,
    /// What is round each player who is at home and whose quest asks for it.
    rooms: HashMap<String, Room>,
    /// Where each player's map shows their house.
    housed: HashMap<i32, Option<(i32, i32, i32)>>,
    /// Where each player who has no plot yet could have one: the next try, and the best so far.
    hints: HashMap<String, (usize, Option<(Location, f64)>)>,
}

/// A player as the rules see them.
struct Seen<'a> {
    p: &'a Player,
    plugins: &'a HashSet<String>,
    gone: &'a HashSet<String>,
    village: &'a Village,
    sky: &'a Sky,
    pockets: OnceCell<Vec<Option<ItemStack>>>,
    room: Option<&'a Room>,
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
    fn season(&self) -> Option<String> {
        self.sky.season.clone()
    }
    fn weather(&self) -> Vec<String> {
        let open = server::light(self.p.block_pos().offset(0, 1, 0)).is_some_and(|l| l.sky >= 12);
        if open { self.sky.over(&self.p.location) } else { Vec::new() }
    }
    fn spies(&self, site: &str) -> bool {
        server::item_in_use(self.p.id).is_some_and(|u| u.item.id == "minecraft:spyglass")
            && self.village.kept.sites.get(site).is_some_and(|b| sky::aims(&self.p.location.offset(0.0, 1.6, 0.0), &b.middle()))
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
    fn built(&self, house: &str, part: u32) -> u32 {
        self.village.built(house, part as usize)
    }
    fn plot(&self) -> bool {
        self.village.home_of(&self.p.uuid).is_some()
    }
    fn home(&self, what: &str) -> bool {
        self.room.is_some_and(|r| r.has.contains(what))
    }
}

fn today() -> u64 {
    server::game_time() / 24000
}

/// Whether a point is in one of these places of the world, as the game has them. `#..` is a family of places.
fn inside(at: &Location, ids: &[&str]) -> bool {
    let here: Vec<String> = server::structures_at(at.block()).into_iter().filter(|s| s.in_piece).map(|s| s.id).collect();
    if here.iter().any(|h| ids.contains(&h.as_str())) {
        return true;
    }
    // (Hardly ever is anybody in a place.)
    !here.is_empty() && ids.iter().filter(|i| i.starts_with('#')).any(|tag| in_family(at, &here, tag))
}

/// The same for a family of places, which only a command knows. That makes land that ticks on several cores wait
/// for each other, and somebody may live in a village, so what is learned of a place is kept.
fn in_family(at: &Location, here: &[String], tag: &str) -> bool {
    thread_local!(static KNOWN: std::cell::RefCell<HashMap<(String, String), bool>> = Default::default());
    let of = |h: &String| (h.clone(), tag.to_string());
    let known: Vec<Option<bool>> = KNOWN.with_borrow(|k| here.iter().map(|h| k.get(&of(h)).copied()).collect());
    if known.contains(&Some(true)) || known.iter().all(Option::is_some) {
        return known.contains(&Some(true));
    }
    let ask = format!(
        "execute in {} positioned {:.1} {:.1} {:.1} if predicate {{type:\"minecraft:location_check\",predicate:{{structures:[\"{tag}\"]}}}}",
        at.dimension.id(),
        at.x,
        at.y,
        at.z,
    );
    let there = server::run_command(&ask).iter().any(|l| l.contains("passed"));
    // (Of two places in one it does not say which.)
    if let [one] = here {
        KNOWN.with_borrow_mut(|k| k.insert(of(one), there));
    }
    there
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
        self.village.save_placed();
        if self.village.at_work() {
            self.village.save();
        }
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
        self.gone = self.lacking();
        self.sky.without(|p| self.plugins.contains(p));
    }

    /// The places this world does not have, and the parts of houses nobody has to bring anything
    /// for any more.
    fn lacking(&self) -> HashSet<String> {
        let mut gone = self.places.gone();
        gone.extend(self.village.paid());
        gone
    }

    fn runs(&self, id: &str) -> bool {
        runs(&self.plugins, &self.gone, id)
    }

    /// Something happened to a player.
    fn note(&mut self, p: &Player, event: &Event) {
        self.save_of(&p.uuid);
        let Some(save) = self.saves.get_mut(&p.uuid).filter(|s| !s.active.is_empty() || matches!(event, Event::Chose(..))) else { return };
        let seen = Seen { p, plugins: &self.plugins, gone: &self.gone, village: &self.village, sky: &self.sky, pockets: OnceCell::new(), room: self.rooms.get(&p.uuid) };
        let news = save.note(&self.story, event, &seen);
        if !news.is_empty() || matches!(event, Event::Chose(..)) {
            self.dirty.insert(p.uuid.clone());
            self.tell(p, news);
        }
    }

    fn begin(&mut self, p: &Player, id: &str) {
        let Some(q) = self.story.quest(id).cloned() else { return };
        self.save_of(&p.uuid);
        let seen = Seen { p, plugins: &self.plugins, gone: &self.gone, village: &self.village, sky: &self.sky, pockets: OnceCell::new(), room: self.rooms.get(&p.uuid) };
        let Some(save) = self.saves.get_mut(&p.uuid) else { return };
        let before = save.chapter(&self.story);
        let news = save.begin(&self.story, id, &seen);
        self.dirty.insert(p.uuid.clone());
        self.reward(p, &q.gift);
        let icon = if q.main() { content::LANTERN } else { "minecraft:writable_book" };
        let _ = p.show_toast(&Toast::new(&format!("§6{}", q.title)).message(if q.main() { "Main Quest Started" } else { "New Quest Started" }).icon(icon));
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
        // Several steps at once, as when others have done them, are told as one.
        let last = news.iter().rposition(|n| matches!(n, News::Next(_)));
        for (i, n) in news.into_iter().enumerate() {
            match n {
                News::Next(_) if last != Some(i) => {}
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
                    let _ = p.show_toast(&Toast::new(&format!("§6{title}")).message("Quest Updated").icon(content::LANTERN));
                    self.voice(p, &voice);
                }
                News::Ready(id) => {
                    let Some(q) = self.story.quest(&id).cloned() else { continue };
                    let who = self.story.person(&q.ends).map_or("", |w| w.name.as_str());
                    let _ = p.show_toast(&Toast::new(&format!("§a{}", q.title)).message(&format!("Return to {who}")).icon(content::LANTERN));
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
            // `~2 words`: with the first two lines of the tune.
            let (tune, l) = l.strip_prefix('~').and_then(|l| l.split_once(' ')).map_or((0, l.as_str()), |(n, l)| (n.parse().unwrap_or(0), l));
            for k in 0..tune.min(TUNE.len()) {
                self.sing(p, k, 20 + i as u64 * 90 + k as u64 * LINE);
            }
            self.cue(p, 20 + i as u64 * 90, Cue::Say(format!("§7§o{}", words(l, &p.name))));
        }
    }

    /// A line of the tune.
    fn sing(&mut self, p: &Player, line: usize, wait: u64) {
        let mut at = wait;
        for (i, n) in TUNE[line].iter().enumerate() {
            let pitch = 2f32.powf((n - 6) as f32 / 12.0);
            self.cue(p, at, Cue::Sound("minecraft:block.note_block.chime", pitch));
            if i % 3 == 0 {
                self.cue(p, at, Cue::Sound("minecraft:block.note_block.harp", pitch / 2f32.powf(if *n > 6 { 1.0 } else { 0.0 })));
            }
            at += if i % 3 == 0 { 8 } else { 4 };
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
        let _ = p.show_toast(&Toast::new(&format!("§a{}", q.title)).message("Quest Complete").icon("minecraft:emerald"));
        if !given.is_empty() {
            p.send_message(&format!("§6{} §7completed! Rewards: §f{}", q.title, given.join("§7, §f")));
        }
        server::play_sound("minecraft:ui.toast.challenge_complete", p.location, 0.7, 1.0, Some(p.id));
        self.scene(p, &q.end_scene, q);
        if q.id == OWN_HOUSE {
            self.village.move_in(&p.uuid);
            server::take_item(p.id, content::STAKES, 1);
        }
        for h in HOUSES.iter().filter(|h| h.after == q.id) {
            self.want_house(h);
        }
        self.write_down();
        self.boards.remove(&p.id);
    }

    /// A house belongs to the village from now on: its plot, or all of it where it was built before
    /// this land was the Hearth's.
    fn want_house(&mut self, h: &House) {
        let whole = self.saves.values().any(|s| s.is_done(h.quest));
        self.village.want_house(h, whole);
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
            self.cue(p, 60, Cue::Title(word.into(), format!("Word {k} of 9")));
            self.cue(p, 60, Cue::Sound("minecraft:block.bell.resonate", 1.0));
            self.cue(p, 80, Cue::Say(format!("§6{line}.")));
            self.sing(p, k - 1, 90);
            return;
        }
        match key {
            "wake" => {
                p.add_effect("minecraft:darkness", 6, 0);
                p.add_effect("minecraft:slowness", 5, 1);
                self.cue(p, 30, Cue::Sound("minecraft:block.bell.resonate", 0.6));
                self.cue(p, 60, Cue::Title("The Long Quiet".into(), "You wake up somewhere unfamiliar".into()));
                for (i, l) in ["Your head aches. Nothing around you looks familiar.", "You try to recall your own name, but your mind is blank.", "Smoke drifts overhead. Someone has a fire going. Follow it against the wind."].iter().enumerate() {
                    self.cue(p, 100 + i as u64 * 80, Cue::Say(format!("§7§o{l}")));
                }
            }
            "chapter" => {
                let title = self.story.chapters.get(q.chapter.max(1) as usize - 1).map_or(String::new(), |c| c.title.clone());
                self.cue(p, 60, Cue::Title(title, format!("Chapter {} Complete", q.chapter)));
                self.cue(p, 60, Cue::Sound("minecraft:block.beacon.activate", 1.0));
            }
            "flight" => {
                self.cue(p, 40, Cue::Title("Airborne".into(), "The road leads skyward".into()));
                self.cue(p, 40, Cue::Sound("minecraft:item.elytra.flying", 1.0));
            }
            "dawn" => {
                self.cue(p, 40, Cue::Title("Dawn".into(), "Every name remains in the book".into()));
                self.cue(p, 40, Cue::Sound("minecraft:block.bell.resonate", 1.3));
            }
            "epilogue" => {
                let mut at = 80;
                for (k, (word, line)) in WORDS.into_iter().enumerate() {
                    self.cue(p, at, Cue::Say(format!("§6{word}. §e{line}")));
                    self.sing(p, k, at);
                    at += LINE;
                }
                self.sing(p, 9, at);
                self.cue(p, at, Cue::Say(format!("§6Ilse. §e{LAST}.")));
                self.cue(p, at + 60, Cue::Title("The Long Quiet".into(), "The end. The last page is blank, for whoever comes next.".into()));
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
                Cue::Far(id, pitch) => server::play_sound(id, p.location.offset(-p.location.direction().x * 13.0, 3.0, -p.location.direction().z * 13.0), 1.0, pitch, Some(p.id)),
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
            Some("hearth" | "site") => self.village.spot(at, who).map(|l| shows::put(&l, post.shift[0], post.shift[1], post.shift[2])),
            _ => self.people.spots.get(&format!("{at}/{who}")).copied(),
        }
    }

    fn has(&self, s: &Show) -> bool {
        s.needs.is_empty() || self.runs(&s.needs)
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

    /// Where the followed quest leads now, and what is there. No place: words that help. What is in
    /// another dimension is reached by the portal the player knows.
    fn aim(&self, p: &Player) -> Option<(Option<Location>, String)> {
        let here = p.location.dimension;
        if self.finale.is_there(&p.location) {
            return None;
        }
        let (at, name) = self.goes(p)?;
        match at {
            Some(l) if l.dimension != here => match self.door(p, l.dimension) {
                Some(d) => Some((Some(d), format!("{name} (via portal)"))),
                None => Some((at, name)),
            },
            _ => Some((at, name)),
        }
    }

    /// The way from here to another dimension.
    fn door(&self, p: &Player, to: Dimension) -> Option<Location> {
        let here = p.location.dimension;
        let hall = || (here == Dimension::Overworld && to == Dimension::TheEnd).then(|| self.places.at("minecraft:stronghold")).flatten().map(|b| b.center());
        self.doors.from(&p.uuid, here, to).or_else(hall)
    }

    /// Where the followed quest leads, whatever dimension that is in.
    fn goes(&self, p: &Player) -> Option<(Option<Location>, String)> {
        let save = self.saves.get(&p.uuid)?;
        let r = |i: &str| self.runs(i);
        let to_person = |who: &str| {
            let w = self.story.person(who)?;
            Some((self.person_at(save, w), w.name.clone()))
        };
        let home = || self.village.plaza().map(|b| (Some(b.middle()), "The Hearth".to_string()));
        let Some(id) = save.tracked.as_ref().filter(|t| save.active.contains_key(*t)) else {
            return match self.story.quests.iter().find(|q| save.leads(&self.story, q, &r)) {
                Some(q) => to_person(&q.giver),
                None => home().filter(|_| !save.active.is_empty() || save.lost),
            };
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
                Goal::Build(h, _) if !full => Some((self.village.spot(&format!("hearth:{h}"), ""), "Construction site".into())),
                Goal::Plot if !full => Some((self.hints.get(&p.uuid).and_then(|h| h.1).map(|h| h.0), "A good spot for a house".into())),
                Goal::Home(_) if !full => self.village.home_of(&p.uuid).map(|(_, h)| (Some(h.middle()), "Your plot".into())),
                Goal::Go(s, _) if !full => Some((self.site_at(s), self.story.site(s).map_or("The Hearth".into(), |s| s.name.clone()))),
                Goal::Touch(s) if !full => {
                    let b = self.village.kept.sites.get(s);
                    Some((b.and_then(|b| b.spot("touch")), self.story.site(s).map_or(String::new(), |s| s.name.clone())))
                }
                Goal::Stand(s) if !full && self.story.stand(s).is_some_and(|s| s.at != "here") => Some((self.stand_at(s, p), self.story.stand(s).map_or(String::new(), |s| s.name.clone()))),
                Goal::Weather(kinds) if !full => self.sky.nearest(&p.location, kinds).map(|l| (Some(l), "Storm".into())),
                Goal::Dimension(d) if !full => Dimension::named(d).filter(|d| *d != p.location.dimension).and_then(|d| self.door(p, d)).map(|l| (Some(l), "Portal".into())),
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        // Nothing of it is in one place, as wood is not. Then the way back is what one may need:
        // to whoever waits for it, or else to the fire. What nothing waits for does not hold up the story.
        if q.aside
            && let Some(next) = self.story.quests.iter().find(|q| save.leads(&self.story, q, &r))
        {
            return to_person(&next.giver);
        }
        to_person(&q.ends).filter(|a| a.0.is_some()).or_else(home)
    }

    /// Whether somebody is at a place whose middle is known. (The world does not know what
    /// Saga had built.)
    fn by(&self, id: &str, p: &Player) -> bool {
        let deep = || server::highest_block(p.location.dimension, p.block_pos().x, p.block_pos().z).is_some_and(|top| p.location.y < top as f64 - 6.0);
        self.places.at(id).is_some_and(|b| flat(&b.center(), &p.location) < 18.0) && (!places::under(id) || deep())
    }

    /// Has whatever the story needs soon looked for or built.
    fn prepare(&mut self, p: &Player) {
        let Some(save) = self.saves.get(&p.uuid) else { return };
        // Houses that were there before one had to build them, or for which there is no land.
        let r = |i: &str| self.runs(i);
        let past = |id: &str| self.story.quests.iter().any(|q| q.after.iter().any(|a| a == id) && save.past(&format!("open:{}", q.id)));
        let over: Vec<&str> = HOUSES.iter().filter(|h| self.story.quest(h.quest).is_some_and(|q| save.may_begin(q, &r)) && (self.village.is_homeless(h.name) || past(h.quest))).map(|h| h.quest).collect();
        if !over.is_empty() {
            for q in over {
                self.pass(p, q);
            }
            return;
        }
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
        let done: Vec<&House> = HOUSES.iter().filter(|h| save.is_done(h.after)).collect();
        for h in done {
            self.want_house(h);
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
        self.look_home(p, second);
        let Some(save) = self.saves.get_mut(&p.uuid) else { return };
        save.follow(&self.story);
        let seen = Seen { p, plugins: &self.plugins, gone: &self.gone, village: &self.village, sky: &self.sky, pockets: OnceCell::new(), room: self.rooms.get(&p.uuid) };
        let before = (save.active.clone(), save.biomes.len());
        let news = save.look(&self.story, &seen);
        if (&before.0, before.1) != (&save.active, save.biomes.len()) {
            self.dirty.insert(p.uuid.clone());
        }
        if !news.is_empty() {
            self.tell(p, news);
        }
        if self.village.near(&p.location, 24.0)
            && let Some(s) = self.saves.get_mut(&p.uuid).filter(|s| s.lost)
        {
            s.lost = false;
            self.dirty.insert(p.uuid.clone());
        }
        self.doors.look(p);
        self.arrive(p, second, now);
        if (second + p.id as u64).is_multiple_of(5) {
            self.prepare(p);
        }
        self.guide(p, second);
        self.mark_home(p);
    }

    /// What somebody needs who is about to have a house of their own.
    fn look_home(&mut self, p: &Player, second: u64) {
        let asks = |is: fn(&Goal) -> bool| self.saves.get(&p.uuid).and_then(|s| Some((s.active.get(OWN_HOUSE)?, self.story.quest(OWN_HOUSE)?))).is_some_and(|(a, q)| q.steps.get(a.stage).is_some_and(|s| s.iter().any(|t| is(&t.goal))));
        let (plot, home) = (asks(|g| *g == Goal::Plot), asks(|g| matches!(g, Goal::Home(_))));
        if plot {
            self.hint(p);
        } else {
            self.hints.remove(&p.uuid);
        }
        if !home {
            self.rooms.remove(&p.uuid);
        } else if second.is_multiple_of(2) {
            match self.village.room_of(p) {
                Some(r) => {
                    // Under a roof that is not whole yet one is told where the wind comes in.
                    let at = p.block_pos();
                    let roof = server::highest_block(at.dimension, at.x, at.z).is_some_and(|top| top > at.y + 1);
                    if let Some(gap) = r.gap.filter(|_| roof) {
                        p.send_action_bar("§eThere's still a gap in your walls or roof. §7Look for the sparkles");
                        let _ = server::spawn_particle("minecraft:happy_villager", gap.center(), 6, Vec3::new(0.25, 0.25, 0.25), 0.0, Some(p.id));
                    }
                    self.rooms.insert(p.uuid.clone(), r);
                }
                None => drop(self.rooms.remove(&p.uuid)),
            }
        }
        // With the stakes in hand one sees where the plot would be.
        if p.held_item.as_ref().is_some_and(|i| i.id == content::STAKES) && self.village.plaza().is_some() {
            let at = p.block_pos().offset(0, -1, 0);
            if let Some((_, h)) = self.village.home_of(&p.uuid).filter(|(_, h)| h.covers(at.x, at.z, homes::HALF)) {
                h.outline(p);
                if !home {
                    p.send_action_bar("§aYour plot. §7Tap the ground somewhere else to move it");
                }
            } else if self.village.home_at(&at).is_some() {
                p.send_action_bar("§eTap the ground to ask whether you can live here too");
            } else if let Some(why) = self.village.no_home(&p.uuid, &at) {
                p.send_action_bar(&format!("§7{why}"));
            } else {
                homes::Home { x: at.x, y: at.y, z: at.z, ..Default::default() }.outline(p);
                p.send_action_bar("§aTap the ground to set your stakes here");
            }
        }
    }

    /// Looks for good ground for somebody's house, one spot a second.
    fn hint(&mut self, p: &Player) {
        const SPOTS: usize = 36;
        let Some(fire) = self.village.plaza().map(|b| b.middle()) else { return };
        let (n, best) = self.hints.entry(p.uuid.clone()).or_insert((0, None));
        if best.is_some_and(|b| b.1 < 3.0) || *n >= SPOTS {
            return;
        }
        // (Not all begin at the same side.)
        let k = *n + p.id as usize % 9;
        let a = (k % 9) as f64 / 9.0 * std::f64::consts::TAU;
        let l = fire.offset(a.sin() * (52.0 + (*n / 9) as f64 * 9.0), 0.0, a.cos() * (52.0 + (*n / 9) as f64 * 9.0));
        let at = l.block();
        if !server::is_loaded(at) {
            return;
        }
        *n += 1;
        if self.village.no_home(&p.uuid, &at).is_none()
            && !self.village.taken.touched(at.x, at.z, homes::HALF)
            && let Some((y, bad)) = land::judge(&land::Survey::default(), at.dimension, at.x, at.z, homes::HALF)
            && best.is_none_or(|b| bad < b.1)
        {
            *best = Some((Location { y: y as f64 + 1.0, ..at.center() }, bad));
        }
    }

    /// Somebody uses their stakes on the ground.
    fn stake(&mut self, p: &Player, at: &BlockPos) {
        if !self.saves.get(&p.uuid).is_some_and(|s| s.past(&format!("open:{OWN_HOUSE}"))) {
            return p.send_message("§7Ask Maren about a place of your own first.");
        }
        if let Some((owner, h)) = self.village.home_at(at).filter(|(w, _)| **w != p.uuid) {
            let (owner, name) = (owner.clone(), h.name.clone());
            if h.with.iter().any(|w| w.0 == p.uuid) {
                return p.send_message(&format!("§7You already live here with {name}."));
            }
            let Some(o) = server::player_by_uuid(&owner) else { return p.send_message(&format!("§7This is {name}'s plot, and they aren't here to ask.")) };
            p.send_message(&format!("§7You ask {name} whether you can live here too."));
            return self.show(&o, View::Share(p.uuid.clone(), p.name.clone()));
        }
        if let Some(why) = self.village.no_home(&p.uuid, at) {
            return p.send_action_bar(&format!("§c{why}"));
        }
        self.village.settle_home(&p.uuid, &p.name, at);
        self.homed(&p.uuid);
        sound("minecraft:block.wood.place", at.center(), 1.0, 0.8);
        p.send_message("§6This plot is yours. §7Only you can build here. Tap the ground somewhere else with your stakes if you change your mind.");
    }

    /// Somebody's plot is new: their map has to show it.
    fn homed(&mut self, uuid: &str) {
        self.rooms.remove(uuid);
        if let Some(p) = server::player_by_uuid(uuid) {
            self.housed.remove(&p.id);
        }
    }

    /// The player's own house on their map.
    fn mark_home(&mut self, p: &Player) {
        if !self.plugins.contains("maps") {
            return;
        }
        let at = self.village.home_of(&p.uuid).map(|(_, h)| (h.x, h.y, h.z));
        if self.housed.get(&p.id) == Some(&at) {
            return;
        }
        let id = format!("home-{}", p.uuid);
        let body = match at {
            Some((x, y, z)) => serde_json::json!({ "id": id, "for": p.uuid, "name": "Your house", "world": "overworld", "x": x, "y": y + 1, "z": z, "icon": "house", "color": "green" }),
            None => serde_json::json!({ "id": id, "remove": true }),
        };
        // (Who has none and had none needs no word.)
        if at.is_some() || self.housed.contains_key(&p.id) {
            server::publish("maps:marker", &body.to_string());
        }
        self.housed.insert(p.id, at);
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
            let near = self.by(&id, p);
            if near || second.is_multiple_of(3) && inside(&p.location, &[&places::structure(&id)]) {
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
        let Some(echo) = self.story.echoes.get(id).cloned() else { return };
        let all = self.story.echoes.keys().filter(|k| self.runs(places::name_of_plugin(k))).count();
        let Some(save) = self.saves.get_mut(&p.uuid) else { return };
        if !save.echoes.insert(id.into()) {
            return;
        }
        let n = save.echoes.len();
        advancements::give(p, &self.story, save);
        self.dirty.insert(p.uuid.clone());
        p.send_message(&format!("§6Echo §7({n}/{all}) §e{}§7: §f§o{line}", screens::title_of(id), line = echo.line));
        self.echoes.begin(p, &echo);
        server::play_sound("minecraft:block.amethyst_block.resonate", p.location, 1.0, 0.7, Some(p.id));
        particles("minecraft:end_rod", p.location.offset(0.0, 1.4, 0.0), 14, 0.8, 0.02);
    }

    /// The board at the side, the light trail, and the mark on the map.
    fn guide(&mut self, p: &Player, second: u64) {
        let aim = self.aim(p);
        let Some(save) = self.saves.get(&p.uuid) else { return };
        // Before the first talk the smoke leads, and no number.
        let smoke = save.active.contains_key("wake");
        let here = aim.as_ref().and_then(|a| a.0).filter(|l| l.dimension == p.location.dimension);
        let away = here.map(|l| flat(&l, &p.location));
        let lantern = p.held_item.as_ref().is_some_and(|i| i.id == content::LANTERN);
        let there = |l: &Location| match l.dimension {
            Dimension::Overworld => "in the Overworld",
            Dimension::Nether => "in the Nether",
            Dimension::TheEnd => "in the End",
            _ => "in another dimension",
        };
        let whereto = match (&aim, away) {
            (Some((_, name)), Some(d)) => Some(format!("§b{name} §7({} blocks {})", d as i32, here.map_or("", |l| compass(&p.location, &l)))),
            (Some((Some(l), name)), None) => Some(format!("§b{name} §7({})", there(l))),
            (Some((None, name)), None) => Some(format!("§b{name} §7(locating...)")),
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
                    Some(d) if d < 5.0 => "§bNearby".into(),
                    Some(d) => format!("§b{} blocks {}", (d as i32 / 5) * 5, here.map_or("", |l| compass(&p.location, &l))),
                    None => w.clone(),
                };
                // Where the quest itself does not say whose way that is.
                let mut way = Vec::new();
                if let Some((Some(_), name)) = aim.as_ref().filter(|a| away.is_some_and(|d| d >= 5.0) && lines.iter().all(|l| !l.contains(&a.1))) {
                    way.extend(screens::cut(name, 30).into_iter().map(|l| format!("§7{l}")));
                }
                way.push(w);
                // A long quest does not push the way off the board.
                lines.truncate(13 - way.len().min(12));
                lines.extend(way);
            }
            lines.truncate(13);
        }
        if self.boards.get(&p.id) != Some(&lines) {
            if lines.is_empty() {
                p.clear_sidebar();
            } else {
                p.set_sidebar(crate::content::BOARD, &lines.iter().map(String::as_str).collect::<Vec<_>>());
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

    /// Whether the smoke leads a player now: they have not found the Hearth yet, or died and came
    /// back far from it, and what they are at does not lead elsewhere.
    fn follows_smoke(&self, p: &Player) -> bool {
        let Some(s) = self.saves.get(&p.uuid).filter(|s| !s.away) else { return false };
        s.active.contains_key("wake") || s.lost && self.goes(p).is_none_or(|(at, _)| at.is_none_or(|l| self.village.near(&l, 90.0)))
    }

    fn blow(&mut self, players: &[Player], now: u64) {
        let fire = self.village.plaza().map(|b| b.middle());
        let seekers: HashSet<String> = players.iter().filter(|p| self.follows_smoke(p)).map(|p| p.uuid.clone()).collect();
        if let Some(fire) = &fire
            && self.beat.is_multiple_of(SECOND)
        {
            let second = self.beat / SECOND;
            for p in players.iter().filter(|p| seekers.contains(&p.uuid)) {
                self.smoke.wisps(fire, p, second, dark());
                // For whoever cannot make it out.
                if second.is_multiple_of(HINT) && self.saves.get(&p.uuid).is_some_and(|s| !s.lost) && p.location.dimension == fire.dimension {
                    p.send_message(&format!("§7§oSmoke drifts in from the {}.", compass(&p.location, fire)));
                }
            }
        }
        self.smoke.beat(now, fire, players, &seekers, dark());
    }

    /// Which place of the world something of the story is in.
    fn show_place<'s>(&self, s: &'s Show) -> &'s str {
        if s.or_at.is_empty() || self.runs(places::name_of_plugin(&s.at)) && !self.gone.contains(&s.at) { &s.at } else { &s.or_at }
    }

    fn show_spot(&self, s: &Show) -> Option<Location> {
        let l = if self.sought(s) { self.shows.spots.get(&s.id).copied() } else { self.village_spot(self.show_place(s)) }?;
        let mut l = shows::put(&l, s.shift[0], s.shift[1], s.shift[2]);
        l.yaw += s.turn;
        Some(l)
    }

    /// Whether the place for something has to be looked for: in the world, on a wall, or
    /// where many things share one of our own places instead of having one in the world.
    fn sought(&self, s: &Show) -> bool {
        let at = self.show_place(s);
        !s.wall.is_empty() && s.turn == 0.0 || at == s.or_at || !at.starts_with("hearth:") && !at.starts_with("site:")
    }

    /// `hearth:fire`, `site:study/touch`: a spot of our own buildings.
    fn village_spot(&self, at: &str) -> Option<Location> {
        match at.split_once('/') {
            Some((site, spot)) => self.village.kept.sites.get(site.strip_prefix("site:")?)?.spot(spot),
            None if at.starts_with("hearth:") || at.starts_with("site:") => self.village.spot(at, "guest"),
            None => None,
        }
    }

    /// What the story speaks of, where it is.
    fn show_all(&mut self, players: &[Player], second: u64) {
        let mut wanted = Vec::new();
        let dark = dark();
        let (mut dancers, mut ring) = (HashSet::new(), HashMap::new());
        // One question for all of the world's places; which one it is, only where the answer is yes.
        let mut there: HashSet<&str> = HashSet::new();
        let saves: Vec<(&Player, &Save)> = players.iter().filter_map(|p| Some((p, self.saves.get(&p.uuid).filter(|v| !v.away)?))).collect();
        if second.is_multiple_of(3) {
            for &(p, v) in &saves {
                let open: Vec<&str> = self.story.shows.iter().filter(|s| v.sees(s) && self.has(s) && !self.shows.settled(&s.id, &[p])).map(|s| self.show_place(s)).collect();
                let open: HashSet<&str> = open.into_iter().filter(|at| at.contains(':') && !at.starts_with("hearth:") && !at.starts_with("site:") && places::dimension_of(at) == p.location.dimension && self.runs(places::name_of_plugin(at))).collect();
                if inside(&p.location, &open.iter().copied().collect::<Vec<_>>()) {
                    there.insert(&p.uuid);
                }
            }
        }
        for s in &self.story.shows {
            if s.night && !dark {
                continue;
            }
            let who: Vec<&Player> = saves.iter().filter(|(_, v)| v.sees(s) && self.has(s)).map(|(p, _)| *p).collect();
            if who.is_empty() {
                continue;
            }
            let at = self.show_place(s);
            let world = !at.starts_with("hearth:") && !at.starts_with("site:");
            if world && second.is_multiple_of(3) && !self.shows.settled(&s.id, &who) {
                // (Of what the world made only a corner is known, at height 0.)
                if let Some(p) = who.iter().find(|p| at == "here" || places::dimension_of(at) == p.location.dimension && (self.places.at(at).is_some_and(|b| b.y != 0) && self.by(at, p) || there.contains(p.uuid.as_str()) && inside(&p.location, &[at]))) {
                    self.shows.settle(s, p);
                }
            }
            if !world && self.sought(s) {
                if at == s.or_at {
                    // Each has a place of its own round the middle.
                    let n = self.story.shows.iter().position(|o| o.id == s.id).unwrap_or(0) as f64 * 2.4;
                    if let Some(m) = at.strip_prefix("site:").and_then(|i| self.village.kept.sites.get(i)).map(|b| b.middle()) {
                        self.shows.set_round(s, &m, n);
                    }
                } else if let Some(l) = self.village_spot(at) {
                    self.shows.hang(s, l);
                }
            }
            if let Some(l) = self.show_spot(s) {
                dancers.extend(s.dance.iter().cloned());
                for (k, w) in s.round.iter().enumerate() {
                    let a = k as f64 / s.round.len() as f64 * std::f64::consts::TAU;
                    // They look outward.
                    let r = l.offset(-a.sin() * 3.6, 0.0, a.cos() * 3.6);
                    ring.insert(w.clone(), Location { yaw: a.to_degrees() as f32, pitch: 0.0, ..r });
                }
                wanted.extend(who.iter().map(|p| Wanted { show: s.id.clone(), at: l, player: p.uuid.clone() }));
            }
        }
        self.people.dance(dancers);
        self.people.gather(ring);
        let story = &self.story;
        self.shows.arrange(wanted, players, &|id| story.shows.iter().find(|s| s.id == id).cloned(), second);
    }

    /// The dead wear what they wore when they were people. (Unique Mobs does it better.)
    fn dress_the_dead(&mut self, players: &[Player]) {
        if self.plugins.contains("uniquemobs") {
            return;
        }
        if self.dressed.len() > 2000 {
            self.dressed.clear();
        }
        for p in players.iter().filter(|p| p.location.dimension == Dimension::Overworld) {
            if !self.saves.get(&p.uuid).is_some_and(|s| s.past("open:faces")) {
                continue;
            }
            for e in server::entities_near(p.location, 40.0) {
                if !matches!(e.kind.as_str(), "minecraft:zombie" | "minecraft:husk") || !self.dressed.insert(e.id) {
                    continue;
                }
                if server::equipment(e.id).iter().flatten().any(|i| ["chestplate", "leggings", "boots"].iter().any(|a| i.id.ends_with(a))) {
                    continue;
                }
                // An apron, work clothes, or what one wears to a wedding.
                let clothes: [Option<u32>; 3] = [[Some(0xE8E4D8), Some(0x5A4632), Some(0x3A2A1C)], [None, Some(0x3B4A6B), Some(0x5C4326)], [Some(0x6E3B2E), Some(0x2F2F33), None], [Some(0xF4F1EA), Some(0xF4F1EA), None]][self.fights.rng.below(4)];
                for ((slot, item), colour) in [(EquipmentSlot::Chest, "minecraft:leather_chestplate"), (EquipmentSlot::Legs, "minecraft:leather_leggings"), (EquipmentSlot::Feet, "minecraft:leather_boots")].into_iter().zip(clothes) {
                    let Some(c) = colour else { continue };
                    let mut stack = ItemStack::new(item, 1);
                    stack.components = Some(format!("{{\"minecraft:dyed_color\":{c}}}"));
                    let _ = server::set_equipment(e.id, slot, Some(&stack), Some(0.0));
                }
            }
        }
    }

    fn arrange(&mut self, players: &[Player]) {
        let mut wishes = Vec::new();
        let day = today();
        let mut stood = std::mem::take(&mut self.stood);
        for p in players {
            let Some(save) = self.saves.get(&p.uuid).filter(|s| s.welcomed || !s.done.is_empty()) else { continue };
            let r = |i: &str| self.runs(i);
            let last = if self.finale.is_there(&p.location) { self.finale.corvin() } else { None };
            for w in &self.story.people {
                let at = if w.id == "corvin" && last.is_some() { last } else { save.post(w).and_then(|o| self.post_spot(o, &w.id)) };
                // Whoever has a new place in the village walks there, if somebody is there to see it.
                let spot = at.map(|l| l.block()).map(|b| (b.x, b.y, b.z));
                let before = stood.insert((p.uuid.clone(), w.id.clone()), spot);
                // (Not whoever was there already, and only has a house now.)
                let from = before.flatten().and_then(|b| self.village.plaza().map(|p| p.dim().at(b.0 as f64, b.1 as f64, b.2 as f64)));
                let comes = before.is_some_and(|b| b != spot) && at.is_some_and(|l| self.village.near(&l, 60.0)) && !from.is_some_and(|l| self.village.near(&l, 60.0));
                let Some(at) = at.filter(|l| l.dimension == p.location.dimension && flat(l, &p.location) < 90.0) else { continue };
                let marked = last.is_some() && w.id == "corvin"
                    || !save.offers(&self.story, &w.id, day, &r).iter().all(|q| q.contract)
                    || self.story.quests.iter().any(|q| q.ends == w.id && save.ready(q))
                    || !save.deliveries(&self.story, &w.id, &r).is_empty()
                    || !save.talks(&self.story, &w.id, &r).is_empty();
                wishes.push(Wish { person: w.id.clone(), at, player: p.uuid.clone(), marked, comes });
            }
        }
        self.stood = stood;
        let story = &self.story;
        self.people.arrange(wishes, players, &|id| story.person(id).cloned());
    }

    fn second(&mut self, players: &[Player], now: u64) {
        let second = self.beat / SECOND;
        if second.is_multiple_of(10) {
            self.look_round();
            self.write_down();
        }
        if self.village.doubted {
            if self.village.check() {
                self.new_world();
            }
        } else {
            self.village.check_houses();
            self.build();
        }
        for p in players {
            self.look(p, second, now);
        }
        if second.is_multiple_of(3) {
            self.calm_down(players);
        }
        self.arrange(players);
        self.toil(now);
        if self.config.village.defended
            && let Some(home) = self.village.plaza().map(|b| b.middle())
        {
            self.guards.look(home, &self.people, &self.story, &self.fights, players, now);
        }
        self.show_all(players, second);
        if second.is_multiple_of(3) {
            self.dress_the_dead(players);
        }
        if second.is_multiple_of(2) {
            self.people.marks(players);
        }
        if second.is_multiple_of(10) {
            self.night(players);
        }
    }

    /// How dangerous the land is to be for each player, by how far their story is.
    fn calm_down(&mut self, players: &[Player]) {
        let grows = self.config.world.grows;
        let of = players.iter().filter(|_| grows).filter_map(|p| self.saves.get(&p.uuid).filter(|s| !s.away).map(|s| (p.uuid.clone(), calm::percent(s.chapter(&self.story))))).collect();
        if self.calm.know(of) {
            server::publish(peril::TOPIC, &self.calm.said());
        }
        self.calm.look(players, |e| e.health > 0.0 && (MONSTERS.contains(&land::short(&e.kind)) || e.kind.starts_with("uniquemobs:")));
    }

    /// Forgets where everything is. Players keep what they have done.
    fn new_world(&mut self) {
        self.village.forget();
        self.places.forget();
        self.people.forget();
        self.doors.forget();
        self.unshow();
        self.look_round();
    }

    /// Takes away what is shown round the old Hearth.
    fn unshow(&mut self) {
        self.people.clear();
        self.smoke.clear();
        self.shows.clear();
        self.shows.spots.clear();
        self.echoes.clear();
    }

    /// Goes on with the village and the search for places.
    fn build(&mut self) {
        if self.config.story.begins_by_itself || self.saves.values().any(|s| s.welcomed) {
            self.village.look_for_home(&self.config);
        }
        self.raise();
        if self.village.at_work() {
            for h in &HOUSES {
                let paid = self.saves.values().map(|s| s.paid(&self.story, h)).max().unwrap_or(0);
                self.village.pay(h, paid);
            }
            self.village.stack();
        }
        if let Some(home) = self.village.plaza().map(|b| b.middle()) {
            self.places.work(&home, &self.village.taken);
            let gone = self.lacking();
            if gone != self.gone {
                self.gone = gone;
            }
        }
    }

    /// Goes on with what the village is getting.
    fn raise(&mut self) {
        match self.village.work(&self.story) {
            Some(Stands::Hearth) => {
                self.raise_stone();
                for h in &HOUSES {
                    if self.saves.values().any(|s| s.is_done(h.after)) {
                        self.want_house(h);
                    }
                }
            }
            Some(Stands::House(name)) => self.finished(&name),
            // Whoever stood on ground that is gone is put down again.
            Some(Stands::Land) => self.unshow(),
            Some(Stands::Plot | Stands::Site) | None => {}
        }
    }

    /// A house stands.
    fn finished(&self, name: &str) {
        if let Some(b) = self.village.kept.houses.get(name) {
            let at = b.middle();
            sound("minecraft:block.anvil.use", at, 2.0, 0.8);
            particles("minecraft:campfire_cosy_smoke", at, 40, 5.0, 0.02);
        }
    }

    /// Whoever a house is for works on it.
    fn toil(&mut self, now: u64) {
        let mut busy = HashMap::new();
        for t in self.village.toils() {
            if let Some(q) = self.story.quest(t.house.quest) {
                busy.insert(q.giver.clone(), t);
            }
        }
        let guards = &self.guards;
        self.people.toil(&busy, &|e| guards.is_on(e), now);
    }

    /// Somebody lends a hand on a building site.
    fn lend(&mut self, p: &Player, h: &'static House) {
        let now = server::current_tick();
        // (A click comes more than once.)
        if self.hands.insert(p.id, now).is_some_and(|t| now < t + 4) {
            return;
        }
        if self.village.lend(h) {
            let _ = server::swing_arm(p.id, Hand::MainHand);
            let part = (1..=h.parts()).find(|k| self.village.built(h.name, *k) < 100).unwrap_or(h.parts());
            p.send_action_bar(&format!("§eHelping build §7({}%)", self.village.built(h.name, part)));
        } else {
            let who = self.story.quest(h.quest).and_then(|q| self.story.person(&q.giver)).map_or("The builder", |w| w.name.as_str());
            p.send_action_bar(&format!("§7Out of materials. Talk to {who} to see what's needed."));
        }
    }

    fn night(&mut self, players: &[Player]) {
        if !dark() || self.config.fights.hushed_at_night == 0.0 {
            return;
        }
        for p in players.iter().filter(|p| can_fight(p) && p.location.dimension == Dimension::Overworld) {
            let far_enough = self.saves.get(&p.uuid).is_some_and(|s| !s.away && s.is_done("first_word") && !s.is_done("finale"));
            let sky = server::light(p.block_pos().offset(0, 1, 0)).is_some_and(|l| l.sky >= 12);
            if far_enough && sky && !self.village.near(&p.location, 90.0) {
                self.fights.night(p, self.calm.peril(&p.uuid));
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
            View::Share(_, name) => screens::share(name),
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
            let seen = Seen { p, plugins: &self.plugins, gone: &self.gone, village: &self.village, sky: &self.sky, pockets: OnceCell::new(), room: self.rooms.get(&p.uuid) };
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
        // Others have built it already.
        if q.builds().is_some_and(|h| self.village.stands(h.name)) {
            return self.show(p, View::Talk { who: who.into(), pages: q.stood.clone(), at: 0, then: Then::Met(id.into()) });
        }
        let pages = if q.offer.is_empty() { vec![q.about.clone()] } else { q.offer.clone() };
        self.show(p, View::Talk { who: who.into(), pages, at: 0, then: Then::Offer(id.into()) });
    }

    /// A quest is over that this player had no part in.
    fn pass(&mut self, p: &Player, id: &str) {
        let Some(q) = self.story.quest(id) else { return };
        if let Some(s) = self.saves.get_mut(&p.uuid) {
            s.finish(q, today());
            s.follow(&self.story);
            self.dirty.insert(p.uuid.clone());
        }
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
        if who == "maren" && save.active.get(OWN_HOUSE).is_some_and(|a| a.stage == 0) && lacks(content::STAKES) {
            give(p, content::STAKES, 1);
            let pages = vec!["Lost your stakes already? I cut a spare set. Brannoc bet me you'd need them before the week was out.".to_string()];
            return self.show(p, View::Talk { who: who.into(), pages, at: 0, then: Then::Close });
        }
        let during = self.story.quests.iter().filter(|q| q.giver == who && save.active.contains_key(&q.id) && !q.during.is_empty()).map(|q| q.during.clone()).next();
        let open: Vec<&str> = w.chat.iter().filter(|c| (c.needs.is_empty() || self.runs(&c.needs)) && save.past(&c.after) && (c.until.is_empty() || !save.past(&c.until))).map(|c| c.say.as_str()).collect();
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
                    (Then::Met(q), _) => {
                        self.pass(p, &q);
                        self.pick(p, &who, false);
                    }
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
            View::Share(who, name) => {
                let Press::Foot(k) = press else { return };
                self.close(p);
                let asked = server::player_by_uuid(&who);
                if k != 0 {
                    return asked.iter().for_each(|a| a.send_message(&format!("§7{} would rather live alone for now.", p.name)));
                }
                self.village.share_home(&p.uuid, &who, &name);
                self.homed(&who);
                p.send_message(&format!("§6{name} lives with you now. §7/saga home remove {name} ends it."));
                asked.iter().for_each(|a| a.send_message(&format!("§6You live with {} now.", p.name)));
            }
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
            Some(&"stakes") => {
                self.close(p);
                if !self.save_of(&p.uuid).past(&format!("open:{OWN_HOUSE}")) {
                    return p.send_message("§7You don't have a plot yet. Ask Maren about a place of your own.");
                }
                if server::inventory(p.id).iter().flatten().any(|i| i.id == content::STAKES) {
                    return p.send_message("§7You already have a set of stakes in your inventory.");
                }
                return give(p, content::STAKES, 1);
            }
            Some(&"home") => {
                self.close(p);
                let last = self.homes.get(&p.uuid).copied();
                let rest = last.map_or(0, |l| (l + HOME_REST * 20).saturating_sub(now) / 20);
                let fighting = self.hurt.get(&p.id).is_some_and(|t| now < t + 200) || self.finale.is_there(&p.location);
                if self.village.plaza().is_none() {
                    p.send_message("§cThe Hearth hasn't been built yet.");
                } else if fighting {
                    p.send_message("§cYou can't return to the Hearth while in combat.");
                } else if rest > 0 {
                    p.send_message(&format!("§cReturn to Hearth is on cooldown ({} min remaining).", rest.div_ceil(60)));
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
            return p.send_message("§7Talk to Maren at the Hearth to receive your lantern. Follow the smoke.");
        }
        if server::inventory(p.id).iter().flatten().any(|i| i.id == content::LANTERN) {
            return p.send_message("§7You already have Maren's Lantern in your inventory.");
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
                p.send_message("§7Corvin Ashe closes the book. §f\"Lio,\" §7he says quietly. §f\"Her name is Lio. She was six. She was... yes.\" §7He hands you the book and steps aside.");
            } else {
                p.send_message("§7Corvin Ashe: §f\"Then you'll have to take it from me. I'm sorry. I'm so tired of being sorry.\"");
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
                q.send_message("§7It shakes its head and rises again. §o(Clue: I and L on a door. S and E on a kite.)");
            }
            return;
        }
        for q in &there {
            self.cue(q, 20, Cue::Title("Ilse".into(), LAST.into()));
            self.cue(q, 30, Cue::Say("§7§oShe's seven, wearing a red coat, and late for supper.".into()));
            self.cue(q, 110, Cue::Say("§7§o\"Is it dark already?\" she asks. \"I was only playing.\"".into()));
            self.cue(q, 190, Cue::Say("§7§oThen a sound breaks the silence: voices in the distance, calling each other home.".into()));
            self.cue(q, 180, Cue::Sound("minecraft:block.bell.resonate", 1.2));
            if can_fight(q) || q.game_mode == GameMode::Creative {
                self.note(q, &Event::Won);
            }
        }
    }

    fn read_page(&mut self, p: &Player) {
        let ready = self.saves.get(&p.uuid).is_some_and(|s| s.active.contains_key("finale") || s.is_done("finale"));
        if !ready {
            return p.send_message("§7It's written in your own handwriting, but you aren't ready to read it yet.");
        }
        if p.location.dimension != Dimension::TheEnd {
            return p.send_message("§7Nothing happens here. This page must be read in the End.");
        }
        let chosen = self.saves.get(&p.uuid).is_some_and(|s| s.choices.contains_key("corvin"));
        p.play_sound("minecraft:item.book.page_turn");
        if let Err(e) = self.finale.enter(p, chosen) {
            log(LogLevel::Error, &format!("the end cannot be opened: {e}"));
            p.send_message("§cCouldn't open the finale dimension. Check the server logs for details.");
        }
    }

    /// Somebody stands in the last place.
    fn arrived(&mut self, p: &Player) {
        self.cue(p, 20, Cue::Title("The Unwritten".into(), "Where names go".into()));
        if self.finale.corvin().is_some() {
            self.cue(p, 80, Cue::Say("§7§oA man stands ahead holding a massive book. He doesn't turn around.".into()));
        }
    }

    /// Why a block is not this player's to change, if it is not. `put`: what they want to put there.
    fn keeps_out(&self, p: &Player, at: &BlockPos, put: Option<&str>) -> Option<String> {
        if p.game_mode == GameMode::Creative && p.has_permission(ADMIN) {
            return None;
        }
        if self.finale.is_there(&at.center()) {
            return Some("This place can't be changed.".into());
        }
        if !self.config.village.protected {
            return None;
        }
        if let Some((_, h)) = self.village.home_at(at) {
            return (self.village.home_of(&p.uuid).is_none_or(|(_, m)| m != h)).then(|| format!("This is {}'s plot.", h.name));
        }
        let keeps = |at: &BlockPos| self.village.keeps(&p.uuid, at, put, &|| self.hearth_spots());
        let half = put.and_then(|b| homes::other_half(at, b));
        if !keeps(at) && !half.is_some_and(|h| keeps(&h)) {
            return None;
        }
        Some(if put.is_some() { "The Hearth needs this spot. Try the next one over." } else { "This belongs to the Hearth." }.into())
    }

    /// Where somebody stands at the Hearth, now or later in the story, or something of it has its place.
    fn hearth_spots(&self) -> Vec<Location> {
        let mut out: Vec<Location> = Vec::new();
        for o in self.story.people.iter().flat_map(|w| &w.posts).filter(|o| o.at.starts_with("hearth:")) {
            out.extend(self.village.spot(&o.at, "guest").map(|l| shows::put(&l, o.shift[0], o.shift[1], o.shift[2])));
        }
        for s in self.story.shows.iter().filter(|s| s.at.starts_with("hearth:")) {
            let Some(l) = self.village.spot(&s.at, "guest") else { continue };
            let l = Location { yaw: l.yaw + s.turn, ..shows::put(&l, s.shift[0], s.shift[1], s.shift[2]) };
            out.extend(s.things.iter().filter_map(|t| shows::thing(t)).map(|(_, a)| shows::put(&l, a[0], a[1], a[2])));
        }
        out.extend(["hearth:stone", "hearth:board"].iter().filter_map(|s| self.village.spot(s, "guest")));
        out
    }

    /// Players do not build over what the village is to get, nor the village over what they build.
    fn built_by(&mut self, p: &Player, at: &BlockPos, put: Option<&str>) {
        if self.village.home_at(at).is_some() {
            return;
        }
        if self.village.owns(at) {
            for at in std::iter::once(*at).chain(put.and_then(|b| homes::other_half(at, b))) {
                if put.is_some() { self.village.put_down(&p.uuid, &at) } else { self.village.took_up(&at) }
            }
            return;
        }
        if !self.village.taken.knows(at) && self.village.watches(at) {
            self.village.taken.touch(at);
        }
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
        format!("§7Checked {} quests: {} issue(s) found{}", self.story.quests.len(), bad.len(), if bad.is_empty() { "." } else { " (see server log)." })
    }

    /// `/saga home`: whose plot they live on, and who else does.
    fn home(&mut self, p: &Player, what: Option<&str>, name: Option<&str>) -> Result<String, String> {
        if let (Some("remove"), Some(name)) = (what, name) {
            return if self.village.send_off(&p.uuid, name) { Ok(format!("§a{name} no longer lives with you.")) } else { Err(format!("{name} doesn't live on your plot")) };
        }
        let Some((_, h)) = self.village.home_of(&p.uuid) else { return Ok("§7You don't have a plot yet. Ask Maren about a place of your own.".into()) };
        let with: Vec<&str> = h.with.iter().map(|w| w.1.as_str()).collect();
        Ok(format!("§6{}'s plot §7is at {} {} {}{}", h.name, h.x, h.y, h.z, if with.is_empty() { ".".into() } else { format!(". Also living there: {}.", with.join(", ")) }))
    }

    fn command(&mut self, sender: &CommandSender, args: &[String]) -> Result<String, String> {
        let me = match sender {
            CommandSender::Player(p) => Some(p.clone()),
            _ => None,
        };
        let who = |name: Option<&String>| match name {
            Some(n) => server::find_player(n).ok_or(format!("Player '{n}' is not online")),
            None => me.clone().ok_or_else(|| "Specify a player name".to_string()),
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
                return Ok("§6Story started! §7If the Hearth hasn't generated yet, it will appear shortly.".into());
            }
            (Some("home"), Some(p)) => return self.home(p, word(1), word(2)),
            _ if !admin => return Err("§7Usage: /saga [journal|lantern|home|begin]".into()),
            _ => {}
        }
        match word(0) {
            Some("reload") => {
                self.config = Config::load()?;
                self.story = Saga::read_story("/quests")?;
                self.fights.rules = self.config.fights.clone();
                self.look_round();
                Ok(format!("§aReloaded config and {} quests.", self.story.quests.len()))
            }
            Some("hearth") if word(1) == Some("here") => {
                let p = me.ok_or("This command can only be run by a player")?;
                self.village.move_to(&p.location, word(2) == Some("anyway"))?;
                self.unshow();
                self.raise_stone();
                Ok("§aMoved the Hearth to your location. Houses will generate nearby.".into())
            }
            Some("hearth") if word(1) == Some("level") => {
                self.village.level()?;
                Ok("§aThe land round the Hearth is being leveled and its paths laid anew. This takes under a minute; nothing players built or changed is touched.".into())
            }
            Some("hearth") => match self.village.plaza() {
                Some(b) => Ok(format!("§7The Hearth is at {} {} {}. Use /saga hearth here to move it (the old one remains).", b.x, b.y, b.z)),
                None => Ok("§7The Hearth hasn't been built yet.".into()),
            },
            Some("skip") => {
                let p = who(args.get(1))?;
                let id = self.saves.get(&p.uuid).and_then(|s| s.tracked.clone()).ok_or("Player has no tracked quest")?;
                let q = self.story.quest(&id).cloned().ok_or("Quest not found")?;
                self.end(&p, &q);
                Ok(format!("§aCompleted '{}' for {}.", q.title, p.name))
            }
            // Past whatever somebody is stuck at.
            Some("step") => {
                let p = who(args.get(1))?;
                let id = self.saves.get(&p.uuid).and_then(|s| s.tracked.clone()).ok_or("Player has no tracked quest")?;
                let seen = Seen { p: &p, plugins: &self.plugins, gone: &self.gone, village: &self.village, sky: &self.sky, pockets: OnceCell::new(), room: self.rooms.get(&p.uuid) };
                let save = self.saves.get_mut(&p.uuid).ok_or("Player data not found")?;
                if self.story.quest(&id).is_some_and(|q| save.ready(q)) {
                    return Err("Quest is already ready to turn in".into());
                }
                let news = save.deliver(&self.story, &id, &seen);
                self.dirty.insert(p.uuid.clone());
                self.tell(&p, news);
                Ok(format!("§aAdvanced {} one step in '{id}'.", p.name))
            }
            Some("talk") => {
                let p = me.ok_or("This command can only be run by a player")?;
                let w = word(1).ok_or("Specify an NPC id")?.to_string();
                self.approach(&p, &w);
                Ok(String::new())
            }
            Some("reset") => {
                let p = who(args.get(1))?;
                self.saves.insert(p.uuid.clone(), Save::default());
                self.dirty.insert(p.uuid.clone());
                self.boards.remove(&p.id);
                self.write_down();
                Ok(format!("§aReset story progress for {}.", p.name))
            }
            Some("goto") => {
                let id = word(1).ok_or("Specify a quest id")?.to_string();
                let p = who(args.get(2))?;
                if self.story.quest(&id).is_none() {
                    return Err(format!("Unknown quest '{id}'"));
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
                Ok(format!("§aMoved {} to quest '{id}'.", p.name))
            }
            Some("where") => {
                let id = word(1).ok_or("Specify a place id")?;
                let l = if id.contains(':') { self.places.at(id).map(|b| b.center()) } else { self.site_at(id) };
                match l {
                    Some(l) => Ok(format!("§7{id}: {} {} {} ({})", l.x as i32, l.y as i32, l.z as i32, l.dimension.id())),
                    None if self.gone.contains(id) => Ok(format!("§7{id}: not available in this world")),
                    None => {
                        if id.contains(':') { self.places.want(id) } else { self.village.want_site(id) }
                        Ok(format!("§7{id}: not located yet (searching...)"))
                    }
                }
            }
            Some("check") => Ok(self.check()),
            Some("done") => {
                let p = who(args.get(1))?;
                Ok(serde_json::json!(self.save_of(&p.uuid).done).to_string())
            }
            // What of the story stands in the world just now, and where.
            Some("shows") => Ok(serde_json::json!(self.shows.list()).to_string()),
            Some("status") => {
                let p = who(args.get(1))?;
                let aim = self.aim(&p).map(|(l, name)| (l.map(|l| (l.dimension.id(), l.x as i32, l.y as i32, l.z as i32)), name));
                let peril = self.calm.peril(&p.uuid);
                let s = self.save_of(&p.uuid);
                Ok(serde_json::json!({ "aim": aim, "done": s.done.len(), "active": s.active, "tracked": s.tracked, "choices": s.choices, "echoes": s.echoes.len(), "peril": peril }).to_string())
            }
            Some("works") => Ok(serde_json::Value::Array(self.village.report()).to_string()),
            _ => Err("§7Usage: /saga [journal|lantern|home|begin|hearth [here|level]|where <place>|goto <quest> [player]|step [player]|skip [player]|talk <npc>|reset [player]|status [player]|done [player]|shows|works|check|reload]".into()),
        }
    }
}

/// What Corvin says at the end.
const CORVIN: [&str; 4] = [
    "Oh. You came. I'd rather hoped you wouldn't, yet I kept checking to see if you had. You look exhausted. Have you slept?",
    "I read the whole book to it. Every name. And it did get quieter each time. It promised that once I reached the end, it'd be quiet enough to hear her. Four thousand pages, {name}. And I still can't hear her.",
    "I had a daughter. I know I did. There's a room I can't bring myself to enter, and marks on the door. I gave it her name first, to be fair, before anyone else's. Now I can't... I've been standing here trying to remember it. It's a short name, I think.",
    "It's behind me. It's always behind me. If you want to go through me, I understand. Only... you've been in my house. You saw the door. Do you know it? Do you know what she's called?",
];

fn dark() -> bool {
    (13500..22500).contains(&(server::time_of_day() % 24000))
}

fn compass(from: &Location, to: &Location) -> &'static str {
    let a = (to.x - from.x).atan2(-(to.z - from.z)).to_degrees().rem_euclid(360.0);
    ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"][((a + 22.5) / 45.0) as usize % 8]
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
        worlds::storage(&["village", "seed", "place/", "spot/", "old_land", "touched", "chosen", "door/"]);
        let config = Config::load()?;
        let _ = std::fs::create_dir_all("/quests");
        let story = Saga::read_story("/quests")?;
        permission::declare(ADMIN, "Manage the Hearth, player story progress, and Saga settings", 2)?;
        Command::new("saga").alias("quests").alias("journal").description("Open The Long Quiet quest journal").usage("/saga [journal|lantern|begin]").register()?;
        server::schedule(BEAT, BEAT);
        let rng = Rng::new(server::get_server_info().seed as u64 ^ server::game_time().rotate_left(32) ^ server::current_tick());
        let mut saga = Saga {
            fights: Fights::new(config.fights.clone(), rng),
            guards: Guards::default(),
            calm: Calm::default(),
            config,
            story,
            saves: HashMap::new(),
            dirty: HashSet::new(),
            village: Village::load(),
            places: Places::load(),
            people: People::load(),
            smoke: Smoke::new(),
            shows: Shows::default(),
            echoes: Echoes::default(),
            stood: HashMap::new(),
            dressed: HashSet::new(),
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
            hands: HashMap::new(),
            spoke: HashMap::new(),
            shops: HashSet::new(),
            doors: Doors::default(),
            kept: HashMap::new(),
            sky: Sky::default(),
            rooms: HashMap::new(),
            housed: HashMap::new(),
            hints: HashMap::new(),
        };
        saga.look_round();
        // Other plugins have quests too.
        server::publish("saga:quests?", "");
        // And they know what the sky does.
        server::publish("seasons:ask", "");
        server::publish("tempest:ask", "");
        Ok(saga)
    }

    fn disable(&mut self) {
        self.write_down();
        server::publish(peril::TOPIC, "");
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

    fn on_portal(&mut self, entity: Entity, to: Dimension) -> Outcome {
        if entity.kind == "minecraft:player"
            && let Some(p) = server::get_player(entity.id)
        {
            self.doors.through(&p.uuid, &entity.location, to);
        }
        Outcome::Allow
    }

    fn on_death(&mut self, player: Player, _message: String) -> Outcome {
        // The lantern shows the way back and the page is the last quest's, so neither is left
        // behind. (What they had already lies there when a plugin hears of it.)
        for e in server::entities_near(player.location, 6.0) {
            let id = e.item.as_ref().and_then(|i| [content::LANTERN, content::PAGE].into_iter().find(|id| i.id == *id));
            if let Some(id) = id
                && self.kept.entry(player.uuid.clone()).or_default().insert(id)
            {
                e.remove();
            }
        }
        Outcome::Allow
    }

    fn on_respawn(&mut self, player: Player) -> Outcome {
        for id in self.kept.remove(&player.uuid).unwrap_or_default() {
            give(&player, id, 1);
        }
        // Whoever has a bed knows where they are.
        let Some(fire) = self.village.plaza().map(|b| b.middle()) else { return Outcome::Allow };
        let bed = player.respawn_point().is_some();
        let far = player.location.dimension == fire.dimension && flat(&player.location, &fire) > 48.0;
        let save = self.save_of(&player.uuid);
        if far && !bed && !save.away && save.is_done("wake") && !save.lost {
            save.lost = true;
            self.dirty.insert(player.uuid.clone());
        }
        if self.follows_smoke(&player) {
            self.cue(&player, 40, Cue::Say(format!("§7§oYou wake up back where you started, head aching. Smoke still drifts overhead from the {}.", compass(&player.location, &fire))));
        }
        Outcome::Allow
    }

    fn on_quit(&mut self, player: Player) -> Outcome {
        self.write_down();
        self.doors.quit(&player.uuid);
        self.saves.remove(&player.uuid);
        self.panels.forget(player.id);
        self.fights.quit(player.id);
        self.views.remove(&player.id);
        self.boards.remove(&player.id);
        self.marks.remove(&player.id);
        self.housed.remove(&player.id);
        self.rooms.remove(&player.uuid);
        self.hints.remove(&player.uuid);
        self.hurt.remove(&player.id);
        self.hands.remove(&player.id);
        self.spoke.remove(&player.id);
        self.stood.retain(|k, _| k.0 != player.uuid);
        self.cues.retain(|c| c.1 != player.uuid);
        if self.plugins.contains("maps") {
            server::publish("maps:marker", &serde_json::json!({ "id": format!("quest-{}", player.uuid), "remove": true }).to_string());
        }
        Outcome::Allow
    }

    fn on_timer(&mut self, _task: u32) -> Outcome {
        self.beat += 1;
        let now = server::current_tick();
        // Every other beat, nothing has to know where the players are.
        let smoke = Smoke::due(now) || self.beat.is_multiple_of(SECOND);
        let players = if smoke || !self.fights.is_quiet() || self.finale.is_open() { server::online_players() } else { Vec::new() };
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
                        p.send_message("§7Corvin Ashe: §f\"Lio,\" §7he whispers clearly. §f\"Oh, there you are.\" §7The book slips from his hands, and he is gone.");
                    }
                    Told::Line(l) => p.send_message(l),
                    Told::Home => self.send_home(p),
                }
            }
        }
        if smoke {
            self.blow(&players, now);
        }
        if self.village.at_work() {
            for h in self.village.build_on(&server::online_players(), BEAT as f64 / 20.0) {
                self.finished(h.name);
            }
        }
        self.people.walk(self.beat, now);
        if !self.guards.is_quiet() {
            self.guards.beat(self.beat, now, &self.fights);
        }
        self.echoes.beat(now);
        if self.beat.is_multiple_of(SECOND) {
            self.second(&players, now);
        } else if self.village.is_ready() {
            self.raise();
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
            (0 | 1, _) if admin => ["journal", "lantern", "home", "begin", "hearth", "where", "goto", "step", "skip", "talk", "reset", "status", "done", "shows", "works", "check", "reload"].map(str::to_string).into(),
            (0 | 1, _) => ["journal", "lantern", "home", "begin"].map(str::to_string).into(),
            (2, Some("goto")) if admin => self.story.quests.iter().map(|q| q.id.clone()).collect(),
            (2, Some("talk")) if admin => self.story.people.iter().map(|p| p.id.clone()).collect(),
            (2, Some("where")) if admin => self.story.sites.iter().map(|s| s.id.clone()).chain(self.places.known.keys().cloned()).collect(),
            (2, Some("hearth")) if admin => vec!["here".into(), "level".into()],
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

    fn on_menu_close(&mut self, _player: Player, menu: u32, _items: Vec<MenuItem>) -> Outcome {
        self.shops.remove(&menu);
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
        if let Some(s) = self.shows.who(entity.id).and_then(|id| self.story.shows.iter().find(|s| s.id == id)) {
            if self.spoke.insert(player.id, now).is_none_or(|t| now >= t + 6) {
                let book = s.pages.iter().fold(Book::new(&s.title, "?"), |b, l| b.page(&words(l, &player.name)));
                player.play_sound("minecraft:item.book.page_turn");
                let _ = player.show_book(&book);
            }
            return Outcome::Cancel;
        }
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
        if let Some(h) = block.and_then(|at| self.village.site_of(&at)) {
            if hand == Hand::MainHand {
                self.lend(&player, h);
            }
            return Outcome::Cancel;
        }
        // What is kept in somebody's house is theirs, too.
        if let Some(at) = block
            && let Some((_, h)) = self.village.home_at(&at)
            && self.village.home_of(&player.uuid).is_none_or(|(_, m)| m != h)
            && self.keeps_out(&player, &at, None).is_some()
            && homes::piece(&server::get_block(at), true, false).stores()
        {
            player.send_action_bar(&format!("§7This is {}'s plot.", h.name));
            return Outcome::Cancel;
        }
        if let Some(at) = block
            && hand == Hand::MainHand
        {
            let touched = self.village.kept.sites.iter().find(|(_, b)| b.is_near(&at, 3) && b.dim() == at.dimension && b.spot("touch").is_some_and(|l| l.distance(&at.center()) < 2.6)).map(|(id, _)| id.clone());
            if let Some(id) = touched {
                let kind = self.village.kept.sites[&id].plan.clone();
                self.note(&player, &Event::Touched(&id));
                if kind == "bell" {
                    sound("minecraft:block.bell.use", at.center(), 2.0, 1.0);
                    // Another one answers.
                    self.cue(&player, 36, Cue::Far("minecraft:block.bell.use", 0.8));
                    self.cue(&player, 60, Cue::Far("minecraft:block.bell.resonate", 0.8));
                }
            }
            // The notice board is Tobin's.
            let board = self.village.plaza().filter(|b| b.is_near(&at, 3)).and_then(|b| b.spot("board")).is_some_and(|l| l.distance(&at.center()) < 2.2);
            if board && server::get_block(at).contains("sign") {
                self.approach(&player, "tobin");
                return Outcome::Cancel;
            }
        }
        let Some(item) = item.filter(|_| hand == Hand::MainHand) else { return Outcome::Allow };
        match item.id.as_str() {
            content::STAKES if block.is_none_or(|at| !panels::answers_clicks(&server::get_block(at))) => {
                let now = server::current_tick();
                if let Some(at) = block
                    && self.spoke.insert(player.id, now).is_none_or(|t| now >= t + 6)
                {
                    self.stake(&player, &at);
                }
                Outcome::Cancel
            }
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
                    "They walked out of the dark with nothing, not even a name, and sat down by my fire. Everything that followed is written here.".into(),
                    WORDS.iter().map(|w| w.1).collect::<Vec<_>>().join("\n"),
                    format!("{LAST}\n\n\nThe Keepers: nine, and\n{name}, the Tenth."),
                    "(The last page is blank. It is left for whoever comes next.)".into(),
                ];
                let _ = player.show_book(&book);
                Outcome::Cancel
            }
            _ => Outcome::Allow,
        }
    }

    fn on_block_break(&mut self, player: Player, pos: BlockPos, block: String) -> Outcome {
        if let Some(why) = self.keeps_out(&player, &pos, None) {
            match self.village.site_of(&pos) {
                Some(h) => self.lend(&player, h),
                None => player.send_action_bar(&format!("§7{why}")),
            }
            return Outcome::Cancel;
        }
        if !land::above_ground(land::short(&block)) || self.village.owns(&pos) {
            self.built_by(&player, &pos, None);
            if let Some(half) = homes::other_half(&pos, &block).filter(|h| self.village.owns(h)) {
                self.village.took_up(&half);
            }
        }
        self.note(&player, &Event::Break(id_of(&block)));
        Outcome::Allow
    }

    fn on_block_place(&mut self, player: Player, pos: BlockPos, block: String, _face: Direction) -> Outcome {
        if let Some(why) = self.keeps_out(&player, &pos, Some(&block)) {
            match self.village.site_of(&pos) {
                Some(h) => self.lend(&player, h),
                None => player.send_action_bar(&format!("§7{why}")),
            }
            return Outcome::Cancel;
        }
        self.built_by(&player, &pos, Some(&block));
        self.note(&player, &Event::Place(id_of(&block)));
        Outcome::Allow
    }

    fn on_explode(&mut self, at: Location, power: f32, _source: Option<Entity>) -> ExplodeOutcome {
        let kept = self.config.village.protected && self.village.kept.houses.values().chain(self.village.kept.sites.values()).any(|b| b.holds(&at.block(), power as i32 * 2 + 2))
            || self.config.village.protected && self.village.kept.homes.values().any(|h| at.dimension == Dimension::Overworld && h.covers(at.x.floor() as i32, at.z.floor() as i32, power as i32 * 2 + 2));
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
        // Nobody of the Hearth hurts a player, not even with an arrow that went astray.
        if attacker.is_some_and(|a| self.people.who(a).is_some()) {
            return DamageOutcome::Cancel;
        }
        if let Some(by) = attacker {
            self.hurt.insert(player.id, server::current_tick());
            self.guards.hurt(by, server::current_tick());
        }
        DamageOutcome::Allow
    }

    fn on_entity_damage(&mut self, entity: Entity, amount: f32, _cause: String, attacker: Option<i32>) -> DamageOutcome {
        if self.people.who(entity.id).is_some() || self.shows.who(entity.id).is_some() {
            return DamageOutcome::Cancel;
        }
        if let Some(by) = attacker {
            self.fights.hurt(entity.id, by);
            if self.village.near(&entity.location, 64.0) && server::get_player(by).is_some() {
                self.guards.struck(entity.id, by, server::current_tick());
            }
        }
        match self.finale.may_hurt(&entity, amount) {
            Some(false) => DamageOutcome::Cancel,
            _ => DamageOutcome::Allow,
        }
    }

    fn on_entity_death(&mut self, entity: Entity, killer: Option<i32>) -> Outcome {
        // What a player fought and one of the Hearth ended is the player's.
        let killer = killer.and_then(|k| if self.people.who(k).is_some() { self.guards.kill_of(entity.id, server::current_tick()) } else { Some(k) });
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
        let kind = land::short(&entity.kind);
        if entity.max_health <= 0.0 || !MONSTERS.contains(&kind) {
            return Outcome::Allow;
        }
        let reason = server::spawn_reason(entity.id).unwrap_or_default();
        let safe = self.config.village.safe && reason == "natural" && (self.village.near(&entity.location, 48.0) || self.village.kept.homes.values().any(|h| entity.location.dimension == Dimension::Overworld && h.covers(entity.location.x as i32, entity.location.z as i32, 16)));
        let itself = matches!(reason.as_str(), "natural" | "patrol" | "reinforcement" | "jockey");
        if safe || itself && !self.calm.lets_in(kind, &entity.location, self.fights.rng.unit()) { Outcome::Cancel } else { Outcome::Allow }
    }

    // ---------- other plugins ----------

    fn on_message(&mut self, from: String, topic: String, payload: String) -> Outcome {
        if self.sky.hear(&topic, &payload) {
            return Outcome::Allow;
        }
        match topic.as_str() {
            peril::ASK => server::publish(peril::TOPIC, &self.calm.said()),
            "maps:ready" => {
                self.marks.clear();
                self.housed.clear();
            }
            "saga:quests" => match self.story.add(&payload) {
                Ok(0) => {}
                Ok(n) => log(LogLevel::Info, &format!("{n} quests from {from}")),
                Err(e) => log(LogLevel::Warn, &format!("quests from {from}: {e}")),
            },
            // (A plain catch comes through the game as well.)
            "creel:caught" if payload.contains(" fought ") => {
                if let Some(who) = payload.split(' ').next().and_then(server::player_by_uuid) {
                    self.note(&who, &Event::Deed(Deed::Fish));
                }
            }
            "saga:did" => {
                let mut w = payload.split_whitespace();
                let (Some(who), Some(what)) = (w.next().and_then(server::player_by_uuid), w.next()) else { return Outcome::Allow };
                let n = w.next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(1.0).max(0.0) as u32;
                if what == "waystones:found" {
                    // It has been waiting for them.
                    let _ = server::spawn_particle("minecraft:end_rod", who.location.offset(0.0, 1.2, 0.0), 60, Vec3::new(1.2, 1.0, 1.2), 0.05, None);
                    sound("minecraft:block.beacon.activate", who.location, 0.7, 1.4);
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
            "home" => Reply::Answer(w.next().and_then(|u| self.village.home_of(u)).map_or(String::new(), |(_, h)| format!("minecraft:overworld {} {} {}", h.x, h.y, h.z))),
            "hearth" => Reply::Answer(self.village.plaza().map_or(String::new(), |b| format!("{} {} {} {}", b.dimension, b.x, b.y, b.z))),
            _ => Reply::Pass,
        }
    }
}

/// Monsters that stay away from the Hearth.
const MONSTERS: [&str; 17] = ["zombie", "zombie_villager", "husk", "drowned", "skeleton", "stray", "bogged", "parched", "spider", "cave_spider", "creeper", "enderman", "witch", "slime", "phantom", "pillager", "frostbite"];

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
        assert_eq!(compass(&o, &Location::new(9.0, 0.0, 9.0)), "southeast");
        assert_eq!(compass(&o, &Location::new(-9.0, 0.0, 0.0)), "west");
    }
}
