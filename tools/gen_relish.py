#!/usr/bin/env python3
"""Draws every picture of Relish (plugins/relish/assets): the food, 32 by 32, and the signs of the hunger
and saturation that food gives, 8 by 8. All of it is drawn here from simple shapes, nothing is copied.

    python3 tools/gen_relish.py [sheet.png]

With a file name it also writes a sheet of all of them, enlarged, to look at.
"""

import math
import os
import random
import sys

import numpy as np
from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "relish", "assets")
N, FINE = 32, 8
MADE = {}


def rgb(h):
    return np.array([int(h[i : i + 2], 16) for i in (0, 2, 4)], float)


def mix(a, b, t):
    return a + (b - a) * t


def ramp(c, deep=0.62, high=0.5):
    """Six tones of a colour, from the shade (towards violet) to the light (towards yellow)."""
    c = rgb(c) if isinstance(c, str) else c
    dark, pale = np.array([38, 14, 44.0]), np.array([255, 246, 205.0])
    return [mix(c, dark, deep), mix(c, dark, deep * 0.55), mix(c, dark, deep * 0.22), c, mix(c, pale, high * 0.45), mix(c, pale, high)]


def cells(draw):
    """The pixels that a shape covers for the greater part."""
    im = Image.new("L", (N * FINE, N * FINE))
    draw(ImageDraw.Draw(im))
    a = np.asarray(im, float).reshape(N, FINE, N, FINE).mean((1, 3))
    return a > 127


def up(points):
    return [(x * FINE, y * FINE) for x, y in points]


def poly(*points):
    return cells(lambda d: d.polygon(up(points), fill=255))


def curve(*points):
    """A closed shape that goes smoothly through these points."""
    n, out = len(points), []
    for i in range(n):
        p = [np.array(points[(i + k) % n], float) for k in (-1, 0, 1, 2)]
        for t in np.linspace(0, 1, 12, endpoint=False):
            out.append(tuple(0.5 * (2 * p[1] + (p[2] - p[0]) * t + (2 * p[0] - 5 * p[1] + 4 * p[2] - p[3]) * t**2 + (3 * p[1] - p[0] - 3 * p[2] + p[3]) * t**3)))
    return poly(*out)


def oval(cx, cy, rx, ry, turn=0.0):
    a = math.radians(turn)
    at = [(math.cos(t) * rx, math.sin(t) * ry) for t in np.linspace(0, math.tau, 60, endpoint=False)]
    return poly(*[(cx + x * math.cos(a) - y * math.sin(a), cy + x * math.sin(a) + y * math.cos(a)) for x, y in at])


def stroke(points, wide):
    def draw(d):
        d.line(up(points), fill=255, width=round(wide * FINE), joint="curve")
        for x, y in points:
            d.ellipse([(x - wide / 2) * FINE, (y - wide / 2) * FINE, (x + wide / 2) * FINE, (y + wide / 2) * FINE], fill=255)

    return cells(draw)


def shrink(m, times=1):
    for _ in range(times):
        p = np.pad(m, 1)
        m = p[1:-1, 1:-1] & p[:-2, 1:-1] & p[2:, 1:-1] & p[1:-1, :-2] & p[1:-1, 2:]
    return m


