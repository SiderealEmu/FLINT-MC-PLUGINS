#!/usr/bin/env python3
"""Draws how Create's armour looks when worn (plugins/create/assets/worn_*.png): engineer's goggles,
the copper and netherite diving gear and backtanks, and cardboard armour. Original art, laid
out as the game's humanoid armour pictures are (64x32).

    python3 tools/gen_worn.py [preview.png]
"""
import os, random, sys

from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../plugins/create/assets')


def hexc(s): return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4))


# Ramps from the outline to the brightest light.
COPPER = [hexc(c) for c in ('3a1d12', '6f3b25', 'a65c3b', 'cf7d52', 'eda57a', 'ffd2a8')]
NETHERITE = [hexc(c) for c in ('15121a', '2c2730', '433c45', '5b525b', '776c74', '9a8f95')]
BRASS = [hexc(c) for c in ('3b2608', '7a5214', 'b58224', 'deae3e', 'f6d36c', 'fff1b8')]
LEATHER = [hexc(c) for c in ('1e130d', '3b2619', '573a26', '714d33', '8c6343', 'a67c58')]
GLASS = [hexc(c) for c in ('10232b', '1f4552', '2f6b7a', '4c97a6', '86c8d2', 'd6f4f6')]
CARD = [hexc(c) for c in ('3d2c18', '6b5133', '927049', 'b38f62', 'cfae7f', 'e8d0a4')]
STEEL = [hexc(c) for c in ('1d1c22', '3a3942', '5b5a65', '7f7e8a', 'a9a8b2', 'd8d8de')]


class Worn:
    def __init__(self, name):
        self.name = name
        self.im = Image.new('RGBA', (64, 32))
        self.px = self.im.load()
        self.r = random.Random(name)

    def put(self, x, y, c):
        self.px[x, y] = c[:3] + (255,)

    def fill(self, x0, y0, w, h, f):
        for y in range(h):
            for x in range(w):
                c = f(x, y, w, h)
                if c:
                    self.put(x0 + x, y0 + y, c)

    def plate(self, ramp, grain=1):
        r = self.r

        def f(x, y, w, h):
            if x in (0, w - 1) or y in (0, h - 1):
                return ramp[1]
            light = 3 - (y > h * .65) + (y < 2) + (r.random() < .15 * grain) * r.choice((-1, 1))
            return ramp[max(1, min(4, light))]
        return f

    def box(self, u, v, w, h, d, f, top=True, bottom=False, y0=0, y1=None):
        """Paints the faces of a box laid out as the game does: top and bottom above, then
        the right side, front, left side and back in a row."""
        y1 = h if y1 is None else y1
        if top:
            self.fill(u + d, v, w, d, f)
        if bottom:
            self.fill(u + d + w, v, w, d, f)
        for at, ww in ((u, d), (u + d, w), (u + d + w, d), (u + 2 * d + w, w)):
            self.fill(at, v + d + y0, ww, y1 - y0, f)

    def ring(self, cx, cy, rad, rim, inside):
        for y in range(cy - rad, cy + rad + 1):
            for x in range(cx - rad, cx + rad + 1):
                d = (x - cx + .5) ** 2 + (y - cy + .5) ** 2
                if d <= rad * rad:
                    shine = x < cx and y < cy
                    self.put(x, y, rim if d > (rad - 1.2) ** 2 else inside[4 if shine else 2])

    def save(self, done):
        done[self.name] = self.im


# The parts of the 64x32 picture.
HEAD = (0, 0, 8, 8, 8)
BODY = (16, 16, 8, 12, 4)
ARM = (40, 16, 4, 12, 4)
LEG = (0, 16, 4, 12, 4)


def goggles(done):
    """A leather strap round the head, two brass-rimmed lenses on the brow."""
    w = Worn('worn_goggles')
    u, v, sw, sh, d = HEAD
    strap = lambda x, y, ww, hh: LEATHER[2 + (x % 3 == 0)] if y in (1, 2) else None
    for at, ww in ((u, d), (u + d, sw), (u + d + sw, d), (u + 2 * d + sw, sw)):
        w.fill(at, v + d + 1, ww, 4, lambda x, y, ww, hh: strap(x, y, ww, hh) if y < 4 else None)
    # Brow: the two lenses sit over the eyes, on the front face (8..16, 8..16).
    for cx in (10, 14):
        w.ring(cx, 10, 2, BRASS[1], GLASS)
        w.put(cx - 1, 9, BRASS[5])
    w.put(12, 10, BRASS[3])
    w.put(12, 11, BRASS[2])
    w.save(done)


