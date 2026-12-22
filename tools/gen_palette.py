#!/usr/bin/env python3
"""Create's stone palettes (`AllPaletteStoneTypes`, `AllPaletteBlockPatterns`): for each of
fourteen stones, cut, polished cut, cut bricks, small bricks, layered and pillar blocks, and
slabs of the first four. Draws their pictures into create/assets/palette/ and writes
create/src/palette.rs with the blocks and their recipes (stonecutting from the stone, and
three blocks to six slabs). Stairs and walls wait for block shapes Flint does not have yet.

    python3 tools/gen_palette.py create
"""

import os
import random
import sys

from PIL import Image

ROOT = sys.argv[1] if len(sys.argv) > 1 else "create"
ASSETS = os.path.join(ROOT, "assets", "palette")

# Stone, display name, the item the variants are cut from, three shades (mid, light, dark).
STONES = [
    ("granite", "Granite", "minecraft:granite", [(149, 103, 85), (168, 120, 100), (124, 84, 70)]),
    ("diorite", "Diorite", "minecraft:diorite", [(188, 188, 190), (210, 210, 212), (160, 160, 164)]),
    ("andesite", "Andesite", "minecraft:andesite", [(136, 136, 136), (152, 152, 152), (114, 114, 116)]),
    ("calcite", "Calcite", "minecraft:calcite", [(222, 222, 216), (236, 236, 232), (200, 200, 196)]),
    ("dripstone", "Dripstone", "minecraft:dripstone_block", [(134, 107, 92), (152, 124, 108), (112, 88, 76)]),
    ("deepslate", "Deepslate", "minecraft:deepslate", [(80, 80, 84), (96, 96, 100), (62, 62, 66)]),
    ("tuff", "Tuff", "minecraft:tuff", [(108, 109, 102), (124, 125, 118), (90, 91, 86)]),
    ("asurine", "Asurine", "create:asurine", [(70, 110, 160), (86, 128, 178), (58, 94, 140)]),
    ("crimsite", "Crimsite", "create:crimsite", [(150, 60, 60), (170, 76, 72), (128, 48, 50)]),
    ("limestone", "Limestone", "create:limestone", [(204, 198, 176), (218, 212, 192), (188, 182, 160)]),
    ("ochrum", "Ochrum", "create:ochrum", [(196, 160, 90), (212, 178, 108), (176, 140, 74)]),
    ("scorchia", "Scorchia", "create:scorchia", [(60, 56, 54), (74, 68, 64), (48, 46, 44)]),
    ("scoria", "Scoria", "create:scoria", [(110, 80, 64), (126, 94, 76), (94, 68, 54)]),
    ("veridium", "Veridium", "create:veridium", [(60, 120, 96), (76, 138, 112), (48, 100, 80)]),
]

WITH_SLABS = False

rng = random.Random(11)


def shade(c, k):
    return tuple(max(0, min(255, int(v * k))) for v in c)


def base(p):
    img = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            img.putpixel((x, y), rng.choice([p[0], p[0], p[1], p[2]]))
    return img


def hline(img, y, c, x0=0, x1=16):
    for x in range(x0, x1):
        img.putpixel((x, y), c)


def vline(img, x, c, y0=0, y1=16):
    for y in range(y0, y1):
        img.putpixel((x, y), c)


def cut(p):
    """Four big tiles."""
    img = base(p)
    d = shade(p[2], 0.8)
    for v in (0, 8):
        hline(img, v, d)
        vline(img, v, d)
    for v in (1, 9):
        hline(img, v, p[1])
        vline(img, v, p[1])
    return img


def polished(p):
    """One smooth tile with a border."""
    img = Image.new("RGBA", (16, 16), p[0] + (255,))
    for y in range(2, 14):
        for x in range(2, 14):
            if rng.random() < 0.15:
                img.putpixel((x, y), p[1])
    d = shade(p[2], 0.8)
    hline(img, 0, d)
    vline(img, 0, d)
    hline(img, 15, d)
    vline(img, 15, d)
    hline(img, 1, p[1], 1, 15)
    vline(img, 1, p[1], 1, 15)
    return img


