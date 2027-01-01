//! What is on the screen: people talking, and the journal. A screen is made of a player's
//! progress; `plugin` does what its buttons say.

use crate::goal::{Goal, plain};
use crate::progress::Save;
use crate::story::{Quest, Reward, Story};
use panels::{Body, Card, Panel, Tone};

/// What the player sees now, to know what a press means.
#[derive(Clone, Debug, PartialEq)]
pub enum View {
    /// Somebody says one page after the other.
    Talk { who: String, pages: Vec<String>, at: usize, then: Then },
    /// Somebody has several things to talk about.
    Ask { who: String, picks: Vec<Pick> },
    Journal(Tab),
    Quest(String),
    Person(String),
    /// The name of the Quiet.
    Name,
    /// Somebody would like to live with them: uuid and name.
    Share(String, String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    /// Back to what else they have to say, if anything.
    More,
    Close,
    /// A quest is offered with the last page.
    Offer(String),
    /// They were met, and that is all of a quest.
    Met(String),
    /// Corvin at the end.
    Corvin,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Quest(String),
    Chat,
    Trade,
    Bye,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Story,
    Side,
    Echoes,
    People,
    Options,
}

pub const TABS: [(Tab, &str, &str); 5] =
    [(Tab::Story, "saga:main", "Story"), (Tab::Side, "saga:gift", "Side Quests"), (Tab::Echoes, "saga:echo", "Echoes"), (Tab::People, "saga:talk", "People"), (Tab::Options, "flint_panels:gear", "Options")];

pub const OPTIONS: [&str; 6] = ["board", "trail", "lantern", "home", "stakes", "away"];

/// What is true of the player and the server, for the screens.
pub struct Eyes<'a> {
    pub story: &'a Story,
    pub save: &'a Save,
    pub runs: &'a dyn Fn(&str) -> bool,
    pub name: &'a str,
}

pub fn words(text: &str, name: &str) -> String {
    text.replace("{name}", name)
}

fn foot(icon: &str, name: &str, tone: Tone) -> Option<Card> {
    Some(Card::new(icon, name).tone(tone))
}

/// Somebody says something.
pub fn talk(title: &str, icon: &str, page: &str, last: bool, then: &Then, yes: &str) -> Panel {
    let mut p = Panel::new(title, Body::Text(page.into()));
    p.foot = match (last, then) {
        (false, _) => vec![foot("flint_panels:right", "Continue", Tone::Gold)],
        (true, Then::Offer(_)) => vec![foot("flint_panels:star", yes, Tone::Green), foot("flint_panels:close", "Not now", Tone::Grey)],
        (true, Then::Corvin) => vec![foot("saga:talk", "Tell him her name: Lio", Tone::Green), foot("saga:fight", "Draw your weapon", Tone::Red)],
        (true, _) => vec![foot(icon, "Close", Tone::Grey)],
    };
    p
}

pub fn ask(e: &Eyes, who: &str, picks: &[Pick]) -> Panel {
    let person = e.story.person(who);
    let rows = picks
        .iter()
        .map(|k| match k {
            Pick::Quest(id) => {
                let q = e.story.quest(id);
                let main = q.is_some_and(Quest::main);
                let kind = if main { "§6Main Quest" } else if q.is_some_and(|q| q.contract) { "§bContract" } else { "§aSide Quest" };
                Card::new(if main { "saga:main" } else if q.is_some_and(|q| q.contract) { "saga:board" } else { "saga:gift" }, q.map_or("", |q| q.title.as_str())).value(kind).tone(if main { Tone::Gold } else { Tone::Green })
            }
            Pick::Chat => Card::new("saga:talk", "Chat").value("§7Have a conversation").tone(Tone::Grey),
            Pick::Trade => Card::new("flint_panels:tag", "Trade").value("§7Browse items for trade").tone(Tone::Blue),
            Pick::Bye => Card::new("flint_panels:close", "Leave").value("§7End conversation").tone(Tone::Dark),
        })
        .collect();
    let mut p = Panel::new(person.map_or("", |p| p.name.as_str()), Body::Rows(rows));
    p.right = String::new();
    p.note = person.map_or(String::new(), |p| format!("§7{}", p.line));
    p
}

