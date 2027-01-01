//! What a quest asks for. In the story's files each is one line: the kind, its words, and after
//! a bar what the player reads:
//!
//! ```text
//! have minecraft:oak_log,#minecraft:logs 16 | Gather 16 logs
//! ?create adv create:water_wheel | Turn a water wheel
//! !create give minecraft:iron_ingot 16 orla | Bring Orla 16 iron ingots
//! ```
//!
//! `?plugin` in front: only when that plugin runs. `!plugin`: only when it does not. So the story
//! can be played through with any of the other plugins missing. `?hearth:inn:1`: only as long as
//! nobody has brought what the first part of the inn takes.

use std::borrow::Cow;

/// Something players do that is counted, whatever it is done to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Fish,
    Breed,
    Tame,
    Enchant,
    Trade,
    Sleep,
    /// Waystones found.
    Stone,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Goal {
    /// Talk to somebody.
    Talk(String),
    /// Hold so many of any of these (they stay the player's).
    Have(Items, u32),
    /// Bring them to somebody, who keeps them.
    Give(Items, u32, String),
    Craft(Items, u32),
    Eat(Items, u32),
    Place(Items, u32),
    Break(Items, u32),
    /// Beat so many of a kind (see `Foe`).
    Kill(Foe, u32),
    /// Win against one of the bosses that wait in a place: the kind of its mob or its name.
    Beat(String),
    /// Go to the nearest place of a kind.
    Find(String),
    /// Go to one of the story's own places, and how near.
    Go(String, u32),
    /// Use the lodestone, bell or fire of the story's own places.
    Touch(String),
    Advancement(String),
    /// So many of these advancements.
    Advancements(Vec<String>, u32),
    /// One of these seasons (the Seasons plugin's).
    Season(Vec<String>),
    /// Be out in one of these kinds of weather: Tempest's, or the game's `rain` and `thunderstorm`.
    Weather(Vec<String>),
    /// Look at one of the story's places from afar, through a spyglass.
    Spy(String),
    /// What other plugins say a player did (`saga:did`): added up, or the most at once.
    Did { what: String, n: u32, most: bool },
    /// A level in a skill of the Skills plugin, or `total`, or `any`.
    Skill(String, u32),
    Deed(Deed, u32),
    /// So many different biomes.
    Biomes(u32),
    /// A biome whose id has one of these words in it.
    Biome(Vec<String>),
    Dimension(String),
    Above(i32),
    Below(i32),
    /// Be out under the sky when the sun comes up, at least so high.
    Sunrise(i32),
    /// Run a command, by its first word.
    Run(Vec<String>),
    /// See a part of one of the Hearth's houses go up: which house, and which part, from 1.
    Build(String, u32),
    /// Have a plot of one's own near the Hearth.
    Plot,
    /// Stand in one's own house, and it has this: one of `homes::ASKS`.
    Home(String),
    /// Hold the village, or a place, against what comes.
    Stand(String),
    /// Echoes heard at landmarks, over the whole story.
    Echoes(u32),
    /// So many side quests done, over the whole story.
    Favours(u32),
    /// Decide something: the flag it is kept under, and what there is to choose from.
    Choose(String, Vec<(String, String)>),
    /// The last fight.
    Finale,
}

/// Items or blocks by id, tag (`#minecraft:logs`) or beginning (`armsmaster:*`).
#[derive(Clone, Debug, PartialEq)]
pub struct Items(pub Vec<String>);

/// Whom to beat.
#[derive(Clone, Debug, PartialEq)]
pub enum Foe {
    Any,
    /// The dead that walk: zombies, skeletons and their kin.
    Dead,
    /// The mini-bosses of Unique Mobs.
    Starred,
    /// The stronger monsters of Emberdeep.
    Elite,
    Kinds(Vec<String>),
    Named(String),
}

/// One line of a quest.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub goal: Goal,
    pub text: String,
    /// The plugin it takes, and whether it takes it or takes its absence.
    pub needs: Option<(String, bool)>,
}

