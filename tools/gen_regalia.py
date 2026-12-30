#!/usr/bin/env python3
"""Draws every picture of the Regalia plugin, and writes the table of them.

    python3 tools/gen_regalia.py            # plugins/regalia/assets/*.png and src/art.rs
    python3 tools/gen_regalia.py sheet.png  # one picture of them all as well

Items are 32x32 and made of parts. Each part is a shape and a ramp of colours; how light a pixel is
comes from how the shape's edge lies there, with the light from the upper left. What armour looks like
when worn is laid out as the game's own (64x32, here twice as fine). All is drawn from nothing.
Needs Pillow and numpy.
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1] / "plugins/regalia"
N = 32
BIG = 8  # shapes are found this much finer

# From the outline to the brightest light.
RAMPS = {
    "leather": "26150c 5b3a20 80552f a87443 cf9d66",
    "cloth": "1f2a1c 3c5634 587a47 7b9d5e a9c585",
    "cream": "4a3c28 93805c b9a67c d8c9a0 f5ecce",
    "briar": "14220e 2f4f1e 48752b 6b9c3b 9cc95c",
    "berry": "3d0713 8c1530 c02742 e65264 ff9da0",
    "wood": "24160c 50331b 754d29 9b6c3c c5955c",
    "shade": "0b0a14 1f1c33 332d52 4d4577 7467a3",
    "soul": "0c2b33 14606a 219aa0 50d0cb b4fff2",
    "gale": "3b4a63 7d93b5 a9bfd9 d0e0ef ffffff",
    "gold": "553208 a66d12 dba028 f9cf55 fff3b0",
    "aegis": "1c1140 45309a 6a50cc 957fec cfc1ff",
    "gem": "3a0f52 8a35b0 bf62dd e79af8 ffe0ff",
    "steel": "20242e 505a6c 7c8799 a9b4c2 e3eaf0",
    "stone": "1f2126 44484f 686d75 8f959c bfc4c8",
    "coal": "0c0b0d 1f1d21 343137 4c4850 716c77",
    "ember": "4a1004 b1330a ea6a14 ffac33 fff0a6",
    "tide": "072a44 105a86 1f8cb4 55c3d8 c0f6f4",
    "void": "12061f 33124f 5c2386 9546c4 dd9dff",
    "leaf": "182e0e 3a681c 5c9630 8cc44e cdee90",
    "bone": "40372a 8b7e65 b8ab8c dbd1b4 faf5e4",
    "red": "360a0c 7f1a1c b53230 dc5a4c ff9e84",
    "paper": "4d3a22 a68a5c cdb383 e8d5a8 fbf1d3",
}
RAMPS = {k: [tuple(int(c[i : i + 2], 16) for i in (0, 2, 4)) for c in v.split()] for k, v in RAMPS.items()}


class Art:
    def __init__(self):
        self.parts = []

    def mask(self, draw):
        im = Image.new("L", (N * BIG, N * BIG))
        draw(ImageDraw.Draw(im))
        a = np.asarray(im.resize((N, N), Image.BOX)) > 120
        return a

    def add(self, m, ramp, flat=None, lift=0.0, soft=4.0):
        """`flat`: one shade everywhere (0 to 4). `lift`: lighter or darker. `soft`: how round it is."""
        self.parts.append((m, ramp, flat, lift, soft))
        return self

    def poly(self, pts, ramp, **k):
        return self.add(self.mask(lambda d: d.polygon([(x * BIG, y * BIG) for x, y in pts], fill=255)), ramp, **k)

    def disc(self, x, y, r, ramp, ry=None, **k):
        ry = ry or r
        return self.add(self.mask(lambda d: d.ellipse([(x - r) * BIG, (y - ry) * BIG, (x + r) * BIG, (y + ry) * BIG], fill=255)), ramp, **k)

    def ring(self, x, y, r, w, ramp, ry=None, **k):
        ry = ry or r

        def go(d):
            d.ellipse([(x - r) * BIG, (y - ry) * BIG, (x + r) * BIG, (y + ry) * BIG], fill=255)
            d.ellipse([(x - r + w) * BIG, (y - ry + w) * BIG, (x + r - w) * BIG, (y + ry - w) * BIG], fill=0)

        return self.add(self.mask(go), ramp, **k)

    def line(self, pts, w, ramp, **k):
        def go(d):
            q = [(x * BIG, y * BIG) for x, y in pts]
            d.line(q, fill=255, width=int(w * BIG), joint="curve")
            for x, y in q:
                d.ellipse([x - w * BIG / 2, y - w * BIG / 2, x + w * BIG / 2, y + w * BIG / 2], fill=255)

        return self.add(self.mask(go), ramp, **k)

    def dots(self, pts, ramp, shade=4):
        m = np.zeros((N, N), bool)
        for x, y in pts:
            m[y, x] = True
        return self.add(m, ramp, flat=shade)

    def image(self):
        rgb = np.zeros((N, N, 4), np.uint8)
        whole = np.zeros((N, N), bool)
        for m, ramp, flat, lift, soft in self.parts:
            r = np.array(RAMPS[ramp])
            if flat is not None:
                shade = np.full((N, N), flat)
            else:
                # Blurred, a shape slopes at its edges: that slope against the light is the shade.
                f = m.astype(float)
                pad = np.pad(f, 8)
                for _ in range(int(soft)):
                    pad = (pad + np.roll(pad, 1, 0) + np.roll(pad, -1, 0) + np.roll(pad, 1, 1) + np.roll(pad, -1, 1)) / 5
                gy, gx = np.gradient(pad)
                light = (gx + gy * 1.3)[8:-8, 8:-8]
                shade = np.clip(np.round(2.45 + light * 6.5 + lift), 1, 4).astype(int)
            rgb[m, :3] = r[shade[m]]
            # A part is set off from what lies under it.
            if flat is None and whole.any():
                ring = grow(m) & ~m & whole
                rgb[ring, :3] = (rgb[ring, :3] * 0.62).astype(np.uint8)
            rgb[m, 3] = 255
            whole |= m
        # The outline: the darkest colour of whatever is beside it.
        out = rgb.copy()
        for y in range(N):
            for x in range(N):
                if whole[y, x]:
                    continue
                for dx, dy in ((0, -1), (-1, 0), (1, 0), (0, 1)):
                    i, j = x + dx, y + dy
                    if 0 <= i < N and 0 <= j < N and whole[j, i]:
                        ramp = next(p[1] for p in reversed(self.parts) if p[0][j, i])
                        out[y, x] = (*RAMPS[ramp][0], 255)
                        break
        return Image.fromarray(out)


def grow(m):
    g = m.copy()
    g[1:] |= m[:-1]
    g[:-1] |= m[1:]
    g[:, 1:] |= m[:, :-1]
    g[:, :-1] |= m[:, 1:]
    return g


def mirror(pts):
    return [(32 - x, y) for x, y in pts][::-1]


def both(a, pts, ramp, **k):
    a.poly(pts, ramp, **k)
    a.poly(mirror(pts), ramp, **k)


def star(x, y, r, inner, points, turn=-90):
    return [(x + math.cos(math.radians(turn + i * 180 / points)) * (r if i % 2 == 0 else inner), y + math.sin(math.radians(turn + i * 180 / points)) * (r if i % 2 == 0 else inner)) for i in range(points * 2)]


# ---------- essences: a flask-less drop of light, each with a shape of its own ----------

def essence(kind):
    a = Art()
    if kind == "wild":
        a.poly([(16, 3), (25, 12), (26, 20), (16, 29), (6, 20), (7, 12)], "leaf", soft=6)
        a.line([(16, 8), (16, 26)], 1.2, "leaf", flat=1)
        for y in (12, 17, 22):
            a.line([(16, y + 2), (21, y - 1)], 1, "leaf", flat=1)
            a.line([(16, y + 2), (11, y - 1)], 1, "leaf", flat=1)
        a.dots([(12, 9), (11, 10), (12, 10)], "leaf")
    elif kind == "stone":
        a.poly([(15, 4), (24, 9), (27, 19), (20, 28), (9, 27), (4, 17), (8, 8)], "stone", soft=3)
        a.poly([(15, 4), (24, 9), (17, 14), (8, 8)], "stone", flat=3)
        a.poly([(17, 14), (24, 9), (27, 19), (20, 28)], "stone", flat=1)
        a.line([(11, 13), (14, 18), (11, 22)], 1.4, "gold", flat=4)
        a.line([(14, 18), (18, 20)], 1.4, "gold", flat=3)
    elif kind == "tide":
        a.poly([(16, 3), (20, 10), (25, 17), (25, 23), (20, 28), (12, 28), (7, 23), (7, 17), (12, 10)], "tide", soft=6)
        a.line([(10, 21), (13, 19), (16, 21), (19, 19), (22, 21)], 1.4, "tide", flat=4)
        a.dots([(12, 13), (11, 14), (11, 15)], "tide")
    elif kind == "gale":
        a.line([(5, 11), (18, 11), (22, 8), (20, 4), (16, 5)], 2.4, "gale")
        a.line([(3, 17), (23, 17), (28, 13), (26, 9)], 2.6, "gale")
        a.line([(8, 23), (19, 23), (22, 26), (19, 29), (16, 28)], 2.4, "gale")
    elif kind == "ember":
        a.poly([(17, 2), (20, 9), (25, 13), (26, 21), (22, 28), (10, 28), (6, 21), (8, 14), (12, 15), (12, 8)], "ember", soft=5)
        a.poly([(16, 14), (20, 20), (20, 25), (16, 28), (12, 25), (12, 20)], "ember", flat=4)
        a.poly([(16, 20), (18, 24), (16, 27), (14, 24)], "bone", flat=4)
    else:
        a.disc(16, 16, 11, "void", soft=5)
        a.poly([(16, 16), (24, 11), (26, 19), (18, 24), (16, 20)], "void", flat=1)
        a.disc(16, 16, 5, "coal", flat=0)
        a.ring(16, 16, 14, 1.6, "void", ry=5, lift=1)
        a.dots([(9, 9), (22, 8), (24, 23), (12, 24)], "void")
    return a


# ---------- armour ----------

# Main cloth, trim, jewel.
SETS = {"roamer": ("leather", "cloth", "gold"), "briar": ("briar", "wood", "berry"), "shade": ("shade", "shade", "soul"), "gale": ("gale", "gold", "tide"), "aegis": ("aegis", "gold", "gem")}


def helmet(s):
    main, trim, gem = SETS[s]
    a = Art()
    if s == "gale":  # wings at its sides
        both(a, [(8, 14), (1, 5), (3, 13), (1, 13), (4, 18), (3, 19), (8, 22)], "gale", lift=0.6)
    if s == "briar":  # antlers of thorn
        both(a, [(9, 11), (5, 3), (9, 7), (10, 1), (13, 9)], trim)
    a.poly([(16, 4), (22, 6), (26, 12), (26, 27), (21, 27), (20, 18), (12, 18), (11, 27), (6, 27), (6, 12), (10, 6)], main, soft=5)
    a.poly([(11, 18), (12, 15), (20, 15), (21, 18), (20, 27), (12, 27)], "coal" if s == "shade" else main, flat=0)
    a.line([(6, 14), (11, 13), (16, 14), (21, 13), (26, 14)], 2, trim, lift=0.5)
    if s == "roamer":
        a.line([(10, 27), (16, 29), (22, 27)], 2.4, trim)
        a.poly([(24, 14), (29, 5), (27, 15)], "red")
    if s == "aegis":
        a.poly([(16, 0), (19, 8), (16, 14), (13, 8)], trim)
        both(a, [(7, 12), (6, 4), (11, 9)], trim)
    if s == "shade":
        a.dots([(13, 20), (14, 20), (18, 20), (19, 20)], "soul")
        a.dots([(13, 21), (19, 21)], "soul", 2)
        a.poly([(16, 1), (20, 7), (12, 7)], main)
    a.disc(16, 11 if s == "aegis" else 13.5, 1.9, gem, lift=1)
    return a


def chest(s):
    main, trim, gem = SETS[s]
    a = Art()
    if s in ("roamer", "shade", "gale"):  # a cape shows behind
        a.poly([(8, 8), (24, 8), (28, 30), (22, 28), (16, 30), (10, 28), (4, 30)], {"roamer": "cloth", "shade": "shade", "gale": "tide"}[s], lift=-1)
    a.poly([(11, 5), (21, 5), (29, 9), (29, 18), (24, 18), (23, 15), (24, 27), (8, 27), (9, 15), (8, 18), (3, 18), (3, 9)], main, soft=5)
    a.poly([(12, 5), (20, 5), (16, 11)], "coal", flat=0)
    both(a, [(3, 9), (9, 5), (12, 8), (8, 12), (3, 13)], trim, lift=0.4)
    if s == "roamer":
        a.line([(10, 9), (22, 25)], 2, trim)
        a.line([(8, 21), (24, 21)], 2.4, "wood")
        a.poly([(18, 19), (22, 19), (22, 24), (18, 24)], "leather", lift=1)
        a.disc(14, 21, 1.6, gem, lift=1)
    elif s == "briar":
        a.line([(10, 25), (14, 20), (12, 15), (17, 12), (22, 14)], 1.8, trim)
        a.line([(14, 20), (20, 22), (22, 26)], 1.8, trim)
        for x, y in ((12, 18), (18, 21), (18, 13)):
            a.disc(x, y, 1.7, gem, lift=1)
        for x, y in ((3, 9), (29, 9)):
            a.poly([(x - 2, y + 1), (x, y - 5), (x + 2, y + 1)], trim)
    elif s == "shade":
        a.line([(16, 10), (16, 27)], 1.2, "shade", flat=0)
        a.line([(10, 18), (22, 18)], 2, "coal")
        a.disc(16, 18, 2.4, gem)
        a.line([(12, 9), (16, 13), (20, 9)], 1.2, gem, flat=2)
    elif s == "gale":
        a.line([(16, 11), (16, 26)], 1.6, trim)
        a.line([(10, 15), (16, 18), (22, 15)], 1.6, trim)
        a.disc(16, 17, 2.6, gem, lift=1)
        a.line([(9, 26), (23, 26)], 1.8, trim)
    else:
        a.poly([(16, 9), (22, 13), (20, 22), (16, 25), (12, 22), (10, 13)], trim)
        a.poly([(16, 12), (19.5, 15), (18.5, 20.5), (16, 22.5), (13.5, 20.5), (12.5, 15)], gem, lift=0.4)
        a.line([(9, 26), (23, 26)], 1.8, trim)
    return a


def legs(s):
    main, trim, gem = SETS[s]
    a = Art()
    a.poly([(8, 5), (24, 5), (26, 28), (19, 28), (17, 14), (15, 14), (13, 28), (6, 28)], main, soft=4)
    a.line([(8, 6.5), (24, 6.5)], 3, trim)
    both(a, [(6.5, 19), (13, 19), (12.5, 23), (6.3, 23)], trim if s != "roamer" else "wood")
    if s == "briar":
        a.line([(20, 10), (24, 14), (21, 17)], 1.4, "wood")
        a.disc(23, 14, 1.4, gem, lift=1)
    if s == "gale":
        a.poly([(12, 8), (20, 8), (16, 16)], "tide")
    if s == "roamer":
        a.poly([(20, 8), (25, 8), (25, 14), (20, 14)], "cloth")
    a.disc(16, 6.5, 2, gem, lift=1)
    return a


def boots(s):
    main, trim, gem = SETS[s]
    a = Art()
    for dx in (0, 14):
        a.poly([(4 + dx, 7), (11 + dx, 7), (11 + dx, 18), (15 + dx, 22), (15 + dx, 26), (3 + dx, 26)], main, soft=4)
        a.poly([(3 + dx, 24), (15 + dx, 24), (15 + dx, 27), (3 + dx, 27)], "coal" if s != "gale" else "gold")
        a.line([(4 + dx, 8), (11 + dx, 8)], 2.4, trim)
        if s == "gale":
            a.poly([(5 + dx, 18), (0 + dx, 10), (2 + dx, 17), (0 + dx, 17), (4 + dx, 22)], "gale", lift=1)
        if s == "briar":
            a.poly([(12 + dx, 22), (15 + dx, 17), (14 + dx, 23)], trim)
        if s == "roamer":
            a.line([(6 + dx, 14), (10 + dx, 16)], 1.2, "cream", flat=3)
        a.disc(8 + dx, 12 if s != "roamer" else 20, 1.6, gem, lift=1)
    return a


# ---------- talismans: each on a cord ----------

def hung(ramp="leather"):
    a = Art()
    a.line([(16, 9), (10, 3), (6, 1)], 1.4, ramp)
    a.line([(16, 9), (22, 3), (26, 1)], 1.4, ramp)
    return a


def loop(a, ramp="gold"):
    return a.ring(16, 9, 2.6, 1.2, ramp)


def charm(name):
    a = hung()
    if name == "gatherers_knot":
        a.ring(12, 18, 6.5, 2.6, "cream")
        a.ring(20, 18, 6.5, 2.6, "leather")
        a.ring(16, 23, 6, 2.6, "cloth")
        a.disc(16, 19, 2.6, "gold", lift=1)
    elif name == "kindled_coal":
        a.poly([(10, 13), (20, 11), (26, 18), (23, 27), (12, 29), (6, 21)], "coal", soft=3)
        a.line([(12, 17), (16, 20), (14, 25)], 1.6, "ember", flat=3)
        a.line([(16, 20), (22, 19)], 1.6, "ember", flat=4)
        a.line([(20, 24), (22, 19)], 1.2, "ember", flat=2)
    elif name == "scholars_seal":
        a.disc(16, 20, 9, "red", soft=4)
        a.disc(16, 20, 6, "red", lift=-1)
        a.poly([(10.5, 17), (16, 19), (21.5, 17), (21.5, 23), (16, 25), (10.5, 23)], "paper")
        a.line([(16, 19), (16, 24)], 0.9, "paper", flat=0)
    elif name == "ironwood_ring":
        a.ring(16, 20, 10, 3.6, "wood")
        a.ring(16, 20, 8.2, 1.1, "steel", flat=4)
        for t in range(0, 360, 60):
            a.disc(16 + 8.2 * math.cos(math.radians(t)), 20 + 8.2 * math.sin(math.radians(t)), 1.4, "steel", lift=1)
    elif name == "bloodroot":
        a.poly([(16, 10), (23, 15), (21, 22), (17, 25), (16, 31), (14, 25), (10, 22), (9, 15)], "berry", soft=5)
        a.line([(13, 23), (8, 27)], 1.3, "berry")
        a.line([(19, 23), (24, 28)], 1.3, "berry")
        both(a, [(16, 12), (22, 6), (27, 9), (21, 14)], "leaf")
    elif name == "cats_whisker":
        a.poly([(8, 11), (13, 15), (19, 15), (24, 11), (25, 22), (20, 28), (12, 28), (7, 22)], "bone", soft=5)
        a.dots([(12, 20), (12, 21), (13, 20), (13, 21), (19, 20), (19, 21), (18, 20), (18, 21)], "leaf")
        a.dots([(13, 20), (13, 21), (18, 20), (18, 21)], "coal", 0)
        a.dots([(15, 23), (16, 23)], "berry", 3)
        for y in (23, 25):
            a.line([(11, y), (3, y - 1 + (y - 23))], 0.9, "stone", flat=4)
            a.line([(21, y), (29, y - 1 + (y - 23))], 0.9, "stone", flat=4)
    elif name == "moles_claw":
        a.disc(16, 15, 6, "leather")
        for x0, x1 in ((11, 7), (14.5, 13), (18, 19), (21, 25)):
            a.poly([(x0 - 2, 16), (x0 + 2, 16), (x1 + 0.3, 30), (x1 - 0.8, 29)], "bone")
        a.line([(10, 16), (22, 16)], 2.2, "gold")
    elif name == "anchor_stone":
        a.line([(16, 11), (16, 27)], 3.2, "stone")
        a.line([(10, 14.5), (22, 14.5)], 2.8, "stone")
        a.line([(6, 20), (8, 26), (16, 29), (24, 26), (26, 20)], 3, "stone")
        a.poly([(3, 22), (6, 17), (9, 22)], "stone", lift=1)
        a.poly([(23, 22), (26, 17), (29, 22)], "stone")
        a.disc(16, 21, 1.6, "tide", lift=1)
    elif name == "giants_knuckle":
        a.poly([(5, 15), (27, 15), (28, 23), (24, 29), (8, 29), (4, 23)], "bone", soft=5)
        for x in (8, 13.3, 18.7, 24):
            a.disc(x, 15.5, 3.4, "bone", lift=0.5)
        a.line([(6, 24), (26, 24)], 2.4, "red")
        a.disc(16, 24, 2, "gold", lift=1)
    elif name == "heartwood":
        a.poly([(16, 30), (5, 20), (5, 14), (9, 11), (13, 12), (16, 15), (19, 12), (23, 11), (27, 14), (27, 20)], "wood", soft=5)
        a.poly([(16, 26), (9, 19.5), (9, 16), (11, 15), (16, 19), (21, 15), (23, 16), (23, 19.5)], "leaf", soft=3)
        a.dots([(11, 17), (12, 17), (11, 18)], "leaf")
        a.line([(16, 20), (16, 25)], 1, "leaf", flat=1)
    elif name == "windward_feather":
        a.poly([(24, 8), (27, 14), (23, 22), (15, 28), (9, 28), (9, 22), (14, 14)], "gale", soft=5)
        a.line([(23, 11), (7, 30)], 1.2, "gold")
        a.line([(13, 19), (12, 24)], 0.9, "gale", flat=0)
        a.line([(18, 24), (17, 19)], 0.9, "gale", flat=1)
        a.poly([(24, 8), (27, 14), (23, 16), (20, 11)], "tide", lift=0.6)
    elif name == "moon_lens":
        a.disc(16, 20, 10, "steel")
        a.disc(16, 20, 7.4, "shade", flat=1)
        a.disc(15, 20, 5.8, "paper", lift=0.6)
        a.disc(18, 18.4, 4.9, "shade", flat=1)
        a.dots([(20, 17), (21, 22), (19, 24)], "gale")
        a.dots([(11, 15), (12, 14)], "gale")
    elif name == "phoenix_ash":
        a.poly([(9, 21), (23, 21), (21, 29), (11, 29)], "stone")
        a.line([(8, 21.5), (24, 21.5)], 2.6, "gold")
        a.poly([(16, 8), (19, 13), (25, 9), (24, 17), (20, 21), (12, 21), (8, 17), (7, 9), (13, 13)], "ember", soft=5)
        a.poly([(16, 13), (19, 17), (16, 21), (13, 17)], "ember", flat=4)
    else:  # thunder_idol
        a.poly([(10, 12), (22, 12), (24, 18), (21, 29), (11, 29), (8, 18)], "steel", soft=5)
        a.line([(9, 16), (23, 16)], 2, "gold")
        a.poly([(18, 15), (12, 22), (15.4, 22), (13, 29), (20, 20.6), (16.6, 20.6)], "gold", flat=4)
        both(a, [(10, 13), (5, 8), (6, 15), (9, 18)], "steel")
    return loop(a)


def staff():
    a = Art()
    a.line([(3, 29), (20, 12)], 2.6, "wood")
    a.line([(8, 24), (11, 21)], 3.4, "leather")
    a.line([(18, 14), (17, 7), (21, 3)], 2.2, "wood")
    a.line([(18, 14), (25, 15), (29, 11)], 2.2, "wood")
    a.poly([(25, 2), (30, 7), (24, 13), (19, 8)], "gem", soft=3, lift=0.4)
    a.poly([(25, 2), (25, 7), (19, 8)], "gem", flat=4)
    a.line([(14, 18), (16, 16)], 3.2, "gold")
    return a


def bag(great):
    main, trim = ("shade", "gold") if great else ("leather", "wood")
    a = Art()
    a.line([(7, 13), (9, 4), (16, 2), (23, 4), (25, 13)], 2, trim)
    a.poly([(6, 11), (26, 11), (29, 25), (25, 29), (7, 29), (3, 25)], main, soft=6)
    a.poly([(5, 10), (27, 10), (26, 18), (16, 22), (6, 18)], main, lift=0.7)
    a.line([(6, 18), (16, 22), (26, 18)], 1.2, trim)
    a.disc(16, 21, 2.8, "gem" if great else "gold", lift=0.6)
    if great:
        a.dots([(9, 13), (13, 15), (20, 12), (23, 15), (8, 24), (23, 25), (18, 27)], "gem")
    else:
        a.poly([(6, 22), (11, 22), (11, 27), (6, 27)], "leather", lift=0.8)
        a.poly([(21, 22), (26, 22), (26, 27), (21, 27)], "leather")
    return a


def rune(name):
    """A slate with a spell's sign."""
    a = Art()
    a.poly([(8, 2), (24, 2), (28, 7), (28, 25), (24, 30), (8, 30), (4, 25), (4, 7)], "shade", soft=4)
    a.poly([(9, 4.5), (23, 4.5), (25.5, 8), (25.5, 24), (23, 27.5), (9, 27.5), (6.5, 24), (6.5, 8)], "shade", flat=1)
    if name == "mend":
        a.poly([(13.5, 8), (18.5, 8), (18.5, 13.5), (24, 13.5), (24, 18.5), (18.5, 18.5), (18.5, 24), (13.5, 24), (13.5, 18.5), (8, 18.5), (8, 13.5), (13.5, 13.5)], "berry", lift=0.8)
    elif name == "bloom":
        for t in range(-90, 270, 72):
            a.disc(16 + 5.2 * math.cos(math.radians(t)), 16 + 5.2 * math.sin(math.radians(t)), 3.6, "leaf", lift=0.5)
        a.disc(16, 16, 2.8, "gold", lift=1)
    elif name == "lift":
        a.poly([(16, 6), (24, 15), (19, 15), (19, 19), (13, 19), (13, 15), (8, 15)], "gale", lift=0.3)
        a.line([(12, 22), (20, 22)], 1.8, "gale", flat=3)
        a.line([(13, 25), (19, 25)], 1.4, "gale", flat=2)
    elif name == "hush":
        a.poly([(7, 16), (12, 11), (20, 11), (25, 16), (20, 21), (12, 21)], "soul", lift=0.3)
        a.disc(16, 16, 3, "coal", flat=0)
        a.line([(9, 24), (23, 8)], 2, "bone", flat=4)
    else:
        for t in range(0, 360, 90):
            x, y = math.cos(math.radians(t + 45)), math.sin(math.radians(t + 45))
            a.line([(16 + x * 4, 16 + y * 4), (16 + x * 10, 16 + y * 10)], 2, "void", flat=3)
            a.disc(16 + x * 10, 16 + y * 10, 2.2, "void", flat=4)
        a.disc(16, 16, 2.6, "gem", lift=1)
    return a


