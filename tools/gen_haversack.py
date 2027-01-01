#!/usr/bin/env python3
"""Draws every picture and model of the Haversack plugin, and writes the table of them.

    python3 tools/gen_haversack.py            # plugins/haversack/assets/* and src/art.rs
    python3 tools/gen_haversack.py sheet.png  # one picture of them all as well

A pack on somebody's back is two models: the cloth, in one of seventeen colours, and what holds it
together, which shows the tier. So 17 and 4 models make 68 packs. A player's trunk is from 4, 0, 6 to
12, 12, 10 of a model and looks north; 11 and more is clear of a chestplate. All is drawn from nothing.
Needs Pillow.
"""
import json
import random
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1] / "plugins/haversack"
ASSETS = ROOT / "assets"

# The dyes, and the cloth as it comes.
COLOURS = {
    "plain": "a9824f", "white": "e6e3da", "orange": "d9772b", "magenta": "b44ba8", "light_blue": "5aa7d1", "yellow": "e3b93a",
    "lime": "7db83a", "pink": "df8fa6", "gray": "54585c", "light_gray": "a3a39b", "cyan": "2a8c94", "purple": "7a3fa6",
    "blue": "3c4ba3", "brown": "76492b", "green": "5a7331", "red": "a8352d", "black": "2a292e",
}
# Straps, metal and trim of each tier, from dark to light.
TIERS = {
    "leather": ("3a2413 5a381d 744a28 8d5e36", "6b4a12 a9781f d3a63a f2d478"),
    "iron": ("33261b 4d3927 654b33 7c5f43", "4d545c 8b949c c2c9cf f2f5f7"),
    "diamond": ("1f2f3d 2e4659 3d5d75 517893", "14736f 2fb9ad 6fe6da d6fffa"),
    "netherite": ("1c171a 2c2529 3c3338 4d4349", "2b2528 4a4146 6a5e63 e0a94a"),
}
CLEAR = (0, 0, 0, 0)


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))


def ramp(text):
    return [rgb(h) for h in text.split()]


def shade(c, f):
    return tuple(max(0, min(255, round(v * f if f <= 1 else v + (255 - v) * (f - 1)))) for v in c)


def cloth_ramp(h):
    c = rgb(h)
    return [shade(c, 0.5), shade(c, 0.74), shade(c, 0.9), c, shade(c, 1.16), shade(c, 1.34)]


def new(n=16):
    return Image.new("RGBA", (n, n), CLEAR)


def cloth(h):
    """Canvas: a weave, folds that run down, and a seam with stitches all round."""
    rnd, r, im = random.Random(3), cloth_ramp(h), new()
    for y in range(16):
        for x in range(16):
            n = 3 + (1 if (x + y) % 4 == 0 else 0) - (1 if (x * 5 + y * 3 + rnd.randrange(3)) % 7 == 0 else 0)
            if y > 12:
                n -= 1
            if x in (0, 15) or y in (0, 15):
                n = 1
            elif (x in (1, 14) and y % 3 == 1) or (y in (1, 14) and x % 3 == 1):
                n = 5
            im.putpixel((x, y), r[max(0, min(5, n))] + (255,))
    return im


def strap(text):
    r, rnd, im = ramp(text), random.Random(5), new()
    for y in range(16):
        for x in range(16):
            n = 2 if rnd.random() < 0.7 else 1
            if x % 4 == 0 or y % 8 == 0:
                n = 0 if x % 4 == 0 and y % 2 else 1
            elif y % 8 == 2:
                n = 3
            im.putpixel((x, y), r[n] + (255,))
    return im


def metal(text):
    r, im = ramp(text), new()
    for y in range(16):
        for x in range(16):
            a, b = x % 4, y % 4
            n = 3 if a + b == 0 else 2 if a == 0 or b == 0 else 0 if a == 3 and b == 3 else 1
            im.putpixel((x, y), r[n] + (255,))
    return im


# ---------- the models ----------


