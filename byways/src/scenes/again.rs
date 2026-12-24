//! People one has met before. What was done then is what they come back for.

use crate::land::{along, facing, flat};
use crate::stage::{Stage, Who};
use flint_plugin::prelude::*;

pub async fn tonic(s: Stage) -> bool {
    let fenwick = s.person("fenwick", "Fenwick", s.at());
    s.shout(fenwick, "You! My favourite customer!");
    let near = s
        .until(700, || {
            if s.now().is_multiple_of(10) {
                s.go(fenwick, &s.p().location, 1.3);
            }
            s.away(fenwick) < 3.0
        })
        .await;
    if !near {
        return false;
    }
    s.stop(fenwick);
    s.say(fenwick, "Three people are about to come over that hill. I've never met them. You've never met me.").await;
    // A bush, because that is all there is.
    let back = facing(&s.at(), &s.p().location) as f64;
    let hide = s.ground(&along(&s.p().location, back + 35.0, 4.0));
    for (x, z) in [(0.0, 0.0), (0.8, 0.2), (-0.7, 0.3)] {
        s.block("azalea_leaves[persistent=true]", hide.offset(x, 0.0, z), [1.0, 1.1, 0.9]);
    }
    let behind = s.ground(&along(&hide, back, 1.1));
    s.walk(fenwick, &behind, 1.3, 90).await;
    s.move_to(fenwick, Location { yaw: facing(&behind, &hide), pitch: 0.0, ..behind });
    s.pose(fenwick, NpcPose::Crouching);
    let mob: Vec<Who> = [("customer_a", "Mrs. Plum", -1.6), ("customer_b", "Osric", 0.0), ("customer_c", "The Miller", 1.6)].into_iter().map(|(skin, name, x)| s.person(skin, name, s.on(x, -4.0))).collect();
    s.holds(mob[0], "minecraft:wooden_hoe");
    s.holds(mob[2], "minecraft:wooden_shovel");
    s.shout(mob[0], "There! Ask that one!");
    let near = s
        .until(700, || {
            if s.now().is_multiple_of(10) {
                let p = s.p().location;
                for (k, m) in mob.iter().enumerate() {
                    if s.away(*m) > 3.6 {
                        s.go(*m, &s.ground(&along(&p, facing(&p, &s.at()) as f64 + (k as f64 - 1.0) * 35.0, 2.8)), 1.1);
                    }
                }
            }
            s.away(mob[0]) < 4.4
        })
        .await;
    if !near {
        return true;
    }
    s.say(mob[1], "He said it'd grow my hair back. Look at it. It's MOSS.").await;
    s.say(mob[0], "I gave it to the cat. The cat can open doors now.").await;
    let n = s.ask(mob[0], "A man with a green bottle and a smile. Which way did he go?", &["That way, over the hill.", "He's in the bush.", "It worked for me."]).await;
    match n {
        Some(0) => {
            s.say(mob[0], "Thank you. That's what honest people look like, Osric.").await;
            mob.iter().for_each(|m| s.leave(*m, 1.2));
            s.wait(110).await;
            s.pose(fenwick, NpcPose::Standing);
            s.say(fenwick, "Beautiful. Not a twitch. Have you ever thought about sales?").await;
            s.say(fenwick, "Here's my takings. Well, a slice. Well, a crumb. I've got a cat to answer for.").await;
            s.gift("emerald", 7);
            s.give(ItemStack::new("minecraft:potion", 1).named("§rThe Good Stuff").lore("§7The one he drinks himself").components("{\"minecraft:potion_contents\":{potion:\"minecraft:strong_healing\"}}"));
        }
        Some(1) => {
            s.pose(fenwick, NpcPose::Standing);
            s.shout(fenwick, "I thought we had something!");
            let run = along(&behind, back + 20.0, 45.0);
            s.leave_to(fenwick, &run, 1.45);
            s.wait(12).await;
            s.shout(mob[2], "GET HIM!");
            mob.iter().for_each(|m| s.leave_to(*m, &run, 1.35));
            s.wait(50).await;
            s.hint("§7Mrs. Plum has thrown you a purse as she ran by.");
            s.gift("emerald", 5);
            s.gift("bread", 3);
        }
        Some(_) => {
            s.say(mob[2], "...Did it?").await;
            s.say(mob[1], "What did it do for you?").await;
            s.wait(16).await;
            s.say(mob[0], "Look at them, Osric. They're standing up straight. They've got all their teeth.").await;
            s.say(mob[2], "Maybe I didn't take enough of it.").await;
            mob.iter().for_each(|m| s.leave(*m, 0.8));
            s.wait(70).await;
            s.pose(fenwick, NpcPose::Standing);
            s.say(fenwick, "I've been doing this for twenty years. I've never seen that. I've got goosebumps.").await;
            s.gift("emerald", 10);
            s.gift("honey_bottle", 3);
        }
        None => return true,
    }
    s.learn(25);
    if n != Some(1) {
        s.leave(fenwick, 1.1);
    }
    s.wait(60).await;
    true
}

