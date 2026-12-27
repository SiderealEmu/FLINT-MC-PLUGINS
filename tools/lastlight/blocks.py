#!/usr/bin/env python3
"""Draws Lastlight's blocks and plants (plugins/lastlight/assets/blocks/*.png). All of it is original art.

    python3 tools/lastlight/blocks.py [preview.png]
"""
import math, os, random, sys

from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/lastlight/assets/blocks')
DONE = {}


def ramp(*c): return [tuple(int(s[i:i + 2], 16) for i in (0, 2, 4)) for s in c]


# From the darkest to the lightest.
RIND = ramp('a9a878', 'bfbe8a', 'd2d19c', 'e0dfae', 'ebeabf', 'f4f4d0')
GLOAM = ramp('1d0f33', '2f1a52', '452673', '5f3796', '7d4fb8', 'a578da')
MOON = ramp('2f5f5c', '437c76', '5b9a90', '77b5a6', '98cebd', 'c4e8d6')
DUST = ramp('9b927d', 'aca38c', 'bab19a', 'c6bea8', 'd2cbb7', 'dfd9c8')
HUSH = ramp('07060b', '0e0c14', '16131e', '1f1b2a', '2b2638', '3b354b')
STAR = ramp('3a5fa8', '5e8fdc', '8fc0ff', 'c3e2ff', 'eaf6ff', 'ffffff')
WOOD = ramp('4a4150', '63586a', '7d7184', '988c9d', 'b2a7b5', 'cdc4cd')
LUMEN = ramp('0f5a66', '188092', '2fb0bd', '62d8d8', 'a4f3ea', 'e6fff8')


class Pic:
    def __init__(self, name, seed=None):
        self.im = Image.new('RGBA', (16, 16))
        self.p = self.im.load()
        self.r = random.Random(seed or name)
        DONE[name] = self.im

    def put(self, x, y, c):
        if 0 <= x < 16 and 0 <= y < 16:
            self.p[x, y] = tuple(c[:3]) + (255,)

    def lumps(self, ramp, n=26, lo=1, hi=4, wrap=True):
        """Ground of lumps lit from the upper left; its edges fit together."""
        pts = [(self.r.random() * 16, self.r.random() * 16, self.r.uniform(-.5, .5)) for _ in range(n)]
        for x in range(16):
            for y in range(16):
                best = min((math.hypot((x - a + 8) % 16 - 8, (y - b + 8) % 16 - 8), (x - a + 8) % 16 - 8, (y - b + 8) % 16 - 8, t) for a, b, t in pts)
                d, dx, dy, t = best
                v = (lo + hi) / 2 + t - (dx + dy) * .35 - max(0, d - 1.6) * .8 + self.r.uniform(-.3, .3)
                self.put(x, y, ramp[max(0, min(5, max(lo - 1, min(hi + 1, round(v)))))])


def under(name, base, cover, seed):
    """The side of a turf: the ground with its cover hanging over the edge."""
    p = Pic(name, seed)
    p.lumps(base)
    for x in range(16):
        n = 3 + (x * 7 % 5 in (0, 3)) + p.r.randint(0, 1)
        for y in range(n):
            p.put(x, y, cover[max(0, 4 - y + p.r.randint(-1, 0)) if y < n - 1 else 1])
    return p


