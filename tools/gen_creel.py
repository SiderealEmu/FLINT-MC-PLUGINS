#!/usr/bin/env python3
"""Draws every picture of the Creel plugin, and writes the table of them.

    python3 tools/gen_creel.py            # plugins/creel/assets/*.png and src/art.rs
    python3 tools/gen_creel.py sheet.png  # one picture of them all as well

Items are 32x32. A fish is a body (how high it is from the head to the tail), fins, and a coat: the
colours of back, side and belly, with spots, bars or lines on it. Each is a line in FISH. All is drawn
from nothing. Needs Pillow and numpy.
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

from gen_regalia import RAMPS, Art

ROOT = Path(__file__).resolve().parents[1] / "plugins/creel"
N = 32
BIG = 8
S = N * BIG


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def profile(kind, u):
    """Half the height of a body at u (0 the nose, 1 where the tail begins), 0 to 1."""
    points = {
        "slim": [(0, 0.12), (0.12, 0.6), (0.35, 1), (0.6, 0.85), (0.85, 0.42), (1, 0.3)],
        "deep": [(0, 0.1), (0.12, 0.5), (0.4, 1), (0.65, 0.85), (0.88, 0.32), (1, 0.24)],
        "tuna": [(0, 0.08), (0.15, 0.62), (0.4, 1), (0.65, 0.75), (0.9, 0.18), (1, 0.12)],
        "pike": [(0, 0.22), (0.1, 0.42), (0.28, 0.72), (0.5, 1), (0.75, 1), (0.9, 0.5), (1, 0.38)],
        "heavy": [(0, 0.35), (0.1, 0.8), (0.28, 1), (0.55, 0.78), (0.8, 0.45), (1, 0.3)],
        "eel": [(0, 0.35), (0.06, 0.9), (0.2, 1), (0.7, 0.85), (0.92, 0.5), (1, 0.15)],
        "round": [(0, 0.3), (0.12, 0.72), (0.45, 1), (0.75, 0.75), (0.92, 0.35), (1, 0.25)],
        "shark": [(0, 0.2), (0.1, 0.6), (0.35, 1), (0.6, 0.8), (0.85, 0.35), (1, 0.25)],
    }[kind]
    for (a, x), (b, y) in zip(points, points[1:]):
        if u <= b:
            t = (u - a) / (b - a)
            t = t * t * (3 - 2 * t)
            return x + (y - x) * t
    return points[-1][1]


class Canvas:
    """Colours by number, eight times finer than the picture."""

    def __init__(self, turn, mid=(16, 16)):
        self.ids = np.zeros((S, S), np.uint8)
        self.colours = [None]
        self.turn, self.mid = math.radians(turn), mid

    def colour(self, c):
        if c not in self.colours:
            self.colours.append(c)
        return self.colours.index(c)

    def at(self, x, y):
        """From the fish's own places (its middle is 0, 0) to the canvas."""
        c, s = math.cos(self.turn), math.sin(self.turn)
        return ((self.mid[0] + x * c - y * s) * BIG, (self.mid[1] + x * s + y * c) * BIG)

    def _draw(self, go):
        im = Image.fromarray(self.ids)
        go(ImageDraw.Draw(im))
        self.ids = np.array(im)

    def poly(self, pts, c):
        self._draw(lambda d: d.polygon([self.at(*p) for p in pts], fill=self.colour(c)))

    def line(self, pts, w, c):
        q = [self.at(*p) for p in pts]

        def go(d):
            d.line(q, fill=self.colour(c), width=max(1, int(w * BIG)), joint="curve")
            for x, y in q:
                r = w * BIG / 2
                d.ellipse([x - r, y - r, x + r, y + r], fill=self.colour(c))

        self._draw(go)

    def disc(self, x, y, r, c):
        x, y = self.at(x, y)
        r *= BIG
        self._draw(lambda d: d.ellipse([x - r, y - r, x + r, y + r], fill=self.colour(c)))

    def image(self, outline):
        """Each pixel takes the colour that fills most of it. Around it all goes a dark line."""
        out = np.zeros((N, N, 4), np.uint8)
        full = np.zeros((N, N), bool)
        for y in range(N):
            for x in range(N):
                n = np.bincount(self.ids[y * BIG : (y + 1) * BIG, x * BIG : (x + 1) * BIG].ravel(), minlength=len(self.colours))
                if n[0] < BIG * BIG * 0.56:
                    n[0] = 0
                    out[y, x] = (*self.colours[int(n.argmax())], 255)
                    full[y, x] = True
        for y in range(N):
            for x in range(N):
                if not full[y, x] and any(0 <= x + i < N and 0 <= y + j < N and full[y + j, x + i] for i, j in ((0, -1), (-1, 0), (1, 0), (0, 1))):
                    out[y, x] = (*outline, 255)
        return Image.fromarray(out)


