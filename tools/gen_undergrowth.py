#!/usr/bin/env python3
"""Draws Undergrowth's pictures into plugins/undergrowth/assets: gen_undergrowth.py (needs Pillow).

All drawn here, blade by blade; nothing in them is Mojang's. Grey ones are coloured by the biome in the game. Those in
`moving/` are columns of leaning pictures, and `moving/steps.txt` says in which order they are shown, and which one stands
upright.
"""
import math
import random
from pathlib import Path

from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "plugins/undergrowth/assets"
STEPS = 40
GREY = (200, 200, 200)
GOLD = [(232, 201, 110), (206, 164, 78), (170, 128, 58)]
PURPLE = [(190, 140, 214), (152, 98, 186), (116, 72, 150)]
SILVER = [(232, 236, 226), (204, 212, 206), (170, 182, 176)]


def blades(seed, count, low, high, colour, side=16, lean=3.0, heads=None, often=0.0):
    """Blades of grass, 16 pixels wide and up to `side` high, with their roots in the last row."""
    r = random.Random(seed)
    out = Image.new("RGBA", (side, side))
    all_ = [((i + r.random()) * 16 / count, r.uniform(low, high), r.uniform(-lean, lean)) for i in range(count)]
    for x0, h, l in sorted(all_, key=lambda b: -b[1]):
        tone, h, tip = r.choice([0.8, 0.88, 0.95, 1.0]), round(h), None
        for y in range(h):
            t = y / max(1, h - 1)
            x, light = int(x0 + l * t**1.7), (0.62 + 0.5 * t) * tone
            shade = lambda by: tuple(min(255, int(c * light * by)) for c in colour) + (255,)
            if 0 <= x < 16:
                out.putpixel((x, side - 1 - y), shade(1))
                tip = (x, side - 1 - y)
            if y < h * 0.45 and x + 1 < 16 and r.random() < 0.5:
                out.putpixel((x + 1, side - 1 - y), shade(0.85))

        if tip and heads and r.random() < often:
            long = r.randint(2, 3 + (side > 16) * 2)
            for j in range(long):
                if tip[1] + j < side:
                    out.putpixel((tip[0], tip[1] + j), heads[j * len(heads) // long] + (255,))
    return out


def wind():
    for i in range(STEPS):
        t, turn = i / STEPS, 2 * math.pi
        gust = math.exp(-(((t - 0.45) / 0.11) ** 2))
        yield 0.8 * math.sin(turn * 2 * t) + 0.45 * math.sin(turn * 3 * t + 1) + gust * (1.4 + 0.5 * math.sin(turn * 9 * t))


def sway(picture, reach):
    """The picture leaning each way that a round of wind needs, one below the other, and the order of them."""
    side = picture.width
    fine = 64 // side
    n, src = side * fine, picture.load()
    leans = [round(w * reach * 4) for w in wind()]
    kinds = sorted(set(leans) | {0})
    out = Image.new("RGBA", (n, n * len(kinds)))
    dst = out.load()
    for k, lean in enumerate(kinds):
        for row in range(n):
            aside = lean / 4 * ((n - row) / fine / 16) ** 1.4
            for column in range(n):
                x = math.floor((column + 0.5) / fine - aside)
                if 0 <= x < 16:
                    dst[column, k * n + row] = src[x, row // fine]
    return out, [kinds.index(l) for l in leans], kinds.index(0)


# name: seed, blades, lowest, highest, colour, how far it bends, more
MOVING = {
    "grass": [(f"grass{v}", 15, 6, 14, GREY, 1.2, {}) for v in range(3)],
    "tall_grass": [(f"tall{v}", 13, 13, 23, GREY, 1.6, dict(side=32, lean=4.5)) for v in range(3)],
    "dry_grass": [(f"dry{v}", 13, 4, 10, (206, 178, 116), 1.1, {}) for v in range(2)],
    "tall_dry_grass": [(f"tdry{v}", 14, 9, 16, (212, 180, 112), 1.3, dict(lean=4)) for v in range(2)],
}
STILL = {
    "moss": ("moss", 15, 2, 7, (112, 142, 56), {}),
    "crimson_roots": ("crim", 13, 5, 14, (152, 30, 44), dict(lean=4, heads=[(214, 72, 50), (186, 44, 46)], often=0.45)),
    "warped_roots": ("warp", 13, 5, 14, (26, 142, 134), dict(lean=4, heads=[(40, 196, 172), (28, 160, 150)], often=0.45)),
    "nether_sprouts": ("sprout", 15, 3, 9, (26, 156, 142), {}),
    # Plants of our own (Daybreak bends them).
    "sungrass": ("sun", 12, 9, 16, (150, 152, 70), dict(heads=GOLD, often=0.6)),
    "duskgrass": ("dusk", 12, 9, 16, (138, 146, 76), dict(heads=PURPLE, often=0.6)),
    "silvergrass": ("silver", 12, 9, 16, (148, 156, 96), dict(heads=SILVER, often=0.6)),
    "endgrass": ("end", 14, 5, 14, (190, 170, 218), dict(heads=[(240, 150, 250), (206, 110, 226)], often=0.12)),
}


def main():
    (OUT / "moving").mkdir(parents=True, exist_ok=True)
    steps = []
    for name, kinds in MOVING.items():
        for v, (seed, count, low, high, colour, reach, more) in enumerate(kinds):
            picture, order, upright = sway(blades(seed, count, low, high, colour, **more), reach)
            picture.save(OUT / f"moving/{name}_{v}.png", optimize=True)
            steps.append(f"{name}_{v} {upright} {','.join(map(str, order))}")
    (OUT / "moving/steps.txt").write_text("\n".join(steps) + "\n")
    for name, (seed, count, low, high, colour, more) in STILL.items():
        blades(seed, count, low, high, colour, **more).save(OUT / f"{name}.png", optimize=True)


if __name__ == "__main__":
    main()