# ---------- armour when worn ----------

K = 2  # twice as fine as the game's own


class Worn:
    """The game's layout: a box's sides in a row (right, front, left, back), its top above."""

    HEAD, BODY, ARM, LEG = (0, 0, 8, 8, 8), (16, 16, 8, 12, 4), (40, 16, 4, 12, 4), (0, 16, 4, 12, 4)

    def __init__(self, seed):
        self.im = Image.new("RGBA", (64 * K, 32 * K))
        self.r = np.random.RandomState(seed)

    def face(self, box, side):
        u, v, w, h, d = box
        x, ww = {"right": (u, d), "front": (u + d, w), "left": (u + d + w, d), "back": (u + 2 * d + w, w), "top": (u + d, w)}[side]
        return (x * K, v * K, ww * K, d * K) if side == "top" else (x * K, (v + d) * K, ww * K, h * K)

    def paint(self, box, side, f):
        """`f(x, y, w, h)` says a ramp and a shade, or nothing."""
        x0, y0, w, h = self.face(box, side)
        for y in range(h):
            for x in range(w):
                c = f(x, y, w, h)
                if c:
                    self.im.putpixel((x0 + x, y0 + y), (*RAMPS[c[0]][max(0, min(4, c[1]))], 255))

    def round(self, box, f, sides=("right", "front", "left", "back")):
        for s in sides:
            self.paint(box, s, lambda x, y, w, h: f(s, x, y, w, h))