def fish(body="slim", long=25, high=8, back="556070", side="a9b6c0", belly="e8ecee", fin=None, tail="fork", top="small", coat=(), mark="333a44", mark2=None, eye="e8c84a", turn=-24, wave=0, extra=(), glow=False):
    """One fish, its head to the left. `high`: of the body at its highest, in pixels."""
    back, side, belly, mark = rgb(back), rgb(side), rgb(belly), rgb(mark)
    mark2 = rgb(mark2) if mark2 else mark
    fin = rgb(fin) if fin else mix(back, side, 0.35)
    fin2 = mix(fin, (255, 255, 255), 0.22)
    c = Canvas(turn)
    tail_long = {"fork": 5.5, "moon": 5.5, "fan": 4.5, "round": 4, "point": 1, "shark": 6, "veil": 8}[tail]
    body_long = long - tail_long
    x0 = -long / 2
    mid = lambda u: wave * math.sin(u * math.pi * 2.2) * (0.35 + u * 0.65)
    half = lambda u: profile(body, max(0.0, min(1.0, u))) * high / 2
    pos = lambda u, v: (x0 + u * body_long, mid(u) + v * half(u))

    # ---------- fins behind the body ----------
    r, ry = x0 + body_long - 0.6, mid(1)
    e = r + tail_long + 0.6
    h = max(high * 0.52, 3.2)
    if tail == "fork":
        c.poly([(r, ry - 1), (e, ry - h), (r + tail_long * 0.55, ry), (e, ry + h), (r, ry + 1)], fin)
        c.poly([(r + 1, ry - 0.5), (e - 1, ry - h * 0.72), (r + tail_long * 0.5, ry)], fin2)
    elif tail == "moon":
        h *= 1.25
        c.poly([(r, ry - 0.8), (e - 1, ry - h), (e, ry - h), (r + 2.2, ry), (e, ry + h), (e - 1, ry + h), (r, ry + 0.8)], fin)
    elif tail == "shark":
        c.poly([(r, ry - 1), (e, ry - h * 1.25), (r + tail_long * 0.5, ry + 0.3), (e - 2.2, ry + h * 0.8), (r, ry + 1)], fin)
    elif tail == "veil":
        c.poly([(r, ry - 1), (e - 3, ry - h * 1.1), (e, ry - h * 0.35), (e - 2.4, ry), (e, ry + h * 0.7), (e - 3, ry + h * 1.3), (r, ry + 1)], fin)
        c.line([(r + 1, ry), (e - 2, ry - h * 0.6)], 0.7, fin2)
        c.line([(r + 1, ry), (e - 2, ry + h * 0.8)], 0.7, fin2)
    elif tail in ("fan", "round"):
        k = 0.95 if tail == "fan" else 0.8
        c.poly([(r, ry - 1), (e - 1.2, ry - h * k), (e, ry - h * k * 0.5), (e, ry + h * k * 0.5), (e - 1.2, ry + h * k), (r, ry + 1)], fin)
        c.line([(r + 1, ry), (e - 1, ry - h * 0.35)], 0.7, fin2)
    t = lambda u, up: (pos(u, -1)[0], pos(u, -1)[1] - up)
    b = lambda u, down: (pos(u, 1)[0], pos(u, 1)[1] + down)
    if top == "small":
        c.poly([t(0.38, -1), t(0.44, 2.4), t(0.62, 0.8), t(0.62, -1)], fin)
    elif top == "tall":
        c.poly([t(0.32, -1), t(0.42, 4), t(0.5, 3), t(0.66, 0.8), t(0.66, -1)], fin)
    elif top == "spiny":
        c.poly([t(0.26, -1), t(0.3, 2.6), t(0.36, 1.7), t(0.4, 2.9), t(0.46, 1.7), t(0.5, 2.6), t(0.56, 1), t(0.62, 2.2), t(0.78, 0.8), t(0.78, -1)], fin)
    elif top == "long":
        c.poly([t(0.24, -1), t(0.3, 2.2), t(0.8, 1.6), t(0.9, -1)], fin)
        c.line([t(0.34, 1.2), t(0.78, 0.8)], 0.6, fin2)
    elif top == "ribbon":
        c.poly([t(0.16, -1)] + [t(u / 20, 2.0) for u in range(4, 20)] + [t(0.98, -1)], fin)
    elif top == "sail":
        c.poly([t(0.22, -1), t(0.26, 6.5), t(0.4, 7.6), t(0.56, 6.4), t(0.7, 3.2), t(0.78, -1)], fin)
        for u in (0.34, 0.46, 0.58):
            c.line([t(u, 0), t(u + 0.02, 4.6)], 0.6, fin2)
    elif top == "back":
        c.poly([t(0.68, -1), t(0.74, 2.4), t(0.9, 1.4), t(0.9, -1)], fin)
    elif top == "two":
        c.poly([t(0.3, -1), t(0.36, 2.6), t(0.48, 0.6), t(0.48, -1)], fin)
        c.poly([t(0.6, -1), t(0.66, 2), t(0.82, 0.5), t(0.82, -1)], fin)
    elif top == "shark":
        c.poly([t(0.42, -1), t(0.5, 2.8), t(0.54, 2.8), t(0.58, -1)], fin)
    elif top == "fans":
        for u, up in ((0.24, 5), (0.34, 6.5), (0.44, 6.8), (0.54, 6), (0.64, 4.6)):
            c.line([t(u, -1), t(u + 0.05, up)], 1.1, fin)
            c.line([b(u + 0.05, -1), b(u + 0.12, up * 0.6)], 1.0, fin)
    if top == "ribbon":
        c.poly([b(0.45, -1)] + [b(u / 20, 1.4) for u in range(10, 20)] + [b(0.98, -1)], fin)
    elif body != "eel" and top != "fans":
        c.poly([b(0.38, -1), b(0.48, 2.2), b(0.54, -1)], fin)
        c.poly([b(0.68, -1), b(0.78, 1.9 if body != "tuna" else 2.6), b(0.84, -1)], fin)

    # ---------- the body ----------
    u = np.linspace(0, 1, 60)
    edge = lambda v0, v1: [pos(k, v0) for k in u] + [pos(k, v1) for k in u[::-1]]
    c.poly(edge(-1, 1), side)
    c.poly(edge(0.38, 1), belly)
    c.poly(edge(-1, -0.3), back)
    c.poly([pos(k, -0.3) for k in u[8:50]] + [pos(k, -0.02) for k in u[8:50][::-1]], mix(side, (255, 255, 255), 0.35))
    for what in coat:
        if what == "spots":
            for k, v in ((0.3, -0.6), (0.38, -0.1), (0.45, -0.7), (0.53, -0.25), (0.6, -0.65), (0.68, -0.05), (0.76, -0.5), (0.86, -0.2)):
                c.disc(*pos(k, v), 0.55, mark)
        elif what == "specks":
            for k, v in ((0.28, -0.2), (0.36, -0.65), (0.42, 0.15), (0.5, -0.45), (0.58, 0.05), (0.64, -0.7), (0.72, -0.2), (0.82, -0.55), (0.9, 0)):
                c.disc(*pos(k, v), 0.5, mark2)
        elif what == "bars":
            for k in (0.3, 0.44, 0.58, 0.72, 0.86):
                c.poly([pos(k - 0.03, -1), pos(k + 0.035, -1), pos(k + 0.02, 0.45), pos(k - 0.01, 0.45)], mark)
        elif what == "wide bars":
            for k in (0.3, 0.55, 0.8):
                c.poly([pos(k - 0.06, -1), pos(k + 0.06, -1), pos(k + 0.05, 1), pos(k - 0.05, 1)], mark)
        elif what == "stripe":
            c.line([pos(k / 20, 0.12) for k in range(4, 20)], 0.95, mark)
        elif what == "lines":
            for v in (-0.55, 0.0, 0.5):
                c.line([pos(k / 20, v) for k in range(5, 19)], 0.6, mark)
        elif what == "blotches":
            for k, v, r in ((0.3, -0.5, 1.5), (0.52, -0.1, 1.7), (0.7, -0.6, 1.3), (0.85, 0.1, 1.1)):
                c.disc(*pos(k, v), r, mark)
        elif what == "scales":
            for i, k in enumerate((0.3, 0.38, 0.46, 0.54, 0.62, 0.7, 0.78, 0.86)):
                for v in ((-0.5, 0.1, 0.6) if i % 2 else (-0.2, 0.4)):
                    c.disc(*pos(k, v), 0.42, mark)
        elif what == "thumb":
            c.disc(*pos(0.32, -0.1), 1.1, mark)
        elif what == "tail eye":
            c.disc(*pos(0.95, -0.1), 1.6, mark2)
            c.disc(*pos(0.95, -0.1), 0.9, mark)
        elif what == "plates":
            for k in (0.25, 0.36, 0.47, 0.58, 0.69, 0.8):
                c.poly([pos(k - 0.04, -1.15), pos(k, -1.35), pos(k + 0.045, -1.0), pos(k, -0.7)], mark)
                c.disc(*pos(k + 0.02, 0.1), 0.55, mark)
        elif what == "red belly":
            c.poly([pos(k, 0.2) for k in u[6:54]] + [pos(k, 1) for k in u[6:54][::-1]], mark)
        elif what == "half":
            c.poly([pos(k, -1) for k in u[33:]] + [pos(k, 1) for k in u[33:][::-1]], mark)
        elif what == "head":
            c.poly([pos(k, -1) for k in u[:15]] + [pos(k, 1) for k in u[:15][::-1]], mark)

    # ---------- the head ----------
    c.line([pos(0.24, -0.72), pos(0.27, 0), pos(0.235, 0.7)], 0.6, mix(back, (0, 0, 0), 0.25))
    c.poly([pos(0.28, 0.2), (pos(0.28, 0)[0] + 4, pos(0.3, 0.5)[1] + 1.2), pos(0.3, 0.75)], fin2)
    ex, ey = pos(0.13 if body != "pike" else 0.2, -0.3)
    if eye:
        big = 1.25 if high >= 7 else 1.0
        c.disc(ex, ey, big, rgb(eye))
        c.disc(ex - 0.1, ey, big * 0.55, (16, 16, 20))
    mx, my = pos(0, 0.5)
    if body != "eel":
        c.line([(mx, my), (mx + 2, my + 0.4)], 0.5, mix(back, (0, 0, 0), 0.45))
    for what in extra:
        nx, ny = pos(0, 0)
        if what == "sword":
            c.poly([(nx + 1, ny - 1), (nx - 7.5, ny + 0.1), (nx + 1, ny + 0.9)], back)
        elif what == "beak":
            c.poly([(nx + 1.5, ny - 1), (nx - 4.5, ny), (nx + 1.5, ny + 1)], back)
        elif what == "whiskers":
            c.line([(nx + 1, ny + 1), (nx - 1.5, ny + 3.6), (nx - 1, ny + 5.4)], 0.6, mark2)
            c.line([(nx + 2.2, ny + 1.6), (nx + 1.5, ny + 4.6)], 0.6, mark2)
            c.line([(nx + 0.6, ny), (nx - 3, ny - 0.5)], 0.6, mark2)
        elif what == "teeth":
            for i in range(3):
                c.poly([(nx + 0.4 + i * 1.3, ny + 0.6), (nx + 1.2 + i * 1.3, ny + 0.6), (nx + 0.8 + i * 1.3, ny + 2)], (250, 250, 245))
        elif what == "jaw":
            c.poly([(nx + 3, ny + 0.5), (nx - 1, ny + 0.8), (nx + 0.2, ny + 2.4), (nx + 3.5, ny + 3)], mix(side, back, 0.3))
        elif what == "lure":
            c.line([t(0.18, 0), (nx - 0.5, ny - 5.5), (nx - 2.2, ny - 3.4)], 0.6, back)
            c.disc(nx - 2.2, ny - 3.2, 1.15, rgb("d8fff2"))
        elif what == "crown":
            x, y = t(0.14, 0)
            c.poly([(x - 2, y + 0.6), (x - 2.4, y - 2.6), (x - 0.8, y - 1.2), (x + 0.2, y - 3.2), (x + 1.2, y - 1.2), (x + 2.8, y - 2.6), (x + 2.4, y + 0.6)], mark2)
        elif what == "crest":
            c.poly([t(0.02, -0.6), t(0.0, 4.6), t(0.07, 2), t(0.1, 5), t(0.14, 2), t(0.2, 3), t(0.2, -0.6)], fin)
        elif what == "horn":
            c.poly([t(0.02, -0.5), t(0.16, -0.5), (nx - 1.5, ny - 5)], mark2)
        elif what == "moss":
            for k in (0.3, 0.45, 0.6, 0.75):
                c.line([pos(k, -0.9), (pos(k, -0.9)[0] + 1, pos(k, -0.9)[1] - 1.6)], 0.9, mark2)
        elif what == "hook":
            c.line([(nx + 0.5, ny + 1.5), (nx - 1.4, ny + 3), (nx + 0.6, ny + 3.8)], 0.7, rgb("c9ced6"))
    out = mix(mix(back, (0, 0, 0), 0.62), (20, 20, 40), 0.2)
    if glow:
        out = mix(side, (0, 0, 0), 0.55)
    return c.image(out)


