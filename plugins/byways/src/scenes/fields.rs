//! What grows, and the seasons: with the plugins Homegrown and Seasons.

use super::games::passes;
use super::thanks;
use crate::land::{along, facing, flat, put};
use crate::stage::{Event, Stage, Who};
use flint_plugin::prelude::*;

/// Something that is moved by hand goes one step to a place. True: it is there.
pub fn step(s: &Stage, who: Who, at: &mut Location, to: &Location, far: f64) -> bool {
    let (dx, dy, dz) = (to.x - at.x, to.y - at.y, to.z - at.z);
    let left = (dx * dx + dy * dy + dz * dz).sqrt();
    let k = if left <= far { 1.0 } else { far / left };
    let yaw = if dx.hypot(dz) > 0.05 { facing(at, to) } else { at.yaw };
    *at = Location { yaw, pitch: 0.0, ..at.offset(dx * k, dy * k, dz * k) };
    s.move_to(who, *at);
    k >= 1.0
}

/// One of the birds after the cabbages.
struct Bird {
    who: Who,
    at: Location,
    /// The cabbage it is after; none: it flies off.
    after: Option<usize>,
    to: Location,
    /// Beats it has been eating, or has to wait.
    ate: u32,
}

pub async fn shoo(s: Stage) -> bool {
    let crows = crate::plugin::runs("wilderkin");
    let marrow = s.person("marrow", "Mrs. Marrow", s.on(3.6, 3.2));
    s.holds(marrow, "minecraft:iron_hoe");
    let mut row: Vec<Option<(Who, Location)>> = (0..7)
        .map(|k| {
            let l = s.on(k as f64 * 1.3 - 3.9, 0.0);
            s.block("farmland[moisture=7]", l.offset(0.0, 0.01, 0.0), [1.2, 0.12, 1.2]);
            let plant = l.offset(0.0, 0.12, 0.0);
            Some((s.block("homegrown:cabbage_seeds[age=3]", plant, [1.0; 3]), plant))
        })
        .collect();
    let fence = s.on(0.0, -2.0);
    let sky = |s: &Stage| {
        let l = along(&fence, s.unit() * 360.0, 13.0);
        let g = s.ground(&l);
        if crows { g.offset(0.0, 6.0, 0.0) } else { g }
    };
    if !s.hail(marrow, &["Hey! Got a minute?", "Quick, before the birds come back! Over here!"], 7.0, 1_100).await {
        return false;
    }
    let n = s.ask(marrow, "Those birds have ruined half my cabbages. I just need a minute to grab my netting—can you chase them off for me?", &["Sure thing.", "Sorry, can't right now."]).await;
    if n != Some(0) {
        if n.is_some() {
            s.say(marrow, "Suit yourself. Good luck finding fresh cabbage anywhere else.").await;
        }
        return n.is_some();
    }
    s.mutter(marrow, "Run right up to them—shouting doesn't faze them anymore.");
    s.leave_to(marrow, &s.on(16.0, -6.0), 1.2);
    s.wait(30).await;
    let kind = if crows { "wilderkin:crow" } else { "minecraft:chicken" };
    let mut birds: Vec<Bird> = (0..3u32)
        .map(|n| {
            let at = sky(&s);
            Bird { who: s.mob(kind, "A bird", at, "{NoAI:1b,NoGravity:1b,Silent:1b,Invulnerable:1b}"), at, after: None, to: at, ate: n * 25 }
        })
        .collect();
    let end = s.now() + 1_200;
    let mut beat = 0u32;
    s.until(1_300, || {
        beat += 1;
        let me = s.p().location;
        for n in 0..birds.len() {
            let taken: Vec<usize> = birds.iter().filter_map(|b| b.after).collect();
            let b = &mut birds[n];
            let Some(k) = b.after else {
                // Off it goes, and round again.
                if step(&s, b.who, &mut b.at, &b.to, 0.55) {
                    if b.ate > 0 {
                        b.ate -= 1;
                        continue;
                    }
                    let left: Vec<usize> = (0..row.len()).filter(|k| row[*k].is_some() && !taken.contains(k)).collect();
                    if !left.is_empty() {
                        b.after = Some(left[s.below(left.len())]);
                    }
                }
                continue;
            };
            let Some((plant, there)) = row[k] else {
                b.after = None;
                continue;
            };
            if flat(&me, &b.at) < 2.3 {
                b.after = None;
                b.ate = 18 + s.below(30) as u32;
                b.to = sky(&s);
                s.sound(if crows { "entity.parrot.fly" } else { "entity.chicken.hurt" }, &b.at, 1.2, 0.8);
                s.dust("poof", &b.at.offset(0.0, 0.4, 0.0), 4, 0.2, 0.02);
                continue;
            }
            // Slower the nearer: one sees which it wants.
            let speed = if flat(&b.at, &there) > 4.0 { 0.4 } else { 0.2 };
            if step(&s, b.who, &mut b.at, &there.offset(0.0, if crows { 0.75 } else { 0.0 }, 0.0), speed) {
                b.ate += 1;
                if b.ate.is_multiple_of(12) {
                    s.sound("entity.generic.eat", &there, 0.9, 1.4);
                    s.dust("block{block_state:\"minecraft:oak_leaves\"}", &there.offset(0.0, 0.6, 0.0), 8, 0.2, 0.05);
                }
                if b.ate > 55 {
                    s.remove(plant);
                    row[k] = None;
                    b.after = None;
                    b.ate = 60;
                    b.to = sky(&s);
                    s.sound("entity.player.burp", &there, 0.8, 1.5);
                }
            } else {
                b.ate = 0;
            }
        }
        if beat.is_multiple_of(10) {
            let n = row.iter().flatten().count();
            s.hint(&format!("§f{}s §7left | §a{n} §7cabbages — run close to shoo the birds!", end.saturating_sub(s.now()) / 20));
        }
        s.now() >= end || row.iter().all(Option::is_none)
    })
    .await;
    for b in &birds {
        s.puff(b.who);
    }
    let left = row.iter().flatten().count();
    let marrow = s.person("marrow", "Mrs. Marrow", s.on(5.5, 1.0));
    s.holds(marrow, "minecraft:cobweb");
    s.shout(marrow, "Found the net! Right on the hook where I left it!");
    s.walk(marrow, &s.on(2.0, 2.0), 1.1, 100).await;
    s.wait(30).await;
    let line = match left {
        7 => "All seven untouched! You're better than any scarecrow I've built.",
        4..=6 => "Saved most of the patch! Here, take your share.",
        1..=3 => "Well, at least a few survived. Go ahead and take them for the trouble.",
        _ => "Not a single one left... what were you doing out here, making friends with them?",
    };
    s.say(marrow, line).await;
    if left > 0 {
        s.give(ItemStack::new("homegrown:cabbage", left as u8));
        s.learn(6 + left as i32 * 4);
    }
    if left == 7 {
        s.give(ItemStack::new("homegrown:cabbage_rolls", 4));
        s.say(marrow, "Take these cabbage rolls too—made them this morning.").await;
    } else if left == 0 {
        s.give(ItemStack::new("homegrown:cabbage_seeds", 3));
        s.say(marrow, "Here, take some spare seeds. Try growing your own and see how hard it is.").await;
    }
    s.wait(60).await;
    true
}

