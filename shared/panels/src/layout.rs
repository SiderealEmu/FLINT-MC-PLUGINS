//! Where everything is on the screens. Written by `tools/panel_layout.py`: do not change it here.

use crate::java::{Kind, Place, Style::*};

pub const WIDE: i32 = 336;
pub const HIGH: i32 = 162;
pub const FILM: [i32; 4] = [126, 11, 192, 96];
pub const DIAL: [i32; 2] = [69, 79];
pub const RINGS: [i32; 3] = [10, 28, 46];

macro_rules! places {
    ($($s:ident $x:literal $y:literal $w:literal $h:literal $i:literal;)*) => {
        &[$(Place { style: $s, at: [$x, $y, $w, $h], item: $i }),*]
    };
}

#[rustfmt::skip]
pub static CARDS: Kind = Kind {
    name: "cards_", back: "back", title: [30, 9], middle: false, right: Some([322, 9]), note: Some([30, 23]), text: None,
    places: places![
        Card 28 31 73 20 0;
        Card 103 31 73 20 1;
        Card 178 31 73 20 2;
        Card 253 31 73 20 3;
        Card 28 52 73 20 4;
        Card 103 52 73 20 5;
        Card 178 52 73 20 6;
        Card 253 52 73 20 7;
        Card 28 73 73 20 8;
        Card 103 73 73 20 9;
        Card 178 73 73 20 10;
        Card 253 73 73 20 11;
        Card 28 94 73 20 12;
        Card 103 94 73 20 13;
        Card 178 94 73 20 14;
        Card 253 94 73 20 15;
        Card 28 115 73 20 16;
        Card 103 115 73 20 17;
        Card 178 115 73 20 18;
        Card 253 115 73 20 19;
        Tab 2 31 23 20 20;
        Tab 2 52 23 20 21;
        Tab 2 73 23 20 22;
        Tab 2 94 23 20 23;
        Tab 2 115 23 20 24;
        Foot 28 138 73 16 25;
        Foot 103 138 73 16 26;
        Foot 178 138 73 16 27;
        Foot 253 138 73 16 28;
        Small 104 23 73 7 -1;
        Small 179 23 73 7 -1;
        Small 254 23 73 7 -1;
    ],
};
#[rustfmt::skip]
pub static ROWS: Kind = Kind {
    name: "rows__", back: "back", title: [30, 9], middle: false, right: Some([322, 9]), note: Some([30, 23]), text: None,
    places: places![
        Row 28 31 148 20 0;
        Row 178 31 148 20 2;
        Row 28 52 148 20 4;
        Row 178 52 148 20 6;
        Row 28 73 148 20 8;
        Row 178 73 148 20 10;
        Row 28 94 148 20 12;
        Row 178 94 148 20 14;
        Row 28 115 148 20 16;
        Row 178 115 148 20 18;
        Tab 2 31 23 20 20;
        Tab 2 52 23 20 21;
        Tab 2 73 23 20 22;
        Tab 2 94 23 20 23;
        Tab 2 115 23 20 24;
        Foot 28 138 73 16 25;
        Foot 103 138 73 16 26;
        Foot 178 138 73 16 27;
        Foot 253 138 73 16 28;
    ],
};
#[rustfmt::skip]
pub static LIST: Kind = Kind {
    name: "list__", back: "back", title: [30, 9], middle: false, right: Some([322, 9]), note: Some([30, 23]), text: None,
    places: places![
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Listed 0 0 0 0 -1;
        Tab 2 31 23 20 20;
        Tab 2 52 23 20 21;
        Tab 2 73 23 20 22;
        Tab 2 94 23 20 23;
        Tab 2 115 23 20 24;
        Foot 28 138 73 16 25;
        Foot 103 138 73 16 26;
        Foot 178 138 73 16 27;
        Foot 253 138 73 16 28;
    ],
};
#[rustfmt::skip]
pub static TEXT: Kind = Kind {
    name: "text__", back: "back", title: [30, 9], middle: false, right: Some([322, 9]), note: None, text: Some([30, 24, 292, 12]),
    places: places![
        Tab 2 31 23 20 20;
        Tab 2 52 23 20 21;
        Tab 2 73 23 20 22;
        Tab 2 94 23 20 23;
        Tab 2 115 23 20 24;
        Foot 28 138 73 16 25;
        Foot 103 138 73 16 26;
        Foot 178 138 73 16 27;
        Foot 253 138 73 16 28;
        Link 262 5 16 13 -1;
        Middle 278 9 30 9 -1;
        Link 308 5 16 13 -1;
    ],
};
#[rustfmt::skip]
pub static ASK: Kind = Kind {
    name: "ask___", back: "back", title: [30, 9], middle: false, right: Some([322, 9]), note: None, text: Some([30, 24, 292, 12]),
    places: places![
        Row 28 29 148 20 -1;
        Row 178 29 148 20 -1;
        Row 28 50 148 20 -1;
        Row 178 50 148 20 -1;
        Row 28 71 148 20 -1;
        Row 178 71 148 20 -1;
        Row 28 92 148 20 -1;
        Row 178 92 148 20 -1;
        Row 28 113 148 20 -1;
        Row 178 113 148 20 -1;
        Row 28 134 148 20 -1;
        Row 178 134 148 20 -1;
    ],
};
#[rustfmt::skip]
pub static LESSON: Kind = Kind {
    name: "lesson", back: "lesson", title: [14, 12], middle: false, right: Some([112, 13]), note: None, text: Some([124, 112, 204, 3]),
    places: places![
        Line 10 25 106 18 -1;
        Line 10 43 106 18 -1;
        Line 10 61 106 18 -1;
        Line 10 79 106 18 -1;
        Line 10 97 106 18 -1;
        Line 10 115 106 18 -1;
        Foot 28 142 73 16 -1;
        Foot 103 142 73 16 -1;
        Foot 178 142 73 16 -1;
        Foot 253 142 73 16 -1;
    ],
};
#[rustfmt::skip]
pub static SPREAD: Kind = Kind {
    name: "spread", back: "spread", title: [29, 10], middle: false, right: Some([164, 11]), note: None, text: None,
    places: places![
        Slot 28 36 18 18 0;
        Slot 45 36 18 18 1;
        Slot 62 36 18 18 2;
        Slot 79 36 18 18 3;
        Slot 96 36 18 18 4;
        Slot 113 36 18 18 5;
        Slot 130 36 18 18 6;
        Slot 147 36 18 18 7;
        Slot 28 54 18 18 8;
        Slot 45 54 18 18 9;
        Slot 62 54 18 18 10;
        Slot 79 54 18 18 11;
        Slot 96 54 18 18 12;
        Slot 113 54 18 18 13;
        Slot 130 54 18 18 14;
        Slot 147 54 18 18 15;
        Slot 28 72 18 18 16;
        Slot 45 72 18 18 17;
        Slot 62 72 18 18 18;
        Slot 79 72 18 18 19;
        Slot 96 72 18 18 20;
        Slot 113 72 18 18 21;
        Slot 130 72 18 18 22;
        Slot 147 72 18 18 23;
        Slot 28 90 18 18 24;
        Slot 45 90 18 18 25;
        Slot 62 90 18 18 26;
        Slot 79 90 18 18 27;
        Slot 96 90 18 18 28;
        Slot 113 90 18 18 29;
        Slot 130 90 18 18 30;
        Slot 147 90 18 18 31;
        Slot 28 108 18 18 32;
        Slot 45 108 18 18 33;
        Slot 62 108 18 18 34;
        Slot 79 108 18 18 35;
        Slot 96 108 18 18 36;
        Slot 113 108 18 18 37;
        Slot 130 108 18 18 38;
        Slot 147 108 18 18 39;
        Slot 28 126 18 18 40;
        Slot 45 126 18 18 41;
        Slot 62 126 18 18 42;
        Slot 79 126 18 18 43;
        Slot 96 126 18 18 44;
        Slot 113 126 18 18 45;
        Slot 130 126 18 18 46;
        Slot 147 126 18 18 47;
        Slot 190 75 18 18 48;
        Slot 208 75 18 18 49;
        Slot 226 75 18 18 50;
        Slot 190 93 18 18 51;
        Slot 208 93 18 18 52;
        Slot 226 93 18 18 53;
        Slot 190 111 18 18 54;
        Slot 208 111 18 18 55;
        Slot 226 111 18 18 56;
        Slot 252 72 18 18 57;
        Slot 277 93 18 18 58;
        Slot 270 118 18 18 59;
        Slot 288 118 18 18 60;
        Slot 306 118 18 18 61;
        Large 186 11 38 38 62;
        Chip 228 33 48 16 -1;
        Chip 278 33 48 16 -1;
        Link 186 54 68 12 -1;
        Link 258 54 68 12 -1;
        Tab 0 14 23 20 -1;
        Tab 0 35 23 20 -1;
        Tab 0 56 23 20 -1;
        Field 28 21 136 13 -1;
        Link 60 142 22 13 -1;
        Link 112 142 22 13 -1;
        Middle 82 145 30 9 -1;
        Link 200 139 22 13 -1;
        Link 290 139 22 13 -1;
        Middle 222 142 68 9 -1;
        Name 229 12 98 9 -1;
        Small 229 24 98 7 -1;
        Small 271 78 56 7 -1;
        Small 191 131 76 7 -1;
        Name 301 97 26 9 -1;
    ],
};
#[rustfmt::skip]
pub static PAGES: Kind = Kind {
    name: "pages_", back: "contents", title: [29, 10], middle: false, right: Some([164, 11]), note: Some([187, 24]), text: None,
    places: places![
        Entry 28 36 138 18 0;
        Entry 28 54 138 18 1;
        Entry 28 72 138 18 2;
        Entry 28 90 138 18 3;
        Entry 28 108 138 18 4;
        Entry 28 126 138 18 5;
        Entry 186 36 138 18 6;
        Entry 186 54 138 18 7;
        Entry 186 72 138 18 8;
        Entry 186 90 138 18 9;
        Entry 186 108 138 18 10;
        Entry 186 126 138 18 11;
        Tab 0 14 23 20 -1;
        Tab 0 35 23 20 -1;
        Tab 0 56 23 20 -1;
        Field 28 21 136 13 -1;
        Link 60 142 22 13 -1;
        Link 112 142 22 13 -1;
        Middle 82 145 30 9 -1;
    ],
};
#[rustfmt::skip]
pub static STONES: Kind = Kind {
    name: "dial__", back: "dial", title: [69, 9], middle: true, right: None, note: Some([12, 143]), text: None,
    places: places![
        Plate 142 5 186 25 -1;
        Plate 142 32 186 25 -1;
        Plate 142 59 186 25 -1;
        Plate 142 86 186 25 -1;
        Plate 142 113 186 25 -1;
        Icon 307 9 17 17 -1;
        Icon 307 36 17 17 -1;
        Icon 307 63 17 17 -1;
        Icon 307 90 17 17 -1;
        Icon 307 117 17 17 -1;
        Tab 142 139 23 20 -1;
        Tab 166 139 23 20 -1;
        Tab 190 139 23 20 -1;
        Chip 216 141 48 16 -1;
        Chip 265 141 48 16 -1;
        Link 314 139 9 18 -1;
        Link 323 139 9 18 -1;
        Small 12 151 120 7 -1;
    ],
};

