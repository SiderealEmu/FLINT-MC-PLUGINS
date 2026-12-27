#!/usr/bin/env python3
"""Draws every weapon of the Armsmaster plugin, and writes the table of them.

    python3 tools/armsmaster/gen_art.py            # plugins/armsmaster/assets/*.png and src/art.rs
    python3 tools/armsmaster/gen_art.py sheet.png  # one picture of them all as well

A weapon lies along the picture's diagonal, from the grip (lower left, t = 0) to the tip (upper
right, t = 1); s goes across it, to the lower right. All shapes are drawn here, from nothing.
Needs Pillow.
"""
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2] / "plugins/armsmaster"
N = 32

# From the outline to the brightest light.
RAMPS = {
    "iron": "2b2e36 6b717d 98a0ab c9ced6 f4f6f8",
    "diamond": "0b4046 1c8b89 2fc3b6 6eecd9 d6fff4",
    "netherite": "19151a 38323a 4e4650 6d6470 95899a",
    "gold": "5a3308 b5750e e8ab1f fcd95a fff7c0",
    "wood": "2a1a0c 5a3a1a 7d5428 a0713a c0935a",
    "dark": "17100e 33241f 4a352c 624a3d 7d6250",
    "leather": "2c1510 5f2e22 84452f a5613f c08560",
    "red": "3a0a10 7c1420 b3232c de4b3c ff9670",
    "crimson": "2a0512 5e0b24 96133a cf2f55 ff7f94",
    "ember": "3b0f06 9a2c0a e05a12 ffa02a fff0a0",
    "coal": "120d10 2a2226 40343a 5b4a4e 7a6668",
    "frost": "163457 3f7fb8 7cc0e6 b9e8fa f7ffff",
    "storm": "1b1a4a 3a3fa0 5f7ee8 9cc8ff f2fbff",
    "void": "150a26 34175c 5a2b96 8f55d0 d9a8ff",
    "venom": "12260c 2c5a16 53932a 8fce48 dcff9a",
    "bone": "3d3527 8a7d63 b9ab8b ddd2b4 fbf6e4",
    "moon": "20263c 55608a 8c9ac4 c4cfec ffffff",
    "tide": "06303a 0f6675 1f9aa0 62d0c4 d2fff0",
    "leaf": "1c2a0c 45611c 6b8c2c 9dba48 d8e88c",
    "autumn": "3a1606 8c3a0e c8641a f09a3a ffdc8a",
    "stone": "26262a 505058 74747c 9c9ca2 c8c8cc",
    "sun": "6a3a06 d08a14 ffc53a ffe98a ffffe8",
    "copper": "3c1a10 8c4630 bf6a48 e0956c ffc9a4",
    "rose": "3f1026 8f2c56 c85684 ec90b0 ffd8e6",
}
RAMPS = {k: [tuple(int(c[i : i + 2], 16) for i in (0, 2, 4)) + (255,) for c in v.split()] for k, v in RAMPS.items()}