pub async fn brothers(s: Stage) -> bool {
    let calf = s.mob("minecraft:cow", "The calf", s.at(), "{Age:-24000,NoAI:1b}");
    let harl = s.person("harl", "Harl", s.on(-2.4, 0.4));
    let garl = s.person("garl", "Garl", s.on(2.4, 0.4));
    if !s.hail(harl, &["It's the judge! Garl, it's the judge!", "Your Honour! Your Honour, over here!"], 7.0, 1_100).await {
        return false;
    }
    s.say(garl, "She had a calf. We never even knew she was seeing anybody.").await;
    if s.has_done("cow_shared") {
        s.say(harl, "Half each still works lovely. Mondays she cries, but so do I.").await;
    } else {
        let (won, lost) = if s.has_done("cow_harl") { (harl, garl) } else { (garl, harl) };
        s.say(won, "My cow. So it's my calf. That's just sums.").await;
        s.say(lost, "He can't even say which end the hay goes in.").await;
    }
    let n = s.ask(harl, "We've agreed on everything except the name. You do it. What's she called?", &["Harlgarl.", "Justice.", "Soup."]).await;
    let name = match n {
        Some(0) => "Harlgarl",
        Some(1) => "Justice",
        Some(_) => "Soup",
        None => return true,
    };
    let _ = server::merge_entity_data(calf.0, &format!("{{CustomName:{{text:\"{name}\"}},CustomNameVisible:1b}}"));
    s.sound("entity.cow.ambient", &s.at(), 1.0, 1.6);
    s.dust("heart", &s.at().offset(0.0, 1.2, 0.0), 5, 0.4, 0.1);
    match n {
        Some(0) => {
            s.say(garl, "Why's his bit first?").await;
            s.say(harl, "Because it's a HARL with a GARL on the back.").await;
            s.say(garl, "She's got the garl end. I'm not having the garl end!").await;
        }
        Some(1) => {
            s.say(harl, "Justice. That's... that's really good, that is.").await;
            s.say(garl, "Come here, Justice. Justice! She's eating my sleeve.").await;
            s.say(harl, "Justice is blind, Garl.").await;
        }
        _ => {
            s.say(garl, "You can't call her Soup.").await;
            s.say(harl, "She LOOKED at you when you said it. She knows.").await;
            s.wait(12).await;
            s.say(garl, "...She does look a bit like a Soup.").await;
        }
    }
    s.say(harl, "What do we owe the court? We did a cheese. It's more of a brick.").await;
    s.gift("emerald", 6);
    s.give(ItemStack::new("minecraft:pumpkin_pie", 4).named("§rCourt Cheese").lore("§7More of a brick"));
    s.gift("milk_bucket", 1);
    s.learn(20);
    let _ = server::merge_entity_data(calf.0, "{NoAI:0b}");
    [calf, harl, garl].iter().for_each(|w| s.leave(*w, 0.8));
    s.wait(60).await;
    true
}