pub async fn soup(s: Stage) -> bool {
    // What can go in, whether it is red, and what she remembers of it.
    let pantry: [(&str, &str, bool, [&str; 2]); 6] = [
        ("chili", "Chili", true, ["She never let me touch it with bare hands.", "Grandad drank a whole bucket of water after every bowl."]),
        ("tomato", "Tomato", true, ["Kids used to chuck them at fences when they went soft.", "Squash one in your pocket and you'll regret it all afternoon."]),
        ("strawberry", "Strawberry", true, ["Everyone swore it had no business being in a soup pot.", "Half the basket always disappeared before I made it back from the patch."]),
        ("onion", "Onion", false, ["Always had her wiping her eyes over the chopping board.", "You peel off one layer and there's just another underneath."]),
        ("corn", "Corn", false, ["Always got stuck in Grandad's teeth.", "Grows tall on a stalk, and she always joked about it having ears."]),
        ("leek", "Leek", false, ["Too long for the kettle—the green tops always stuck out the side.", "Sturdy enough that she once chased a fox out of the yard with one."]),
    ];
    let pot = s.at();
    s.block("campfire[lit=true]", pot, [1.0; 3]);
    s.block("cauldron", pot.offset(0.0, 0.45, 0.0), [0.95; 3]);
    s.block("orange_terracotta", pot.offset(0.0, 1.1, 0.0), [0.75, 0.06, 0.75]);
    s.every(14, move |s| {
        s.dust("bubble_pop", &pot.offset(0.0, 1.25, 0.0), 3, 0.2, 0.01);
        s.dust("poof", &pot.offset(0.0, 1.5, 0.0), 1, 0.12, 0.02);
    });
    s.every(50, move |s| s.sound("block.campfire.crackle", &pot, 0.9, 1.0));
    let bettina = s.person("bettina", "Bettina", s.on(-1.5, -0.6));
    s.holds(bettina, "minecraft:wooden_shovel");
    let table = s.on(2.6, 0.0);
    let mut things = Vec::new();
    for (n, (id, name, ..)) in pantry.iter().enumerate() {
        let l = put(&Location { yaw: s.at().yaw, ..table }, n as f64 * 0.74 - 1.1, 0.0, 0.0);
        s.block("spruce_planks", l, [0.74, 0.7, 0.74]);
        let on = l.offset(0.0, 0.95, 0.0);
        let thing = s.item(&format!("homegrown:{id}"), Location { yaw: s.at().yaw, ..on }, 0.55, false);
        s.words(&format!("§f{name}"), on.offset(0.0, 0.5, 0.0), 0.5);
        things.push((thing, s.grip(name, l.offset(0.0, 0.7, 0.0), 0.74, 0.75), on));
    }
    let right = s.below(pantry.len());
    let (_, name, red, clues) = pantry[right];
    if !s.hail(bettina, &["Hey, got a minute to help me taste-test?", "Excuse me! I need a second opinion on this soup!"], 6.0, 1_100).await {
        return false;
    }
    s.say(bettina, "I'm trying to recreate my grandma's soup, but I'm missing one last ingredient.").await;
    s.say(bettina, if red { "I remember it was something red." } else { "I know for sure it wasn't red." }).await;
    s.mutter(bettina, clues[0]);
    let mut out = [false; 6];
    let mut wrong = 0;
    let mut told = false;
    loop {
        s.events();
        let mut pick = None;
        let mut beat = 0u32;
        s.until(1_500, || {
            beat += 1;
            if beat.is_multiple_of(150) {
                s.hint(if told { "§7Click an ingredient to toss it into the pot" } else { "§7Listen to Bettina's clue, then click an ingredient" });
            }
            if beat == 90 {
                told = true;
                s.mutter(bettina, clues[wrong.min(1)]);
            }
            pick = s.events().into_iter().find_map(|e| match e {
                Event::Click { on, .. } | Event::Blow { on, .. } => things.iter().position(|t| t.1 == on).filter(|n| !out[*n]),
                _ => None,
            });
            pick.is_some() || s.away(bettina) > 24.0
        })
        .await;
        let Some(n) = pick else {
            return true;
        };
        out[n] = true;
        let (thing, grip, mut at) = things[n];
        s.remove(grip);
        for (to, far) in [(pot.offset(0.0, 2.3, 0.0), 0.3), (pot.offset(0.0, 1.1, 0.0), 0.3)] {
            s.until(60, || step(&s, thing, &mut at, &to, far)).await;
        }
        s.remove(thing);
        s.sound("entity.generic.splash", &pot, 0.8, 1.3);
        s.dust("splash", &pot.offset(0.0, 1.3, 0.0), 14, 0.2, 0.1);
        s.wait(24).await;
        s.sound("entity.generic.drink", &s.place(bettina), 0.9, 1.0);
        s.wait(30).await;
        if n == right {
            break;
        }
        wrong += 1;
        s.dust("smoke", &pot.offset(0.0, 1.5, 0.0), 26, 0.3, 0.04);
        s.sound("block.brewing_stand.brew", &pot, 1.0, 0.6);
        if wrong == 2 {
            s.say(bettina, "Ugh, no, that completely ruined the batch.").await;
            s.say(bettina, "Don't worry about it, I'll start fresh tomorrow. Take a couple salads for trying.").await;
            s.give(ItemStack::new("homegrown:garden_salad", 2));
            s.learn(8);
            s.wait(50).await;
            return true;
        }
        s.say(bettina, s.one(&["Nope, definitely not that. Way off.", "Ugh, no, that tastes completely wrong. Let me think..."])).await;
        s.mutter(bettina, clues[1]);
    }
    s.dust("heart", &s.place(bettina).offset(0.0, 2.0, 0.0), 4, 0.3, 0.0);
    s.wait(20).await;
    s.say(bettina, "Wait...").await;
    s.say(bettina, "That's it! Tastes just like Sunday dinner at Gran's.").await;
    s.say(bettina, &format!("{name}! Of course it was {name}. Here, take a few bowls with you.")).await;
    s.give(ItemStack::new("homegrown:chili_stew", 1).named("§rGran's Soup").lore("§7Just how Bettina remembered it"));
    s.give(ItemStack::new("homegrown:onion_soup", 2));
    s.learn(if wrong == 0 { 30 } else { 20 });
    s.wait(70).await;
    true
}