fn progress(have: u32, of: u32) -> String {
    if of > 1 { format!(" §7{have}/{of}") } else { String::new() }
}

/// The tasks of the step a quest is at, a line for each.
pub fn tasks(e: &Eyes, id: &str) -> Vec<String> {
    let Some(q) = e.story.quest(id) else { return Vec::new() };
    if e.save.ready(q) {
        let who = e.story.person(&q.ends).map_or("", |p| p.name.as_str());
        return vec![format!("§e> Talk to {who}")];
    }
    e.save
        .tasks(e.story, id, e.runs)
        .into_iter()
        .map(|(t, have)| {
            let done = have >= t.target() && !matches!(t.goal, Goal::Give(..));
            let mark = if done { "§a+ " } else { "§e> " };
            format!("{mark}{}{}", if done { "§7" } else { "§f" }, t.text.clone() + &if matches!(t.goal, Goal::Build(..)) { format!(" §7{have}%") } else { progress(have, t.target()) })
        })
        .collect()
}

pub fn reward(r: &Reward) -> String {
    let nice = |id: &str| {
        let id = id.split_once(':').map_or(id, |p| p.1).replace('_', " ");
        let mut c = id.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
    };
    match r {
        Reward::Item(id, 1) => nice(id),
        Reward::Item(id, n) => format!("{n}x {}", nice(id)),
        Reward::Money(n) => format!("{n} coins"),
        Reward::Experience(n) => format!("{n} XP"),
        Reward::Skill(s, n) => format!("{n} {} XP", nice(s)),
        Reward::Potion(what, splash, 1) => format!("{} of {}", if *splash { "Splash Potion" } else { "Potion" }, nice(what)),
        Reward::Potion(what, splash, n) => format!("{n}x {} of {}", if *splash { "Splash Potion" } else { "Potion" }, nice(what)),
    }
}

/// Whether a reward is one that this server knows.
pub fn given(r: &Reward, runs: &dyn Fn(&str) -> bool) -> bool {
    match r {
        Reward::Item(id, _) => id.split(':').next().is_some_and(|p| matches!(p, "minecraft" | "saga") || runs(p)),
        Reward::Money(_) => runs("essentials"),
        Reward::Skill(..) => runs("skills"),
        _ => true,
    }
}

/// A quest on a page of its own.
pub fn quest(e: &Eyes, id: &str) -> Panel {
    let Some(q) = e.story.quest(id) else { return Panel::new("", Body::Text(String::new())) };
    let mut text = format!("§6{}§r\n{}\n\n", q.title, words(&q.about, e.name));
    let active = e.save.active.contains_key(id);
    if active {
        text += &tasks(e, id).join("\n");
        if !q.during.is_empty() && !e.save.ready(q) {
            text += &format!("\n\n§7{}", words(&q.during, e.name));
        }
    } else if e.save.is_done(id) {
        text += "§aCompleted";
    }
    let r: Vec<String> = q.reward.iter().filter(|r| given(r, e.runs)).map(reward).collect();
    if !r.is_empty() && !e.save.is_done(id) {
        let label = if r.len() == 1 { "Reward" } else { "Rewards" };
        text += &format!("\n\n§6{label}: §7{}", r.join(", "));
    }
    if !e.save.is_done(id) {
        text += &format!("\n§7Est. time: ~{}", if q.minutes < 60 { format!("{} min", q.minutes) } else { format!("{:.1} hrs", q.minutes as f32 / 60.0) });
    }
    let mut p = Panel::new("Quest", Body::Text(text));
    p.foot = vec![foot("flint_panels:left", "Back", Tone::Grey)];
    if active {
        let followed = e.save.tracked.as_deref() == Some(id);
        p.foot.push(if followed { foot("flint_panels:compass", "Tracking", Tone::Dark) } else { foot("flint_panels:compass", "Track Quest", Tone::Gold) });
        if !q.main() {
            p.foot.push(foot("flint_panels:minus", "Abandon Quest", Tone::Red));
        }
    }
    p
}

