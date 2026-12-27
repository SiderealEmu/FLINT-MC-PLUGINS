#!/usr/bin/env python3
"""Draws the Waystones plugin's pictures and models, and lists them in src/assets.rs.

All of it is original: nothing comes from the Waystones mod, whose code and art are All
Rights Reserved. Run it again after changing a picture:

    python3 plugins/waystones/tools/gen_assets.py
"""
import json
import math
import os
import random

from PIL import Image

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(HERE, "assets")
os.makedirs(OUT, exist_ok=True)
NAMES = []

# name -> (light, base, dark, mortar, glyph colour)
STYLES = {
    "stone": ((142, 142, 142), (122, 122, 122), (100, 100, 100), (78, 78, 78), (96, 226, 236)),
    "mossy": ((126, 138, 112), (110, 122, 98), (84, 104, 62), (62, 76, 48), (150, 240, 130)),
    "sandstone": ((228, 214, 164), (216, 200, 148), (196, 178, 122), (168, 148, 96), (40, 170, 190)),
    "deepslate": ((88, 88, 94), (74, 74, 80), (58, 58, 64), (40, 40, 46), (110, 210, 255)),
    "blackstone": ((66, 58, 66), (52, 46, 54), (40, 34, 42), (24, 20, 26), (255, 176, 60)),
    "end": ((232, 238, 178), (220, 226, 162), (200, 206, 140), (164, 170, 108), (186, 80, 236)),
    "nether": ((84, 40, 46), (66, 30, 36), (50, 20, 26), (30, 10, 14), (255, 110, 40)),
    "purpur": ((186, 142, 186), (170, 124, 170), (148, 104, 148), (118, 80, 118), (255, 236, 150)),
    "prismarine": ((122, 190, 172), (100, 168, 152), (78, 142, 130), (56, 108, 100), (220, 255, 250)),
    "mud": ((154, 118, 92), (138, 104, 80), (118, 86, 66), (90, 64, 48), (255, 220, 120)),
}
DYES = {
    "white": (236, 240, 240), "orange": (244, 128, 28), "magenta": (200, 76, 190), "light_blue": (62, 178, 220),
    "yellow": (250, 200, 50), "lime": (122, 190, 30), "pink": (240, 144, 172), "gray": (76, 82, 86),
    "light_gray": (158, 158, 150), "cyan": (22, 156, 156), "purple": (136, 48, 182), "blue": (60, 70, 176),
    "brown": (134, 86, 50), "green": (96, 126, 26), "red": (178, 46, 38), "black": (36, 36, 42),
}


def save(img, name):
    img.save(os.path.join(OUT, name + ".png"))
    NAMES.append(name)


def mix(a, b, t):
    return tuple(round(a[i] * (1 - t) + b[i] * t) for i in range(3))


def grain(pal, seed, w=16, h=16):
    rng = random.Random(seed)
    img = Image.new("RGBA", (w, h))
    for y in range(h):
        for x in range(w):
            img.putpixel((x, y), rng.choices(pal[:3], (2, 5, 2))[0] + (255,))
    return img


def put(img, x, y, c, a=255):
    if 0 <= x < img.width and 0 <= y < img.height:
        img.putpixel((x, y), tuple(c) + (a,))


def box(img, x0, y0, x1, y1, c):
    for y in range(y0, y1):
        for x in range(x0, x1):
            put(img, x, y, c)


def bevel(img, x0, y0, x1, y1, light, dark):
    for x in range(x0, x1):
        put(img, x, y0, light)
        put(img, x, y1 - 1, dark)
    for y in range(y0, y1):
        put(img, x0, y, light)
        put(img, x1 - 1, y, dark)


def glow(img, pts, color):
    """Lit marks, with a soft edge on the stone around them."""
    lit = set(pts)
    for (x, y) in lit:
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            q = (x + dx, y + dy)
            if q not in lit and 0 <= q[0] < 16 and 0 <= q[1] < 16:
                put(img, *q, mix(img.getpixel(q)[:3], color, 0.28))
    for (x, y) in lit:
        put(img, x, y, color if (x + y) % 3 else mix(color, (255, 255, 255), 0.45))


def art(rows):
    return [(x, y) for y, r in enumerate(rows) for x, c in enumerate(r) if c == "#"]


