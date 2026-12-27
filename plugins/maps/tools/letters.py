#!/usr/bin/env python3
"""Makes assets/letters.bin, the letters on the full map, from those of the panels:

    python3 plugins/maps/tools/letters.py

They are the public domain X11 font "5x7" (see tools/gen_panels.py). For each of the 224
characters from the space on: how wide it is, then 11 rows of 8 bits, the leftmost the highest.
"""

import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
JAVA = os.path.join(HERE, "..", "..", "..", "shared", "panels", "assets", "java")
ROWS = 11

img = Image.open(os.path.join(JAVA, "small.png")).convert("RGBA").split()[3].load()
widths = open(os.path.join(JAVA, "small.bin"), "rb").read()
out = bytearray()
for n, wide in enumerate(widths):
    x0, y0 = n % 16 * 8, n // 16 * 24
    out.append(wide)
    out.extend(sum((img[x0 + x, y0 + y] > 127) << (7 - x) for x in range(8)) for y in range(ROWS))
with open(os.path.join(HERE, "..", "assets", "letters.bin"), "wb") as f:
    f.write(out)
