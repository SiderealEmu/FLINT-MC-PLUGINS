//! Trouble, most of it with a way out that is not a sword.

use super::thanks;
use crate::land::{along, facing, flat};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

pub async fn wolves(s: Stage) -> bool {
    let rock = s.at();
    for (x, y, z, w, h) in [(0.0, 0.0, 0.0, 2.2, 1.6), (0.7, 0.0, 0.7, 1.3, 1.0), (-0.9, 0.0, 0.3, 1.2, 0.7), (0.1, 0.0, -0.9, 1.5, 1.1)] {
        s.block(if w > 1.4 { "andesite" } else { "mossy_cobblestone" }, rock.offset(x, y, z), [w, h, w]);
    }
    let otto = s.still("otto", "Otto", rock.offset(0.0, 1.6, 0.0), NpcPose::Crouching);
    let pack: Vec<Who> = (0..3).map(|n| s.mob("minecraft:wolf", "A wolf", s.ground(&along(&rock, n as f64 * 120.0, 4.0)), "{variant:\"minecraft:black\",PersistenceRequired:1b}")).collect();
    let ring = pack.clone();
    let mut a = 0.0;
    s.every(30, move |s| {
        a += 38.0;
        for (n, w) in ring.iter().enumerate() {
            if s.is_there(*w) && server::attack_target(w.0).is_none() {
                s.go(*w, &s.ground(&along(&rock, a + n as f64 * 120.0, 4.0)), 0.9);
            }
        }
    });
    let growl = pack.clone();
    s.every(64, move |s| {
        if let Some(w) = growl.iter().find(|w| s.is_there(**w)) {
            s.sound("entity.wolf.growl", &s.place(*w), 1.5, 0.9);
        }
    });
    if !s.hail(otto, &["Hey! Up here on the rock! Watch out for the wolves!", "Careful—they've got me cornered up here!"], 14.0, 1_100).await {
        return false;
    }
    s.mutter(otto, "They're just starving, not rabid. Got any meat or bones you can toss them?");
    let is_meat = |id: &str| ["beef", "pork", "chicken", "mutton", "rabbit", "bone", "rotten_flesh", "cod", "salmon"].iter().any(|m| id.contains(m));
    let (mut left, mut fed) = (pack.clone(), 0);
    let mut beat = 0;
    let done = s
        .until(3_000, || {
            beat += 1;
            left.retain(|w| s.is_there(*w));
            if beat % 5 != 0 {
                return left.is_empty();
            }
            let food = server::entities_near(rock, 11.0).into_iter().find(|e| e.item.as_ref().is_some_and(|i| is_meat(&i.id)));
            if let Some(f) = food
                && let Some(w) = left.first().copied()
            {
                let one = f.item.clone().map(|i| ItemStack { count: i.count.saturating_sub(1), ..i });
                if flat(&s.place(w), &f.location) < 2.2 {
                    if let Some(i) = one {
                        let _ = server::set_item_entity(f.id, &i);
                    }
                    s.sound("entity.generic.eat", &f.location, 1.0, 1.0);
                    fed += 1;
                    left.remove(0);
                    s.leave(w, 1.2);
                    s.mutter(otto, s.one(&["Nice! That one's heading off!", "One down! Keep tossing food!", "That's working—they're backing off!"]));
                } else {
                    s.go(w, &f.location, 1.4);
                }
            } else if beat % 100 == 0 {
                s.mutter(otto, s.one(&["Been stuck up here for half an hour...", "Pretty sure one of them ran off with my boot.", "Any meat or bones will distract them!"]));
            }
            left.is_empty()
        })
        .await;
    if !done {
        return true;
    }
    s.wait(20).await;
    let l = s.on(0.0, 2.4);
    s.move_to(otto, Location { yaw: s.at().yaw, ..l });
    s.pose(otto, NpcPose::Standing);
    s.sound("entity.player.small_fall", &l, 1.0, 1.0);
    if fed == 3 {
        s.say(otto, "Didn't even have to hurt them! Appreciate that—most folks just start swinging.").await;
        s.say(otto, "Here, take this horn and a few emeralds for the rescue.").await;
        s.give(ItemStack::new("minecraft:goat_horn", 1).named("§rOtto's Whistle").components("{\"minecraft:instrument\":\"minecraft:admire_goat_horn\"}"));
        s.gift("emerald", 4);
        s.learn(25);
    } else if fed > 0 {
        s.say(otto, "Whew, thanks for clearing them out. Thought I'd be camping on that boulder all night.").await;
        thanks(&s, false);
        s.learn(18);
    } else {
        s.say(otto, "Well, that handled it. Thanks for getting me down.").await;
        s.gift("emerald", 3);
        s.learn(12);
    }
    s.say(otto, "I'm heading back the way you came. Safe travels!").await;
    s.leave(otto, 0.9);
    s.wait(60).await;
    true
}

