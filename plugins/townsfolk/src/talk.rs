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

/// On the way home, from a storm or a red moon.
pub fn shelter(fear: crate::shelter::Fear, rng: &mut Rng) -> &'static str {
    let lines = match fear {
        crate::shelter::Fear::Storm => STORM,
        crate::shelter::Fear::Night => RED_MOON,
    };
    lines[rng.below(lines.len())]
}

const STORM: &[&str] = &[
    "Inside, quick! This one's going to be rough.",
    "I'm not standing around in that. Get under a roof.",
    "Leave the washing, just come in!",
    "Shutters closed, door shut. Same as last time.",
    "You should find some cover too, you know.",
];
const RED_MOON: &[&str] = &[
    "The moon's coming up red tonight. I'm going home.",
    "Bolt your door tonight. I mean it.",
    "Nobody stays out under a moon like that.",
    "Everybody in before dark, that's what my mother always said.",
];

const EVERYBODY: &[&str] = &[
    "Good day to you.",
    "Watch your step on the cobbles, a few of them came loose.",
    "Have you seen a grey stray cat around the square?",
    "My back's been aching since this morning.",
    "I wouldn't bother with the fish stall today. Came in late.",
    "Busy week. Feels like there's always another chore waiting.",
    "Heading out on the road, or staying in town?",
    "Somebody left the pasture gate unlatched again.",
    "Oh, hello there.",
    "Now where did I set my basket down...",
    "Looks like you've been on the road a while.",
    "Good pair of boots you've got there.",
    "Pot of stew's been on the fire since noon.",
    "Folks say the harvest will be decent this year. Hope they're right.",
];
const MORNING: &[&str] = &[
    "Morning. Still waking up myself.",
    "Barely slept a wink. The hounds were barking past midnight.",
    "Fresh loaves are coming out of the oven if you're hungry.",
    "Crisp morning out here.",
];
const EVENING: &[&str] = &[
    "Almost time to pack it in for the day.",
    "Getting late. Do you have a bed for the night?",
    "Best head indoors before the sun drops completely.",
    "Wonder if the inn still has hot soup left.",
    "One more errand, then I'm calling it a night.",
];
const NIGHT: &[&str] = &[
    "Late hour to be wandering the streets.",
    "Keep it down, half the town's asleep.",
    "Thought I heard footsteps by the fence. Glad it's just you.",
    "Should get some rest. Nothing good stays out past midnight.",
];
const RAIN: &[&str] = &[
    "Figures it would rain right after I hung the laundry.",
    "Roof's leaking over the corner bunk again.",
    "At least the gardens needed a good soaking.",
    "Step under the awning if you want to dry off.",
    "Clear skies an hour ago, and now look at it.",
];
const STRANGER: &[&str] = &[
    "Don't recognize you. Passing through?",
    "New face in town. Staying long?",
    "The market square's just down the lane if you need supplies.",
    "Long road getting out here, isn't it?",
    "Keep that blade sheathed around town, alright?",
];
const KNOWN: &[&str] = &[
    "Good to see you back in town.",
    "Back again? How's the road been treating you?",
    "Thought I saw you coming up the path earlier.",
    "Welcome back. Things have been quiet since you left.",
    "You look worn out. Make sure you get a proper meal.",
];
const NO_TRADE: &[&str] = &[
    "Nothing for sale here. Try the stalls over by the square.",
    "I don't keep a shop. Still looking for steady work.",
    "You'll want somebody with a workbench if you're trading.",
    "Wish I had something to sell you, traveler.",
    "Just a resident here. Check in with the merchants.",
    "Haven't settled on a trade yet.",
];
const GUARD_DAY: &[&str] = &[
    "Keep moving, citizen.",
    "Quiet watch so far.",
    "No trouble today, alright? Shift ends in an hour.",
    "Been on patrol since sunrise.",
    "Keep your weapons stowed while you're inside town.",
    "A couple of wagons came through this morning. Nothing out of order.",
    "Lay a hand on the townsfolk and you'll answer to me.",
];
const GUARD_NIGHT: &[&str] = &[
    "Stick to the lanterns after dark.",
    "Heard something moving past the outer fence. Stay sharp.",
    "Already drove off two skeletons near the south edge.",
    "Get inside if you don't have business out here.",
    "State yourself! Oh, it's you. Don't sneak up like that.",
];

