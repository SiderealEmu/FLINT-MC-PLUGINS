//! With the animals of Wilderkin, and the creatures of Unique Mobs. They are moved by hand: what
//! they do of their own accord would get in the way.

use super::fields::step;
use super::thanks;
use crate::land::{along, facing, flat};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

const TAME: &str = "{NoAI:1b,Silent:1b,Invulnerable:1b,PersistenceRequired:1b}";

pub async fn teeth(s: Stage) -> bool {
    let ebbo = s.person("ebbo", "Ebbo", s.on(-2.0, 0.0));
    let mut at = s.on(3.0, -2.0);
    let thief = s.mob("wilderkin:raccoon", "A raccoon", at, TAME);
    let teeth = s.item("minecraft:quartz", at.offset(0.0, 0.7, 0.0), 0.4, false);
    if !s.hail(ebbo, &["Hey! You! He'th got my teeth!", "Shtop that raccoon! My TEETH!"], 9.0, 1_100).await {
        return false;
    }
    s.say(ebbo, "I put them down for one minute. One! And he PUT THEM IN.").await;
    s.mutter(ebbo, "You can't catch him, I've tried. But he'th greedy. Throw him thomething to eat! Here!");
    let had = s.count("bread");
    s.gift("bread", 3);
    let (mut to, mut beat, mut fed) = (at, 0u32, 0);
    let mut food: Option<i32> = None;
    s.until(2_600, || {
        beat += 1;
        let me = s.p().location;
        if beat.is_multiple_of(6) {
            food = server::entities_near(at, 12.0).into_iter().find(|e| e.item.as_ref().is_some_and(|i| is_food(&i.id))).map(|e| e.id);
        }
        let meal = food.and_then(server::get_entity);
        if let Some(f) = meal {
            if step(&s, thief, &mut at, &Location { y: s.ground(&f.location).y, ..f.location }, 0.3) {
                if let Some(i) = f.item.filter(|i| i.count > 1) {
                    let _ = server::set_item_entity(f.id, &ItemStack { count: i.count - 1, ..i });
                } else {
                    server::remove_entity(f.id);
                }
                food = None;
                fed += 1;
                s.sound("entity.generic.eat", &at, 1.1, 1.3);
                s.dust("happy_villager", &at.offset(0.0, 0.5, 0.0), 5, 0.3, 0.0);
                if fed < 3 {
                    s.mutter(ebbo, ["He'th chewing with MY TEETH!", "One more! He'th getting full, look at him!"][fed - 1]);
                }
            }
        } else {
            // Out of reach, and rude about it.
            if flat(&me, &at) < 4.5 {
                let away = facing(&me, &at) as f64 + s.unit() * 80.0 - 40.0;
                let next = s.ground(&along(&at, away, 4.0));
                to = if flat(&next, &s.at()) < 13.0 { next } else { s.ground(&along(&s.at(), s.unit() * 360.0, 5.0)) };
            }
            let quick = if flat(&me, &at) < 6.0 { 0.42 } else { 0.18 };
            if step(&s, thief, &mut at, &to, quick) && beat.is_multiple_of(50) {
                at.yaw = facing(&at, &me);
                s.move_to(thief, at);
                s.sound("entity.fox.screech", &at, 0.6, 1.7);
            }
        }
        s.move_to(teeth, Location { yaw: at.yaw, pitch: 0.0, ..along(&at, at.yaw as f64, 0.45).offset(0.0, 0.42 + (beat as f64 * 0.7).sin() * 0.03, 0.0) });
        if beat.is_multiple_of(160) {
            s.hint("§7Throw him food. He will not be caught.");
        }
        fed >= 3 || s.away(ebbo) > 34.0
    })
    .await;
    if fed < 3 {
        return true;
    }
    s.wait(16).await;
    s.sound("entity.player.burp", &at, 1.2, 1.5);
    let drop = at;
    s.move_to(teeth, s.ground(&drop).offset(0.0, 0.25, 0.0));
    let grip = s.grip("The teeth", drop, 1.1, 0.9);
    let away = s.ground(&along(&at, facing(&s.p().location, &at) as f64, 16.0));
    s.until(60, || step(&s, thief, &mut at, &away, 0.45)).await;
    s.puff(thief);
    s.hint("§7He has dropped them. Pick them up.");
    let mut got = false;
    s.events();
    s.until(700, || {
        got |= s.events().iter().any(|e| matches!(e, Event::Click { on, .. } | Event::Blow { on, .. } if *on == grip)) || flat(&s.p().location, &drop) < 1.1;
        got
    })
    .await;
    if !got {
        s.go(ebbo, &drop, 1.0);
        s.wait(80).await;
    }
    s.remove(teeth);
    s.remove(grip);
    if got {
        s.sound("entity.item.pickup", &drop, 1.0, 0.7);
        s.hint("§7They are wet. Better give them back.");
        if !s.until(700, || s.away(ebbo) < 3.5).await {
            return true;
        }
    }
    let left = s.count("bread").saturating_sub(had);
    s.mutter(ebbo, "Oh, bleth you. Don't look.");
    s.wait(50).await;
    s.sound("block.bone_block.place", &s.place(ebbo), 1.2, 1.2);
    s.wait(24).await;
    s.say(ebbo, "Ahh. Peter Piper picked a peck of pickled peppers.").await;
    s.say(ebbo, "Mississippi. Sixty-six. Splendid! I'm back.").await;
    s.say(ebbo, if left > 0 { "Keep the bread. I can't eat it, it gets under the plate." } else { "They taste of bread. And of raccoon." }).await;
    s.gift("emerald", 3);
    s.learn(20);
    if s.chance(0.5) {
        thanks(&s, false);
    }
    s.wait(60).await;
    true
}