/// How well somebody is armoured, 0 to 4 pieces of the good kind.
fn armour(s: &Stage) -> usize {
    server::inventory(s.p().id).iter().skip(36).take(4).flatten().filter(|i| ["iron_", "diamond_", "netherite_"].iter().any(|m| i.id.contains(m))).count()
}

pub async fn toll(s: Stage) -> bool {
    let bar = s.on(0.0, 1.4).offset(0.0, 0.85, 0.0);
    for side in [-2.0, 2.0] {
        // On uneven ground the one post is longer than the other.
        let foot = s.on(side, 1.4);
        s.block("oak_fence", foot, [1.0, (bar.y + 0.2 - foot.y).max(0.7), 1.0]);
    }
    let sideways = matches!(((s.at().yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    s.block("stripped_birch_wood", bar, if sideways { [4.6, 0.2, 0.2] } else { [0.2, 0.2, 4.6] });
    let magpie = s.person("magpie", "Magpie", s.on(0.0, 0.0));
    s.holds(magpie, "minecraft:iron_axe");
    let men = [s.person("robber_a", "Hob", s.on(-2.2, -0.8)), s.person("robber_b", "Little Hob", s.on(2.2, -0.8))];
    men.iter().for_each(|m| s.holds(*m, "minecraft:stone_sword"));
    if !s.hail(magpie, &["Hold up! Toll road ahead.", "Stop right there—new toll gate as of this morning!"], 6.5, 1_000).await {
        return false;
    }
    let price = 4 + 2 * s.chance(0.5) as u32;
    let scary = armour(&s) >= 3 || s.p().level >= 25;
    let text = format!("{price} emeralds to pass. Road upkeep isn't cheap.");
    let n = s.ask(magpie, &text, &["Fine, here you go.", "Take a good look at my gear.", "Not happening."]).await;
    match n {
        None => return true,
        Some(0) if s.take("emerald", price) => {
            s.say(magpie, "Oh—didn't expect it to go that smoothly. Thanks! Hob, let them through.").await;
            s.say(men[0], "Uh, we didn't make any receipts.").await;
            s.say(magpie, "Here, have an apple instead. Safe travels.").await;
            s.gift("apple", 1);
            s.learn(8);
            [magpie, men[0], men[1]].iter().for_each(|w| s.leave(*w, 0.8));
            s.wait(60).await;
            return true;
        }
        Some(0) => s.say(magpie, "You're short on emeralds. Don't try bluffing a toll collector.").await,
        Some(1) if scary => {
            s.say(men[1], "Mags... look at that armor.").await;
            s.say(magpie, "Yeah, I see it.").await;
            s.say(magpie, "Actually, you qualify for our VIP exemption. Go right ahead!").await;
            s.gift("emerald", 3);
            s.hint("§7Little Hob nervously slips a few emeralds into your hand.");
            s.learn(20);
            [magpie, men[0], men[1]].iter().for_each(|w| s.leave(*w, 1.3));
            s.wait(60).await;
            return true;
        }
        Some(1) => s.say(men[1], "Not impressed.").await,
        Some(_) => s.say(magpie, "Hob, they refused. Guess we're doing this the hard way.").await,
    }
    s.mutter(magpie, "Alright boys, grab their pack!");
    let mut foes = Vec::new();
    for (m, name) in men.into_iter().zip(["Hob", "Little Hob"]) {
        let l = s.place(m);
        s.remove(m);
        foes.push(s.foe("byways:robber", name, l));
    }
    s.go(magpie, &s.on(0.0, -8.0), 1.2);
    let won = s
        .until(2_400, || {
            if s.now().is_multiple_of(140) {
                s.mutter(magpie, s.one(&["Flank 'em, Hob!", "I'm managing from back here!", "Watch your footing!"]));
            }
            s.now().is_multiple_of(10) && !foes.iter().any(|f| s.is_there(*f))
        })
        .await;
    if !won {
        return true;
    }
    s.holds(magpie, "");
    s.sound("item.shield.break", &s.place(magpie), 1.0, 1.0);
    s.shout(magpie, "Okay, okay! Dropping the axe! I yield!");
    if !s.until(700, || s.away(magpie) < 6.0).await {
        return true;
    }
    match s.ask(magpie, "First day as a highway bandit and it's already a disaster. Hob swore this was easy money. What now?", &["Go find honest work.", "Empty your pockets."]).await {
        Some(0) => {
            s.did("magpie");
            s.say(magpie, "Honest work, huh? Yeah... you're probably right. Maybe I'll try farming.").await;
            s.gift("emerald", 3);
        }
        Some(_) => {
            s.say(magpie, "Fine, here's everything we collected today—plus the eggs some farmer paid with.").await;
            s.gift("emerald", 7);
            s.gift("egg", 5);
        }
        None => {}
    }
    s.learn(30);
    s.leave(magpie, 1.1);
    s.wait(60).await;
    true
}

pub async fn knight(s: Stage) -> bool {
    let odo = s.still("odo", "Sir Odo", s.at(), NpcPose::Sleeping);
    s.item("minecraft:iron_helmet", s.on(1.4, 0.6), 0.8, true);
    s.item("minecraft:iron_sword", s.on(-1.3, 0.9), 0.9, true);
    if !s.hail(odo, &["I'm alive—just catching my breath down here.", "Hey! Over here!"], 4.5, 1_100).await {
        return false;
    }
    s.say(odo, "Don't try pulling me up yet—pretty sure I bruised every rib I own.").await;
    let mut fed = false;
    let foods = ["bread", "cooked_beef", "cooked_porkchop", "baked_potato", "cooked_chicken", "apple", "cooked_mutton", "carrot", "cookie", "golden_apple"];
    for _ in 0..2 {
        match s.ask(odo, "Got anything to eat? I've been lying here since morning.", &["Here, have some food.", "What happened to you?", "Sorry, fresh out."]).await {
            Some(0) => {
                if let Some(f) = foods.iter().find(|f| s.count(f) > 0) {
                    s.take(f, 1);
                    fed = true;
                    s.sound("entity.generic.eat", &s.at(), 1.0, 1.0);
                    s.say(odo, "Oh, that hits the spot. Much appreciated.").await;
                } else {
                    s.say(odo, "Looks like you're out too. Thanks for checking anyway.").await;
                }
                break;
            }
            Some(1) => s.say(odo, "Ran into the Bristleback. Bragged at the tavern I'd take it down by Sunday, and now it's Tuesday.").await,
            Some(_) => break,
            None => return true,
        }
    }
    let n = s.ask(odo, "It's holed up in that hollow just ahead—massive boar, size of a barn. Any chance you could finish the job?", &["I'll handle it.", "Not risking my neck."]).await;
    if n != Some(0) {
        s.say(odo, "Can't blame you. Probably what I should've said at the tavern.").await;
        return n.is_some();
    }
    s.reach(130.0);
    let back = facing(&s.at(), &s.p().location) as f64;
    let lair = [180.0, 150.0, 210.0, 90.0, 270.0].into_iter().map(|t| along(&s.at(), back + t, 34.0)).find_map(|l| crate::land::ground(l.dimension, l.x as i32, l.z as i32).filter(|g| !g.wet && !g.built).map(|g| Location { y: g.y as f64 + 1.0, ..l })).unwrap_or(s.on(0.0, -14.0));
    let lair = s.ground(&lair);
    s.item("minecraft:bone", lair.offset(1.5, 0.0, 0.8), 1.0, true);
    s.item("minecraft:iron_boots", lair.offset(-1.2, 0.0, 1.4), 0.8, true);
    let beast = s.mob("minecraft:hoglin", "The Bristleback", lair, "{PersistenceRequired:1b,IsImmuneToZombification:1b,NoAI:1b,CannotBeHunted:1b,DeathLootTable:\"minecraft:empty\"}");
    let _ = server::set_attribute(beast.0, "minecraft:scale", 1.7);
    let snort = beast;
    s.every(70, move |s| {
        if s.is_there(snort) {
            s.sound("entity.hoglin.angry", &s.place(snort), 2.5, 0.55);
        }
    });
    s.hint("§7You hear heavy snorting from nearby.");
    let near = s.until(2_400, || s.away(beast) < 12.0 || !s.is_there(beast)).await;
    if !near {
        return true;
    }
    s.remove(beast);
    let beast = s.foe("minecraft:hoglin", "The Bristleback", lair);
    let _ = server::merge_entity_data(beast.0, "{IsImmuneToZombification:1b,DeathLootTable:\"minecraft:empty\"}");
    for (what, times) in [("scale", 1.7), ("max_health", 1.9), ("movement_speed", 1.1)] {
        let what = format!("minecraft:{what}");
        let _ = server::set_attribute(beast.0, &what, server::attribute(beast.0, &what).unwrap_or(1.0) * times);
    }
    server::set_health(beast.0, server::attribute(beast.0, "minecraft:max_health").unwrap_or(40.0) as f32);
    s.sound("entity.ravager.roar", &lair, 2.0, 0.8);
    s.dust("campfire_cosy_smoke", &lair.offset(0.0, 1.0, 0.0), 14, 0.8, 0.02);
    let mut charge = s.now() + 120;
    let won = s
        .until(4_800, || {
            if !s.is_there(beast) {
                return true;
            }
            // Now and then it paws the ground, and then it comes.
            let l = s.place(beast);
            let left = charge.saturating_sub(s.now());
            if (1..24).contains(&left) {
                server::set_velocity(beast.0, Vec3::new(0.0, 0.0, 0.0));
                s.dust("campfire_cosy_smoke", &l.offset(0.0, 0.2, 0.0), 3, 0.5, 0.01);
                if left > 21 {
                    s.sound("entity.hoglin.converted_to_zombified", &l, 1.5, 0.6);
                }
            } else if left == 0 {
                let d = along(&Location::new(0.0, 0.0, 0.0), facing(&l, &s.p().location) as f64, 1.5);
                server::set_velocity(beast.0, Vec3::new(d.x, 0.25, d.z));
                charge = s.now() + 130;
            }
            if s.now().is_multiple_of(40) && server::attack_target(beast.0).is_none() {
                let _ = server::set_attack_target(beast.0, Some(s.p().id));
            }
            s.away(beast) > 70.0
        })
        .await;
    if !won || s.is_there(beast) {
        return true;
    }
    s.hint("§7The Bristleback is down. Head back to tell Sir Odo.");
    s.pose(odo, NpcPose::Standing);
    if let Some(n) = server::get_npc(odo.0) {
        let _ = server::set_npc(odo.0, &Npc { watches: 12.0, ..n });
    }
    if !s.until(2_400, || s.away(odo) < 5.0).await {
        return true;
    }
    s.say(odo, "Wait—you actually took it down? I can't believe it.").await;
    let n = s.ask(odo, "Everyone at the tavern is going to ask what happened. What should I tell them?", &["Take the credit.", "Tell them I did it.", "Say we brought it down together."]).await;
    match n {
        Some(0) => {
            s.say(odo, "You'd really let me claim it? You're a better knight than I am. Here—take these diamonds.").await;
            s.did("odo_owes");
            s.gift("diamond", 3);
        }
        Some(2) => {
            s.say(odo, "A team effort—I like the sound of that. Next round's on me!").await;
            s.gift("emerald", 8);
        }
        _ => {
            s.say(odo, "Fair enough, you earned the bragging rights. I'll at least say I weakened it first!").await;
            s.gift("emerald", 5);
        }
    }
    s.give(ItemStack::new("minecraft:shield", 1).named("§rSir Odo's Shield").lore("§7Heavily dented from the Bristleback").enchant("minecraft:unbreaking", 3));
    if fed {
        s.gift("golden_apple", 1);
    }
    s.learn(60);
    s.leave(odo, 0.6);
    s.wait(80).await;
    true
}

pub async fn giant(s: Stage) -> bool {
    s.reach(110.0);
    let bed = s.at();
    // He dozes sitting up, against a rock: the game shows nobody who lies down from farther than
    // 13 blocks, however big he is.
    let giant = s.still("giant", "", Location { pitch: 48.0, ..bed }, NpcPose::Standing);
    let _ = server::set_attribute(giant.0, "minecraft:scale", 5.0);
    let stool = s.seat(giant, bed.offset(0.0, 0.25, 0.0));
    s.block("mossy_cobblestone", s.on(0.4, -3.1), [6.4, 2.6, 3.0]);
    s.block("stone", s.on(-0.9, -3.3), [3.6, 4.4, 2.6]);
    s.block("andesite", s.on(3.4, -2.9), [2.2, 1.7, 2.0]);
    // What he sits on is his blanket, and he is particular about it.
    for (k, wool) in ["red_wool", "yellow_wool", "red_wool", "orange_wool", "red_wool", "orange_wool", "red_wool", "yellow_wool", "red_wool"].into_iter().enumerate() {
        s.block(wool, s.on((k % 3) as f64 * 2.6 - 2.6, (k / 3) as f64 * 2.6 - 0.4), [2.6, 0.08, 2.6]);
    }
    // His bag lies by his feet, and it is bigger than a house cat's.
    let bag = s.on(5.5, 4.5);
    s.block("brown_wool", bag, [1.6, 1.3, 1.6]);
    s.block("brown_wool", bag.offset(0.0, 1.3, 0.0), [0.9, 0.4, 0.9]);
    let grip = s.grip("The giant's bag", bag, 2.0, 1.9);
    let (mut stir, mut looted, mut woke) = (0.0f64, false, false);
    let mut before = s.p().location;
    s.events();
    s.until(3_200, || {
        let p = s.p();
        let far = flat(&p.location, &bed);
        let t = s.now();
        if t.is_multiple_of(80) {
            s.sound("entity.ravager.ambient", &bed, 5.0, 0.5 - (stir / 700.0) as f32);
            s.dust("cloud", &bed.offset(0.0, 2.5, 0.0), 6, 0.3, 0.02);
        } else if t % 80 == 40 {
            s.sound("entity.horse.breathe", &bed, 4.0, 0.5);
            if far < 40.0 && far > 18.0 && !looted {
                s.hint("§7Is the ground... snoring?");
            }
        }
        if far < 17.0 {
            // Feet are loud, unless they are careful.
            let gone = flat(&p.location, &before);
            stir += if gone > 0.45 { 2.6 } else if gone > 0.12 && !p.sneaking { 1.3 } else if gone > 0.12 { 0.12 } else { -0.35 };
            stir = stir.clamp(0.0, 100.0);
            if t.is_multiple_of(6) {
                s.gauge("Noise", stir / 100.0);
            }
            if t.is_multiple_of(50) && stir > 55.0 {
                s.sound("entity.ravager.hurt", &bed, 3.0, 0.5);
                s.dust("poof", &bed.offset(0.0, 1.0, 0.0), 10, 2.0, 0.02);
            }
        }
        before = p.location;
        for e in s.events() {
            match e {
                Event::Click { on, .. } if on == grip && !looted => {
                    looted = true;
                    stir += 12.0;
                    s.sound("item.bundle.remove_one", &bag, 1.5, 0.6);
                    for (item, n) in [("cooked_beef", 24), ("emerald", 6), ("gold_ingot", 5)] {
                        s.gift(item, n);
                    }
                    s.give(ItemStack::new("minecraft:bread", 1).named("§rGiant's Loaf Crumb").lore("§7Big enough to feed four"));
                    s.learn(25);
                    s.hint("§7Got it—now sneak back out quietly.");
                }
                Event::Blow { on, .. } if on == giant => stir = 100.0,
                _ => {}
            }
        }
        woke = stir >= 100.0;
        woke || looted && far > 24.0
    })
    .await;
    if !woke {
        if looted {
            s.hint("§7Behind you, the giant rolls over and keeps snoring.");
            s.wait(80).await;
        }
        return looted;
    }
    s.sound("entity.ravager.roar", &bed, 6.0, 0.5);
    s.remove(stool);
    s.move_to(giant, bed.offset(0.0, 0.1, 0.0));
    if let Some(n) = server::get_npc(giant.0) {
        let _ = server::set_npc(giant.0, &Npc { pose: NpcPose::Standing, immovable: false, name: Some("A giant".into()), ..n });
    }
    s.shout(giant, "WHO'S THERE? GET OFF MY BLANKET!");
    s.wait(30).await;
    let mut step = 0;
    let mut thrown = false;
    s.until(440, || {
        let p = s.p();
        let l = s.place(giant);
        if s.now().is_multiple_of(10) {
            s.go(giant, &p.location, 0.95);
        }
        if s.now().is_multiple_of(14) {
            step += 1;
            s.sound("entity.generic.explode", &l, 1.2, 0.5);
            s.dust("block{block_state:\"minecraft:dirt\"}", &l, 30, 1.2, 0.1);
        }
        if flat(&p.location, &l) < 3.4 && (p.location.y - l.y).abs() < 4.0 {
            // He does not hurt anybody. He throws them out.
            thrown = true;
            let d = along(&Location::new(0.0, 0.0, 0.0), facing(&l, &p.location) as f64, 1.3);
            s.feel("slow_falling", 6, 0);
            server::add_velocity(p.id, Vec3::new(d.x, 1.1, d.z));
            s.sound("entity.player.attack.knockback", &p.location, 1.5, 0.5);
        }
        thrown
    })
    .await;
    s.stop(giant);
    s.wait(24).await;
    s.shout(giant, if thrown { "AND STAY OUT!" } else { "PESKY LITTLE THIEVES!" });
    s.wait(60).await;
    s.did("giant_woke");
    s.learn(10);
    s.leave(giant, 0.6);
    s.wait(120).await;
    true
}

/// What he may take: something of which there is plenty.
fn plenty(s: &Stage) -> Option<(u8, ItemStack)> {
    let bag = server::inventory(s.p().id);
    let mut all: Vec<(u8, ItemStack)> = bag.into_iter().take(36).enumerate().filter_map(|(n, i)| Some((n as u8, i?))).filter(|(_, i)| i.count >= 4 && i.id.starts_with("minecraft:") && i.components.is_none()).collect();
    if all.is_empty() { None } else { Some(all.remove(s.below(all.len()))) }
}

pub async fn pickpocket(s: Stage) -> bool {
    let wick = s.person("wick", "Wick", s.at());
    let _ = server::set_attribute(wick.0, "minecraft:scale", 0.78);
    // He comes the player's way, whistling.
    if !s
        .until(700, || {
            if s.now().is_multiple_of(10) {
                s.go(wick, &s.p().location, 0.9);
            }
            s.away(wick) < 1.8
        })
        .await
    {
        return false;
    }
    s.mutter(wick, "Excuse me! Watch your step—sorry!");
    s.sound("entity.player.attack.nodamage", &s.p().location, 0.6, 1.4);
    let Some((slot, stack)) = plenty(&s) else {
        s.leave(wick, 0.9);
        s.wait(50).await;
        s.shout(wick, "Nothing worth taking? Come on, carry some loot next time!");
        s.wait(60).await;
        return true;
    };
    let taken = ItemStack { count: (stack.count / 2).clamp(2, 8), ..stack.clone() };
    // Written down first: whatever happens now, it comes back.
    crate::plugin::owe(&s.p().uuid, Some(&taken));
    let rest = ItemStack { count: stack.count - taken.count, ..stack };
    if server::set_slot(s.p().id, slot, Some(&rest)).is_err() {
        crate::plugin::owe(&s.p().uuid, None);
        return true;
    }
    s.reach(140.0);
    let away = facing(&s.p().location, &s.place(wick)) as f64;
    s.go(wick, &s.ground(&along(&s.place(wick), away, 12.0)), 1.0);
    s.wait(26).await;
    s.hint("§7Your pockets feel lighter!");
    s.holds(wick, &taken.id);
    s.mutter(wick, "See ya!");
    let mut turn = away;
    s.events();
    let caught = s
        .until(700, || {
            if s.now().is_multiple_of(14) {
                turn = facing(&s.p().location, &s.place(wick)) as f64 + s.unit() * 80.0 - 40.0;
                let near = s.away(wick) < 6.0;
                s.go(wick, &s.ground(&along(&s.place(wick), turn, 14.0)), if near { 1.34 } else { 1.2 });
            }
            if s.now().is_multiple_of(130) {
                s.shout(wick, s.one(&["Fast for someone hauling a full pack!", "Just borrowing it!", "You'll never catch me!"]));
            }
            s.away(wick) < 1.9 || s.events().iter().any(|e| matches!(e, Event::Blow { on, .. } | Event::Click { on, .. } if *on == wick))
        })
        .await;
    s.stop(wick);
    if !caught {
        s.shout(wick, "Ugh, take it back—this stuff is heavy!");
        s.wait(20).await;
        back(&s, &taken);
        s.give(ItemStack::new("minecraft:string", 1).named("§rLoose Button on a String").lore("§7Probably snagged from your pocket"));
        s.leave(wick, 1.4);
        s.wait(60).await;
        return true;
    }
    s.say(wick, "Ow, alright, you got me! Let go of my ear!").await;
    let n = s.ask(wick, "Here, take it back. I was only going to trade it for dinner anyway.", &["Hand it over.", "Keep it—go get something to eat."]).await;
    if n == Some(1) {
        crate::plugin::owe(&s.p().uuid, None);
        s.did("wick");
        s.say(wick, "Wait, seriously? You're letting me keep it?").await;
        s.say(wick, "I'll pay you back one day, I swear. I keep track of what I owe.").await;
        s.learn(25);
    } else {
        back(&s, &taken);
        s.say(wick, "Alright, all yours. Mind letting go now?").await;
        s.learn(12);
    }
    s.leave(wick, 1.2);
    s.wait(60).await;
    true
}

fn back(s: &Stage, taken: &ItemStack) {
    crate::plugin::owe(&s.p().uuid, None);
    s.give(taken.clone());
}
