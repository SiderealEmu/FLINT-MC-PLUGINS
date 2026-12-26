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
    if !s.hail(marrow, &["You! Have you got arms?", "Quick, before they're back! Over here!"], 7.0, 1_100).await {
        return false;
    }
    let n = s.ask(marrow, "They've had half my cabbages. I need one minute to find the net. Can you run about and look horrible?", &["That I can do.", "Not today."]).await;
    if n != Some(0) {
        if n.is_some() {
            s.say(marrow, "Then you'll have no soup, and it'll be your own fault.").await;
        }
        return n.is_some();
    }
    s.mutter(marrow, "Get right up to them. They don't care about shouting. I've tried shouting.");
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
            s.hint(&format!("§f{} §7seconds, §a{n} §7cabbages. Run right up to them!", end.saturating_sub(s.now()) / 20));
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
    s.shout(marrow, "Found it! It was on the hook! It's always on the hook!");
    s.walk(marrow, &s.on(2.0, 2.0), 1.1, 100).await;
    s.wait(30).await;
    let line = match left {
        7 => "All seven? They're frightened of you. I'm a bit frightened of you.",
        4..=6 => "That's more than I've ever got to keep. Hold out your hands.",
        1..=3 => "Well, it's soup for one, then. You have it. You earned it, more or less.",
        _ => "Not one. Not ONE. Did you wave at them? Did they think you were friends?",
    };
    s.say(marrow, line).await;
    if left > 0 {
        s.give(ItemStack::new("homegrown:cabbage", left as u8));
        s.learn(6 + left as i32 * 4);
    }
    if left == 7 {
        s.give(ItemStack::new("homegrown:cabbage_rolls", 4));
        s.say(marrow, "And these were for my son, but he's never scared anything.").await;
    } else if left == 0 {
        s.give(ItemStack::new("homegrown:cabbage_seeds", 3));
        s.say(marrow, "Take some seeds. Grow your own. See how YOU like it.").await;
    }
    s.wait(60).await;
    true
}