class Pic:
    def __init__(self, name):
        self.c = np.zeros((N, N, 3))
        self.a = np.zeros((N, N), bool)
        self.name = name
        self.dice = random.Random(name)
        MADE[name] = self

    def solid(self, m, colour, round_=4, deep=0.62, high=0.5, edge=True, inside=None):
        """A thing with a body: it rises from its rim, and the light is at the upper left."""
        if inside is not None:
            m = m & inside
        tones = ramp(colour, deep, high)
        height, now = np.zeros((N, N)), m
        for k in range(round_):
            height += now
            now = shrink(now)
        h = np.pad(height, 2, mode="edge")
        soft = sum(h[2 + y : 2 + y + N, 2 + x : 2 + x + N] for y in (-1, 0, 1) for x in (-1, 0, 1)) / 9
        s = np.pad(soft, 1, mode="edge")
        light = (s[1:-1, 2:] - s[1:-1, :-2]) + (s[2:, 1:-1] - s[:-2, 1:-1])
        tone = np.clip(np.round(3 + light * 1.15), 1, 5).astype(int)
        rim = m & ~shrink(m)
        for y, x in zip(*np.nonzero(m)):
            self.c[y, x] = tones[0 if edge and rim[y, x] else tone[y, x]]
        self.a |= m
        return m

    def flat(self, m, colour, inside=None, t=1.0):
        if inside is not None:
            m = m & inside
        self.c[m] = mix(self.c[m], rgb(colour), t)
        self.a |= m
        return m

    def dots(self, m, colour, count, t=1.0):
        spots = list(zip(*np.nonzero(m)))
        for y, x in self.dice.sample(spots, min(count, len(spots))):
            self.c[y, x] = mix(self.c[y, x], rgb(colour), t)

    def shine(self, *at, colour="ffffff", t=0.75):
        for x, y in at:
            self.c[y, x] = mix(self.c[y, x], rgb(colour), t)
            self.a[y, x] = True

    def image(self):
        out = np.dstack([np.clip(np.round(self.c), 0, 255), self.a * 255]).astype(np.uint8)
        out[~self.a] = 0
        return Image.fromarray(out)


def fruit(name, body, stalk, leaf, gleam):
    p = Pic(name)
    m = p.solid(curve((15.5, 9.5), (21, 7.5), (27, 11), (27.5, 18), (24, 26), (19, 29), (16, 28), (12.5, 29), (7.5, 26), (4, 18), (4.8, 11), (10, 7.5)), body, 7)
    p.flat(oval(16, 10.5, 3.4, 1.4), "000000", m, 0.35)
    p.solid(stroke([(16, 11), (16.4, 7), (18.5, 3.5)], 2.0), stalk, 1, edge=False)
    p.solid(curve((17, 7.5), (20, 3.2), (26, 2.6), (24.5, 6.6), (20.5, 8.4)), leaf, 2)
    p.flat(stroke([(18.5, 7), (24, 4)], 0.9), "f2ffc0", None, 0.35)
    p.shine((9, 12), (8, 13), (8, 14), (10, 11), colour=gleam)
    return p, m


fruit("apple", "d92a2c", "7a4a24", "5fae3a", "ffffff")
p, m = fruit("golden_apple", "f6bd27", "8a5a1c", "e8d24a", "ffffff")
p.shine((20, 14), (22, 20), (13, 23), (18, 25), colour="fffbd0", t=0.9)

p = Pic("melon_slice")
rind = p.solid(curve((3, 13), (28, 5), (29.5, 14), (25, 23), (16, 28), (8, 25)), "4f9a34", 3)
pale = p.flat(curve((4.6, 13), (27.5, 5.8), (27.2, 13), (23.4, 20.8), (15.6, 25.2), (8.8, 22.8)), "dff0b4")
p.solid(curve((5, 12.8), (27, 5.8), (26, 12.6), (22, 19.4), (15.4, 23.4), (9.4, 21.2)), "ee4038", 4, edge=False)
for x, y in ((11, 14), (15, 16), (19, 12), (22, 14), (14, 20), (19, 18), (23, 9)):
    p.flat(oval(x + 0.5, y + 0.5, 0.9, 1.3, 25), "2e1a1e")
p.shine((9, 13), (13, 12), (17, 10), colour="ffc0b0")

p = Pic("sweet_berries")
p.solid(stroke([(4, 27), (12, 20), (17, 11), (26, 6)], 1.8), "6a4a2a", 1, edge=False)
for way in (curve((16, 13), (8, 12.5), (3, 7), (10, 6), (15.5, 9)), curve((18, 17), (25, 14), (30, 17), (26, 21), (20, 20))):
    p.solid(way, "3f8f3c", 2)
