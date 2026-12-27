#!/usr/bin/env python3
"""Create's stone palettes (`AllPaletteStoneTypes`, `AllPaletteBlockPatterns`): for each of
fourteen stones, cut, polished cut, cut bricks, small bricks, layered and pillar blocks, and
slabs of the first four. Draws their pictures into plugins/create/assets/palette/ and writes
plugins/create/src/palette.rs with the blocks and their recipes (stonecutting from the stone, and
three blocks to six slabs). Stairs and walls wait for block shapes Flint does not have yet.

    python3 tools/gen_palette.py plugins/create
"""

import os
import random
import sys

from PIL import Image

ROOT = sys.argv[1] if len(sys.argv) > 1 else "plugins/create"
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
# Stairs take 80 block states each and Flint holds 4096 for all plugins together: the
# palettes' 98 stairs alone would need 7840, so they wait.
WITH_STAIRS = False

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


# Windows: id, name, frame colour (light, dark), the planks or block around the glass.
WOODS = ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "bamboo", "crimson", "warped"]
WOOD_COLORS = {
    "oak": ((184, 148, 95), (120, 92, 56)), "spruce": ((130, 98, 60), (84, 60, 36)),
    "birch": ((214, 200, 140), (160, 146, 96)), "jungle": ((170, 122, 86), (112, 78, 52)),
    "acacia": ((176, 94, 54), (120, 60, 34)), "dark_oak": ((86, 60, 36), (52, 36, 20)),
    "mangrove": ((128, 54, 50), (82, 32, 30)), "cherry": ((226, 178, 170), (170, 120, 116)),
    "bamboo": ((210, 190, 90), (150, 132, 54)), "crimson": ((118, 54, 80), (74, 30, 50)),
    "warped": ((50, 130, 124), (30, 84, 80)),
}
IRON_WINDOWS = [
    ("ornate_iron", "Ornate Iron", "minecraft:iron_nugget", ((200, 200, 204), (110, 110, 116))),
    ("industrial_iron", "Industrial Iron", "create:industrial_iron_block", ((112, 112, 116), (70, 70, 74))),
    ("weathered_iron", "Weathered Iron", "create:weathered_iron_block", ((140, 120, 96), (90, 74, 58))),
]
GLASS = (200, 226, 236, 70)
GLASS_SHINE = (240, 250, 255, 140)


def glass_base():
    img = Image.new("RGBA", (16, 16), GLASS)
    for i in range(3, 7):
        img.putpixel((i, 9 - i), GLASS_SHINE)
        img.putpixel((i + 5, 14 - i), GLASS_SHINE)
    return img


def window(light, dark, ornate=False):
    img = glass_base()
    for i in range(16):
        for (x, y) in ((i, 0), (0, i), (i, 15), (15, i)):
            img.putpixel((x, y), dark)
        if 0 < i < 15:
            for (x, y) in ((i, 1), (1, i)):
                img.putpixel((x, y), light)
    for i in range(1, 15):
        img.putpixel((7, i), dark)
        img.putpixel((8, i), light)
    if ornate:
        for i in range(1, 15):
            img.putpixel((i, 7), dark)
    return img


def framed(kind):
    img = glass_base()
    edge = (180, 190, 194, 255)
    for i in range(16):
        if kind in ("framed", "horizontal", "tiled"):
            img.putpixel((i, 0), edge)
            img.putpixel((i, 15), edge)
        if kind in ("framed", "vertical", "tiled"):
            img.putpixel((0, i), edge)
            img.putpixel((15, i), edge)
        if kind == "tiled":
            img.putpixel((i, 7), edge)
            img.putpixel((7, i), edge)
    return img