# A gate with a path through it: this plugin's own sign, on the head of every stone.
GATE = art([
    "", "", "", "      ####", "     #    #", "    #  ##  #", "    # #  # #", "    # #  # #",
    "    #  ##  #", "    #      #", "    #  ##  #", "    #  ##  #", "   ##  ##  ##", "", "", "",
])
FOOT = art(["", "       ##", "       ##", "", "       ##", "      #  #", "       ##", "", "", "", "", "", "", "", "", ""])


def stone_side(pal, seed):
    light, base, dark, mortar, lit = pal
    img = grain((light, base, dark), seed)
    # A stepped foot: a plinth of blocks and a shaft rising from it.
    for x in range(16):
        put(img, x, 9, light)
        put(img, x, 10, mix(base, light, 0.4))
        put(img, x, 15, mortar)
        put(img, x, 12, mortar)
    for x in (3, 8, 13):
        for y in (10, 11):
            put(img, x, y, mortar)
    for x in (0, 5, 10):
        for y in (13, 14):
            put(img, x, y, mortar)
    for y in range(9):
        put(img, 0, y, mortar)
        put(img, 1, y, light)
        put(img, 14, y, dark)
        put(img, 15, y, mortar)
    glow(img, FOOT, lit)
    return img


def stone_head(pal, seed):
    light, base, dark, mortar, lit = pal
    img = grain((light, base, dark), seed)
    bevel(img, 0, 0, 16, 16, mortar, mortar)
    for x in range(1, 15):
        put(img, x, 1, light)
        put(img, x, 14, dark)
    for y in range(1, 15):
        put(img, 1, y, light)
        put(img, 14, y, dark)
    glow(img, GATE, lit)
    return img


def cap(pal, seed, ring=True):
    light, base, dark, mortar, lit = pal
    img = grain((light, base, dark), seed)
    bevel(img, 0, 0, 16, 16, mortar, mortar)
    bevel(img, 1, 1, 15, 15, light, dark)
    if ring:
        pts = [(x, y) for y in range(16) for x in range(16) if 3.6 <= math.hypot(x - 7.5, y - 7.5) < 4.7]
        glow(img, pts, lit)
    return img


for i, (name, pal) in enumerate(STYLES.items()):
    save(stone_side(pal, 100 + i), f"{name}_foot")
    save(stone_head(pal, 200 + i), f"{name}_head")
    save(cap(pal, 300 + i), f"{name}_cap")

SMOOTH = ((172, 172, 176), (160, 160, 164), (146, 146, 150), (104, 104, 110))
RINGS = art([
    "", "", "", "    ####", "   #    #", "  #   ####", "  #  #  # #", "  # #   #  #", "  # #   #  #",
    "   #   #   #", "    ###    #", "     #    #", "      ####", "", "", "",
])
for i, (name, c) in enumerate(DYES.items()):
    lit = {"black": (70, 66, 86), "light_gray": (112, 114, 108)}.get(name, c)
    pal = SMOOTH + (lit,)
    foot = stone_side(pal, 400)
    for x in range(1, 15):
        put(foot, x, 7, lit)
        put(foot, x, 8, mix(lit, (0, 0, 0), 0.25))
    save(foot, f"share_{name}_foot")
    head = grain(SMOOTH[:3], 410)
    bevel(head, 0, 0, 16, 16, SMOOTH[3], SMOOTH[3])
    bevel(head, 1, 1, 15, 15, mix(lit, (255, 255, 255), 0.25), mix(lit, (0, 0, 0), 0.3))
    glow(head, RINGS, lit)
    save(head, f"share_{name}_head")
    save(cap(pal, 420), f"share_{name}_cap")

# Portstones: a squat block with an arrow going up out of it.
ARROW = art([
    "", "", "       ##", "      ####", "     ######", "    ## ## ##", "       ##", "       ##", "       ##",
    "", "    ########", "    #      #", "", "", "", "",
])
for name, c in [("plain", (96, 226, 236))] + list(DYES.items()):
    lit = {"black": (16, 16, 22), "gray": (48, 52, 58), "light_gray": (176, 178, 170)}.get(name, c)
    img = grain(((108, 108, 116), (96, 96, 104), (84, 84, 92)), 500)
    bevel(img, 0, 0, 16, 16, (56, 56, 64), (56, 56, 64))
    bevel(img, 1, 1, 15, 15, (134, 134, 142), (72, 72, 80))
    glow(img, ARROW, lit)
    save(img, f"port_{name}_side")
    save(cap(((108, 108, 116), (96, 96, 104), (84, 84, 92), (56, 56, 64), lit), 510), f"port_{name}_cap")