pub async fn magpie(s: Stage) -> bool {
    let table = s.on(0.0, 1.0);
    let sideways = matches!(((s.at().yaw.rem_euclid(360.0) + 45.0) / 90.0) as i32 % 4, 0 | 2);
    let size = |long: f64, high: f64, deep: f64| if sideways { [long, high, deep] } else { [deep, high, long] };
    s.block("oak_planks", table, size(3.0, 0.85, 0.8));
    s.block("green_wool", s.on(0.0, 0.4).offset(0.0, 2.5, 0.0), size(3.4, 0.12, 2.2));
    for x in [-1.5, 1.5] {
        s.block("oak_fence", s.on(x, 1.0), [1.0, 2.5, 1.0]);
    }
    for (n, item) in ["beetroot", "carrot", "potato", "pumpkin_pie"].into_iter().enumerate() {
        let l = s.on(-1.05 + n as f64 * 0.7, 1.0);
        s.item(&format!("minecraft:{item}"), Location { y: table.y + 0.88, ..l }, 0.5, true);
    }
    let magpie = s.person("magpie_farm", "Magpie", s.on(0.0, -0.3));
    let hob = s.person("robber_b", "Little Hob", s.on(-1.6, 2.6));
    if !s.hail(magpie, &["Vegetables! Get your stupid vegetables!", "Beetroot! It's red! What more do you want!"], 6.5, 1_100).await {
        return false;
    }
    s.say(magpie, "Oh no. It's you.").await;
    s.say(magpie, "\"Find honest work.\" Do you know what time beetroot gets UP?").await;
    s.say(hob, "I like it. I've got my own bucket.").await;
    s.say(magpie, "Nobody shouts. Nobody runs. A woman gave me a biscuit yesterday. I didn't know what to do with my face.").await;
    s.hint("§7Click on Magpie to see what she sells");
    let item = |id: &str, n: u8| ItemStack::new(&format!("minecraft:{id}"), n);
    let wares = [
        TradeOffer::new(item("emerald", 1), item("beetroot_soup", 1)).times(4),
        TradeOffer::new(item("emerald", 1), item("golden_carrot", 8)).times(3),
        TradeOffer::new(item("emerald", 2), item("pumpkin_pie", 9)).times(3),
        TradeOffer::new(item("emerald", 5), item("golden_apple", 1)).times(2),
        TradeOffer::new(item("emerald", 9), item("iron_axe", 1).named("§rMagpie's Old Axe").lore("§7Retired").enchant("minecraft:sharpness", 4).enchant("minecraft:unbreaking", 3)).times(1),
    ];
    let mut opened = false;
    s.events();
    s.until(1_300, || {
        for e in s.events() {
            if let crate::stage::Event::Click { by, on } = e
                && on == magpie
                && let Some(p) = server::get_player(by)
            {
                opened |= p.open_trades("Magpie's stupid vegetables", &wares).is_ok();
            }
        }
        s.away(magpie) > 11.0
    })
    .await;
    s.shout(magpie, "And tell people! Not THAT bit. The beetroot bit!");
    s.gift("beetroot", 5);
    s.give(ItemStack::new("minecraft:cookie", 1).named("§rHalf a Biscuit").lore("§7She saved it"));
    s.learn(if opened { 25 } else { 15 });
    s.wait(80).await;
    true
}

pub async fn wick(s: Stage) -> bool {
    let wick = s.person("wick", "Wick", s.at());
    let _ = server::set_attribute(wick.0, "minecraft:scale", 0.78);
    s.shout(wick, "Oi! You with the pocket!");
    let mut n = 0;
    let near = s
        .until(900, || {
            if s.now().is_multiple_of(10) {
                s.go(wick, &s.p().location, 1.25);
            }
            if s.now().is_multiple_of(170) {
                n += 1;
                s.shout(wick, ["Slow DOWN! I'm GIVING you something!", "It's the other way round this time!"][n % 2]);
            }
            s.away(wick) < 2.4
        })
        .await;
    if !near {
        return false;
    }
    s.stop(wick);
    s.say(wick, "Hold your hand out. No. Flat. Eight, nine, ten, eleven.").await;
    s.gift("emerald", 11);
    s.say(wick, "That's what it was worth, twice, and one for the ear.").await;
    let n = s.ask(wick, "I don't owe you now. I don't owe ANYBODY. It's horrible, what do people do all day?", &["Where did you get this?", "Learn a trade.", "Come here, you."]).await;
    match n {
        Some(0) => s.say(wick, "I sweep for the glassmen. Fourteen days and I've only broken... I sweep for the glassmen.").await,
        Some(1) => s.say(wick, "I've GOT a trade. I'm just not doing it. That's the hard bit.").await,
        Some(_) => {
            s.dust("heart", &s.place(wick).offset(0.0, 1.6, 0.0), 3, 0.3, 0.1);
            s.say(wick, "Get off. Get OFF. ...All right, one second more.").await;
        }
        None => return true,
    }
    s.learn(20);
    s.leave(wick, 1.2);
    s.wait(90).await;
    s.shout(wick, "Check your pocket!");
    s.wait(26).await;
    s.give(ItemStack::new("minecraft:golden_carrot", 5).named("§rNot Stolen").lore("§7He wrote it on every one"));
    s.wait(60).await;
    true
}

