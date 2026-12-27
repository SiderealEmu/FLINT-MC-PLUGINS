#!/usr/bin/env python3
"""Draws the items, blocks and worn gear of Fathoms (plugins/fathoms/assets/*.png), with the brushes of
the Emberdeep generator. All of it is original art.

    python3 tools/fathoms/art.py [preview.png]
"""
import math, os, random, sys

import base
import textures as T
from PIL import Image
from textures import BONE, COPPER, GOLD, STEEL, WOOD, Icon, handle, line, worn

T.DONE.clear()
OUT = os.path.join(base.HOME, 'assets')


def ramp(*c): return [T.hexc(x) for x in c]


BRASS = ramp('3d2708', '6b4811', '9c6f1f', 'c99936', 'e8c15f', 'fbe6a2')
ABYSS = ramp('0a1024', '16204a', '263a78', '3c62ad', '64a0dc', 'c0ecff')
PEARL = ramp('6f6483', 'a498b6', 'cbc1d8', 'e6dfed', 'f7f2fa', 'ffffff')
NIGHT = ramp('0b0813', '1b1530', '30274d', '4c3f72', '7a69a6', 'c8b8f0')
GLOW = ramp('0b4a3c', '128064', '2abf8c', '66ecb0', 'b2ffd8', 'ffffff')
VOLT = ramp('343f06', '5f790c', '95b418', 'd0ee3a', 'eeff8c', 'fdffe0')
MOON = ramp('4b4390', '7a70c4', 'a49ee2', 'c9c5f8', 'e6e4ff', 'ffffff')
ROSE = ramp('5d183f', '97306a', 'd0528f', 'ec83b0', 'ffb5cf', 'ffe4ee')
KRAKEN = ramp('2a0d1f', '45162f', '661f42', '8c2f57', 'b14c71', 'd67d98')
CORAL = ramp('5a1a1c', '94302b', 'd05640', 'ee8566', 'ffb796', 'ffe3d2')
COOKED = ramp('4d200c', '85411a', 'b9682c', 'dc9146', 'f3bb72', 'ffe2ac')
CANVAS = ramp('2c2417', '4f412c', '776245', '9c8560', 'bda680', 'dcc9a4')
GLASS = ramp('1d4a5c', '34798c', '5aa9ba', '8dd2dc', 'c3f0f2', 'f4ffff')
SEA = ramp('07303a', '0c5560', '158488', '2fb5ac', '78e2d0', 'd2fff2')
SAND = ramp('6b5a3c', '9c875c', 'c4ad7a', 'dcc896', 'ede0b6', 'fbf4d8')
SLATE = ramp('1a1b21', '2a2c35', '3b3e49', '4d515d', '636875', '7f8592')
FLESH = ramp('6e5b4c', 'a08a76', 'c8b5a0', 'e2d5c4', 'f4ece0', 'ffffff')
INK = (10, 8, 16)

BALL = ['', '', '', '', '      ####', '     ######', '    ########', '    ########', '    ########', '    ########', '     ######', '      ####']


def dots(i, r, *pts):
    for x, y, n in pts:
        i.put(x, y, r[n])


# ---------------------------------------------------------------- what the sea gives
i = Icon('pearl'); i.shape(BALL, PEARL, seed=1); dots(i, PEARL, (6, 6, 5), (7, 6, 5), (6, 7, 5)); dots(i, ROSE, (9, 9, 4), (8, 10, 4))
i = Icon('black_pearl'); i.shape(BALL, NIGHT, seed=1); dots(i, NIGHT, (6, 6, 5), (7, 6, 5), (6, 7, 4)); dots(i, GLOW, (9, 9, 2), (8, 10, 2), (10, 8, 2))
i = Icon('shark_tooth')
i.shape(['', '', '   ##########', '   ###########', '   ###########', '    #########', '    #########', '     ########', '     #######', '      ######', '      #####', '       ####', '       ###', '        ##', '        #'], BONE, seed=2)
for x in range(4, 13):
    i.put(x, 3, STEEL[2 + x % 2])