# The warp plate: stone brick with a sigil on top.
P = STYLES["stone"]
img = grain(P[:3], 600)
for x in range(16):
    for y in (3, 7, 11, 15):
        put(img, x, y, P[3])
for r, off in enumerate((3, 11, 3, 11)):
    for y in range(r * 4, r * 4 + 3):
        put(img, off, y, P[3])
save(img, "plate_side")
img = grain(P[:3], 601)
bevel(img, 0, 0, 16, 16, P[3], P[3])
violet = (190, 120, 250)
pts = [(x, y) for y in range(16) for x in range(16) if 5.2 <= math.hypot(x - 7.5, y - 7.5) < 6.2 or abs(abs(x - 7.5) + abs(y - 7.5) - 4) < 0.6]
glow(img, pts, violet)
box(img, 7, 7, 9, 9, (240, 220, 255))
save(img, "plate_top")

# ----- items -----


def blank():
    return Image.new("RGBA", (16, 16), (0, 0, 0, 0))


def draw(rows, colors):
    img = blank()
    for y, r in enumerate(rows):
        for x, c in enumerate(r):
            if c in colors:
                put(img, x, y, colors[c])
    return img


CRYSTAL_COLORS = {"o": (28, 74, 98), "l": (190, 250, 255), "m": (96, 214, 232), "d": (48, 150, 184)}
save(draw([
    "", "", "      oooo", "    oommmmoo", "   omllmmmmdo", "   omlmoomddo", "  omlmoddomddo", "  omlo d  omdo",
    "  ommo  d omdo", "  ommmoddomddo", "   ommmoomddo", "   ommmmmdddo", "    oomdddoo", "      oooo",
], CRYSTAL_COLORS), "warp_stone")
save(draw([
    "", "", "      m    l", "   l     d", "      l      m", "    d   m  d", "   m  lmm    ", "     mmlmdm  ", "    dmmmlmmd",
    "   mmlmmdmmlm", "  dmmmdmmmmmdd", "   dddddddddd",
], {"l": (246, 220, 255), "m": (190, 120, 250), "d": (120, 62, 180)}), "warp_dust")


def shard(l, m, d, o):
    return draw([
        "", "          oo", "         oloo", "        olmo", "       ollmo", "      olmmdo", "     olmmdo", "    ollmmdo",
        "    olmmdo", "   olmmddo", "   ommmdo", "   omddo", "    ooo",
    ], {"l": l, "m": m, "d": d, "o": o})


save(shard((150, 150, 158), (112, 112, 120), (82, 82, 90), (44, 44, 50)), "dormant_shard")
save(shard((246, 220, 255), (190, 120, 250), (130, 70, 196), (62, 26, 104)), "attuned_shard")


def scroll(seal, marks, trim=(206, 160, 54)):
    paper, shade, edge = (240, 226, 188), (218, 198, 150), (138, 108, 66)
    img = draw([
        "", "  eeeeeeeeeeee", " etttttttttttte", " esssssssssssse", "  eppppppppppe", "  eppppppppppe", "  eppppppppppe", "  eppppppppppe",
        "  eppppppppppe", "  eppppppppppe", "  eppppppppppe", "  essssssssse", " etttttttttttte", " esssssssssssse", "  eeeeeeeeeeee",
    ], {"e": edge, "t": trim, "s": shade, "p": paper})
    put(img, 12, 11, shade)
    put(img, 13, 11, edge)
    for x, y in art(marks):
        put(img, x, y, seal)
    return img


save(scroll((120, 100, 70), []), "blank_scroll")
save(scroll((40, 132, 190), ["", "", "", "", "      ###", "     #   #", "         #", "     # ##", "    ####", "     #", ""]), "return_scroll")
save(scroll((22, 150, 160), ["", "", "", "", "      ####", "     #    #", "     # ## #", "     # ## #", "     #    #", "     ##  ##", ""]), "warp_scroll")
save(scroll((178, 50, 44), ["", "", "", "", "       ##", "      ####", "     ######", "      ####", "       ##", "       ##", ""]), "bound_scroll")
save(scroll((140, 60, 200), ["", "", "", "", "      ####", "     ##  ##", "     # ## #", "     # ## #", "     ##  ##", "      ####", ""], (150, 90, 210)), "portal_scroll")