fn is_food(id: &str) -> bool {
    let id = id.split(':').next_back().unwrap_or(id);
    ["bread", "apple", "carrot", "potato", "beetroot", "berries", "beef", "pork", "chicken", "mutton", "rabbit", "cod", "salmon", "cookie", "melon_slice", "pie", "corn", "tomato", "cabbage", "chili", "onion", "leek", "strawberry"].iter().any(|f| id.contains(f)) && !id.contains("seeds")
}

pub async fn ducks(s: Stage) -> bool {
    let lady = s.person("duckworth", "Miss Duckworth", s.on(0.0, -1.8));
    let mut four: Vec<(Who, Location)> = (0..4)
        .map(|n| {
            let l = Location { yaw: s.at().yaw, ..s.on(n as f64 * 1.1 - 1.65, 0.0) };
            (s.mob("wilderkin:duck", "A duck", l, TAME), l)
        })
        .collect();
    let talk: Vec<Location> = four.iter().map(|d| d.1).collect();
    s.every(76, move |s| s.sound("entity.chicken.ambient", &talk[s.below(talk.len())], 0.8, 0.7));
    if !s.hail(lady, &["One, two, three, four. No. One, two, three...", "Have you seen a duck? A fifth one?"], 6.5, 1_100).await {
        return false;
    }
    s.say(lady, "There are five of them. There were five this morning. One, two, three, four. You see?").await;
    // It has been behind the player since they came.
    let mut turn = s.p().location.yaw as f64 + 180.0;
    let spot = |turn: f64| {
        let p = s.p().location;
        let l = s.ground(&along(&p, turn, 1.9));
        Location { yaw: facing(&l, &p), pitch: 0.0, ..l }
    };
    let mut at = spot(turn);
    let fifth = s.mob("wilderkin:duck", "The fifth duck", at, TAME);
    s.sound("entity.chicken.ambient", &at, 1.2, 1.2);
    s.wait(10).await;
    s.say(lady, "Did you hear that? He's close. He's always close. He thinks it's funny.").await;
    s.hint("§7Something quacks behind you.");
    let (mut seen, mut beat, mut quiet) = (0, 0u32, 0u32);
    let found = s
        .until(2_400, || {
            beat += 1;
            quiet = quiet.saturating_sub(1);
            let p = s.p().location;
            // It keeps at your back, but it only has short legs.
            let back = p.yaw as f64 + 180.0;
            let off = (back - turn + 540.0).rem_euclid(360.0) - 180.0;
            turn += off.clamp(-8.0, 8.0);
            let to = spot(turn);
            step(&s, fifth, &mut at, &to, 0.75);
            if beat.is_multiple_of(70) {
                s.sound("entity.chicken.ambient", &at, 1.1, 1.3);
            }
            if quiet == 0 && s.looks_at(&at, 50.0) && flat(&p, &at) < 5.0 {
                seen += 1;
                quiet = 50;
                s.sound("entity.chicken.hurt", &at, 1.0, 1.4);
                s.dust("poof", &at.offset(0.0, 0.3, 0.0), 6, 0.2, 0.02);
                match seen {
                    1 => s.mutter(lady, "THERE! Behind you! No, the other behind you!"),
                    2 => s.mutter(lady, "He went round! Turn round! Faster!"),
                    _ => {}
                }
                turn = p.yaw as f64 + 180.0;
            }
            if beat.is_multiple_of(200) {
                s.hint("§7It is right behind you. Turn round quicker than it can run.");
            }
            seen >= 3 || s.away(lady) > 28.0
        })
        .await;
    if !found || seen < 3 {
        return true;
    }
    s.hint("§7It looks at its feet. It knows that it was fun while it lasted.");
    let home = Location { yaw: s.at().yaw, ..s.on(2.75, 0.0) };
    s.until(300, || step(&s, fifth, &mut at, &home, 0.16)).await;
    at = Location { yaw: home.yaw, ..at };
    s.move_to(fifth, at);
    four.push((fifth, at));
    s.say(lady, "One. Two. Three. Four. FIVE.").await;
    s.say(lady, "His name is Gerald. He's had a very good day.").await;
    // Off they go, one behind the other.
    let away = facing(&s.p().location, &s.at()) as f64;
    s.leave_to(lady, &s.ground(&along(&s.at(), away, 40.0)), 0.8);
    s.gift("egg", 5);
    s.gift("feather", 5);
    s.gift("emerald", 3);
    s.learn(20);
    s.mutter(lady, "Come along! Left, right, left, right! Gerald. GERALD.");
    let start = s.now();
    s.until(200, || {
        for (n, (d, l)) in four.iter_mut().enumerate() {
            if s.now() > start + n as u64 * 8 {
                let to = s.ground(&along(l, away, 1.0));
                step(&s, *d, l, &to, 0.18);
            }
        }
        false
    })
    .await;
    four.iter().for_each(|d| s.puff(d.0));
    true
}