def box(f, t, tex, at=(0, 0), skip=()):
    """A box whose faces show the picture from `at` on, as large as they are."""
    dx, dy, dz = (t[i] - f[i] for i in range(3))
    sizes = {"north": (dx, dy), "south": (dx, dy), "east": (dz, dy), "west": (dz, dy), "up": (dx, dz), "down": (dx, dz)}
    faces = {}
    for name, (w, h) in sizes.items():
        if name not in skip:
            u, v = min(at[0], 16 - w), min(at[1], 16 - h)
            faces[name] = {"uv": [round(n, 3) for n in (u, v, u + w, v + h)], "texture": "#" + tex}
    return {"from": list(f), "to": list(t), "faces": faces}


def whole(b):
    """All of the picture on each face, seams and all."""
    for face in b["faces"].values():
        face["uv"] = [0, 0, 16, 16]
    return b


CLOTH = [
    whole(box((4.25, 0.75, 11), (11.75, 9.5, 14.5), "cloth")),
    whole(box((4, 8.25, 10.9), (12, 11.25, 15), "cloth")),
    whole(box((5.25, 1.25, 14.5), (10.75, 5.25, 16), "cloth", skip=("north",))),
]


# What is ahead of the pack. It is a model of its own, since wearers have it before their eyes as soon as they
# look down a little, and Flint hides from them each model that is.
STRAPS = [b for x in (4.75, 9.75) for b in (
    box((x, 2.5, 5.3), (x + 1.5, 12.25, 5.9), "strap", (x - 4, 0)),  # down the chest
    box((x, 11.9, 5.3), (x + 1.5, 12.5, 11), "strap", (x - 4, 0)),  # over the shoulder
    box((x, 2.25, 5.9), (x + 1.5, 2.85, 11), "strap", (x - 4, 8)),  # and under the arm
)]


def frame(tier):
    parts = []
    for x in (4.75, 9.75):
        parts.append(box((x, 4.5, 14.4), (x + 1.5, 11.35, 15.15), "strap", (x - 4, 4)))  # holds the flap
        parts.append(box((x + 0.1, 6.75, 15), (x + 1.4, 8, 15.5), "metal"))
    parts.append(box((7.25, 4.4, 15.9), (8.75, 5.6, 16.3), "metal", (4, 4)))
    if tier != "leather":
        for x in (4.1, 10.65):
            parts.append(box((x, 0.6, 13.4), (x + 1.25, 1.85, 14.65), "metal", (8, 0)))
            parts.append(box((x, 0.6, 10.9), (x + 1.25, 1.85, 12.15), "metal", (8, 0)))
        for x in (2.6, 11.75):
            parts.append(box((x, 1.25, 11.6), (x + 1.65, 5.5, 14), "strap", (0, 4)))
    if tier in ("diamond", "netherite"):
        parts.append(box((3.25, 11.25, 12.25), (12.75, 13.75, 14.75), "roll"))
        for x in (4.9, 9.9):
            parts.append(box((x, 11.15, 12.15), (x + 1.2, 13.9, 14.9), "strap", (0, 0)))
    if tier == "netherite":
        for x in (2.9, 12.35):
            parts.append(box((x, 11.5, 12.5), (x + 0.75, 13.5, 14.5), "metal", (4, 0)))
        parts.append(box((12, 6, 12.2), (13.6, 8.6, 13.8), "metal", (0, 8)))  # a lantern
        parts.append(box((12.3, 6.4, 12.1), (13.3, 8, 13.9), "glow", (4, 4)))
        parts.append(box((13.55, 6.4, 12.5), (13.7, 8, 13.5), "glow", (4, 4)))
    return parts


def write_model(name, credit, elements):
    used = {f["texture"] for e in elements for f in e["faces"].values()}
    text = '{\n\t"credit": %s,\n\t"elements": [\n%s\n\t]\n}\n' % (json.dumps(credit), ",\n".join("\t\t" + json.dumps(e) for e in elements))
    (ASSETS / f"{name}.json").write_text(text)
    return sorted(u[1:] for u in used)


# ---------- the items ----------


