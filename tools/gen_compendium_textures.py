#!/usr/bin/env python3
"""Draws the Compendium's 16x16 picture, this project's own: a green book with a lens on it.

    python3 tools/gen_compendium_textures.py plugins/compendium/assets
"""

import os
import sys

from PIL import Image

OUT = sys.argv[1] if len(sys.argv) > 1 else "plugins/compendium/assets"
COLOURS = {
    "k": (24, 38, 34), "d": (30, 84, 70), "g": (44, 122, 98), "l": (76, 164, 130),
    "p": (238, 228, 200), "q": (200, 186, 150), "o": (222, 168, 62), "O": (158, 108, 34),
    "w": (206, 240, 246), "b": (128, 196, 216),
}
ROWS = """
................
..kkkkkkkkkkk...
.kdlllllllllgk..
.kdlggggggggdk..
.kdgggoooggggk..
.kdggowwbogggk..
.kdggowbboggdk..
.kdggobbboggdk..
.kdgggoooOggdk..
.kdggggggOOgdk..
.kdgggggggOOdk..
.kdggggggggddk..
.kkdddddddddkk..
.kpppppppppqk...
.kqqqqqqqqqqkk..
..kkkkkkkkkkk...
""".split()

img = Image.new("RGBA", (16, 16))
for y, row in enumerate(ROWS):
    for x, c in enumerate(row):
        if c != ".":
            img.putpixel((x, y), COLOURS[c] + (255,))
img.save(os.path.join(OUT, "compendium.png"))
