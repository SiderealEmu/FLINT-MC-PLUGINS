//! Out where there is no road: beasts, water, stone and the Nether.

use super::thanks;
use crate::land::{along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

pub async fn flute(s: Stage) -> bool {
    let rock = s.at();
    s.block("mossy_cobblestone", rock, [1.7, 0.8, 1.5]);
    s.block("moss_carpet", rock.offset(0.1, 0.8, 0.0), [1.1, 0.8, 1.1]);
    let merrin = s.still("merrin", "Merrin", rock.offset(0.0, 0.8, 0.0), NpcPose::Standing);
    s.holds(merrin, "minecraft:bamboo");
    let crowd: Vec<Who> = [("fox", 40.0, 2.8), ("rabbit", -35.0, 2.6), ("rabbit", 10.0, 2.3), ("fox", -75.0, 3.4), ("sheep", 100.0, 4.2), ("chicken", 70.0, 3.0), ("rabbit", -110.0, 3.0)]
        .into_iter()
        .map(|(kind, turn, far)| {
            let l = s.ground(&along(&rock, rock.yaw as f64 + turn, far));
            s.mob(&format!("minecraft:{kind}"), kind, Location { yaw: facing(&l, &rock), pitch: 0.0, ..l }, "{NoAI:1b,Silent:1b}")
        })
        .collect();
    let notes = [7, 9, 12, -1, 9, 7, 4, -1, 7, 9, 12, 14, 16, -1, 14, 12, 9, -1, 12, 9, 7, 4, 7, -1, 4, 2, 0, -1, -1, -1];
    let play = |s: &Stage, n: usize| {
        let note = notes[n % notes.len()];
        if note >= 0 {
            s.sound("block.note_block.flute", &rock, 2.2, 2f32.powf((note - 12) as f32 / 12.0));
            s.dust("note", &rock.offset(0.0, 3.1, 0.0), 1, 0.3, 0.5);
        }
    };
    let (mut beat, mut n, mut noise, mut heard, mut told) = (0u32, 0, 0.0f64, 0, false);
    let mut before = s.p().location;
    let mut fled = false;
    s.events();
    let through = s
        .until(3_000, || {
            beat += 1;
            if beat.is_multiple_of(4) {
                play(&s, n);
                n += 1;
            }
            let p = s.p();
            let far = flat(&p.location, &rock);
            if far < 16.0 {
                if !told {
                    told = true;
                    s.hint("§7They haven't noticed you yet. Sneak closer quietly.");
                }
                let gone = flat(&p.location, &before);
                noise += if gone > 0.45 { 5.0 } else if gone > 0.1 && !p.sneaking { 2.2 } else { -0.8 };
                noise = noise.clamp(0.0, 100.0);
                if noise > 20.0 && beat.is_multiple_of(4) {
                    s.gauge("Alert", noise / 100.0);
                }
                // A head goes up here and there.
                if noise > 50.0 && beat.is_multiple_of(10) {
                    s.turn(crowd[s.below(crowd.len())], &p.location);
                }
            }
            if far < 8.0 && noise < 50.0 {
                heard += 1;
                if heard == 60 {
                    s.hint("§7A rabbit hops aside to make room for you.");
                    s.turn(crowd[2], &p.location);
                }
            }
            before = p.location;
            fled = noise >= 100.0 || s.events().iter().any(|e| matches!(e, Event::Blow { .. } | Event::Launch { .. }));
            fled || heard > 260
        })
        .await;
    if !through {
        return told;
    }
    if fled {
        s.sound("entity.fox.screech", &rock, 1.6, 1.0);
        for c in &crowd {
            let _ = server::merge_entity_data(c.0, "{NoAI:0b,Silent:0b}");
            s.leave(*c, 1.7);
        }
        s.wait(30).await;
        s.turn(merrin, &s.p().location);
        s.say(merrin, "Took me four days to earn their trust...").await;
        s.say(merrin, "That sheep was finally starting to stay still, too.").await;
        s.wait(20).await;
        s.puff(merrin);
        return true;
    }
    s.wait(16).await;
    s.turn(merrin, &s.p().location);
    s.say(merrin, "You're welcome to listen—the fox seems to like you, and he's usually skittish.").await;
    s.give(ItemStack::new("minecraft:music_disc_wait", 1).named("§rMerrin's Record").lore("§7For quiet evenings"));
    s.gift("sweet_berries", 8);
    s.feel("regeneration", 20, 0);
    s.feel("speed", 180, 0);
    s.learn(30);
    for _ in 0..12 {
        play(&s, n);
        n += 1;
        s.wait(8).await;
    }
    s.say(merrin, "That's all for tonight, little ones.").await;
    for c in &crowd {
        let _ = server::merge_entity_data(c.0, "{NoAI:0b}");
        s.leave(*c, 0.8);
    }
    s.wait(30).await;
    s.leave(merrin, 0.7);
    s.wait(60).await;
    true
}

/// A player's id as an entity's data has it.
fn ints(uuid: &str) -> Option<String> {
    let hex: String = uuid.chars().filter(char::is_ascii_hexdigit).collect();
    let four: Option<Vec<String>> = (0..4).map(|n| u32::from_str_radix(hex.get(n * 8..n * 8 + 8)?, 16).ok().map(|v| (v as i32).to_string())).collect();
    Some(format!("[I;{}]", four?.join(",")))
}

pub async fn fox(s: Stage) -> bool {
    // She would run from anybody she does not trust.
    let trust = ints(&s.p().uuid).map_or(String::new(), |i| format!(",Trusted:[{i}]"));
    let fox = s.mob("minecraft:fox", "The white fox", s.at(), &format!("{{Type:\"snow\",PersistenceRequired:1b{trust}}}"));
    s.sound("entity.fox.ambient", &s.at(), 2.0, 1.2);
    s.every(9, move |s| {
        if s.is_there(fox) {
            s.dust("snowflake", &s.place(fox).offset(0.0, 0.4, 0.0), 2, 0.25, 0.01);
        }
    });
    let mut struck = false;
    s.events();
    // She looks at them until they look back.
    let seen = s
        .until(900, || {
            if s.now().is_multiple_of(20) {
                s.stop(fox);
                s.look(fox, &s.p().location);
            }
            if s.now().is_multiple_of(150) {
                s.sound("entity.fox.ambient", &s.place(fox), 2.0, 1.2);
            }
            s.away(fox) < 13.0 && s.looks_at(&s.place(fox), 30.0)
        })
        .await;
    if !seen {
        return false;
    }
    s.reach(190.0);
    let (from, p) = (s.at(), s.p().location);
    let way = facing(&p, &from) as f64 + if s.chance(0.5) { 35.0 } else { -35.0 };
    let fits = |far: f64| [0.0, 20.0, -20.0, 45.0, -45.0, 75.0, -75.0].into_iter().map(|t| along(&from, way + t, far)).find_map(|l| crate::land::ground(l.dimension, l.x.floor() as i32, l.z.floor() as i32).filter(|g| !g.wet && !g.built && !g.tree).map(|g| Location { y: g.y as f64 + 1.0, ..l }));
    let goal = fits(72.0).or_else(|| fits(48.0)).or_else(|| fits(30.0)).unwrap_or(from);
    s.hint("§7She turns and looks back, waiting for you to follow.");
    let mut stuck = 0;
    let mut last = from;
    let there = s
        .until(3_600, || {
            struck |= s.events().iter().any(|e| matches!(e, Event::Blow { on, .. } if *on == fox)) || !s.is_there(fox);
            if struck {
                return true;
            }
            if !s.now().is_multiple_of(10) {
                return false;
            }
            let l = s.place(fox);
            let away = s.away(fox);
            if away > 13.0 {
                s.stop(fox);
                s.look(fox, &s.p().location);
                if s.now().is_multiple_of(80) {
                    s.sound("entity.fox.ambient", &l, 2.2, 1.3);
                }
            } else {
                // In steps, as the way there may lead round something.
                let next = if flat(&l, &goal) > 14.0 { s.ground(&along(&l, facing(&l, &goal) as f64, 12.0)) } else { goal };
                s.go(fox, &next, if away < 6.0 { 1.5 } else { 1.15 });
                stuck = if flat(&l, &last) < 0.4 { stuck + 1 } else { 0 };
                last = l;
                if stuck > 12 {
                    stuck = 0;
                    let hop = s.ground(&along(&l, facing(&l, &goal) as f64, 4.0));
                    s.move_to(fox, hop);
                }
            }
            flat(&l, &goal) < 2.0
        })
        .await;
    if struck {
        let l = s.place(fox);
        s.sound("entity.fox.screech", &l, 1.5, 0.7);
        s.dust("snowflake", &l.offset(0.0, 0.4, 0.0), 90, 0.5, 0.1);
        s.remove(fox);
        s.feel("unluck", 600, 0);
        server::set_weather(Weather::Rain, Some(3_600));
        s.hint("§7A burst of snow, then cold rain.");
        s.wait(80).await;
        return true;
    }
    if !there {
        return true;
    }
    if !s.until(700, || s.away(fox) < 6.0).await {
        return true;
    }
    s.stop(fox);
    for _ in 0..9 {
        s.dust("block{block_state:\"minecraft:dirt\"}", &goal.offset(0.0, 0.2, 0.0), 14, 0.3, 0.1);
        s.sound("block.gravel.hit", &goal, 1.0, 1.0);
        s.wait(8).await;
    }
    s.block("coarse_dirt", goal, [1.3, 0.06, 1.3]);
    let bag = s.block("brown_wool", goal.offset(0.0, 0.05, 0.0), [0.55, 0.45, 0.45]);
    s.leave(fox, 1.2);
    s.hint("§7A weathered satchel with faded initials stitched on it.");
    let grip = s.grip("An old satchel", goal, 1.0, 0.9);
    if !s.clicked(grip, 900).await {
        return true;
    }
    s.sound("item.bundle.drop_contents", &goal, 1.0, 0.8);
    s.remove(bag);
    s.remove(grip);
    s.give(ItemStack::new("minecraft:paper", 1).named("§rFolded Journal Page").lore("§7\"She keeps coming back for scraps.").lore("§7I've started calling her Snow.\""));
    thanks(&s, true);
    s.gift("emerald", 4);
    s.learn(30);
    s.wait(80).await;
    s.sound("entity.fox.ambient", &s.round(180.0, 20.0), 2.0, 1.2);
    s.wait(40).await;
    true
}

pub async fn ten_paces(s: Stage) -> bool {
    s.reach(80.0);
    // A stone, split down the middle.
    let stone = s.at();
    s.block("andesite", stone.offset(-0.75, 0.0, 0.0), [1.1, 1.5, 1.6]);
    s.block("andesite", stone.offset(0.75, 0.0, 0.1), [1.1, 1.3, 1.5]);
    let (dir, word, wrong) = [((-1.0, 0.0), "Ten paces toward the setting sun", "the sunrise side"), ((1.0, 0.0), "Ten paces toward the rising sun", "the sunset side")][s.below(2)];
    let goal = s.ground(&stone.offset(dir.0 * 10.0, 0.0, dir.1 * 10.0));
    for (x, z) in [(6.5, 1.5), (9.8, -1.8), (10.3, 2.2), (8.0, 0.0), (11.5, 0.3), (9.0, 4.0)] {
        let l = s.ground(&stone.offset(-dir.0 * x, 0.0, z));
        s.block("coarse_dirt", l, [1.2, 0.05, 1.2]);
        s.block("dirt", s.ground(&l.offset(0.9, 0.0, 0.4)), [0.8, 0.35, 0.7]);
    }
    let hester = s.person("hester", "Hester", s.ground(&stone.offset(-dir.0 * 7.0, 0.0, 2.8)));
    s.holds(hester, "minecraft:iron_shovel");
    s.every(50, move |s| {
        if s.away(hester) > 7.0 && s.is_there(hester) {
            s.swing(hester);
            s.sound("item.shovel.flatten", &s.place(hester), 1.5, 0.9);
        }
    });
    if !s.hail(hester, &["Ten paces! The map clearly says ten!", "Nine holes already and nothing to show for it!"], 6.0, 1_100).await {
        return false;
    }
    let text = format!("Here, read this note: \"{word}, from the split stone.\" I've dug up half this hillside!");
    let n = s.ask(hester, &text, &["Which direction were you digging?", "Mind if I try?", "Good luck with that."]).await;
    match n {
        None => return true,
        Some(2) => {
            s.say(hester, "Yeah, thanks. Clearly I need it.").await;
            return true;
        }
        Some(0) => {
            s.say(hester, &format!("Over here... wait, that's {wrong}, isn't it?")).await;
            s.say(hester, "Don't say a word. Just go dig.").await;
        }
        Some(_) => s.say(hester, "Be my guest—my back gave out four holes ago.").await,
    }
    s.hint("§7Ten paces from the split stone. Start digging where the clue points.");
    let mut tries = 0;
    s.hear_digs();
    s.events();
    let mut found = false;
    s.until(2_600, || {
        for e in s.events() {
            let Event::Dig { by, at } = e else { continue };
            let spot = Location { x: at.x as f64 + 0.5, z: at.z as f64 + 0.5, ..goal };
            let off = flat(&spot, &goal);
            if by != s.p().id || flat(&spot, &stone) > 30.0 {
                continue;
            }
            if off < 1.9 {
                found = true;
            } else {
                tries += 1;
                let line = if off < 4.0 { "Wait—did that sound hollow? Try right around there!" } else if off < 8.0 { "Getting warmer, I think." } else { "Pretty sure I already dug over there." };
                if tries % 3 == 1 {
                    s.shout(hester, line);
                }
            }
        }
        found
    })
    .await;
    if !found {
        s.shout(hester, "Forget it—I'll come back when it's cooler out.");
        s.wait(60).await;
        return true;
    }
    s.sound("block.wood.hit", &goal, 1.5, 0.7);
    s.dust("block{block_state:\"minecraft:dirt\"}", &goal.offset(0.0, 0.3, 0.0), 60, 0.6, 0.1);
    s.block("coarse_dirt", goal, [1.7, 0.06, 1.7]);
    let chest = s.block("barrel[facing=up]", goal.offset(0.0, 0.05, 0.0), [0.9, 0.6, 0.9]);
    s.shout(hester, "You hit wood! That's gotta be it!");
    s.walk(hester, &s.ground(&put(&goal, 1.6, 0.0, 1.0)), 1.3, 200).await;
    s.change_block(chest, "barrel[facing=up,open=true]");
    s.sound("block.barrel.open", &goal, 1.0, 0.9);
    s.wait(24).await;
    let n = s.ask(hester, "Granddad talked about this stash for forty years! What's fair for helping me find it?", &["Split it down the middle.", "Finder's keepers—all of it.", "Keep it, it's your family's."]).await;
    match n {
        Some(0) => {
            s.say(hester, "Half and half—more than fair. Here's your share.").await;
            s.gift("gold_ingot", 6);
            s.gift("emerald", 5);
        }
        Some(1) => {
            s.say(hester, "Alright, fine. Guess you did find it. Take the lot.").await;
            s.gift("gold_ingot", 12);
            s.gift("emerald", 9);
            s.feel("unluck", 600, 0);
            s.say(hester, "At least let me keep the barrel.").await;
        }
        Some(_) => {
            s.say(hester, "Seriously? You don't want any of it?").await;
            s.say(hester, "Then at least take Granddad's shovel. Belongs with someone who actually knows east from west.").await;
            s.give(ItemStack::new("minecraft:iron_shovel", 1).named("§rGranddad's Shovel").lore("§7Well-balanced and older than the split stone").enchant("minecraft:efficiency", 4).enchant("minecraft:unbreaking", 3).enchant("minecraft:fortune", 2));
        }
        None => return true,
    }
    s.learn(35);
    s.leave(hester, 0.8);
    s.wait(80).await;
    true
}

pub async fn angler(s: Stage) -> bool {
    // Where the water is, seen from him.
    let wet = |l: &Location| crate::land::ground(l.dimension, l.x.floor() as i32, l.z.floor() as i32).filter(|g| g.wet).map(|g| Location { y: g.y as f64 + 1.0, ..*l });
    let me = s.at();
    let Some(float) = (0..12).map(|k| me.yaw as f64 + k as f64 * 30.0).flat_map(|a| [7.0, 9.5, 5.0].map(|d| along(&me, a, d))).find_map(|l| wet(&l)) else { return false };
    let bart = s.still("bart", "Bart", Location { yaw: facing(&me, &float), pitch: 0.0, ..me }, NpcPose::Standing);
    s.holds(bart, "minecraft:fishing_rod");
    let bob = s.block("red_wool", float.offset(0.0, -0.15, 0.0), [0.22, 0.3, 0.22]);
    s.every(10, move |s| {
        if s.is_there(bob) {
            s.dust("fishing", &s.place(bob), 4, 0.3, 0.05);
        }
    });
    if !s.hail(bart, &["Hey! Quick—give me a hand!", "Got a monster on the line! It's pulling me in!"], 5.0, 1_100).await {
        return false;
    }
    s.say(bart, "Stand behind me and brace when it pulls! Ease off when it rests so we don't snap the line.").await;
    s.hint("§7Stand near Bart. §fSneak§7 while it pulls, release when it rests.");
    s.wait(50).await;
    let (mut line, mut fish) = (0.0f64, 0.35f64);
    let (mut pulls, mut turn) = (false, s.now() + 10);
    let mut lines = ["Feels like a whole whale on there!", "My brother swore this pond was fished out!", "Hold steady—don't let me go in!", "Whoa, did you see the size of that tail?!"].into_iter().cycle();
    let mut beat = 0u32;
    s.until(1_500, || {
        beat += 1;
        if s.now() >= turn {
            pulls = !pulls;
            turn = s.now() + 26 + s.below(40) as u64;
            if pulls {
                s.sound("entity.fishing_bobber.splash", &float, 1.6, 0.7);
                s.mutter(bart, lines.next().unwrap_or(""));
            }
        }
        let held = s.p().sneaking && s.away(bart) < 4.5;
        // Right: closer. Asleep while it pulls: it swims off. Heels in while it rests: the line.
        match (pulls, held) {
            (true, true) => fish += 0.011,
            (true, false) => fish -= 0.009,
            (false, true) => line += 0.022,
            (false, false) => line = (line - 0.012).max(0.0),
        }
        let sway = (beat as f64 * if pulls { 0.9 } else { 0.15 }).sin() * if pulls { 0.7 } else { 0.15 };
        let near = along(&float, facing(&float, &me) as f64, fish.clamp(0.0, 1.0) * 3.0);
        s.move_to(bob, Location { yaw: 0.0, pitch: 0.0, ..put(&near, sway, if pulls { -0.35 } else { -0.1 }, 0.0) });
        if pulls && beat.is_multiple_of(4) {
            s.dust("splash", &near, 12, 0.5, 0.1);
        }
        if beat.is_multiple_of(3) {
            let n = (fish.clamp(0.0, 1.0) * 20.0).round() as usize;
            let what = if pulls { "§e§lPULLING " } else { "§7resting " };
            s.hint(&format!("{what}§r§b{}§8{}{}", "|".repeat(n), "|".repeat(20 - n), if line > 0.6 { "  §cLine straining!" } else { "" }));
        }
        fish >= 1.0 || fish <= 0.0 || line >= 1.0
    })
    .await;
    if fish < 1.0 {
        s.sound("entity.fishing_bobber.retrieve", &float, 1.5, 0.6);
        s.remove(bob);
        s.holds(bart, "minecraft:stick");
        s.wait(20).await;
        s.turn(bart, &s.p().location);
        s.say(bart, if line >= 1.0 { "Snapped clean through! You felt the weight of that thing, right?" } else { "Got away! Unbelievable." }).await;
        s.say(bart, "At least I've got a witness now—nobody back home believes me. Here, take my earlier catch.").await;
        s.gift("cod", 3);
        s.learn(10);
        return true;
    }
    // Up it comes.
    s.sound("entity.player.splash.high_speed", &float, 2.0, 0.6);
    s.dust("splash", &float, 120, 1.2, 0.3);
    s.remove(bob);
    let kind = ["minecraft:salmon", "minecraft:cod", "minecraft:pufferfish"][s.below(3)];
    let big = s.item(kind, Location { yaw: me.yaw + 90.0, pitch: 0.0, ..float }, 3.4, false);
    let shore = s.ground(&along(&me, facing(&float, &me) as f64, 1.6));
    for k in 0..=14 {
        let f = k as f64 / 14.0;
        let l = Location { x: float.x + (shore.x - float.x) * f, y: float.y + (shore.y - float.y) * f + (f * std::f64::consts::PI).sin() * 4.0 + 0.6, z: float.z + (shore.z - float.z) * f, yaw: me.yaw + 90.0, pitch: 0.0, ..float };
        s.move_to(big, l);
        s.dust("falling_water", &l, 6, 0.8, 0.0);
        s.wait(2).await;
    }
    s.sound("entity.generic.big_fall", &shore, 1.5, 0.6);
    for _ in 0..4 {
        s.sound("entity.cod.flop", &shore, 2.0, 0.5);
        s.wait(9).await;
    }
    s.turn(bart, &shore);
    s.say(bart, "Look at the size of that monster!").await;
    match s.ask(bart, "Nobody's going to believe we actually landed this. What should we do with it?", &["Cook it up.", "Throw it back."]).await {
        Some(1) => {
            s.say(bart, "Yeah, you know what? Feels right to let a fish that old go.").await;
            s.sound("entity.player.splash.high_speed", &float, 2.0, 0.6);
            s.dust("splash", &float, 100, 1.0, 0.3);
            s.remove(big);
            s.wait(50).await;
            // It says thank you.
            s.dust("splash", &float, 40, 0.5, 0.2);
            s.sound("entity.dolphin.splash", &float, 1.5, 0.7);
            let _ = server::drop_item(&ItemStack::new("minecraft:heart_of_the_sea", 1), s.p().location.offset(0.0, 1.0, 0.0));
            s.say(bart, "Whoa—did it just spit a treasure up onto the bank?").await;
            s.did("fish_free");
        }
        Some(_) => {
            s.remove(big);
            s.gift("cooked_salmon", 20);
            s.say(bart, "Enough fillets to last you a month! I'm mounting the trophy head just to shut my brother up.").await;
        }
        None => {}
    }
    s.give(ItemStack::new("minecraft:fishing_rod", 1).named("§rBart's Backup Rod").enchant("minecraft:lure", 3).enchant("minecraft:unbreaking", 2));
    s.learn(35);
    s.wait(80).await;
    true
}

pub async fn castaway(s: Stage) -> bool {
    s.reach(140.0);
    let sea = s.at();
    for k in -2..=2 {
        s.block("stripped_oak_wood", sea.offset(k as f64 * 0.62, -0.35, 0.0), [0.6, 0.42, 3.6]);
    }
    s.block("oak_fence", sea.offset(-1.0, 0.0, -1.1), [0.9, 2.4, 0.9]);
    for (c, x) in [("red_wool", -1.9), ("white_wool", -1.3), ("red_wool", -0.7), ("white_wool", -0.1)] {
        s.block(c, sea.offset(x, 2.3, -1.1), [0.6, 0.12, 2.0]);
    }
    s.block("barrel", sea.offset(1.0, 0.05, -1.1), [0.7; 3]);
    s.item("minecraft:honey_bottle", sea.offset(1.0, 1.0, -1.1), 0.5, false);
    let cuthbert = s.still("cuthbert", "Cuthbert", sea.offset(0.0, 0.06, 0.2), NpcPose::Sleeping);
    let bed = sea;
    s.every(40, move |s| s.dust("splash", &bed.offset(0.0, 0.0, 1.9), 3, 0.8, 0.02));
    if !s.hail(cuthbert, &["Hey—you're blocking my sun!", "Scoot over a little, you're casting a shadow!"], 7.0, 1_300).await {
        return false;
    }
    let n = s.ask(cuthbert, "Yes? Can I help you?", &["I'm here to rescue you!", "What are you doing out here?", "Sorry about the shadow."]).await;
    match n {
        None => return true,
        Some(0) => {
            s.say(cuthbert, "Rescue me from what? I've got a shade umbrella and cold drinks.").await;
            s.say(cuthbert, "Third passing ship this week trying to haul me aboard. One of 'em smacked me right in the face with a rope.").await;
        }
        Some(1) => {
            s.say(cuthbert, "Taking a two-week vacation! Bring-your-own-raft cruise.").await;
            s.say(cuthbert, "Best nine emeralds I ever spent. Complete peace and quiet.").await;
        }
        Some(_) => s.say(cuthbert, "No worries. Nice to meet someone considerate out on the open water.").await,
    }
    // The wind has other plans.
    s.sound("entity.breeze.wind_burst", &sea, 1.2, 0.8);
    let way = s.p().location.yaw as f64 + 40.0 + s.unit() * 60.0;
    let mut l = along(&sea, way, 5.0);
    l.yaw = 0.0;
    let hat = s.item("minecraft:leather_helmet", l.offset(0.0, 0.1, 0.0), 1.0, false);
    let grip = s.grip("Cuthbert's hat", l, 1.6, 1.2);
    s.shout(cuthbert, "Whoa—my hat! Grab my sunhat before it drifts off!");
    let mut turn = way;
    let mut beat = 0u32;
    s.events();
    let mut got = false;
    s.until(1_800, || {
        beat += 1;
        got |= s.events().iter().any(|e| matches!(e, Event::Click { on, .. } | Event::Blow { on, .. } if *on == grip));
        // It drifts, and faster when somebody is close.
        let near = flat(&s.p().location, &l) < 7.0;
        if beat.is_multiple_of(30) {
            turn += s.unit() * 90.0 - 45.0;
        }
        let next = along(&l, turn, if near { 0.13 } else { 0.05 });
        let wet = crate::land::ground(next.dimension, next.x.floor() as i32, next.z.floor() as i32).is_some_and(|g| g.wet);
        if wet && flat(&next, &sea) < 45.0 {
            l = Location { yaw: beat as f32 * 3.0, ..next };
            s.move_to(hat, l.offset(0.0, 0.1 + (beat as f64 * 0.12).sin() * 0.08, 0.0));
            s.move_to(grip, Location { yaw: 0.0, ..l });
        } else {
            turn += 140.0;
        }
        if beat.is_multiple_of(60) {
            s.hint("§7The hat is drifting—get close and click it to grab it.");
            s.dust("splash", &l, 6, 0.3, 0.05);
        }
        got
    })
    .await;
    if !got {
        s.shout(cuthbert, "Ah, let it go! Guess the hat wanted its own vacation.");
        s.wait(60).await;
        return true;
    }
    s.remove(hat);
    s.remove(grip);
    s.sound("item.armor.equip_leather", &s.p().location, 1.0, 1.0);
    s.hint("§7Bring the hat back to Cuthbert's raft.");
    if !s.until(1_600, || s.away(cuthbert) < 6.0).await {
        s.gift("leather_helmet", 1);
        return true;
    }
    s.wears(cuthbert, EquipmentSlot::Head, "minecraft:leather_helmet");
    s.say(cuthbert, "Lifesaver! I sunburn like a lobster without this thing.").await;
    s.say(cuthbert, "Here, take these shells and fish—they keep washing up on the raft anyway.").await;
    s.gift("nautilus_shell", 4);
    s.gift("tropical_fish", 3);
    s.gift("honey_bottle", 2);
    s.feel("dolphins_grace", 120, 0);
    s.feel("water_breathing", 300, 0);
    s.learn(25);
    s.say(cuthbert, "Oh, and if you run into my wife—I'm in the Nether on a business trip.").await;
    s.wait(60).await;
    true
}

pub async fn knocker(s: Stage) -> bool {
    let p = s.p().location;
    let wall = along(&p, p.yaw as f64 + 25.0, 6.0).offset(0.0, 1.0, 0.0);
    let knock = |loud: f32, high: f32| s.sound("block.stone.hit", &wall, loud, high);
    s.reach(26.0);
    s.hear_digs();
    // How long between knocks, and how many knocks it wants to hear.
    let rounds: [(&[u64], usize); 3] = [(&[14, 14], 2), (&[14, 14, 14, 14], 4), (&[12, 6, 6, 12, 12], 2)];
    let mut heard = false;
    for (n, (beats, want)) in rounds.into_iter().enumerate() {
        let mut done = false;
        for _ in 0..3 {
            for b in beats {
                knock(3.0, 0.6);
                s.sound("block.deepslate.hit", &wall, 3.0, 0.7);
                s.wait(*b).await;
            }
            s.events();
            if !heard {
                s.hint("§7Something is knocking from inside the rock... try tapping a block back.");
            } else if n == 2 {
                s.hint("§7Finish the rhythm!");
            }
            let (mut hits, mut last) = (0, 0);
            s.until(130, || {
                for e in s.events() {
                    if matches!(e, Event::Dig { by, .. } if by == s.p().id) {
                        hits += 1;
                        last = s.now();
                    }
                }
                hits > 0 && s.now() > last + 26
            })
            .await;
            if hits > 0 && !heard {
                heard = true;
                s.hint("§7It's listening...");
                s.wait(20).await;
            }
            if hits == want {
                done = true;
                s.sound("block.note_block.xylophone", &wall, 2.0, 0.8 + n as f32 * 0.25);
                s.wait(36).await;
                break;
            }
            if hits > 0 {
                s.sound("entity.witch.ambient", &wall, 0.9, 1.7);
                s.dust("dust{color:[0.5,0.5,0.5],scale:1.0}", &p.offset(0.0, 2.6, 0.0), 12, 0.6, 0.0);
                s.wait(50).await;
            } else if !heard {
                s.wait(60).await;
            }
        }
        if !done {
            if heard {
                s.sound("entity.witch.celebrate", &wall, 0.8, 1.7);
                s.gift("cobblestone", 1);
                s.wait(30).await;
            }
            return heard;
        }
    }
    // He comes out to see who it is.
    let l = s.p().location;
    let spot = along(&l, l.yaw as f64, 1.8);
    let spot = if server::raycast(l.offset(0.0, 0.4, 0.0), l.direction(), 2.2, RayStops::BLOCKS, Some(s.p().id)).is_some() { l } else { s.ground(&spot) };
    s.sound("block.stone.break", &spot, 1.2, 0.8);
    s.dust("block{block_state:\"minecraft:stone\"}", &spot.offset(0.0, 0.3, 0.0), 50, 0.3, 0.1);
    let gnome = s.still("knocker", "Tam Knocker", Location { yaw: facing(&spot, &l), pitch: 0.0, ..spot }, NpcPose::Standing);
    let _ = server::set_attribute(gnome.0, "minecraft:scale", 0.38);
    s.holds(gnome, "minecraft:iron_pickaxe");
    s.wait(16).await;
    s.say(gnome, "Two bits! Finally, someone who knows the knock!").await;
    s.say(gnome, "Most miners just panic and wall up the tunnel. Nice to meet someone polite.").await;
    s.swing(gnome);
    s.gift("raw_gold", 7);
    s.gift("diamond", 2);
    s.give(ItemStack::new("minecraft:rabbit_foot", 1).named("§rKnocker's Lucky Charm").lore("§7A gift from under the stone"));
    s.feel("haste", 300, 1);
    s.feel("night_vision", 300, 0);
    s.learn(40);
    s.did("knocker");
    s.say(gnome, "Remember: if you ever hear three fast knocks down here, run—that means a cave-in!").await;
    s.puff(gnome);
    s.wait(30).await;
    true
}

pub async fn cards(s: Stage) -> bool {
    let table = s.at();
    s.block("crimson_planks", table, [1.5, 0.85, 1.1]);
    let renske = s.still("renske", "Renske", Location { yaw: facing(&s.on(-1.6, 0.0), &table), pitch: 0.0, ..s.on(-1.6, 0.0) }, NpcPose::Standing);
    let snout = s.on(1.6, 0.0);
    let piglin = s.mob("minecraft:piglin", "The piglin", Location { yaw: facing(&snout, &table), pitch: 0.0, ..snout }, "{NoAI:1b,IsImmuneToZombification:1b,PersistenceRequired:1b,CannotHunt:1b,Invulnerable:1b}");
    s.wears(piglin, EquipmentSlot::Head, "minecraft:golden_helmet");
    s.wears(piglin, EquipmentSlot::MainHand, "minecraft:paper");
    for (n, x) in [-0.4, 0.0, 0.4].into_iter().enumerate() {
        s.item(if n == 1 { "minecraft:gold_ingot" } else { "minecraft:paper" }, table.offset(x, 0.88, 0.1), 0.4, true);
    }
    s.every(110, move |s| s.sound("entity.piglin.ambient", &s.place(piglin), 1.4, 0.9));
    if !s.hail(renske, &["Psst! Hey—got a minute?", "Hey, traveler! Over here, quick!"], 5.5, 1_100).await {
        return false;
    }
    s.say(renske, "Keep your voice down and don't stare at the piglin.").await;
    let mut said = false;
    let pick = loop {
        let n = s.ask(renske, "I'm down five gold ingots and all I've got left to wager is my hat. He doesn't want the hat.", &["Here's five gold.", "I'll play him for your debt.", "How'd you lose to a piglin?", "Not my problem."]).await;
        if n == Some(2) && !said {
            said = true;
            s.say(renske, "Turns out my card-counting system doesn't work when the dealer hides extra aces.").await;
            continue;
        }
        break n;
    };
    match pick {
        None => return true,
        Some(0) => {
            if !s.take("gold_ingot", 5) {
                s.say(renske, "You're short—and trust me, he definitely knows how to count gold.").await;
                return true;
            }
            s.sound("entity.piglin.admiring_item", &s.place(piglin), 1.5, 1.0);
            s.swing(piglin);
            s.wait(40).await;
            s.say(renske, "He says we're square. Thanks for bailing me out.").await;
        }
        Some(1) => {
            s.sound("entity.piglin.admiring_item", &s.place(piglin), 1.5, 1.1);
            s.say(renske, "You'll play? Alright, simple rules: call whether the next card is higher or lower. Three in a row clears the debt.").await;
            let mut card = 4 + s.below(7);
            let mut good = 0;
            while good < 3 {
                let shown = s.words(&format!("§e§l{}", face(card)), table.offset(0.0, 1.35, 0.0), 1.6);
                s.sound("item.book.page_turn", &table, 1.2, 1.2);
                let n = s.ask(renske, &format!("Showing a {}. Next card?", face(card)), &["Higher", "Lower"]).await;
                let Some(n) = n else { return true };
                let mut next = 1 + s.below(13);
                while next == card {
                    next = 1 + s.below(13);
                }
                s.remove(shown);
                let new = s.words(&format!("§e§l{}", face(next)), table.offset(0.0, 1.35, 0.0), 1.6);
                s.sound("item.book.page_turn", &table, 1.2, 0.9);
                let right = (next > card) == (n == 0);
                s.wait(34).await;
                s.remove(new);
                if !right {
                    break;
                }
                good += 1;
                card = next;
                s.mutter(renske, ["That's one!", "Two in a row—he's getting nervous!", "Three! You cleared it!"][good - 1]);
                s.wait(30).await;
            }
            if good < 3 {
                s.sound("entity.piglin.celebrate", &s.place(piglin), 1.5, 1.0);
                s.say(renske, "Oof, busted. Hear him snorting? That's him laughing.").await;
                s.say(renske, "He took my hat and says you're free to go. Guess I'm stuck washing dishes in the bastion.").await;
                s.learn(12);
                return true;
            }
            s.sound("entity.piglin.angry", &s.place(piglin), 1.5, 0.9);
            s.wait(30).await;
            s.say(renske, "He thinks you cheated—and somehow respects you for it. Paid out double!").await;
            s.gift("gold_ingot", 10);
        }
        Some(_) => {
            s.say(renske, "Fair enough. Forget you saw me.").await;
            return true;
        }
    }
    s.did("cards");
    s.give(ItemStack::new("minecraft:potion", 1).named("§rRenske's Spare Potion").components("{\"minecraft:potion_contents\":{potion:\"minecraft:long_fire_resistance\"}}"));
    s.gift("ender_pearl", 3);
    s.learn(30);
    s.say(renske, "I'm going to back away slowly, and then sprint for the portal.").await;
    s.leave(renske, 1.2);
    s.wait(60).await;
    true
}

fn face(card: usize) -> String {
    match card {
        1 => "one".into(),
        11 => "jack".into(),
        12 => "queen".into(),
        13 => "king".into(),
        n => ["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"].get(n.wrapping_sub(2)).unwrap_or(&"nothing").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_is_known_to_a_fox() {
        assert_eq!(ints("00000001-0000-0002-ffff-ffff00000004").as_deref(), Some("[I;1,2,-1,4]"));
        assert_eq!(ints("what"), None);
        assert_eq!((face(1), face(2), face(10), face(13)), ("one".into(), "two".into(), "ten".into(), "king".into()));
    }
}
