//! What the looks are like. Written by `tools/gen_looks.py`: do not change it here.

use crate::look::{Look, look};

/// A village's notice board: cork in a frame of wood, with a sheet pinned to it.
#[rustfmt::skip]
pub static NOTICE: Look = look!("notice", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["7a2d1c", "f7ecd0", "e8d3a6", "4a3420", "7b684f"], "4fq0", [true, false, true]);
/// One large sheet on the same board, for long texts.
#[rustfmt::skip]
pub static PINNED: Look = look!("pinned", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["7a2d1c", "3f2d1b", "8b7146", "4a3420", "7b684f"], "4000", [true, true, true]);
/// A case of medals: dark cloth behind a golden edge.
#[rustfmt::skip]
pub static VELVET: Look = look!("velvet", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["f3cf73", "f0e2d6", "c19ab2", "fbeedd", "cbb2b0"], "6f7f", [false, false, false]);
/// A beast's hide nailed to a wall, with the marks of its claws.
#[rustfmt::skip]
pub static LAIR: Look = look!("lair", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["ffcf8a", "f6e6d6", "c79f8b", "fff0dc", "d7bea9"], "6f7f", [false, false, false]);
/// The night sky, with the signs of the stars.
#[rustfmt::skip]
pub static STARS: Look = look!("stars", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["ffe9b0", "e4e9ff", "95a2d8", "eef1ff", "b3b8d1"], "ef7f", [false, false, false]);
/// A story on a scroll: two rollers, old paper, a seal.
#[rustfmt::skip]
pub static SCROLL: Look = look!("scroll", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["7c2418", "3f2a16", "8d6f41", "38230f", "634a29"], "4000", [true, true, true]);
/// A captain's log on a desk of dark wood.
#[rustfmt::skip]
pub static LOG: Look = look!("log", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["7c2418", "33271c", "85694a", "f7e8c8", "ceb899"], "400f", [true, true, false]);
/// A traveller's letter, folded often, on stitched leather.
#[rustfmt::skip]
pub static LETTER: Look = look!("letter", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["8a4a1c", "3f2a16", "8d6f41", "fff3da", "e5cdae"], "400f", [true, true, false]);
/// An armourer's plate: steel with rivets, and a strap over it.
#[rustfmt::skip]
pub static STEEL: Look = look!("steel", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["ffe0a8", "f0f3f7", "b4bcc7", "ffffff", "d2d4d7"], "ef7f", [false, false, false]);
/// The End: pale stone round the dark between the islands.
#[rustfmt::skip]
pub static ENDER: Look = look!("ender", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["f3c6ff", "f1e8f7", "ab8fbf", "f9ecff", "c5b3cf"], "df7f", [false, false, false]);
/// A codex of old magic: ink-blue velvet in a frame of dark metal, with a ring of signs.
#[rustfmt::skip]
pub static RUNES: Look = look!("runes", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["f0c8ff", "efe9ff", "a99cd0", "fbf4ff", "c5bcd8"], "df7f", [false, false, false]);
/// The panel of an airship: striped cloth, wood, and brass.
#[rustfmt::skip]
pub static SKY: Look = look!("sky", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["4a2c0c", "2d3d4a", "56707f", "fff3d6", "e5cda3"], "000f", [true, true, false]);
/// The deed to a piece of land: a surveyor's drawing on parchment, under a seal of wax.
#[rustfmt::skip]
pub static DEED: Look = look!("deed", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["7a2016", "3b2a16", "86683a", "fff1d2", "d7c3a1"], "400f", [true, true, false]);
/// A village's ledger: green cloth, lined paper.
#[rustfmt::skip]
pub static LEDGER: Look = look!("ledger", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["22502c", "27332a", "6f8571", "f3fbef", "c1d5c1"], "200f", [true, true, false]);
/// Something looked at closely: glass in a ring of brass.
#[rustfmt::skip]
pub static LENS: Look = look!("lens", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["ffdf94", "e9f4fa", "9fbccb", "fff6e0", "dcccac"], "ef7f", [false, false, false]);
/// Through a ship's window: deep water behind a rim of copper.
#[rustfmt::skip]
pub static SEA: Look = look!("sea", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["ffc9a5", "e6f7fb", "93c3d2", "ecfbff", "adcdd6"], "6fbf", [false, false, false]);
/// A map on a table.
#[rustfmt::skip]
pub static ATLAS: Look = look!("atlas", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["7c2418", "3a2b18", "7a6238", "fff1d4", "dbc6a4"], "400f", [true, true, false]);
/// An explorer's own map: a rag of paper with a cross on it, held by a knife's nails.
#[rustfmt::skip]
pub static FIELD: Look = look!("field", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["8c1f14", "3d2914", "7f5f34", "fbeecb", "d0c19d"], "400f", [true, true, false]);
/// A machine's housing: andesite, brass and a wheel.
#[rustfmt::skip]
pub static MACHINE: Look = look!("machine", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["3b2706", "eef0ea", "aeb4ab", "fff5dc", "e3d0aa"], "0f7f", [true, false, false]);
/// A tester's clipboard.
#[rustfmt::skip]
pub static CLIP: Look = look!("clip", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["a8331d", "23272c", "737b84", "23272c", "5b5f64"], "4080", [true, true, true]);
/// A shipwright's plan: white lines on blue.
#[rustfmt::skip]
pub static HELM: Look = look!("helm", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["ffffff", "eaf3ff", "a9c8ee", "ffffff", "c0d1e4"], "ffbf", [false, false, false]);
/// The lid of a crate: rough boards, iron bands, a name burnt in.
#[rustfmt::skip]
pub static CRATE: Look = look!("crate", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["3d210b", "3d210b", "6b4722", "ffeccb", "d7bd9a"], "000f", [true, true, false]);
/// A cabinet of small drawers with brass plates.
#[rustfmt::skip]
pub static DRAWERS: Look = look!("drawers", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["4a2f0a", "ffeccf", "d8b48c", "3b2510", "6e593b"], "0f70", [true, false, true]);
/// A naturalist's sketchbook, bound with rings.
#[rustfmt::skip]
pub static SKETCH: Look = look!("sketch", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["4b5d2e", "3a372c", "857d63", "3a372c", "6a6555"], "2080", [true, true, true]);
/// A gardener's bed: soil between boards, with a sign of light wood.
#[rustfmt::skip]
pub static GARDEN: Look = look!("garden", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["3f2408", "f4e8d2", "c9ab85", "f6ffe8", "c8dbb3"], "0f7f", [true, false, false]);
/// A card on a chequered cloth.
#[rustfmt::skip]
pub static TABLE: Look = look!("table", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["9c2a22", "4a3526", "94785a", "fff5e6", "e9bfb2"], "408f", [true, true, false]);
/// An open book, bound in green with corners of gold.
#[rustfmt::skip]
pub static BOOK: Look = look!("book", ["back", "spread", "contents"], [[169, 169], [169, 169], [169, 169]], ["card" "row" "foot" "tab" "chip"], [], ["8a2f22", "3f2d1b", "8b7146", "fff3da", "d8c4aa"], "4000", [true, true, false]);
/// A blackboard in a frame of wood, with a tray below.
#[rustfmt::skip]
pub static CHALK: Look = look!("chalk", ["back", "lesson"], [[169, 169], [169, 169]], ["card" "row" "foot" "tab" "line"], [], ["f3cf6e", "eef0e4", "9fc3a8", "3d2412", "654427"], "ef70", [false, false, true]);
/// A box of pictures and dials: soft grey with bright lines, for settings.
#[rustfmt::skip]
pub static PLAIN: Look = look!("plain", ["back"], [[169, 169]], ["card" "row" "foot" "tab"], [], ["e0b04a", "ffffff", "a5abbd", "ffffff", "c4c5ca"], "6f7f", [false, false, false]);
/// A stone with signs cut into it, and light in them.
#[rustfmt::skip]
pub static STONE: Look = look!("stone", ["back", "dial"], [[169, 169], [169, 169]], ["card" "row" "foot" "tab" "chip" "plate" "gem" "dot"], ["gem_0" "gem_1" "gem_2" "gem_3" "gem_4" "gem_5" "dot_0" "dot_1" "dot_2" "dot_3" "dot_4" "dot_5"], ["7ff0e6", "ffffff", "c4ccd6", "ffffff", "d0d1d4"], "bf7f", [false, false, false]);