def weave(r, main, x, y, w, h):
    s = 3 if y < h * 0.3 else 2 if y < h * 0.75 else 1
    if x in (0, w - 1):
        s -= 1
    if r.rand() < 0.16:
        s += r.choice([-1, 1])
    return main, max(1, s)


def worn(s, legs_only):
    main, trim, gem = SETS[s]
    w = Worn(sum(map(ord, s)) + legs_only)
    r = w.r
    if legs_only:
        def leg(side, x, y, ww, h):
            if y >= h - 5:
                return None
            if 9 <= y <= 12 and side in ("front", "right", "left"):
                return (trim if s != "roamer" else "wood"), 3 if y == 9 else 2
            return weave(r, main, x, y, ww, h)

        def belt(side, x, y, ww, h):
            if y < h - 7:
                return None
            if y in (h - 7, h - 3):
                return trim, 1
            if side == "front" and abs(x - ww / 2 + 0.5) < 2:
                return gem, 4 if y == h - 6 else 3
            return (trim, 3) if y < h - 3 else weave(r, main, x, y, ww, h)

        w.round(w.LEG, leg)
        w.round(w.BODY, belt)
        return w.im

    # The hood, open in front.
    def head(side, x, y, ww, h):
        if side == "front" and y > 5 and 2 <= x < ww - 2:
            return None
        if y in (4, 5):
            if side == "front" and abs(x - ww / 2 + 0.5) < 1.6:
                return gem, 4 if y == 4 else 2
            return trim, 4 if y == 4 else 2
        if side in ("right", "left") and s == "gale":  # wings on its sides
            k = x if side == "right" else ww - 1 - x
            if 6 <= y <= 13 and k <= 10 - (y - 6) and (y % 3 or k < 3):
                return "gale", 4
        if s == "briar" and r.rand() < 0.07:
            return gem, 3
        if s == "aegis" and y < 4 and x % 4 == 1:
            return trim, 3
        if y >= h - 2:
            return trim, 1 + (y == h - 2)
        return weave(r, main, x, y, ww, h)

    w.round(w.HEAD, head)
    w.paint(w.HEAD, "top", lambda x, y, ww, h: (trim, 3) if abs(x - ww / 2 + 0.5) < 1.1 else weave(r, main, x, y, ww, h))

    def body(side, x, y, ww, h):
        mid = abs(x - ww / 2 + 0.5)
        if side == "front":
            if y < 3 and mid < 3.5 - y:
                return None
            if s == "roamer" and abs((x - 1) - y * 0.62) < 1.3:
                return trim, 3
            if s == "aegis" and mid < 5 - abs(y - 9) * 0.55:
                return (gem, 4 if y < 9 else 3) if mid < 3 - abs(y - 9) * 0.5 else (trim, 3)
            if s == "gale" and (mid < 1 or abs(y - 8 + mid * 0.5) < 1):
                return (gem, 4) if mid < 2 and 6 <= y <= 9 else (trim, 3)
            if s == "shade" and abs(y - 3 - (5 - mid)) < 0.9 and y < 9:
                return gem, 3
            if s == "briar" and abs(x - 7.5 - 4 * math.sin(y * 0.55)) < 1.1:
                return ("wood", 3) if y % 6 else (gem, 4)
        if side == "back":
            if s in ("roamer", "gale", "shade"):  # the cape
                c = {"roamer": "cloth", "gale": "tide", "shade": "shade"}[s]
                if s == "gale" and mid < 2.4 and 5 < y < 13:
                    return "gale", 4
                return c, 3 - (x % 5 == 0) - (y > h - 5) if y > 1 else 4
            if s == "briar" and abs(x - 7.5 + 4 * math.sin(y * 0.5)) < 1.1:
                return "wood", 3
            if s == "aegis" and (mid < 1 or y in (6, 7)):
                return trim, 3
        if y in (h - 6, h - 5):
            return ("wood" if s == "roamer" else trim), 3 if y == h - 6 else 1
        return weave(r, main, x, y, ww, h)

    w.round(w.BODY, body)
    w.paint(w.BODY, "top", lambda x, y, ww, h: (trim, 2) if x < 4 or x >= ww - 4 else None)

    def arm(side, x, y, ww, h):
        if y < 6:
            return trim, 4 if y == 0 else 3 if y < 3 else 2 if y < 5 else 0
        if 13 <= y <= 17:
            return trim, 3 if y == 13 else 2 if y < 17 else 1
        if y > 17:
            return None
        return weave(r, main, x, y, ww, h)

    w.round(w.ARM, arm)
    w.paint(w.ARM, "top", lambda x, y, ww, h: (trim, 3 if (x + y) % 5 else 4))

    def boot(side, x, y, ww, h):
        if y < 12:
            return None
        if y in (12, 13):
            return trim, 4 if y == 12 else 2
        if y >= h - 2:
            return ("gold" if s == "gale" else "coal"), 2
        if s == "gale" and side in ("left", "right") and 14 <= y <= 18 and (x + y) % 3:
            return "gale", 4
        if side == "front" and y in (15, 16) and 3 <= x <= 4:
            return gem, 4
        return weave(r, main, x, y, ww, h)

    w.round(w.LEG, boot)
    return w.im