#[rustfmt::skip]
fn style(id: &str) -> &'static [&'static str] {
    match id {
        "oakstead" => &[
            "The wheat's nearly ready to cut if the crows stay off it.",
            "Fresh limewash on the inn walls already looks weathered.",
            "The town bell's cracked, you can hear it when it rings noon.",
            "Whose cow wandered into the lane again?",
            "The miller says the wind's shifted north. Bad for grinding.",
            "Try the third cottage on the left if you want good berry jam.",
        ],
        "timberfall" => &[
            "Watch your footing near the clearing, they're felling pines today.",
            "After a month here you barely notice the sound of the saws.",
            "Timber carts churned the road into mud after last night's rain.",
            "Half the village is busy framing a new barn before frost hits.",
            "My brother counted the rings on that felled oak. Over two centuries.",
            "Hands are raw from hauling split logs all morning.",
        ],
        "amberfield" => &[
            "Take a pumpkin if you want one. We've got piles left over.",
            "Swept the porch twice today and it's already buried in leaves.",
            "First press of autumn cider came out strong this season.",
            "The main barn's packed full and we still have half a field left.",
            "Nothing beats the smell of woodsmoke and apples in October.",
            "Chilly nights like this mean the first frost isn't far off.",
        ],
        "petalbrook" => &[
            "Just swept the stone path and the wind covered it in blossoms again.",
            "Please leave muddy boots outside if you step indoors.",
            "Blossoms drift into everything this time of year, even the well.",
            "The bench by the stream is quiet if you want to rest your feet.",
            "My grandmother planted the big cherry tree by the bridge.",
            "Kettle's on if you'd like a cup of tea before heading out.",
        ],
        "longhall" => &[
            "There's warm mead by the hearth if the wind got to you.",
            "Old Halvard's bragging about hunting bears in the north pass again.",
            "Shut the heavy door behind you, you're letting the cold in.",
            "There'll be singing in the hall tonight once the work's done.",
            "My uncle sailed north in a longboat like that years ago.",
            "Plenty of room by the fire if you need a place to sleep.",
        ],
        "frosthold" => &[
            "Keep your gloves on out here. Metal's cold enough to bite skin.",
            "Wind's picking up off the ridge. Gonna be a hard night.",
            "Haven't felt my toes since I shoveled the steps at dawn.",
            "Step inside by the stove before you catch a chill.",
            "Cut ice, haul firewood, clear the roof. That's winter out here.",
            "Dropped a wool mitten near the square. Red stitching on the cuff.",
        ],
        "sunmarket" => &[
            "Good wares today, traveler. Come take a look under the awning.",
            "Stick to the shaded side of the street till the sun drops.",
            "Spices came in from the coast yesterday. Whole alley smells of clove.",
            "Fine dust gets into the tea no matter how tight you lid the pot.",
            "Drink plenty of water before you head back into the dunes.",
            "Haggled him down from nine emeralds to five. Fair deal for both of us.",
        ],
        "redgrass" => &[
            "Need to re-thatch the roof before the wet season rolls in.",
            "Heard lions calling out in the tall grass half the night.",
            "Folks gather under the old acacia tree whenever there's news to share.",
            "The kids painted red ochre patterns along the courtyard wall.",
            "Too hot at midday to do anything but sit in the shade.",
            "A dry squall tore half the thatch off my shed last week.",
        ],
        "claimstake" => &[
            "Pulled a decent bit of gold dust out of the creek bed this morning.",
            "Don't lean against that post, the porch rail's half rotted through.",
            "Half the prospectors say they're moving on next month. Few ever do.",
            "Folks swear there's still a rich vein deeper in the red canyon.",
            "Supply wagon's overdue by three days. Prices are already climbing.",
            "Watch for old mine shafts if you ride off the main trail.",
        ],
        "canopy" => &[
            "Keep a hand on the guide rope when the planks are slick.",
            "Parrots up in the branches have been mimicking the market bell.",
            "Cloudbank's building already. Downpour will hit right around four.",
            "Lost my sunhat over the walkway railing during yesterday's gust.",
            "The rope bridges need re-lashing after every big storm.",
            "Takes a few days to get used to living thirty feet off the ground.",
        ],
        "mirefoot" => &[
            "Stay on the boardwalks. The mud looks solid till it takes your boot.",
            "Lost a good leather boot in the reeds last week.",
            "Frogs around the south dock get loud once the mist settles.",
            "Nothing ever dries all the way out here in the marsh.",
            "Quiet life once you get used to the frogs and the damp.",
            "Eel stew's on at the tavern. Better than it sounds, trust me.",
        ],
        "duskmere" => &[
            "Shade stays thick all day under these dark oaks.",
            "Tallows burn fast when you keep a lantern lit from noon to dusk.",
            "Old Quentin lives in the corner house. Keeps to himself mostly.",
            "Branches scrape the shutters whenever the wind moves through the woods.",
            "Hardly ever see direct sunlight down in the hollow.",
            "Keep a torch handy if you're walking out past the hedgerows.",
        ],
        "palewatch" => &[
            "Don't wander into the pale woods after sundown.",
            "The watch takes a headcount every evening. Let someone know if you leave.",
            "Those pale blossoms only open once the light starts fading.",
            "If a street lantern goes out, relight it right away. That's the rule.",
            "Wood in that forest creaks even when there isn't any wind.",
            "Stay on the lit road and you'll make it through without trouble.",
        ],
        "capholm" => &[
            "Had to scrape fresh moss off the ceiling beams again this morning.",
            "Carving rooms out of giant caps beats hauling timber across the sea.",
            "Spore season's starting. Everybody's sneezing up and down the lane.",
            "Mushroom stew again tonight. At least we never go hungry here.",
            "Funny how monsters never seem to bother this island after dark.",
            "Mooshrooms wander right through the gardens if you leave the fence low.",
        ],
        "saltquay" => &[
            "Gulls stole half my lunch right off the dock crate.",
            "Boats went out with the morning tide. Should be back before dusk.",
            "Spent three hours mending tear after tear in the herring net.",
            "Air smells heavy with salt. Storm's brewing offshore.",
            "We whitewash the walls so the fishing crews can spot home in the fog.",
            "Water's freezing out past the breakwater, even in summer.",
        ],
        "driftmoor" => &[
            "Takes an hour or two to find your sea legs on these walkways.",
            "Currents pushed the whole settlement a bit further east this week.",
            "Keep a tight grip on your tools. Drop anything here and it's gone.",
            "Visited a mainland town once. Ground felt strangely still.",
            "Had to re-tie the moorings on the storehouse after last night's swell.",
            "Mind the gap between the barges when the waves pick up.",
        ],
        "highcairn" => &[
            "Hold onto your hat once you cross the ridge.",
            "Mountain goats climbed onto the storehouse roof again.",
            "Have to raise your voice up here just to be heard over the wind.",
            "On a clear morning you can see all the way to the coast from the pass.",
            "Air's thin up here. Take it slow on the stairs till you adjust.",
            "Every stone in these walls had to be hauled up the switchbacks.",
        ],
        "deepdelve" => &[
            "How's the weather up on the surface? Clear skies?",
            "Hard to tell morning from midnight down here without the shift bell.",
            "Old miners say never to whistle in a deep tunnel. Bad luck.",
            "Went up to the surface once. Sky felt way too wide open.",
            "Just the stone settling overhead. You get used to the creaks.",
            "Lamps need fresh coal oil before the next shift starts.",
        ],
        _ => &[],
    }
}

