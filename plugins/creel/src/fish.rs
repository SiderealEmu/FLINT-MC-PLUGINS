//! Every kind of fish, and which one bites.

use crate::gear::Bait;
use crate::rng::Rng;
use crate::water::*;

/// How one fights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Long runs to the side.
    Runner,
    /// Straight away and down.
    Diver,
    /// Throws itself out of the water.
    Leaper,
    /// Slow and heavy, hardly ever rests.
    Sulker,
    /// Short runs that turn all the time.
    Dasher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Any,
    Day,
    Night,
    /// Around sunrise and sunset.
    Twilight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Any,
    /// Rain or snow falls.
    Rain,
    Thunder,
    Clear,
    FullMoon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    pub fn name(self) -> &'static str {
        ["Common", "Uncommon", "Rare", "Epic", "Legendary"][self as usize]
    }
    /// The colour code of its name.
    pub fn color(self) -> &'static str {
        ["§f", "§a", "§b", "§d", "§6"][self as usize]
    }
    fn weight(self) -> f64 {
        [100.0, 40.0, 14.0, 4.0, 1.2][self as usize]
    }
}

/// A page of the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chapter {
    Rivers,
    Lakes,
    Coasts,
    DeepSea,
    Hidden,
}

pub const CHAPTERS: [Chapter; 5] = [Chapter::Rivers, Chapter::Lakes, Chapter::Coasts, Chapter::DeepSea, Chapter::Hidden];

impl Chapter {
    pub fn name(self) -> &'static str {
        ["Rivers", "Lakes and Swamps", "Coasts", "Deep Sea", "Hidden Waters"][self as usize]
    }
}

/// The game's own fish that swims on the hook for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    Cod,
    Salmon,
    Puffer,
    /// A tropical fish: its shape and pattern, and the two colours, as the game counts them.
    Tropical(u8, u8, u8, u8),
}

pub struct Fish {
    pub id: &'static str,
    pub name: &'static str,
    /// Where: [`RIVER`] to [`END`], any of them.
    pub waters: u8,
    pub climates: u8,
    /// The biome's name has to have one of these words in it, parted by `|`; empty: any.
    pub land: &'static str,
    pub when: When,
    pub sky: Sky,
    pub seasons: u8,
    pub rarity: Rarity,
    /// How long they are, in centimetres.
    pub size: (u16, u16),
    /// How strong, 1 to 10. One of 1 is lifted out without a fight.
    pub power: u8,
    pub style: Style,
    pub bait: Bait,
    pub body: Body,
    pub chapter: Chapter,
    pub about: &'static str,
}

/// From this share of its kind's range on, one is a trophy.
pub const TROPHY: f64 = 0.85;

impl Fish {
    /// The item one gets.
    pub fn item(&self) -> String {
        if self.is_games() { format!("minecraft:{}", self.id) } else { format!("{}:{}", crate::ID, self.id) }
    }
    /// One of the game's own four.
    pub fn is_games(&self) -> bool {
        matches!(self.id, "cod" | "salmon" | "tropical_fish" | "pufferfish")
    }
    pub fn is_trophy(&self, cm: u16) -> bool {
        let (lo, hi) = (self.size.0 as f64, self.size.1 as f64);
        self.power > 1 && cm as f64 >= lo + (hi - lo) * TROPHY
    }
    /// About how heavy one of this length is, in kilograms.
    pub fn weight(&self, cm: u16) -> f64 {
        let slim = match self.id {
            "eel" | "conger" | "sculk_eel" | "oarfish" => 0.15,
            "pike" | "the_duke" | "barracuda" | "garfish" | "alligator_gar" | "swordfish" | "sailfish" | "blue_marlin" => 0.6,
            "flounder" | "halibut" | "opah" | "carp" | "bream" | "golden_carp" | "void_ray" | "pufferfish" => 1.6,
            _ => 1.05,
        };
        (cm as f64).powi(3) / 100_000.0 * slim
    }