p.flat(stroke([(14.5, 11.5), (7, 8.5)], 0.8), "b8e088", None, 0.5)
for x, y, r in ((12, 23, 5), (21.5, 25, 4.8), (22, 9, 4.6)):
    p.solid(oval(x, y, r, r), "c8202e", 4)
    p.shine((int(x) - 2, int(y) - 2), (int(x) - 1, int(y) - 3), colour="ffd8d0")
    p.flat(oval(x + 0.6, y + 2.2, 1, 0.8), "4a1020")

p = Pic("glow_berries")
p.solid(stroke([(27, 3), (19, 6), (13, 12)], 1.8), "5f7a2c", 1, edge=False)
p.solid(curve((20, 5), (28, 6), (30, 13), (27.5, 20), (24, 14)), "6fa83a", 2)
p.flat(stroke([(23, 7), (27.4, 16)], 0.8), "e4f4a0", None, 0.5)
for x, y, r in ((9.5, 17, 6), (18.5, 23, 6.2)):
    p.solid(oval(x, y, r, r * 1.1), "f59b1d", 5)
    p.flat(oval(x - 0.6, y + 0.4, r * 0.45, r * 0.5), "ffe773", None, 0.75)
    p.shine((int(x) - 3, int(y) - 3), (int(x) - 2, int(y) - 4), colour="ffffff")

p = Pic("chorus_fruit")
m = p.solid(curve((8, 12), (15, 9), (23, 11), (28, 18), (25, 26), (17, 29.5), (9, 27.5), (4, 20)), "8f6a98", 6)
for a, b in (((9, 14), (13, 27)), ((16, 11), (17, 28)), ((23, 13), (22, 26))):
    p.flat(stroke([a, b], 1), "4c2f5c", shrink(m), 0.55)
p.solid(curve((9, 13), (8, 5), (12, 8), (15, 3), (17, 8), (22, 6), (20, 13), (14.5, 14.5)), "eadcf0", 2)
p.dots(shrink(m), "e8c8f0", 9, 0.6)


def carrot(name, body, top):
    p = Pic(name)
    for line in ([(20, 12), (21, 4)], [(20, 12), (27, 4)], [(20, 12), (29, 11)]):
        p.solid(stroke(line, 3.2), top, 2)
    m = p.solid(curve((17, 10), (22.5, 13), (21, 18.5), (13, 25), (3, 30), (6.8, 20), (12, 12.5)), body, 4)
    for a, b in (((11, 14.5), (14, 17)), ((16, 20), (18.6, 21.6)), ((8.4, 20), (11, 22.6)), ((14, 12.8), (15.6, 14))):
        p.flat(stroke([a, b], 0.9), "501808", shrink(m), 0.4)
    p.shine((14, 13), (13, 14), (11, 17), colour="fff2c8")
    return p


carrot("carrot", "f4801f", "4aa83a")
carrot("golden_carrot", "f8c42c", "d8b04a").shine((17, 14), (10, 21), (7, 25), colour="fffde0", t=0.9)


def potato(name, body, spots):
    p = Pic(name)
    m = p.solid(curve((7, 14), (14, 9), (22, 7.5), (28, 12), (28, 19), (22, 24.5), (13, 26), (5.5, 23.5), (3.6, 18)), body, 6)
    for x, y in ((11, 17), (17, 13), (21, 20), (24, 13), (14, 23)):
        p.flat(oval(x, y, 1.3, 0.8, -20), spots, shrink(m), 0.6)
    p.shine((9, 14), (10, 13), (11, 13), colour="fff6d8", t=0.6)
    return p, m


potato("potato", "cda054", "6a4420")
p, m = potato("poisonous_potato", "b8a850", "4a5a20")
p.flat(oval(10, 21, 4, 3) | oval(23, 11.5, 4, 3), "6fae3a", shrink(m), 0.7)
for a, b in (((13, 10), (11, 4.6)), ((25, 9), (28, 4))):
    p.solid(stroke([a, b], 2.2), "a6d84a", 1)