def diving(done, name, metal, tank_metal):
    """Diving helmet (a full metal head with a porthole), backtank (a tank on the back with
    straps over the chest) and boots, in one picture: each piece shows only its part."""
    w = Worn(name)
    plate = w.plate(metal)
    w.box(*HEAD, plate, bottom=True)
    # Porthole on the front face.
    w.ring(12, 12, 3, metal[0], GLASS)
    for x, y in ((12, 8), (8, 12), (15, 12), (12, 15)):
        w.put(x, y, BRASS[4])
    # Rivets round the neck.
    for x in range(0, 32, 3):
        w.put(x, 15, metal[5])
    # Backtank: straps on the front, the tank on the back.
    u, v, bw, bh, d = BODY
    strap = lambda x, y, ww, hh: LEATHER[3 if y % 4 else 1] if x in (1, ww - 2) or y == 7 else None
    w.fill(u + d, v + d, bw, bh, strap)
    w.fill(u + d + 3, v + d + 6, 2, 2, lambda *a: BRASS[4])
    tank = w.plate(tank_metal, 0)
    w.fill(u + 2 * d + bw, v + d, bw, bh, tank)
    for y in range(v + d + 2, v + d + bh - 1, 3):
        for x in range(u + 2 * d + bw + 1, u + 2 * d + 2 * bw - 1):
            w.put(x, y, tank_metal[1])
    w.put(u + 2 * d + bw + 3, v + d + 1, BRASS[4])
    w.put(u + 2 * d + bw + 4, v + d + 1, BRASS[4])
    # Shoulder pads on the arms.
    w.box(*ARM, w.plate(tank_metal), y1=3)
    # Boots: the lowest rows of the legs, heavy soles.
    u, v, lw, lh, d = LEG
    w.box(u, v, lw, lh, d, plate, top=False, bottom=True, y0=7)
    for at in range(u, u + 2 * (lw + d)):
        w.put(at, v + d + lh - 1, metal[0])
        w.put(at, v + d + 7, metal[4])
    w.save(done)


def cardboard(done):
    w = Worn('worn_cardboard')
    plate = w.plate(CARD, 2)
    w.box(*HEAD, plate)
    # Eye slot cut out of the box on the head.
    for x in range(9, 15):
        w.put(x, 11, CARD[0])
    w.box(*BODY, plate)
    # Packing tape down the chest and the back.
    tape = lambda x, y, ww, hh: hexc('c9a86a') if ww // 2 - 1 <= x <= ww // 2 else None
    w.fill(BODY[0] + BODY[4], BODY[1] + BODY[4], BODY[2], BODY[3], tape)
    w.fill(BODY[0] + 2 * BODY[4] + BODY[2], BODY[1] + BODY[4], BODY[2], BODY[3], tape)
    w.box(*ARM, plate)
    w.box(*LEG, plate, top=False, bottom=True, y0=7)
    w.save(done)
    legs = Worn('worn_cardboard_legs')
    lp = legs.plate(CARD, 2)
    legs.box(*LEG, lp, top=False, y1=9)
    legs.box(*BODY, lp, top=False, y0=7)
    legs.fill(BODY[0] + BODY[4], BODY[1] + BODY[4] + 7, BODY[2], 5, tape)
    legs.save(done)


DONE = {}
goggles(DONE)
diving(DONE, 'worn_copper', COPPER, COPPER)
diving(DONE, 'worn_netherite', NETHERITE, STEEL)
cardboard(DONE)

if __name__ == '__main__':
    for n, im in DONE.items():
        im.save(os.path.join(OUT, n + '.png'))
    if len(sys.argv) > 1:
        sheet = Image.new('RGBA', (64 * 8, 32 * 8 * len(DONE)), (40, 40, 48, 255))
        for i, im in enumerate(DONE.values()):
            sheet.paste(im.resize((512, 256), Image.NEAREST), (0, 256 * i), im.resize((512, 256), Image.NEAREST))
        sheet.save(sys.argv[1])