save(draw([
    "", "           ooo", "         oowlo", "        owwlo", "       owwllo", "      owwllo", "     owwllo", "     owllo",
    "    owllro", "    ollrro", "    oogo", "    og", "   gg", "  gg",
], {"o": (110, 118, 132), "w": (250, 252, 255), "l": (206, 216, 230), "r": (220, 80, 110), "g": (232, 186, 62)}), "tether_feather")
save(draw([
    "", "      gggg", "     g    g", "      gggg", "    oooooooo", "   ollllllldo", "   olmmcmmmdo", "   olmcccmmdo", "   olmmcmmmdo",
    "   olmmcmmmdo", "   olmmcmmmdo", "   olmmmmmmdo", "   odddddddo", "    oooooooo",
], {"g": (232, 186, 62), "o": (34, 34, 40), "l": (112, 112, 122), "m": (82, 82, 90), "d": (60, 60, 68), "c": (120, 230, 240)}), "memorial_charm")

# ----- models -----


def flat(c, seed=1):
    return grain((mix(c, (255, 255, 255), 0.45), c, mix(c, (0, 0, 0), 0.2)), seed)


def cube(a, b, key, rot=None):
    e = {"from": a, "to": b, "faces": {f: {"texture": "#" + key, "uv": [0, 0, 16, 16]} for f in ("north", "south", "east", "west", "up", "down")}}
    if rot:
        e["rotation"] = {"origin": [8, 8, 8], "axis": rot[0], "angle": rot[1]}
    return e


def model(name, elements):
    with open(os.path.join(OUT, name + ".json"), "w") as f:
        json.dump({"credit": "Original, made by waystones/tools/gen_assets.py", "elements": elements}, f, separators=(",", ":"))


# A floating crystal: two crossed prisms, narrow at both ends.
model("crystal", [
    cube([6, 4, 6], [10, 12, 10], "c"), cube([6, 4, 6], [10, 12, 10], "c", ("y", 45)),
    cube([7, 2, 7], [9, 14, 9], "c"),
])
save(flat((96, 226, 236)), "crystal_waystone")
for name, c in DYES.items():
    save(flat(c), f"crystal_{name}")
# A portal: a tall ring of motes round a bright pane.
ring = []
for k in range(12):
    a = math.tau * k / 12
    cx, cy = 8 + 11 * math.cos(a), 8 + 15 * math.sin(a)
    ring.append(cube([round(cx - 1.5, 2), round(cy - 1.5, 2), 6.5], [round(cx + 1.5, 2), round(cy + 1.5, 2), 9.5], "ring"))
for x0, x1, h in ((1, 15, 9), (3, 13, 12), (6, 10, 14)):
    ring.append(cube([x0, 8 - h, 7.5 + h / 100], [x1, 8 + h, 8.5 - h / 100], "pane"))
model("portal", ring)
save(flat((150, 80, 220), 2), "portal_ring")
save(flat((206, 160, 255), 3), "portal_pane")
model("memorial", [
    cube([3, 0, 6], [13, 2, 10], "stone"), cube([4, 2, 6.5], [12, 11, 9.5], "stone"), cube([5, 11, 7], [11, 13, 9], "stone"),
    cube([7, 5, 6], [9, 10, 6.5], "light"), cube([7, 5, 9.5], [9, 10, 10], "light"),
])
save(grain(STYLES["deepslate"][:3], 5), "memorial_stone")
save(flat((120, 230, 240), 6), "memorial_light")

with open(os.path.join(HERE, "src", "assets.rs"), "w") as f:
    f.write("//! Every picture by name. Written by tools/gen_assets.py: do not edit by hand.\n\n")
    f.write("pub fn png(name: &str) -> &'static [u8] {\n    match name {\n")
    for n in NAMES:
        f.write(f'        "{n}" => include_bytes!("../assets/{n}.png"),\n')
    f.write('        _ => panic!("no picture named {name}"),\n    }\n}\n')
# A sheet of everything, to look at.
sheet = Image.new("RGBA", (16 * 68, ((len(NAMES) + 15) // 16) * 68), (40, 44, 52, 255))
for i, n in enumerate(NAMES):
    im = Image.open(os.path.join(OUT, n + ".png")).convert("RGBA").resize((64, 64), 0)
    sheet.paste(im, ((i % 16) * 68 + 2, (i // 16) * 68 + 2), im)
sheet.save("/tmp/waystones_sheet.png")
print(len(NAMES), "pictures")
