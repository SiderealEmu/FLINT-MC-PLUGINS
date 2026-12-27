#!/usr/bin/env python3
"""Draws Emberdeep's items and worn armour (plugins/emberdeep/assets/*.png). All of it is original art.

    python3 tools/emberdeep/textures.py [preview.png]
"""
import math, os, random, sys

from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/emberdeep/assets')
DONE = {}


def hexc(s): return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4))
def mix(a, b, t): return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


# Ramps run from the outline to the brightest light.
EMBER = [hexc(c) for c in ('2b0a08', '6e1a0c', 'b8360e', 'ec6a17', 'ffae3b', 'fff0a8')]
RIME = [hexc(c) for c in ('14222e', '2f5068', '5586a0', '8cbfd2', 'c4e6ee', 'f6ffff')]
COPPER = [hexc(c) for c in ('2e1710', '6b3a26', 'a35a3a', 'd07f55', 'eeab7c', 'ffdcb4')]
STEEL = [hexc(c) for c in ('17151b', '34313c', '55525f', '7d7a88', 'a9a7b2', 'dcdbe2')]
BONE = [hexc(c) for c in ('2b261e', '665d4a', '968b70', 'c2b896', 'e2dbbf', 'faf7e6')]
WOOD = [hexc(c) for c in ('1f1210', '3d2521', '5b3a33', '7a5246', '9a6c5b', 'b98a74')]
GOLD = [hexc(c) for c in ('3a2205', '7d4e0c', 'b97c14', 'e6ac25', 'ffd95c', 'fff6c0')]
GREEN = [hexc(c) for c in ('10240f', '24481d', '3f7429', '66a23a', '9acd57', 'd3f192')]
SOUL = [hexc(c) for c in ('062028', '0b4a58', '138197', '28b8c6', '78ecec', 'e4ffff')]