/// One of the two behind the wall.
struct Kid {
    who: Who,
    at: Location,
    up: bool,
    next: u64,
}

pub async fn snowballs(s: Stage) -> bool {
    // Their wall; the player gets one as well, on the near side.
    for (front, wide) in [(-4.5, 4), (6.5, 2)] {
        for k in -wide..=wide {
            let l = s.on(k as f64 * 0.9, front);
            s.block("snow_block", l, [0.95, if k % 2 == 0 { 1.0 } else { 0.8 }, 0.8]);
        }
    }
    let places = [-2.2, 1.8].map(|x| Location { yaw: s.at().yaw, ..s.on(x, -5.6) });
    let mut kids: Vec<Kid> = [("nell", "Nell"), ("otis", "Otis")]
        .iter()
        .zip(places)
        .map(|((skin, name), at)| {
            let who = s.still(skin, name, at, NpcPose::Standing);
            let _ = server::set_attribute(who.0, "minecraft:scale", 0.72);
            s.holds(who, "minecraft:snowball");
            Kid { who, at, up: true, next: 0 }
        })
        .collect();
    let (nell, otis) = (kids[0].who, kids[1].who);
    if !s.hail(nell, &["Hey! This is our fort!", "Stop right there or we're throwing snowballs!"], 14.0, 1_100).await {
        return false;
    }
    let n = s.ask(nell, "First to three hits wins! Take cover behind that snow wall—we'll even lend you snowballs.", &["You're on!", "I surrender."]).await;
    if n != Some(0) {
        if n.is_some() {
            s.shout(otis, "Ha! They surrendered! The hill is ours, Nell!");
            s.wait(70).await;
        }
        return n.is_some();
    }
    let had = s.count("snowball");
    s.give(ItemStack::new("minecraft:snowball", 16));
    s.mutter(otis, "And no packing ice in them! Mom's rule!");
    s.wait(40).await;
    s.hint("§7Hit them when they pop up to throw. Sneak behind your wall for cover!");
    s.events();
    let mut mine: Vec<(i32, Location)> = Vec::new();
    let mut theirs: Vec<(Who, Location, Vec3)> = Vec::new();
    let (mut me, mut they) = (0, 0);
    let start = s.now();
    for (n, k) in kids.iter_mut().enumerate() {
        k.up = false;
        k.next = start + 30 + n as u64 * 24;
        s.move_to(k.who, k.at.offset(0.0, -1.2, 0.0));
    }
    let mut said = 0;
    let done = s
        .until(3_000, || {
            for e in s.events() {
                if let Event::Launch { by, shot } = e
                    && by == s.p().id
                {
                    mine.push((shot, s.p().eyes()));
                }
            }
            let now = s.now();
            for k in kids.iter_mut().filter(|k| now >= k.next) {
                if k.up {
                    // It throws and is down again.
                    let from = k.at.offset(0.0, 1.35, 0.0);
                    let to = s.p().eyes().offset(s.unit() * 2.4 - 1.2, -0.5, s.unit() * 2.4 - 1.2);
                    let far = flat(&from, &to).max(1.0);
                    let speed = 0.85;
                    let time = far / speed;
                    let v = Vec3::new((to.x - from.x) / far * speed, (to.y - from.y) / time + 0.015 * time, (to.z - from.z) / far * speed);
                    theirs.push((s.item("minecraft:snowball", from, 0.4, false), from, v));
                    s.swing(k.who);
                    s.sound("entity.snowball.throw", &from, 1.0, 0.8);
                    s.move_to(k.who, k.at.offset(0.0, -1.2, 0.0));
                    k.up = false;
                    k.next = now + 44 + s.below(50) as u64;
                } else {
                    k.at.yaw = facing(&k.at, &s.p().location);
                    s.move_to(k.who, k.at);
                    k.up = true;
                    k.next = now + 26 + s.below(12) as u64;
                }
            }
            mine.retain_mut(|(id, was)| {
                let ball = server::get_entity(*id);
                let is = ball.as_ref().map_or(*was, |b| b.location);
                let ahead = server::velocity(*id).map_or(is, |v| is.offset(v.x * 2.0, v.y * 2.0, v.z * 2.0));
                if let Some(k) = kids.iter_mut().find(|k| k.up && passes(was, &ahead, &k.at.offset(0.0, 0.8, 0.0)) < 0.85) {
                    me += 1;
                    let at = k.at.offset(0.0, 1.0, 0.0);
                    s.dust("item{item:\"minecraft:snowball\"}", &at, 20, 0.3, 0.1);
                    s.sound("block.snow.break", &at, 1.4, 1.0);
                    s.move_to(k.who, k.at.offset(0.0, -1.2, 0.0));
                    k.up = false;
                    k.next = now + 70;
                    server::remove_entity(*id);
                    s.hint(&format!("§aHit! §fYou {me} - {they} Kids"));
                    return false;
                }
                *was = is;
                ball.is_some()
            });
            theirs.retain_mut(|(ball, at, v)| {
                let was = *at;
                for _ in 0..2 {
                    *at = at.offset(v.x, v.y, v.z);
                    v.y -= 0.03;
                }
                let p = s.p().location;
                let middle = p.offset(0.0, if s.p().sneaking { 0.6 } else { 0.95 }, 0.0);
                // Whoever ducks behind the wall is safe, and what flies low hits it.
                let wall = put(&s.at(), 0.0, 0.0, 6.5);
                let ducks = s.p().sneaking && flat(&p, &wall) < 3.0 && flat(&p, &s.at()) > 6.9;
                let low = flat(at, &wall) < 3.0 && flat(at, &s.at()) > 6.0 && (ducks || at.y < s.at().y + 0.9);
                if !low && passes(&was, at, &middle) < 0.75 {
                    they += 1;
                    s.dust("item{item:\"minecraft:snowball\"}", &middle, 24, 0.3, 0.1);
                    s.sound("block.snow.break", &p, 1.4, 0.9);
                    s.hint(&format!("§cDirect hit! §fYou {me} - {they} Kids"));
                    s.remove(*ball);
                    return false;
                }
                if low || at.y < p.y - 1.5 {
                    s.dust("item{item:\"minecraft:snowball\"}", at, 8, 0.2, 0.05);
                    s.remove(*ball);
                    return false;
                }
                s.move_to(*ball, *at);
                true
            });
            if said == 0 && (me == 2 || they == 2) {
                said = 1;
                s.mutter(nell, if me == 2 { "Otis, they're actually good! Use the secret move!" } else { "Just one more hit!" });
            }
            me >= 3 || they >= 3 || s.away(nell) > 40.0
        })
        .await;
    for (b, ..) in theirs.drain(..) {
        s.remove(b);
    }
    let left = s.count("snowball").saturating_sub(had);
    if left > 0 {
        server::take_item(s.p().id, "minecraft:snowball", left);
    }
    for k in &kids {
        s.move_to(k.who, k.at);
    }
    if !done || me == they {
        return true;
    }
    s.wait(20).await;
    if me > they {
        s.say(otis, "Nell, I made up the secret move. There is no secret move.").await;
        s.say(nell, "Ugh, fine, you win! Here's the fort's prize stash.").await;
        s.gift("cookie", 9);
        s.learn(if they == 0 { 35 } else { 22 });
        if they == 0 {
            s.say(otis, "Didn't even land one on you. Nice throwing!").await;
            s.give(ItemStack::new("minecraft:snowball", 16).named("§rOtis's Best Snowballs").lore("§7Perfectly packed, no ice"));
        }
    } else {
        s.shout(nell, "We win! Better luck next winter!");
        s.wait(50).await;
        s.say(otis, "Here, have a couple cookies anyway. Good match!").await;
        s.gift("cookie", 2);
        s.learn(8);
    }
    s.wait(60).await;
    true
}