def iron_block(light, dark):
    img = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            img.putpixel((x, y), rng.choice([light, light, dark]) if (x in (0, 15) or y in (0, 15)) else rng.choice([light, light, tuple((a + b) // 2 for a, b in zip(light, dark))]))
    for x in range(16):
        img.putpixel((x, 0), dark)
        img.putpixel((x, 15), dark)
    for (x, y) in ((3, 3), (12, 3), (3, 12), (12, 12)):
        img.putpixel((x, y), dark)
    return img


def windows(out):
    """Windows, framed glass and the two iron blocks: pictures, and lines for palette.rs."""
    rows = []
    for w in WOODS:
        light, dark = WOOD_COLORS[w]
        window(light, dark).save(os.path.join(ASSETS, f"{w}_window.png"))
        rows.append((f"{w}_window", title(w) + " Window", f"{w}_window", f"minecraft:{w}_planks" if w != "bamboo" else "minecraft:bamboo_planks"))
    for iid, name, frame, (light, dark) in IRON_WINDOWS:
        window(light, dark, iid == "ornate_iron").save(os.path.join(ASSETS, f"{iid}_window.png"))
        rows.append((f"{iid}_window", name + " Window", f"{iid}_window", frame))
    for kind, name in (("framed", "Framed Glass"), ("horizontal", "Horizontal Framed Glass"), ("vertical", "Vertical Framed Glass"), ("tiled", "Tiled Glass")):
        gid = "framed_glass" if kind == "framed" else ("tiled_glass" if kind == "tiled" else f"{kind}_framed_glass")
        framed(kind).save(os.path.join(ASSETS, gid + ".png"))
        rows.append((gid, name, gid, None))
    iron_block((112, 112, 116), (70, 70, 74)).save(os.path.join(ASSETS, "industrial_iron_block.png"))
    iron_block((140, 120, 96), (90, 74, 58)).save(os.path.join(ASSETS, "weathered_iron_block.png"))
    out.append("")
    out.append("/// See-through glass blocks: id, name, picture, and for windows what frames the glass")
    out.append("/// (`#` in ` # ` / `#X#`, two windows); framed glass is cut from glass.")
    out.append("pub const WINDOWS: &[(&str, &str, &[u8], Option<&str>)] = &[")
    for wid, name, pic, frame in rows:
        f = f'Some("{frame}")' if frame else "None"
        out.append(f'    ("{wid}", "{name}", pal!("{pic}"), {f}),')
    out.append("];")
    out.append("")
    out.append("/// Industrial and weathered iron blocks, cut from iron ingots (two each).")
    out.append("pub const IRON_BLOCKS: &[(&str, &str, &[u8])] = &[")
    out.append('    ("industrial_iron_block", "Industrial Iron Block", pal!("industrial_iron_block")),')
    out.append('    ("weathered_iron_block", "Weathered Iron Block", pal!("weathered_iron_block")),')
    out.append("];")


COPPER_STAGES = [
    ("", "", ((196, 110, 78), (150, 78, 54))),
    ("exposed_", "Exposed ", ((168, 124, 98), (124, 88, 68))),
    ("weathered_", "Weathered ", ((108, 152, 112), (78, 112, 82))),
    ("oxidized_", "Oxidized ", ((84, 170, 142), (58, 126, 104))),
]


def copper_pattern(kind, light, dark):
    img = Image.new("RGBA", (16, 16), light)
    mid = tuple((a + b) // 2 for a, b in zip(light, dark))
    for y in range(16):
        for x in range(16):
            if kind == "shingles":
                row = y // 4
                edge = y % 4 == 3 or (x + (row % 2) * 4) % 8 == 0
            else:
                edge = x % 8 == 7 or y % 8 == 7
            img.putpixel((x, y), dark if edge else rng.choice([light, light, mid]))
    return img


def copper(out):
    """Copper shingles and tiles in their four stages of weathering (waxed ones look the same)."""
    rows = []
    for prefix, words, (light, dark) in COPPER_STAGES:
        for kind, name in (("shingles", "Copper Shingles"), ("tiles", "Copper Tiles")):
            pic = f"{prefix}copper_{kind}"
            copper_pattern(kind, light, dark).save(os.path.join(ASSETS, pic + ".png"))
            rows.append((pic, words + name, pic))
            rows.append(("waxed_" + pic, "Waxed " + words + name, pic))
    out.append("")
    out.append("/// Copper shingles and tiles: id, name, picture. Each weathers to the next stage over")
    out.append("/// time unless waxed (`copper` module).")
    out.append("pub const COPPER: &[(&str, &str, &[u8])] = &[")
    for cid, name, pic in rows:
        out.append(f'    ("{cid}", "{name}", pal!("{pic}")),')
    out.append("];")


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
            blocks.append((vid, vname, side, top, "cube"))
            recipes.append(("cut", f"{vid}_from_{stone}_stonecutting", source, f"create:{vid}", 1))
            # Slabs and stairs as vanilla's (plugin API 0.51 `halves` and `stairs`); walls wait
            # for a wall shape.
            if slab and WITH_SLABS:
                stairs = slab[: -len("_slab")] + "_stairs"
                stairs_name = slab_name[: -len(" Slab")] + " Stairs"
                blocks.append((slab, slab_name, side, top, "slab"))
                recipes.append(("cut", f"{slab}_from_{stone}_stonecutting", source, f"create:{slab}", 2))
                recipes.append(("slab", slab, f"create:{vid}", f"create:{slab}", 6))
                if WITH_STAIRS:
                    blocks.append((stairs, stairs_name, side, top, "stairs"))
                    recipes.append(("cut", f"{stairs}_from_{stone}_stonecutting", source, f"create:{stairs}", 1))
                    recipes.append(("stairs", stairs, f"create:{vid}", f"create:{stairs}", 4))

    out = [
        "//! Create's stone palettes, written by `tools/gen_palette.py`: do not edit by hand.",
        "",
        "macro_rules! pal {",
        "    ($name:literal) => {",
        '        include_bytes!(concat!("../assets/palette/", $name, ".png")) as &\'static [u8]',
        "    };",
        "}",
        "",
        "/// A palette block: id, name, side and top pictures, and its shape (cube, slab, stairs).",
        "pub const BLOCKS: &[(&str, &str, &[u8], &[u8], &str)] = &[",
    ]
    for vid, vname, side, top, slab in blocks:
        out.append(f'    ("{vid}", "{vname}", pal!("{side}"), pal!("{top}"), "{slab}"),')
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
    out.append("")
    out.append("/// Stairs at the crafting table: name, the block (six as steps), the stairs (four).")
    out.append("pub const STAIRS: &[(&str, &str, &str)] = &[")
    for kind, name, inp, outp, n in recipes:
        if kind == "stairs":
            out.append(f'    ("{name}", "{inp}", "{outp}"),')
    out.append("];")
    windows(out)
    copper(out)
    with open(os.path.join(ROOT, "src", "palette.rs"), "w") as f:
        f.write("\n".join(out) + "\n")
    print(len(blocks), "blocks,", len(recipes), "recipes")


if __name__ == "__main__":
    main()