    /// Whether it lives here and is out now.
    pub fn bites_at(&self, s: &Spot) -> bool {
        self.lives_at(s) && self.is_out(s)
    }
    pub fn lives_at(&self, s: &Spot) -> bool {
        self.waters & s.water != 0 && (self.climates & s.climate != 0 || s.water & (CAVE | END) != 0) && (self.land.is_empty() || self.land.split('|').any(|w| s.land.contains(w)))
    }
    fn is_out(&self, s: &Spot) -> bool {
        // Without a sky there are no hours.
        let hidden = s.water & (CAVE | END) != 0;
        let when = hidden
            || match self.when {
                When::Any => true,
                When::Day => !s.is_night(),
                When::Night => s.is_night(),
                When::Twilight => s.is_twilight(),
            };
        let sky = hidden
            || match self.sky {
                Sky::Any => true,
                Sky::Rain => s.rain || s.thunder,
                Sky::Thunder => s.thunder,
                Sky::Clear => !s.rain && !s.thunder,
                Sky::FullMoon => s.moon == 0 && s.is_night(),
            };
        when && sky && (self.seasons == 0 || s.season == 0 || self.seasons & s.season != 0)
    }

    /// Where to look for it, in a few lines.
    pub fn places(&self) -> Vec<String> {
        let mut out = vec![list(&[(RIVER, "Rivers"), (LAKE, "Lakes"), (SWAMP, "Swamps"), (COAST, "Coasts"), (DEEP, "Deep sea"), (CAVE, "Caves"), (END, "The End")], self.waters)];
        if self.climates != ANY && self.waters & (CAVE | END) != self.waters {
            out.push(format!("{} lands", list(&[(COLD, "Cold"), (MILD, "mild"), (HOT, "warm")], self.climates)));
        }
        let land = match self.id {
            "koi" => "Where cherries bloom",
            "lush_gourami" => "Among green caves",
            "sculk_eel" => "In the deep dark",
            "cinderfin" => "Near volcanoes",
            _ => "",
        };
        if !land.is_empty() {
            out.push(land.into());
        }
        out.iter().map(|l| large(l)).collect()
    }

    /// When it bites. Nothing: always.
    pub fn times(&self) -> Vec<String> {
        let when = match self.when {
            When::Any => "",
            When::Day => "By day",
            When::Night => "At night",
            When::Twilight => "At sunrise and sunset",
        };
        let sky = match self.sky {
            Sky::Any => "",
            Sky::Rain => "In rain or snow",
            Sky::Thunder => "In a thunderstorm",
            Sky::Clear => "Under a clear sky",
            Sky::FullMoon => "Under a full moon",
        };
        let mut out: Vec<String> = [when, sky].iter().filter(|w| !w.is_empty()).map(|w| w.to_string()).collect();
        if self.seasons != 0 {
            out.push(list(&[(SPRING, "Spring"), (SUMMER, "Summer"), (AUTUMN, "Autumn"), (WINTER, "Winter")], self.seasons));
        }
        out
    }
}

/// The names whose bits are set.
fn list(all: &[(u8, &str)], mask: u8) -> String {
    all.iter().filter(|a| mask & a.0 != 0).map(|a| a.1).collect::<Vec<_>>().join(", ")
}