p = Pic("baked_potato")
m = p.solid(curve((6, 15), (14, 9), (23, 8), (29, 14), (27, 22), (19, 27), (9, 26.5), (3.4, 21)), "a8682c", 6)
p.solid(curve((7.4, 17.4), (15, 12.6), (24, 12), (25.6, 15.4), (18, 20.4), (9.4, 21.4)), "f7e08c", 3, deep=0.35)
p.solid(poly((13.4, 14.4), (18, 13), (20, 16.6), (15.4, 18.4)), "ffd23c", 1, deep=0.35)
p.shine((15, 14), (16, 14))
p.dots(shrink(m) & (np.arange(N)[:, None] > 21), "4a2410", 8, 0.5)

p = Pic("beetroot")
for line, wide in (([(18, 12), (17, 3)], 3.4), ([(19, 12), (25, 4)], 4.2), ([(20, 13), (30, 9)], 3.4)):
    p.solid(stroke(line, wide), "4d9a44", 2)
    p.flat(stroke(line, 0.9), "c8325c", None, 0.8)
p.solid(stroke([(9, 24), (5, 28), (2.4, 28.6)], 1.8), "8a1c3a", 1, edge=False)
p.solid(curve((14, 10.5), (21, 11.5), (24.5, 18), (21, 25), (14, 27.5), (7.4, 25), (6, 17.5)), "a8264a", 6)
p.flat(stroke([(9, 21.5), (15, 24.6), (21, 22)], 0.9), "5a0c28", None, 0.5)
p.shine((11, 14), (10, 15), (12, 13), colour="ffd0d8")

p = Pic("dried_kelp")
m = p.solid(poly((4, 11), (22, 3.4), (29, 20), (10.6, 28.8)), "3a4a30", 2, high=0.3)
for k in range(5):
    p.flat(stroke([(5.6 + k * 1.3, 13.4 + k * 3.2), (22.6 + k * 1.3, 6.2 + k * 3.2)], 0.9), "161e16", shrink(m), 0.65)
p.dots(shrink(m), "8aa860", 16, 0.45)


def raw_and_cooked(draw, raw, cooked, fat, browned, names):
    for name, meat, rim, done in ((names[0], raw, fat, False), (names[1], cooked, browned, True)):
        draw(Pic(name), meat, rim, done)


def grill(p, m, lines):
    for a, b in lines:
        p.flat(stroke([a, b], 1.3), "2a1008", m, 0.55)


def steak(p, meat, rim, done):
    m = p.solid(curve((5, 12), (11, 5.5), (20, 4), (27.6, 8), (28.6, 16), (23, 20), (20.6, 26), (13, 28.4), (6, 24.5), (3, 18)), rim, 3)
    flesh = p.solid(curve((6.8, 13), (12, 7.6), (20, 6), (26, 9.4), (26.4, 15), (21.4, 18.6), (18.6, 24.4), (12.8, 26), (7.6, 23), (5.2, 18)), meat, 4, edge=False)
    p.solid(stroke([(9.5, 10.5), (16, 14.6), (14.8, 22)], 2.4), "f3ead2", 1, deep=0.5)
    p.solid(stroke([(16, 14.6), (21, 11)], 1.8), "f3ead2", 1, deep=0.5, edge=False)
    if done:
        grill(p, shrink(flesh), [((18, 7), (25, 13)), ((8, 14), (13, 24)), ((17, 18), (21, 20))])
        p.shine((21, 8), (9, 17), colour="ffd8a0", t=0.5)
    else:
        for a, b in (((20, 8), (23, 12)), ((8, 16), (11, 20)), ((17, 18), (19, 21))):
            p.flat(stroke([a, b], 0.8), "ffd0c8", shrink(flesh), 0.6)


raw_and_cooked(steak, "cc3238", "7c4226", "f0c4b4", "a86a38", ("beef", "cooked_beef"))