pub async fn freed(s: Stage) -> bool {
    // Whether he did it was settled when he was let go.
    if s.has_done("freed_guilty") && s.fights() {
        return guilty(&s).await;
    }
    let table = s.on(0.0, 1.0);
    s.block("bricks", s.on(0.0, -1.8), [1.7, 1.5, 1.4]);
    s.block("campfire[lit=true]", s.on(0.0, -1.8).offset(0.0, 1.5, 0.0), [0.6; 3]);
    s.block("spruce_planks", table, [1.7, 0.85, 1.7]);
    for (x, z) in [(-0.4, 0.3), (0.35, 0.0), (0.0, -0.4)] {
        s.item("minecraft:bread", table.offset(x, 0.88, z), 0.6, true);
    }
    let chimney = s.on(0.0, -1.8);
    s.every(12, move |s| s.dust("campfire_cosy_smoke", &chimney.offset(0.0, 2.2, 0.0), 1, 0.1, 0.03));
    let joss = s.person("joss_baker", "Joss", s.on(-1.6, 0.2));
    if !s.hail(joss, &["I know that walk! Get over here!", "It's you! You're not going past without a loaf!"], 5.5, 1_100).await {
        return false;
    }
    s.say(joss, "They found the real one. It was the mayor's goat. It'd eaten the lot. Coins, purse, everything.").await;
    s.say(joss, "They waited three days for the evidence.").await;
    s.wait(10).await;
    s.say(joss, "You didn't know me. You just cut the rope. I think about that when I'm kneading.").await;
    s.give(ItemStack::new("minecraft:bread", 16).named("§rFree Man's Loaf").lore("§7Still warm"));
    s.gift("cake", 1);
    s.gift("emerald", 5);
    s.learn(30);
    s.feel("saturation", 3, 0);
    s.until(400, || s.away(joss) > 12.0).await;
    true
}

async fn guilty(s: &Stage) -> bool {
    let joss = s.person("joss", "Joss", s.at());
    if !s.hail(joss, &["Well, well. My rope-cutter!", "Come on over! I never got to say thank you!"], 6.0, 1_100).await {
        return false;
    }
    s.say(joss, "I've felt bad, you know. You looked me in the eye and I said I hadn't done it.").await;
    let n = s.ask(joss, "I did it. I did two more on the way home. And here you are, on your own, with all that.", &["I believed you.", "Try it.", "Here, take five emeralds and go."]).await;
    match n {
        None => return true,
        Some(2) if s.take("emerald", 5) => {
            s.say(joss, "You're PAYING me? You are the best thing that ever happened to me.").await;
            s.leave(joss, 1.2);
            s.wait(60).await;
            return true;
        }
        Some(0) => {
            s.say(joss, "I know. That's the bit that stings.").await;
            s.wait(16).await;
            s.say(joss, "Get that knife out before I change my mind. Again.").await;
        }
        Some(_) => s.say(joss, "That's better. I don't like it when they're nice.").await,
    }
    let l = s.place(joss);
    s.remove(joss);
    let foe = s.foe("byways:robber", "Joss", l);
    let won = s.beaten(&[foe], 2_400).await;
    if !won || flat(&s.p().location, &l) > 60.0 {
        return true;
    }
    let bag = server::get_entity(foe.0).map_or(l, |e| e.location);
    s.sound("item.armor.equip_chain", &bag, 1.0, 0.8);
    s.hint("§7He is gone over the hill, without his sack. There are three purses in it.");
    s.gift("emerald", 12);
    s.gift("gold_ingot", 4);
    s.learn(30);
    s.forget("freed_guilty");
    s.wait(60).await;
    true
}
