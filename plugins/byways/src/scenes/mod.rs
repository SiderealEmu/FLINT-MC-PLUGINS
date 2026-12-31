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
        scene!("letter", "Before She Leaves", "paper", Road, Day, 3.0, 30.0, road::letter, "An injured courier with an urgent letter and someone waiting up the road."),
        scene!("cart", "A Broken Wheel", "chest_minecart", Road, Day, 5.0, 36.0, road::cart, "A tipped cart by the roadside and a driver asking for a hand."),
        scene!("loose_horse", "Stop That Horse", "saddle", Road, Day, 5.0, 34.0, road::loose_horse, "A spooked mare running loose down the road, with her owner chasing behind."),
        scene!("child", "Ready or Not", "cookie", Road, Day, 3.0, 28.0, road::child, "A kid who hid behind a log so well his mother lost track of him."),
        scene!("prisoner", "He Says He Didn't", "lead", Road, Day, 4.0, 34.0, road::prisoner, "A constable marching a prisoner down the road, each with a different story."),
        scene!("mapmaker", "Roughly Here", "map", Road, Any, 3.0, 30.0, road::mapmaker, "A lost cartographer looking for bearings, elevation, and a name for this land."),
        scene!("glass", "Watch the Glass", "glass_pane", Road, Day, 5.0, 30.0, road::glass, "Two glaziers hauling a huge stained-glass window across your path."),
        scene!("tonic", "Fenwick's Tonic", "honey_bottle", Road, Day, 3.0, 32.0, road::tonic, "A travelling peddler handing out free samples of a questionable brew."),
        scene!("brothers", "Whose Cow", "milk_bucket", Road, Day, 5.0, 34.0, road::brothers, "Two bickering brothers who pulled you in to settle ownership of a cow."),
        scene!("pot_shots", "Pot Shots", "snowball", Road, Day, 6.0, 34.0, games::pot_shots, "Three clay pots on a fence, eight snowballs, and a roadside wager."),
        scene!("cups", "Find the Emerald", "emerald", Road, Any, 3.0, 30.0, games::cups, "A shell game with three cups and a dealer with quick hands."),
        scene!("race", "To the Flag", "leather_boots", Road, Day, 3.0, 26.0, games::race, "A footrace to the red banner against a cocky runner named Tam."),
        scene!("duel", "First Touch", "iron_sword", Road, Any, 4.0, 32.0, games::duel, "A friendly quick-draw sparring match with a wandering swordswoman."),
        scene!("stone_sword", "The Sword in the Stone", "stone_sword", Road, Day, 4.0, 34.0, games::stone_sword, "One emerald a pull to free a golden sword stuck in a boulder."),
        scene!("wolves", "The Man on the Rock", "bone", Road, Any, 5.0, 36.0, fights::wolves, "A traveller trapped on a boulder by a hungry pack of wolves."),
        scene!("toll", "The Toll", "iron_axe", Road, Any, 4.0, 34.0, fights::toll, "A makeshift tollgate staffed by a band of amateur highwaymen.", fight = true),
        scene!("knight", "Sir Odo and the Bristleback", "shield", Road, Any, 4.0, 34.0, fights::knight, "A battered knight who boasted he could slay a massive beast, then met it.", fight = true),
        scene!("giant", "Let Him Sleep", "red_bed", Road, Any, 7.0, 44.0, fights::giant, "A snoring giant leaning against a boulder with an unguarded satchel."),
        scene!("pickpocket", "Light Fingers", "string", Road, Day, 3.0, 24.0, fights::pickpocket, "A nimble thief bumped into you and made off with part of your pack."),
        scene!("bride", "Don't Look Back", "soul_lantern", Road, Night, 3.0, 22.0, night::bride, "A quiet woman on a dark road who asked to be walked home without looking back."),
        scene!("campfire", "Room by the Fire", "campfire", Road, Night, 4.0, 32.0, night::campfire, "An old hunter sharing stew and a ghost story by a roadside fire."),
        scene!("star", "Something Fell", "nether_star", Road, Night, 4.0, 46.0, night::star, "A glowing star that streaked down from the night sky and crashed nearby."),
        scene!("market", "The Lantern Market", "lantern", Road, Night, 5.0, 38.0, night::market, "Three quiet, hooded merchants trading unusual wares by lantern light."),
        scene!("funeral", "Hats Off", "dark_oak_door", Road, Night, 5.0, 28.0, night::funeral, "A silent funeral procession crossing the road after dark."),
        scene!("scarecrow", "It Was Over There", "carved_pumpkin", Road, Any, 2.0, 40.0, odd::scarecrow, "A scarecrow in a field that seems closer every time you look away."),
        scene!("double", "Mirror Image", "glass", Road, Any, 4.0, 26.0, odd::double, "A stranger wearing your face who matched every step you took."),
        scene!("well", "A Voice from the Well", "bucket", Road, Any, 4.0, 32.0, odd::well, "Someone living at the bottom of an old well who trades for dropped items."),
        scene!("majesty", "Her Majesty", "egg", Road, Day, 4.0, 32.0, odd::majesty, "Two armored guards escorting a crowned chicken down the road."),
        scene!("bees", "Run for Water", "honeycomb", Road, Day, 2.0, 30.0, odd::bees, "A panicked beekeeper sprinting past with an angry swarm on his heels."),
        scene!("flute", "Quiet in the Back", "note_block", Road, Any, 5.0, 38.0, wild::flute, "A flutist playing to a circle of wild animals in a quiet clearing."),
        scene!("fox", "The White Fox", "sweet_berries", Road, Any, 2.0, 22.0, wild::fox, "A snow-white fox that led you off the path toward a buried satchel."),
        scene!("ten_paces", "Ten Paces", "iron_shovel", Road, Day, 5.0, 34.0, wild::ten_paces, "A treasure hunter who dug nine holes on the wrong side of a split stone."),
        scene!("angler", "The Big One", "fishing_rod", Shore, Any, 2.0, 30.0, wild::angler, "A fisherman on the bank struggling to reel in an enormous catch."),
        scene!("castaway", "On Holiday", "oak_boat", Sea, Any, 4.0, 34.0, wild::castaway, "A man lounging on a makeshift raft who had no interest in being rescued."),
        scene!("knocker", "Knock, Knock", "raw_gold", Deep, Any, 0.0, 6.0, wild::knocker, "Something deep in the stone tapped a rhythm and waited for an answer."),
        scene!("cards", "A Bad Hand", "gold_ingot", Nether, Any, 2.0, 22.0, wild::cards, "A gambler in the Nether who lost her shirt playing cards with a piglin."),
        scene!("tonic_again", "Fenwick on the Run", "glass_bottle", Road, Day, 3.0, 28.0, again::tonic, "Fenwick hiding in a bush from three very unhappy tonic customers.", after = "tonic"),
        scene!("brothers_again", "Whose Calf", "wheat", Road, Day, 5.0, 34.0, again::brothers, "Harl and Garl back at it again, this time needing a name for a new calf.", after = "brothers"),
        scene!("magpie_again", "Honest Work", "beetroot", Road, Day, 4.0, 32.0, again::magpie, "Magpie running a roadside vegetable stall and grumbling about early mornings.", after = "magpie"),
        scene!("wick_again", "Settling Up", "emerald", Road, Any, 3.0, 26.0, again::wick, "Wick tracked you down to pay back what he owed, with interest.", after = "wick"),
        scene!("freed_again", "So, Did He?", "bread", Road, Day, 4.0, 32.0, again::freed, "You crossed paths again with Joss, the prisoner you cut loose.", after = "freed", fight = true),
        // At places, and with what the other plugins bring.
        scene!("muster", "All Hands", "soul_lantern", Site("ghost_ship"), Any, 1.0, 6.0, with::muster, "A ghostly bosun calling roll on deck for a crew long gone.", with = ["landmarks"]),
        scene!("not_today", "Not Dead Yet", "clock", Site("graves"), Any, 1.0, 7.0, with::not_today, "A muffled voice knocking from inside a grave, insisting there was a mix-up.", with = ["landmarks"]),
        scene!("tall_tales", "Have You Heard This One", "honey_bottle", Site("inn"), Any, 1.0, 7.0, with::tall_tales, "An old tavern regular swapping wildly exaggerated stories about your travels.", with = ["landmarks"]),
        scene!("the_cards", "One Emerald, One Future", "ender_eye", Site("fair"), Any, 1.0, 7.0, with::the_cards, "A fortune teller at the fair who drew a card predicting your next encounter.", with = ["landmarks"]),
        scene!("day_nine", "Day Nine", "stick", Site("maze"), Any, 0.0, 7.0, with::day_nine, "A weary explorer who has been wandering the hedge maze for nine days.", with = ["landmarks"]),
        scene!("hear_ye", "Hear Ye", "bell", Site("village"), Day, 1.0, 9.0, with::hear_ye, "A village crier looking for fresh news to announce to the square."),
        scene!("philippa", "Looking for Cuthbert", "leather_boots", Site("raft"), Any, 1.0, 8.0, with::wife, "A woman at the docks looking for a husband who claimed to be in the Nether.", with = ["landmarks", "fathoms"]),
        scene!("wet_floor", "Mind the Step", "prismarine_crystals", Site("drowned"), Any, 0.0, 7.0, with::wet_floor, "A ghostly housekeeper still scrubbing the floor of a sunken street."),
        scene!("auditor", "Closing the Books", "writable_book", Site("ember"), Any, 1.0, 7.0, with::auditor, "An undead clerk auditing your inventory down to the last item.", with = ["emberdeep"]),
        scene!("one_missing", "Nine Thousand and Twelve", "spyglass", Site("end"), Any, 1.0, 8.0, with::one_missing, "A stargazer in the End trying to count every last star in the sky.", with = ["lastlight"]),
        scene!("it_worked", "It Worked Yesterday", "copper_block", Road, Any, 4.0, 32.0, with::it_worked, "An engineer who built an absurdly complex steam machine for one simple job.", with = ["create"]),
        scene!("old_master", "Do As I Say", "book", Road, Any, 3.0, 28.0, with::old_master, "A blunt old instructor putting your reflexes to the test.", with = ["skills"]),
        scene!("bounty", "I'll Take the Back", "crossbow", Road, Any, 4.0, 32.0, with::bounty, "A bounty hunter eager to split the work—mostly by letting you go first.", fight = true, with = ["uniquemobs"]),
        scene!("no_name", "A Man Without a Name", "name_tag", Road, Any, 3.0, 28.0, with::no_name, "A traveller holding a blank name tag who woke up unable to remember his name.", with = ["saga"]),
        scene!("periscope", "Are You a Whale", "milk_bucket", Sea, Any, 3.0, 9.0, with::periscope, "A copper submarine surfaced beside your boat with a strange question.", with = ["tidewright"]),
        scene!("which_way", "Which Way Is Down", "red_wool", Aloft, Any, 0.0, 0.0, with::which_way, "A balloonist drifting through the clouds who has forgotten how to land.", with = ["skywright"]),
        scene!("queue", "Wrong Stop", "ender_pearl", Arrival, Any, 1.0, 4.0, with::queue, "A commuter whose waystone keeps dropping him anywhere except Harrowgate.", with = ["waystones"]),
        scene!("shoo", "Shoo!", "hay_block", Road, Day, 6.0, 32.0, fields::shoo, "A gardener who enlisted you to keep birds out of her cabbage patch.", with = ["homegrown"]),
        scene!("soup", "The Missing Ingredient", "cauldron", Road, Any, 4.0, 30.0, fields::soup, "A cook trying to figure out the last ingredient in her grandmother's soup.", with = ["homegrown"]),
        scene!("snowballs", "First to Three", "snow_block", Road, Day, 6.0, 30.0, fields::snowballs, "Two kids behind a snow wall who challenged you to a snowball fight.", with = ["seasons"], season = "winter"),
        scene!("last_leaf", "Before It Lands", "leaf_litter", Road, Day, 5.0, 30.0, fields::last_leaf, "Catch three falling autumn leaves before they hit the ground for a wish.", with = ["seasons"], season = "autumn"),
        scene!("overslept", "What Did I Miss", "clock", Road, Any, 4.0, 28.0, fields::overslept, "A heavy sleeper who woke up months late and needed proof of the season.", with = ["seasons"], season = "any"),
        scene!("teeth", "He'th Got My Teeth", "bread", Road, Any, 5.0, 30.0, beasts::teeth, "A man chasing a raccoon that ran off with his false teeth.", with = ["wilderkin"]),
        scene!("ducks", "One, Two, Three, Four", "feather", Road, Day, 5.0, 30.0, beasts::ducks, "A woman missing her fifth duck, who happened to be hiding right behind you.", with = ["wilderkin"]),
        scene!("good_boy", "He Only Wants to Sniff", "lead", Road, Any, 5.0, 32.0, beasts::good_boy, "A woman walking an enormous crocodile she insists is a spaniel.", with = ["wilderkin"]),
        scene!("bushes", "Not a Bush", "flowering_azalea", Road, Any, 6.0, 32.0, beasts::bushes, "A botanist watching six bushes—when there were only five a minute ago.", with = ["uniquemobs"]),
        scene!("bones", "Some Assembly Required", "bone", Road, Any, 5.0, 30.0, beasts::bones, "A skeleton who sneezed himself into pieces and needed help reassembling.", with = ["uniquemobs"]),
        scene!("kite", "Hold This a Moment", "string", Road, Day, 4.0, 30.0, sky::kite, "A girl who asked you to hold her kite string while she tied her shoes.", with = ["tempest"]),
        scene!("forecast", "Not a Drop", "water_bucket", Road, Day, 4.0, 30.0, sky::forecast, "Professor Plimm, whose weather forecasts are wrong without fail.", with = ["tempest"]),
        scene!("two_lights", "Two Lanterns", "lantern", Road, Night, 5.0, 24.0, sky::two_lights, "Two guides with lanterns in thick fog—one honest, one lying.", with = ["tempest"]),
        scene!("own_cloud", "Personal Weather", "light_gray_wool", Road, Day, 5.0, 32.0, sky::own_cloud, "A drenched traveller followed everywhere by a single stubborn raincloud.", with = ["cumulus", "tempest"]),
        scene!("egg", "One Minute Exactly", "egg", Site("volcano"), Any, 1.0, 7.0, sky::egg, "A cook boiling eggs over volcanic heat who needed you to count a minute.", with = ["caldera"]),
        scene!("bottle", "By Return of Post", "glass_bottle", Sea, Any, 3.0, 8.0, sky::bottle, "A message in a bottle from a castaway with suspiciously fast mail service.", with = ["groundswell"]),
        scene!("lights_out", "Put That Light Out", "torch", Deep, Any, 0.0, 6.0, sky::lights_out, "An old voice in the dark pointing out glowing paintings on the cave walls.", with = ["torchlight"]),
        scene!("cannonball", "Volunteers Wanted", "firework_rocket", Road, Day, 5.0, 34.0, craft::cannonball, "A showman with a giant cannon looking for a new human cannonball.", with = ["powderkeg"]),
        scene!("fuse", "It Goes Out by Itself", "gunpowder", Road, Any, 7.0, 34.0, craft::fuse, "A man sitting calmly on a powder keg while lit trails burn toward it.", with = ["powderkeg"]),
        scene!("neighbours", "Nine Years of Signs", "spyglass", Road, Day, 4.0, 28.0, craft::neighbours, "Two feuding neighbours trading messages across a valley by signboard.", with = ["farsight"]),
        scene!("stare", "Don't Blink", "ender_eye", Road, Any, 4.0, 30.0, craft::stare, "An undefeated staring-contest champion with a well-kept secret.", with = ["pastimes"]),
        scene!("wrong_piece", "Something's Not Right", "crafting_table", Road, Any, 4.0, 30.0, craft::wrong_piece, "A craftsman whose recipes won't work because one ingredient is always off.", with = ["handiwork"]),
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