pub async fn last_leaf(s: Stage) -> bool {
    let foot = s.at();
    // An old tree, nearly bare.
    s.block("dark_oak_wood", foot, [0.9, 5.2, 0.9]);
    for (n, (turn, high, long, lean)) in [(0.0, 3.5, 3.0, 0.5f64), (90.0, 4.1, 2.6, 0.7), (180.0, 3.9, 3.2, 0.45), (270.0, 4.5, 2.2, 0.8)].into_iter().enumerate() {
        let yaw = foot.yaw as f64 + turn;
        let reach = long / 2.0 * lean.cos();
        let out = along(&foot, yaw, reach + 0.2).offset(0.0, high + long / 2.0 * lean.sin(), 0.0);
        // A thick part, and a thinner one that goes on more steeply.
        let along_x = (out.x - foot.x).abs() > (out.z - foot.z).abs();
        let size = |long: f64, thick: f64| if along_x { [long, thick, thick] } else { [thick, thick, long] };
        s.leaning("dark_oak_wood", out, size(long, 0.42), lean, (out, foot));
        let twig = along(&foot, yaw, reach * 2.0 + 0.45).offset(0.0, high + long * lean.sin() + 0.35, 0.0);
        s.leaning("dark_oak_wood", twig, size(1.5, 0.2), lean + 0.35, (twig, foot));
        s.block(["orange_terracotta", "red_terracotta", "yellow_terracotta"][n % 3], along(&foot, yaw, reach * 2.0 + 0.9).offset(0.0, high + long * lean.sin() + 0.75, 0.0), [0.42, 0.09, 0.42]);
    }
    let wren = s.person("wren", "Wren", s.on(2.6, 2.2));
    if !s.hail(wren, &["Don't step on them! You're supposed to catch them!", "Whoa, almost got that one! Come try!"], 6.5, 1_100).await {
        return false;
    }
    s.say(wren, "Catch three falling leaves before they hit the ground and you get a wish!").await;
    s.mutter(wren, "Just stand right underneath them as they drift down!");
    let mut caught = 0;
    for n in 0..6 {
        s.wait(24).await;
        let color = ["orange_terracotta", "red_terracotta", "yellow_terracotta"][n % 3];
        let turn = s.p().location;
        // It comes down where the player has to go, but can.
        let mut line = along(&foot, facing(&foot, &turn) as f64 + s.unit() * 120.0 - 60.0, 2.4 + s.unit() * 1.6).offset(0.0, 7.2, 0.0);
        let floor = s.ground(&Location { y: foot.y, ..line }).y;
        let (way, swing, wide) = (s.unit() * 360.0, s.unit() * 6.0, 1.1 + n as f64 * 0.18);
        let leaf = s.block(color, line, [0.55, 0.07, 0.55]);
        s.sound("block.azalea_leaves.fall", &line, 1.5, 1.0);
        s.hint("§7Here comes one—get underneath it!");
        let mut t = 0.0f64;
        let mut hit = false;
        s.until(400, || {
            t += 0.1;
            line = line.offset(0.0, -0.075, 0.0);
            let drift = along(&line, way, (t * 1.3 + swing).sin() * wide + t * 0.12);
            let l = Location { yaw: 0.0, pitch: 0.0, ..drift.offset(0.0, (t * 2.6 + swing).cos() * 0.18, 0.0) };
            s.move_to(leaf, l);
            let p = s.p().location;
            hit = flat(&p, &l) < 0.85 && l.y - p.y < 2.0 && l.y - p.y > 0.2;
            hit || l.y <= floor + 0.05
        })
        .await;
        s.remove(leaf);
        if hit {
            caught += 1;
            s.sound("block.amethyst_block.chime", &s.p().location, 1.2, 0.8 + caught as f32 * 0.2);
            s.dust("wax_on", &s.p().eyes().offset(0.0, 0.4, 0.0), 10, 0.3, 0.5);
            s.hint(&format!("§6Caught! §f{caught}/3"));
            if caught == 3 {
                break;
            }
            s.mutter(wren, ["Nice catch!", "That's two—just one more!"][caught - 1]);
        } else {
            s.mutter(wren, s.one(&["Ooh, drifted right past you!", "Wind took that one at the last second.", "Close! Next one's coming."]));
        }
        if s.away(wren) > 22.0 {
            return true;
        }
    }
    if caught < 3 {
        s.wait(40).await;
        s.say(wren, "Aw, that was the last leaf. Guess we try again next autumn.").await;
        s.say(wren, "Here, take some apples that dropped earlier.").await;
        s.gift("apple", 2 + caught as u8 * 2);
        s.learn(6 + caught as i32 * 4);
        s.wait(50).await;
        return true;
    }
    let n = s.ask(wren, "Three leaves! That's a wish—go on, what are you wishing for?", &["Something valuable.", "Something good to eat.", "A wish for you, too."]).await;
    s.sound("block.beacon.activate", &s.p().location, 0.7, 1.6);
    match n {
        None => return true,
        Some(0) => {
            s.say(wren, "Classic choice. Check your pockets!").await;
            s.gift("emerald", 6);
            s.gift("amethyst_shard", 4);
        }
        Some(1) => {
            s.say(wren, "Can't go wrong with food. Here you go!").await;
            s.gift("cake", 1);
            s.gift("golden_carrot", 3);
        }
        Some(_) => {
            s.say(wren, "Wait, for me?").await;
            s.wait(30).await;
            s.say(wren, "That's really sweet. I've always wanted a big dog to travel with. Here, take my lucky apple!").await;
            s.gift("golden_apple", 1);
            let l = s.on(5.0, 3.0);
            let dog = s.mob("minecraft:wolf", "A dog", l, "{variant:\"minecraft:woods\"}");
            s.sound("entity.wolf.ambient", &l, 1.4, 1.0);
            s.dust("happy_villager", &l.offset(0.0, 0.6, 0.0), 12, 0.4, 0.0);
            s.go(dog, &s.place(wren), 1.2);
            s.wait(50).await;
            s.say(wren, "No way... it actually worked!").await;
            s.leave_to(dog, &s.on(-14.0, -18.0), 1.1);
            s.leave_to(wren, &s.on(-15.0, -17.0), 1.1);
        }
    }
    s.learn(28);
    s.wait(70).await;
    true
}

