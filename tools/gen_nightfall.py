#!/usr/bin/env python3
"""Draws Nightfall's moons: `red_moon.png` for Java, which stands in for the new moon there, and `moons.png`, the sheet of
eight that Bedrock has, with the red one in the place of the new moon. All of it is drawn here, nothing is the game's.

    python3 tools/gen_nightfall.py        (needs Pillow)
"""
import os
import random

from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../plugins/nightfall/assets")
SIDE = 32
# Dark to light.
GREY = [(70, 78, 96), (112, 122, 146), (158, 168, 194), (190, 200, 224), (214, 225, 250)]
RED = [(92, 10, 10), (138, 20, 16), (184, 36, 24), (216, 58, 34), (244, 98, 56)]


def moon(size, ramp, glow, reach, seed, lit=lambda x, y: 1.0):
    """A square moon with seas, in a glow. `lit`: how much of the sun falls on a spot, from 0 to 1, by its place from -1 to 1."""
    r = random.Random(seed)
    im = Image.new("RGB", (SIDE, SIDE))
    from_, to = (SIDE - size) // 2, (SIDE + size) // 2
    seas = [(r.uniform(from_, to), r.uniform(from_, to), r.uniform(size * 0.12, size * 0.24)) for _ in range(4)]
    for y in range(SIDE):
        for x in range(SIDE):
            dx, dy = max(from_ - x, x - to + 1, 0), max(from_ - y, y - to + 1, 0)
            far = (dx * dx + dy * dy) ** .5
            if far == 0:
                tone = 3.2 + r.uniform(-.9, .9) - (x + y - 2 * from_) / size * .9
                tone -= sum(1.5 for a, b, s in seas if (x - a) ** 2 + (y - b) ** 2 < s * s)
                share = lit((x + .5 - SIDE / 2) / (size / 2), (y + .5 - SIDE / 2) / (size / 2))
                c = ramp[max(0, min(4, round(tone)))]
                im.putpixel((x, y), tuple(round(v * share + g * (1 - share)) for v, g in zip(c, glow)))
            else:
                k = max(0.0, 1 - far / reach) ** 1.8
                im.putpixel((x, y), tuple(round(v * k) for v in glow))
    return im


def phase(n):
    """How the light falls on day n of eight: full, then less from the right, none, and more from the right again."""
    edge = {0: 9, 1: .45, 2: 0, 3: -.5, 5: .5, 6: 0, 7: -.45}[n]

    def lit(x, y):
        bend = edge * (1 - y * y * .5) if abs(edge) < 1 else edge
        on = bend - x if n < 4 else x - bend
        return max(0.0, min(1.0, on * 4 + .5))
    return lit


red = moon(12, RED, (86, 12, 8), 11, 5)
red.save(f"{OUT}/red_moon.png")
sheet = Image.new("RGB", (4 * SIDE, 2 * SIDE))
for n in range(8):
    sheet.paste(red if n == 4 else moon(8, GREY, (14, 20, 36), 12, 3, phase(n)), (n % 4 * SIDE, n // 4 * SIDE))
sheet.save(f"{OUT}/moons.png")