def chop(p, meat, rim, done):
    m = p.solid(curve((3.4, 15), (7, 7), (15, 4), (22, 6.6), (24, 13), (28.6, 17.4), (28, 24), (22, 27.6), (16, 24.4), (8, 24)), rim, 3)
    flesh = p.solid(curve((6, 15), (9, 9.4), (15, 6.8), (20, 9), (21.4, 14.6), (18, 20), (11, 21.8), (7, 19.6)), meat, 5, edge=False)
    p.solid(stroke([(24, 15), (22.6, 20), (18, 23.4)], 2.4), "f3ead2", 1, deep=0.5)
    p.solid(oval(25, 22.4, 2, 2.4), meat, 2, edge=False)
    if done:
        grill(p, flesh, [((9, 10), (16, 20)), ((14, 7.6), (20, 16))])
        p.shine((13, 9), (9, 13), colour="ffe8b8", t=0.6)
    else:
        p.flat(oval(13, 15, 3.8, 1.6, 40), "ffe0da", flesh, 0.7)
        p.shine((10, 11), (11, 10))


raw_and_cooked(chop, "ee7f86", "c98a4a", "fbd6cc", "8f5426", ("porkchop", "cooked_porkchop"))


def leg(p, meat, rim, done):
    p.solid(stroke([(20, 12), (26, 5)], 3), "f3ead2", 2, deep=0.5)
    p.solid(oval(25.4, 3.8, 2, 2) | oval(28, 6.2, 2, 2), "f3ead2", 2, deep=0.5)
    m = p.solid(curve((19, 9.6), (22.6, 12.6), (21.6, 20), (17, 27), (10, 29), (4.4, 26), (3.6, 19.6), (8, 14), (14, 11)), rim, 5)
    if done:
        grill(p, shrink(m), [((7, 17), (15, 27)), ((11, 13.6), (19, 22))])
        p.shine((9, 16), (8, 17), (13, 13), colour="ffe0a8", t=0.6)
    else:
        p.solid(curve((8, 18), (12, 15.6), (15.4, 18), (14, 23), (9.6, 24.6), (6.8, 22)), meat, 3, edge=False)
        p.flat(oval(11, 20, 1.6, 1.4), "f3ead2")
        p.shine((8, 16), (13, 13))


raw_and_cooked(leg, "b82c34", "8a4a2a", "e0686a", "95532d", ("mutton", "cooked_mutton"))


def bird(p, meat, rim, done):
    for (ax, ay), (bx, by) in (((21, 11), (27, 5)), ((21, 23), (27.4, 27))):
        p.solid(stroke([(ax, ay), (bx, by)], 2.6), "f3ead2", 1, deep=0.5)
        p.solid(oval(bx + 0.4, by - 1.2, 1.7, 1.7) | oval(bx + 1.4, by + 1, 1.7, 1.7), "f3ead2", 1, deep=0.5)
    p.solid(curve((18, 17), (23.6, 20), (22.6, 24.6), (16, 28), (8, 27.6), (4, 23), (8, 17.4)), meat, 6)
    m = p.solid(curve((17, 6.4), (22.8, 9), (22, 14), (17, 20), (10, 21.6), (4.6, 18), (5, 11.6), (10, 7)), meat, 6)
    if done:
        p.dots(shrink(m, 2), "5a2c10", 9, 0.4)
        p.shine((8, 11), (9, 10), (7, 13), (9, 23), colour="fff0c0", t=0.75)
    else:
        p.shine((8, 11), (9, 10), (7, 13), (9, 23), t=0.8)


raw_and_cooked(bird, "f3bfae", "cf8436", None, None, ("chicken", "cooked_chicken"))


def haunches(p, meat, rim, done):
    for side in (1, -1):
        def at(*points):
            return [(16 + side * (x - 16), y) for x, y in points]

        p.solid(stroke(at((8, 20), (7, 28)), 2.6), "f3ead2", 1, deep=0.5)
        p.solid(curve(*at((16, 7), (9, 4.6), (3.6, 8), (3.4, 15), (6, 23.6), (10.4, 23), (12.6, 17), (16.5, 14))), meat, 5)
        if done:
            p.flat(stroke(at((6, 10), (9, 18)), 1), "4a2010", None, 0.4)
    p.solid(curve((12.4, 6), (16, 4), (19.6, 6), (19, 14), (16, 16.4), (13, 14)), meat, 3)
    p.shine((6, 9), (7, 8), (15, 7), (23, 8), colour="fff0d0", t=0.6)