def icon(rows, colours):
    """A picture from rows of letters; each letter is a colour."""
    im = new(len(rows[0]))
    assert all(len(r) == len(rows[0]) == len(rows) for r in rows), [len(r) for r in rows]
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            if c != ".":
                im.putpixel((x, y), colours[c] + (255,))
    return im


PACK = [
    "................",
    ".....abbba......",
    "....ab...ba.....",
    "...0000000000...",
    "..045555555540..",
    "..044444444430..",
    "..043b3443b330..",
    "..000m0000m000..",
    ".0c03M3333M30c0.",
    ".0b0300000030b0.",
    ".0b0304444030b0.",
    ".0a03043N3030a0.",
    ".00020333302000.",
    "..011022220110..",
    "...0000000000...",
    "................",
]


def pack_icon(tier):
    s, m = (ramp(t) for t in TIERS[tier])
    r = cloth_ramp({"leather": "b0763c", "iron": "8295a3", "diamond": "4f8fa0", "netherite": "574b50"}[tier])
    col = {str(i): c for i, c in enumerate(r)} | {"a": s[0], "b": s[1], "c": s[2], "m": m[1], "M": m[2], "N": m[3]}
    return icon(PACK, col)


UPGRADES = {
    "magnet": ([
        "................",
        "..0000....0000..",
        "..0wW0....0wW0..",
        "..0ww0....0ww0..",
        "..0000....0000..",
        "..0rR0....0rR0..",
        "..0rR0....0rR0..",
        "..0rR0....0rR0..",
        "..0rR0....0rR0..",
        "..0rRR0..0rRR0..",
        "..00rRR00RRr00..",
        "...00rRRRRr00...",
        "....00rrrr00....",
        "......0000......",
        "................",
        "................",
    ], {"0": "2a1113", "r": "9b2a2c", "R": "d4524c", "w": "a9b1b8", "W": "f0f3f5"}),
    "collector": ([
        "................",
        "......0000......",
        ".....0llll0.....",
        "......0bb0......",
        "....00bBBb00....",
        "...0bBBBBBBb0...",
        "..0bBBBggBBBb0..",
        "..0bBBgGGgBBb0..",
        "..0bBgGWGGgBb0..",
        "..0bBBgGGgBBb0..",
        "..0bBBBggBBBb0..",
        "..0bbBBBBBBbb0..",
        "...0bbbbbbbb0...",
        "....00000000....",
        "................",
        "................",
    ], {"0": "2b1b10", "b": "7d5531", "B": "a87a49", "l": "d8c08c", "g": "2f7d3a", "G": "5fc06a", "W": "d6ffd8"}),
    "strap": ([
        "................",
        "...........000..",
        "..........0bB0..",
        ".........0bBb0..",
        "....0000.0Bb0...",
        "...0mMm00bB0....",
        "...0M00MbBb0....",
        "...0m0bmBb0.....",
        "...00bBMb0......",
        "....0BbmM0......",
        "...0bBb0000.....",
        "..0bBb0..0g0....",
        "..0Bb0..0gGg0...",
        "..000....0g0....",
        "..........0.....",
        "................",
    ], {"0": "26180e", "b": "6f4626", "B": "9c693c", "m": "a9781f", "M": "f2d478", "g": "2fa59b", "G": "c9fff8"}),
    "lunch_box": ([
        "................",
        "......0000......",
        ".....0s..s0.....",
        "..000000000000..",
        ".0tTTTTTTTTTTt0.",
        ".0tTWWTTTTTTTt0.",
        ".0ttttttttttts0.",
        ".000000yy000000.",
        ".0rRRRRyyRRRRr0.",
        ".0rRwwRRRRwwRr0.",
        ".0rRRRRwwRRRRr0.",
        ".0rRwwRRRRwwRr0.",
        ".0rrrrrrrrrrrr0.",
        "..000000000000..",
        "................",
        "................",
    ], {"0": "23191a", "s": "6d757c", "t": "8b949c", "T": "c2c9cf", "W": "ffffff", "y": "e6bd4b", "r": "8d2b2b", "R": "bd4441", "w": "f0e3cf"}),
    "workbench": ([
        "................",
        "................",
        "..000000000000..",
        ".0lLLLLLLLLLLl0.",
        ".0lL0L0L0L0LLl0.",
        ".0llllllllllll0.",
        "..000000000000..",
        "...0bB0..0Bb0...",
        "....0bB00Bb0....",
        ".....0bBBb0.....",
        ".....0BmmB0.....",
        "....0Bb00bB0....",
        "...0Bb0..0bB0...",
        "..0Bb0....0bB0..",
        "..000......000..",
        "................",
    ], {"0": "2a1a0e", "l": "8c6236", "L": "c0905a", "b": "5d3d20", "B": "85592f", "m": "c2c9cf"}),
}