/// What each row of a journal page opens.
pub fn rows(e: &Eyes, tab: Tab) -> Vec<(Card, Option<View>)> {
    let row = |q: &Quest| {
        let active = e.save.active.contains_key(&q.id);
        let line = if active { tasks(e, &q.id).into_iter().find(|l| l.starts_with("§e")).unwrap_or_default() } else { "§aCompleted".into() };
        let followed = e.save.tracked.as_deref() == Some(&q.id);
        let icon = if q.main() { "saga:main" } else if q.contract { "saga:board" } else { "saga:gift" };
        let card = Card::new(icon, &q.title).value(&line).tone(if followed { Tone::Gold } else if active { Tone::Green } else { Tone::Dark }).about(&words(&q.about, e.name));
        (card, Some(View::Quest(q.id.clone())))
    };
    match tab {
        Tab::Story => {
            let mut out: Vec<_> = e.story.quests.iter().filter(|q| q.main() && e.save.active.contains_key(&q.id)).map(row).collect();
            let now = e.save.chapter(e.story);
            if e.story.quests.iter().filter(|q| q.main() && e.save.active.contains_key(&q.id)).all(|q| q.aside) {
                // Nothing begun that the story waits for: who has something?
                let next = e.story.quests.iter().find(|q| e.save.leads(e.story, q, e.runs));
                if let Some(q) = next {
                    let who = e.story.person(&q.giver).map_or("an NPC", |p| p.name.as_str());
                    out.push((Card::new("saga:talk", &format!("Talk to {who}")).value("§7Continue main story").tone(Tone::Gold), None));
                }
            }
            for n in (1..=now).rev() {
                let Some(c) = e.story.chapters.get(n as usize - 1) else { continue };
                let all: Vec<&Quest> = e.story.quests.iter().filter(|q| q.chapter == n && (e.save.is_done(&q.id) || q.needs.iter().all(|p| (e.runs)(p)))).collect();
                let done = all.iter().filter(|q| e.save.is_done(&q.id)).count();
                out.push((Card::new("saga:story", &format!("Chapter {n}: {}", c.title)).value(&format!("§7{done}/{} completed", all.len())).tone(if n == now { Tone::Blue } else { Tone::Dark }).about(&c.about), None));
                out.extend(all.into_iter().filter(|q| e.save.is_done(&q.id)).map(row));
            }
            out
        }
        Tab::Side => {
            let side = |q: &&Quest| !q.main();
            let mut out: Vec<_> = e.story.quests.iter().filter(side).filter(|q| e.save.active.contains_key(&q.id)).map(row).collect();
            let open: Vec<&Quest> = e.story.quests.iter().filter(side).filter(|q| !q.contract && !q.auto && e.save.may_begin(q, e.runs) && e.story.person(&q.giver).is_some_and(|p| e.save.post(p).is_some())).collect();
            for q in open {
                let who = e.story.person(&q.giver).map_or("", |p| p.name.as_str());
                out.push((Card::new("saga:talk", &q.title).value(&format!("§7Talk to {who}")).tone(Tone::Grey).about(&words(&q.about, e.name)), None));
            }
            out.extend(e.story.quests.iter().filter(side).filter(|q| e.save.is_done(&q.id)).map(row));
            if out.is_empty() {
                out.push((Card::new("saga:gift", "No side quests yet").value("§7Talk to villagers at the Hearth").tone(Tone::Dark), None));
            }
            out
        }
        Tab::Echoes => {
            if e.save.echoes.is_empty() {
                return vec![(Card::new("saga:echo", "No echoes found").value("§7Hold your lantern at ancient sites to hear echoes").tone(Tone::Dark), None)];
            }
            e.save
                .echoes
                .iter()
                .filter_map(|id| Some((id, &e.story.echoes.get(id)?.line)))
                .map(|(id, line)| (Card::new("saga:echo", &title_of(id)).value(&format!("§7{line}")).tone(Tone::Blue).about(line), Some(View::Talk { who: String::new(), pages: vec![format!("§6{}§r\n\n{line}", title_of(id))], at: 0, then: Then::More })))
                .collect()
        }
        Tab::People => {
            let met = |id: &str| e.story.quests.iter().any(|q| (q.giver == id || q.ends == id) && (e.save.is_done(&q.id) || e.save.active.contains_key(&q.id))) || e.save.post(e.story.person(id).expect("somebody")).is_some_and(|p| p.at.starts_with("hearth:"));
            e.story.people.iter().filter(|p| met(&p.id)).map(|p| (Card::new(&format!("saga:{}", p.id), &p.name).value(&format!("§7{}", p.line)).tone(Tone::Grey).about(&p.about), Some(View::Person(p.id.clone())))).collect()
        }
        Tab::Options => {
            let on = |yes: bool| if yes { "§aOn" } else { "§7Off" };
            let tone = |yes: bool| if yes { Tone::Green } else { Tone::Dark };
            let s = e.save;
            vec![
                (Card::new("flint_panels:list", "Quest Tracker").value(on(!s.no_board)).tone(tone(!s.no_board)), None),
                (Card::new("flint_panels:compass", "Lantern Guide Trail").value(on(!s.no_trail)).tone(tone(!s.no_trail)), None),
                (Card::new("saga:main", "Replace Lantern").value("§7Get a new lantern if yours is lost").tone(Tone::Grey), None),
                (Card::new("flint_panels:home", "Return to Hearth").value("§710 min cooldown, unavailable in combat").tone(Tone::Blue), None),
                (Card::new("flint_panels:star", "Your Plot").value("§7Get stakes to mark out or move your plot").tone(Tone::Grey), None),
                (Card::new("flint_panels:power", "Story Mode").value(if s.away { "§7Paused" } else { "§aActive" }).tone(tone(!s.away)), None),
            ]
        }
    }
}