def grow(p, x, y0, h, ramp, lean=0.0, tip=None):
    for k in range(h):
        p.put(round(x + lean * (k / max(1, h)) ** 2 * h), y0 - k, ramp[min(5, 1 + k * 4 // max(1, h))])
    if tip:
        p.put(round(x + lean * h), y0 - h, tip)


def draw():
    Pic('gloam_turf_top', 1).lumps(GLOAM, 34)
    under('gloam_turf_side', RIND, GLOAM, 2)
    Pic('rind', 2).lumps(RIND)
    Pic('moonmoss', 5).lumps(MOON, 40)
    Pic('dust', 6).lumps(DUST, 14, 2, 4)
    p = Pic('hushstone', 7)
    p.lumps(HUSH, 12, 1, 3)
    for _ in range(3):  # cracks
        x, y = p.r.randrange(16), p.r.randrange(16)
        for _ in range(6):
            p.put(x % 16, y % 16, HUSH[0])
            x, y = x + p.r.choice((-1, 0, 1)), y + 1
    p = Pic('hushstone_bricks', 8)
    for y in range(16):
        for x in range(16):
            row = y // 8
            u = (x + 4 * row) % 8
            v = y % 8
            p.put(x, y, HUSH[0] if u == 7 or v == 7 else HUSH[4] if u == 0 or v == 0 else HUSH[2 + (p.r.random() < .4)])
    p = Pic('star_ore', 9)
    p.lumps(RIND)
    for cx, cy in ((4, 4), (11, 6), (6, 11), (13, 13)):
        big = cx in (11, 6)
        for d in range(1, 3 if big else 2):
            for dx, dy in ((d, 0), (-d, 0), (0, d), (0, -d)):
                p.put(cx + dx, cy + dy, STAR[3 - d])
        for dx, dy in ((1, 1), (-1, -1), (1, -1), (-1, 1)):
            p.put(cx + dx, cy + dy, RIND[0])
        p.put(cx, cy, STAR[5])
    p = Pic('starmetal_block', 10)
    for y in range(16):
        for x in range(16):
            e = min(x, y, 15 - x, 15 - y)
            p.put(x, y, STAR[4] if (x == 0 or y == 0) else STAR[0] if (x == 15 or y == 15) else STAR[1] if e == 1 else STAR[3 if (x - y) % 7 < 2 else 2])
    for k in range(-3, 4):
        p.put(8 + k, 8, STAR[5 - abs(k) // 2]); p.put(8, 8 + k, STAR[5 - abs(k) // 2])
    p = Pic('gloam_log', 11)
    for x in range(16):
        t = p.r.choice((1, 2, 2, 3, 4))
        for y in range(16):
            p.put(x, y, WOOD[max(0, min(5, t + (p.r.random() < .2) - (p.r.random() < .12)))])
    for x, y in ((3, 4), (10, 9), (13, 2), (6, 13)):
        for dx in (-1, 0, 1):
            p.put(x + dx, y, WOOD[0])
        p.put(x, y, GLOAM[4])
    p = Pic('gloam_log_top', 12)
    for x in range(16):
        for y in range(16):
            d = max(abs(x - 7.5), abs(y - 7.5))
            p.put(x, y, WOOD[1] if d > 7 else GLOAM[4 if int(d) % 2 else 3] if d > 1 else GLOAM[5])
    p = Pic('gloam_planks', 13)
    for y in range(16):
        t = (3, 2, 4, 3)[y // 4]
        for x in range(16):
            p.put(x, y, GLOAM[1] if y % 4 == 3 or x == (5, 12, 2, 9)[y // 4] else GLOAM[max(1, min(5, t + (p.r.random() < .25) - (p.r.random() < .2)))])
    p = Pic('gloam_leaves', 14)
    p.lumps(GLOAM, 44, 0, 4)
    for _ in range(9):
        p.put(p.r.randrange(16), p.r.randrange(16), LUMEN[4])
    p = Pic('lumen_cap', 15)
    p.lumps(LUMEN, 14, 2, 4)
    for x, y in ((3, 3), (4, 3), (3, 4), (10, 5), (11, 5), (6, 10), (6, 11), (13, 12)):
        p.put(x, y, LUMEN[5])
    # ---- plants
    p = Pic('dusk_bloom')
    grow(p, 8, 15, 8, MOON)
    for x, y in ((6, 12), (5, 11), (10, 13), (11, 12)):
        p.put(x, y, MOON[3])
    for x, y, n in ((7, 4, 4), (8, 4, 5), (9, 4, 4), (6, 5, 3), (7, 5, 5), (9, 5, 5), (10, 5, 3), (6, 6, 4), (7, 6, 4), (8, 6, 3), (9, 6, 4), (10, 6, 4), (7, 7, 3), (9, 7, 3), (8, 3, 4), (5, 4, 3), (11, 4, 3)):
        p.put(x, y, GLOAM[n])
    p.put(8, 5, STAR[5]); p.put(8, 7, LUMEN[4])
    p = Pic('gloam_fern')
    for x, h, l in ((3, 6, -.12), (5, 9, -.08), (8, 11, 0), (10, 9, .1), (13, 6, .14), (7, 7, -.05)):
        grow(p, x, 15, h, GLOAM, l)
        for k in range(2, h - 1, 2):
            p.put(x - 1 + round(l * k), 15 - k, GLOAM[3]); p.put(x + 1 + round(l * k), 15 - k, GLOAM[2])
    p = Pic('moon_sprout')
    for x, h, l in ((2, 4, -.1), (4, 7, -.1), (6, 5, 0), (8, 9, .06), (10, 6, .1), (12, 8, .1), (14, 4, 0)):
        grow(p, x, 15, h, MOON, l, STAR[4] if h > 6 else None)
    p = Pic('lumen_shroom')
    for x, h, w in ((5, 6, 3), (11, 9, 3), (8, 3, 1)):
        for k in range(h):
            p.put(x, 15 - k, WOOD[4])
        for d in range(-w, w + 1):
            p.put(x + d, 15 - h, LUMEN[2])
            if abs(d) < w:
                p.put(x + d, 14 - h, LUMEN[4 if d < 1 else 3])
            if abs(d) < w - 1:
                p.put(x + d, 13 - h, LUMEN[5 if d < 1 else 4])
    p = Pic('hush_reed')
    for x, h, l in ((3, 9, -.05), (5, 13, 0), (8, 11, .05), (10, 14, .03), (13, 8, .1)):
        grow(p, x, 15, h, HUSH, l)
        for k in (0, 1, 2):
            p.put(round(x + l * h), 15 - h - k + 1, DUST[4 - k])


if __name__ == '__main__':
    draw()
    os.makedirs(OUT, exist_ok=True)
    for n, im in DONE.items():
        im.save(f'{OUT}/{n}.png')
    if len(sys.argv) > 1:
        s = Image.new('RGBA', (len(DONE) // 2 * 100 + 100, 210), (90, 90, 100, 255))
        for k, im in enumerate(DONE.values()):
            big = im.resize((96, 96), 0)
            s.paste(big, (k // 2 * 100 + 2, k % 2 * 104 + 4), big)
        s.save(sys.argv[1])