def flat(back, mark, belly, fin, dots=True, long=22, high=14, ray=False):
    """One that lies on the sea floor, seen from above: a flounder, or a ray."""
    back, mark, belly, fin = map(rgb, (back, mark, belly, fin))
    c = Canvas(-35)
    if ray:
        c.line([(4, 0), (11, 1.4), (17, -0.8)], 1, fin)
        c.poly([(-9, 0), (-5, -3.4), (0, -12), (4.5, -7), (6, 0), (4.5, 7), (0, 12), (-5, 3.4)], back)
        c.poly([(-6.5, 0), (-3, -2.6), (3, -3), (5, 0), (3, 3), (-3, 2.6)], fin)
        c.disc(-5.4, -1.7, 0.8, belly)
        c.disc(-5.4, 1.7, 0.8, belly)
        pts = [(-1, -6), (1.6, -8), (1, -4.6), (-1, 6), (1.6, 8), (1, 4.6), (0.4, 0), (3, 0)]
    else:
        ring = lambda k: [(-long / 2 + 1 + (long - 6) * (0.5 - 0.5 * math.cos(a)), k * high / 2 * math.sin(a)) for a in np.linspace(0, math.pi, 20)] + [(-long / 2 + 1 + (long - 6) * (0.5 - 0.5 * math.cos(a)), -k * high / 2 * math.sin(a)) for a in np.linspace(math.pi, 0, 20)]
        e = long / 2
        c.poly([(e - 6.4, -1), (e, -4), (e + 0.8, 0), (e, 4), (e - 6.4, 1)], fin)
        c.poly(ring(1), fin)
        c.poly(ring(0.72), back)
        c.line([(-5, 0), (1, -0.4), (5, 0)], 0.6, mix(back, (0, 0, 0), 0.25))
        for y in (-1.9, 1.0):
            c.disc(-long / 2 + 4.4, y, 1.15, belly)
            c.disc(-long / 2 + 4.2, y, 0.55, (16, 16, 20))
        c.line([(-long / 2 + 1.6, 2.6), (-long / 2 + 3.4, 3.2)], 0.6, mix(back, (0, 0, 0), 0.45))
        pts = [(-1, -3), (2, 2.8), (3.5, -2), (-2, 3), (5, 1), (0.5, 0.8)]
    if dots:
        for x, y in pts:
            c.disc(x, y, 0.85, mark)
    return c.image(mix(back, (0, 0, 0), 0.6))