/// The first letter large, whatever comes first.
fn large(line: &str) -> String {
    let mut c = line.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

use Body::{Cod, Puffer, Salmon, Tropical};
use Chapter::*;
use Rarity::*;
use Style::*;

macro_rules! fish {
    ($id:literal $name:literal in $waters:expr, $climates:expr, $land:literal; $when:ident $sky:ident $seasons:expr; $rarity:ident $lo:literal-$hi:literal; $power:literal $style:ident $bait:ident; $body:expr; $chapter:ident $about:literal) => {
        Fish { id: $id, name: $name, waters: $waters, climates: $climates, land: $land, when: When::$when, sky: Sky::$sky, seasons: $seasons, rarity: $rarity, size: ($lo, $hi), power: $power, style: $style, bait: Bait::$bait, body: $body, chapter: $chapter, about: $about }
    };
}

// Colours of the game's: 0 white, 1 orange, 2 magenta, 3 light blue, 4 yellow, 5 lime, 6 pink, 7 gray, 8 light gray, 9 cyan,
// 10 purple, 11 blue, 12 brown, 13 green, 14 red, 15 black.
pub const FISH: &[Fish] = &[
    // ---------- rivers ----------
    fish!("dace" "Dace" in RIVER, MILD | COLD, ""; Any Any 0; Common 10-30; 1 Dasher Worm; Cod; Rivers "Small, silver and never alone."),
    fish!("chub" "Chub" in RIVER, MILD, ""; Any Any 0; Common 20-60; 2 Diver Dough; Cod; Rivers "Eats anything that falls off a bridge."),
    fish!("brown_trout" "Brown Trout" in RIVER | LAKE, MILD | COLD, ""; Any Any SPRING | SUMMER | AUTUMN; Uncommon 25-70; 3 Leaper Worm; Salmon; Rivers "Sits behind the same stone for years."),
    fish!("rainbow_trout" "Rainbow Trout" in RIVER | LAKE, MILD | COLD, ""; Day Any SPRING | SUMMER; Uncommon 25-75; 4 Leaper Minnow; Salmon; Rivers "Spends half the fight in the air."),
    fish!("grayling" "Grayling" in RIVER, COLD, ""; Any Any AUTUMN | WINTER; Common 20-55; 2 Runner Worm; Cod; Rivers "Raises its fin like a sail in the current."),
    fish!("salmon" "Salmon" in RIVER | COAST, MILD | COLD, ""; Any Any 0; Uncommon 45-120; 5 Leaper CutBait; Salmon; Rivers "On its way home, and in no mood to stop."),
    fish!("barbel" "Barbel" in RIVER, MILD | HOT, ""; Night Any SPRING | SUMMER; Uncommon 30-90; 5 Sulker Dough; Cod; Rivers "Feels its way along the gravel with four whiskers."),
    fish!("arctic_char" "Arctic Char" in RIVER | LAKE, COLD, ""; Any Any 0; Uncommon 25-80; 4 Runner Minnow; Salmon; Rivers "The colder the water, the redder its belly."),
    fish!("burbot" "Burbot" in RIVER | LAKE, COLD, ""; Night Any AUTUMN | WINTER; Uncommon 30-100; 4 Sulker CutBait; Cod; Rivers "A cod that took a wrong turn long ago."),
    fish!("huchen" "Huchen" in RIVER, COLD, ""; Twilight Any AUTUMN | WINTER; Rare 70-150; 7 Runner Minnow; Salmon; Rivers "Hunts other trout, alone."),
    fish!("sturgeon" "Sturgeon" in RIVER, COLD | MILD, ""; Any Any 0; Rare 90-300; 8 Sulker CutBait; Cod; Rivers "Older than the river, by the look of it."),
    fish!("tilapia" "Tilapia" in RIVER | LAKE | SWAMP, HOT, ""; Any Any 0; Common 15-45; 2 Dasher Dough; Cod; Rivers "Carries its young in its mouth."),
    fish!("piranha" "Piranha" in RIVER | SWAMP | LAKE, HOT, ""; Any Any 0; Uncommon 12-35; 3 Dasher CutBait; Tropical(1, 0, 7, 14); Rivers "Count your fingers afterwards."),
    fish!("peacock_bass" "Peacock Bass" in RIVER | LAKE, HOT, ""; Day Any 0; Uncommon 30-75; 5 Dasher Minnow; Tropical(1, 1, 4, 13); Rivers "Wears an eye on its tail to confuse the others."),
    fish!("tigerfish" "Tigerfish" in RIVER, HOT, ""; Day Clear 0; Rare 40-120; 7 Leaper CutBait; Salmon; Rivers "All teeth and temper."),
    fish!("arapaima" "Arapaima" in RIVER | LAKE, HOT, ""; Any Rain 0; Epic 120-300; 9 Leaper Minnow; Salmon; Rivers "Comes up for air, and the whole bank hears it."),
    // ---------- lakes and swamps ----------
    fish!("roach" "Roach" in LAKE | RIVER | SWAMP, MILD, ""; Any Any 0; Common 12-40; 1 Dasher Dough; Cod; Lakes "Red eyes, red fins, no patience."),
    fish!("perch" "Perch" in LAKE | RIVER, MILD | COLD, ""; Day Any 0; Common 12-45; 2 Dasher Worm; Tropical(1, 1, 13, 15); Lakes "Mind the spines on its back."),
    fish!("bluegill" "Bluegill" in LAKE | SWAMP, MILD | HOT, ""; Day Any SPRING | SUMMER; Common 10-30; 1 Dasher Worm; Tropical(0, 0, 11, 1); Lakes "Everybody's first fish."),
    fish!("bream" "Bream" in LAKE, MILD, ""; Any Any 0; Common 25-75; 3 Sulker Dough; Cod; Lakes "As flat as a plate and about as quick."),
    fish!("whitefish" "Whitefish" in LAKE | RIVER | SWAMP, COLD, ""; Any Any 0; Common 20-60; 2 Runner Worm; Cod; Lakes "Keeps to the deep end, in large and quiet company."),
    fish!("tench" "Tench" in LAKE | SWAMP, MILD, ""; Twilight Any SPRING | SUMMER; Uncommon 25-65; 3 Sulker Worm; Cod; Lakes "Other fish rub against it to get well, people say."),
    fish!("carp" "Carp" in LAKE | SWAMP, MILD | HOT, ""; Any Any SPRING | SUMMER | AUTUMN; Uncommon 35-110; 6 Sulker Dough; Cod; Lakes "Knows every hook in the lake by name."),
    fish!("largemouth_bass" "Largemouth Bass" in LAKE | SWAMP, MILD | HOT, ""; Any Any SPRING | SUMMER | AUTUMN; Uncommon 25-70; 4 Leaper Minnow; Cod; Lakes "If it fits in the mouth, it goes in the mouth."),
    fish!("pike" "Pike" in LAKE | RIVER, MILD | COLD, ""; Any Any AUTUMN | WINTER | SPRING; Uncommon 45-130; 6 Dasher Minnow; Cod; Lakes "Hangs in the reeds like a log that is watching you."),
    fish!("zander" "Zander" in LAKE | RIVER, MILD, ""; Night Any 0; Uncommon 40-100; 5 Diver CutBait; Cod; Lakes "Its eyes shine when the lantern finds it."),
    fish!("lake_trout" "Lake Trout" in LAKE, COLD, ""; Any Any 0; Rare 45-120; 6 Diver Minnow; Salmon; Lakes "Takes the bait straight back to the bottom."),
    fish!("koi" "Koi" in LAKE | RIVER | SWAMP, ANY, "cherry|blossom|orchard"; Day Any 0; Rare 30-90; 4 Runner Dough; Tropical(1, 4, 0, 1); Lakes "Somebody's great-grandfather let it go here."),
    fish!("mudskipper" "Mudskipper" in SWAMP, HOT | MILD, ""; Day Any 0; Common 8-25; 1 Dasher Worm; Cod; Lakes "Would rather walk."),
    fish!("catfish" "Catfish" in SWAMP | LAKE | RIVER, MILD | HOT, ""; Night Any 0; Uncommon 40-150; 6 Sulker CutBait; Cod; Lakes "Tastes the water with its whole skin."),
    fish!("eel" "Eel" in SWAMP | RIVER | LAKE, MILD | COLD, ""; Night Rain 0; Uncommon 40-120; 4 Diver Worm; Cod; Lakes "On wet nights it takes the way across the meadow."),
    fish!("bowfin" "Bowfin" in SWAMP, ANY, ""; Any Any 0; Uncommon 35-85; 5 Dasher CutBait; Cod; Lakes "Has not changed since the first swamp, and sees no reason to."),
    fish!("snakehead" "Snakehead" in SWAMP | LAKE, HOT, ""; Any Any 0; Rare 40-110; 6 Dasher Minnow; Cod; Lakes "Guards its young against anything, boats too."),
    fish!("alligator_gar" "Alligator Gar" in SWAMP, MILD | HOT, ""; Any Clear 0; Epic 120-280; 9 Leaper CutBait; Cod; Lakes "From the front you would swear it is the other animal."),
    // ---------- coasts ----------
    fish!("cod" "Cod" in COAST | DEEP, ANY, ""; Any Any 0; Common 35-110; 3 Diver CutBait; Cod; Coasts "Half the world's ports were built on it."),
    fish!("herring" "Herring" in COAST, COLD | MILD, ""; Any Any 0; Common 15-40; 1 Dasher Minnow; Cod; Coasts "Where there is one there are ten thousand."),
    fish!("sardine" "Sardine" in COAST, MILD | HOT, ""; Any Any 0; Common 10-25; 1 Dasher Worm; Cod; Coasts "Used to small spaces."),
    fish!("mackerel" "Mackerel" in COAST | DEEP, ANY, ""; Any Any SPRING | SUMMER | AUTUMN; Common 25-60; 3 Runner Minnow; Salmon; Coasts "Has to swim all its life, or it sinks."),
    fish!("flounder" "Flounder" in COAST, ANY, ""; Any Any 0; Common 20-60; 2 Diver Worm; Cod; Coasts "Both eyes on you."),
    fish!("haddock" "Haddock" in COAST, COLD, ""; Any Any 0; Common 30-80; 2 Diver Worm; Cod; Coasts "The dark spot is a thumbprint, they say. Nobody says whose."),
    fish!("sea_bass" "Sea Bass" in COAST, MILD, ""; Twilight Any 0; Uncommon 30-95; 5 Runner Minnow; Cod; Coasts "Comes close to the beach when the surf is up."),
    fish!("garfish" "Garfish" in COAST, MILD | HOT, ""; Day Any SPRING | SUMMER; Uncommon 40-90; 3 Leaper CutBait; Cod; Coasts "Its bones are green. Do not worry."),
    fish!("wolffish" "Wolffish" in COAST | DEEP, COLD, ""; Any Any 0; Rare 50-140; 6 Sulker CutBait; Cod; Coasts "Cracks crabs for breakfast."),
    fish!("halibut" "Halibut" in COAST | DEEP, COLD, ""; Any Any 0; Rare 70-240; 8 Diver CutBait; Cod; Coasts "Like lifting a barn door off the sea floor."),
    fish!("conger" "Conger Eel" in COAST | DEEP, MILD | COLD, ""; Night Any 0; Rare 80-250; 7 Sulker CutBait; Cod; Coasts "Lives in the wreck and holds on to it."),
    fish!("tropical_fish" "Tropical Fish" in COAST, HOT, ""; Any Any 0; Common 6-15; 1 Dasher Worm; Tropical(0, 0, 1, 0); Coasts "No two are quite alike."),
    fish!("pufferfish" "Pufferfish" in COAST, HOT | MILD, ""; Any Any 0; Uncommon 10-45; 2 Sulker Worm; Puffer; Coasts "Not for eating. Really."),
    fish!("snapper" "Snapper" in COAST, HOT, ""; Any Any 0; Common 25-90; 4 Diver CutBait; Tropical(1, 0, 14, 6); Coasts "Snaps."),
    fish!("parrotfish" "Parrotfish" in COAST, HOT, ""; Day Any 0; Uncommon 25-80; 3 Runner Dough; Tropical(1, 3, 9, 6); Coasts "Eats coral all day. The white sand is what is left."),
    fish!("lionfish" "Lionfish" in COAST, HOT, ""; Any Any 0; Rare 15-45; 2 Sulker Minnow; Tropical(0, 3, 14, 0); Coasts "Beautiful from a distance. Keep it."),
    fish!("barracuda" "Barracuda" in COAST | DEEP, HOT, ""; Day Any 0; Uncommon 50-160; 7 Dasher Minnow; Cod; Coasts "Goes for whatever glitters."),
    fish!("grouper" "Grouper" in COAST, HOT, ""; Any Any 0; Rare 60-220; 8 Diver CutBait; Cod; Coasts "Has a cave, and wants to be in it."),
    // ---------- the deep sea ----------
    fish!("bonito" "Bonito" in DEEP | COAST, MILD | HOT, ""; Day Any 0; Common 35-80; 4 Runner Minnow; Salmon; DeepSea "A small tuna with a great deal to prove."),
    fish!("pollock" "Pollock" in DEEP, COLD | MILD, ""; Any Any 0; Common 40-110; 4 Diver CutBait; Cod; DeepSea "One dive, and it means it."),
    fish!("viperfish" "Viperfish" in DEEP, ANY, ""; Night Any 0; Uncommon 20-60; 4 Dasher Grub; Cod; DeepSea "Carries a light to dinner."),
    fish!("mahi_mahi" "Mahi-Mahi" in DEEP, HOT | MILD, ""; Day Any SUMMER | SPRING; Uncommon 60-170; 6 Leaper Minnow; Tropical(1, 2, 5, 11); DeepSea "Changes its colours as it tires."),
    fish!("yellowfin_tuna" "Yellowfin Tuna" in DEEP, HOT | MILD, ""; Day Any 0; Uncommon 70-200; 8 Runner CutBait; Salmon; DeepSea "Warm blood and no brakes."),
    fish!("bluefin_tuna" "Bluefin Tuna" in DEEP, COLD | MILD, ""; Any Any 0; Rare 120-300; 9 Runner CutBait; Salmon; DeepSea "Crosses an ocean because it can."),
    fish!("opah" "Opah" in DEEP, ANY, ""; Any Any 0; Rare 60-170; 6 Runner CutBait; Tropical(1, 5, 14, 8); DeepSea "Round as the moon and red as the sun."),
    fish!("swordfish" "Swordfish" in DEEP, ANY, ""; Night Any 0; Rare 120-350; 9 Diver Grub; Salmon; DeepSea "Hunts at night, armed."),
    fish!("sailfish" "Sailfish" in DEEP, HOT, ""; Day Clear 0; Rare 150-320; 9 Leaper Minnow; Salmon; DeepSea "The fastest thing in the sea, until you hooked it. Still is."),
    fish!("oarfish" "Oarfish" in DEEP, ANY, ""; Night Rain 0; Epic 300-800; 7 Sulker Grub; Cod; DeepSea "Every sea serpent anybody ever saw."),
    fish!("blue_marlin" "Blue Marlin" in DEEP, HOT | MILD, ""; Day Any SUMMER | AUTUMN | SPRING; Epic 200-450; 10 Leaper Minnow; Salmon; DeepSea "An old man once fought one for three days."),
    fish!("greenland_shark" "Greenland Shark" in DEEP, COLD, ""; Any Any 0; Epic 250-600; 10 Sulker CutBait; Cod; DeepSea "It was already old when the first ships came by."),
    // ---------- hidden waters ----------
    fish!("cavefish" "Blind Cavefish" in CAVE, ANY, ""; Any Any 0; Common 6-15; 1 Dasher Grub; Cod; Hidden "Has no eyes and has never missed them."),
    fish!("glow_tetra" "Glow Tetra" in CAVE, ANY, ""; Any Any 0; Common 4-12; 1 Dasher Grub; Tropical(0, 2, 9, 3); Hidden "A spark with fins."),
    fish!("dripstone_sculpin" "Dripstone Sculpin" in CAVE, ANY, ""; Any Any 0; Common 10-30; 2 Sulker Worm; Cod; Hidden "You have stood on one and thought it was the floor."),
    fish!("amethyst_char" "Amethyst Char" in CAVE, ANY, ""; Any Any 0; Uncommon 25-70; 4 Runner Grub; Tropical(1, 0, 10, 2); Hidden "Chimes a little when it is lifted out."),
    fish!("lush_gourami" "Lush Gourami" in CAVE | LAKE, ANY, "lush|overgrown|glowing|azalea"; Any Any 0; Uncommon 15-45; 3 Runner Grub; Tropical(1, 3, 5, 6); Hidden "Builds its nest from moss and bubbles."),
    fish!("sculk_eel" "Sculk Eel" in CAVE, ANY, "deep_dark"; Any Any 0; Rare 60-160; 7 Diver Grub; Cod; Hidden "Fight it quietly."),
    fish!("cinderfin" "Cinderfin" in CAVE | LAKE | RIVER | COAST | DEEP, ANY, "volcan|ember|basalt|thermal|smoker|ashen"; Any Any 0; Rare 30-80; 6 Dasher Grub; Tropical(0, 5, 15, 1); Hidden "Comes out of the water already warm."),
    fish!("starfin" "Starfin" in END, ANY, ""; Any Any 0; Common 20-50; 3 Dasher Grub; Tropical(1, 2, 15, 4); Hidden "Who pours water at the end of the world may find it has visitors."),
    fish!("void_ray" "Void Ray" in END, ANY, ""; Any Any 0; Uncommon 60-180; 6 Diver CutBait; Tropical(1, 5, 15, 10); Hidden "Swims in whatever there is, or is not."),
    fish!("chorus_koi" "Chorus Koi" in END, ANY, ""; Any Any 0; Rare 40-100; 7 Leaper Dough; Tropical(1, 4, 10, 0); Hidden "Never quite where the line says it is."),
    fish!("golden_carp" "Golden Carp" in LAKE | RIVER, MILD | HOT, ""; Day Clear 0; Legendary 90-130; 8 Sulker Spinner; Tropical(1, 1, 4, 1); Hidden "Grants no wishes. It has been asked."),
    fish!("the_duke" "The Duke" in LAKE, MILD | COLD, ""; Twilight Any 0; Legendary 150-190; 9 Dasher Spinner; Cod; Hidden "The pike that other pike tell stories of."),
    fish!("old_whiskers" "Old Whiskers" in SWAMP, ANY, ""; Night Rain 0; Legendary 250-320; 10 Sulker Spinner; Cod; Hidden "There is a boat in there somewhere, people say."),
    fish!("moonscale" "Moonscale" in COAST | DEEP, ANY, ""; Night FullMoon 0; Legendary 100-160; 9 Runner Spinner; Tropical(1, 2, 0, 3); Hidden "Look for it where the moon lies on the water."),
    fish!("frost_king" "Frost King" in LAKE | RIVER | COAST, COLD, ""; Any Rain 0; Legendary 120-180; 9 Diver Spinner; Tropical(0, 0, 3, 0); Hidden "Snow does not melt on it."),
    fish!("stormcaller" "Stormcaller" in DEEP | COAST, ANY, ""; Any Thunder 0; Legendary 300-420; 10 Leaper Spinner; Salmon; Hidden "Nobody knows which came first, the storm or the fish."),
];

pub fn index(id: &str) -> Option<usize> {
    FISH.iter().position(|f| f.id == id)
}

/// What an angler brings to the water.
#[derive(Clone, Copy, Debug, Default)]
pub struct Odds {
    pub bait: Option<Bait>,
    /// Luck of the Sea, a potion of luck, a golden hook: each is one.
    pub luck: u8,
}

/// How likely a fish is here, against the others. 0: it does not bite.
fn weight(f: &Fish, s: &Spot, o: &Odds) -> f64 {
    if !f.bites_at(s) || !s.open && (f.rarity > Rarity::Uncommon || f.power > 4) {
        return 0.0;
    }
    let tier = f.rarity as u8 as f64;
    let mut w = f.rarity.weight() * (1.0 + 0.15 * o.luck.min(6) as f64 * tier);
    if let Some(b) = o.bait {
        if b == f.bait {
            w *= 3.0;
        }
        if b == Bait::Spinner && f.rarity >= Rarity::Rare {
            w *= 2.5;
        }
    }
    w
}

/// Which fish bites. None: nothing lives here, as in the Nether.
pub fn pick(s: &Spot, o: &Odds, rng: &mut Rng) -> Option<usize> {
    let all: Vec<f64> = FISH.iter().map(|f| weight(f, s, o)).collect();
    let mut dice = rng.unit() * all.iter().sum::<f64>();
    let last = all.iter().rposition(|w| *w > 0.0)?;
    for (i, w) in all.iter().enumerate() {
        dice -= w;
        if *w > 0.0 && dice < 0.0 {
            return Some(i);
        }
    }
    Some(last)
}

/// How long this one is. `fine`: the better of two.
pub fn size(f: &Fish, fine: bool, rng: &mut Rng) -> u16 {
    let mut one = || rng.unit().powf(1.8);
    let n = if fine { one().max(one()) } else { one() };
    (f.size.0 as f64 + (f.size.1 - f.size.0) as f64 * n).round() as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn spot(biome: &str, time: u32) -> Spot {
        Spot { time, open: true, ..Spot::new("minecraft:overworld", biome, 62, false) }
    }

    #[test]
    fn the_list_is_right() {
        assert_eq!(FISH.len(), 80);
        assert_eq!(FISH.iter().map(|f| f.id).collect::<HashSet<_>>().len(), FISH.len());
        assert_eq!(FISH.iter().filter(|f| f.is_games()).count(), 4);
        for f in FISH {
            assert!(f.size.0 < f.size.1 && (1..=10).contains(&f.power) && f.waters != 0 && f.climates != 0, "{}", f.id);
            assert!(!f.places().is_empty() && f.places().iter().chain(&f.times()).all(|h| h.len() <= 60), "{}", f.id);
            assert!(f.about.len() <= 80, "{}", f.id);
        }
        for c in CHAPTERS {
            assert!(FISH.iter().filter(|f| f.chapter == c).count() <= 20, "{} fits on a page", c.name());
        }
        // In the order of the log.
        assert!(FISH.windows(2).all(|w| w[0].chapter as u8 <= w[1].chapter as u8));
    }

    #[test]
    fn something_bites_in_every_water_at_any_time() {
        let mut rng = Rng::new(3);
        for biome in ["river", "frozen_river", "plains", "jungle", "snowy_plains", "swamp", "mangrove_swamp", "ocean", "warm_ocean", "cold_ocean", "deep_ocean", "deep_frozen_ocean", "lush_caves", "deep_dark", "beach"] {
            for time in [0, 6_000, 12_500, 18_000] {
                for season in [0, SPRING, SUMMER, AUTUMN, WINTER] {
                    for open in [true, false] {
                        for thunder in [true, false] {
                            let s = Spot { season, open, thunder, ..spot(biome, time) };
                            let f = pick(&s, &Odds::default(), &mut rng);
                            assert!(f.is_some(), "{s:?}");
                            assert!(FISH[f.unwrap()].bites_at(&s));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_fish_can_be_caught_without_seasons_too() {
        let lands = ["river", "frozen_river", "plains", "jungle", "snowy_plains", "cherry_grove", "swamp", "mangrove_swamp", "ocean", "warm_ocean", "cold_ocean", "deep_ocean", "deep_lukewarm_ocean", "deep_cold_ocean", "lush_caves", "deep_dark", "dripstone_caves", "volcanic_isle", "savanna_river"];
        let mut left: HashSet<&str> = FISH.iter().map(|f| f.id).collect();
        for land in lands {
            for time in [0, 6_000, 18_000] {
                for (rain, thunder) in [(false, false), (true, false), (true, true)] {
                    let s = Spot { rain, thunder, ..spot(land, time) };
                    left.retain(|id| !FISH[index(id).unwrap()].bites_at(&s));
                }
            }
        }
        let end = Spot { open: true, ..Spot::new("minecraft:the_end", "minecraft:the_end", 60, false) };
        left.retain(|id| !FISH[index(id).unwrap()].bites_at(&end));
        // (The game's rivers are all called the same: how warm one is the plugin sees by the land beside it.)
        assert!(left.is_empty(), "nobody can catch {left:?}");
    }

    #[test]
    fn bait_and_luck_matter() {
        let count = |o: Odds, what: &dyn Fn(&Fish) -> bool| {
            let mut rng = Rng::new(9);
            let s = spot("plains", 6_000);
            (0..20_000).filter(|_| what(&FISH[pick(&s, &o, &mut rng).unwrap()])).count()
        };
        let plain = Odds::default();
        let dough = Odds { bait: Some(Bait::Dough), luck: 0 };
        assert!(count(dough, &|f| f.id == "carp") > count(plain, &|f| f.id == "carp") * 3 / 2);
        let gold = Odds { bait: Some(Bait::Spinner), luck: 3 };
        let fine = |f: &Fish| f.rarity >= Rarity::Rare;
        let (few, many) = (count(plain, &fine), count(gold, &fine));
        assert!(few > 20 && many > few * 3, "{few} {many}");
    }

    #[test]
    fn small_ponds_have_small_fish() {
        let mut rng = Rng::new(4);
        let s = Spot { open: false, ..spot("plains", 6_000) };
        assert!((0..2000).all(|_| FISH[pick(&s, &Odds { bait: Some(Bait::Spinner), luck: 6 }, &mut rng).unwrap()].power <= 4));
    }

    #[test]
    fn sizes_stay_in_their_range_and_trophies_are_rare() {
        let mut rng = Rng::new(5);
        let f = &FISH[index("pike").unwrap()];
        let all: Vec<u16> = (0..10_000).map(|_| size(f, false, &mut rng)).collect();
        assert!(all.iter().all(|cm| (f.size.0..=f.size.1).contains(cm)));
        let n = all.iter().filter(|cm| f.is_trophy(**cm)).count();
        assert!((500..1300).contains(&n), "{n}");
        let better = (0..10_000).filter(|_| f.is_trophy(size(f, true, &mut rng))).count();
        assert!(better > n * 3 / 2);
        assert!((5.0..8.0).contains(&f.weight(100)), "{}", f.weight(100));
    }
}