i = Icon('volt_gland')
i.shape(['', '', '     ####', '    ######', '   ########', '   #########', '   ##########', '    ##########', '     #########', '      ########', '       #######', '        #####', '          ##'], VOLT, grain=.1, seed=3); dots(i, STEEL, (4, 3, 1), (3, 2, 2), (2, 1, 2), (13, 12, 1), (14, 13, 2)); dots(i, VOLT, (6, 5, 5), (7, 6, 5), (7, 7, 5), (8, 7, 5), (9, 8, 5), (9, 9, 5))
i = Icon('angler_light')
for x, y in line((2, 14), (4, 6)) + line((4, 6), (8, 3)):
    i.put(x, y, SLATE[3]); i.put(x + 1, y, SLATE[1])
i.shape(['', '', '', '        ####', '       ######', '      ########', '      ########', '      ########', '      ########', '       ######', '        ####'], GLOW, seed=4); dots(i, GLOW, (9, 6, 5), (10, 6, 5), (9, 7, 5))
i = Icon('jelly'); i.shape(['', '', '', '     ######', '   ##########', '  ############', '  ############', '  ############', '  ############', '   ##########', '   ##########', '    ## ## ##', '    #  #   #', '       #'], MOON, grain=.08, seed=5); dots(i, ROSE, (6, 7, 4), (7, 7, 4), (9, 8, 4), (8, 6, 4))
i = Icon('raw_abyssal'); i.shape(['', '', '      ####', '    #######', '   ##########', '  ###########', '  ############', ' #############', ' #############', '  ############', '  ###########', '   #########', '     #####'], SLATE, grain=.1, seed=6)
for x, y in line((4, 8), (7, 5)) + line((7, 5), (9, 7)) + line((9, 7), (12, 6)) + line((6, 10), (10, 10)):
    i.put(x, y, ABYSS[4]); i.put(x, y + 1, ABYSS[3])
i = Icon('abyssal_ingot'); i.shape(['', '', '', '', '       #######', '     #########', '   ###########', '  ############', ' ############', ' ##########', ' ########'], ABYSS, seed=7); dots(i, ABYSS, (6, 6, 5), (7, 6, 5), (8, 5, 5), (9, 5, 5))
i = Icon('ambergris'); i.shape(['', '', '', '    ######', '   #########', '  ###########', '  ############', ' #############', ' #############', '  ############', '   ##########', '    #######'], CANVAS, grain=.14, seed=8); dots(i, GOLD, (6, 6, 4), (9, 8, 4), (5, 9, 3), (10, 5, 3))

# ---------------------------------------------------------------- to eat
SHELL = ['', '', '', '     ######', '   ##########', '  ############', ' ##############', ' ##############', ' ##############', '  ############', '   ##########', '     ######']
i = Icon('oyster'); i.shape(SHELL, SLATE, grain=.2, seed=9)
for x in range(3, 13):
    i.put(x, 7 + (x in (3, 12)), FLESH[3 + x % 2]); i.put(x, 8, FLESH[2])
i = Icon('grilled_oyster'); i.shape(SHELL, SLATE, grain=.2, seed=9)
for x in range(4, 12):
    for y in range(6, 10):
        i.put(x, y, COOKED[3 + (x * y) % 3])
dots(i, GLOW, (6, 7, 2), (9, 8, 2), (7, 6, 1))
LEG = ['', '            ##', '          #####', '         ######', '        ######', '       #####', '      #####', '     ######', '    ######', '   ######', '   #####', '  #####', '  ###', ' ###', ' ##']
i = Icon('crab_leg'); i.shape(LEG, CORAL, grain=.05, seed=10); dots(i, CORAL, (8, 7, 0), (7, 8, 0), (4, 11, 0), (12, 3, 5))
i = Icon('cooked_crab_leg'); i.shape(LEG, COOKED, grain=.05, seed=10); dots(i, FLESH, (11, 3, 5), (12, 3, 5), (11, 4, 4), (12, 2, 4))
i = Icon('chowder'); i.shape(['', '', '', '', '   ##########', ' ##############', ' ##############', ' ##############', ' ##############', '  ############', '  ############', '   ##########', '    ########'], WOOD, seed=11)
for x in range(2, 14):
    i.put(x, 5, FLESH[4]); i.put(x, 6, FLESH[3 + x % 2])