def bricks(p, h):
    """Bricks `h` high, every other row shifted by half."""
    img = base(p)
    d = shade(p[2], 0.75)
    w = h * 2
    for row in range(0, 16, h):
        hline(img, row, d)
        off = (w // 2) if (row // h) % 2 else 0
        for x in range(off, 16 + w, w):
            if x < 16:
                vline(img, x % 16, d, row, min(16, row + h))
    return img


def layered(p):
    """Layers of stone on the sides."""
    img = base(p)
    d = shade(p[2], 0.8)
    for y in (0, 5, 10, 15):
        hline(img, y, d)
    for y in (1, 6, 11):
        hline(img, y, p[1])
    return img


def pillar_side(p):
    img = base(p)
    d = shade(p[2], 0.8)
    for x in (0, 15):
        vline(img, x, d)
    for x in (1, 14):
        vline(img, x, p[1])
    hline(img, 0, d)
    hline(img, 15, d)
    return img


def ring_top(p):
    img = polished(p)
    d = shade(p[2], 0.8)
    for x in range(4, 12):
        img.putpixel((x, 4), d)
        img.putpixel((x, 11), d)
        img.putpixel((4, x), d)
        img.putpixel((11, x), d)
    return img


def title(s):
    return " ".join(w[:1].upper() + w[1:] for w in s.split("_"))


def main():
    os.makedirs(ASSETS, exist_ok=True)
    blocks = []  # (id, name, side, top, slab)
    recipes = []  # (kind, name, input, output, count)
    for stone, name, source, p in STONES:
        pics = {
            f"cut_{stone}": cut(p),
            f"polished_cut_{stone}": polished(p),
            f"cut_{stone}_bricks": bricks(p, 4),
            f"small_{stone}_bricks": bricks(p, 2),
            f"layered_{stone}": layered(p),
            f"layered_{stone}_top": polished(p),
            f"{stone}_pillar": pillar_side(p),
            f"{stone}_pillar_top": ring_top(p),
        }
        for k, img in pics.items():
            img.save(os.path.join(ASSETS, k + ".png"))
        variants = [
            (f"cut_{stone}", f"Cut {name}", f"cut_{stone}", f"cut_{stone}", f"cut_{stone}_slab", f"Cut {name} Slab"),
            (f"polished_cut_{stone}", f"Polished Cut {name}", f"polished_cut_{stone}", f"polished_cut_{stone}", f"polished_cut_{stone}_slab", f"Polished Cut {name} Slab"),
            (f"cut_{stone}_bricks", f"Cut {name} Bricks", f"cut_{stone}_bricks", f"cut_{stone}_bricks", f"cut_{stone}_brick_slab", f"Cut {name} Brick Slab"),
            (f"small_{stone}_bricks", f"Small {name} Bricks", f"small_{stone}_bricks", f"small_{stone}_bricks", f"small_{stone}_brick_slab", f"Small {name} Brick Slab"),
            (f"layered_{stone}", f"Layered {name}", f"layered_{stone}", f"layered_{stone}_top", None, None),
            (f"{stone}_pillar", f"{name} Pillar", f"{stone}_pillar", f"{stone}_pillar_top", None, None),
        ]
        for vid, vname, side, top, slab, slab_name in variants:
            blocks.append((vid, vname, side, top, False))
            recipes.append(("cut", f"{vid}_from_{stone}_stonecutting", source, f"create:{vid}", 1))
            # Flint has room for only 30 slab-shaped plugin block states, which Create's own
            # parts need: the palette slabs wait for more room (and stairs and walls for shapes).
            if slab and WITH_SLABS:
                blocks.append((slab, slab_name, side, top, True))
                recipes.append(("cut", f"{slab}_from_{stone}_stonecutting", source, f"create:{slab}", 2))
                recipes.append(("slab", slab, f"create:{vid}", f"create:{slab}", 6))

    out = [
        "//! Create's stone palettes, written by `tools/gen_palette.py`: do not edit by hand.",
        "",
        "macro_rules! pal {",
        "    ($name:literal) => {",
        '        include_bytes!(concat!("../assets/palette/", $name, ".png")) as &\'static [u8]',
        "    };",
        "}",
        "",
        "/// A palette block: id, name, side and top pictures, and whether it is a slab.",
        "pub const BLOCKS: &[(&str, &str, &[u8], &[u8], bool)] = &[",
    ]
    for vid, vname, side, top, slab in blocks:
        out.append(f'    ("{vid}", "{vname}", pal!("{side}"), pal!("{top}"), {str(slab).lower()}),')
    out.append("];")
    out.append("")
    out.append("/// Stonecutter recipes: name, the stone, what it becomes, how many.")
    out.append("pub const CUTTING: &[(&str, &str, &str, u8)] = &[")
    for kind, name, inp, outp, n in recipes:
        if kind == "cut":
            out.append(f'    ("{name}", "{inp}", "{outp}", {n}),')
    out.append("];")
    out.append("")
    out.append("/// Slabs at the crafting table: name, the block (three in a row), the slab (six).")
    out.append("pub const SLABS: &[(&str, &str, &str)] = &[")
    for kind, name, inp, outp, n in recipes:
        if kind == "slab":
            out.append(f'    ("{name}", "{inp}", "{outp}"),')
    out.append("];")
    with open(os.path.join(ROOT, "src", "palette.rs"), "w") as f:
        f.write("\n".join(out) + "\n")
    print(len(blocks), "blocks,", len(recipes), "recipes")


if __name__ == "__main__":
    main()