fn list(words: &str) -> Vec<String> {
    words.split(',').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

impl Items {
    pub fn read(words: &str) -> Result<Items, String> {
        let l = list(words);
        match l.iter().find(|w| !w.contains(':')) {
            Some(w) => Err(format!("{w} has no namespace")),
            None if l.is_empty() => Err("no items".into()),
            None => Ok(Items(l)),
        }
    }

    /// Whether an id is one of them; `tag` knows which ids a tag has.
    pub fn holds(&self, id: &str, tag: &dyn Fn(&str, &str) -> bool) -> bool {
        self.0.iter().any(|w| match (w.strip_prefix('#'), w.strip_suffix('*')) {
            (Some(t), _) => tag(id, t),
            (_, Some(start)) => id.starts_with(start),
            _ => w == id,
        })
    }
}

impl Foe {
    pub fn read(word: &str) -> Foe {
        match word {
            "any" => Foe::Any,
            "dead" => Foe::Dead,
            "starred" => Foe::Starred,
            "elite" => Foe::Elite,
            w if w.starts_with("name:") => Foe::Named(w[5..].replace('_', " ")),
            w => Foe::Kinds(list(w)),
        }
    }

    pub fn is(&self, kind: &str, name: Option<&str>) -> bool {
        let kind = &like(kind);
        let short = kind.strip_prefix("minecraft:").unwrap_or(kind);
        let name = plain(name.unwrap_or(""));
        match self {
            Foe::Any => true,
            Foe::Dead => ["zombie", "zombie_villager", "husk", "drowned", "frostbite", "skeleton", "stray", "bogged", "parched", "wither_skeleton", "zombified_piglin", "saga:hushed", "saga:hushed_archer", "saga:herald"].contains(&short),
            Foe::Starred => name.contains('★'),
            Foe::Elite => ELITES.iter().any(|e| name.contains(e)),
            Foe::Kinds(k) => k.iter().any(|w| w == kind || w.strip_suffix('*').is_some_and(|s| kind.starts_with(s))),
            Foe::Named(n) => name.contains(n.as_str()),
        }
    }
}

/// What a mob counts as: Unique Mobs has creatures come in place of the game's spiders, creepers and dead, and Broadside
/// has dead sailors.
pub fn like(kind: &str) -> Cow<'_, str> {
    if kind.starts_with("broadside:bone") {
        return "minecraft:skeleton".into();
    }
    let Some(own) = kind.strip_prefix("uniquemobs:") else { return kind.into() };
    match own {
        "dreadweave" | "weaverling" | "mosscrawl" | "glowspin" | "dunestalk" | "rimecrawl" => "minecraft:spider".into(),
        "rattler" => "minecraft:skeleton".into(),
        "gravecrawl" => "minecraft:zombie".into(),
        _ if own.starts_with("fuse") || own.ends_with("fuse") => "minecraft:creeper".into(),
        _ => kind.into(),
    }
}

/// Emberdeep's stronger monsters, who are known by their names.
const ELITES: [&str; 10] = ["Prism Piglin", "Ash Stalker", "Fen Stinger", "Dune Reaver", "Charwood Burner", "Silkweaver", "Rift Spawn", "Rimebound", "Gilded Champion", "Spire Watcher"];

/// A text without its colour codes.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

