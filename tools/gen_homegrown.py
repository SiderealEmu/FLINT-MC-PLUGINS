#!/usr/bin/env python3
"""Draws every picture of Homegrown (plugins/homegrown/assets): the crops at their four ages, seeds, fruit,
dishes and blocks. All of it is drawn here from simple shapes, nothing is copied.

    python3 tools/gen_homegrown.py [sheet.png]

With a file name it also writes a sheet with all of them, eight times as large, to look at.
"""

import math
import os
import random
import sys

from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "homegrown", "assets")
os.makedirs(OUT, exist_ok=True)
MADE = {}


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def dark(c, t=0.3):
    return mix(c, (20, 12, 40), t)


def light(c, t=0.3):
    return mix(c, (255, 250, 215), t)


class Pic:
    def __init__(self, w=16, h=16):
        self.w, self.h = w, h
        self.p = {}

    def put(self, x, y, c):
        x, y = int(math.floor(x)), int(math.floor(y))
        if 0 <= x < self.w and 0 <= y < self.h:
            self.p[x, y] = c

    def shape(self, cells, c, edge=0.42, hi=0.3):
        """A solid thing: lit from the upper left, with a darker rim."""
        cells = {(int(x), int(y)) for x, y in cells}
        if not cells:
            return
        xs, ys = [x for x, _ in cells], [y for _, y in cells]
        cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
        rx, ry = max(1, (max(xs) - min(xs)) / 2), max(1, (max(ys) - min(ys)) / 2)
        for x, y in cells:
            rim = any((x + a, y + b) not in cells for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
            t = ((x - cx) / rx + (y - cy) / ry) / 2
            col = light(c, -t * hi * 1.6) if t < -0.2 else dark(c, t * 0.35) if t > 0.2 else c
            if rim:
                col = dark(c, edge + (0.08 if t > 0 else -0.08))
            self.put(x, y, col)

    def ball(self, cx, cy, rx, ry, c, **k):
        self.shape([(x, y) for x in range(self.w) for y in range(self.h) if ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1.0], c, **k)

    def line(self, x0, y0, x1, y1, c, c2=None):
        n = int(max(abs(x1 - x0), abs(y1 - y0), 1))
        for i in range(n + 1):
            t = i / n
            self.put(x0 + (x1 - x0) * t + 0.5, y0 + (y1 - y0) * t + 0.5, mix(c, c2, t) if c2 else c)

    def leaf(self, x, y, way, size, c):
        """A leaf that hangs from (x, y) to one side: way is -1 or 1."""
        for i in range(size):
            up = -1 if i < size / 2 else 0
            self.put(x + way * i, y + up, light(c, 0.18) if i % 2 else c)
            if 0 < i < size - 1 or size <= 2:
                self.put(x + way * i, y + up + 1, dark(c, 0.25))

    def rows(self, x, y, art, colours):
        for j, row in enumerate(art):
            for i, ch in enumerate(row):
                if ch in colours:
                    self.put(x + i, y + j, colours[ch])

    def image(self):
        im = Image.new("RGBA", (self.w, self.h))
        for (x, y), c in self.p.items():
            im.putpixel((x, y), tuple(c) + (255,) if len(c) == 3 else tuple(c))
        return im

    def save(self, name):
        im = self.image()
        im.save(os.path.join(OUT, name + ".png"))
        MADE[name] = im


# ---------------------------------------------------------------- plants

GREEN = rgb("5c9a35")


def sprouts(c, tall=3):
    p = Pic()
    for x, h in ((2, tall - 1), (5, tall), (9, tall - 1), (12, tall)):
        p.line(x, 15, x, 16 - h, dark(c, 0.25), c)
        p.put(x - 1, 15 - h, light(c, 0.2))
        p.put(x + 1, 15 - h, c)
    return p


def bush(c, height, seed, spread=6, stake=None):
    """Stems with leaves to both sides."""
    r = random.Random(seed)
    p = Pic()
    if stake:
        p.line(8, 15, 8, 16 - min(15, height + 2), dark(stake, 0.15), light(stake, 0.1))
    for x0, lean in ((5, -1), (10, 1), (8, 0)):
        x, top = x0, 16 - height + (0 if lean == 0 else 2)
        for y in range(15, top - 1, -1):
            if y % 4 == 0:
                x += lean
            p.put(x, y, dark(c, 0.3))
            if (15 - y) % 2 == 1:
                way = r.choice((-1, 1))
                p.leaf(x + way, y, way, r.randint(2, max(2, min(4, spread - 2))), r.choice((c, light(c, 0.1), dark(c, 0.1))))
        p.put(x, top - 1, light(c, 0.25))
    return p


def fruit(p, places, c, rx=1, long=0, cap=None):
    for x, y in places:
        if rx == 1 and not long:
            for a, b, col in ((0, 0, light(c, 0.35)), (1, 0, c), (0, 1, c), (1, 1, dark(c, 0.3))):
                p.put(x + a, y + b, col)
        else:
            for b in range(long or 2):
                p.put(x, y + b, light(c, 0.3) if b == 0 else c)
                if rx > 1:
                    p.put(x + 1, y + b, dark(c, 0.25))
            if rx == 1:
                p.put(x, y + long - 1, dark(c, 0.25))
        if cap:
            p.put(x, y - 1, cap)


def blades(c, height, seed, n=5, bend=2, tip=None, wide=False):
    """Leaves like grass from the ground up."""
    r = random.Random(seed)
    p = Pic()
    for i in range(n):
        x0 = 2 + i * 12 / max(1, n - 1)
        h = height - r.randint(0, 2)
        way = -1 if i < n / 2 else 1
        for k in range(h):
            t = k / max(1, h - 1)
            x = x0 + way * bend * t * t
            col = mix(dark(c, 0.3), tip if tip and t > 0.7 else light(c, 0.15), t)
            p.put(x, 15 - k, col)
            if wide and t < 0.75:
                p.put(x + 1, 15 - k, dark(col, 0.18))
    return p


def head(c, size, heart=None, frill=False, seed=1):
    """A cabbage or a lettuce: leaves round a heart, two beside each other."""
    r = random.Random(seed)
    p = Pic()
    for cx in (4, 11) if size < 5 else (7.5,):
        rx, ry = (size, size * 0.85)
        cy = 15.5 - ry * 0.8
        p.ball(cx, cy, rx, ry, c)
        for a in range(0, 360, 40):
            x, y = cx + math.cos(math.radians(a)) * rx * 0.75, cy + math.sin(math.radians(a)) * ry * 0.7
            p.put(x, y, light(c, 0.35))
            if frill:
                p.put(cx + math.cos(math.radians(a + 15)) * (rx + 0.6), cy + math.sin(math.radians(a + 15)) * (ry + 0.5), light(c, r.random() * 0.3))
        if heart and size >= 3:
            p.ball(cx, cy - 0.5, rx * 0.55, ry * 0.55, heart, edge=0.2)
    return p


def plants():
    crops = {}

    def add(name, *four):
        crops[name] = four
        for i, p in enumerate(four):
            p.save(f"{name}_{i}")

    # Bushes that bear.
    t = rgb("4f8f3a")
    wood = rgb("9a7448")
    ripe = bush(t, 14, 3, stake=wood)
    fruit(ripe, ((3, 5), (11, 4), (5, 10), (10, 9), (2, 12), (12, 13)), rgb("e23b24"), cap=rgb("3a6b28"))
    young = bush(t, 12, 3, stake=wood)
    fruit(young, ((3, 6), (11, 7), (6, 11)), rgb("9bbf45"))
    add("tomato", sprouts(t), bush(t, 8, 3, stake=wood), young, ripe)

    c = rgb("3f8a44")
    young, ripe = bush(c, 9, 8), bush(c, 11, 8)
    fruit(young, ((4, 9), (10, 8), (7, 11)), rgb("78b33c"), long=3)
    fruit(ripe, ((3, 8), (6, 6), (10, 7), (12, 10), (8, 11), (4, 12)), rgb("d8261c"), long=4, cap=rgb("2f6b30"))
    add("chili", sprouts(c), bush(c, 6, 8), young, ripe)

    e = rgb("6a8f4a")
    young, ripe = bush(e, 11, 12), bush(e, 13, 12)
    fruit(young, ((4, 7), (11, 8)), rgb("c9a2e0"))
    fruit(ripe, ((3, 6), (11, 5), (7, 10)), rgb("5d2a78"), rx=2, long=5, cap=rgb("4b7a34"))
    add("eggplant", sprouts(e), bush(e, 7, 12), young, ripe)

    c = rgb("4a9a3e")
    young, ripe = bush(c, 11, 21, stake=wood), bush(c, 14, 21, stake=wood)
    fruit(young, ((4, 6), (10, 9)), rgb("f0d23c"))
    fruit(ripe, ((3, 4), (11, 6), (6, 9), (12, 11)), rgb("2f7a2c"), rx=2, long=5, cap=rgb("f0d23c"))
    add("cucumber", sprouts(c), bush(c, 7, 21, stake=wood), young, ripe)

    c = rgb("5a8f3c")
    young, ripe = bush(c, 13, 33, stake=wood), bush(c, 15, 33, stake=wood)
    fruit(young, ((3, 6), (11, 5), (7, 10)), rgb("a6c65a"))
    for x, y in ((2, 4), (11, 3), (6, 8), (12, 10)):
        for a, b in ((0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1), (1, 2), (0, 2), (1, 3)):
            ripe.put(x + a, y + b, light(rgb("6b2f8f"), 0.35) if (a + b) % 3 == 0 else rgb("6b2f8f") if (a + b) % 3 == 1 else dark(rgb("6b2f8f"), 0.35))
    add("grape", sprouts(c), bush(c, 9, 33, stake=wood), young, ripe)

    c = rgb("2f6f3a")
    young, ripe = bush(c, 12, 41), bush(c, 14, 41)
    fruit(young, ((3, 7), (6, 5), (11, 6), (9, 10), (4, 12)), rgb("f3efe2"))
    fruit(ripe, ((3, 6), (6, 4), (11, 5), (9, 9), (4, 11), (12, 11), (7, 12)), rgb("c22a22"))
    add("coffee", sprouts(c), bush(c, 8, 41), young, ripe)

    c = rgb("4c9a3a")
    young, ripe = bush(c, 5, 51, spread=7), bush(c, 6, 51, spread=7)
    fruit(young, ((3, 11), (8, 10), (12, 12)), rgb("fbf7ee"))
    for x, y in ((2, 11), (6, 12), (10, 10), (13, 12)):
        ripe.rows(x - 1, y - 1, (" g ", "RrR", "rrd", " d "), {"g": rgb("3a7a2a"), "R": rgb("f4564a"), "r": rgb("dc2430"), "d": rgb("9c1424")})
    add("strawberry", sprouts(c, 2), bush(c, 3, 51, spread=7), young, ripe)

    # Stalks and blades.
    c = rgb("5fa03a")
    ages = []
    for h in (5, 10):
        p = blades(c, h, 61, 3, 1, wide=True)
        for y in range(15, 15 - h, -3):
            p.leaf(8, y, 1 if y % 2 else -1, 5, c)
        ages.append(p)
    # Corn grows over its block: 16 wide and 32 high for the last two.
    for ripe in (False, True):
        p = Pic(16, 32)
        top = 4 if ripe else 9
        for x in (4, 11):
            for y in range(31, top + (x == 11) * 2, -1):
                p.put(x, y, light(c, 0.2) if y % 4 else dark(c, 0.2))
                p.put(x + 1, y, dark(c, 0.25))
            for k, y in enumerate(range(29, top + 3, -4)):
                w = 1 if (k + x) % 2 else -1
                for i in range(5):
                    p.put(x + (1 if w > 0 else 0) + w * (i + 1), y - (2 if i == 1 or i == 2 else 1 if i in (0, 3) else 0), light(c, 0.15) if i < 3 else c)
                    p.put(x + (1 if w > 0 else 0) + w * (i + 1), y + 1 - (2 if i == 1 or i == 2 else 1 if i in (0, 3) else 0), dark(c, 0.25))
            tassel = rgb("d8b45a") if ripe else rgb("a9c25a")
            t0 = top + (x == 11) * 2
            for a, b in ((0, 0), (1, 0), (0, -1), (-1, -2), (2, -2), (0, -2), (1, -3), (-1, -3)):
                p.put(x + a, t0 + b, light(tassel, 0.2) if (a + b) % 2 else tassel)
        if ripe:
            y1 = rgb("f4c430")
            for x, y in ((6, 15), (1, 19), (13, 14), (8, 21)):
                p.rows(x, y, ("oy", "yo", "oy", "yd", "gd", "gg"), {"o": light(y1, 0.4), "y": y1, "d": dark(y1, 0.25), "g": light(c, 0.1)})
        # A model's picture is square: the plant is in its left half.
        p.w = 32
        ages.append(p)
    p = Pic()
    for x in (4, 11):
        p.line(x, 15, x, 6, dark(c, 0.2), light(c, 0.15))
        for k, y in enumerate((13, 10, 7)):
            p.leaf(x + (1 if k % 2 else -1), y, 1 if k % 2 else -1, 4, c)
        p.put(x - 1, 5, c); p.put(x + 1, 4, light(c, 0.2))
    add("corn", sprouts(c), p, ages[-2], ages[-1])

    c = rgb("4f9a55")
    ripe = blades(c, 12, 71, 6, 2)
    for x in (2, 7, 12):
        ripe.ball(x + 0.5, 14, 2, 1.8, rgb("d99a4e"), edge=0.3)
    add("onion", blades(c, 3, 71, 4, 1), blades(c, 7, 71, 5, 1), blades(c, 11, 71, 6, 2), ripe)

    c = rgb("4d8f5c")
    ripe = blades(c, 14, 81, 5, 2, wide=True)
    for i in range(5):
        x = 2 + i * 3
        for y in range(11, 16):
            ripe.put(x, y, rgb("f2f4e2") if y > 12 else rgb("c6dba0"))
            ripe.put(x + 1, y, rgb("cfd8b8") if y > 12 else rgb("9cbf7c"))
    add("leek", blades(c, 3, 81, 4, 1), blades(c, 7, 81, 5, 1), blades(c, 11, 81, 5, 2, wide=True), ripe)

    c = rgb("6aa544")
    ripe = blades(rgb("a9b04a"), 14, 91, 7, 3)
    for i, x in enumerate((0, 3, 6, 9, 12, 14)):
        y = 2 + (i * 5) % 4
        for k in range(5):
            ripe.put(x + (k % 2), y + k, light(rgb("e6c35c"), 0.25) if k % 2 else rgb("d9ae44"))
    add("rice", blades(c, 4, 91, 6, 1), blades(c, 8, 91, 7, 1), blades(c, 12, 91, 7, 2), ripe)

    c = rgb("7aa85a")
    ripe = blades(c, 13, 95, 7, 1)
    young = blades(c, 12, 95, 7, 1)
    for i, x in enumerate((1, 3, 6, 9, 11, 14)):
        y = 1 + (i * 3) % 5
        for a, b in ((0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)):
            ripe.put(x + a, y + b, rgb("f5e27a") if (a, b) == (0, 0) else light(rgb("5a86dd"), 0.2 if b <= 0 else 0))
    add("flax", blades(c, 3, 95, 6, 0), blades(c, 7, 95, 7, 1), young, ripe)

    # Heads.
    c, h = rgb("6fae57"), rgb("b6d98a")
    add("cabbage", sprouts(c, 2), head(c, 2.6), head(c, 3.8, h), head(c, 7, h))
    c, h = rgb("7cc142"), rgb("cdea84")
    add("lettuce", sprouts(c, 2), head(c, 2.4, frill=True), head(c, 3.6, h, True), head(c, 6, h, True))
    c = rgb("2f7355")
    kale = []
    for h, n in ((5, 4), (9, 5), (13, 6)):
        p = blades(c, h, 99, n, 2)
        r = random.Random(h)
        for (x, y) in list(p.p):
            if y < 15 - h * 0.3:
                for a, b in ((-1, 0), (1, 0), (0, -1)):
                    if r.random() < 0.6:
                        p.put(x + a, y + b, r.choice((light(c, 0.25), c, dark(c, 0.2), rgb("4d8f86"))))
        kale.append(p)
    add("kale", sprouts(c, 2), *kale)

    w = rgb("8d7648")
    p = bush(w, 9, 3)
    for (x, y) in list(p.p):
        if (x * 7 + y * 5) % 6 == 0 and y < 12:
            del p.p[x, y]
    p.save("withered")
    return crops


# ---------------------------------------------------------------- what one carries

def seeds():
    looks = {
        "tomato": "e8d9a0", "chili": "f0e0a8", "eggplant": "d8b878", "cucumber": "f2edd2", "grape": "7a5236", "coffee": "9aa86a", "strawberry": "e0a83c",
        "corn": "f4c430", "onion": "3a3340", "leek": "4b4450", "rice": "e9dcae", "flax": "8a5a34", "cabbage": "6b4a3a", "lettuce": "c9c3b0", "kale": "553c48",
    }
    for name, c in looks.items():
        c = rgb(c)
        r = random.Random(name)
        p = Pic()
        long = name in ("cucumber", "rice", "lettuce", "tomato", "flax")
        spots = [(3, 6), (7, 4), (11, 6), (5, 10), (9, 9), (12, 11), (7, 13)]
        for x, y in spots:
            x, y = x + r.randint(-1, 1), y + r.randint(-1, 0)
            p.put(x, y, light(c, 0.3))
            p.put(x + 1, y, c)
            p.put(x, y + 1, c)
            p.put(x + 1, y + 1, dark(c, 0.35))
            if long:
                p.put(x + 1, y + 2, dark(c, 0.45))
                p.put(x, y - 1, light(c, 0.1))
        p.save(f"{name}_seeds")


def stem(p, x, y, c=rgb("4d8a34")):
    p.rows(x - 2, y, (" gg ", "gGGg"), {"g": dark(c, 0.15), "G": light(c, 0.15)})


def fruits():
    p = Pic(); p.ball(7.5, 9, 5.6, 5.2, rgb("e0341f")); p.put(5, 7, rgb("ffd0b8")); p.put(6, 6, rgb("ff9c86")); p.rows(4, 3, ("   g   ", " g g g ", "gGGGGGg", "  g g  "), {"g": rgb("3c7a2c"), "G": rgb("5aa03e")}); p.save("tomato")

    p = Pic()
    y1 = rgb("f4c430")
    cells = [(x, y) for x in range(16) for y in range(16) if abs((x - y * -1 - 15) / 1.0) <= 3.2 - max(0, (x - 9) * 0.35) and 4 <= x <= 13]
    p.shape(cells, y1)
    for x, y in cells:
        if (x + y) % 2 == 0 and p.p[x, y] != dark(y1, 0.5):
            p.p[x, y] = mix(p.p[x, y], rgb("d8931c"), 0.35)
    g = rgb("6aa83e")
    for i in range(8):
        p.put(2 + i * 0.75, 13 - i * 0.4 + (i > 5), g); p.put(3 + i * 0.7, 14 - i * 0.45, dark(g, 0.3)); p.put(2 + i * 0.4, 12 - i * 0.7, light(g, 0.2)); p.put(1 + i * 0.4, 12 - i * 0.6, dark(g, 0.2))
    p.save("corn")

    p = Pic(); o = rgb("d9924a"); p.ball(7.5, 9.5, 5.4, 4.8, o)
    for x in (5, 8, 10):
        for y in range(6, 14):
            if (x, y) in p.p: p.p[x, y] = mix(p.p[x, y], rgb("9c5a24"), 0.35)
    p.line(7, 5, 6, 2, rgb("c9a56a"), rgb("9ab05a")); p.line(8, 5, 9, 2, rgb("c9a56a"), rgb("9ab05a")); p.put(7, 14, rgb("efe0c0")); p.put(8, 14, rgb("d8c8a0")); p.save("onion")

    p = head(rgb("6fae57"), 7, rgb("bfe094")); q = Pic(); q.p = {(x, y - 2): c for (x, y), c in p.p.items()}
    q.line(7, 7, 7, 12, rgb("e4f2c4")); q.line(7, 9, 4, 7, rgb("dcedb8")); q.line(7, 10, 10, 8, rgb("dcedb8")); q.save("cabbage")

    p = Pic(); c = rgb("86c846")
    for a in range(0, 360, 30):
        p.ball(7.5 + math.cos(math.radians(a)) * 3.8, 7 + math.sin(math.radians(a)) * 3.6, 2.6, 2.6, light(c, 0.12) if a % 60 else c, edge=0.3)
    p.ball(7.5, 7.5, 3.4, 3.2, rgb("d4ee90"), edge=0.15); p.ball(7.5, 13, 2, 1.8, rgb("eef2d4"), edge=0.2); p.save("lettuce")

    p = Pic(); r = rgb("e02a34")
    p.shape([(x, y) for x in range(16) for y in range(5, 15) if abs(x - 7.5) <= 5.6 - max(0, y - 7) * 0.72], r)
    for x, y in ((5, 8), (9, 7), (7, 10), (11, 9), (6, 12), (9, 12), (3, 7)): p.put(x, y, rgb("ffd98a"))
    p.rows(3, 2, ("    g     ", " g ggg g  ", "gGgGGGgGg ", " gGg gGg  "), {"g": rgb("3c7a2c"), "G": rgb("68b048")}); p.save("strawberry")

    p = Pic(); r = rgb("d8261c")
    cells = set()
    for i in range(12):
        x, y, w = 11 - i * 0.75 - (i / 11) ** 2 * 1.2, 4 + i * 0.85, 1.9 - i * 0.13
        cells |= {(x + a, y + b) for a in (-w, 0, w) for b in (-w * 0.6, 0, w * 0.6)}
    p.shape({(round(x), round(y)) for x, y in cells}, r, edge=0.35); p.put(10, 5, rgb("ff9a86")); p.put(9, 6, rgb("ff7a66"))
    p.line(12, 3, 13, 1, rgb("3f7a2e"), rgb("6aa844")); p.put(11, 3, rgb("4f8f38")); p.put(12, 4, rgb("4f8f38")); p.put(10, 3, rgb("3f7a2e")); p.save("chili")

    p = Pic(); e = rgb("5b2a7c")
    p.shape([(x, y) for x in range(16) for y in range(16) if ((x - 6.2) / 4.6) ** 2 + ((y - 10) / 4.4) ** 2 <= 1 or ((x - 9) / 3.2) ** 2 + ((y - 6.4) / 3.4) ** 2 <= 1], e); p.put(4, 8, rgb("c9a2e8")); p.put(4, 9, rgb("a77acb")); p.put(5, 7, rgb("a77acb"))
    p.rows(8, 1, ("   g", "  gG", "gGGg", "GgGG", " g g"), {"g": rgb("3f7a2e"), "G": rgb("68a546")}); p.save("eggplant")

    p = Pic(); c = rgb("3d8a34")
    p.shape([(x, y) for x in range(16) for y in range(16) if abs(x + y - 15) <= 3 and abs(x - y) <= 9 and not (abs(x + y - 15) == 3 and abs(x - y) > 7)], c)
    for i in range(3, 12, 2): p.put(i, 14 - i, light(c, 0.45)); p.put(i + 2, 15 - i, dark(c, 0.35))
    p.put(13, 2, rgb("a8c85a")); p.save("cucumber")

    p = Pic(); r = rgb("f1ead2")
    p.shape([(x, y) for x in range(2, 14) for y in range(6, 15) if y >= 14 - (1 - ((x - 7.5) / 6) ** 2) * 7], r, edge=0.25)
    rr = random.Random(4)
    for (x, y) in list(p.p):
        if rr.random() < 0.3: p.p[x, y] = dark(r, 0.22)
        elif rr.random() < 0.25: p.p[x, y] = rgb("fffdf2")
    p.save("rice")

    p = Pic(); g = rgb("6b2f92")
    for x, y in ((3, 5), (7, 4), (10, 5), (5, 8), (9, 8), (4, 7), (7, 7), (11, 7), (6, 10), (8, 10), (7, 12)): p.ball(x + 0.5, y + 0.5, 2, 2, g, edge=0.38, hi=0.5)
    p.line(7, 3, 8, 1, rgb("7a5a34")); p.leaf(9, 2, 1, 4, rgb("5a9a3c")); p.save("grapes")

    p = Pic(); c = rgb("4d8f5c")
    for i in range(3):
        p.line(3 + i, 14 - (2 - i) * 0, 9 + i, 5, rgb("f4f6e6") if i < 2 else rgb("cfd8b8"), c)
    p.line(2, 13, 4, 11, rgb("f4f6e6")); p.line(9, 5, 11, 1, c, light(c, 0.2)); p.line(10, 5, 14, 2, dark(c, 0.15), c); p.line(11, 6, 15, 5, dark(c, 0.3), dark(c, 0.1)); p.line(9, 4, 8, 1, c, light(c, 0.2)); p.line(10, 4, 12, 1, light(c, 0.2), c)
    p.put(2, 15, rgb("d8c8a0")); p.put(4, 15, rgb("d8c8a0")); p.put(1, 14, rgb("d8c8a0")); p.save("leek")

    p = Pic(); c = rgb("2f7a58")
    rr = random.Random(2)
    cells = [(x, y) for x in range(16) for y in range(1, 12) if ((x - 7.5) / 6.6) ** 2 + ((y - 6) / 5.4) ** 2 <= 0.8 + rr.random() * 0.35]
    p.shape(cells, c)
    for x, y in cells:
        if rr.random() < 0.3: p.p[x, y] = light(c, 0.28)
    p.line(7, 15, 7, 3, rgb("d6e8c0"), rgb("9cc89a")); p.line(8, 15, 8, 9, rgb("b8d0a0")); p.line(7, 8, 3, 5, rgb("9cc89a")); p.line(7, 9, 12, 5, rgb("9cc89a")); p.save("kale")

    p = Pic(); f = rgb("c9b27a")
    for i in range(5): p.line(3 + i * 2, 14, 5 + i * 1.4, 2, dark(f, 0.15 * (i % 2)), light(f, 0.25))
    p.line(3, 9, 12, 8, rgb("8a5a34")); p.line(3, 10, 12, 9, rgb("a8743f"))
    for x, y in ((4, 2), (7, 1), (10, 2), (12, 3)): p.put(x, y, rgb("6f98e8")); p.put(x + 1, y, rgb("4f78c8"))
    p.save("flax")

    p = Pic(); c = rgb("c22a22")
    for x, y in ((4, 9), (10, 10), (7, 6)): p.ball(x, y, 2.9, 2.9, c); p.put(x - 1, y - 1, rgb("ffb0a0"))
    p.leaf(8, 3, 1, 5, rgb("2f7f3a")); p.leaf(6, 3, -1, 4, rgb("2f7f3a")); p.save("coffee_cherries")

    p = Pic(); c = rgb("6b3f22")
    for x, y in ((4, 5), (10, 6), (6, 11), (12, 11)): p.ball(x, y, 2.9, 2.4, c); p.line(x - 1, y + 1, x + 1, y - 1, dark(c, 0.55))
    p.save("coffee_beans")


def bowl(p, c=rgb("8a5a30")):
    p.shape([(x, y) for x in range(1, 15) for y in range(8, 15) if y - 8 <= 6 and abs(x - 7.5) <= 6.8 - max(0, y - 9) ** 1.6 * 0.42], c)


def dish(name, soup, bits=()):
    p = Pic(); bowl(p)
    p.shape([(x, y) for x in range(2, 14) for y in range(5, 10) if ((x - 7.5) / 6.3) ** 2 + ((y - 7.2) / 2.4) ** 2 <= 1], rgb(soup), edge=0.18)
    for x, y, c in bits:
        p.put(x, y, rgb(c)); p.put(x + 1, y, dark(rgb(c), 0.2))
    p.save(name)


def dishes():
    dish("tomato_soup", "d8401f", ((5, 6, "ff9a5a"), (9, 7, "ff9a5a"), (7, 7, "6fae3c"), (10, 6, "6fae3c")))
    dish("onion_soup", "c98a3c", ((4, 7, "f6e2b0"), (7, 6, "f0d8a0"), (10, 7, "e8c070"), (8, 8, "a86a28")))
    dish("chili_stew", "8f2f18", ((4, 6, "e23b24"), (7, 7, "6b3a22"), (9, 6, "f0a030"), (10, 7, "6b3a22"), (6, 8, "e23b24")))
    dish("leek_soup", "dfe2a8", ((4, 7, "7fb06a"), (7, 6, "f6e9b8"), (10, 7, "7fb06a"), (8, 8, "5c9a55")))
    dish("rice_bowl", "f4eeda", ((4, 6, "ffffff"), (6, 7, "ddd2b2"), (9, 6, "ffffff"), (10, 7, "ddd2b2"), (7, 5, "ffffff")))
    dish("garden_salad", "7cc142", ((4, 6, "e0341f"), (6, 5, "cdea84"), (8, 7, "d8f0c0"), (10, 6, "e0341f"), (6, 8, "3d8a34"), (9, 5, "4f9a34"), (3, 7, "a8d860")))

    p = Pic(); y1 = rgb("d8962a")
    cells = [(x, y) for x in range(16) for y in range(16) if abs(x + y - 14) <= 3.2 - max(0, (x - 10) * 0.4) and 3 <= x <= 13]
    p.shape(cells, y1)
    for x, y in cells:
        if (x * 3 + y) % 5 == 0: p.p[x, y] = rgb("7a4214")
        elif (x + y) % 2 == 0: p.p[x, y] = light(p.p[x, y], 0.3)
    p.line(1, 14, 3, 12, rgb("c9a56a")); p.save("roasted_corn")

    p = Pic(); r = rgb("d8342a")
    for x in range(3, 13):
        for y in range(8, 16):
            if x - 3 >= (y - 8) * 0.18 and 12 - x >= (y - 8) * 0.18: p.put(x, y, mix(rgb("f4ece0") if (x // 2) % 2 else r, (40, 20, 30), 0.25 if x > 10 else 0))
    rr = random.Random(5)
    for x, y in ((3, 6), (6, 5), (9, 6), (11, 7), (5, 7), (8, 4), (8, 7), (11, 5), (5, 3)): p.ball(x + 0.5, y + 0.5, 1.6, 1.6, rgb("fbeeb8"), edge=0.22)
    p.save("popcorn")

    p = Pic(); c = rgb("e0a83c")
    p.shape([(x, y) for x in range(1, 15) for y in range(5, 14) if ((x - 7.5) / 6.9) ** 2 + ((y - 9.5) / 4.4) ** 2 <= 1], c)
    for x in (4, 7, 10): p.line(x, 8, x + 1, 6, rgb("8a5a1c")); p.put(x + 2, 9, rgb("f8d878"))
    p.save("corn_bread")

    p = Pic()
    p.shape([(x, y) for x in range(2, 14) for y in range(6, 14)], rgb("f2ecda"), edge=0.2)
    p.line(2, 10, 13, 10, rgb("26352a")); p.line(2, 11, 13, 11, rgb("1a261e")); p.line(2, 12, 13, 12, rgb("26352a"))
    p.shape([(x, y) for x in range(2, 14) for y in range(4, 8)], rgb("f08050"), edge=0.22)
    for x in (4, 8, 12): p.line(x, 4, x - 1, 7, rgb("ffc8a0"))
    p.save("sushi")

    p = Pic(); e = rgb("6a3288")
    p.shape([(x, y) for x in range(1, 15) for y in range(5, 14) if ((x - 7.5) / 6.9) ** 2 + ((y - 9) / 4.4) ** 2 <= 1], e)
    p.shape([(x, y) for x in range(3, 13) for y in range(5, 11) if ((x - 7.5) / 5) ** 2 + ((y - 7.8) / 2.6) ** 2 <= 1], rgb("e8c884"), edge=0.2)
    for x, y, c in ((5, 7, "e0341f"), (7, 8, "6fae3c"), (9, 7, "8a5030"), (10, 8, "e0341f"), (7, 6, "8a5030")): p.put(x, y, rgb(c)); p.put(x + 1, y, dark(rgb(c), 0.2))
    p.save("stuffed_eggplant")

    p = Pic(); c = rgb("8fc06a")
    for y in (4, 9): p.shape([(x, y + b) for x in range(2, 14) for b in range(5) if not (x in (2, 13) and b in (0, 4))], c); p.line(4, y + 1, 11, y + 2, rgb("d4ecb0")); p.ball(12, y + 2, 1.5, 1.6, rgb("9a5a34"), edge=0.2)
    p.save("cabbage_rolls")

    p = Pic(); b = rgb("d8a050")
    p.shape([(x, y) for x in range(2, 14) for y in range(3, 14) if not (x in (2, 13) and y in (3, 13))], b)
    p.shape([(x, y) for x in range(4, 12) for y in range(5, 12)], rgb("cc2038"), edge=0.2); p.put(6, 7, rgb("ff8a90")); p.put(9, 9, rgb("ffb860")); p.put(6, 10, rgb("ffb860")); p.save("strawberry_toast")

    p = Pic(); b = rgb("d8a050")
    p.shape([(x, y) for x in range(1, 15) for y in range(8, 14) if abs(x - 7.5) <= 6.8 - max(0, y - 10) * 0.7], b)
    p.shape([(x, y) for x in range(2, 14) for y in range(6, 10)], rgb("fbf0dc"), edge=0.15)
    for x in (3, 7, 11): p.rows(x - 1, 3, (" g ", "RrR", "rrd", " d "), {"g": rgb("3a7a2a"), "R": rgb("f4564a"), "r": rgb("dc2430"), "d": rgb("9c1424")})
    p.save("strawberry_tart")

    p = Pic(); b = rgb("dca24e")
    p.shape([(x, y) for x in range(16) for y in range(1, 15) if ((x - 7.5) / 7) ** 2 + ((y - 7.8) / 6.6) ** 2 <= 1], b); p.shape([(x, y) for x in range(16) for y in range(1, 15) if ((x - 7.5) / 5.6) ** 2 + ((y - 7.8) / 5.2) ** 2 <= 1], rgb("f2c04a"), edge=0.12)
    for x, y in ((5, 5), (10, 5), (7, 9), (11, 9), (4, 9), (8, 12)): p.put(x, y, rgb("e0341f")); p.put(x + 1, y, rgb("c02414")); p.put(x, y + 1, rgb("c02414"))
    for x, y in ((7, 4), (9, 7), (5, 11)): p.put(x, y, rgb("5a9a3c"))
    p.save("pizza")

    p = Pic(); c = rgb("356f4c")
    for x, y in ((4, 4), (10, 5), (5, 9), (11, 11), (6, 13)):
        p.ball(x, y, 3.4, 2.3, c)
        p.line(x - 2, y, x + 2, y - 1, light(c, 0.45)); p.put(x - 3, y - 1, light(c, 0.2)); p.put(x + 3, y + 1, dark(c, 0.3))
    p.save("kale_chips")

    def glass(name, c):
        p = Pic(); g = rgb("cfe4ea")
        p.shape([(x, y) for x in range(4, 12) for y in range(3, 15) if not (x in (4, 11) and y > 12)], g, edge=0.3); p.shape([(x, y) for x in range(5, 11) for y in range(5, 14)], rgb(c), edge=0.2); p.line(6, 6, 6, 11, light(rgb(c), 0.5)); p.line(10, 4, 13, 0, rgb("e8d8a0")); p.save(name)

    glass("grape_juice", "7a3aa8")
    p = Pic(); w = rgb("e8e2d6")
    p.shape([(x, y) for x in range(2, 11) for y in range(6, 15) if not (x in (2, 10) and y == 14)], w, edge=0.25); p.line(3, 7, 9, 7, rgb("5a3218")); p.line(3, 6, 9, 6, rgb("7a4a28")); p.rows(11, 8, ("ww ", "  w", "  w", "ww "), {"w": dark(w, 0.3)})
    for x, y in ((4, 3), (5, 2), (4, 1), (8, 4), (9, 3), (8, 2), (9, 1)): p.put(x, y, rgb("f4f4f4") if y % 2 else rgb("d4d8dc"))
    p.save("coffee")


def tools():
    p = Pic(); c = rgb("5b4128"); r = random.Random(3)
    p.shape([(x, y) for x in range(1, 15) for y in range(5, 15) if y >= 14.5 - (1 - ((x - 7.5) / 7) ** 2) * 8.5], c)
    for (x, y) in list(p.p):
        k = r.random()
        if k < 0.12: p.p[x, y] = rgb("8fae4a")
        elif k < 0.2: p.p[x, y] = rgb("d9d2c0")
        elif k < 0.4: p.p[x, y] = dark(c, 0.3)
    p.save("compost")

    p = Pic(); c = rgb("3f7a45")
    p.shape([(x, y) for x in range(2, 14) for y in range(1, 15)], c); p.line(3, 2, 3, 13, dark(c, 0.35)); p.line(4, 14, 13, 14, rgb("efe6cc")); p.line(13, 2, 13, 13, rgb("efe6cc"))
    p.ball(8.5, 7, 3, 3, rgb("f2c640"), edge=0.2); p.rows(6, 9, ("  g  ", "g g g", " ggg ", "  g  "), {"g": rgb("d8f0b0")}); p.save("almanac")

    # Blocks.
    iron, pane = rgb("dfe8e4"), (205, 236, 228)
    p = Pic()
    for x in range(16):
        for y in range(16):
            if x in (0, 15) or y in (0, 15): p.put(x, y, dark(iron, 0.12) if x == 15 or y == 15 else iron)
            elif x in (7, 8): p.put(x, y, iron if x == 7 else dark(iron, 0.15))
    for i in range(4): p.put(2 + i, 6 - i, (255, 255, 255)); p.put(10 + i, 13 - i, (255, 255, 255)); p.put(2 + i, 5 - i, pane) if i < 3 else None
    p.save("greenhouse_glass")
    for name, liquid in (("glass_off", "8d99a0"), ("glass_on", "4fb86a"), ("glass_warm", "f08a34")):
        p = Pic(); w, l = rgb("a8743f"), rgb(liquid)
        for x in range(16):
            for y in range(16):
                # The upper left quarter is the liquid, the upper right one the glass, the lower half wood and brass.
                if y < 8: c = mix(l, (255, 255, 255), 0.25 if (x + y) % 5 == 0 else 0) if x < 8 else rgb("d8eef0") if (x + y) % 4 else rgb("f6ffff")
                else: c = (dark(w, 0.25) if y % 4 == 3 else light(w, 0.1) if y % 4 == 0 else w) if x < 8 else (dark(rgb("d8a83c"), 0.2) if (x * y) % 7 == 0 else rgb("d8a83c"))
                p.put(x, y, c)
        p.save(name)
    p = Pic(); c = rgb("c8764a")
    for x in range(16):
        for y in range(16): p.put(x, y, (dark(c, 0.3) if y % 8 == 7 or x % 8 == 7 else light(c, 0.2) if y % 8 == 0 else c) if y >= 8 else (rgb("aab4b8") if (x + y) % 3 else rgb("7a868c")))
    p.save("sprinkler")


def icons():
    """For the buttons of the almanac: the seasons, what a greenhouse is, a thermometer."""
    p = Pic(); 
    for a in range(0, 360, 72): p.ball(7.5 + math.cos(math.radians(a - 90)) * 3.6, 7.5 + math.sin(math.radians(a - 90)) * 3.6, 2.8, 2.8, rgb("f49ac0"), edge=0.2)
    p.ball(7.5, 7.5, 2, 2, rgb("f6d23c"), edge=0.15); p.save("icon_spring")
    p = Pic()
    for a in range(0, 360, 45): p.line(7.5 + math.cos(math.radians(a)) * 5, 7.5 + math.sin(math.radians(a)) * 5, 7.5 + math.cos(math.radians(a)) * 7, 7.5 + math.sin(math.radians(a)) * 7, rgb("f0a020"))
    p.ball(7.5, 7.5, 4.4, 4.4, rgb("fbd23c"), edge=0.2); p.save("icon_summer")
    p = Pic(); c = rgb("d8702a"); p.shape([(x, y) for x in range(16) for y in range(16) if abs(x - 7.5) + abs(y - 7) * 0.9 <= 6 and (x * 2 + y) % 7 != 0 or abs(x - 7.5) < 2 and y < 12], c); p.line(8, 14, 7, 4, rgb("8a3a14")); p.line(7, 9, 4, 7, rgb("8a3a14")); p.line(8, 9, 11, 7, rgb("8a3a14")); p.save("icon_autumn")
    p = Pic(); c = rgb("a8dcf4")
    for a in range(0, 180, 60):
        dx, dy = math.cos(math.radians(a + 90)) * 6.5, math.sin(math.radians(a + 90)) * 6.5
        p.line(7.5 - dx, 7.5 - dy, 7.5 + dx, 7.5 + dy, c)
        for s in (-1, 1):
            for t in (-35, 35): p.line(7.5 + s * dx * 0.6, 7.5 + s * dy * 0.6, 7.5 + s * dx * 0.6 + math.cos(math.radians(a + 90 + t)) * 2.5 * s, 7.5 + s * dy * 0.6 + math.sin(math.radians(a + 90 + t)) * 2.5 * s, light(c, 0.4))
    p.save("icon_winter")
    p = Pic(); g = rgb("b8e0dc")
    p.shape([(x, y) for x in range(1, 15) for y in range(2, 15) if y >= 7 or abs(x - 7.5) <= (y - 1) * 1.15], g, edge=0.4)
    for x in (4, 8, 11): p.line(x, 7, x, 13, rgb("f4fbfa"))
    p.line(1, 7, 14, 7, rgb("6a8a88")); p.leaf(7, 12, 1, 4, GREEN); p.leaf(6, 12, -1, 4, GREEN); p.save("icon_greenhouse")
    p = Pic(); p.shape([(x, y) for x in range(6, 10) for y in range(1, 12)], rgb("e8f0f2"), edge=0.3); p.ball(7.5, 12, 3.2, 3.2, rgb("e0341f")); p.line(7, 5, 7, 11, rgb("e0341f")); p.line(8, 5, 8, 11, rgb("b82414")); p.save("icon_warmth")
    p = Pic(); s = rgb("6b4a2c"); p.shape([(x, y) for x in range(1, 15) for y in range(8, 15)], s)
    for x in (3, 7, 11): p.line(x, 9, x, 13, dark(s, 0.35)); p.line(x + 1, 7, x + 1, 5, GREEN); p.put(x, 4, light(GREEN)); p.put(x + 2, 4, GREEN)
    p.save("icon_soil")


if __name__ == "__main__":
    plants(); seeds(); fruits(); dishes(); tools(); icons()
    if len(sys.argv) > 1:
        names = list(MADE)
        n = 12
        sheet = Image.new("RGBA", (n * 100, -(-len(names) // n) * 100), (96, 120, 84, 255))
        for i, name in enumerate(names):
            im = MADE[name]
            k = 6 if im.height == 16 else 3
            im = im.resize((im.width * k, im.height * k), Image.NEAREST)
            sheet.paste(im, (i % n * 100, i // n * 100), im)
        sheet.convert("RGB").save(sys.argv[1])
    print(len(MADE), "pictures")
