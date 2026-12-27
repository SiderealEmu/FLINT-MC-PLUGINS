#!/usr/bin/env python3
"""Makes the letters of Biome Titles (plugins/biometitles/assets): python3 tools/gen_title_font.py <6x10-ISO8859-1.pcf.gz>

The letters are those of the X11 font "6x10" (package xfonts-base; "Public domain font. Share
and enjoy."), each as wide as what is drawn of it.

Java draws the line below a title at a fixed place, and only lets a font lift a letter as far as
the letter is tall. So every letter is a tall cell with the letter at its top and nothing below.
"""

import gzip
import io
import os
import sys

from PIL import Image, PcfFontFile

ABOVE = 8  # rows above the foot of the letters
FIRST, LAST = 0x20, 0xFF
out = os.path.join(os.path.dirname(__file__), "..", "plugins", "biometitles", "assets")
font = PcfFontFile.PcfFontFile(io.BytesIO(gzip.open(sys.argv[1]).read()), "latin-1")
widths = bytearray()
letters = {}
for c in range(FIRST, LAST + 1):
    g = font.glyph[c]
    box = g and g[3].convert("L").getbbox()
    if not box:
        widths.append(0)
        continue
    picture = g[3].convert("L")
    widths.append(box[2] - box[0])
    letters[c] = (picture.crop((box[0], 0, box[2], picture.height)), ABOVE + g[1][1])

for name, tall in [("name", 52), ("line", 80)]:
    sheet = Image.new("RGBA", (16 * 8, (LAST + 1 - FIRST) // 16 * tall))
    for c, (picture, down) in letters.items():
        n = c - FIRST
        sheet.paste((255, 255, 255, 255), (n % 16 * 8, n // 16 * tall + down), picture)
    sheet.save(os.path.join(out, name + ".png"))
with open(os.path.join(out, "widths.bin"), "wb") as f:
    f.write(widths)