# ruff: noqa: E501
F = fish
FISH = {
    # rivers
    "dace": lambda: F(long=21, high=6, back="5d7480", side="c3d0d6", belly="f4f7f8", fin="c9a98a"),
    "chub": lambda: F(long=24, high=8, back="5b5a3a", side="b5a878", belly="eee6cc", fin="b8694a", coat=["scales"], mark="8f8458", tail="fan"),
    "brown_trout": lambda: F(long=26, high=8, back="6b4a22", side="c08d45", belly="f2dca2", fin="a8702f", coat=["spots"], mark="4a2010", tail="fan"),
    "rainbow_trout": lambda: F(long=26, high=8, back="48705f", side="a8c0b8", belly="f1efe9", fin="7d9c8a", coat=["stripe", "spots"], mark="d8567c", mark2="25332e", tail="fan"),
    "grayling": lambda: F(long=25, high=7, back="4c5670", side="a2aabf", belly="e6e4ea", fin="8a5a9c", top="tall", coat=["specks"], mark="d1607a", mark2="39405a"),
    "barbel": lambda: F(long=27, high=7, back="6a4c26", side="b98d4c", belly="f0dfae", fin="c06a3a", extra=["whiskers"], mark2="8a5c30"),
    "arctic_char": lambda: F(long=26, high=8, back="2f4a4e", side="6c8a80", belly="e8602e", fin="d85426", coat=["red belly", "specks"], mark="e8602e", mark2="f0c8b0"),
    "burbot": lambda: F(body="heavy", long=27, high=8, back="4a3c20", side="94803f", belly="ddd0a0", tail="round", top="long", coat=["blotches"], mark="5e4b25", extra=["whiskers"], mark2="b09a60"),
    "huchen": lambda: F(body="pike", long=29, high=8, back="63382a", side="b97a5c", belly="ecd6c4", fin="a54f34", coat=["specks"], mark2="34180f"),
    "sturgeon": lambda: F(body="shark", long=29, high=8, back="454c50", side="84908f", belly="e2e0d2", fin="5c6668", tail="shark", top="back", coat=["plates"], mark="c5c8b8", extra=["beak"], eye="d8d8c8"),
    "tilapia": lambda: F(body="deep", long=23, high=12, back="596b6b", side="a2b3ab", belly="e7e4d2", fin="7e8f88", top="spiny", tail="fan", coat=["bars"], mark="6e807c"),
    "piranha": lambda: F(body="deep", long=22, high=13, back="3c4650", side="7f8d95", belly="d8442e", fin="b93826", coat=["red belly", "specks"], mark="d8442e", mark2="c8d4da", extra=["jaw", "teeth"], eye="ff5a3a"),
    "peacock_bass": lambda: F(body="deep", long=26, high=10, back="5a6a1e", side="c9b02c", belly="f5d468", fin="d8702a", top="spiny", tail="fan", coat=["wide bars", "tail eye"], mark="2f3a1a", mark2="ffe98a", eye="ff6a3c"),
    "tigerfish": lambda: F(long=27, high=9, back="53616c", side="c3cfd4", belly="f4f6f4", fin="e0562a", coat=["lines"], mark="3c4750", extra=["teeth"], eye="f0c03a"),
    "arapaima": lambda: F(body="pike", long=30, high=8, back="2f4038", side="6c8272", belly="d1b08c", fin="a83a2e", tail="round", top="back", coat=["scales"], mark="b8402e", eye="e0a848"),
    # lakes and swamps
    "roach": lambda: F(long=22, high=9, back="4c5f6c", side="bcc8cc", belly="f2f2ee", fin="d5502c", eye="f0603a"),
    "perch": lambda: F(body="round", long=24, high=10, back="44561f", side="a8a83c", belly="f3e9b2", fin="d85a28", top="spiny", coat=["bars"], mark="2f3c18", tail="fan"),
    "bluegill": lambda: F(body="deep", long=21, high=13, back="2f4a5a", side="5b8a92", belly="eaa03c", fin="44626a", top="spiny", tail="fan", coat=["bars", "thumb"], mark="284250"),
    "bream": lambda: F(body="deep", long=24, high=14, back="594a2c", side="b09a62", belly="eadfb8", fin="5c5340", top="tall", mark="8d7a4a", coat=["scales"]),
    "whitefish": lambda: F(long=25, high=7, back="7488a0", side="d5dee6", belly="ffffff", fin="9fb0c2"),
    "tench": lambda: F(body="round", long=25, high=10, back="2f4020", side="6d8038", belly="c9b25c", fin="3f4f26", tail="round", coat=["scales"], mark="56682c", eye="f05a34"),
    "carp": lambda: F(body="round", long=26, high=11, back="5c4520", side="bb8c3c", belly="f0d690", fin="8f5f2a", top="long", coat=["scales"], mark="8f6828", extra=["whiskers"], mark2="c79a4c"),
    "largemouth_bass": lambda: F(body="heavy", long=26, high=10, back="3c5426", side="93a655", belly="ecebcb", fin="5f7638", top="spiny", tail="fan", coat=["stripe"], mark="2b3a1c", extra=["jaw"]),
    "pike": lambda: F(body="pike", long=30, high=7, back="3e5222", side="889a48", belly="efe9c0", fin="a8682f", top="back", coat=["specks"], mark2="dfe49c", extra=["beak"]),
    "zander": lambda: F(body="pike", long=28, high=8, back="4e5a44", side="a5ab80", belly="efecd8", fin="7f8a5e", top="two", coat=["bars"], mark="5b6546", eye="f4f8e0", extra=["teeth"]),
    "lake_trout": lambda: F(body="heavy", long=28, high=9, back="2c4440", side="64807a", belly="dfe2d4", fin="b06a44", coat=["spots", "specks"], mark="d7dcbc", mark2="e6e2c0"),
    "koi": lambda: F(body="round", long=25, high=10, back="f0ebe2", side="ffffff", belly="fff8ee", fin="f6d8c8", tail="veil", coat=["blotches", "head"], mark="e8502a", extra=["whiskers"], mark2="d8b8a0", eye="2c2c34"),
    "mudskipper": lambda: F(body="heavy", long=23, high=7, back="5a4630", side="96805a", belly="d6c69c", tail="round", top="tall", fin="5f7f8c", coat=["specks"], mark2="6fd0d8", eye="f0d060"),
    "catfish": lambda: F(body="heavy", long=28, high=10, back="3a382e", side="6f6a52", belly="cfc6a4", fin="4c4838", top="two", tail="fan", extra=["whiskers"], mark2="a39c78", eye="d8d0a0"),
    "eel": lambda: F(body="eel", long=30, high=5, back="2f3a22", side="5f6c3a", belly="d6c98c", tail="point", top="ribbon", wave=3.4, eye="e8d070"),
    "bowfin": lambda: F(body="pike", long=28, high=8, back="3a4426", side="7d8648", belly="cfd0a0", fin="4f8a48", tail="round", top="long", coat=["tail eye"], mark="1c2014", mark2="f0a038"),
    "snakehead": lambda: F(body="pike", long=30, high=7, back="40301c", side="8a6c40", belly="d7c294", fin="5d4628", tail="round", top="long", coat=["blotches"], mark="4b371e"),
    "alligator_gar": lambda: F(body="pike", long=27, high=8, back="39442c", side="74815a", belly="d9d6b4", fin="55603e", tail="round", top="back", coat=["scales"], mark="515d3c", extra=["sword", "teeth"]),
    # coasts
    "herring": lambda: F(long=23, high=7, back="2f5f80", side="b6cbd6", belly="f6fafb", fin="6d90a4"),
    "sardine": lambda: F(long=22, high=5.5, back="2c5a74", side="aec6cf", belly="f5f8f6", fin="7fa0ac", coat=["specks"], mark2="2d4652"),
    "mackerel": lambda: F(body="tuna", long=26, high=7, back="1f6a72", side="a6d0cc", belly="f6fafa", fin="3a7c84", top="two", coat=["bars"], mark="143f4c"),
    "flounder": lambda: flat("97764a", "6b5030", "f0e4c4", "7b5f3a"),
    "haddock": lambda: F(long=26, high=8, back="57506a", side="a9a2b0", belly="f0eef0", fin="5f5870", top="two", coat=["thumb"], mark="2c2836"),
    "sea_bass": lambda: F(long=27, high=8, back="4a5c6c", side="b3c0c6", belly="f6f6f2", fin="66767f", top="spiny", coat=["lines"], mark="8e9da5"),
    "garfish": lambda: F(body="pike", long=27, high=4.6, back="1f7a5a", side="a8d6c0", belly="f4faf5", fin="3f8f72", top="back", extra=["sword"]),
    "wolffish": lambda: F(body="heavy", long=28, high=9, back="3c4a5e", side="74869c", belly="b9c2cc", fin="4a5a70", tail="round", top="long", coat=["bars"], mark="35435a", extra=["jaw", "teeth"]),
    "halibut": lambda: flat("5c6448", "3c442e", "eeeed8", "474e38", long=26, high=17),
    "conger": lambda: F(body="eel", long=30, high=7, back="2c333c", side="5f6b78", belly="d2d4d2", tail="point", top="ribbon", wave=3, eye="b8dcec"),
    "snapper": lambda: F(body="deep", long=25, high=12, back="a82c2c", side="ea6a5a", belly="ffd6c4", fin="c8403a", top="spiny", eye="ffd84a"),
    "parrotfish": lambda: F(body="round", long=25, high=11, back="1f8a90", side="45c8b0", belly="f2a0c0", fin="e868a0", top="long", tail="fan", coat=["scales", "tail eye"], mark="2a9ca8", mark2="f8d848"),
    "lionfish": lambda: F(body="round", long=22, high=9, back="9c3a22", side="e8d8c4", belly="f8eee0", fin="b85a38", top="fans", tail="fan", coat=["bars"], mark="9c3a22"),
    "barracuda": lambda: F(body="pike", long=30, high=6.5, back="3d5f76", side="a9c0ca", belly="f2f6f6", fin="44586a", top="two", coat=["bars"], mark="54768a", extra=["beak", "teeth"]),
    "grouper": lambda: F(body="heavy", long=27, high=13, back="5c3a24", side="a2734a", belly="d8b68a", fin="75492c", top="spiny", tail="round", coat=["blotches", "specks"], mark="6d452a", mark2="ecd0a0", extra=["jaw"]),
    # the deep sea
    "bonito": lambda: F(body="tuna", long=25, high=9, back="22406e", side="9db4cc", belly="f4f6f8", fin="345684", tail="moon", coat=["lines"], mark="4a6a94"),
    "pollock": lambda: F(long=27, high=8, back="3a4a3a", side="8c9c84", belly="eceee2", fin="4f5f4c", top="two", coat=["stripe"], mark="d6dccc"),
    "viperfish": lambda: F(body="pike", long=27, high=6, back="141c30", side="2c3d62", belly="4a6a92", fin="243452", top="back", coat=["specks"], mark2="7ff0e8", extra=["lure", "jaw", "teeth"], eye="a8ffee", glow=True),
    "mahi_mahi": lambda: F(body="heavy", long=29, high=10, back="1f8a6a", side="b6d83c", belly="ffe45a", fin="1f6ab0", top="ribbon", tail="moon", coat=["specks"], mark2="1f78b0"),
    "yellowfin_tuna": lambda: F(body="tuna", long=29, high=11, back="1f2f56", side="a4b2c4", belly="f2f3f0", fin="f8c828", tail="moon", top="tall"),
    "bluefin_tuna": lambda: F(body="tuna", long=30, high=13, back="172444", side="7f90a8", belly="eceef0", fin="2b3d62", tail="moon", top="two"),
    "opah": lambda: F(body="round", long=25, high=17, back="4a5aa0", side="d8768c", belly="f4a89a", fin="e02c2c", tail="moon", top="tall", coat=["specks"], mark2="fbeef4", eye="ffe060"),
    "swordfish": lambda: F(body="tuna", long=24, high=9, back="38304c", side="7c7490", belly="dad6e0", fin="2f2840", tail="moon", top="tall", extra=["sword"], eye="a8c8f0"),
    "sailfish": lambda: F(body="tuna", long=25, high=7, back="1c3a78", side="88a4cc", belly="f0f4f8", fin="3a5cc0", tail="moon", top="sail", coat=["bars"], mark="5c80b8", extra=["sword"]),
    "oarfish": lambda: F(body="eel", long=31, high=4.6, back="8ea4b4", side="dce6ec", belly="ffffff", fin="e03c38", tail="point", top="ribbon", wave=4.2, coat=["specks"], mark2="5c6c84", extra=["crest"]),
    "blue_marlin": lambda: F(body="tuna", long=26, high=10, back="103a80", side="3f7cc4", belly="f0f4fa", fin="1a4a98", tail="moon", top="tall", coat=["bars"], mark="86c4f0", extra=["sword"]),
    "greenland_shark": lambda: F(body="shark", long=31, high=10, back="4a4d4c", side="757a78", belly="a5a8a2", fin="565a59", tail="shark", top="shark", coat=["specks"], mark2="8f9592", eye="c8ecd8"),
    # hidden waters
    "cavefish": lambda: F(long=22, high=7, back="d8a8a4", side="f3d2cc", belly="fff0ec", fin="eab8b2", eye=None),
    "glow_tetra": lambda: F(body="round", long=20, high=8, back="146a78", side="38e0d8", belly="c8fff4", fin="2aa8c0", coat=["stripe"], mark="f0ffff", glow=True),
    "dripstone_sculpin": lambda: F(body="heavy", long=23, high=9, back="6b4c3a", side="9c7658", belly="d2b294", fin="7f5c46", top="spiny", tail="round", coat=["blotches"], mark="5b3f30", extra=["horn"], mark2="b48c6c"),
    "amethyst_char": lambda: F(long=26, high=8, back="5a34a0", side="a478e4", belly="e8d4ff", fin="c89cff", top="spiny", coat=["specks"], mark2="ffd8ff", glow=True, eye="ffffff"),
    "lush_gourami": lambda: F(body="deep", long=23, high=12, back="4a7a24", side="8cc23c", belly="f6b0dc", fin="e878c0", top="long", tail="fan", coat=["bars"], mark="5c9430", extra=["moss"], mark2="b8e85c"),
    "sculk_eel": lambda: F(body="eel", long=30, high=6.5, back="06141c", side="0d2f3c", belly="134a58", fin="0f5060", tail="point", top="ribbon", wave=3.4, coat=["specks"], mark2="35e0e8", eye="b0fff8"),
    "cinderfin": lambda: F(body="round", long=24, high=10, back="221a1c", side="45302c", belly="f0701c", fin="ffa82c", top="spiny", tail="veil", coat=["red belly", "specks"], mark="f0701c", mark2="ffcc44", eye="ffe070"),
    "starfin": lambda: F(long=25, high=8, back="141230", side="342e6c", belly="7c6cc4", fin="f4e48a", tail="veil", top="tall", coat=["specks"], mark2="fff6b0", eye="ffffff"),
    "void_ray": lambda: flat("241440", "b06cf0", "f4d8ff", "4a2a7c", ray=True),
    "chorus_koi": lambda: F(body="round", long=25, high=10, back="e4d4ec", side="f6ecfa", belly="ffffff", fin="c890e0", tail="veil", coat=["blotches", "head"], mark="8a4cb0", extra=["whiskers"], mark2="b890c8", eye="2c1c38"),
    "golden_carp": lambda: F(body="round", long=27, high=12, back="c87c14", side="ffc936", belly="fff2a8", fin="f09a20", top="long", tail="veil", coat=["scales"], mark="e09a1c", extra=["whiskers"], mark2="ffe070", eye="7c1c1c"),
    "the_duke": lambda: F(body="pike", long=31, high=9, back="27361c", side="6c7c38", belly="e4dca4", fin="8c4a24", top="back", coat=["specks"], mark2="ffd84c", extra=["beak", "teeth", "crown"], eye="ff8a2c"),
    "old_whiskers": lambda: F(body="heavy", long=30, high=13, back="262822", side="50503e", belly="a49c7c", fin="38382c", top="two", tail="fan", coat=["blotches"], mark="33342a", extra=["whiskers", "moss", "hook"], mark2="8c9c5c", eye="f4e8a0"),
    "moonscale": lambda: F(body="tuna", long=28, high=10, back="6c86c8", side="d4e2fa", belly="ffffff", fin="a8c0f4", tail="moon", top="tall", coat=["scales"], mark="f8fbff", glow=True, eye="28346c"),
    "frost_king": lambda: F(body="heavy", long=28, high=10, back="3a8cc8", side="a4e0f8", belly="ffffff", fin="d4f4ff", top="spiny", tail="fan", coat=["specks"], mark2="e8f8ff", extra=["crown"], eye="1c4c8c", glow=True),
    "stormcaller": lambda: F(body="tuna", long=28, high=10, back="1c2440", side="48568a", belly="a8b8e0", fin="f4e04c", tail="moon", top="sail", coat=["lines"], mark="fff27c", extra=["sword"], eye="fff8b0"),
    "unknown_fish": None,
}


