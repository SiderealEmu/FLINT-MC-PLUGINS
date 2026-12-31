#!/usr/bin/env python3
"""Where everything is on the panels, for both editions:

    python3 tools/panel_layout.py          writes shared/panels/src/layout.rs, which Java's screens are drawn by

`tools/gen_panel_screen.py` makes Bedrock's from the same numbers. A screen is 336 by 162. The tabs
stick out on its left. A place is (style, left, top, width, height, its place on the board of items).
"""

import os

W, H = 336, 162
TABS = [("Tab", 2, 31 + 21 * i, 23, 20) for i in range(5)]
FOOT = [("Foot", 28 + 75 * i, 138, 73, 16) for i in range(4)]
CARDS = [("Card", 28 + 75 * (i % 4), 31 + 21 * (i // 4), 73, 20) for i in range(20)]
ROWS = [("Row", 28 + 150 * (i % 2), 31 + 21 * (i // 2), 148, 20) for i in range(10)]
# Two boards of items lie over the screens (`ItemBoard`): this one, and those of the book.
GRID = CARDS + TABS + FOOT


def item_at(style, x, y, w, h):
    """Where the item or the picture of a place is, and how large. None: it has none."""
    size = {"Card": 16, "Row": 16, "Tab": 16, "Foot": 16, "Slot": 16, "Entry": 16, "Large": 32, "Icon": 16, "Tile": 32}.get(style)
    if not size:
        return None
    if style in ("Slot", "Large", "Tab", "Icon"):
        return (x + (w - size + 1) // 2, y + (h - size) // 2, size)
    return (x + 2, y + (h - size) // 2, size)


def grid(places):
    """The number of each place on the board, by where its item is."""
    known = {item_at(*p): i for i, p in enumerate(GRID)}
    return [(*p, known.get(item_at(*p), -1) if item_at(*p) else -1) for p in places]


def own(places):
    out, n = [], 0
    for p in places:
        has = item_at(*p) and p[0] in ("Slot", "Large", "Entry")
        out.append((*p, n if has else -1))
        n += bool(has)
    return out


BOOK_TABS = [("Tab", 0, 14 + 21 * i, 23, 20) for i in range(3)]
# The buttons that turn the pages of the book, and what stands between them.
TURN = [("Link", 60, 142, 22, 13), ("Link", 112, 142, 22, 13), ("Middle", 82, 145, 30, 9)]
SEARCH = [("Field", 28, 21, 136, 13)]
# The main menu, all of it at once: three large ones, a column of places to go at the left, what one reads
# at the right, and three small ones beside the title. (`HOME` in shared/panels/src/lib.rs has the numbers.)
HOME = (
    [("Tile", 103 + 75 * i, 26, 73, 36, -1) for i in range(3)]
    + [("Card", 28, 34 + 20 * i, 73, 19, -1) for i in range(6)]
    + [("Card", 103 + 75 * (i % 3), 74 + 20 * (i // 3), 73, 19, -1) for i in range(12)]
    + [("Foot", 103 + 75 * i, 6, 73, 16, -1) for i in range(3)]
    + [("Small", 30, 27, 71, 7, -1), ("Small", 105, 66, 200, 7, -1)]
)

# name: (picture behind it, the title (left, top, how it is aligned), the words at its right (right end, top),
# a line of small words (left, top), the places)
KINDS = {
    "cards_": ("back", (30, 9, "Left"), (322, 9), (30, 23), grid(CARDS + TABS + FOOT) + [("Small", 104 + 75 * i, 23, 73, 7, -1) for i in range(3)]),
    "rows__": ("back", (30, 9, "Left"), (322, 9), (30, 23), grid(ROWS + TABS + FOOT)),
    "home__": ("back", (30, 9, "Left"), None, None, HOME),
    # The same on Bedrock, which has a list that can be moved.
    "list__": ("back", (30, 9, "Left"), (322, 9), (30, 23), [("Listed", 0, 0, 0, 0, -1)] * 20 + grid(TABS + FOOT)),
    "text__": ("back", (30, 9, "Left"), (322, 9), None, grid(TABS + FOOT) + [("Link", 262, 5, 16, 13, -1), ("Middle", 278, 9, 30, 9, -1), ("Link", 308, 5, 16, 13, -1)]),
    "ask___": ("back", (30, 9, "Left"), (322, 9), None, grid([("Row", 28 + 150 * (i % 2), 29 + 21 * (i // 2), 148, 20) for i in range(12)])),
    "lesson": ("lesson", (14, 12, "Left"), (112, 13), None, [("Line", 10, 25 + 18 * i, 106, 18, -1) for i in range(6)] + [("Foot", 28 + 75 * i, 142, 73, 16, -1) for i in range(4)]),
    "spread": ("spread", (29, 10, "Left"), (164, 11), None, own(
        [("Slot", 28 + 17 * (i % 8), 36 + 18 * (i // 8), 18, 18) for i in range(48)]
        + [("Slot", 190 + 18 * (i % 3), 75 + 18 * (i // 3), 18, 18) for i in range(9)]
        + [("Slot", 252, 72, 18, 18), ("Slot", 277, 93, 18, 18)]
        + [("Slot", 270 + 18 * i, 118, 18, 18) for i in range(3)]
        + [("Large", 186, 11, 38, 38)]
        + [("Chip", 228, 33, 48, 16), ("Chip", 278, 33, 48, 16), ("Link", 186, 54, 68, 12), ("Link", 258, 54, 68, 12)]
        + BOOK_TABS + SEARCH + TURN
        + [("Link", 200, 139, 22, 13), ("Link", 290, 139, 22, 13), ("Middle", 222, 142, 68, 9)]
        + [("Name", 229, 12, 98, 9), ("Small", 229, 24, 98, 7), ("Small", 271, 78, 56, 7), ("Small", 191, 131, 76, 7), ("Name", 301, 97, 26, 9)]
    )),
    "pages_": ("contents", (29, 10, "Left"), (164, 11), (187, 24), own(
        [("Entry", 28 + 158 * (i // 6), 36 + 18 * (i % 6), 138, 18) for i in range(12)] + BOOK_TABS + SEARCH + TURN
    )),
    "dial__": ("dial", (69, 9, "Middle"), None, (12, 143), [
        *[("Plate", 142, 5 + 27 * i, 186, 25, -1) for i in range(5)],
        *[("Icon", 307, 9 + 27 * i, 17, 17, -1) for i in range(5)],
        *[("Tab", 142 + 24 * i, 139, 23, 20, -1) for i in range(3)],
        *[("Chip", 216 + 49 * i, 141, 48, 16, -1) for i in range(2)],
        ("Link", 314, 139, 9, 18, -1), ("Link", 323, 139, 9, 18, -1),
        ("Small", 12, 151, 120, 7, -1),
    ]),
}
# Where words to read are: left, top, width, how many lines.
TEXT = {"text__": (30, 24, 292, 12), "ask___": (30, 24, 292, 12), "lesson": (124, 112, 204, 3)}
# Bedrock's dots on the dial: eight directions, three rings.
DIAL = (69, 79)
RINGS = (10, 28, 46)
# And the moving picture of a lesson.
FILM = (126, 11, 192, 96)

STYLES = ["Card", "Tile", "Row", "Tab", "Foot", "Listed", "Slot", "Large", "Entry", "Chip", "Link", "Field", "Line", "Plate", "Icon", "Name", "Small", "Middle"]


def main():
    out = [
        "//! Where everything is on the screens. Written by `tools/panel_layout.py`: do not change it here.",
        "", "use crate::java::{Kind, Place, Style::*};", "",
        f"pub const WIDE: i32 = {W};", f"pub const HIGH: i32 = {H};", f"pub const FILM: [i32; 4] = {list(FILM)};", f"pub const DIAL: [i32; 2] = {list(DIAL)};",
        f"pub const RINGS: [i32; 3] = {list(RINGS)};", "",
        "macro_rules! places {", "    ($($s:ident $x:literal $y:literal $w:literal $h:literal $i:literal;)*) => {", "        &[$(Place { style: $s, at: [$x, $y, $w, $h], item: $i }),*]", "    };", "}", "",
    ]
    opt = lambda v: "None" if v is None else f"Some({list(v)})"
    for name, (back, (x, y, way), right, note, places) in KINDS.items():
        out += [
            "#[rustfmt::skip]",
            f'pub static {dict(dial__="STONES").get(name, name.strip("_").upper())}: Kind = Kind {{',
            f'    name: "{name}", back: "{back}", title: [{x}, {y}], middle: {str(way == "Middle").lower()}, right: {opt(right)}, note: {opt(note)}, text: {opt(TEXT.get(name))},',
            "    places: places![",
            *[f"        {s} {x} {y} {w} {h} {i};" for s, x, y, w, h, i in places],
            "    ],", "};",
        ]
    out += ["", "/// The places of items: left, top and size, for each board."]
    for name, places in (("GRID", GRID), ("ON_SPREAD", [p[:5] for p in KINDS["spread"][4] if p[5] >= 0]), ("ON_PAGES", [p[:5] for p in KINDS["pages_"][4] if p[5] >= 0])):
        at = [item_at(*p) for p in places]
        out += ["#[rustfmt::skip]", f"pub const {name}: [[i32; 3]; {len(at)}] = {[list(a) for a in at]};"]
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared", "panels", "src", "layout.rs")
    open(path, "w").write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