pub fn journal(e: &Eyes, tab: Tab) -> Panel {
    let cards = rows(e, tab).into_iter().map(|r| r.0).collect();
    let mut p = Panel::new("The Long Quiet", Body::Rows(cards));
    let n = e.save.chapter(e.story);
    p.right = if n > 0 { format!("Chapter {n}") } else { String::new() };
    p.note = match tab {
        Tab::Story => "§7Main questline".into(),
        Tab::Side => {
            let count = e.save.favours(e.story);
            format!("§7{count} side {} completed", if count == 1 { "quest" } else { "quests" })
        }
        Tab::Echoes => format!("§7{}/{} echoes found", e.save.echoes.len(), e.story.echoes.keys().filter(|k| (e.runs)(k.split(':').next().unwrap_or(""))).count()),
        Tab::People => "§7People you've met".into(),
        Tab::Options => "§7Journal settings".into(),
    };
    p.tabs = TABS.iter().map(|(t, icon, name)| Card::new(icon, name).tone(if *t == tab { Tone::Gold } else { Tone::Grey })).collect();
    p
}

pub fn person(e: &Eyes, id: &str) -> Panel {
    let Some(who) = e.story.person(id) else { return Panel::new("", Body::Text(String::new())) };
    let mut p = Panel::new(&who.name, Body::Text(format!("§7{}§r\n\n{}", who.line, who.about)));
    p.foot = vec![foot("flint_panels:left", "Back", Tone::Grey)];
    p
}

/// Somebody asks whether they may live there too.
pub fn share(name: &str) -> Panel {
    let mut p = Panel::new("Your House", Body::Text(format!("§6{name}§r would like to live here with you.\n\nThey could build, place and take away blocks on your plot, just as you can.")));
    p.foot = vec![foot("flint_panels:star", "Welcome in", Tone::Green), foot("flint_panels:close", "Not now", Tone::Grey)];
    p
}

/// What to call the Quiet.
pub const NAMES: [&str; 4] = ["Lio", "Silence", "Ilse", "Maren"];
pub const TRUE_NAME: usize = 2;