def unknown():
    """The shape of a fish, for one that nobody here has caught yet."""
    im = np.array(F(body="round", long=25, high=10))
    solid = im[..., 3] > 0
    edge = solid & ~(np.roll(solid, 1, 0) & np.roll(solid, -1, 0) & np.roll(solid, 1, 1) & np.roll(solid, -1, 1))
    im[solid, :3] = rgb("2b3a46")
    im[edge, :3] = rgb("5f7687")
    return Image.fromarray(im)


RAMPS |= {
    k: [rgb(c) for c in v.split()]
    for k, v in {
        "worm": "4a1c20 9c4a4c cc6e68 e8968a ffc4b4",
        "dough": "6b4a20 c09048 dcb46c f0d496 fff0c8",
        "flesh": "6c2c20 c86a4c e88a68 f8ac88 ffd4b8",
        "grilled": "4a2410 94501f b9702f d89448 f2bc70",
        "grub": "4a3a08 b88c14 e8c230 ffe868 ffffc8",
        "silk": "7c8490 c0c8d2 dde4ea f0f4f8 ffffff",
        "soup": "8c5c28 d8a860 ecc888 f8e0b0 fff4d8",
        "stew": "4c1c0c 9c401c c8602c e48848 f8b878",
        "sea": "0a2e3c 155c74 1f7f98 3fa8bc 8adce4",
        "fry": "6c3c0c b87820 dca038 f4c45c ffe89c",
    }.items()
}