raw_and_cooked(haunches, "eb9a8c", "b56c34", None, None, ("rabbit", "cooked_rabbit"))


def fish(name, back, belly, fin, stripes=None, done=False):
    p = Pic(name)
    p.solid(curve((21, 11), (24, 3), (27, 5), (29.6, 8), (27.6, 10.4), (23, 13)), fin, 2)
    p.solid(curve((11, 11), (13, 5), (20, 6), (19, 11)), fin, 2)
    p.solid(curve((15.6, 22), (18.4, 26.4), (20.6, 24), (20.6, 18)), fin, 2)
    m = p.solid(curve((3.4, 25), (6, 16.4), (13, 10), (21, 8.4), (24, 10.6), (22, 18), (15.4, 25), (8, 28.6), (4, 28)), back, 5)
    low = poly((3, 31), (8, 25), (25, 10), (32, 20), (20, 32))
    p.solid(m & low, belly, 3, edge=False, inside=shrink(m))
    if stripes:
        for a, b in (((9, 14), (14, 25)), ((15, 9), (20, 19))):
            p.flat(stroke([a, b], 2.2), stripes, shrink(m), 0.95)
    if done:
        grill(p, shrink(m), [((9, 15), (14, 22)), ((13, 12), (18, 19)), ((18, 10), (21, 15))])
    else:
        p.dots(shrink(m, 2), "ffffff", 9, 0.35)
    p.flat(stroke([(9.6, 18.4), (11.4, 22), (10.4, 26)], 0.9), "000000", shrink(m), 0.35)
    p.flat(oval(7, 21.4, 1.5, 1.5), "f4f0e0")
    p.flat(oval(7, 21.6, 0.8, 0.9), "181018")
    p.shine((12, 12), (13, 11), (16, 10), t=0.5)
    return p


fish("cod", "b08c5c", "e8d6b0", "94703f")
fish("cooked_cod", "d3b27a", "f6e8c4", "a87a3c", done=True)
fish("salmon", "4c7f86", "e8706a", "b8443f")
fish("cooked_salmon", "d9713a", "f4a566", "9a4a22", done=True)
fish("tropical_fish", "f47a22", "f8973c", "f4b03a", stripes="fdf6ea")

p = Pic("pufferfish")
for k in range(14):
    a = math.tau * k / 14 + 0.2
    p.solid(stroke([(16 + math.cos(a) * 9, 17 + math.sin(a) * 9), (16 + math.cos(a) * 14, 17 + math.sin(a) * 13)], 1.6), "e8b030", 1, edge=False)
p.solid(curve((25, 14), (30.6, 10), (30, 17), (26, 19)), "5fb0d0", 2)
m = p.solid(oval(16, 17, 11, 10.4), "f2b82c", 7)
p.solid(oval(15.4, 22, 9.4, 6), "fbf0cc", 4, edge=False, inside=shrink(m))
for x in (10.5, 19.5):
    p.flat(oval(x, 13.4, 2.4, 2.4), "fdfaf0")
    p.flat(oval(x - 0.2, 13.8, 1.2, 1.3), "182038")
p.flat(oval(14.6, 18.6, 1.8, 1), "7a2c20")
p.dots(shrink(m, 2) & (np.arange(N)[:, None] < 12), "a86a14", 6, 0.6)

p = Pic("bread")
m = p.solid(curve((3.4, 22), (8, 13), (17, 6), (26, 3.4), (29.4, 8), (26, 16), (18, 24), (8.6, 28.8), (4, 27)), "c07a2c", 6)
for a, b in (((8.6, 15.6), (13.6, 22.4)), ((13.8, 11), (19, 18)), ((19.6, 7.4), (24.4, 13.4))):
    p.flat(stroke([a, b], 3), "8a4c18", shrink(m), 0.8)
    p.flat(stroke([a, b], 1.7), "f6d890", shrink(m))
p.dots(shrink(m, 2), "fff0c0", 10, 0.4)