pub async fn good_boy(s: Stage) -> bool {
    let den = s.at();
    let lady = s.still("pomeroy", "Mrs. Pomeroy", Location { yaw: den.yaw, ..s.on(1.8, -1.6) }, NpcPose::Standing);
    let mut at = Location { yaw: den.yaw, ..den };
    let boy = s.mob("wilderkin:crocodile", "Biscuit", at, TAME);
    s.lead(boy, lady);
    if !s.hail(lady, &["Don't mind him! He only wants to sniff!", "He's never bitten anybody! Not all the way!"], 13.0, 1_100).await {
        return false;
    }
    let n = s.ask(lady, "Isn't he lovely? The man at the market said he's a spaniel. Do come and say hello, he gets so lonely.", &["Hello, Biscuit.", "That is a crocodile."]).await;
    match n {
        None => return true,
        Some(0) => s.say(lady, "Oh, he likes you! Look at him smile.").await,
        Some(_) => {
            s.say(lady, "A what? No. He's a SPANIEL. He's got papers.").await;
        }
    }
    s.mutter(lady, "Just don't move while he's looking. He gets excited. Then come and scratch his nose.");
    s.wait(50).await;
    // Grandmother's footsteps.
    if flat(&s.p().location, &at) < 7.0 {
        s.hint("§7Go back a little first.");
        s.until(600, || flat(&s.p().location, &at) > 7.5).await;
    }
    s.hint("§7Go to him while he looks away. Stand still while he looks at you.");
    let (mut looks, mut turn_at, mut snaps, mut still) = (false, s.now() + 50, 0, 0u32);
    let mut before = s.p().location;
    let mut bit = false;
    let there = s
        .until(2_600, || {
            let now = s.now();
            let p = s.p().location;
            let far = flat(&p, &at);
            if now >= turn_at {
                looks = !looks;
                still = 0;
                turn_at = now + if looks { 36 + s.below(30) as u64 } else { 26 + s.below(44) as u64 };
                at.yaw = if looks { facing(&at, &p) } else { facing(&at, &p) + 115.0 };
                s.move_to(boy, at);
                if looks {
                    s.sound("entity.hoglin.ambient", &at, 1.1, 0.5);
                    s.hint("§c§lHe is looking.");
                } else {
                    s.hint("§aHe looks away.");
                }
            }
            still += 1;
            // A moment to stop in.
            if looks && still > 7 && far < 14.0 && flat(&p, &before) > 0.09 {
                snaps += 1;
                s.sound("entity.evoker_fangs.attack", &at, 1.4, 0.7);
                s.dust("crit", &p.offset(0.0, 0.8, 0.0), 12, 0.3, 0.2);
                let push = facing(&at, &p) as f64;
                let to = along(&Location { x: 0.0, y: 0.0, z: 0.0, ..p }, push, 0.95);
                server::set_velocity(s.p().id, Vec3::new(to.x, 0.42, to.z));
                s.mutter(lady, ["Biscuit! Manners! He's only playing!", "He's never done that before. Today.", "He does that when he likes somebody."][(snaps - 1) % 3]);
                still = 0;
                turn_at = now + 50;
                looks = false;
                bit = snaps >= 5;
            }
            before = p;
            bit || far < 2.7 || s.away(lady) > 34.0
        })
        .await;
    if bit {
        s.wait(30).await;
        s.say(lady, "Perhaps he's tired. He was up all night, eating the postman's bag.").await;
        s.gift("leather", 3);
        s.gift("paper", 2);
        s.learn(8);
        s.wait(60).await;
        return true;
    }
    if !there || flat(&s.p().location, &at) > 4.0 {
        return true;
    }
    at.yaw = facing(&at, &s.p().location);
    s.move_to(boy, at);
    s.hint("§7He shuts his eyes. You scratch his nose.");
    for _ in 0..3 {
        s.dust("heart", &at.offset(0.0, 1.1, 0.0), 2, 0.4, 0.0);
        s.sound("entity.hoglin.ambient", &at, 0.8, 0.4);
        s.wait(26).await;
    }
    s.say(lady, "There. Who's a good boy? Who's a good boy? He never lets anybody do that. The last one only had one hand left to try.").await;
    s.sound("entity.player.burp", &at, 1.3, 0.5);
    s.dust("item{item:\"minecraft:leather_boots\"}", &at.offset(0.0, 0.7, 0.0), 12, 0.3, 0.1);
    s.wait(24).await;
    s.say(lady, "Oh, look, he's brought you something! That's a very nice boot. Is there still... no. Lovely.").await;
    s.give(ItemStack::new("minecraft:leather_boots", 1).named("§rA Postman's Boot").lore("§7Slightly chewed").enchant("minecraft:feather_falling", 4).enchant("minecraft:depth_strider", 2));
    s.gift("emerald", 3);
    s.learn(if snaps == 0 { 34 } else { 24 });
    s.wait(80).await;
    true
}

