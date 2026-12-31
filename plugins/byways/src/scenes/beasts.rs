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
    if !s.hail(ebbo, &["Hey! You! That raccoon took my teeth!", "Stop him! He'th got my dentures!"], 9.0, 1_100).await {
        return false;
    }
    s.say(ebbo, "I set them down for one second to wash my face, and he popped them right into his mouth!").await;
    s.mutter(ebbo, "He'th too quick to catch, I've tried. Toss him some food to distract him—here, take these!");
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
                    s.mutter(ebbo, ["He'th chewing with my own teeth!", "One more bite! He'th slowing down!"][fed - 1]);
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
            s.hint("§7Drop food near the raccoon—he's too fast to catch.");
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
    s.hint("§7He dropped the dentures! Pick them up.");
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
        s.hint("§7They're covered in crumbs. Better hand them back to Ebbo.");
        if !s.until(700, || s.away(ebbo) < 3.5).await {
            return true;
        }
    }
    let left = s.count("bread").saturating_sub(had);
    s.mutter(ebbo, "Oh, thank you. Give me a second here—don't look.");
    s.wait(50).await;
    s.sound("block.bone_block.place", &s.place(ebbo), 1.2, 1.2);
    s.wait(24).await;
    s.say(ebbo, "Ah, much better. Sixty-six sassafras sticks. Good as new!").await;
    s.say(ebbo, if left > 0 { "Go ahead and keep the extra bread. Hard crust always gets under the plate anyway." } else { "Tastes a little like sourdough and raccoon, but I'll live. Thanks for the help." }).await;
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
    if !s.hail(lady, &["One, two, three, four... where's the fifth?", "Excuse me! Have you seen another duck around here?"], 6.5, 1_100).await {
        return false;
    }
    s.say(lady, "I started out with five this morning, and now there are only four.").await;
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
    s.say(lady, "Hear that? He's right nearby—he loves playing hide and seek.").await;
    s.hint("§7You hear a quack right behind you.");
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
                    1 => s.mutter(lady, "There he is! Right behind you—oops, he ducked around again!"),
                    2 => s.mutter(lady, "He's circling behind you! Spin around fast!"),
                    _ => {}
                }
                turn = p.yaw as f64 + 180.0;
            }
            if beat.is_multiple_of(200) {
                s.hint("§7It's staying behind you—spin around faster than it can waddle!");
            }
            seen >= 3 || s.away(lady) > 28.0
        })
        .await;
    if !found || seen < 3 {
        return true;
    }
    s.hint("§7Caught red-handed. The duck gives up and waddles back into line.");
    let home = Location { yaw: s.at().yaw, ..s.on(2.75, 0.0) };
    s.until(300, || step(&s, fifth, &mut at, &home, 0.16)).await;
    at = Location { yaw: home.yaw, ..at };
    s.move_to(fifth, at);
    four.push((fifth, at));
    s.say(lady, "One, two, three, four, five! All present and accounted for.").await;
    s.say(lady, "That's Gerald. He pulls this every week. Thank you for catching him!").await;
    // Off they go, one behind the other.
    let away = facing(&s.p().location, &s.at()) as f64;
    s.leave_to(lady, &s.ground(&along(&s.at(), away, 40.0)), 0.8);
    s.gift("egg", 5);
    s.gift("feather", 5);
    s.gift("emerald", 3);
    s.learn(20);
    s.mutter(lady, "Come along, everybody! Single file! Eyes front, Gerald!");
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
    if !s.hail(lady, &["Don't be shy! He just wants to sniff you!", "He's completely harmless! Well, mostly!"], 13.0, 1_100).await {
        return false;
    }
    let n = s.ask(lady, "Isn't he precious? The breeder at the market told me he's a rare river spaniel. Come say hi!", &["Hello, Biscuit.", "Ma'am, that's a crocodile."]).await;
    match n {
        None => return true,
        Some(0) => s.say(lady, "Aw, he likes you! Look at that big grin.").await,
        Some(_) => {
            s.say(lady, "Nonsense, he's a spaniel! I paid extra for the pedigree papers and everything.").await;
        }
    }
    s.mutter(lady, "Just hold still whenever he looks at you so he doesn't get overexcited. Come give his nose a scratch!");
    s.wait(50).await;
    // Grandmother's footsteps.
    if flat(&s.p().location, &at) < 7.0 {
        s.hint("§7Step back a bit first.");
        s.until(600, || flat(&s.p().location, &at) > 7.5).await;
    }
    s.hint("§7Move closer while Biscuit looks away. Freeze when he looks at you!");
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
                    s.hint("§c§lHe's looking—freeze!");
                } else {
                    s.hint("§aHe looked away—move!");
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
                s.mutter(lady, ["Biscuit! Mind your manners! He's only teething!", "He's usually so gentle, I promise!", "That just means he wants to play!"][(snaps - 1) % 3]);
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
        s.say(lady, "Oh dear, he must be cranky. He stayed up half the night chewing on the mailman's satchel.").await;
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
    s.hint("§7Biscuit closes his eyes as you scratch his snout.");
    for _ in 0..3 {
        s.dust("heart", &at.offset(0.0, 1.1, 0.0), 2, 0.4, 0.0);
        s.sound("entity.hoglin.ambient", &at, 0.8, 0.4);
        s.wait(26).await;
    }
    s.say(lady, "Who's a good boy? He almost never lets strangers pet him without losing a glove first!").await;
    s.sound("entity.player.burp", &at, 1.3, 0.5);
    s.dust("item{item:\"minecraft:leather_boots\"}", &at.offset(0.0, 0.7, 0.0), 12, 0.3, 0.1);
    s.wait(24).await;
    s.say(lady, "Oh, look—he brought you a present! That's a sturdy boot, too. Go on, take it.").await;
    s.give(ItemStack::new("minecraft:leather_boots", 1).named("§rMailman's Boot").lore("§7Slightly chewed").enchant("minecraft:feather_falling", 4).enchant("minecraft:depth_strider", 2));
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
    if !s.hail(fern, &["Hold it! Don't spook the bushes!", "Keep quiet—one of those bushes is breathing!"], 6.0, 1_100).await {
        return false;
    }
    s.say(fern, "There were five azaleas here ten minutes ago. I stopped to sharpen my pencil, and now there are six.").await;
    s.say(fern, "One of them's a mimic. I'd check myself, but I don't want to get blown up before dinner.").await;
    s.mutter(fern, "Watch closely—it twitches now and then, and it hisses if you get close. Point out the fake!");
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
                s.hint("§7Watch and listen closely, then click the bush that's a fake.");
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
            s.say(fern, "Nope, that was another real azalea. Oh—look out!").await;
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
            s.mutter(fern, "There it goes! It bolted—and it's fast!");
            s.until(100, || step(&s, it, &mut at, &away, 0.38)).await;
            s.puff(it);
            s.wait(20).await;
            s.gift("sweet_berries", 6);
            s.learn(8);
            s.wait(50).await;
            return true;
        }
        s.mutter(fern, "Nope, that was a real bush. Keep looking.");
    }
    let mut at = Location { yaw: facing(&hides, &s.p().location), ..hides };
    let it = s.mob("uniquemobs:briarfuse", "Not a bush", at, TAME);
    s.sound("entity.creeper.primed", &at, 1.2, 1.0);
    s.shout(fern, "That's the one! Careful, don't poke it!");
    // It is more frightened than anybody.
    for k in 0..14 {
        let a = if k % 2 == 0 { 0.07 } else { -0.07 };
        s.move_to(it, at.offset(a, 0.0, a));
        s.wait(2).await;
    }
    s.hint("§7It looks more scared of you than you are of it.");
    s.wait(20).await;
    let away = s.ground(&along(&hides, facing(&s.p().location, &hides) as f64, 20.0));
    s.until(110, || step(&s, it, &mut at, &away, 0.4)).await;
    s.puff(it);
    s.say(fern, "It actually ran! None of the field guides mention that—guess nobody usually sticks around to find out.").await;
    s.say(fern, "Thanks for the help! Take the berries and gunpowder it left behind.").await;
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
        ("His legs", "bone_block[axis=y]", [0.36, 0.75, 0.2], 0.0, "Start from the bottom—grab my legs first."),
        ("His hips", "smooth_quartz", [0.5, 0.18, 0.26], 0.75, "Next up is the pelvis. The short flat piece."),
        ("His ribs", "bone_block[axis=x]", [0.56, 0.55, 0.28], 0.93, "Now the ribcage. Careful, it's drafty."),
        ("His arms", "bone_block[axis=x]", [1.5, 0.15, 0.15], 1.3, "Last are the arms—the long ones!"),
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
    if !s.hail(voice, &["Hey! Down here by your boots!", "Watch your step—my shins are right over there!"], 5.5, 1_100).await {
        return false;
    }
    s.say(voice, "Sneezed too hard and fell clean apart. Happens more than you'd think.").await;
    s.mutter(voice, "Mind putting me back together? Bottom to top—I'll call out the pieces.");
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
                s.mutter(voice, if n == 4 { "Hey, that's not even mine—that's honeycomb! Put it back." } else { s.one(&["Not that one yet! Unless you want me walking on my elbows.", "Wrong piece. Go in order from the bottom up."]) });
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
    s.say(voice, "Alright, now pop my head back on. Gently!").await;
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
    s.say(him, "Oh, that's a relief. Everything's back in its socket.").await;
    s.say(him, if wrong == 0 { "First try on every bone! You've got a knack for this." } else { "Pretty sure my left knee is backwards, but it'll hold. Thanks for the help." }).await;
    s.gift("bone", 6);
    s.gift("arrow", 24);
    s.gift("emerald", 3);
    s.learn(if wrong == 0 { 32 } else { 22 });
    s.say(him, "Well, I'd better get moving before the pollen picks up.").await;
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
    s.shout(him, "Ah... ah-choo!");
    s.wait(36).await;
    s.dust("block{block_state:\"minecraft:bone_block\"}", &at.offset(0.0, 1.0, 0.0), 60, 0.6, 0.3);
    s.sound("entity.skeleton.death", &at, 2.0, 1.0);
    s.remove(him);
    s.wait(50).await;
    true
}
