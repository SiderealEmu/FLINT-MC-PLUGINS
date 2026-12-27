#!/usr/bin/env python3
"""Draws the foam on the crests of Groundswell's high waves: three pictures of 16 by 16, from a few flecks to
nearly closed, and the models that lay them on the water. (Needs Pillow.)

    python3 tools/gen_foam.py
"""
import json, os, random
from PIL import Image

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../plugins/groundswell/assets")
WHITE, PALE, GRAY = (255, 255, 255, 255), (240, 245, 247, 255), (222, 231, 235, 255)


def field(rng, streaks):
    """A bumpy field that goes on over the edges, longer from north to south, as crests lie."""
    out = [[0.0] * 16 for _ in range(16)]
    for _ in range(streaks):
        x, z, long, wide = rng.randrange(16), rng.randrange(16), rng.uniform(2.0, 4.5), rng.uniform(1.0, 1.9)
        for j in range(16):
            for i in range(16):
                dx, dz = min((i - x) % 16, (x - i) % 16), min((j - z) % 16, (z - j) % 16)
                out[j][i] = max(out[j][i], 1.0 - ((dx / wide) ** 2 + (dz / long) ** 2) ** 0.5 + rng.uniform(-0.18, 0.18))
    return out


for name, streaks, seed in [("flecks", 4, 3), ("foam", 9, 5), ("cap", 20, 8)]:
    f = field(random.Random(seed), streaks)
    im = Image.new("RGBA", (16, 16), (255, 255, 255, 0))
    for j in range(16):
        for i in range(16):
            # (The first is clear in all of them: see below.)
            if f[j][i] > 0.12 and i + j > 0:
                im.putpixel((i, j), WHITE if f[j][i] > 0.6 else PALE if f[j][i] > 0.3 else GRAY)
    im.save(os.path.join(HERE, name + ".png"))

# It lies in the block over the water: over a whole block of it, or over a half one.
for name, y in [("over_whole", 0.2), ("over_half", -8.3)]:
    top = {"uv": [0, 0, 16, 16], "texture": "#foam"}
    parts = [{"from": [0, y, 0], "to": [16, y + 0.1, 16], "faces": {"up": top, "down": top}}]
    # (Bedrock wants a part of a model in its own block, a pixel high: a box of which nothing is seen.)
    parts.append({"from": [7.9, 0, 7.9], "to": [8, 1, 8], "faces": {"up": {"uv": [0.2, 0.2, 0.8, 0.8], "texture": "#foam"}}})
    json.dump({"textures": {"particle": "#foam"}, "elements": parts}, open(os.path.join(HERE, name + ".json"), "w"))
