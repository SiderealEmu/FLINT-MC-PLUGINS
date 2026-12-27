#!/usr/bin/env python3
"""Draws the skills plugin's 16x16 tonic bottles into plugins/skills/assets/. All original art.

    python3 tools/gen_skills_textures.py plugins/skills/assets
"""

import os
import sys

from PIL import Image

OUT = sys.argv[1] if len(sys.argv) > 1 else "plugins/skills/assets"

# A round flask: O outline, G glass, L light on the glass, C cork, c cork's shade,
# 1 liquid, 2 its shade, 3 its light.
FLASK = """
................
......CCc.......
......CCc.......
.....OOOOO......
......OGO.......
......OGO.......
.....OGLGO......
....OGLGGGO.....
...OGLGGGGGO....
...O3311111O....
..O331111112O...
..O311111122O...
..O111111122O...
...O1111122O....
....OO222OO.....
......OOO.......
""".strip().split("\n")

TONICS = {
    "haste_tonic": (240, 190, 50),
    "satiety_tonic": (214, 120, 40),
    "shielding_tonic": (236, 226, 210),
    "dolphin_tonic": (110, 170, 200),
    "vigor_tonic": (214, 50, 70),
    "luck_tonic": (70, 180, 70),
    "stoneskin_tonic": (120, 112, 130),
    "tide_tonic": (40, 190, 180),
}


def shade(c, f):
    return tuple(max(0, min(255, int(v * f))) for v in c) + (255,)


os.makedirs(OUT, exist_ok=True)
for name, color in TONICS.items():
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    paint = {
        "O": (58, 62, 84, 255),
        "G": (186, 204, 226, 120),
        "L": (240, 248, 255, 200),
        "C": (168, 122, 74, 255),
        "c": (122, 84, 48, 255),
        "1": shade(color, 1.0),
        "2": shade(color, 0.72),
        "3": shade(color, 1.3),
    }
    for y, row in enumerate(FLASK):
        for x, ch in enumerate(row):
            if ch in paint:
                img.putpixel((x, y), paint[ch])
    img.save(os.path.join(OUT, name + ".png"))
