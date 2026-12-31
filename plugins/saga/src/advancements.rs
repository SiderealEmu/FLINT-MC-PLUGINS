//! What the story earns on the advancements screen. A chapter shows only once it is over, so
//! that nothing is given away.

use crate::content::{LANTERN, PAGE, RECKONING, RIBBON};
use crate::progress::Save;
use crate::story::Story;
use feats::Feat;
use flint_plugin::prelude::*;

/// Side quests done and echoes heard.
const FAVOURS: [(u32, &str); 3] = [(1, "favour"), (15, "favours_15"), (50, "favours_50")];
const ECHOES: [(u32, &str); 3] = [(1, "echo"), (20, "echoes_20"), (60, "echoes_60")];
const CHAPTERS: [(&str, &str); 11] = [
    (LANTERN, "Complete Chapter 1"),
    (RIBBON, "Complete Chapter 2"),
    ("minecraft:clock", "Complete Chapter 3"),
    ("minecraft:chiseled_bookshelf", "Complete Chapter 4"),
    ("minecraft:lodestone", "Complete Chapter 5"),
    ("minecraft:feather", "Complete Chapter 6"),
    ("minecraft:blaze_powder", "Complete Chapter 7"),
    ("minecraft:nautilus_shell", "Complete Chapter 8"),
    ("minecraft:ender_eye", "Complete Chapter 9"),
    ("minecraft:bell", "Complete Chapter 10"),
    (PAGE, "Complete the main story"),
];

pub fn all(story: &Story) -> Vec<Feat> {
    let mut v = vec![Feat::tab(LANTERN, "The Long Quiet", "Follow the story of the Hearth")];
    let mut parent = "root".to_string();
    for (n, (icon, about)) in CHAPTERS.iter().enumerate() {
        let id = format!("chapter/{}", n + 1);
        let title = story.chapters.get(n).map_or("", |c| c.title.as_str());
        let f = Feat::new(&id, &parent, icon, title, about);
        v.push(match n {
            0 => f,
            10 => f.challenge().hidden(),
            _ => f.goal().hidden(),
        });
        parent = id;
    }
    v.extend([
        Feat::new("mercy", "chapter/9", RECKONING, "Lio", "Close the book without a fight").goal().hidden(),
        Feat::new("favour", "root", "minecraft:bread", "Happy to Help", "Complete your first side quest"),
        Feat::new("favours_15", "favour", "minecraft:cookie", "Good Neighbor", "Complete 15 side quests").goal(),
        Feat::new("favours_50", "favours_15", "minecraft:cake", "They Know Your Name", "Complete 50 side quests").challenge(),
        Feat::new("contract", "favour", "minecraft:paper", "Signed and Sealed", "Complete a contract"),
        Feat::new("echo", "root", "minecraft:amethyst_shard", "Did You Hear That?", "Hold Maren's Lantern at an ancient site to hear an echo"),
        Feat::new("echoes_20", "echo", "minecraft:amethyst_cluster", "A Good Listener", "Discover 20 echoes").goal(),
        Feat::new("echoes_60", "echoes_20", "minecraft:sculk_shrieker", "The World Remembers", "Discover 60 echoes").challenge(),
    ]);
    v
}

/// Gives a player what their story so far is worth. Also when they join, for what they did
/// before there were advancements.
pub fn earned(story: &Story, save: &Save) -> Vec<String> {
    let mut out = Vec::new();
    for n in 1..=CHAPTERS.len() as u32 {
        let mut quests = story.quests.iter().filter(|q| q.main() && !q.aside && q.chapter == n).peekable();
        if quests.peek().is_some() && quests.all(|q| save.done.contains(&q.id)) {
            out.push(format!("chapter/{n}"));
        }
    }
    if save.choices.get("corvin").is_some_and(|c| c == "spare") {
        out.push("mercy".into());
    }
    if !save.contracts.is_empty() {
        out.push("contract".into());
    }
    let (favours, echoes) = (save.favours(story), save.echoes.len() as u32);
    out.extend(FAVOURS.iter().filter(|f| favours >= f.0).chain(ECHOES.iter().filter(|e| echoes >= e.0)).map(|f| f.1.to_string()));
    out
}

pub fn give(p: &Player, story: &Story, save: &Save) {
    for id in earned(story, save) {
        feats::give(p, &format!("saga:{id}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_right_and_can_be_earned() {
        let story = Story::load().unwrap();
        let all = all(&story);
        assert_eq!(feats::problems(&all), [""; 0]);
        assert_eq!(story.chapters.len(), CHAPTERS.len());
        assert!(earned(&story, &Save::default()).is_empty());
        let mut save = Save { done: story.quests.iter().filter(|q| !q.contract).map(|q| q.id.clone()).collect(), echoes: story.echoes.keys().cloned().collect(), ..Save::default() };
        save.choices.insert("corvin".into(), "spare".into());
        save.contracts.insert("contract/x".into(), 1);
        let got = earned(&story, &save);
        assert_eq!(got.len(), all.len() - 1, "{got:?}");
        assert!(got.iter().all(|g| all.iter().any(|f| f.id == *g)));
    }
}