p = Pic("cookie")
m = p.solid(oval(16, 16.5, 12.6, 11.6), "cf8a44", 3)
p.dots(shrink(m, 2), "8f5422", 26, 0.35)
for x, y, r in ((10, 12, 2), (18, 10, 1.7), (23, 16, 2), (14, 18.6, 2.2), (20, 22.6, 1.9), (9.6, 21.6, 1.5)):
    p.solid(oval(x, y, r, r), "5a3018", 2, edge=False)
    p.shine((int(x - 1), int(y - 1)), colour="c89878", t=0.6)

p = Pic("cake")
side = p.solid(curve((3, 12), (29, 12), (29, 24), (24, 28.4), (16, 29.6), (8, 28.4), (3, 24)), "c98742", 3)
p.flat(stroke([(3, 22), (9, 24.6), (16, 25.4), (23, 24.6), (29, 22)], 1.8), "e8485a", shrink(side))
icing = oval(16, 11.6, 13.4, 7)
for x, y in ((4.4, 15), (9, 18), (14, 19.6), (19.6, 18.6), (24, 18), (27.6, 14.6)):
    icing = icing | stroke([(x, 12), (x, y)], 3.4)
p.solid(icing, "fbf2e6", 3, deep=0.42)
for x, y in ((9, 10.6), (16, 7.6), (23, 10.6), (16, 13.6)):
    p.solid(oval(x, y, 2.4, 2.2), "dc2636", 2)
    p.shine((int(x) - 1, int(y) - 1), colour="ffd8d8")

p = Pic("pumpkin_pie")
p.solid(curve((2.6, 17), (29.4, 17), (26, 25), (16, 28), (6, 25)), "c07c34", 3)
crust = p.solid(oval(16, 14.6, 13.8, 8.8), "dc9c4c", 2)
fill = p.solid(oval(16, 14.2, 10.8, 6.2), "e07a1e", 4, deep=0.5)
for k in range(18):
    a = math.tau * k / 18
    p.flat(oval(16 + math.cos(a) * 12.4, 14.6 + math.sin(a) * 7.6, 0.8, 0.8), "8a4e1c", None, 0.6)
p.solid(oval(16, 12.6, 4, 2.8), "fff8ec", 2, deep=0.35, edge=False)
p.solid(oval(16.4, 10.4, 2, 1.6), "fff8ec", 1, deep=0.3, edge=False)
p.dots(shrink(fill), "ffc070", 8, 0.6)

p = Pic("rotten_flesh")
m = p.solid(curve((4, 20), (7, 12), (13, 10.6), (15, 5), (22, 3.6), (28, 8), (26, 14), (28, 20), (21, 23), (17, 28), (10, 26), (6.4, 27)), "a4543a", 5)
p.flat(oval(11, 17, 3.6, 2.6, 30) | oval(22, 10, 3.4, 2.4, -20) | oval(19, 21, 2.4, 1.6), "7d8f3c", shrink(m), 0.75)
for a, b in (((8, 21), (14, 24)), ((16, 9), (18, 16)), ((23, 15), (25, 18))):
    p.flat(stroke([a, b], 1.1), "4a1418", shrink(m), 0.7)
p.dots(shrink(m, 2), "c8dc70", 9, 0.6)
p.solid(stroke([(5, 25), (3, 29)], 1.6), "a4543a", 1)

p = Pic("spider_eye")
for line in ([(17, 20), (22, 24), (21, 29.4)], [(20, 18), (26.4, 22), (27, 27)], [(14, 21), (15, 26), (12, 29.6)]):
    p.solid(stroke(line, 2), "7a1c34", 1, edge=False)
p.solid(oval(14.5, 12.5, 10, 9.6), "b4203c", 6)
p.solid(oval(12.6, 11.4, 5, 5), "f04a4a", 3, deep=0.5, edge=False)
p.flat(oval(12, 11.4, 1.8, 3.6), "1c0614")
p.shine((9, 7), (10, 6), (9, 8))


