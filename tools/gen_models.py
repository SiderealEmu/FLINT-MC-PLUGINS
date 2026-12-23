"""Draws the Create port's own models of turning parts (shapes and pictures of our own;
Create's assets are All Rights Reserved) into create/assets/models/.

Every model turns round its y axis (bottom to top) and is posed for x or z.
Run: python3 tools/gen_models.py
"""
import json
import math
import os
import random

from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "create", "assets", "models")
FACES = ("north", "south", "east", "west", "up", "down")


def box(frm, to, tex, rot=None):
    sizes = [to[i] - frm[i] for i in range(3)]
    uv = {
        "north": (sizes[0], sizes[1]), "south": (sizes[0], sizes[1]),
        "east": (sizes[2], sizes[1]), "west": (sizes[2], sizes[1]),
        "up": (sizes[0], sizes[2]), "down": (sizes[0], sizes[2]),
    }
    e = {"from": [round(v, 3) for v in frm], "to": [round(v, 3) for v in to],
         "faces": {f: {"uv": [0, 0, round(min(16, uv[f][0]), 3), round(min(16, uv[f][1]), 3)], "texture": f"#{tex}"} for f in FACES}}
    if rot:
        e["rotation"] = {"origin": [8, 8, 8], "axis": "y", "angle": rot}
    return e


def axle(ends=(0, 16)):
    return box([6, ends[0], 6], [10, ends[1], 10], "axle")


def cog(radius, thick, teeth_angles, tooth_w, hub):
    """A wheel round y: a disc (two crossed squares), teeth as bars through the middle."""
    els = [axle()]
    lo, hi = 8 - thick / 2, 8 + thick / 2
    r = radius - 1.5
    for a in (0, 45):
        els.append(box([8 - r * 0.92, lo + 0.2, 8 - r * 0.38], [8 + r * 0.92, hi - 0.2, 8 + r * 0.38], "wheel", a or None))
        els.append(box([8 - r * 0.38, lo + 0.2, 8 - r * 0.92], [8 + r * 0.38, hi - 0.2, 8 + r * 0.92], "wheel", a or None))
    for a in teeth_angles:
        if abs(a) <= 45:
            els.append(box([8 - radius, lo, 8 - tooth_w / 2], [8 + radius, hi, 8 + tooth_w / 2], "tooth", a or None))
        else:
            b = a - 90 if a > 0 else a + 90
            els.append(box([8 - tooth_w / 2, lo, 8 - radius], [8 + tooth_w / 2, hi, 8 + radius], "tooth", b or None))
    els.append(box([8 - hub, lo - 0.5, 8 - hub], [8 + hub, hi + 0.5, 8 + hub], "hub"))
    return els


def blank():
    return [box([7.9, 7.9, 7.9], [8.1, 8.1, 8.1], "clear")]


MODELS = {
    "shaft": ("A shaft: an axle along y.", [axle()]),
    "cogwheel": ("A cogwheel: an axle, a wheel and eight teeth round y.", cog(7.5, 4, [0, 45, -45, 90], 2.2, 2.5)),
    "large_cogwheel": ("A large cogwheel: an axle, a wide wheel and sixteen teeth round y.", cog(14.5, 4, [0, 22.5, 45, -22.5, -45, 90, 67.5, 112.5], 2.4, 3)),
    "blank": ("Nothing to see: what a part's block shows while its turning model stands in it.", blank()),
}


def picture(name, base, spread, seed, stripes=None):
    rnd = random.Random(seed)
    img = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            n = rnd.randint(-spread, spread)
            c = [max(0, min(255, v + n)) for v in base]
            if stripes and stripes(x, y):
                c = [max(0, v - 28) for v in c]
            img.putpixel((x, y), (*c, 255))
    img.save(os.path.join(OUT, f"{name}.png"))


def main():
    os.makedirs(OUT, exist_ok=True)
    for name, (credit, els) in MODELS.items():
        with open(os.path.join(OUT, f"{name}.json"), "w") as f:
            json.dump({"credit": f"Create port (Flint): {credit}", "elements": els}, f, indent=1)
    picture("axle", (150, 152, 158), 8, 1, lambda x, y: y % 4 == 0)
    picture("wheel", (122, 88, 52), 10, 2, lambda x, y: x % 5 == 0)
    picture("tooth", (148, 108, 64), 8, 3, lambda x, y: y in (0, 15) or x in (0, 15))
    picture("hub", (96, 98, 104), 6, 4, lambda x, y: (x + y) % 6 == 0)
    Image.new("RGBA", (16, 16), (0, 0, 0, 0)).save(os.path.join(OUT, "clear.png"))


if __name__ == "__main__":
    main()