def bowl(a, fill):
    a.poly([(4, 16), (28, 16), (25, 25), (20, 29), (12, 29), (7, 25)], "wood", soft=5)
    a.disc(16, 16, 12.4, "wood", ry=4.6, lift=0.8)
    a.disc(16, 16, 10.6, fill, ry=3.5, flat=2)
    return a


def thing(name):
    a = Art()
    if name == "worm":
        a.line([(7, 24), (9, 18), (14, 17), (17, 21), (21, 22), (24, 17), (23, 11), (18, 9)], 3.6, "worm", soft=3)
        a.line([(14, 15.6), (17, 20)], 1.6, "flesh", flat=3)
        a.dots([(18, 8), (17, 9)], "worm", 1)
    elif name == "dough":
        a.disc(13, 14, 9, "dough", soft=6)
        a.disc(24, 24, 4.4, "dough", soft=4)
        a.disc(13.5, 26.5, 2.8, "dough", soft=3)
        a.dots([(9, 11), (15, 9), (18, 15), (11, 17), (14, 13), (25, 25), (22, 23)], "dough", 1)
    elif name == "tin_minnow":
        a.poly([(5, 15), (11, 9), (19, 10), (24, 15), (19, 20), (10, 21)], "steel", soft=5)
        a.poly([(23, 15), (29, 9), (28, 15), (29, 21)], "red", soft=3)
        a.poly([(6, 14), (11, 9), (19, 10), (23, 14)], "sea", soft=3)
        a.disc(10, 14, 1.9, "bone", flat=4)
        a.dots([(9, 14), (10, 14)], "coal", 0)
        a.line([(15, 21), (15, 26), (18, 28), (21, 25)], 1.3, "stone", flat=3)
        a.line([(5, 14), (3, 10)], 1, "stone", flat=3)
    elif name == "cut_bait":
        a.poly([(6, 12), (14, 7), (19, 12), (17, 19), (9, 21)], "flesh", soft=4)
        a.poly([(6, 12), (14, 7), (15, 9), (8, 14)], "stone", flat=3)
        a.poly([(14, 20), (22, 14), (27, 19), (24, 26), (16, 27)], "flesh", soft=4)
        a.poly([(14, 20), (22, 14), (23.4, 16), (16, 22)], "stone", flat=3)
        a.line([(10, 16), (15, 13)], 0.9, "flesh", flat=4)
        a.line([(18, 23), (23, 20)], 0.9, "flesh", flat=4)
    elif name == "glow_grub":
        for x, y, r in ((23, 11, 3.8), (20.5, 14.5, 4.6), (16.5, 17.5, 5), (12, 19.5, 4.6), (8.5, 21, 3.6)):
            a.disc(x, y, r, "grub", soft=3)
        a.dots([(24, 9), (25, 10), (22, 9)], "coal", 1)
        for x in (10, 14, 18):
            a.line([(x, 24), (x - 1, 26)], 1, "grub", flat=1)
    elif name == "golden_spinner":
        a.line([(16, 2), (16, 12)], 1, "stone", flat=3)
        a.disc(16, 13, 6.4, "gold", ry=8.4, soft=5)
        a.poly([(13, 8), (15, 7), (13.6, 17), (12, 15)], "gold", flat=4)
        a.disc(16, 22.4, 1.9, "red", flat=3)
        a.line([(16, 24), (16, 27), (19, 30), (22, 27)], 1.2, "steel", flat=3)
        a.line([(16, 27), (13, 30), (10, 27)], 1.2, "steel", flat=3)
        a.poly([(14, 22), (9, 27), (13, 26)], "briar", flat=3)
    elif name in ("silk_line", "steel_line"):
        k = "silk" if name == "silk_line" else "steel"
        a.disc(16, 8, 9, "wood", ry=3.4, lift=0.6)
        a.disc(16, 25, 9, "wood", ry=3.4)
        a.poly([(8.5, 9), (23.5, 9), (23.5, 24), (8.5, 24)], k, soft=5)
        for y in (11, 14, 17, 20, 23):
            a.line([(9, y), (23, y + 1)], 0.8, k, flat=1)
        a.disc(16, 7.6, 7.4, "wood", ry=2.4, lift=1)
        a.line([(23, 22), (27, 25), (26, 30)], 0.9, k, flat=3)
    elif name in ("iron_reel", "diamond_reel"):
        k = "steel" if name == "iron_reel" else "tide"
        a.line([(16, 16), (26, 24)], 2.4, "stone")
        a.disc(27, 25, 2.8, "wood", lift=0.6)
        a.disc(14.5, 15, 11, k, soft=5)
        a.ring(14.5, 15, 8, 2, k, lift=-1)
        for t in range(0, 360, 60):
            a.disc(14.5 + 5.2 * math.cos(math.radians(t)), 15 + 5.2 * math.sin(math.radians(t)), 1.2, "coal", flat=1)
        a.disc(14.5, 15, 2.6, "gold", lift=0.8)
        a.poly([(5, 2), (24, 2), (22, 5), (7, 5)], "stone")
    elif name in ("barbed_hook", "golden_hook"):
        k = "steel" if name == "barbed_hook" else "gold"
        a.ring(20, 5.5, 3.4, 1.6, k)
        a.line([(20, 9), (20, 20), (17, 26), (11, 26), (8, 21), (8, 17)], 2.6, k, soft=3)
        a.poly([(8, 12), (4.6, 19), (8.6, 18), (13, 20)], k, lift=0.6)
        if k == "gold":
            a.poly([(20, 9), (26, 12), (28, 19), (23, 17)], "red", lift=0.4)
            a.poly([(20, 9), (17, 14), (20, 18), (22, 14)], "bone")
        else:
            a.line([(20, 12), (23, 14)], 1.3, k)
    elif name in ("fillet", "grilled_fillet"):
        k = "flesh" if name == "fillet" else "grilled"
        a.poly([(4, 19), (9, 10), (19, 6), (27, 9), (27, 16), (20, 23), (9, 26)], k, soft=5)
        for x in (8, 13, 18):
            a.line([(x, 24 - x * 0.15), (x + 3, 17 - x * 0.15), (x + 7, 9.5 + x * 0.05)], 1.0, k, flat=4 if k == "flesh" else 1)
        if k == "grilled":
            a.poly([(21, 20), (27, 17), (29, 23), (24, 27)], "gold", lift=0.6)
            a.line([(23, 22), (27, 21)], 0.9, "bone", flat=4)
        else:
            a.line([(4, 20), (9, 26.6), (20, 23.6), (27, 16.6)], 1.4, "stone", flat=3)
    elif name == "chowder":
        bowl(a, "soup")
        a.disc(12, 15.6, 2, "flesh", ry=1.4, flat=3)
        a.disc(19, 17, 2.2, "flesh", ry=1.4, flat=3)
        a.dots([(15, 14), (16, 18), (22, 15), (9, 17)], "leaf", 3)
        a.dots([(14, 17), (21, 14), (18, 14)], "gold", 3)
    elif name == "anglers_stew":
        bowl(a, "stew")
        a.poly([(10, 15), (17, 9), (23, 6), (21, 11), (25, 11), (20, 15), (14, 18)], "sea", soft=3, lift=0.5)
        a.dots([(12, 16), (13, 16)], "coal", 0)
        a.dots([(9, 17), (18, 18), (23, 16)], "leaf", 3)
        a.dots([(21, 17), (15, 19)], "gold", 3)
    elif name == "fish_and_chips":
        for x, y in ((9, 9), (13, 6), (22, 7), (25, 10), (18, 5)):
            a.line([(x, y), (x + (16 - x) * 0.25, 20)], 2.4, "fry", soft=2)
        a.poly([(8, 18), (11, 10), (18, 8), (22, 12), (21, 19)], "grilled", soft=4)
        a.poly([(4, 15), (28, 15), (22, 30), (10, 30)], "paper", soft=5)
        for x in (9, 14, 19):
            a.line([(x, 18), (x + 2, 27)], 0.9, "red", flat=3)
    elif name == "log":
        a.poly([(6, 4), (24, 4), (26, 6), (26, 28), (8, 28), (6, 26)], "sea", soft=5)
        a.poly([(9, 25), (26, 25), (26, 28), (9, 28)], "paper", flat=3)
        a.poly([(6, 4), (9, 4), (9, 28), (6, 26)], "leather", lift=0.3)
        a.poly([(11.5, 14.5), (15, 11.5), (19, 12), (21, 14.5), (24, 12), (24, 17.5), (21, 15.5), (18.6, 18), (14.6, 18)], "gold", lift=0.8, soft=2)
        a.dots([(14, 14)], "coal", 0)
        a.line([(12, 8), (22, 8)], 1, "gold", flat=3)
        a.line([(12, 21.6), (22, 21.6)], 1, "gold", flat=3)
    else:
        raise KeyError(name)
    return a.image()