def bowl(name, soup, things):
    p = Pic(name)
    p.solid(curve((2.6, 15), (29.4, 15), (26.4, 23), (20.6, 28), (11.4, 28), (5.6, 23)), "93602e", 4)
    p.flat(stroke([(7, 22), (16, 24.6), (25, 22)], 0.9), "5a3414", None, 0.5)
    p.solid(oval(16, 14.6, 13.8, 5.8), "b07a3e", 1)
    broth = p.solid(oval(16, 14.8, 11.8, 4.2), soup, 3, deep=0.45, high=0.35)
    for x, y, r, c in things:
        p.solid(oval(x, y, r, r * 0.75), c, 2, deep=0.5, inside=p.a)
    p.shine((8, 14), (9, 13), t=0.45)
    return p


bowl("mushroom_stew", "c99a70", [(11, 14, 2.6, "c8302c"), (18, 16, 2.6, "a87c58"), (22, 13.4, 2.2, "d8b490")]).shine((10, 13), (12, 14))
bowl("beetroot_soup", "b01c38", [(12, 15, 2.2, "dc4460"), (20, 14, 2.4, "8a1430"), (16.4, 16.4, 1.8, "fff2ea")])
bowl("rabbit_stew", "c8742c", [(10.6, 14, 2.6, "a85c34"), (16, 16, 2.4, "f48a24"), (21, 14, 2.6, "ecd48c"), (16, 12.6, 1.8, "7eae3c")])
bowl("suspicious_stew", "9aa05c", [(11, 15, 2.2, "b06ad0"), (17, 13.4, 2.2, "4aa8d8"), (21.4, 15.4, 2.2, "f0d040"), (15, 16.6, 1.5, "e85a8c")])

p = Pic("honey_bottle")
glass = p.solid(curve((12, 9), (20, 9), (25.4, 16), (25, 25), (20.6, 29.4), (11.4, 29.4), (7, 25), (6.6, 16)), "bfe0e6", 2, deep=0.5)
p.solid(poly((12, 5), (20, 5), (20, 11), (12, 11)), "cfe8ec", 1, deep=0.5)
honey = p.solid(curve((8.6, 17.4), (16, 16), (23.4, 17.4), (23, 24.6), (19.6, 27.6), (12.4, 27.6), (9, 24.6)), "f5a21c", 5, deep=0.45, edge=False)
p.solid(poly((12.6, 1.4), (19.4, 1.4), (20, 6), (12, 6)), "b07a42", 2)
p.shine((9, 16), (9, 15), (10, 14), (10, 20), (10, 21), t=0.85)
p.shine((18, 20), (20, 23), (15, 24), colour="fff0a0", t=0.7)


def signs():
    """The leg and the golden leg of the tooltips, whole and half (the right half: bars fill from there)."""
    leg_ = [".###....", "#oop#...", "#oooo#..", "#oooo#..", ".#ooo#..", "..####w.", ".....#ww", "......ww"]
    out = {}
    for name, edge, body, light, bone in (("hunger", "3a1c10", "b8703a", "e8a868", "f3ead2"), ("saturation", "7a4a08", "ffce30", "fff6b0", "fff0c0")):
        for part in ("", "_half"):
            im = Image.new("RGBA", (8, 8))
            for y, row in enumerate(leg_):
                for x, c in enumerate(row):
                    if c != "." and not (part and x < 3):
                        im.putpixel((x, y), tuple(int(v) for v in rgb({"#": edge, "o": body, "p": light, "w": bone}[c])) + (255,))
            out[name + part] = im
    return out


os.makedirs(os.path.join(OUT, "food"), exist_ok=True)
for name, p in MADE.items():
    p.image().save(os.path.join(OUT, "food", name + ".png"))
SIGNS = signs()
for name, im in SIGNS.items():
    im.save(os.path.join(OUT, name + ".png"))
if len(sys.argv) > 1:
    big = 128 + 6
    sheet = Image.new("RGB", (8 * big, 6 * big), (139, 139, 139))
    for i, im in enumerate([p.image() for p in MADE.values()] + list(SIGNS.values())):
        im = im.resize((128, 128), Image.NEAREST)
        sheet.paste(im, (i % 8 * big + 3, i // 8 * big + 3), im)
    sheet.save(sys.argv[1])
print(len(MADE), "foods")