#[rustfmt::skip]
fn job(id: &str) -> &'static [&'static str] {
    match names::trade(id) {
        Some("armorer") => &[
            "Check your straps now and then. Loose mail won't stop a blade.",
            "Bring that breastplate in before that dent splits the iron.",
            "Good steel takes patience. Rush the quench and it'll crack.",
            "Careful by the hearth, those tongs just came out of the coals.",
        ],
        Some("butcher") => &[
            "Fresh cuts on the block if you're stocking up for the road.",
            "Salted pork keeps best if you're heading into the wilds.",
            "How thick do you want it sliced?",
            "Smokehouse has been running since dawn.",
        ],
        Some("mapmaker") => &[
            "Still charting the ridge to the east. Half the old maps are wrong.",
            "Travelers always want the shortest route until they hit the marsh.",
            "Good ink's getting harder to find lately.",
            "Let me know if you spot any ruins out past the border.",
        ],
        Some("healer") => &[
            "Any scrapes or fever? Better to treat it before it worsens.",
            "Brewed a fresh batch of willow tonic this morning.",
            "Keep your wounds clean out on the road.",
            "Quiet day in the infirmary, thankfully.",
        ],
        Some("farmer") => &[
            "Watch your boots, I just seeded that row of carrots.",
            "Too much rain rots the roots, too little dries out the stalks.",
            "Up before sunrise, back in after dusk. Same every season.",
            "Soil's rich this year. Should be a solid beetroot crop.",
        ],
        Some("fisher") => &[
            "Nothing biting since sunrise. Might try the deeper bend.",
            "Saw a big salmon break the surface down by the reeds earlier.",
            "Line snagged on sunken driftwood twice already.",
            "Keep your voice down by the water or you'll spook the shoal.",
        ],
        Some("fletcher") => &[
            "Always short on clean goose feathers this time of year.",
            "Finding straight ash shafts takes longer than carving the heads.",
            "Check your bowstring for frays before you draw it full.",
            "Bring me flint if you've got spare. Running low.",
        ],
        Some("tanner") => &[
            "Sorry about the smell of the curing vats. Comes with the trade.",
            "Well-oiled leather will outlast half the gear in your pack.",
            "New boots always feel stiff the first few miles.",
            "I can stitch a fresh saddle, though it won't be ready till Thursday.",
        ],
        Some("librarian") => &[
            "Make sure any borrowed books come back dry and intact.",
            "Somebody left charcoal smudges across the ledger margins again.",
            "Just finished cataloging the old parish records.",
            "Keep your voice low near the shelves, please.",
        ],
        Some("mason") => &[
            "Mortar takes a full day to set properly in damp weather.",
            "Build a wall right the first time and it'll stand a hundred years.",
            "Stone dust gets into your collar no matter how you tie it.",
            "Had to patch the corner of the well after the frost cracked it.",
        ],
        Some("weaver") => &[
            "Sheep were stubborn getting into the shearing pen today.",
            "Blue dye's been in high demand all week.",
            "Spun three skeins of wool since breakfast.",
            "Good heavy cloth makes all the difference once autumn hits.",
        ],
        Some("toolsmith") => &[
            "Rough rock chewed up that pickaxe edge, didn't it?",
            "Keep an edge dressed and the blade does half the work for you.",
            "Fitted a fresh oak haft on this axe. Should hold steady.",
            "Got a backlog of repairs, so leave your tools early if you need them.",
        ],
        Some("weaponsmith") => &[
            "Balance matters more than weight when you're swinging all day.",
            "I forge them and hone them. What you fight is your business.",
            "Honestly, I sharpen more belt knives than longswords around here.",
            "Careful with the rack, I just put a fresh edge on those blades.",
        ],
        _ => &[
            "Still deciding what trade to take up.",
            "Quiet afternoon. Just taking a walk around town.",
            "Thinking of apprenticing at the market if a spot opens up.",
        ],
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