/// The places of items: left, top and size, for each board.
#[rustfmt::skip]
pub const GRID: [[i32; 3]; 29] = [[30, 33, 16], [105, 33, 16], [180, 33, 16], [255, 33, 16], [30, 54, 16], [105, 54, 16], [180, 54, 16], [255, 54, 16], [30, 75, 16], [105, 75, 16], [180, 75, 16], [255, 75, 16], [30, 96, 16], [105, 96, 16], [180, 96, 16], [255, 96, 16], [30, 117, 16], [105, 117, 16], [180, 117, 16], [255, 117, 16], [6, 33, 16], [6, 54, 16], [6, 75, 16], [6, 96, 16], [6, 117, 16], [30, 138, 16], [105, 138, 16], [180, 138, 16], [255, 138, 16]];
#[rustfmt::skip]
pub const ON_SPREAD: [[i32; 3]; 63] = [[29, 37, 16], [46, 37, 16], [63, 37, 16], [80, 37, 16], [97, 37, 16], [114, 37, 16], [131, 37, 16], [148, 37, 16], [29, 55, 16], [46, 55, 16], [63, 55, 16], [80, 55, 16], [97, 55, 16], [114, 55, 16], [131, 55, 16], [148, 55, 16], [29, 73, 16], [46, 73, 16], [63, 73, 16], [80, 73, 16], [97, 73, 16], [114, 73, 16], [131, 73, 16], [148, 73, 16], [29, 91, 16], [46, 91, 16], [63, 91, 16], [80, 91, 16], [97, 91, 16], [114, 91, 16], [131, 91, 16], [148, 91, 16], [29, 109, 16], [46, 109, 16], [63, 109, 16], [80, 109, 16], [97, 109, 16], [114, 109, 16], [131, 109, 16], [148, 109, 16], [29, 127, 16], [46, 127, 16], [63, 127, 16], [80, 127, 16], [97, 127, 16], [114, 127, 16], [131, 127, 16], [148, 127, 16], [191, 76, 16], [209, 76, 16], [227, 76, 16], [191, 94, 16], [209, 94, 16], [227, 94, 16], [191, 112, 16], [209, 112, 16], [227, 112, 16], [253, 73, 16], [278, 94, 16], [271, 119, 16], [289, 119, 16], [307, 119, 16], [189, 14, 32]];
#[rustfmt::skip]
pub const ON_PAGES: [[i32; 3]; 12] = [[30, 37, 16], [30, 55, 16], [30, 73, 16], [30, 91, 16], [30, 109, 16], [30, 127, 16], [188, 37, 16], [188, 55, 16], [188, 73, 16], [188, 91, 16], [188, 109, 16], [188, 127, 16]];