THINGS = ["worm", "dough", "tin_minnow", "cut_bait", "glow_grub", "golden_spinner", "silk_line", "steel_line", "iron_reel", "diamond_reel", "barbed_hook", "golden_hook", "fillet", "grilled_fillet", "chowder", "fish_and_chips", "anglers_stew", "log"]


def main():
    assets = ROOT / "assets"
    assets.mkdir(exist_ok=True)
    all_ = {n: (unknown() if draw is None else draw()) for n, draw in FISH.items()} | {n: thing(n) for n in THINGS}
    for n, im in all_.items():
        im.save(assets / f"{n}.png", optimize=True)
    lines = "\n".join(f'    ("{n}", include_bytes!("../assets/{n}.png")),' for n in all_)
    (ROOT / "src/art.rs").write_text(
        f"""//! The pictures, drawn by `tools/gen_creel.py`, which writes this list too.

pub static ART: &[(&str, &[u8])] = &[
{lines}
];

pub fn art(name: &str) -> &'static [u8] {{
    ART.iter().find(|a| a.0 == name).unwrap_or_else(|| panic!("no picture {{name}}")).1
}}
"""
    )
    if len(sys.argv) > 1:
        z, per = 4, 12
        sheet = Image.new("RGBA", (per * 36 * z, math.ceil(len(all_) / per) * 36 * z), (139, 139, 139, 255))
        for i, im in enumerate(all_.values()):
            big = im.resize((N * z, N * z), Image.NEAREST)
            sheet.alpha_composite(big, ((i % per * 36 + 2) * z, (i // per * 36 + 2) * z))
        sheet.save(sys.argv[1])


if __name__ == "__main__":
    main()
