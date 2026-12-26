//! The encounters. Each has people of its own, a way of its own to be noticed, and rules that no
//! other one has. How they talk: short, like people who have somewhere to be. Nobody explains
//! the world, and nobody says what the player can see for themselves.

mod again;
mod beasts;
mod craft;
mod fields;
mod fights;
mod games;
mod night;
mod odd;
mod road;
mod sky;
mod wild;
mod with;

use crate::stage::{Play, Stage};
use flint_plugin::prelude::ItemStack;

/// Where an encounter can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Open, dry, wild ground in the overworld.
    Road,
    /// The same, beside water.
    Shore,
    /// On open water, for somebody in a boat.
    Sea,
    /// Below the ground.
    Deep,
    Nether,
    /// In one of the places `content::SITES` names, a little after somebody came there.
    Site(&'static str),
    /// High up, for somebody on an airship.
    Aloft,
    /// Where somebody just arrived from far away, by waystone.
    Arrival,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Any,
    Day,
    /// From dusk on.
    Night,
}

pub struct Scene {
    pub id: &'static str,
    /// What the journal calls it.
    pub title: &'static str,
    /// What the journal says of it, once it took place.
    pub about: &'static str,
    /// An item for its picture there.
    pub icon: &'static str,
    pub place: Place,
    pub when: When,
    /// How much even ground it needs, in blocks each way.
    pub room: f64,
    /// How far ahead of the player it is.
    pub far: f64,
    /// Only for somebody who did this, and after it was given some time.
    pub after: Option<&'static str>,
    /// It needs one of these plugins. Empty: it is there on any server.
    pub with: &'static [&'static str],
    /// It needs this season where the player is ("any": some season at all), as the plugin Seasons tells it.
    pub season: Option<&'static str>,
    /// Somebody may get hurt.
    pub fight: bool,
    pub play: fn(Stage) -> Play,
}

macro_rules! scene {
    ($id:literal, $title:literal, $icon:literal, $place:expr, $when:ident, $room:literal, $far:literal, $play:path, $about:literal $(, after = $after:literal)? $(, fight = $fight:literal)? $(, with = $with:expr)? $(, season = $season:literal)?) => {
        Scene {
            id: $id, title: $title, about: $about, icon: concat!("minecraft:", $icon), place: $place, when: When::$when, room: $room, far: $far,
            after: None$(.or(Some($after)))?,
            fight: false $(|| $fight)?,
            with: { let _with: &'static [&'static str] = &[]; $(let _with: &'static [&'static str] = &$with;)? _with },
            season: None$(.or(Some($season)))?,
            play: |s| Box::pin($play(s)),
        }
    };
}

