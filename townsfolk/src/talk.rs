//! What people say when somebody walks by. Everybody has their own worries, and most of them are
//! small. Nobody explains the world to a stranger, and nobody makes speeches: short sentences,
//! about the roof, the neighbour, the soup.

use crate::names;
use crate::rng::Rng;

/// What there is to know about the one who speaks and the moment.
pub struct Moment<'a> {
    pub style: &'a str,
    /// As the game calls it; `none` for somebody without a trade.
    pub job: &'a str,
    /// Ticks of the day, 0 at sunrise.
    pub time: u32,
    pub rain: bool,
    /// A player has been here before.
    pub known: bool,
}

pub fn line(m: &Moment, rng: &mut Rng) -> &'static str {
    let mut from: Vec<&[&'static str]> = vec![style(m.style), style(m.style), EVERYBODY];
    from.extend([job(m.job), job(m.job)]);
    if m.time < 2_000 {
        from.push(MORNING);
    }
    if (11_000..13_500).contains(&m.time) {
        from.extend([EVENING, EVENING]);
    }
    if m.time >= 13_500 {
        from = vec![NIGHT];
    }
    if m.rain && m.style != "deepdelve" {
        from.extend([RAIN, RAIN]);
    }
    if m.known {
        from.push(KNOWN);
    } else {
        from.push(STRANGER);
    }
    from.retain(|l| !l.is_empty());
    let lines = from[rng.below(from.len())];
    lines[rng.below(lines.len())]
}

/// What somebody without a trade says when they are asked for one.
pub fn no_trade(rng: &mut Rng) -> &'static str {
    NO_TRADE[rng.below(NO_TRADE.len())]
}

pub fn guard(night: bool, rng: &mut Rng) -> &'static str {
    let lines = if night { GUARD_NIGHT } else { GUARD_DAY };
    lines[rng.below(lines.len())]
}

const EVERYBODY: &[&str] = &[
    "Morning. Or is it past noon already?",
    "Mind the step there. Everybody trips on it.",
    "Have you seen a grey cat? Answers to nothing.",
    "My back's killing me.",
    "Don't buy the fish today. You didn't hear that from me.",
    "I only came out for a minute. That was an hour ago.",
    "If my sister asks, you haven't seen me.",
    "Somebody left their gate open again.",
    "Hm? Oh. Hello.",
    "I had something in my hand just now. Where did I put it?",
    "That's a lot of stuff you're carrying.",
    "Nice boots. Where'd you get them?",
    "We're having soup again. Third day.",
    "They say it'll be a good year. They say that every year.",
];
const MORNING: &[&str] = &["Too early. Ask me later.", "Did you sleep? I didn't. The dog barked all night.", "Bread's still warm, if you hurry.", "I'm not awake yet, sorry."];
const EVENING: &[&str] = &["That's me done for today.", "Getting dark. You've got somewhere to stay?", "I'd get inside soon if I were you.", "Is there anything left at the inn, do you know?", "One more hour, then I'm putting my feet up."];
const NIGHT: &[&str] = &["What are you doing out at this hour?", "Shh. People are asleep.", "I thought I heard something. Was that you?", "Go to bed. That's what I'm doing."];
const RAIN: &[&str] = &["And I've just hung up the washing.", "My roof's dripping on the bed again.", "Good for the garden, at least.", "Come stand under here, you're soaked.", "It was sunny when I left the house!"];
const STRANGER: &[&str] = &["You're not from around here, are you?", "New face. Staying long?", "If you're looking for the square, it's just down there.", "You came all this way on foot?", "Careful with that sword, there are children here."];
const KNOWN: &[&str] = &["Oh, you again! Good.", "Back already? How was the road?", "I told my husband you'd be back. He owes me an egg.", "There you are. Somebody was asking about you.", "You look thinner. Are you eating?"];
const NO_TRADE: &[&str] = &["Me? I've got nothing to sell. Ask at the market.", "I'm between jobs. Have been for a while.", "Sorry, you want one of the ones with a workbench.", "I'd sell you something if I had something.", "Try the shops. I just live here.", "Haven't found my trade yet. My mother brings it up a lot."];
const GUARD_DAY: &[&str] = &["Move along. Or don't, it's a public road.", "Quiet so far.", "No trouble, please. I'm off in an hour.", "I've been on my feet since sunrise.", "The spear's heavier than it looks.", "Somebody stole a pie yesterday. That's the whole report.", "Hit a villager and we'll have a problem, you and me."];
const GUARD_NIGHT: &[&str] = &["Stay where it's lit.", "Something's out past the last house. Do you hear it?", "Two skeletons already tonight.", "Get indoors. I mean it.", "Oh, it's you. Say something next time!"];

