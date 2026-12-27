#!/usr/bin/env python3
"""Draws the gravestones: their pictures and models, and the icon on the locator bar. All of it is original.

    python3 plugins/gravestones/tools/gen_assets.py
"""
import json
import os
import random

from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets")
os.makedirs(OUT, exist_ok=True)

# style: (light, base, dark, crack) of the stone, the same of the earth before it, its shape, what grows on it
STYLES = {
    "stone": (((150, 150, 152), (128, 128, 130), (108, 108, 111), (74, 74, 78)), ((122, 88, 60), (104, 74, 50), (86, 60, 40)), "round", None),
    "mossy": (((138, 146, 130), (118, 126, 112), (98, 106, 92), (64, 72, 58)), ((104, 84, 54), (88, 70, 44), (72, 56, 36)), "round", (92, 124, 56)),
    "sand": (((232, 218, 170), (218, 202, 152), (200, 182, 130), (150, 130, 84)), ((226, 212, 164), (212, 196, 146), (196, 178, 126)), "round", None),
    "deepslate": (((98, 98, 104), (80, 80, 86), (64, 64, 70), (38, 38, 44)), ((92, 88, 86), (76, 72, 72), (62, 58, 60)), "cross", None),
    "nether": (((74, 64, 76), (56, 48, 58), (42, 35, 44), (206, 92, 34)), ((92, 70, 56), (76, 57, 46), (60, 44, 36)), "pointed", None),
    "end": (((238, 240, 192), (224, 228, 170), (204, 208, 146), (128, 74, 156)), ((226, 230, 174), (210, 214, 156), (190, 194, 136)), "obelisk", None),
}


def grain(colors, seed):
    """Patches of three shades, not single dots, so that it reads as stone and not as noise."""
    rng = random.Random(seed)
    img = Image.new("RGBA", (16, 16), colors[1] + (255,))
    for _ in range(26):
        c, w, h = rng.choice((colors[0], colors[2])), rng.randint(1, 4), rng.randint(1, 2)
        x, y = rng.randrange(16), rng.randrange(16)
        for i in range(w):
            for j in range(h):
                img.putpixel(((x + i) % 16, (y + j) % 16), c + (255,))
    return img


def grow(img, green, seed, low):
    rng = random.Random(seed)
    for x in range(16):
        for y in list(range(16 - rng.randint(1, low), 16)) + ([0, 1][: rng.randint(0, 2)] if low > 3 else []):
            d = rng.randint(-14, 14)
            img.putpixel((x, y), tuple(max(0, min(255, v + d)) for v in green) + (255,))


# What is carved into the front, by pixels of the block's own place (left to right as one looks at it, from the top).
CARVED = {
    "round": ["", "", "       ##", "       ##", "     ######", "       ##", "       ##", "       ##", "", "", "    ########", "", "     ######", "", "", ""],
    "cross": ["", "", "", "       ##", "", "    ########", "", "", "       ##", "", "       ##", "", "", "", "", ""],
    "pointed": ["", "", "       ##", "      #  #", "       ##", "", "     # ## #", "", "    ########", "", "     ######", "", "", "", "", ""],
    "obelisk": ["", "", "", "", "       ##", "      #  #", "       ##", "", "      ####", "", "      ####", "", "", "", "", ""],
}
SHAPES = {
    "round": [((3, 0, 1), (13, 1.5, 9), "earth"), ((4, 1.5, 2), (12, 2.5, 8), "earth"), ((2, 0, 9), (14, 2, 15), "side"), ((3, 2, 10.5), (13, 12, 13.5), "front"), ((4, 12, 10.5), (12, 14, 13.5), "front"), ((5.5, 14, 10.5), (10.5, 15, 13.5), "front")],
    "cross": [((3, 0, 1), (13, 1.5, 9), "earth"), ((4, 1.5, 2), (12, 2.5, 8), "earth"), ((3, 0, 9.5), (13, 2, 14.5), "side"), ((6.5, 2, 11), (9.5, 16, 13), "front"), ((3, 9, 11), (6.5, 12, 13), "front"), ((9.5, 9, 11), (13, 12, 13), "front")],
    "pointed": [((3, 0, 1), (13, 1.5, 9), "earth"), ((4, 1.5, 2), (12, 2.5, 8), "earth"), ((2, 0, 9), (14, 2, 15), "side"), ((3, 2, 10.5), (13, 10, 13.5), "front"), ((4, 10, 10.5), (12, 12, 13.5), "front"), ((5.5, 12, 10.5), (10.5, 14, 13.5), "front"), ((7, 14, 10.5), (9, 16, 13.5), "front")],
    "obelisk": [((3, 0, 1), (13, 1.5, 8), "earth"), ((4, 0, 8), (12, 3, 16), "side"), ((5, 3, 9), (11, 12, 15), "front"), ((6, 12, 10), (10, 15, 14), "front"), ((7, 15, 11), (9, 16, 13), "side")],
}


def faces(a, b, key):
    """Each side shows the part of its picture that lies there, so one pixel is a sixteenth of a block everywhere."""
    (x0, y0, z0), (x1, y1, z1) = a, b
    side = "side" if key == "front" else key
    uv = {
        "north": [16 - x1, 16 - y1, 16 - x0, 16 - y0], "south": [x0, 16 - y1, x1, 16 - y0],
        "west": [z0, 16 - y1, z1, 16 - y0], "east": [16 - z1, 16 - y1, 16 - z0, 16 - y0],
        "up": [x0, z0, x1, z1], "down": [x0, 16 - z1, x1, 16 - z0],
    }
    return {f: {"texture": "#" + (key if f == "north" else side), "uv": v} for f, v in uv.items()}


for shape, boxes in SHAPES.items():
    model = {"credit": "Original, made by gravestones/tools/gen_assets.py", "elements": [{"from": list(a), "to": list(b), "faces": faces(a, b, k)} for a, b, k in boxes]}
    json.dump(model, open(os.path.join(OUT, shape + ".json"), "w"), separators=(",", ":"))

for n, (style, (stone, earth, shape, green)) in enumerate(STYLES.items()):
    side = grain(stone, 10 * n + 1)
    front = grain(stone, 10 * n + 2)
    for y, row in enumerate(CARVED[shape]):
        for x, c in enumerate(row):
            if c == "#":
                front.putpixel((x, y), stone[3] + (255,))
                # The lower rim of a cut catches the light.
                if y < 15 and CARVED[shape][y + 1][x : x + 1] != "#":
                    front.putpixel((x, y + 1), stone[0] + (255,))
    ground = grain(earth, 10 * n + 3)
    if green:
        grow(side, green, 5, 5)
        grow(front, green, 6, 5)
        grow(ground, green, 7, 3)
    side.save(os.path.join(OUT, style + "_side.png"))
    front.save(os.path.join(OUT, style + "_front.png"))
    ground.save(os.path.join(OUT, style + "_earth.png"))

# (9 by 9, which is how large the bar shows it.)
ICON = ["..#####..", ".#ooooo#.", "#oo###oo#", "#ooooooo#", "#o#####o#", "#ooooooo#", "#oo###oo#", "#ooooooo#", "#########"]
icon = Image.new("RGBA", (18, 18))
for y in range(18):
    for x in range(18):
        c = ICON[y // 2][x // 2]
        if c != ".":
            icon.putpixel((x, y), (36, 38, 44, 255) if c == "#" else (196, 214, 222, 255))
icon.save(os.path.join(OUT, "icon.png"))