dots(i, CORAL, (4, 5, 3), (5, 5, 3), (9, 6, 3), (10, 5, 4)); dots(i, SEA, (7, 5, 2), (12, 6, 2), (7, 6, 3))

# ---------------------------------------------------------------- what the great ones leave
i = Icon('kraken_eye'); i.shape(['', '', '     ######', '    ########', '   ##########', '  ############', '  ############', '  ############', '  ############', '  ############', '  ############', '   ##########', '    ########', '     ######'], GOLD, seed=12)
for y in range(4, 12):
    i.put(7, y, INK); i.put(8, y, INK)
for x in (6, 9):
    for y in (6, 7, 8, 9):
        i.put(x, y, INK)
i.put(6, 5, GOLD[5]); i.put(5, 5, GOLD[5])
i = Icon('empress_crown'); i.shape(['', '       ##', '  ##   ##   ##', '  ##  ####  ##', '   ## #### ##', ' # ########## #', ' ##############', '  ############', '  ############', '  ############', '  ############', '   ##########'], PEARL, seed=13); dots(i, ROSE, (7, 8, 3), (8, 8, 4), (7, 9, 2), (8, 9, 3)); dots(i, SEA, (4, 9, 3), (11, 9, 3))
i = Icon('station_key'); i.shape(['', ' ######', '########', '###  ###', '##    ##', '###  ###', '########', ' ########', '     #####', '       #####', '        #####', '         ## ##', '         #   ##', '              ##', '             ##'], BRASS, seed=14)

# ---------------------------------------------------------------- weapons and tools
i = Icon('tooth_blade')
handle(i, (1, 14), (4, 11))
for k, (x, y) in enumerate(line((4, 10), (13, 1))):
    i.put(x, y, SLATE[3]); i.put(x + 1, y, SLATE[2]); i.put(x + 1, y + 1, SLATE[1])
    if k % 2 == 0:
        dots(i, BONE, (x - 1, y - 1, 5), (x - 1, y, 4), (x - 2, y - 1, 1)); dots(i, BONE, (x + 2, y + 1, 4), (x + 2, y + 2, 2))
for x, y in line((2, 9), (6, 13)):
    i.put(x, y, BRASS[3])
i = Icon('volt_spear')
handle(i, (1, 14), (10, 5), STEEL)
dots(i, VOLT, *[(x, y, 4) for x, y in line((10, 5), (15, 0))], (11, 3, 3), (12, 2, 3), (13, 1, 3), (12, 5, 3), (13, 4, 3), (14, 3, 3), (9, 4, 3), (11, 6, 3), (13, 2, 5), (12, 3, 5))
i = Icon('harpoon'); handle(i, (1, 14), (10, 5), STEEL)
dots(i, STEEL, (14, 1, 5), (13, 2, 5), (12, 3, 4), (11, 4, 4), (13, 1, 3), (14, 2, 2), (10, 2, 4), (11, 2, 4), (12, 2, 4), (10, 3, 2), (13, 5, 3), (13, 4, 3), (13, 3, 4), (12, 5, 1))
i = Icon('harpoon_gun')
for k, (x, y) in enumerate(line((3, 11), (12, 2))):
    for d, n in ((-1, 4), (0, 3), (1, 1)):
        i.put(x + d, y + d, BRASS[n]) if k < 8 else i.put(x, y, STEEL[4])
        i.put(x + d + 1, y + d, BRASS[max(0, n - 1)]) if k < 8 else None