pub async fn bushes(s: Stage) -> bool {
    let fern = s.person("fern", "Fern", s.on(0.0, 5.0));
    s.holds(fern, "minecraft:writable_book");
    let real = s.below(6);
    let mut all: Vec<(Who, Who, Location)> = (0..6)
        .map(|n| {
            let l = s.on([-4.6, -2.8, -0.9, 1.1, 3.0, 4.8][n], [-1.0, -3.4, -1.6, -3.8, -1.4, -3.0][n]);
            let l = Location { yaw: 0.0, ..l };
            (s.grip("A bush", l, 1.15, 1.25), s.block(["azalea", "flowering_azalea", "azalea", "azalea", "flowering_azalea", "azalea"][n], l, [1.15, 1.25, 1.15]), l)
        })
        .collect();
    let hides = all[real].2;
    if !s.hail(fern, &["Stop! Nobody move! Not you. The bushes.", "Shh! One of them breathes!"], 6.0, 1_100).await {
        return false;
    }
    s.say(fern, "I counted five bushes. I went to sharpen my pencil. Now there are six.").await;
    s.say(fern, "One of them is not a bush. I'd go closer, but I've got a family. Well, a cat.").await;
    s.mutter(fern, "They can't keep quite still, you know. And they hiss, when you're close. Point at the one!");
    let mut wrong = 0;
    loop {
        let mut pick = None;
        let mut beat = 0u32;
        s.events();
        s.until(1_800, || {
            beat += 1;
            let near = flat(&s.p().location, &hides);
            // It gives itself away: a hiss, and a little shake when one has turned one's back.
            if beat % 34 == 0 && near < 3.4 {
                s.sound("entity.creeper.primed", &hides, 0.16, 1.7);
            }
            if beat % 46 < 6
                && let Some((_, b, _)) = all.iter().find(|b| flat(&b.2, &hides) < 0.1)
            {
                let a = if beat.is_multiple_of(2) { 0.05 } else { -0.05 };
                s.move_to(*b, hides.offset(a, 0.0, -a));
            }
            if beat.is_multiple_of(170) {
                s.hint("§7Watch them, and listen. Then click on the one that is none.");
            }
            pick = s.events().into_iter().find_map(|e| match e {
                Event::Click { on, .. } | Event::Blow { on, .. } => all.iter().position(|b| b.0 == on),
                _ => None,
            });
            pick.is_some() || s.away(fern) > 26.0
        })
        .await;
        let Some(n) = pick else { return true };
        let (grip, bush, l) = all.remove(n);
        s.remove(grip);
        s.sound("block.azalea_leaves.break", &l, 1.2, 0.9);
        s.dust("block{block_state:\"minecraft:azalea_leaves\"}", &l.offset(0.0, 0.6, 0.0), 30, 0.4, 0.1);
        s.remove(bush);
        if flat(&l, &hides) < 0.1 {
            break;
        }
        wrong += 1;
        if wrong == 2 {
            s.say(fern, "That was a bush, too. That was a rare one.").await;
            // It has had enough of being looked for.
            s.sound("entity.creeper.primed", &hides, 1.2, 1.0);
            let k = all.iter().position(|b| flat(&b.2, &hides) < 0.1).unwrap_or(0);
            let (grip, bush, _) = all.remove(k);
            s.remove(grip);
            s.remove(bush);
            let it = s.mob("uniquemobs:briarfuse", "Not a bush", hides, TAME);
            s.wait(16).await;
            let mut at = hides;
            let away = s.ground(&along(&hides, facing(&s.p().location, &hides) as f64, 18.0));
            s.mutter(fern, "It's THAT one! It's getting away! It's got LEGS!");
            s.until(100, || step(&s, it, &mut at, &away, 0.38)).await;
            s.puff(it);
            s.wait(20).await;
            s.gift("sweet_berries", 6);
            s.learn(8);
            s.wait(50).await;
            return true;
        }
        s.mutter(fern, "No, that was a bush. That was a perfectly good bush. Try another.");
    }
    let mut at = Location { yaw: facing(&hides, &s.p().location), ..hides };
    let it = s.mob("uniquemobs:briarfuse", "Not a bush", at, TAME);
    s.sound("entity.creeper.primed", &at, 1.2, 1.0);
    s.shout(fern, "THAT'S IT! That's not a bush! DON'T POKE IT!");
    // It is more frightened than anybody.
    for k in 0..14 {
        let a = if k % 2 == 0 { 0.07 } else { -0.07 };
        s.move_to(it, at.offset(a, 0.0, a));
        s.wait(2).await;
    }
    s.hint("§7It is more frightened than you are.");
    s.wait(20).await;
    let away = s.ground(&along(&hides, facing(&s.p().location, &hides) as f64, 20.0));
    s.until(110, || step(&s, it, &mut at, &away, 0.4)).await;
    s.puff(it);
    s.say(fern, "It ran! They run! Nobody's ever written that down, because nobody's ever... had the time.").await;
    s.say(fern, "What's your name? No, don't tell me. I'll call it Briar Friend. You can have the berries it dropped.").await;
    s.gift("sweet_berries", 9);
    s.gift("flowering_azalea", 2);
    s.gift("gunpowder", 4);
    s.gift("emerald", 3);
    s.learn(if wrong == 0 { 30 } else { 20 });
    s.wait(60).await;
    true
}