impl Task {
    pub fn read(line: &str) -> Result<Task, String> {
        let bad = |why: &str| format!("\"{line}\": {why}");
        let (what, text) = line.split_once(" | ").ok_or_else(|| bad("no words for the player"))?;
        let mut w: Vec<&str> = what.split_whitespace().collect();
        let needs = match w.first().and_then(|f| f.strip_prefix('?').map(|p| (p, true)).or(f.strip_prefix('!').map(|p| (p, false)))) {
            Some((p, there)) => {
                w.remove(0);
                Some((p.to_string(), there))
            }
            None => None,
        };
        let number = |i: usize| w.get(i).map_or(Ok(1), |n| n.parse::<u32>().map_err(|_| bad("not a number")));
        let height = |i: usize| w.get(i).and_then(|n| n.parse::<i32>().ok()).ok_or_else(|| bad("which height?"));
        let word = |i: usize| w.get(i).map(|s| s.to_string()).ok_or_else(|| bad("a word is missing"));
        let items = |i: usize| Items::read(w.get(i).copied().unwrap_or("")).map_err(|e| bad(&e));
        let deed = |d| Ok::<Goal, String>(Goal::Deed(d, number(1)?));
        let goal = match *w.first().ok_or_else(|| bad("empty"))? {
            "talk" => Goal::Talk(word(1)?),
            "have" => Goal::Have(items(1)?, number(2)?),
            "give" => Goal::Give(items(1)?, number(2)?, word(3)?),
            "craft" => Goal::Craft(items(1)?, number(2)?),
            "eat" => Goal::Eat(items(1)?, number(2)?),
            "place" => Goal::Place(items(1)?, number(2)?),
            "break" => Goal::Break(items(1)?, number(2)?),
            "kill" => Goal::Kill(Foe::read(&word(1)?), number(2)?),
            "beat" => Goal::Beat(word(1)?),
            "find" => Goal::Find(word(1)?),
            "go" => Goal::Go(word(1)?, w.get(2).map_or(Ok(12), |_| number(2))?),
            "touch" => Goal::Touch(word(1)?),
            "adv" => Goal::Advancement(word(1)?),
            "advs" => {
                let (ids, n) = (list(&word(1)?), number(2)?);
                if (ids.len() as u32) < n {
                    return Err(bad("more than there are"));
                }
                Goal::Advancements(ids, n)
            }
            "season" => Goal::Season(list(&word(1)?)),
            "weather" => Goal::Weather(list(&word(1)?)),
            "spy" => Goal::Spy(word(1)?),
            "did" => Goal::Did { what: word(1)?, n: number(2)?, most: false },
            "most" => Goal::Did { what: word(1)?, n: number(2)?, most: true },
            "skill" => Goal::Skill(word(1)?, number(2)?),
            "fish" => deed(Deed::Fish)?,
            "breed" => deed(Deed::Breed)?,
            "tame" => deed(Deed::Tame)?,
            "enchant" => deed(Deed::Enchant)?,
            "trade" => deed(Deed::Trade)?,
            "sleep" => deed(Deed::Sleep)?,
            "stones" => deed(Deed::Stone)?,
            "biomes" => Goal::Biomes(number(1)?),
            "biome" => Goal::Biome(list(&word(1)?)),
            "dim" => Goal::Dimension(word(1)?),
            "above" => Goal::Above(height(1)?),
            "below" => Goal::Below(height(1)?),
            "sunrise" => Goal::Sunrise(height(1)?),
            "run" => Goal::Run(list(&word(1)?)),
            "build" => Goal::Build(word(1)?, number(2)?),
            "plot" => Goal::Plot,
            "home" => match word(1)? {
                w if crate::homes::ASKS.contains(&w.as_str()) => Goal::Home(w),
                _ => return Err(bad("no house is asked for that")),
            },
            "stand" => Goal::Stand(word(1)?),
            "echoes" => Goal::Echoes(number(1)?),
            "favours" => Goal::Favours(number(1)?),
            "choose" => {
                let options = w.get(2..).unwrap_or(&[]).join(" ");
                let options: Vec<(String, String)> = options.split(';').filter_map(|o| o.split_once('=')).map(|(k, t)| (k.trim().to_string(), t.trim().to_string())).collect();
                if options.len() < 2 || options.len() > 4 {
                    return Err(bad("two to four choices, `key=words; key=words`"));
                }
                Goal::Choose(word(1)?, options)
            }
            "finale" => Goal::Finale,
            _ => return Err(bad("no such kind")),
        };
        let needs = needs.or_else(|| own_plugin(&goal).map(|p| (p, true)));
        Ok(Task { goal, text: text.trim().to_string(), needs })
    }