#[rustfmt::skip]
fn style(id: &str) -> &'static [&'static str] {
    match id {
        "oakstead" => &["The wheat's nearly ready. If the crows leave any.", "We painted the inn last spring. Looks no different.", "The bell's a bit flat. We got it cheap.", "Whose cow is that?", "The miller says the wind's wrong. The miller always says that.", "Third house on the left has the best jam. Don't tell the second house."],
        "timberfall" => &["Watch out for the trees. I mean it, they're cutting today.", "You stop hearing the saw after a week or so.", "There's sawdust in my bread.", "We put up a new house and then somebody wants a bigger one.", "My brother counts rings. Says that oak was older than the king.", "I've got splinters in places you wouldn't believe."],
        "amberfield" => &["Take a pumpkin. Please. We've got too many.", "The leaves come down faster than I can sweep.", "Cider's ready. It's strong this year.", "The barn's full and there's still half a field out there.", "I like it here best when it smells of smoke and apples.", "My daughter named every single pumpkin. Now we can't cook them."],
        "petalbrook" => &["I swept this path an hour ago. Look at it.", "Shoes off if you come in, please.", "The petals get into everything. I found one in the rice.", "Sit by the water a while. That's what the bench is for.", "My grandmother planted that tree. She complained about it, too.", "Tea? It's no trouble."],
        "longhall" => &["There's mead. There's always mead.", "He says he fought a bear. It was a goat.", "Shut the door behind you, the heat's getting out!", "They'll be singing again tonight. Bring something for your ears.", "My uncle sailed off in that boat's sister. We never got a letter.", "You can sleep in the hall. Just not next to Orm, he kicks."],
        "frosthold" => &["Don't lick the lamp post. Just trust me.", "This isn't cold. You should see it in winter. Well. More winter.", "I haven't felt my toes since breakfast.", "Come in by the fire, you're blue.", "We cut the ice, we sell the ice, it snows. That's the business.", "Lost a glove. If you see one with a red thumb, that's mine."],
        "sunmarket" => &["For you, my friend, a special price. Higher, but special.", "Walk on the shady side. Everybody does.", "That carpet? My cousin made it. All right, I bought it.", "There's sand in the tea. There's sand in everything.", "Drink something before you fall over.", "He asked nine, I said four, we both went home happy."],
        "redgrass" => &["The straw needs changing before the rains.", "Did the lions keep you up as well?", "Sit under the big tree. That's where everything gets decided.", "The children painted that wall. We're leaving it.", "It's too hot to argue, so whatever you said, yes.", "My roof blew off once. We found it two days later, in good shape."],
        "claimstake" => &["Found a nugget this big. Well. This big.", "Don't lean on that. It's holding up the porch.", "Everybody here's leaving next month. I've been leaving for eleven years.", "There's gold in that hill. I've got the hole to prove I looked.", "The piano's missing two keys. Nobody's noticed.", "You wouldn't want to buy a mine? Barely used."],
        "canopy" => &["Hold on to the rope. No, the other one.", "The birds learned my name. Now I get no peace at all.", "It'll rain at four. It always rains at four.", "I dropped my hat off the bridge. It's a frog's hat now.", "My neighbour keeps a parrot that swears.", "You get used to the height. Or you move to the ground floor."],
        "mirefoot" => &["Stay on the boards. Really.", "One of my boots is still down there somewhere.", "The big frog's not dangerous. He's just rude.", "Everything I own is slightly damp.", "You sleep well here, once you like the croaking.", "Eel pie. Don't make that face, try it first."],
        "duskmere" => &["We don't mind the dark. You save on curtains.", "I've been burning the same candle since Tuesday.", "The house on the corner isn't haunted. It's just old Quentin.", "If something taps on your window tonight, that's a branch. Usually.", "Nobody's seen the sun here in years. Good for the skin.", "I knitted this in the dark. You can tell."],
        "palewatch" => &["Don't go out there after dark. The trees aren't all trees.", "We count heads every evening. So don't leave without saying.", "Those flowers were shut a minute ago.", "If the lamp goes out, you light it. That's the only rule we have.", "It only creaks when you're not looking. So keep looking.", "Eleven years and nobody's lost. Well. One. He came back."],
        "capholm" => &["The ceiling's growing again.", "You can eat the wall in that house. Please don't, though.", "I had red spots for a week. The doctor said it was the hat.", "Yes, it's soup. It's always soup.", "Nothing bad ever comes out at night here. We don't ask why.", "The cows have mushrooms on them. You stop noticing."],
        "saltquay" => &["The gulls got my lunch. Again.", "Tide's going out. So's my husband.", "That net's older than I am and has fewer holes.", "You can smell the weather here. That's rain. Or fish.", "They paint the houses white so you find them again in the fog.", "I don't swim. Nobody here does. Why would we?"],
        "driftmoor" => &["It's not you, it's the floor.", "We were a bit further east last week.", "If you drop something, wave it goodbye.", "I went ashore once. It didn't move at all. Horrible.", "Somebody untied my kitchen. I got it back.", "Knock before you come aboard. That's my front door."],
        "highcairn" => &["Hold your hat. No, too late.", "The goats got onto the roof again.", "Up here you shout everything twice.", "On a clear day you see the sea. We had one in spring.", "Breathe slowly. It passes after a day or two.", "I carried every one of those stones up. Well, the goat did."],
        "deepdelve" => &["Is it still there? The sky?", "Day shift, night shift, it's all the same down here.", "Don't whistle in the tunnels. I don't know why. Just don't.", "I went up once. Too bright, too wide, and something bit me.", "Hear that? That's just the rock settling. I think.", "My boy asked me what rain is. I said it's like a leak."],
        _ => &[],
    }
}