pub async fn bones(s: Stage) -> bool {
    // Where each piece belongs, from the ground up, and what it looks like.
    let home = s.at();
    let parts: [(&str, &str, [f64; 3], f64, &str); 5] = [
        ("His legs", "bone_block[axis=y]", [0.36, 0.75, 0.2], 0.0, "Something to stand on. That's how you start. My mother always said so."),
        ("His hips", "smooth_quartz", [0.5, 0.18, 0.26], 0.75, "Now the bit I sit on. It's the shortest one. Don't laugh."),
        ("His ribs", "bone_block[axis=x]", [0.56, 0.55, 0.28], 0.93, "My ribs. I keep the draught in there."),
        ("His arms", "bone_block[axis=x]", [1.5, 0.15, 0.15], 1.3, "Arms! The long one! I want to scratch my nose. Then somebody tell me I haven't got a nose."),
        ("Somebody else's bone", "honeycomb_block", [0.5, 0.22, 0.22], 0.0, ""),
    ];
    let mut lying: Vec<(usize, Who, Who, Location)> = parts
        .iter()
        .enumerate()
        .map(|(n, (name, block, size, ..))| {
            let l = s.on([-3.6, 2.4, 4.2, -2.2, 0.9][n], [1.5, 3.0, -1.8, -3.4, -4.2][n]);
            let l = Location { yaw: 0.0, pitch: 0.0, ..l };
            (n, s.grip(name, l, size[0].max(0.8), 0.9), s.block(block, l, *size), l)
        })
        .collect();
    let skull = Location { yaw: 0.0, pitch: 0.0, ..s.on(0.0, 1.0) };
    let head = s.block("skeleton_skull[rotation=0]", skull, [1.0; 3]);
    let voice = s.grip("Yorick", skull, 0.6, 0.6);
    if !s.hail(voice, &["Down here! No, DOWN here!", "Mind your feet! I'd mind mine, but they're over there!"], 5.5, 1_100).await {
        return false;
    }
    s.say(voice, "I sneezed. It happens. Usually there's more of me left.").await;
    s.mutter(voice, "Put me back together, would you? In the right order. I'll tell you which.");
    s.wait(80).await;
    let mut wrong = 0;
    for next in 0..4 {
        s.mutter(voice, parts[next].4);
        loop {
            let (mut pick, mut beat) = (None, 0u32);
            s.events();
            s.until(1_600, || {
                beat += 1;
                if beat.is_multiple_of(140) {
                    s.mutter(voice, parts[next].4);
                }
                pick = s.events().into_iter().find_map(|e| match e {
                    Event::Click { on, .. } | Event::Blow { on, .. } => lying.iter().position(|l| l.1 == on),
                    _ => None,
                });
                pick.is_some() || s.away(voice) > 26.0
            })
            .await;
            let Some(k) = pick else { return true };
            let (n, grip, piece, mut at) = lying[k];
            if n != next {
                wrong += 1;
                s.sound("entity.skeleton.hurt", &at, 0.8, 1.2);
                s.mutter(voice, if n == 4 { "That's not mine. That's a CHICKEN'S. Put it down." } else { s.one(&["Not that one! Not yet! Do you want me walking on my elbows?", "One at a time. Listen to the head. The head's in charge."]) });
                continue;
            }
            lying.remove(k);
            s.remove(grip);
            s.sound("entity.skeleton.step", &at, 1.2, 0.9);
            let up = home.offset(0.0, 2.6, 0.0);
            s.until(60, || step(&s, piece, &mut at, &Location { yaw: 0.0, ..up }, 0.32)).await;
            let to = Location { yaw: 0.0, pitch: 0.0, ..home.offset(0.0, parts[n].3, 0.0) };
            s.until(60, || step(&s, piece, &mut at, &to, 0.32)).await;
            s.move_to(piece, to);
            s.sound("block.bone_block.place", &to, 1.3, 0.8 + n as f32 * 0.15);
            s.wait(14).await;
            break;
        }
    }
    s.say(voice, "Now me. Careful. CAREFUL. I'm the clever one.").await;
    let mut at = skull;
    s.sound("entity.skeleton.step", &at, 1.2, 1.2);
    s.until(60, || step(&s, head, &mut at, &home.offset(0.0, 2.6, 0.0), 0.2)).await;
    s.until(60, || step(&s, head, &mut at, &home.offset(0.0, 1.5, 0.0), 0.2)).await;
    s.sound("block.bone_block.place", &at, 1.4, 1.5);
    s.wait(20).await;
    let l = Location { yaw: facing(&home, &s.p().location), pitch: 0.0, ..home };
    s.clear();
    let him = s.mob("uniquemobs:rattler", "Yorick", l, TAME);
    s.dust("poof", &l.offset(0.0, 1.0, 0.0), 20, 0.4, 0.03);
    s.sound("entity.skeleton.ambient", &l, 1.3, 1.2);
    s.wait(24).await;
    s.say(him, "Oh, that's good. Fingers. Toes. Everything clicks.").await;
    s.say(him, if wrong == 0 { "First try, all of it. Were you a doctor? You'd be wasted on the living." } else { "One of my knees is on backwards, but I like it. I can see where I've been." }).await;
    s.gift("bone", 6);
    s.gift("arrow", 24);
    s.gift("emerald", 3);
    s.learn(if wrong == 0 { 32 } else { 22 });
    s.say(him, "If you get pepper on you, stay away from me.").await;
    let mut at = l;
    let away = s.ground(&along(&l, facing(&s.p().location, &l) as f64, 22.0));
    let mut k = 0u32;
    s.until(160, || {
        k += 1;
        if k.is_multiple_of(6) {
            s.sound("entity.skeleton.step", &at, 0.9, 1.0);
        }
        let to = Location { y: s.ground(&at).y, ..away };
        step(&s, him, &mut at, &to, 0.2)
    })
    .await;
    s.wait(4).await;
    s.sound("entity.fox.sniff", &at, 2.0, 1.2);
    s.shout(him, "Ah... ah...");
    s.wait(36).await;
    s.dust("block{block_state:\"minecraft:bone_block\"}", &at.offset(0.0, 1.0, 0.0), 60, 0.6, 0.3);
    s.sound("entity.skeleton.death", &at, 2.0, 1.0);
    s.remove(him);
    s.wait(50).await;
    true
}