class Icon:
    def __init__(self, name):
        self.im = Image.new('RGBA', (16, 16))
        self.p = self.im.load()
        DONE[name] = self.im

    def put(self, x, y, c):
        if 0 <= x < 16 and 0 <= y < 16:
            self.p[x, y] = tuple(c[:3]) + (255,)

    def art(self, rows, **ramps):
        """Rows of two characters a pixel: a letter for the ramp and a digit for its step."""
        for y, row in enumerate(rows):
            for x in range(len(row) // 2):
                k, n = row[2 * x], row[2 * x + 1]
                if k != '.':
                    self.put(x, y, ramps[k][int(n)])

    def shape(self, mask, ramp, light=(-1, -1), grain=0, seed=0):
        """Fill a mask of 16 rows: outline dark, light from the upper left."""
        r = random.Random(seed)
        on = lambda x, y: 0 <= y < 16 and 0 <= x < len(mask[y]) and mask[y][x] != ' ' if 0 <= y < len(mask) else False
        cells = [(x, y) for y in range(len(mask)) for x in range(len(mask[y])) if on(x, y)]
        for x, y in cells:
            edge = not all(on(x + a, y + b) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
            if edge:
                self.put(x, y, ramp[0] if not on(x + 1, y) or not on(x, y + 1) else ramp[1])
                continue
            d = lambda dx, dy: next(k for k in range(1, 17) if not on(x + dx * k, y + dy * k))
            a, b = d(*light), d(-light[0], -light[1])
            t = b / (a + b) + r.uniform(-grain, grain)
            self.put(x, y, ramp[max(1, min(5, round(1 + 4 * t)))])


def line(a, b):
    n = max(abs(b[0] - a[0]), abs(b[1] - a[1]))
    return [(round(a[0] + (b[0] - a[0]) * i / n), round(a[1] + (b[1] - a[1]) * i / n)) for i in range(n + 1)]


def handle(i, a, b, ramp=WOOD):
    """A stick from a to b, two pixels thick with a dark lower side."""
    for x, y in line(a, b):
        i.put(x + 1, y, ramp[0])
        i.put(x, y + 1, ramp[0])
    for k, (x, y) in enumerate(line(a, b)):
        i.put(x, y, ramp[3 if k % 3 else 2])


# ---------------------------------------------------------------- things to find
def heart(name, ramp, core):
    i = Icon(name)
    i.shape(['', '', '   ####  ####', '  ############', ' ##############', ' ##############', ' ##############', ' ##############', '  ############', '   ##########', '    ########', '     ######', '      ####', '       ##'], ramp, grain=.12, seed=name)
    for x, y in ((7, 5), (8, 6), (7, 7), (6, 8), (8, 8), (7, 9), (9, 10), (10, 5), (11, 6), (4, 6), (5, 7)):
        i.put(x, y, core[4])
    for x, y in ((7, 6), (7, 8), (8, 7)):
        i.put(x, y, core[5])


def shard(name, ramp):
    i = Icon(name)
    i.shape(['          ##', '         ####', '        #####', '       ######', '      ######', '     #######', '    #######', '    ######  #', '   ####### ###', '   ###### ####', '  ####### ####', '  ###### ####', '  #####  ####', '   ###  ####', '        ###'], ramp, grain=.1, seed=name)
    for x, y in line((10, 2), (4, 11)):
        i.put(x, y, ramp[5])


def sigil(name, plate, glow, mark):
    i = Icon(name)
    i.shape(['', '     ######', '   ##########', '  ############', '  ############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', '  ############', '  ############', '   ##########', '     ######'], plate, grain=.08, seed=name)
    for y, row in enumerate(mark):
        for x, c in enumerate(row):
            if c != ' ':
                i.put(x + 4, y + 4, glow[int(c)])


heart('cinder_heart', EMBER, EMBER)
heart('pale_heart', RIME, SOUL)
heart('molten_heart', COPPER, EMBER)
shard('ember_shard', EMBER)
shard('rime_shard', RIME)
sigil('ember_sigil', STEEL, EMBER, ['   4', '  34 4', ' 3454', ' 35543', ' 45554', ' 34543', '  333'])
sigil('pale_sigil', STEEL, SOUL, ['   4', ' 4 4 4', '  454', ' 44544', '  454', ' 4 4 4', '   4'])
sigil('forge_sigil', COPPER, EMBER, [' 44444', ' 45554', '  444', '   4', '   4', '   4', '  333'])


# ---------------------------------------------------------------- weapons and tools
def sword(name, blade, hilt, runes=None):
    i = Icon(name)
    for k, (x, y) in enumerate(line((5, 10), (14, 1))):
        i.put(x - 1, y - 1, blade[4]) if k < 9 else None
        i.put(x - 1, y, blade[4])
        i.put(x, y, blade[3])
        i.put(x, y + 1, blade[2])
        i.put(x + 1, y + 1, blade[0]) if x < 14 else None
        i.put(x - 2, y - 1, blade[0]) if k < 9 else None
    for x, y in ((14, 0), (13, 0), (15, 0), (15, 1), (15, 2)):
        i.put(x, y, blade[5 if (x, y) == (14, 0) else 1])
    if runes:
        for k, (x, y) in enumerate(line((6, 9), (13, 2))):
            if k % 2 == 0:
                i.put(x, y, runes[5])
            else:
                i.put(x, y, runes[4])
    for x, y in line((2, 8), (7, 13)):
        i.put(x, y, hilt[3])
        i.put(x + 1, y, hilt[4])
        i.put(x, y + 1, hilt[0])
    for x, y in ((3, 12), (2, 13), (4, 11)):
        i.put(x, y, WOOD[3])
        i.put(x + 1, y + 1, WOOD[0])
    for x, y in ((0, 14), (1, 14), (0, 15), (1, 15), (1, 13)):
        i.put(x, y, hilt[4 if (x, y) == (0, 14) else 2])


sword('kingsbrand', STEEL, GOLD, EMBER)

i = Icon('ash_reaper')
handle(i, (2, 14), (11, 3), BONE)
for k, (x, y) in enumerate([(12, 2), (11, 1), (10, 1), (9, 1), (8, 1), (7, 1), (6, 2), (5, 2), (4, 3), (3, 4), (2, 5), (1, 7)]):
    i.put(x, y, STEEL[4])
    i.put(x, y + 1, STEEL[3 if k < 9 else 1])
    if k < 8:
        i.put(x, y + 2, STEEL[2])
        i.put(x, y + 3, EMBER[3 if k % 2 else 2]) if 1 < k < 7 else None
for x, y in ((12, 1), (13, 2), (13, 3), (12, 3)):
    i.put(x, y, STEEL[1])

i = Icon('abbots_crook')
handle(i, (2, 14), (9, 6), BONE)
for x, y in [(9, 5), (8, 4), (8, 3), (9, 2), (10, 1), (11, 1), (12, 1), (13, 2), (14, 3), (14, 4), (14, 5), (13, 6), (12, 7)]:
    i.put(x, y, BONE[4])
    i.put(x + 1, y + 1, BONE[1]) if (x, y) not in ((14, 3), (14, 4), (14, 5)) else None
for y in range(3, 6):
    for x in range(10, 13):
        i.put(x, y, SOUL[5 if (x, y) == (10, 3) else 4 if x + y < 15 else 3])

i = Icon('foundry_maul')
handle(i, (2, 14), (8, 7))
i.shape(['', '       ####', '      #######', '     #########', '     ##########', '     ###########', '      ##########', '       #########', '         #######', '          #####', '           ###'], COPPER, grain=.06, seed=3)
for x, y in ((8, 3), (9, 4), (10, 5), (11, 6), (12, 7)):
    i.put(x, y, EMBER[4])
    i.put(x + 1, y - 1, EMBER[3])

i = Icon('smelters_pick')
handle(i, (2, 14), (11, 4))
for k, (x, y) in enumerate([(4, 2), (5, 1), (6, 1), (7, 1), (8, 1), (9, 2), (10, 2), (11, 3), (12, 4), (13, 5), (13, 6), (14, 7), (14, 8), (14, 9), (14, 10), (13, 11)]):
    hot = EMBER if k in (0, 1, 2, 13, 14, 15) else COPPER
    i.put(x, y, hot[4])
    i.put(x - 1 if k > 7 else x, y if k > 7 else y + 1, hot[2])
    i.put(x - 2 if k > 8 and k < 15 else x, y if k > 8 else y + 2, COPPER[0]) if 1 < k < 13 else None


def bow(name, pull):
    """A bow of charred wood with an ember string; `pull` moves the string back."""
    i = Icon(name)
    for k, (x, y) in enumerate([(3, 1), (4, 1), (5, 1), (6, 1), (7, 2), (8, 2), (9, 3), (10, 4), (11, 5), (12, 6), (13, 7), (13, 8), (14, 9), (14, 10), (14, 11), (14, 12)]):
        i.put(x, y, EMBER[4] if k % 4 == 1 else WOOD[2])
        i.put(x - 1 if k > 7 else x, y if k > 7 else y + 1, WOOD[0] if k % 5 else EMBER[2])
    mid = (7 - pull, 8 + pull)
    for a in ((3, 2), (13, 12)):
        for x, y in line(a, mid):
            i.put(x, y, EMBER[3])
    if pull:
        for x, y in line(mid, (mid[0] + 7, mid[1] - 7)):
            i.put(x, y, BONE[3])
        x, y = mid[0] + 7, mid[1] - 7
        for a, b in ((0, 0), (1, -1), (0, -1), (1, 0)):
            i.put(x + a, y + b, EMBER[5 if a == b == 0 else 4])


bow('ember_bow', 0)
for n in range(1, 4):
    bow(f'ember_bow_{n}', n + 1)

i = Icon('soul_censer')
handle(i, (2, 14), (7, 8), STEEL)
i.shape(['         ##', '        ####', '       ######', '      ########', '     ##########', '     ##########', '     ##########', '      ########', '       ######', '        ####'], STEEL, seed=5)
for y, r in ((3, (8, 11)), (4, (7, 12)), (5, (7, 12)), (6, (8, 11))):
    for x in range(r[0], r[1] + 1):
        i.put(x, y, SOUL[5 if (x, y) in ((9, 4), (10, 5)) else 4 if abs(x - 9.5) < 2 else 3])
for x in (9,):
    for y in range(3, 7):
        i.put(x, y, STEEL[1]) if y in (3, 6) else None
for x, y in ((12, 0), (13, 1), (12, 1)):
    i.put(x, y, SOUL[3])

i = Icon('gale_horn')
i.shape(['', '', '            ##', '           ####', '           ####', '          #####', '         ######', '        ######', '  ##   ######', ' ############', ' ###########', '  #########', '   ######'], BONE, grain=.05, seed=8)
for x, y in ((12, 3), (13, 3), (12, 4), (11, 5)):
    i.put(x, y, WOOD[0])
for x, y in ((10, 6), (11, 7), (12, 8), (6, 10), (6, 11), (6, 9)):
    i.put(x, y, GOLD[4 if y % 2 else 3])

i = Icon('wayfinder')
i.shape(['', '     ######', '   ##########', '  ############', '  ############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', '  ############', '  ############', '   ##########', '     ######'], GOLD, seed=2)
for y in range(4, 12):
    for x in range(4, 12):
        if math.hypot(x - 7.5, y - 7.5) < 4.4:
            i.put(x, y, EMBER[0] if (x + y) % 5 else EMBER[1])
for k, (x, y) in enumerate(line((5, 10), (10, 5))):
    i.put(x, y, SOUL[4] if k < 3 else EMBER[4])

i = Icon('ember_fruit')
i.shape(['', '', '', '', '     ##  ##', '   #########', '  ###########', '  ############', '  ############', '  ############', '  ############', '   ##########', '    ########', '     ######'], EMBER, grain=.08, seed=4)
for x, y in ((7, 4), (7, 3), (8, 2)):
    i.put(x, y, WOOD[2])
for x, y in ((9, 2), (10, 1), (11, 1), (11, 2), (10, 2), (12, 1)):
    i.put(x, y, GREEN[3 if x % 2 else 4])

i = Icon('vault_stew')
i.shape(['', '', '', '', '', '    ########', '  ############', ' ##############', ' ##############', ' ##############', '  ############', '  ############', '   ##########', '     ######'], WOOD, seed=6)
for y, r in ((6, (4, 11)), (7, (3, 12)), (8, (4, 11))):
    for x in range(r[0], r[1] + 1):
        i.put(x, y, mix(EMBER[2], WOOD[4], .5 if (x + y) % 3 else .1))
for x, y in ((5, 7), (6, 6), (6, 7)):
    i.put(x, y, hexc('e8403a'))
for x, y in ((9, 7), (10, 7), (9, 6)):
    i.put(x, y, hexc('c79a6b'))
i.put(6, 6, hexc('fff0e0'))
for x, y in ((5, 3), (6, 2), (10, 3), (9, 2), (10, 1)):
    i.put(x, y, hexc('d8d4cc'))

ARMOUR = {
    'helmet': ['', '', '', '   ##########', '  ############', '  ############', '  ############', '  ############', '  ####    ####', '  ###      ###', '  ###      ###'],
    'chestplate': ['', '  ###      ###', ' #####    #####', ' ######  ######', ' ##############', ' ##############', ' ### ###### ###', '     ######', '    ########', '    ########', '    ########', '    ########', '    ########', '     ######'],
    'leggings': ['', '   ##########', '   ##########', '   ##########', '   ##########', '   #### #####', '   ####  ####', '   ####  ####', '   ####  ####', '   ####  ####', '   ####  ####', '   ####  ####', '   ####  ####', '   ####  ####'],
    'boots': ['', '', '', '', '  ####    ####', '  ####    ####', '  ####    ####', '  ####    ####', ' #####    #####', ' #####    #####', '######    ######', '######    ######'],
}
GLINTS = {'helmet': [(5, 5), (7, 4), (8, 4), (10, 5), (7, 6), (8, 6)], 'chestplate': [(7, 5), (8, 5), (6, 7), (9, 7), (7, 9), (8, 9), (3, 3), (12, 3)], 'leggings': [(7, 2), (8, 2), (5, 5), (10, 5), (5, 9), (10, 9)], 'boots': [(3, 6), (12, 6), (3, 9), (12, 9)]}
for kind, ramp, glow in (('cinder', STEEL, EMBER), ('rime', RIME, SOUL)):
    for p, m in ARMOUR.items():
        i = Icon(f'{kind}_{p}')
        i.shape(m, ramp, grain=.05, seed=p)
        for x, y in GLINTS[p]:
            i.put(x, y, glow[4 if (x + y) % 2 else 3])
    if kind == 'cinder':  # the king's crown
        for x in (3, 7, 8, 12):
            DONE['cinder_helmet'].load()[x, 1] = GOLD[4] + (255,)
        for x in range(3, 13):
            DONE['cinder_helmet'].load()[x, 2] = GOLD[3 if x % 3 else 2] + (255,)


# ---------------------------------------------------------------- worn armour, 64x32 as the game lays it out
def worn(name, ramp, glow, legs, crown=None):
    im = Image.new('RGBA', (64, 32))
    px, r = im.load(), random.Random(name)

    def fill(x0, y0, w, h, f):
        for y in range(h):
            for x in range(w):
                c = f(x, y, w, h)
                if c:
                    px[x0 + x, y0 + y] = c[:3] + (255,)

    def plate(x, y, w, h):
        edge = x in (0, w - 1) or y in (0, h - 1)
        return ramp[1] if edge else ramp[max(1, min(4, 3 - (y > h * .6) + (y < 2) + r.choice((0, 0, 0, -1, 1))))]

    def box(u, v, w, h, d, top=True, y0=0, y1=None):
        y1 = h if y1 is None else y1
        if top:
            fill(u + d, v, w, d, plate)
        for at, ww in ((u, d), (u + d, w), (u + d + w, d), (u + 2 * d + w, w)):
            fill(at, v + d + y0, ww, y1 - y0, plate)

    def dots(pts, c):
        for x, y in pts:
            px[x, y] = c + (255,)
    if legs:
        box(0, 16, 4, 12, 4, y1=9)
        box(16, 16, 8, 12, 4, top=False, y0=7)
        dots([(21, 28), (22, 28), (25, 28), (26, 28), (23, 29), (24, 29)], glow[4])
        dots([(5, 22), (6, 23), (5, 24), (6, 25)], glow[3])
    else:
        box(0, 0, 8, 8, 8, y1=8)
        for y in range(11, 16):  # the face stays open under the brow
            for x in range(9, 15):
                if y > 12 or x not in (11, 12):
                    px[x, y] = (0, 0, 0, 0)
        dots([(10, 9), (13, 9), (11, 10), (12, 10)], glow[4])
        box(16, 16, 8, 12, 4)
        box(40, 16, 4, 12, 4, y1=7)
        box(0, 16, 4, 12, 4, top=False, y0=7)
        # a glowing seam on the breast and back, embers on the shoulders and boots
        dots([(23, 21), (24, 21), (22, 22), (25, 22), (23, 23), (24, 23), (23, 24), (24, 24), (23, 26), (24, 26), (35, 22), (36, 23), (35, 24), (36, 25)], glow[4])
        dots([(23, 22), (24, 22)], glow[5])
        dots([(45, 21), (46, 22), (45, 23), (5, 28), (6, 29)], glow[3])
        if crown:
            for u in range(32, 64):  # on the outer layer, so that it stands out
                px[u, 8] = crown[4 if u % 4 == 1 else 2] + (255,)
                px[u, 9] = crown[3] + (255,)
                px[u, 10] = crown[1] + (255,)
            dots([(43, 9), (44, 9), (43, 8), (44, 8)], glow[5])
    DONE[name] = im


worn('worn_cinder', STEEL, EMBER, False, GOLD)
worn('worn_cinder_legs', STEEL, EMBER, True)
worn('worn_rime', RIME, SOUL, False)
worn('worn_rime_legs', RIME, SOUL, True)

if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n, im in DONE.items():
        im.save(os.path.join(OUT, n + '.png'))
    if len(sys.argv) > 1:
        sheet = Image.new('RGBA', (8 * 136, ((len(DONE) + 7) // 8) * 136), (139, 139, 139, 255))
        for k, (n, im) in enumerate(DONE.items()):
            s = im.resize((im.width * (8 if im.width == 16 else 2), im.height * (8 if im.width == 16 else 2)), 0)
            sheet.paste(s, (k % 8 * 136 + 4, k // 8 * 136 + 4), s)
        sheet.save(sys.argv[1])
    print(len(DONE), 'pictures')