#[rustfmt::skip]
fn job(id: &str) -> &'static [&'static str] {
    match names::trade(id) {
        Some("armorer") => &["If it pinches, it fits.", "Bring that back to me before the hole gets bigger.", "I made a helmet for a donkey once. Paid on time, too.", "Don't touch that, it's hot. Everything here is hot."],
        Some("butcher") => &["Fresh today. Mostly.", "The dog gets the bones. That's the deal we have.", "How thick do you want it?", "I haven't eaten meat in years, to be honest with you."],
        Some("mapmaker") => &["That hill isn't on any map. I checked. Now it is.", "People ask for the shortest way and then complain about the swamp.", "I've never been further than the bridge, actually.", "Which way is up on this one?"],
        Some("healer") => &["Show me your tongue. Hm. Put it away.", "Drink this. Don't ask what it is.", "It'll either fall off or get better.", "Two people came in today and both of them just wanted to chat."],
        Some("farmer") => &["You're standing on my carrots.", "Rain, sun, rain, and then hail. That's farming.", "Get up at five, talk to the beets, go to bed.", "My beetroot's bigger than his. Go and look."],
        Some("fisher") => &["Nothing's biting. Been here since dawn.", "I had one this long. Ask anybody. Well, don't.", "I caught a boot. The other one last week, so now I've got a pair.", "Shh. You'll scare them."],
        Some("fletcher") => &["The chickens don't like me much.", "Straight sticks. You'd think that's easy to find.", "Shot my own hat off testing this one.", "Bring me flint, I'm all out."],
        Some("tanner") => &["Yes, it's me that smells. It's the job.", "Good leather. It'll be around when we're not.", "Softens up after a week. Your feet, I mean.", "I'll do you a saddle, but not before Thursday."],
        Some("librarian") => &["You bring it back, yes? With all the pages?", "Somebody's been drawing in the margins again.", "I've read all of them. The one about turnips twice.", "Quiet, please. No, you're fine. I meant the cat."],
        Some("mason") => &["That wall's straight. It's the street that's crooked.", "You build it once properly or three times badly.", "I've got dust in my ears.", "Whoever laid those bricks should be ashamed. It was me. I was young."],
        Some("weaver") => &["The sheep's in a mood today.", "You want blue? Everybody wants blue.", "I've been spinning since breakfast and I've got one sock.", "Hold this end for a moment, would you?"],
        Some("toolsmith") => &["What did you do to that pickaxe?", "It's not blunt, you're holding it wrong.", "New handle, new head. Same old axe.", "If you want it today, you should have come yesterday."],
        Some("weaponsmith") => &["Pointy end away from you. That's the whole lesson.", "I make them. I don't ask.", "I sell more kitchen knives, if I'm honest.", "Careful, I only just sharpened that."],
        _ => &["I should probably learn a trade.", "Nothing to do, and I'm still late.", "I'm just watching the others work. Somebody has to."],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::STYLES;

    #[test]
    fn everybody_has_something_to_say() {
        for s in STYLES {
            assert!(style(s.id).len() >= 6, "{}", s.id);
        }
        let jobs = ["armorer", "butcher", "cartographer", "cleric", "farmer", "fisherman", "fletcher", "leatherworker", "librarian", "mason", "shepherd", "toolsmith", "weaponsmith", "none"];
        let every = STYLES.iter().map(|s| style(s.id)).chain(jobs.iter().map(|j| job(j))).chain([EVERYBODY, MORNING, EVENING, NIGHT, RAIN, STRANGER, KNOWN, NO_TRADE, GUARD_DAY, GUARD_NIGHT]);
        for l in every.flatten() {
            // It must fit over a head, and a dash is nothing people say.
            assert!(l.len() <= 90 && !l.contains('—') && !l.contains(" - "), "{l}");
        }
    }

    #[test]
    fn at_night_nobody_talks_shop() {
        let mut rng = Rng::new(1);
        for _ in 0..200 {
            let l = line(&Moment { style: "oakstead", job: "farmer", time: 18_000, rain: false, known: true }, &mut rng);
            assert!(NIGHT.contains(&l) || KNOWN.contains(&l));
        }
    }
}
