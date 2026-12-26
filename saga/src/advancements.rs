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
    (LANTERN, "Reach the end of chapter 1"),
    (RIBBON, "Reach the end of chapter 2"),
    ("minecraft:clock", "Reach the end of chapter 3"),
    ("minecraft:chiseled_bookshelf", "Reach the end of chapter 4"),
    ("minecraft:lodestone", "Reach the end of chapter 5"),
    ("minecraft:feather", "Reach the end of chapter 6"),
    ("minecraft:blaze_powder", "Reach the end of chapter 7"),
    ("minecraft:nautilus_shell", "Reach the end of chapter 8"),
    ("minecraft:ender_eye", "Reach the end of chapter 9"),
    ("minecraft:bell", "Reach the end of chapter 10"),
    (PAGE, "Reach the end of the story"),
];

pub fn all(story: &Story) -> Vec<Feat> {
    let mut v = vec![Feat::tab(LANTERN, "The Long Quiet", "Somebody still writes the names down")];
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
        Feat::new("mercy", "chapter/9", RECKONING, "Lio", "Close the book instead").goal().hidden(),
        Feat::new("favour", "root", "minecraft:bread", "Happy to Help", "Do somebody a favour: end a side quest"),
        Feat::new("favours_15", "favour", "minecraft:cookie", "Good Neighbour", "End fifteen side quests").goal(),
        Feat::new("favours_50", "favours_15", "minecraft:cake", "They Know Your Name", "End fifty side quests").challenge(),
        Feat::new("contract", "favour", "minecraft:paper", "Signed and Sealed", "Fulfil a contract"),
        Feat::new("echo", "root", "minecraft:amethyst_shard", "Did You Hear That?", "Hear an echo in an old place, with the lantern on you"),
        Feat::new("echoes_20", "echo", "minecraft:amethyst_cluster", "A Good Listener", "Hear twenty echoes").goal(),
        Feat::new("echoes_60", "echoes_20", "minecraft:sculk_shrieker", "The World Remembers", "Hear sixty echoes").challenge(),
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