pub async fn overslept(s: Stage) -> bool {
    let is = crate::plugin::season(&s.at()).unwrap_or_else(|| "summer".into());
    let warm = is == "summer" || is == "spring";
    // He is dressed for the other half of the year.
    let bed = s.at();
    s.block("hay_block[axis=x]", bed.offset(0.0, -0.55, 0.0), [2.4, 0.9, 2.4]);
    let rolf = s.still("rolf", "Rolf", bed.offset(0.0, 0.4, 0.0), NpcPose::Sleeping);
    s.wears(rolf, EquipmentSlot::Head, if warm { "minecraft:leather_helmet" } else { "minecraft:turtle_helmet" });
    s.every(70, {
        move |s| {
            if server::get_npc(rolf.0).is_some_and(|n| n.pose == NpcPose::Sleeping) {
                s.sound("entity.fox.sleep", &bed, 1.6, 0.6);
            }
        }
    });
    // What lies about: a thing for each season.
    let proofs = [("spring", "A tulip", "pink_tulip"), ("summer", "A melon", "melon"), ("autumn", "A pumpkin", "pumpkin"), ("winter", "A heap of snow", "snow_block")];
    let mut shown: Vec<(Who, Vec<Who>)> = Vec::new();
    for (n, (_, name, block)) in proofs.iter().enumerate() {
        let l = s.on([-4.0, -2.2, 2.2, 4.0][n], [0.8, 2.6, 2.6, 0.8][n]);
        let size = if *block == "pink_tulip" { [1.0; 3] } else { [0.7, 0.6, 0.7] };
        shown.push((s.grip(name, l, 0.9, 0.9), vec![s.block(block, l, size)]));
    }
    if !s.until(1_100, || s.away(rolf) < 5.0).await {
        return false;
    }
    s.pose(rolf, NpcPose::Standing);
    s.move_to(rolf, Location { yaw: facing(&bed, &s.p().location), ..bed.offset(0.0, 0.35, 0.0) });
    s.sound("entity.villager.ambient", &bed, 1.2, 0.6);
    s.wait(20).await;
    s.say(rolf, "Whoa—I'm up! Only meant to rest my eyes for five minutes.").await;
    s.say(rolf, if warm { "It was snowing when I lay down... why is it so warm? How long was I out?" } else { "It was sweltering when I lay down... why is it freezing? How long was I out?" }).await;
    s.mutter(rolf, "Don't just tell me—show me! Point to something that's in season right now.");
    s.events();
    let mut pick = None;
    let mut beat = 0u32;
    s.until(1_500, || {
        beat += 1;
        if beat % 120 == 30 {
            s.hint("§7Click the item that matches the current season (or prank him with the wrong one).");
        }
        pick = s.events().into_iter().find_map(|e| match e {
            Event::Click { on, .. } | Event::Blow { on, .. } => shown.iter().position(|x| x.0 == on),
            _ => None,
        });
        pick.is_some() || s.away(rolf) > 24.0
    })
    .await;
    let Some(n) = pick else {
        return true;
    };
    let (season, _, _) = proofs[n];
    let what = s.place(shown[n].0);
    s.sound("entity.item.pickup", &what, 1.0, 0.8);
    s.dust("happy_villager", &what.offset(0.0, 0.5, 0.0), 8, 0.3, 0.0);
    s.turn(rolf, &what);
    s.wait(30).await;
    if season == is {
        s.say(rolf, match n {
            0 => "A tulip... it's spring already? I completely slept through my own wedding!",
            1 => "A melon... summer already? I had one chore to finish before spring!",
            2 => "A pumpkin—it's autumn! Wait, who's been feeding the pigs this whole time?",
            _ => "Snow... it's winter. My wife is going to kill me.",
        })
        .await;
        s.turn(rolf, &s.p().location);
        s.say(rolf, "Thanks for giving it to me straight. Here, I clearly don't need this anymore.").await;
        if warm {
            s.wears(rolf, EquipmentSlot::Head, "");
            s.give(ItemStack::new("minecraft:leather_chestplate", 1).named("§rRolf's Winter Coat").enchant("minecraft:protection", 3).enchant("minecraft:unbreaking", 3));
        } else {
            s.wears(rolf, EquipmentSlot::Head, "");
            s.give(ItemStack::new("minecraft:turtle_helmet", 1).named("§rRolf's Swim Cap").enchant("minecraft:respiration", 2).enchant("minecraft:unbreaking", 3));
        }
        s.learn(22);
        s.wait(20).await;
        s.leave(rolf, 1.4);
        s.shout(rolf, "I'm on my way, honey!");
    } else {
        s.say(rolf, match n {
            0 => "Spring! Knew it! Time to get the garden planted.",
            1 => "Summer already? Straight to the beach, then!",
            2 => "Autumn already—better go bring in the harvest. Good thing you woke me.",
            _ => "Snow! Winter! Better layer up before I freeze.",
        })
        .await;
        if n == 3 {
            s.wears(rolf, EquipmentSlot::Head, "minecraft:leather_helmet");
            s.wears(rolf, EquipmentSlot::Chest, "minecraft:leather_chestplate");
            s.wears(rolf, EquipmentSlot::Legs, "minecraft:leather_leggings");
        }
        s.turn(rolf, &s.p().location);
        s.say(rolf, "Appreciate the help, traveler. Here's a little something for waking me.").await;
        s.gift("emerald", 2);
        s.gift("cookie", 3);
        s.learn(12);
        s.leave(rolf, 1.1);
        s.wait(80).await;
        s.shout(rolf, "Wait a minute...");
    }
    if s.chance(0.3) {
        thanks(&s, false);
    }
    s.wait(90).await;
    true
}