pub fn name_it() -> Panel {
    let mut p = Panel::new("Speak Its Name", Body::Text("It kneels before you, faceless, head tilted like a child waiting to be called inside.\n\nYou've carried one name your whole life, buried so deep you forgot it existed. I and L carved into a door. S and E painted on a kite.\n\n§6What is its name?".into()));
    p.foot = NAMES.iter().map(|n| foot("saga:talk", n, Tone::Blue)).collect();
    p
}

/// `landmarks:sitting_colossus` as `Sitting Colossus`.
pub fn title_of(id: &str) -> String {
    let id = id.split_once(':').map_or(id, |p| p.1);
    id.split('_').map(|w| if matches!(w, "of" | "the") { w.to_string() } else { w.chars().next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + &w[c.len_utf8()..]) }).collect::<Vec<_>>().join(" ")
}

/// A line cut so that it fits on the board at the side of the screen.
pub fn cut(text: &str, most: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for w in plain(text).split_whitespace() {
        let last = out.last_mut().expect("a line");
        if last.is_empty() {
            last.push_str(w);
        } else if last.chars().count() + 1 + w.chars().count() <= most {
            last.push(' ');
            last.push_str(w);
        } else {
            out.push(w.into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Active;

    #[test]
    fn lines_are_cut_between_words() {
        assert_eq!(cut("Ring the Bell of Morning", 12), ["Ring the", "Bell of", "Morning"]);
        assert_eq!(title_of("landmarks:sitting_colossus"), "Sitting Colossus");
    }

    #[test]
    fn everything_said_fits_on_the_screens() {
        let story = Story::load().unwrap();
        let name = "A_Player_Of_16__";
        let mut bad = Vec::new();
        for q in &story.quests {
            let all = q.offer.iter().chain(&q.done).chain(q.say.values().flatten());
            for page in all {
                let p = talk("Captain Ines Halloran", "saga:ines", &words(page, name), true, &Then::Offer(q.id.clone()), &q.yes);
                if !panels::whole(&p) || page.len() > 700 {
                    bad.push(format!("{}: {page}", q.id));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Every page, with nothing begun, with every quest at each of its steps, and with all done.
    #[test]
    fn every_page_opens_on_both_editions() {
        let story = Story::load().unwrap();
        let runs = |_: &str| true;
        let name = "A_Player_Of_16__";
        let mut saves = vec![Save::default()];
        for stage in 0..=story.quests.iter().map(|q| q.steps.len()).max().unwrap() {
            let mut s = Save::default();
            for q in &story.quests {
                let stage = stage.min(q.steps.len());
                let have = q.steps.get(stage).map_or(Vec::new(), |s| s.iter().map(|t| t.target()).collect());
                s.active.insert(q.id.clone(), Active { stage, have });
            }
            saves.push(s);
        }
        let done = story.quests.iter().map(|q| q.id.clone()).collect();
        saves.push(Save { done, echoes: story.echoes.keys().cloned().collect(), ..Save::default() });
        let mut bad = Vec::new();
        for save in &saves {
            let e = Eyes { story: &story, save, runs: &runs, name };
            for (tab, ..) in TABS {
                // What a row is about may be cut, but not its name and what is to do.
                bad.extend(rows(&e, tab).into_iter().filter(|(c, _)| c.name.chars().count() + c.value.chars().count() > 200).map(|(c, _)| c.name));
                bad.extend(panels::too_long(&journal(&e, tab)));
            }
            bad.extend(story.quests.iter().flat_map(|q| panels::too_long(&quest(&e, &q.id))));
            for p in &story.people {
                let picks: Vec<Pick> = story.quests.iter().filter(|q| q.giver == p.id).map(|q| Pick::Quest(q.id.clone())).chain([Pick::Chat, Pick::Trade, Pick::Bye]).collect();
                bad.extend(panels::too_long(&ask(&e, &p.id, &picks)).into_iter().chain(panels::too_long(&person(&e, &p.id))));
            }
        }
        bad.extend(panels::too_long(&name_it()).into_iter().chain(panels::too_long(&share(name))));
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