    /// The place in the world it is about, as `find` names it.
    pub fn place(&self) -> Option<String> {
        match &self.goal {
            Goal::Find(p) => Some(p.clone()),
            Goal::Beat(b) => home_of(b).map(str::to_string),
            _ => None,
        }
    }

    /// How many it takes.
    pub fn target(&self) -> u32 {
        match &self.goal {
            Goal::Have(_, n) | Goal::Give(_, n, _) | Goal::Craft(_, n) | Goal::Eat(_, n) | Goal::Place(_, n) | Goal::Break(_, n) | Goal::Kill(_, n) | Goal::Skill(_, n) | Goal::Deed(_, n) | Goal::Advancements(_, n) | Goal::Biomes(n) | Goal::Echoes(n) | Goal::Favours(n) => *n,
            Goal::Did { n, .. } => *n,
            // In hundredths.
            Goal::Build(..) => 100,
            _ => 1,
        }
    }

    /// Whether it counts here: the plugin it is about runs. `runs` is asked about places too
    /// (`landmarks:windmill`): no when the world has none and none could be built.
    pub fn counts(&self, runs: &dyn Fn(&str) -> bool) -> bool {
        self.needs.as_ref().is_none_or(|(p, there)| runs(p) == *there) && self.place().is_none_or(|p| runs(&p))
    }

    /// Whether it takes the part of another task of its step, whose place the world does not have.
    fn stands_in(&self, step: &[Task], runs: &dyn Fn(&str) -> bool) -> bool {
        let Some((plugin, false)) = &self.needs else { return false };
        step.iter().filter_map(Task::place).any(|p| p.split(':').next() == Some(plugin) && !runs(&p)) && self.place().is_none_or(|p| runs(&p))
    }

}

/// The tasks of a step that count here, with their numbers in it.
pub fn counting<'t>(step: &'t [Task], runs: &dyn Fn(&str) -> bool) -> Vec<(usize, &'t Task)> {
    step.iter().enumerate().filter(|(_, t)| t.counts(runs) || t.stands_in(step, runs)).collect()
}

/// The plugin without which a goal cannot be reached, if it is only about one.
fn own_plugin(goal: &Goal) -> Option<String> {
    let of = |id: &str| id.trim_start_matches('#').split(':').next().filter(|p| !matches!(*p, "minecraft" | "saga")).map(str::to_string);
    let all = |ids: &[String]| {
        let first = of(ids.first()?)?;
        ids.iter().all(|i| of(i).as_ref() == Some(&first)).then_some(first)
    };
    match goal {
        Goal::Have(i, _) | Goal::Give(i, ..) | Goal::Craft(i, _) | Goal::Eat(i, _) | Goal::Place(i, _) | Goal::Break(i, _) => all(&i.0),
        Goal::Kill(Foe::Kinds(k), _) => all(k),
        Goal::Kill(Foe::Starred, _) => Some("uniquemobs".into()),
        Goal::Kill(Foe::Elite, _) => Some("emberdeep".into()),
        Goal::Beat(id) | Goal::Find(id) | Goal::Advancement(id) => of(id),
        Goal::Advancements(ids, _) => all(ids),
        Goal::Season(_) => Some("seasons".into()),
        Goal::Weather(_) => Some("tempest".into()),
        Goal::Did { what, .. } => of(what),
        Goal::Skill(..) => Some("skills".into()),
        Goal::Deed(Deed::Stone, _) => Some("waystones".into()),
        _ => None,
    }
}