CHARMS = "gatherers_knot kindled_coal scholars_seal ironwood_ring bloodroot cats_whisker moles_claw anchor_stone giants_knuckle heartwood windward_feather moon_lens phoenix_ash thunder_idol".split()


def main():
    all_of = {f"{k}_essence": essence(k).image() for k in "wild stone tide gale ember void".split()}
    for s in SETS:
        for piece, f in (("helmet", helmet), ("chestplate", chest), ("leggings", legs), ("boots", boots)):
            all_of[f"{s}_{piece}"] = f(s).image()
    all_of |= {c: charm(c).image() for c in CHARMS}
    all_of |= {"runestaff": staff().image(), "satchel": bag(False).image(), "great_satchel": bag(True).image()}
    all_of |= {f"rune_{n}": rune(n).image() for n in "mend bloom lift hush scatter".split()}
    for s in SETS:
        all_of[f"worn_{s}"], all_of[f"worn_{s}_legs"] = worn(s, False), worn(s, True)
    (ROOT / "assets").mkdir(exist_ok=True)
    for name, im in all_of.items():
        im.save(ROOT / "assets" / f"{name}.png", optimize=True)
    rows = "".join(f'    ("{n}", include_bytes!("../assets/{n}.png")),\n' for n in all_of)
    (ROOT / "src/art.rs").write_text(
        "//! The pictures, drawn by `tools/gen_regalia.py`, which writes this list too.\n\npub static ART: &[(&str, &[u8])] = &[\n" + rows
        + "];\n\n/// The picture of a name.\npub fn art(name: &str) -> &'static [u8] {\n    ART.iter().find(|a| a.0 == name).map_or(&[], |a| a.1)\n}\n")
    if len(sys.argv) > 1:
        items = [(n, i) for n, i in all_of.items() if not n.startswith("worn")]
        suits = [(n, i) for n, i in all_of.items() if n.startswith("worn")]
        k, across = 4, 10
        rows = (len(items) + across - 1) // across
        out = Image.new("RGB", (across * (N * k + 8), rows * (N * k + 8) + 5 * 64 * 4 // 1), (112, 118, 126))
        for i, (_, im) in enumerate(items):
            big = im.resize((N * k, N * k), 0)
            out.paste(big, (i % across * (N * k + 8) + 4, i // across * (N * k + 8) + 4), big)
        for i, (_, im) in enumerate(suits):
            big = im.resize((im.width * 4, im.height * 4), 0)
            out.paste(big, (i % 2 * 540 + 4, rows * (N * k + 8) + i // 2 * 256), big)
        out.save(sys.argv[1])


if __name__ == "__main__":
    main()