dots(i, STEEL, (13, 1, 5), (14, 0, 5), (12, 1, 3), (14, 2, 3)); dots(i, WOOD, (2, 12, 3), (1, 13, 3), (2, 13, 2), (1, 14, 2), (3, 13, 1), (2, 14, 1), (6, 11, 3), (7, 12, 3), (7, 13, 2), (6, 12, 1), (8, 13, 1))
i = Icon('depth_charge'); i.shape(['      ####', '      #  #', '    ########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '    ########'], SLATE, seed=15)
for x in range(3, 13):
    i.put(x, 5, CORAL[3 if x % 3 else 2]); i.put(x, 10, CORAL[3 if x % 3 else 2])
dots(i, GOLD, (7, 7, 4), (8, 7, 4), (7, 8, 3), (8, 8, 3))
i = Icon('sea_scooter'); i.shape(['', '', '', '   #######', '  ##########', ' ############', ' #############', ' #############', ' ############', '  ##########', '   #######'], BRASS, seed=16); dots(i, GLASS, (3, 6, 4), (3, 7, 3), (4, 6, 5), (4, 7, 4)); dots(i, STEEL, (13, 3, 4), (13, 4, 4), (13, 9, 3), (13, 10, 3), (14, 3, 2), (14, 10, 2), (14, 6, 4), (14, 7, 3), (7, 11, 4), (7, 12, 4), (8, 13, 3), (9, 13, 3), (10, 12, 4), (10, 11, 4)); dots(i, CORAL, (8, 5, 3), (9, 5, 3), (8, 6, 2))
i = Icon('sonar'); i.shape(['', '     ######', '   ##########', '  ############', '  ############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', '  ############', '  ############', '   ##########', '     ######'], BRASS, seed=17)
for y in range(3, 13):
    for x in range(3, 13):
        d = math.hypot(x - 7.5, y - 7.5)
        if d < 4.8:
            i.put(x, y, GLOW[2] if abs(d - 3.7) < .45 or abs(d - 1.6) < .4 else SEA[0])
for x, y in line((8, 7), (11, 4)):
    i.put(x, y, GLOW[4])
dots(i, CORAL, (5, 9, 4), (10, 9, 3))
i = Icon('bottle_note'); i.shape(['      ####', '      ####', '      ####', '     ######', '    ########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '    ########'], GLASS, seed=18)
dots(i, WOOD, (6, 0, 3), (7, 0, 4), (8, 0, 3), (9, 0, 2), (6, 1, 2), (7, 1, 3), (8, 1, 3), (9, 1, 1))
for y in range(6, 12):
    for x in range(5, 11):
        i.put(x, y, SAND[4 if (x + y) % 5 else 3])
dots(i, CORAL, (6, 8, 2), (7, 7, 2), (8, 8, 2), (9, 9, 2), (8, 10, 1))
i = Icon('maw_lash')
handle(i, (1, 14), (5, 10), BONE)
for k, (x, y) in enumerate([(6, 9), (7, 8), (8, 7), (9, 6), (10, 5), (11, 4), (12, 3), (12, 2), (11, 1), (10, 1), (9, 1), (8, 2), (8, 3), (9, 4)]):
    w = 1 if k < 7 else 0
    dots(i, KRAKEN, (x + 1, y + 1, 1), (x, y, 4), (x + w, y, 3), (x, y + w, 2))
    if k % 2 == 0:
        i.put(x, y, FLESH[4])
i = Icon('moon_sceptre'); handle(i, (1, 14), (10, 5), PEARL)
i.shape(['', '', '', '', ''], PEARL)
for y in range(0, 8):
    for x in range(8, 16):
        d = math.hypot(x - 11.5, y - 3.5)
        if d < 2.6:
            i.put(x, y, ROSE[5 if (x, y) in ((10, 2), (11, 2), (10, 3)) else 4 if d < 1.8 else 2])
        elif d < 3.9 and (x + y) % 2:
            i.put(x, y, PEARL[4])

# ---------------------------------------------------------------- to wear
FINS = ['', '', '', '   ###    ###', '   ###    ###', '   ###    ###', '   ####  ####', '   ####  ####', '  #####  #####', '  #####  #####', ' ######  ######', ' ######  ######', '#######  #######', '# ## ##  ## ## #']
GLOBE = ['      ####', '    ########', '   ##########', '  ############', '  ############', '  ############', '  ############', '  ############', '  ############', '   ##########', '    ########', '  ############', '  ############']
for kind, metal, cloth, glow in (('diving', COPPER, CANVAS, GLASS), ('abyssal', ABYSS, SLATE, GLOW)):
    i = Icon(f'{kind}_helmet'); i.shape(GLOBE, metal, seed=19)
    for y in range(4, 9):
        for x in range(5, 11):
            if not (x in (5, 10) and y in (4, 8)):
                i.put(x, y, glow[4 if x + y < 11 else 2 if x + y > 14 else 3])
    i = Icon(f'{kind}_suit'); i.shape(T.ARMOUR['chestplate'], cloth, grain=.06, seed=20)
    for x in range(5, 11):
        i.put(x, 4, metal[4]); i.put(x, 5, metal[2])
    dots(i, metal, (6, 8, 3), (7, 8, 4), (8, 8, 4), (9, 8, 3), (6, 9, 2), (9, 9, 2), (7, 10, 2), (8, 10, 2)); dots(i, glow, (7, 9, 4), (8, 9, 3))
    i = Icon(f'{kind}_leggings'); i.shape(T.ARMOUR['leggings'], cloth, grain=.06, seed=21)
    for x in range(3, 13):
        i.put(x, 2, metal[3 + x % 2])
    dots(i, metal, (4, 8, 4), (5, 8, 3), (10, 8, 4), (11, 8, 3), (4, 9, 2), (11, 9, 2))
    i = Icon(f'{kind}_flippers'); i.shape(FINS, metal if kind == 'abyssal' else SEA, seed=22)
    for legs in (False, True):
        name = f'worn_{kind}' + '_legs' * legs
        worn(name, cloth, glow, legs)
        im = T.DONE[name]; px = im.load()
        if legs:
            for x in range(16, 40):
                px[x, 27] = metal[3 + x % 2] + (255,)
            continue
        for y in range(0, 16):  # the helmet is all metal, with a window in front
            for x in range(0, 32):
                if y < 8 and not 8 <= x < 24:
                    continue
                k = 3 + (y < 2) - (y > 13) + ((x * 7 + y * 3) % 11 == 0)
                px[x, y] = metal[min(5, k)] + (255,)
        for y in range(9, 15):
            for x in range(9, 15):
                px[x, y] = (0, 0, 0, 0) if 9 < y < 14 and 9 < x < 14 else metal[1] + (255,)
        for y in (11, 12):  # small windows at the sides
            for x in (3, 4, 19, 20):
                px[x, y] = glow[3] + (255,)
        for x in range(16, 40):  # the collar
            px[x, 20] = metal[4] + (255,); px[x, 21] = metal[2] + (255,)
        for x, y in ((0, 0),):
            pass
        for y in range(28, 32):  # flippers
            for x in range(0, 16):
                px[x, y] = (metal if kind == 'abyssal' else SEA)[3 - (y == 31) + x % 2] + (255,)

# ---------------------------------------------------------------- eggs
def egg(name, r, spots):
    i = Icon('egg_' + name)
    i.shape(['', '      ####', '     ######', '    ########', '    ########', '   ##########', '   ##########', '   ##########', '  ############', '  ############', '  ############', '  ############', '   ##########', '   ##########', '    ########'], r, seed=name)
    d = random.Random(name)
    for _ in range(11):
        x, y = d.randrange(5, 11), d.randrange(4, 13)
        i.put(x, y, spots[4]); i.put(x + 1, y, spots[3])


for name, a, b in (('moonjelly', MOON, ROSE), ('lumajelly', SEA, GLOW), ('mantaray', NIGHT, PEARL), ('bluewhale', ABYSS, FLESH), ('sunfish', STEEL, PEARL), ('seahorse', GOLD, ROSE), ('lanternfish', NIGHT, GLOW), ('reefcrab', CORAL, FLESH),
                   ('tigershark', SEA, SLATE), ('hammerhead', SLATE, FLESH), ('anglerfish', WOOD, GLOW), ('volteel', ABYSS, VOLT), ('deepdiver', BRASS, CANVAS)):
    egg(name, a, b)

# ---------------------------------------------------------------- blocks
def block(name, f):
    i, d = Icon(name), random.Random(name)
    for y in range(16):
        for x in range(16):
            i.put(x, y, f(x, y, d))
    return i


def rough(r, lo=1, hi=4):
    """Soft patches that meet at the edges of the block."""
    d = random.Random(str(r[2]))
    h = [[d.random() for _ in range(16)] for _ in range(16)]
    h = [[sum(h[(y + a) % 16][(x + b) % 16] for a in (-1, 0, 1) for b in (-1, 0, 1)) / 9 for x in range(16)] for y in range(16)]
    lo_, hi_ = min(map(min, h)), max(map(max, h))
    return lambda x, y, _: r[lo + round((hi - lo) * (h[y][x] - lo_) / (hi_ - lo_))]


DEEPSLATE = ramp('28282e', '35353d', '424249', '505058', '5f5f68', '72727b')
i = block('abyssal_ore', rough(DEEPSLATE))
for cx, cy in ((3, 3), (11, 2), (7, 8), (2, 12), (12, 12)):
    dots(i, ABYSS, (cx, cy, 5), (cx + 1, cy, 4), (cx, cy + 1, 3), (cx + 1, cy + 1, 3), (cx + 2, cy + 1, 2), (cx - 1, cy + 1, 2), (cx + 1, cy - 1, 3), (cx, cy + 2, 1))
i = block('abyssal_block', lambda x, y, d: ABYSS[4 if x == 0 or y == 0 else 1 if x == 15 or y == 15 else 3 if (x + y) % 9 in (0, 1) else 2])
for x, y in ((2, 2), (13, 2), (2, 13), (13, 13)):
    i.put(x, y, ABYSS[5])
i = block('jelly_lamp', rough(GLOW, 2, 5))
for x in range(16):
    for p in ((x, 0), (0, x), (x, 15), (15, x)):
        i.put(*p, MOON[2 + (sum(p) % 2)])
i = block('pearl_block', lambda x, y, d: PEARL[2 if x in (0, 15) or y in (0, 15) else 4])
for y in range(16):
    for x in range(16):
        d = math.hypot(x - 7.5, y - 7.5)
        if d < 5.5:
            i.put(x, y, PEARL[1] if d > 4.7 else PEARL[5] if x + y < 11 else ROSE[5] if x + y > 18 else PEARL[4])
i = block('oyster_bed', rough(SAND, 1, 4))
for cx, cy in ((3, 3), (10, 2), (6, 8), (12, 9), (2, 12), (9, 13)):
    for a, b, n in ((-2, 0, 1), (-1, -1, 3), (0, -1, 4), (1, -1, 3), (2, 0, 1), (-1, 0, 4), (0, 0, 5), (1, 0, 3), (-1, 1, 1), (0, 1, 1), (1, 1, 1)):
        i.put((cx + a) % 16, (cy + b) % 16, SLATE[n])
    i.put(cx, cy, PEARL[5])
i = block('oyster_bed_side', rough(SAND, 1, 4))
i = block('air_bell', lambda x, y, d: BRASS[4 if y == 0 else 1 if y == 15 or x in (0, 15) else 3 if y in (1, 2, 12, 13) else 2])
for y in range(4, 12):
    for x in range(3, 13):
        if math.hypot(x - 7.5, (y - 7.5) * 1.1) < 4.6:
            i.put(x, y, GLASS[4 if x + y < 12 else 2 if x + y > 17 else 3])
for p in ((5, 9), (9, 6), (8, 9), (10, 8)):
    i.put(*p, GLASS[5])
i = block('air_bell_top', lambda x, y, d: BRASS[1 if x in (0, 15) or y in (0, 15) else 2 if math.hypot(x - 7.5, y - 7.5) > 6 else 4 if (x + y) % 3 else 3])
for y in range(5, 11):
    for x in range(5, 11):
        i.put(x, y, SLATE[1 if (x + y) % 2 else 3])

if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n, im in T.DONE.items():
        im.save(os.path.join(OUT, n + '.png'))
    if len(sys.argv) > 1:
        sheet = Image.new('RGBA', (12 * 136, ((len(T.DONE) + 11) // 12) * 136), (139, 139, 139, 255))
        for k, im in enumerate(T.DONE.values()):
            s = im.resize((im.width * (8 if im.width == 16 else 2), im.height * (8 if im.width == 16 else 2)), 0)
            sheet.paste(s, (k % 12 * 136 + 4, k // 12 * 136 + 4), s)
        sheet.save(sys.argv[1])
    print(len(T.DONE), 'pictures')

# ---------------------------------------------------------------- the Pearlmonger, as a player's skin
def person():
    from PIL import ImageDraw
    img = Image.new('RGBA', (64, 64))
    d = ImageDraw.Draw(img)
    grain = random.Random('pearlmonger')

    def box(u, v, w, h, deep, paint):
        """The six faces of a box as a skin lays them out; `paint(face, x, y, w, h)` gives a colour or none."""
        for face, x0, y0, fw, fh in (('top', u + deep, v, w, deep), ('bottom', u + deep + w, v, w, deep), ('right', u, v + deep, deep, h),
                                     ('front', u + deep, v + deep, w, h), ('left', u + deep + w, v + deep, deep, h), ('back', u + 2 * deep + w, v + deep, w, h)):
            for y in range(fh):
                for x in range(fw):
                    c = paint(face, x, y, fw, fh)
                    if c:
                        k = 1 + grain.uniform(-.05, .05)
                        d.point((x0 + x, y0 + y), tuple(min(255, int(q * k)) for q in c) + (255,))

    skin, hair, coat, shirt = ramp('7a4a2c', '93603c', 'a9744a'), ramp('d9dde0', 'b7bec4'), SEA, CANVAS

    def head(f, x, y, w, h):
        if f == 'front':
            if y >= 5 and not (y == 5 and x in (3, 4)):
                return hair[(x + y) % 2]  # a beard
            if y == 3 and x in (1, 2, 5, 6):
                return (245, 245, 240) if x in (1, 6) else (40, 110, 120)
            return skin[2 if y > 1 else 1]
        return hair[1] if f == 'back' else skin[1]
    box(0, 0, 8, 8, 8, head)

    def hat(f, x, y, w, h):  # a wide cap with a pearl on it
        if f == 'top':
            return coat[2 + (x + y) % 2]
        if f != 'bottom' and y < 2:
            return PEARL[4] if f == 'front' and x in (3, 4) else coat[1] if y else coat[3]
        return None
    box(32, 0, 8, 8, 8, hat)

    def body(f, x, y, w, h):
        if f == 'front' and x in (3, 4) and y < 8:
            return PEARL[3 + y % 2] if y < 5 else shirt[4]
        if y in (8, 9) and f not in ('top', 'bottom'):
            return BRASS[4] if f == 'front' and x in (3, 4) else WOOD[1]
        return coat[2 if (x + y) % 5 else 1]
    box(16, 16, 8, 12, 4, body)

    def arm(f, x, y, w, h):
        return skin[1] if f == 'bottom' or f not in ('top',) and y > 8 else shirt[4] if y == 8 and f != 'top' else coat[2 if (x + y) % 5 else 1]

    def leg(f, x, y, w, h):
        return WOOD[1 + (y == 8)] if f == 'bottom' or f != 'top' and y > 7 else shirt[2 + (x + y) % 2]
    for u, v, f in ((40, 16, arm), (32, 48, arm), (0, 16, leg), (16, 48, leg)):
        box(u, v, 4, 12, 4, f)
    img.save(os.path.join(OUT, 'pearlmonger.png'))


if __name__ == '__main__':
    person()