class Art:
    def __init__(self, scale=1.0):
        self.px = {}  # (x, y) -> (ramp, shade or None, group)
        self.group = 0
        self.scale = scale

    def ts(self, x, y):
        """Where the middle of a pixel is."""
        u, v = (x + 0.5) / N, 1 - (y + 0.5) / N
        return (u + v) / 2 / self.scale, (u - v) / 2 / self.scale

    def fill(self, inside, ramp, shade=None):
        """Pixels where `inside(t, s)`; `shade(t, s)` is 0 (dark) to 1 (light)."""
        self.group += 1
        for y in range(N):
            for x in range(N):
                t, s = self.ts(x, y)
                if inside(t, s):
                    self.px[x, y] = (ramp, shade(t, s) if shade else None, self.group)

    def poly(self, points, ramp, shade=None):
        self.fill(lambda t, s: within(points, t, s), ramp, shade)

    def ribbon(self, line, widths, ramp, shade=None):
        """A band along points (t, s), as wide as `widths` says (interpolated)."""
        pts = curve(line)
        ws = [lerp_list(widths, i / (len(pts) - 1)) for i in range(len(pts))]
        left, right = [], []
        for i, (t, s) in enumerate(pts):
            a, b = pts[max(i - 1, 0)], pts[min(i + 1, len(pts) - 1)]
            d = math.hypot(b[0] - a[0], b[1] - a[1]) or 1
            nt, ns = -(b[1] - a[1]) / d, (b[0] - a[0]) / d
            left.append((t + nt * ws[i] / 2, s + ns * ws[i] / 2))
            right.append((t - nt * ws[i] / 2, s - ns * ws[i] / 2))
        self.poly(left + right[::-1], ramp, shade)

    def disc(self, t, s, r, ramp, shade=None):
        self.fill(lambda a, b: math.hypot(a - t, b - s) <= r, ramp, shade or (lambda a, b: 0.5 - (b - s) / r * 0.5 + (a - t) / r * 0.3))

    def ring(self, t, s, r, w, ramp):
        self.fill(lambda a, b: r - w <= math.hypot(a - t, b - s) <= r, ramp)

    def rod(self, t0, t1, ramp, w=0.075, wrap=None):
        """A straight shaft: light on its upper left; `wrap` winds another colour round it."""
        w /= self.scale
        self.fill(lambda t, s: t0 <= t <= t1 and abs(s) <= w / 2, ramp, lambda t, s: 0.85 if s < -0.008 else 0.45 if s < 0.012 else 0.1)
        if wrap:
            self.fill(lambda t, s: t0 <= t <= t1 and abs(s) <= w / 2 and int((t - s * 0.8) / 0.045) % 2 == 0, wrap, lambda t, s: 0.8 if s < 0 else 0.35)

    def dot(self, t, s, ramp, shade=4):
        x, y = int((t + s) * self.scale * N), int((1 - (t - s) * self.scale) * N)
        if 0 <= x < N and 0 <= y < N:
            self.px[x, y] = (ramp, shade / 4, -1)

    def image(self):
        im = Image.new("RGBA", (N, N))
        for (x, y), (ramp, shade, group) in self.px.items():
            r = RAMPS[ramp]
            # Which sides are open to nothing.
            up = (x, y - 1) not in self.px or (x - 1, y) not in self.px
            down = (x, y + 1) not in self.px or (x + 1, y) not in self.px
            # The seam to a part that lies on top.
            seam = any(self.px.get((x + dx, y + dy), (0, 0, group))[2] > group for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
            if group == -1:
                c = r[round(shade * 4)]
            elif down:
                c = r[0]
            elif up:
                c = r[1] if shade is None or shade < 0.7 else r[2]
            else:
                v = 0.6 if shade is None else min(max(shade, 0), 1)
                c = r[1 + round(v * 3)]
                if seam:
                    c = r[1]
            im.putpixel((x, y), c)
        return im


def within(points, t, s):
    inside = False
    for (t0, s0), (t1, s1) in zip(points, points[1:] + points[:1]):
        if (s0 > s) != (s1 > s) and t < (t1 - t0) * (s - s0) / (s1 - s0) + t0:
            inside = not inside
    return inside


def lerp_list(vals, k):
    p = k * (len(vals) - 1)
    i = min(int(p), len(vals) - 2)
    return vals[i] + (vals[i + 1] - vals[i]) * (p - i)


def curve(line, n=40):
    """Catmull-Rom through the points."""
    if len(line) == 2:
        return [tuple(lerp_list([a, b], i / n) for a, b in zip(*line)) for i in range(n + 1)]
    out = []
    p = [line[0]] + list(line) + [line[-1]]
    for i in range(1, len(p) - 2):
        for k in range(12):
            u = k / 12
            out.append(tuple(0.5 * (2 * p[i][j] + (p[i + 1][j] - p[i - 1][j]) * u + (2 * p[i - 1][j] - 5 * p[i][j] + 4 * p[i + 1][j] - p[i + 2][j]) * u * u + (3 * p[i][j] - p[i - 1][j] - 3 * p[i + 1][j] + p[i + 2][j]) * u**3) for j in (0, 1)))
    return out + [line[-1]]


def bevel(axis=lambda t: 0.0, wide=0.08):
    """A blade with a ridge: light on its upper left half."""
    return lambda t, s: 0.95 if s < axis(t) - wide * 0.12 else 0.62 if s < axis(t) + wide * 0.2 else 0.25


def edge(axis, light=1):
    """A single edge: light along one side."""
    return lambda t, s: 1.0 if (s - axis(t)) * light > 0.012 else 0.4


# ---------- the kinds; v: 0 a plain one, 1 and 2 the two famous ones ----------
# m: the blade, h: the handle, g: the guard and fittings, x: what is special about it.


def dagger(a, v, m, h, g, x):
    a.rod(0.12, 0.38, h, 0.085, wrap=x if v else None)
    a.disc(0.12, 0, 0.055, g)
    if v == 1:  # a crescent for a guard
        a.ribbon([(0.52, -0.19), (0.42, -0.1), (0.39, 0), (0.42, 0.1), (0.52, 0.19)], [0.02, 0.08, 0.1, 0.08, 0.02], g)
        a.ribbon([(0.42, 0), (0.62, -0.01), (0.8, 0.02), (0.95, 0.09)], [0.14, 0.15, 0.12, 0.02], m, bevel())
    elif v == 2:  # a waved blade
        a.poly([(0.36, -0.16), (0.42, -0.16), (0.43, 0.16), (0.37, 0.16)], g)
        a.ribbon([(0.42, 0), (0.54, 0.035), (0.66, -0.035), (0.78, 0.035), (0.94, 0)], [0.15, 0.14, 0.13, 0.1, 0.02], m, bevel())
        a.dot(0.55, 0.03, x), a.dot(0.67, -0.03, x)
    else:
        a.poly([(0.37, -0.14), (0.44, -0.14), (0.44, 0.14), (0.37, 0.14)], g)
        a.poly([(0.43, -0.075), (0.8, -0.065), (0.93, 0), (0.8, 0.065), (0.43, 0.075)], m, bevel())


def sickle(a, v, m, h, g, x):
    a.rod(0.08, 0.46, h, 0.08)
    a.disc(0.1, 0, 0.05, g)
    if v == 1:
        a.ribbon([(0.44, 0.02), (0.6, 0.16), (0.8, 0.12), (0.88, -0.06), (0.8, -0.24), (0.62, -0.33)], [0.08, 0.14, 0.15, 0.13, 0.09, 0.01], m, lambda t, s: 0.95 if math.hypot(t - 0.64, s + 0.06) < 0.19 else 0.35)
        a.ribbon([(0.62, 0.2), (0.74, 0.27)], [0.08, 0.01], m)
    elif v == 2:
        a.ribbon([(0.44, 0.0), (0.58, 0.13), (0.78, 0.13), (0.92, 0.0), (0.93, -0.18)], [0.08, 0.13, 0.13, 0.1, 0.01], m, lambda t, s: 0.95 if math.hypot(t - 0.68, s + 0.05) < 0.17 else 0.35)
        for t, s in ((0.6, 0.2), (0.76, 0.21), (0.9, 0.11)):
            a.ribbon([(t - 0.03, s - 0.03), (t + 0.05, s + 0.07)], [0.07, 0.01], m)
    else:
        a.ribbon([(0.44, 0.01), (0.58, 0.13), (0.77, 0.11), (0.85, -0.04), (0.78, -0.22)], [0.07, 0.12, 0.12, 0.1, 0.01], m, lambda t, s: 0.95 if math.hypot(t - 0.64, s + 0.04) < 0.16 else 0.35)
    a.poly([(0.42, -0.06), (0.49, -0.06), (0.49, 0.06), (0.42, 0.06)], g)


def katana(a, v, m, h, g, x):
    ax = lambda t: 0.06 * ((t - 0.3) / 0.7) ** 2 * 1.6 - 0.01
    a.rod(0.03, 0.29, h, 0.075, wrap=x)
    w = [0.075, 0.075, 0.075, 0.07, 0.05, 0.01] if v != 2 else [0.08, 0.09, 0.1, 0.11, 0.09, 0.01]
    a.ribbon([(t, ax(t)) for t in (0.3, 0.45, 0.6, 0.75, 0.9, 0.98)], w, m, edge(ax))
    if v == 1:
        for k in range(5):
            a.dot(0.4 + k * 0.1, ax(0.4 + k * 0.1) + (0.02 if k % 2 else 0), x)
    if v == 2:
        a.ribbon([(0.04, 0.0), (0.02, 0.1), (0.1, 0.18)], [0.05, 0.05, 0.02], x)
    a.poly([(0.28, -0.085), (0.33, -0.085), (0.33, 0.085), (0.28, 0.085)], g)


def claymore(a, v, m, h, g, x):
    a.rod(0.04, 0.27, h, 0.08, wrap=x if v else None)
    a.disc(0.05, 0, 0.05, g)
    if v == 1:  # a headsman's, broad to the end
        a.poly([(0.3, -0.085), (0.42, -0.1), (0.88, -0.12), (0.93, -0.02), (0.96, 0.11), (0.42, 0.1), (0.3, 0.085)], m, bevel(wide=0.1))
        a.poly([(0.25, -0.2), (0.33, -0.17), (0.33, 0.17), (0.25, 0.2), (0.3, 0.1), (0.3, -0.1)], g)
        for k in (0.45, 0.55, 0.65):
            a.dot(k, 0.0, x, 1)
        a.disc(0.31, 0, 0.045, x)
    elif v == 2:  # cracked, with fire in the cracks
        a.poly([(0.3, -0.09), (0.5, -0.13), (0.52, -0.08), (0.68, -0.13), (0.72, -0.08), (0.86, -0.1), (0.98, 0), (0.86, 0.1), (0.74, 0.08), (0.7, 0.13), (0.54, 0.09), (0.5, 0.13), (0.3, 0.09)], m, bevel(wide=0.1))
        for k, t in enumerate((0.36, 0.41, 0.46, 0.51, 0.56, 0.61, 0.66, 0.71, 0.76, 0.81, 0.86)):
            a.dot(t, 0.018 if k % 3 == 0 else -0.012 if k % 3 == 1 else 0.0, x, 3 if k % 2 else 4)
        a.ribbon([(0.38, -0.23), (0.29, -0.1), (0.27, 0), (0.29, 0.1), (0.38, 0.23)], [0.02, 0.07, 0.09, 0.07, 0.02], g)
    else:
        a.poly([(0.3, -0.075), (0.84, -0.075), (0.97, 0), (0.84, 0.075), (0.3, 0.075)], m, bevel(wide=0.1))
        a.poly([(0.27, -0.2), (0.33, -0.2), (0.33, 0.2), (0.27, 0.2)], g)


def rapier(a, v, m, h, g, x):
    a.rod(0.05, 0.25, h, 0.07)
    a.disc(0.06, 0, 0.045, g)
    a.rod(0.27, 0.98, m, 0.052)
    if v == 1:
        a.ribbon([(0.36, -0.2), (0.3, -0.12), (0.28, 0), (0.3, 0.12), (0.2, 0.17), (0.08, 0.1)], [0.02, 0.06, 0.09, 0.07, 0.05, 0.03], g)
        for t, s in ((0.42, -0.05), (0.5, 0.05), (0.58, -0.04)):
            a.ribbon([(t, 0), (t + 0.06, s * 1.7)], [0.05, 0.01], m)
    elif v == 2:
        a.disc(0.29, 0, 0.11, g)
        a.disc(0.3, 0, 0.05, x)
        a.ribbon([(0.24, 0.08), (0.14, 0.13), (0.06, 0.04)], [0.05, 0.04, 0.04], g)
    else:
        a.ribbon([(0.32, -0.14), (0.28, 0), (0.29, 0.12), (0.18, 0.13), (0.07, 0.04)], [0.03, 0.09, 0.08, 0.045, 0.04], g)


def cutlass(a, v, m, h, g, x):
    ax = lambda t: 0.09 - 1.1 * (t - 0.62) ** 2
    a.rod(0.1, 0.32, h, 0.08)
    a.ribbon([(t, ax(t) - 0.02) for t in (0.33, 0.48, 0.64, 0.8, 0.95)], [0.1, 0.13, 0.16, 0.17, 0.01], m, edge(ax))
    if v == 1:
        for t in (0.46, 0.56, 0.66, 0.76):
            a.ribbon([(t, ax(t) - 0.08), (t + 0.03, ax(t) - 0.15)], [0.07, 0.01], m)
    if v == 2:
        for t in (0.45, 0.55, 0.65, 0.75):
            a.dot(t, ax(t) - 0.04, x)
        a.disc(0.1, 0, 0.06, x)
    a.ribbon([(0.36, -0.14), (0.33, 0), (0.32, 0.11), (0.2, 0.15), (0.09, 0.05)], [0.05, 0.08, 0.08, 0.055, 0.05], g)


def glaive(a, v, m, h, g, x):
    a.rod(0.02, 0.62, h, 0.06)
    ax = lambda t: 0.05 - 1.4 * (t - 0.76) ** 2
    if v == 1:
        a.ribbon([(0.6, 0), (0.7, 0.05), (0.82, 0.04), (0.92, -0.02), (0.99, -0.1)], [0.08, 0.16, 0.15, 0.1, 0.01], m, edge(ax))
        a.ribbon([(0.66, -0.03), (0.72, -0.12), (0.82, -0.17)], [0.07, 0.06, 0.01], m)
        for t in (0.68, 0.75, 0.82):
            a.dot(t, 0.02, x)
    elif v == 2:
        a.ribbon([(0.6, 0), (0.7, 0.05), (0.82, 0.05), (0.97, -0.06)], [0.08, 0.17, 0.16, 0.01], m, edge(ax))
        for t, s in ((0.56, 0.07), (0.52, 0.1), (0.54, -0.07)):
            a.ribbon([(0.6, 0), (t, s)], [0.04, 0.05], x)
    else:
        a.ribbon([(0.6, 0), (0.7, 0.04), (0.82, 0.04), (0.96, -0.05)], [0.08, 0.14, 0.13, 0.01], m, edge(ax))
    a.poly([(0.57, -0.05), (0.63, -0.05), (0.63, 0.05), (0.57, 0.05)], g)
    a.poly([(0.0, -0.04), (0.06, -0.04), (0.06, 0.04), (0.0, 0.04)], g)


def halberd(a, v, m, h, g, x):
    a.rod(0.02, 0.8, h, 0.06, wrap=x if v == 1 else None)
    if v == 2:  # a winged spear
        a.poly([(0.68, -0.03), (0.8, -0.08), (0.99, 0), (0.8, 0.08), (0.68, 0.03)], m, bevel())
        a.ribbon([(0.66, 0.02), (0.68, 0.14), (0.82, 0.22)], [0.07, 0.07, 0.01], g)
        a.ribbon([(0.66, -0.02), (0.68, -0.14), (0.82, -0.22)], [0.07, 0.07, 0.01], g)
        a.disc(0.67, 0, 0.045, x)
    else:
        big = 1.25 if v else 1.0
        a.poly([(0.8, -0.05), (0.99, 0), (0.8, 0.05)], m, bevel())
        a.poly([(0.66, 0.02), (0.6, 0.17 * big), (0.7, 0.2 * big), (0.82, 0.17 * big), (0.78, 0.02)], m, lambda t, s: 0.95 if s > 0.12 * big else 0.45)
        a.ribbon([(0.72, -0.02), (0.73, -0.11 * big), (0.67, -0.19 * big)], [0.09, 0.07, 0.01], m)
        a.poly([(0.64, -0.045), (0.82, -0.045), (0.82, 0.045), (0.64, 0.045)], g)
    a.poly([(0.0, -0.04), (0.05, -0.04), (0.05, 0.04), (0.0, 0.04)], g)


def battlestaff(a, v, m, h, g, x):
    if v == 1:  # grown, not made
        a.ribbon([(0.03, 0.02), (0.25, -0.02), (0.5, 0.02), (0.75, -0.02), (0.9, 0.03)], [0.07, 0.075, 0.07, 0.08, 0.09], h, lambda t, s: 0.8 if s < 0 else 0.3)
        a.ribbon([(0.82, 0.0), (0.93, 0.1), (0.97, 0.0), (0.9, -0.07)], [0.06, 0.06, 0.05, 0.02], h)
        for t, s in ((0.3, -0.06), (0.62, 0.07), (0.8, -0.08), (0.95, 0.1)):
            a.disc(t, s, 0.04, x)
        return
    a.rod(0.03, 0.97, h, 0.065)
    for t in (0.1, 0.9):
        a.poly([(t - 0.09, -0.05), (t + 0.09, -0.05), (t + 0.09, 0.05), (t - 0.09, 0.05)], m, bevel())
    a.rod(0.42, 0.58, x if v else "leather", 0.075)
    if v == 2:
        a.ring(0.86, 0, 0.13, 0.04, g)
        a.ring(0.14, 0, 0.13, 0.04, g)


def doubleaxe(a, v, m, h, g, x):
    a.rod(0.03, 0.92, h, 0.075, wrap=x if v else None)
    for d in (-1, 1):
        if v == 1:
            pts = [(0.66, 0.02), (0.52, 0.15), (0.6, 0.27), (0.75, 0.24), (0.9, 0.29), (0.94, 0.13), (0.8, 0.02)]
        elif v == 2:
            pts = [(0.66, 0.02), (0.54, 0.2), (0.62, 0.25), (0.68, 0.19), (0.74, 0.29), (0.8, 0.19), (0.87, 0.25), (0.92, 0.18), (0.8, 0.02)]
        else:
            pts = [(0.68, 0.02), (0.57, 0.17), (0.66, 0.24), (0.74, 0.255), (0.82, 0.24), (0.9, 0.17), (0.79, 0.02)]
        a.poly([(t, s * d) for t, s in pts], m, lambda t, s: 0.95 if abs(s) > 0.17 else 0.4 if d > 0 else 0.6)
    a.poly([(0.66, -0.05), (0.82, -0.05), (0.82, 0.05), (0.66, 0.05)], g)
    a.disc(0.74, 0, 0.04, x if v else g)
    a.disc(0.05, 0, 0.045, g)


def greathammer(a, v, m, h, g, x):
    a.rod(0.03, 0.72, h, 0.075, wrap=x if v else None)
    a.disc(0.05, 0, 0.045, g)
    if v == 1:  # a boulder in a cage
        a.poly([(0.6, -0.2), (0.7, -0.27), (0.9, -0.24), (0.96, -0.08), (0.95, 0.12), (0.88, 0.25), (0.7, 0.27), (0.6, 0.18)], m, lambda t, s: 0.8 - (s + 0.25) * 1.2 + (int(t * 20) * 7 + int(s * 20) * 3) % 4 * 0.08)
        for t, s in ((0.7, -0.12), (0.76, -0.04), (0.74, 0.05), (0.8, 0.1), (0.86, 0.06), (0.88, -0.06)):
            a.dot(t, s, x, 4), a.dot(t + 0.03, s, x, 3)
    elif v == 2:  # an anvil
        a.poly([(0.64, -0.12), (0.72, -0.1), (0.76, -0.3), (0.92, -0.22), (0.92, 0.26), (0.78, 0.26), (0.72, 0.1), (0.64, 0.12)], m, lambda t, s: 0.9 if t > 0.84 else 0.45)
        for s in (-0.12, 0.0, 0.12):
            a.dot(0.84, s, x)
    else:
        a.poly([(0.66, -0.2), (0.88, -0.2), (0.88, 0.2), (0.66, 0.2)], m, lambda t, s: 0.85 - (s + 0.2) * 1.4)
        a.poly([(0.64, -0.25), (0.9, -0.25), (0.9, -0.16), (0.64, -0.16)], g)
        a.poly([(0.64, 0.16), (0.9, 0.16), (0.9, 0.25), (0.64, 0.25)], g)


def flail(a, v, m, h, g, x):
    a.rod(0.05, 0.5, h, 0.08, wrap=x if v else None)
    a.poly([(0.46, -0.05), (0.53, -0.05), (0.53, 0.05), (0.46, 0.05)], g)
    for t, s in ((0.56, 0.03), (0.61, 0.07), (0.64, 0.12)):
        a.disc(t, s, 0.024, "iron")
    t, s = 0.72, 0.2
    r = 0.125
    if v == 1:  # a bell
        a.poly([(0.68, 0.06), (0.76, 0.1), (0.84, 0.24), (0.86, 0.32), (0.6, 0.3), (0.6, 0.2)], m, lambda t, s: 0.9 - (s - 0.05) * 2.2)
        a.disc(0.74, 0.32, 0.04, x)
        return
    for k in range(8):
        d = k * math.pi / 4 + 0.2
        long = 1.75 if v == 2 and k % 2 == 0 else 1.45
        a.ribbon([(t, s), (t + math.cos(d) * r * long, s + math.sin(d) * r * long)], [0.09, 0.01], x if v == 2 else m)
    a.disc(t, s, r, m)


def claws(a, v, m, h, g, x):
    long = [0.86, 0.95, 0.86] if v != 2 else [0.9, 0.97, 0.9]
    for k, s in enumerate((-0.15, 0, 0.15)):
        bend = s * (0.4 if v != 2 else -0.3)
        w = [0.085, 0.09, 0.07, 0.01] if v != 1 else [0.1, 0.12, 0.1, 0.02]
        a.ribbon([(0.4, s), (0.58, s + bend * 0.8), (0.74, s + bend * 0.6), (long[k], s - bend * 0.1)], w, m, lambda t, u, s=s: 0.9 if u < s else 0.4)
    a.poly([(0.32, -0.23), (0.46, -0.22), (0.46, 0.22), (0.32, 0.23)], g, lambda t, s: 0.8 - (s + 0.2) * 1.3)
    if v:
        for s in (-0.15, 0, 0.15):
            a.dot(0.39, s, x)
    a.poly([(0.12, -0.13), (0.32, -0.17), (0.32, 0.17), (0.12, 0.13)], h, lambda t, s: 0.8 - (s + 0.15) * 1.5)
    a.poly([(0.17, -0.15), (0.22, -0.155), (0.22, 0.155), (0.17, 0.15)], x if v else g)


def scythe(a, v, m, h, g, x):
    a.ribbon([(0.02, 0.05), (0.25, -0.02), (0.5, 0.03), (0.86, 0.0)], [0.065, 0.065, 0.065, 0.07], h, lambda t, s: 0.75 if s < 0.01 else 0.3)
    a.ribbon([(0.4, 0.02), (0.41, 0.1)], [0.05, 0.05], h)
    pts = [(0.86, -0.04), (0.92, 0.1), (0.85, 0.28), (0.66, 0.4)]
    w = [0.1, 0.13, 0.1, 0.01]
    if v == 1:
        pts, w = [(0.84, -0.1), (0.93, 0.06), (0.88, 0.27), (0.7, 0.42), (0.6, 0.42)], [0.06, 0.16, 0.15, 0.08, 0.01]
    if v == 2:
        pts, w = [(0.86, -0.12), (0.92, 0.06), (0.87, 0.25), (0.66, 0.38)], [0.04, 0.14, 0.13, 0.01]
        a.ribbon([(0.8, 0.02), (0.78, 0.14), (0.66, 0.22)], [0.07, 0.07, 0.01], m)
    a.ribbon(pts, w, m, lambda t, s: 0.95 if math.hypot(t - 0.62, s - 0.08) < 0.27 else 0.35)
    a.disc(0.86, 0, 0.055, x if v else g)
    if v == 1:
        for t, s in ((0.3, -0.05), (0.6, 0.07), (0.7, -0.05)):
            a.disc(t, s, 0.035, x)


def whip(a, v, m, h, g, x):
    line = [(0.36, 0), (0.55, -0.13), (0.76, -0.1), (0.8, 0.08), (0.62, 0.13), (0.56, 0.24), (0.66, 0.33)]
    a.ribbon(line, [0.07, 0.065, 0.06, 0.055, 0.05, 0.045, 0.02], m, lambda t, s: 0.75 if (int((t + s) * 28)) % 2 else 0.35)
    if v == 1:
        a.poly([(0.61, 0.28), (0.72, 0.28), (0.78, 0.38), (0.66, 0.4)], m)
        a.dot(0.69, 0.33, "red", 3)
    if v == 2:
        for t, s in ((0.5, -0.1), (0.66, -0.13), (0.8, -0.02), (0.72, 0.12), (0.57, 0.18), (0.62, 0.3)):
            a.dot(t, s, x)
            a.dot(t + 0.02, s, x, 3)
    a.rod(0.1, 0.38, h, 0.085, wrap=x if v else None)
    a.disc(0.1, 0, 0.055, g)
    a.poly([(0.34, -0.06), (0.4, -0.06), (0.4, 0.06), (0.34, 0.06)], g)


def bow_with(a, v, m, h, g, x, drawn, wide, deep, thick):
    """The bow bends towards the upper right; `drawn` pulls the string to the lower left."""
    top = 0.76
    deep = deep + drawn * 0.05
    ends = top - deep
    pull = ends - drawn * 0.36
    for d in (-1, 1):
        a_, b_ = (ends + 0.01, d * wide), (pull, 0)
        a.ribbon([a_, b_], [0.026, 0.026], "bone", lambda t, s: 0.8)
    if drawn:
        a.rod(pull, top + 0.12, "wood", 0.035)
        a.poly([(top + 0.08, -0.05), (top + 0.18, 0), (top + 0.08, 0.05)], "iron")
    line = [(ends + deep * (1 - (k / 4) ** 2 * (1.0 if v != 1 else abs(k) / 4)), k / 4 * wide) for k in range(-4, 5)]
    if v == 2:
        line[0] = (line[0][0] + 0.07, line[0][1] * 1.08)
        line[-1] = (line[-1][0] + 0.07, line[-1][1] * 1.08)
    a.ribbon(line, [thick * 0.35, thick, thick * 1.1, thick, thick * 0.35], m, lambda t, s: 0.8 if math.hypot(t - ends + 0.1, s) > deep + 0.1 else 0.35)
    a.ribbon([(top, -0.07), (top + 0.005, 0.07)], [thick * 1.2, thick * 1.2], h)
    if v:
        for k in (-1, 1):
            a.disc(line[4 + 2 * k][0], line[4 + 2 * k][1], 0.035, x)
            a.dot(line[4 + 3 * k][0], line[4 + 3 * k][1], x)


def longbow(a, v, m, h, g, x, drawn=0.0):
    bow_with(a, v, m, h, g, x, drawn, 0.44, 0.26, 0.085)


def shortbow(a, v, m, h, g, x, drawn=0.0):
    bow_with(a, v, m, h, g, x, drawn, 0.32, 0.24, 0.095)


def repeater(a, v, m, h, g, x, drawn=0.0):
    """It points to the upper left, as the game's crossbow does; so it is drawn turned."""
    f = lambda pts: [(0.5 - s, t - 0.5) if False else (0.5 + s, 0.5 - t) for t, s in pts]
    w = 0.3
    back = 0.62 - drawn * 0.24
    for d in (-1, 1):
        a.ribbon(f([(0.7, d * w), (back, 0)]), [0.026, 0.026], "bone", lambda t, s: 0.8)
    a.ribbon(f([(0.1, 0), (0.9, 0)]), [0.1, 0.085], h, lambda t, s: 0.7 if t > 0.5 else 0.3)
    a.ribbon(f([(0.7, -w), (0.8, -0.18), (0.84, 0), (0.8, 0.18), (0.7, w)]), [0.03, 0.08, 0.1, 0.08, 0.03], m)
    box = 0.1 if v != 2 else 0.13
    a.poly(f([(0.36, -box), (0.64, -box), (0.64, box), (0.36, box)]), g, lambda t, s: 0.85 - (s + 0.1) * 1.4)
    for t in (0.43, 0.5, 0.57):
        for s in ((0,) if v != 1 else (-0.045, 0.045)):
            p = f([(t, s)])[0]
            a.dot(*p, x if v else "iron", 3)
    if v:
        a.disc(*f([(0.86, 0)])[0], 0.05, x)
    if drawn:
        a.ribbon(f([(back, 0), (0.98, 0)]), [0.035, 0.035], "iron")


KINDS = [dagger, sickle, katana, claymore, rapier, cutlass, glaive, halberd, battlestaff, doubleaxe, greathammer, flail, claws, scythe, whip]
BOWS = [longbow, shortbow, repeater]
# name: (kind, blade, handle, fittings, special), in the order of the kinds, two of each.
FAMOUS = {
    "moonfang": (dagger, "moon", "dark", "moon", "void"),
    "adderkiss": (dagger, "venom", "dark", "gold", "venom"),
    "last_harvest": (sickle, "crimson", "dark", "bone", "red"),
    "rimehook": (sickle, "frost", "dark", "iron", "frost"),
    "windcutter": (katana, "moon", "dark", "tide", "tide"),
    "crimson_dusk": (katana, "crimson", "coal", "gold", "red"),
    "kingsgrave": (claymore, "netherite", "leather", "gold", "red"),
    "cinderbrand": (claymore, "coal", "dark", "ember", "ember"),
    "winters_needle": (rapier, "frost", "dark", "moon", "frost"),
    "duelists_regret": (rapier, "iron", "leather", "rose", "crimson"),
    "saltbite": (cutlass, "tide", "dark", "bone", "tide"),
    "captains_share": (cutlass, "gold", "leather", "gold", "red"),
    "stormtongue": (glaive, "storm", "dark", "iron", "sun"),
    "leaf_fall": (glaive, "autumn", "wood", "copper", "red"),
    "gatewarden": (halberd, "iron", "dark", "gold", "storm"),
    "skypiercer": (halberd, "moon", "bone", "sun", "storm"),
    "old_oak": (battlestaff, "wood", "wood", "leaf", "leaf"),
    "monsoon_pole": (battlestaff, "tide", "dark", "storm", "storm"),
    "red_thunder": (doubleaxe, "crimson", "dark", "coal", "sun"),
    "hearthsplitter": (doubleaxe, "coal", "wood", "ember", "ember"),
    "worldtamer": (greathammer, "stone", "wood", "iron", "sun"),
    "anvil_of_the_deep": (greathammer, "netherite", "dark", "iron", "void"),
    "widows_bell": (flail, "gold", "dark", "gold", "bone"),
    "sunken_star": (flail, "tide", "bone", "gold", "sun"),
    "badgers_grudge": (claws, "bone", "coal", "stone", "bone"),
    "stormtalons": (claws, "storm", "dark", "gold", "sun"),
    "pale_gardener": (scythe, "bone", "wood", "leaf", "rose"),
    "nightmower": (scythe, "void", "coal", "moon", "void"),
    "viperlash": (whip, "venom", "dark", "gold", "leaf"),
    "emberlash": (whip, "coal", "dark", "ember", "ember"),
    "farewell": (longbow, "netherite", "leather", "gold", "red"),
    "frostwhistle": (longbow, "frost", "dark", "iron", "frost"),
    "swarmcaller": (shortbow, "autumn", "dark", "gold", "sun"),
    "sparrow": (shortbow, "leaf", "leather", "gold", "moon"),
    "hailmaker": (repeater, "moon", "dark", "frost", "frost"),
    "thunderbox": (repeater, "copper", "wood", "coal", "sun"),
}
TIERS = {"iron": ("iron", "wood", "iron"), "diamond": ("diamond", "wood", "gold"), "netherite": ("netherite", "dark", "gold")}


# Kinds with a wide head are drawn smaller to have room; `src/arms.rs` makes them larger in the hand.
SMALLER = {sickle: 0.86, cutlass: 0.92, halberd: 0.86, battlestaff: 0.95, doubleaxe: 0.82, greathammer: 0.82, flail: 0.84, claws: 0.88, scythe: 0.82, longbow: 0.94}


def draw(kind, v, look, **more):
    a = Art(SMALLER.get(kind, 1.0))
    kind(a, v, *look, **more)
    return a.image()


def every():
    for kind in KINDS:
        for tier, (blade, handle, fit) in TIERS.items():
            yield f"{tier}_{kind.__name__}", draw(kind, 0, (blade, handle, fit, "leather"))
    look = {longbow: ("wood", "leather", "iron", "iron"), shortbow: ("dark", "leather", "iron", "iron"), repeater: ("iron", "wood", "dark", "iron")}
    for kind in BOWS:
        yield kind.__name__, draw(kind, 0, look[kind])
        for k, pulled in enumerate((0.35, 0.7, 1.0)):
            yield f"{kind.__name__}_{k + 1}", draw(kind, 0, look[kind], drawn=pulled)
    seen = {}
    for name, (kind, *rest) in FAMOUS.items():
        v = seen[kind] = seen.get(kind, 0) + 1
        yield name, draw(kind, v, rest)
        if kind in BOWS:
            for k, pulled in enumerate((0.35, 0.7, 1.0)):
                yield f"{name}_{k + 1}", draw(kind, v, rest, drawn=pulled)


def main():
    out = ROOT / "assets"
    out.mkdir(parents=True, exist_ok=True)
    made = list(every())
    for name, im in made:
        im.save(out / f"{name}.png")
    rows = "\n".join(f'    ("{n}", include_bytes!("../assets/{n}.png")),' for n, _ in made)
    (ROOT / "src/art.rs").write_text(
        "//! The pictures, drawn by `tools/armsmaster/gen_art.py`, which writes this list too.\n\n"
        f"pub static ART: &[(&str, &[u8])] = &[\n{rows}\n];\n\n"
        "/// The picture of a name.\npub fn art(name: &str) -> &'static [u8] {\n    ART.iter().find(|a| a.0 == name).map_or(&[], |a| a.1)\n}\n"
    )
    if len(sys.argv) > 1:
        across, cell = 16, 100
        sheet = Image.new("RGBA", (across * cell, -(-len(made) // across) * (cell + 12)), (110, 114, 122, 255))
        d = ImageDraw.Draw(sheet)
        for i, (name, im) in enumerate(made):
            x, y = i % across * cell, i // across * (cell + 12)
            big = im.resize((96, 96), Image.NEAREST)
            sheet.paste(big, (x + 2, y + 2), big)
            d.text((x + 2, y + 98), name[:16], fill=(255, 255, 255, 255))
        sheet.save(sys.argv[1])


main()