pub static SCENES: std::sync::LazyLock<Vec<Scene>> = std::sync::LazyLock::new(|| {
    use Place::*;
    vec![
        scene!("letter", "Before She Leaves", "paper", Road, Day, 3.0, 30.0, road::letter, "A courier with a bad ankle, a letter, and somebody who would not wait much longer."),
        scene!("cart", "Put Your Back Into It", "chest_minecart", Road, Day, 5.0, 36.0, road::cart, "A cart on its side, and a man who asked for a hand. It is not always only a cart."),
        scene!("loose_horse", "Stop That Horse", "saddle", Road, Day, 5.0, 34.0, road::loose_horse, "She does not like to be run at. Nobody does."),
        scene!("child", "Ready or Not", "cookie", Road, Day, 3.0, 28.0, road::child, "Somebody was very good at hide-and-seek."),
        scene!("prisoner", "He Says He Didn't", "lead", Road, Day, 4.0, 34.0, road::prisoner, "A guard, a man on a rope, and two stories."),
        scene!("mapmaker", "Roughly Here", "map", Road, Any, 3.0, 30.0, road::mapmaker, "A mapmaker with three questions. She wrote down whatever she was told."),
        scene!("glass", "Careful, Careful", "glass_pane", Road, Day, 5.0, 30.0, road::glass, "Two men, one very large pane of glass, and you."),
        scene!("tonic", "Fenwick's Fortifying Tonic", "honey_bottle", Road, Day, 3.0, 32.0, road::tonic, "The first sip is free."),
        scene!("brothers", "Whose Cow", "milk_bucket", Road, Day, 5.0, 34.0, road::brothers, "Two brothers, one cow. They wanted a judge."),
        scene!("pot_shots", "Pot Shots", "snowball", Road, Day, 6.0, 34.0, games::pot_shots, "Three pots on a fence and eight snowballs."),
        scene!("cups", "Find the Emerald", "emerald", Road, Any, 3.0, 30.0, games::cups, "Three cups. Keep your eyes on the right one, and on his hands."),
        scene!("race", "To the Flag", "leather_boots", Road, Day, 3.0, 26.0, games::race, "Tam has never lost. Tam mentions it a lot."),
        scene!("duel", "First Touch", "iron_sword", Road, Any, 4.0, 32.0, games::duel, "Not before the bell."),
        scene!("stone_sword", "Whoso Pulleth", "stone_sword", Road, Day, 4.0, 34.0, games::stone_sword, "One emerald a pull. It is certainly not glued."),
        scene!("wolves", "The Man on the Rock", "bone", Road, Any, 5.0, 36.0, fights::wolves, "He had been up there since breakfast."),
        scene!("toll", "The Toll", "iron_axe", Road, Any, 4.0, 34.0, fights::toll, "A new toll, on a road that never had one.", fight = true),
        scene!("knight", "Sir Odo and the Bristleback", "shield", Road, Any, 4.0, 34.0, fights::knight, "He told everybody he would kill it. Then he met it.", fight = true),
        scene!("giant", "Let Him Sleep", "red_bed", Road, Any, 7.0, 44.0, fights::giant, "The ground was snoring."),
        scene!("pickpocket", "'Scuse Me", "string", Road, Day, 3.0, 24.0, fights::pickpocket, "Somebody bumped into you. Your pocket felt lighter."),
        scene!("bride", "Don't Look Round", "soul_lantern", Road, Night, 3.0, 22.0, night::bride, "She asked to be walked home, and for one other thing."),
        scene!("campfire", "Room by the Fire", "campfire", Road, Night, 4.0, 32.0, night::campfire, "An old hunter had a story, and some stew."),
        scene!("star", "Something Fell", "nether_star", Road, Night, 4.0, 46.0, night::star, "It was warm, and it wanted to go back up."),
        scene!("market", "The Lantern Market", "lantern", Road, Night, 5.0, 38.0, night::market, "Three stalls, no names, and prices one cannot explain."),
        scene!("funeral", "Hats Off", "dark_oak_door", Road, Night, 5.0, 28.0, night::funeral, "Four of them carried him. They did not speak."),
        scene!("scarecrow", "It Was Over There", "carved_pumpkin", Road, Any, 2.0, 40.0, odd::scarecrow, "It only stands in the field. It does not do anything. Look again."),
        scene!("double", "Somebody You Know", "glass", Road, Any, 4.0, 26.0, odd::double, "They stopped when you stopped."),
        scene!("well", "A Voice from the Well", "bucket", Road, Any, 4.0, 32.0, odd::well, "Somebody lives down there and would like it if you threw things in."),
        scene!("majesty", "Her Majesty", "egg", Road, Day, 4.0, 32.0, odd::majesty, "One kneels."),
        scene!("bees", "Don't Swat Them", "honeycomb", Road, Day, 2.0, 30.0, odd::bees, "He was looking for a pond. Any pond."),
        scene!("flute", "Quiet in the Back", "note_block", Road, Any, 5.0, 38.0, wild::flute, "A concert for foxes, rabbits, and whoever knows how to walk softly."),
        scene!("fox", "The White Fox", "sweet_berries", Road, Any, 2.0, 22.0, wild::fox, "She waited whenever you fell behind."),
        scene!("ten_paces", "Ten Paces", "iron_shovel", Road, Day, 5.0, 34.0, wild::ten_paces, "Hester had dug nine holes. All of them were in the wrong place."),
        scene!("angler", "The Big One", "fishing_rod", Shore, Any, 2.0, 30.0, wild::angler, "It was this big. This time somebody else saw it, too."),
        scene!("castaway", "On Holiday", "oak_boat", Sea, Any, 4.0, 34.0, wild::castaway, "A man on a raft who did not want to be saved."),
        scene!("knocker", "Knock, Knock", "raw_gold", Deep, Any, 0.0, 6.0, wild::knocker, "Something in the rock knocked first."),
        scene!("cards", "A Bad Hand", "gold_ingot", Nether, Any, 2.0, 22.0, wild::cards, "She was sure she could beat a piglin at cards."),
        scene!("tonic_again", "Fenwick, Running", "glass_bottle", Road, Day, 3.0, 28.0, again::tonic, "He had a very good reason, and three customers behind him.", after = "tonic"),
        scene!("brothers_again", "Whose Calf", "wheat", Road, Day, 5.0, 34.0, again::brothers, "The cow was settled. Then there was a calf.", after = "brothers"),
        scene!("magpie_again", "Honest Work", "beetroot", Road, Day, 4.0, 32.0, again::magpie, "Magpie sells vegetables now. She hates it.", after = "magpie"),
        scene!("wick_again", "What Wick Owes", "emerald", Road, Any, 3.0, 26.0, again::wick, "He had been keeping count.", after = "wick"),
        scene!("freed_again", "So, Did He?", "bread", Road, Day, 4.0, 32.0, again::freed, "The man you cut loose, some time later.", after = "freed", fight = true),
        // At places, and with what the other plugins bring.
        scene!("muster", "All Hands", "soul_lantern", Site("ghost_ship"), Any, 1.0, 6.0, with::muster, "The bosun called the names. Somebody had to answer for the ones who were not there.", with = ["landmarks"]),
        scene!("not_today", "Mr. Pettle Is Not Dead", "clock", Site("graves"), Any, 1.0, 7.0, with::not_today, "He only sat down for a minute, and then there was a lid.", with = ["landmarks"]),
        scene!("tall_tales", "Have You Heard This One", "honey_bottle", Site("inn"), Any, 1.0, 7.0, with::tall_tales, "Old Barnaby knows all about you. Most of it is wrong.", with = ["landmarks"]),
        scene!("the_cards", "One Emerald, One Future", "ender_eye", Site("fair"), Any, 1.0, 7.0, with::the_cards, "She turned over a card and told you what would happen next. She is never wrong.", with = ["landmarks"]),
        scene!("day_nine", "Day Nine", "stick", Site("maze"), Any, 0.0, 7.0, with::day_nine, "Percy went into the maze nine days ago. He has named the corners.", with = ["landmarks"]),
        scene!("hear_ye", "Hear Ye", "bell", Site("village"), Day, 1.0, 9.0, with::hear_ye, "It was a slow day for news, and then you walked in."),
        scene!("philippa", "Not in the Nether", "leather_boots", Site("raft"), Any, 1.0, 8.0, with::wife, "She was looking for a husband. A particular one.", with = ["landmarks", "fathoms"]),
        scene!("wet_floor", "Mind the Step", "prismarine_crystals", Site("drowned"), Any, 0.0, 7.0, with::wet_floor, "Ina has just done the floor. She has been doing it for ninety years."),
        scene!("auditor", "The Books Are Open", "writable_book", Site("ember"), Any, 1.0, 7.0, with::auditor, "He counted what you carried, to the last piece. He got it wrong on purpose.", with = ["emberdeep"]),
        scene!("one_missing", "Nine Thousand and Twelve", "spyglass", Site("end"), Any, 1.0, 8.0, with::one_missing, "Ilvane counts the stars. Some of them are shy.", with = ["lastlight"]),
        scene!("it_worked", "It Worked Yesterday", "copper_block", Road, Any, 4.0, 32.0, with::it_worked, "Six years, four hundred cogs, and one thing that it does perfectly.", with = ["create"]),
        scene!("old_master", "Do As I Say", "book", Road, Any, 3.0, 28.0, with::old_master, "Master Oren teaches one thing. He says it out loud, too.", with = ["skills"]),
        scene!("bounty", "I'll Go in the Back", "crossbow", Road, Any, 4.0, 32.0, with::bounty, "Harrow was after somebody dangerous, and very glad of the company.", fight = true, with = ["uniquemobs"]),
        scene!("no_name", "A Man without a Name", "name_tag", Road, Any, 3.0, 28.0, with::no_name, "He had one this morning. He has checked his pockets.", with = ["saga"]),
        scene!("periscope", "Are You a Whale", "milk_bucket", Sea, Any, 3.0, 9.0, with::periscope, "Something looked at your boat, from all sides, and then it asked.", with = ["tidewright"]),
        scene!("which_way", "Which Way Is Down", "red_wool", Aloft, Any, 0.0, 0.0, with::which_way, "He only went up to fix the weathercock. That was nineteen days ago.", with = ["skywright"]),
        scene!("queue", "There Is a Queue", "ender_pearl", Arrival, Any, 1.0, 4.0, with::queue, "Edwin wanted to go to Harrowgate. The stone had other ideas.", with = ["waystones"]),
        scene!("shoo", "Shoo!", "hay_block", Road, Day, 6.0, 32.0, fields::shoo, "Seven cabbages, three birds, and one minute.", with = ["homegrown"]),
        scene!("soup", "It Needs Something", "cauldron", Road, Any, 4.0, 30.0, fields::soup, "Her grandmother's soup, all but one thing. She could almost taste what it was.", with = ["homegrown"]),
        scene!("snowballs", "First to Three", "snow_block", Road, Day, 6.0, 30.0, fields::snowballs, "Nell and Otis had a wall, a plan, and a great many snowballs.", with = ["seasons"], season = "winter"),
        scene!("last_leaf", "Before It Lands", "leaf_litter", Road, Day, 5.0, 30.0, fields::last_leaf, "Catch three before they touch the ground, and you may wish for something.", with = ["seasons"], season = "autumn"),
        scene!("overslept", "What Did I Miss", "clock", Road, Any, 4.0, 28.0, fields::overslept, "He lay down for a minute, some months ago. He believes whatever he is shown.", with = ["seasons"], season = "any"),
        scene!("teeth", "He'th Got My Teeth", "bread", Road, Any, 5.0, 30.0, beasts::teeth, "A raccoon with a very good set of teeth. They were not his.", with = ["wilderkin"]),
        scene!("ducks", "One, Two, Three, Four", "feather", Road, Day, 5.0, 30.0, beasts::ducks, "There should have been five. The fifth was closer than you thought.", with = ["wilderkin"]),
        scene!("good_boy", "He Only Wants to Sniff", "lead", Road, Any, 5.0, 32.0, beasts::good_boy, "He is a good boy. He is as long as a cart. Do not move while he looks.", with = ["wilderkin"]),
        scene!("bushes", "One of These Is Not a Bush", "flowering_azalea", Road, Any, 6.0, 32.0, beasts::bushes, "A botanist, six bushes, and something that held its breath.", with = ["uniquemobs"]),
        scene!("bones", "Some Assembly Required", "bone", Road, Any, 5.0, 30.0, beasts::bones, "He sneezed. It took him apart.", with = ["uniquemobs"]),
        scene!("kite", "Hold This a Moment", "string", Road, Day, 4.0, 30.0, sky::kite, "She only had to tie her shoe. The wind did not wait for her.", with = ["tempest"]),
        scene!("forecast", "Not a Drop", "water_bucket", Road, Day, 4.0, 30.0, sky::forecast, "Professor Plimm has never once been right. That is worth a great deal.", with = ["tempest"]),
        scene!("two_lights", "Two Lanterns", "lantern", Road, Night, 5.0, 24.0, sky::two_lights, "Two lights in the fog. Both said that they knew the way.", with = ["tempest"]),
        scene!("own_cloud", "Personal Weather", "light_gray_wool", Road, Day, 5.0, 32.0, sky::own_cloud, "It had been raining on him for eleven days. Only on him.", with = ["cumulus", "tempest"]),
        scene!("egg", "One Minute Exactly", "egg", Site("volcano"), Any, 1.0, 7.0, sky::egg, "She boils eggs on a volcano. You were the clock.", with = ["caldera"]),
        scene!("bottle", "By Return of Post", "glass_bottle", Sea, Any, 3.0, 8.0, sky::bottle, "A message in a bottle, from somebody who writes back very quickly.", with = ["groundswell"]),
        scene!("lights_out", "Put That Light Out", "torch", Deep, Any, 0.0, 6.0, sky::lights_out, "There was something on the wall that nobody with a torch has ever seen.", with = ["torchlight"]),
        scene!("cannonball", "Volunteers Wanted", "firework_rocket", Road, Day, 5.0, 34.0, craft::cannonball, "The last one resigned. He did it from quite far away.", with = ["powderkeg"]),
        scene!("fuse", "It Goes Out by Itself", "gunpowder", Road, Any, 7.0, 34.0, craft::fuse, "He sat on the keg, and he was sure that it would be all right.", with = ["powderkeg"]),
        scene!("neighbours", "Nine Years of Signs", "spyglass", Road, Day, 4.0, 28.0, craft::neighbours, "Two neighbours, one valley, and somebody with better eyes.", with = ["farsight"]),
        scene!("stare", "Don't Blink", "ender_eye", Road, Any, 4.0, 30.0, craft::stare, "Nobody has ever stared longer than old Gus. There is a reason for that.", with = ["pastimes"]),
        scene!("wrong_piece", "Something's Not Right", "crafting_table", Road, Any, 4.0, 30.0, craft::wrong_piece, "Nine squares, eight of them right.", with = ["handiwork"]),
    ]
});