/// Where each of the bosses waits.
pub fn home_of(boss: &str) -> Option<&'static str> {
    Some(match boss {
        "landmarks:stonewarden" => "landmarks:sitting_colossus",
        "landmarks:rootmother" => "landmarks:elder_tree",
        "landmarks:undefeated" => "landmarks:grand_colosseum",
        "landmarks:winterqueen" => "landmarks:frost_citadel",
        "landmarks:devourer" => "landmarks:sun_ziggurat",
        "landmarks:regent" => "landmarks:skyhold",
        "landmarks:choirmaster" => "landmarks:sunken_cathedral",
        "landmarks:king_below" => "landmarks:deep_hold",
        "landmarks:watcher" => "landmarks:black_monolith",
        "landmarks:gravekeeper" => "landmarks:ruined_abbey",
        "landmarks:captain" => "landmarks:ghost_galleon",
        "landmarks:corsair" => "landmarks:sky_corsair",
        "landmarks:forgemaster" => "landmarks:deep_forge",
        "landmarks:broodmother" => "landmarks:spider_nest",
        "landmarks:baron" => "landmarks:bandit_fort",
        "landmarks:arcanist" => "landmarks:mage_tower",
        "landmarks:chief" => "landmarks:old_castle",
        "lastlight:nameless" => "lastlight:unwritten_archive",
        "lastlight:vesper" => "lastlight:starfall_crown",
        "lastlight:shardqueen" => "lastlight:shattered_court",
        "lastlight:shepherd" => "lastlight:dragon_graveyard",
        "lastlight:astronomer" => "lastlight:observatory",
        "fathoms:kraken" => "fathoms:krakens_maw",
        "fathoms:empress" => "fathoms:sunken_city",
        "fathoms:foreman" => "fathoms:deep_station",
        "emberdeep:cinder_king" => "emberdeep:cinder_citadel",
        "emberdeep:pale_abbot" => "emberdeep:pale_reliquary",
        "emberdeep:slagbeast" => "emberdeep:ember_foundry",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read() {
        let t = Task::read("?create give minecraft:iron_ingot,create:*  16 orla | Bring iron").unwrap();
        assert_eq!(t.needs, Some(("create".into(), true)));
        assert_eq!((t.target(), t.text.as_str()), (16, "Bring iron"));
        let Goal::Give(items, _, who) = &t.goal else { panic!() };
        assert_eq!(who, "orla");
        assert!(items.holds("create:zinc", &|_, _| false) && !items.holds("minecraft:gold_ingot", &|_, _| false));
        assert!(t.counts(&|p| p == "create") && !t.counts(&|_| false));
        let t = Task::read("choose mercy spare=Let him go; fight=Stand your ground | Decide").unwrap();
        assert_eq!(t.goal, Goal::Choose("mercy".into(), vec![("spare".into(), "Let him go".into()), ("fight".into(), "Stand your ground".into())]));
        let t = Task::read("advs townsfolk:found/a,townsfolk:found/b 2 | Both").unwrap();
        assert_eq!((t.needs.as_ref().unwrap().0.as_str(), t.target()), ("townsfolk", 2));
        assert_eq!(Task::read("!tempest weather rain | Get wet").unwrap().needs, Some(("tempest".into(), false)));
        assert!(Task::read("advs a:b 2 | x").is_err());
        assert!(Task::read("dance | x").is_err() && Task::read("have bread 2 | x").is_err() && Task::read("talk maren").is_err());
    }

    #[test]
    fn foes_are_told_apart() {
        assert!(Foe::read("starred").is("minecraft:zombie", Some("§6Harold the Butcher §6★★")));
        assert!(!Foe::read("starred").is("minecraft:zombie", None));
        assert!(Foe::read("dead").is("minecraft:husk", None) && !Foe::read("dead").is("minecraft:creeper", None));
        assert!(Foe::read("minecraft:spider,minecraft:cave_spider").is("uniquemobs:mosscrawl", None) && Foe::read("dead").is("uniquemobs:rattler", None));
        assert!(Foe::read("dead").is("broadside:bones1", None) && !Foe::read("dead").is("broadside:tar1", None));
        assert!(Foe::read("minecraft:creeper").is("uniquemobs:fuseling", None) && Foe::read("minecraft:creeper").is("uniquemobs:stormfuse", None));
        assert!(Foe::read("landmarks:*").is("landmarks:baron", None));
        assert!(Foe::read("name:The_Cinder_King").is("minecraft:blaze", Some("§6The Cinder King")));
    }
}
