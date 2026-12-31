//! What is in the books on a shelf: a line of one of them.

const LINES: &[&str] = &[
    "\"Chapter 1: Someone left the chicken coop open in the rain.\"",
    "\"A good stew starts with stock simmered the night before.\"",
    "A dried poppy is pressed flat between the pages.",
    "\"...and the mason swore by fired brick over timber...\"",
    "A folded note slips out: wheat, string, coal, more string.",
    "\"Beekeeping Basics: always light a campfire under the hive first.\"",
    "The last few pages have been torn out.",
    "A traveler's journal with coordinates smudged out by rain.",
    "A book of hand-drawn maps, all of the same coastline.",
    "\"Practical Redstone, Vol. 2\" — half the diagrams are crossed out.",
    "Someone sketched cats in all the margins.",
    "\"Keep flint dry and torches handy once you pass y=0.\"",
    "\"Day 14: dug straight down into lava. Never again.\"",
    "Page 40 is dog-eared, with a recipe for pumpkin pie circled.",
    "\"Crop Rotation and Soil Drainage: A Farmer's Guide\"",
    "A battered ledger full of emerald trade tallies.",
    "The pages smell faintly of woodsmoke and cedar.",
    "\"Rule one of caving: place torches on the right going in.\"",
    "The inside of this book is hollowed out and empty.",
    "A field guide to mountain goats, with a hoofprint on the cover.",
    "\"Basic Carpentry & Joinery, Illustrated\"",
    "An old sea shanty copied down in shaky handwriting.",
    "Stamped inside the cover: overdue by fourteen years.",
    "\"Measure twice, cut once, and never trust gravel overhead.\"",
];

pub fn line(n: usize) -> &'static str {
    LINES[n % LINES.len()]
}