pub fn named(id: &str) -> Option<&'static Scene> {
    SCENES.iter().find(|s| s.id == id)
}

// ---------- what several of them need ----------

/// A cart: its bed, sides and wheels, along the line to the player's right. `down`: a wheel is off and it
/// lies on that end.
fn cart_of(s: &Stage, right: f64, front: f64, down: bool, load: &[&str]) {
    let at = |x: f64, y: f64, z: f64| crate::land::put(&s.at(), right + x, y, front + z);
    // Square to the world: which way the length runs depends on where the player came from.
    let sideways = matches!(((s.at().yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    let size = |long: f64, high: f64, deep: f64| if sideways { [long, high, deep] } else { [deep, high, long] };
    let tilt = |x: f64| if down { 0.35 + (x + 1.2) * 0.2 } else { 0.6 };
    // Without its wheel it hangs to one side as a whole.
    let lean = if down { 0.2f64.atan() } else { 0.0 };
    let bed = |block: &str, l: flint_plugin::Location, size: [f64; 3]| s.leaning(block, l, size, lean, (at(1.0, 0.0, 0.0), at(0.0, 0.0, 0.0)));
    bed("spruce_planks", at(0.0, tilt(0.0), 0.0), size(3.2, 0.15, 1.3));
    for z in [-0.65, 0.65] {
        bed("stripped_spruce_wood", at(0.0, tilt(0.0) + 0.15, z), size(3.2, 0.35, 0.1));
    }
    for (x, z) in [(1.0, 0.8), (1.0, -0.8), (-1.0, -0.8), (-1.0, 0.8)] {
        if down && x < 0.0 && z > 0.0 {
            // This one lies beside it.
            s.block("dark_oak_trapdoor[half=bottom,open=false]", at(-1.9, 0.0, 1.3), [0.9, 0.9, 0.9]);
        } else {
            s.block("dark_oak_planks", at(x, 0.1, z), size(0.9, 0.7, 0.12));
            s.block("dark_oak_planks", at(x, 0.0, z), size(0.6, 0.9, 0.12));
        }
    }
    bed("stripped_spruce_wood", at(2.2, tilt(2.2), 0.0), size(1.4, 0.12, 0.12));
    for (n, l) in load.iter().enumerate() {
        let x = -1.0 + n as f64 * 0.8;
        bed(l, at(x, tilt(x) + 0.15, 0.0), [0.65; 3]);
    }
}

/// One of a few things worth having, by how much of a favour it was. Now and then it is
/// something that only another plugin has.
fn thanks(s: &Stage, big: bool) {
    let other: Vec<(&str, u8)> = [
        ("create:bar_of_chocolate", 3, false),
        ("fathoms:pearl", 1, false),
        ("waystones:warp_scroll", 1, false),
        ("emberdeep:ember_shard", 2, false),
        ("create:goggles", 1, true),
        ("fathoms:pearl", 3, true),
        ("waystones:warp_scroll", 3, true),
        ("lastlight:void_silk", 2, true),
        ("homegrown:strawberry_tart", 3, false),
        ("homegrown:chili_stew", 1, false),
        ("armsmaster:iron_claymore", 1, true),
    ]
    .into_iter()
    .filter(|(id, _, b)| *b == big && id.split(':').next().is_some_and(crate::plugin::runs))
    .map(|(id, n, _)| (id, n))
    .collect();
    if !other.is_empty() && s.chance(0.35) {
        let (id, n) = other[s.below(other.len())];
        return s.give(ItemStack::new(id, n));
    }
    let (item, n) = if big { [("diamond", 2), ("golden_apple", 1), ("emerald", 9), ("experience_bottle", 10)][s.below(4)] } else { [("emerald", 3), ("golden_carrot", 5), ("iron_ingot", 5), ("arrow", 24), ("bread", 8)][s.below(5)] };
    s.gift(item, n);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn everyone_is_there_once() {
        let ids: HashSet<&str> = SCENES.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), SCENES.len());
        assert!(SCENES.len() >= 40);
        // Every place somebody can be at has something, and only those.
        for s in SCENES.iter() {
            if let Place::Site(site) = s.place {
                assert!(crate::content::SITES.iter().any(|x| x.0 == site), "{site}");
            }
        }
        for (site, _) in crate::content::SITES {
            assert!(SCENES.iter().any(|s| s.place == Place::Site(site)), "{site}");
        }
        for s in SCENES.iter() {
            assert!(s.title.chars().count() <= 30, "{}", s.title);
            assert!(s.about.chars().count() <= 110, "{}: {}", s.id, s.about.chars().count());
        }
        assert!(named("bees").is_some_and(|b| !b.fight && b.after.is_none()));
        assert!(named("freed_again").is_some_and(|b| b.fight && b.after == Some("freed")));
    }
}