pub async fn soup(s: Stage) -> bool {
    // What can go in, whether it is red, and what she remembers of it.
    let pantry: [(&str, &str, bool, [&str; 2]); 6] = [
        ("chili", "Chili", true, ["She never let me touch that one.", "Grandad drank a whole bucket of water after. Every time. He never learned."]),
        ("tomato", "Tomato", true, ["You could throw it at people. She did.", "If you sat on one, you knew about it."]),
        ("strawberry", "Strawberry", true, ["We all said it doesn't belong in soup.", "I used to pick them, and none of them ever got home."]),
        ("onion", "Onion", false, ["She cried whenever she made it. We thought it was about Grandad.", "It had a coat on. And another under that. And another."]),
        ("corn", "Corn", false, ["It got stuck in Grandad's teeth.", "It was up on a stalk. It had ears, she said, and laughed."]),
        ("leek", "Leek", false, ["It stuck out of the pot at both ends.", "She once hit a tax man with it."]),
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
    if !s.hail(bettina, &["Can you taste?", "I need a tongue! Anybody's!"], 6.0, 1_100).await {
        return false;
    }
    s.say(bettina, "Gran's soup. There's one thing missing, and she took it to the grave. The recipe, I mean.").await;
    s.say(bettina, if red { "It was something red. I'm sure of that much." } else { "It wasn't red. I'm sure of that much." }).await;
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
                s.hint(if told { "§7Click on what goes into the pot" } else { "§7Listen to her, then click on what goes into the pot" });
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
            s.say(bettina, "No. That's worse. That's a crime, that is.").await;
            s.say(bettina, "It's all right. She'd have liked you. She couldn't cook with other people, either.").await;
            s.give(ItemStack::new("homegrown:garden_salad", 2));
            s.learn(8);
            s.wait(50).await;
            return true;
        }
        s.say(bettina, s.one(&["Bleh. No. That's just hot water with ideas.", "Oh, that's horrible. Not that. Definitely not that."])).await;
        s.mutter(bettina, clues[1]);
    }
    s.dust("heart", &s.place(bettina).offset(0.0, 2.0, 0.0), 4, 0.3, 0.0);
    s.wait(20).await;
    s.say(bettina, "...").await;
    s.say(bettina, "That's it. That's Sunday. That's Gran's kitchen, that is.").await;
    s.say(bettina, &format!("{name}! All those years. Sit down. No, stand, there's no chair. Eat.")).await;
    s.give(ItemStack::new("homegrown:chili_stew", 1).named("§rGran's Soup").lore("§7It needed something. Now it doesn't."));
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
    if !s.hail(nell, &["HALT! This is our hill!", "Halt or we throw! We're really good!"], 14.0, 1_100).await {
        return false;
    }
    let n = s.ask(nell, "First to three. That's your wall. You can have some of our snowballs, we made too many.", &["You'll be sorry.", "I give up."]).await;
    if n != Some(0) {
        if n.is_some() {
            s.shout(otis, "They gave UP! Nell! We've got a HILL!");
            s.wait(70).await;
        }
        return n.is_some();
    }
    let had = s.count("snowball");
    s.give(ItemStack::new("minecraft:snowball", 16));
    s.mutter(otis, "No ice in them! Mum said!");
    s.wait(40).await;
    s.hint("§7They come up to throw. That is when to hit them. Duck behind your own wall.");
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
                    s.hint(&format!("§aHit! §fYou {me}, they {they}"));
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
                    s.hint(&format!("§cGot you! §fYou {me}, they {they}"));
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
                s.mutter(nell, if me == 2 { "Otis! They're GOOD! Do the thing!" } else { "One more! One more!" });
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
        s.say(otis, "There is no thing, Nell. I never had a thing.").await;
        s.say(nell, "Fine. FINE. You get the treasure. It's biscuits.").await;
        s.gift("cookie", 9);
        s.learn(if they == 0 { 35 } else { 22 });
        if they == 0 {
            s.say(otis, "Not even once. Are you a soldier?").await;
            s.give(ItemStack::new("minecraft:snowball", 16).named("§rOtis's Best Ones").lore("§7No ice in them"));
        }
    } else {
        s.shout(nell, "WE WIN! We win and you're wet!");
        s.wait(50).await;
        s.say(otis, "You can have a biscuit. You tried very hard. For how old you are.").await;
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
    if !s.hail(wren, &["Don't tread on them! You have to CATCH them!", "Oh, that was a good one! Did you see that one?"], 6.5, 1_100).await {
        return false;
    }
    s.say(wren, "If you catch three before they land, you get a wish. Everybody knows that.").await;
    s.mutter(wren, "Not with your hands. You stand under it. With your head!");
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
        s.hint("§7There! Get under it.");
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
            s.hint(&format!("§6Caught! §f{caught} of 3"));
            if caught == 3 {
                break;
            }
            s.mutter(wren, ["Got it! It's on your head!", "Two! TWO! Don't move! No, do move!"][caught - 1]);
        } else {
            s.mutter(wren, s.one(&["Ooh. It went the other way.", "They do that. They wait until you're sure.", "That one didn't count. It was windy."]));
        }
        if s.away(wren) > 22.0 {
            return true;
        }
    }
    if caught < 3 {
        s.wait(40).await;
        s.say(wren, "That was the last one. Now we have to wait a whole year.").await;
        s.say(wren, "You can have an apple. It fell as well, only faster.").await;
        s.gift("apple", 2 + caught as u8 * 2);
        s.learn(6 + caught as i32 * 4);
        s.wait(50).await;
        return true;
    }
    let n = s.ask(wren, "Three! That's a wish! You mustn't tell anybody. You have to tell me, though.", &["Something shiny.", "Something to eat.", "That you get one, too."]).await;
    s.sound("block.beacon.activate", &s.p().location, 0.7, 1.6);
    match n {
        None => return true,
        Some(0) => {
            s.say(wren, "That's what everybody says. Look in your pocket. Go on.").await;
            s.gift("emerald", 6);
            s.gift("amethyst_shard", 4);
        }
        Some(1) => {
            s.say(wren, "Good. I wished for cake once, and it came in a box, and nobody knows who from.").await;
            s.gift("cake", 1);
            s.gift("golden_carrot", 3);
        }
        Some(_) => {
            s.say(wren, "Me?").await;
            s.wait(30).await;
            s.say(wren, "Nobody ever does that. I'd like a dog, then. A big one. ...Here. That's my lucky one.").await;
            s.gift("golden_apple", 1);
            let l = s.on(5.0, 3.0);
            let dog = s.mob("minecraft:wolf", "A dog", l, "{variant:\"minecraft:woods\"}");
            s.sound("entity.wolf.ambient", &l, 1.4, 1.0);
            s.dust("happy_villager", &l.offset(0.0, 0.6, 0.0), 12, 0.4, 0.0);
            s.go(dog, &s.place(wren), 1.2);
            s.wait(50).await;
            s.say(wren, "...It WORKS!").await;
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
    s.say(rolf, "Wha! I'm up! I only closed my eyes for a minute.").await;
    s.say(rolf, if warm { "It was snowing when I lay down. Why is it warm? What did I miss?" } else { "It was roasting when I lay down. Why is my nose cold? What did I miss?" }).await;
    s.mutter(rolf, "Don't TELL me. Anybody can tell me. Show me something! Something that's only there now!");
    s.events();
    let mut pick = None;
    let mut beat = 0u32;
    s.until(1_500, || {
        beat += 1;
        if beat % 120 == 30 {
            s.hint("§7Click on something that belongs to this time of the year. Or on something that does not.");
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
            0 => "A tulip. It's SPRING? Then I slept through my own wedding.",
            1 => "A melon. So it's summer. I had one job this winter. One.",
            2 => "A pumpkin. Autumn. Then who's been feeding the pig?",
            _ => "Snow. It's winter. Oh, she's going to be so angry. She's going to be so cold, and so angry.",
        })
        .await;
        s.turn(rolf, &s.p().location);
        s.say(rolf, "Thanks for being straight with me. Here, I won't be needing this one.").await;
        if warm {
            s.wears(rolf, EquipmentSlot::Head, "");
            s.give(ItemStack::new("minecraft:leather_chestplate", 1).named("§rRolf's Winter Coat").enchant("minecraft:protection", 3).enchant("minecraft:unbreaking", 3));
        } else {
            s.wears(rolf, EquipmentSlot::Head, "");
            s.give(ItemStack::new("minecraft:turtle_helmet", 1).named("§rRolf's Bathing Cap").enchant("minecraft:respiration", 2).enchant("minecraft:unbreaking", 3));
        }
        s.learn(22);
        s.wait(20).await;
        s.leave(rolf, 1.4);
        s.shout(rolf, "I'm COMING, dear!");
    } else {
        s.say(rolf, match n {
            0 => "Spring! I KNEW it! I can smell it! Oh, that's lovely.",
            1 => "Summer! Straight to the beach, then. Hold my things. No, don't.",
            2 => "Autumn already. Best get the harvest in. Good thing you came by.",
            _ => "Snow! Winter! I'd better put another coat on. And another one over that.",
        })
        .await;
        if n == 3 {
            s.wears(rolf, EquipmentSlot::Head, "minecraft:leather_helmet");
            s.wears(rolf, EquipmentSlot::Chest, "minecraft:leather_chestplate");
            s.wears(rolf, EquipmentSlot::Legs, "minecraft:leather_leggings");
        }
        s.turn(rolf, &s.p().location);
        s.say(rolf, "You've got an honest face. People must tell you that a lot.").await;
        s.gift("emerald", 2);
        s.gift("cookie", 3);
        s.learn(12);
        s.leave(rolf, 1.1);
        s.wait(80).await;
        s.shout(rolf, "...Hang on.");
    }
    if s.chance(0.3) {
        thanks(&s, false);
    }
    s.wait(90).await;
    true
}