def main():
    ASSETS.mkdir(parents=True, exist_ok=True)
    made = {}

    def save(name, im):
        im.save(ASSETS / f"{name}.png", optimize=True)
        made[name] = im

    for name, h in COLOURS.items():
        save(f"cloth_{name}", cloth(h))
    for tier, (s, m) in TIERS.items():
        save(f"strap_{tier}", strap(s))
        save(f"metal_{tier}", metal(m))
        save(f"{tier}_backpack", pack_icon(tier))
    save("roll_diamond", cloth("c9c2ae"))
    save("roll_netherite", cloth("6a2a2a"))
    save("glow", metal("d9791c f2a83a ffd66e fff3bd"))
    for name, (rows, col) in UPGRADES.items():
        save(name, icon(rows, {k: rgb(v) for k, v in col.items()}))

    write_model("cloth", "A backpack's cloth, for the back of a player.", CLOTH)
    write_model("straps", "A backpack's straps, round the shoulders of a player.", STRAPS)
    frames = {tier: write_model(f"frame_{tier}", f"What holds the {tier} backpack together.", frame(tier)) for tier in TIERS}

    out = ["//! The pictures and models, made by `tools/gen_haversack.py`, which writes this list too.\n"]
    out.append("/// The cloth of each colour: by the dye that makes it.\npub static CLOTH: &[(&str, &[u8])] = &[")
    out += [f'    ("{n}", include_bytes!("../assets/cloth_{n}.png")),' for n in COLOURS]
    out.append("];\n\npub const CLOTH_MODEL: &str = include_str!(\"../assets/cloth.json\");\n/// The straps round the shoulders, in the picture of the tier.\npub const STRAPS_MODEL: &str = include_str!(\"../assets/straps.json\");\n")
    out.append("/// A model and its pictures, by the names its faces have for them.\npub type Frame = (&'static str, &'static [(&'static str, &'static [u8])]);\n")
    out.append("/// What holds the pack of each tier together.\npub static FRAMES: &[Frame] = &[")
    for tier, used in frames.items():
        out.append(f'    (\n        include_str!("../assets/frame_{tier}.json"),\n        &[')
        out += [f'            ("{u}", include_bytes!("../assets/{"glow" if u == "glow" else f"{u}_{tier}"}.png")),' for u in used]
        out.append("        ],\n    ),")
    out.append("];\n\n/// What the items look like.\npub static ICONS: &[(&str, &[u8])] = &[")
    out += [f'    ("{n}", include_bytes!("../assets/{n}.png")),' for n in [f"{t}_backpack" for t in TIERS] + list(UPGRADES)]
    out.append("];\n\npub fn icon(name: &str) -> &'static [u8] {\n    ICONS.iter().find(|i| i.0 == name).map_or(&[], |i| i.1)\n}\n")
    (ROOT / "src/art.rs").write_text("\n".join(out))

    if len(sys.argv) > 1:
        size, across = 96, 10
        sheet = Image.new("RGBA", (across * size, (len(made) + across - 1) // across * size), (70, 76, 84, 255))
        for i, im in enumerate(made.values()):
            big = im.resize((size - 16, size - 16), Image.NEAREST)
            sheet.alpha_composite(big, (i % across * size + 8, i // across * size + 8))
        sheet.save(sys.argv[1])


main()
