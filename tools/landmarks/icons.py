#!/usr/bin/env python3
"""Draws Landmarks' items and worn armour (plugins/landmarks/assets/*.png), with the brushes of the
Emberdeep generator. All of it is original art.

    python3 tools/landmarks/icons.py [preview.png]
"""
import math, os, sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(HERE, '../emberdeep'))
import textures as T
from models import BARK, BLOOM, CORAL, DEEP, FLAME, GOLD, ICE, LEAF, SEA, SNOW, STONE, STORM, VIOLET, VOID, CLOTH_RED, COPPER
from textures import BONE, STEEL, WOOD, Icon, handle, line, sword, worn

OUT = os.path.join(HERE, '../../plugins/landmarks/assets')
T.DONE.clear()
BRONZE = COPPER
ORB = ['', '', '     ######', '    ########', '   ##########', '  ############', '  ############', '  ############', '  ############', '  ############', '  ############', '   ##########', '    ########', '     ######']


def orb(name, ramp, marks=(), glow=None, seed=1):
    i = Icon(name)
    i.shape(ORB, ramp, grain=.08, seed=seed)
    for x, y, n in marks:
        i.put(x, y, (glow or ramp)[n])
    return i


# ---------------------------------------------------------------- what the bosses leave
orb('warden_core', STONE, [(x, y, 4) for x, y in ((7, 5), (8, 5), (6, 6), (9, 6), (7, 7), (8, 7), (7, 8), (8, 9), (6, 9), (9, 10), (5, 8), (10, 7))] + [(7, 6, 5), (8, 6, 5), (7, 9, 3), (8, 8, 5)], FLAME)
i = orb('watcher_eye', BONE)
for x, y, n in [(x, y, 3 if math.hypot(x - 7.5, y - 7.5) > 2.2 else 4) for x in range(4, 12) for y in range(4, 12) if math.hypot(x - 7.5, y - 7.5) < 3.3]:
    i.put(x, y, VIOLET[n])
for y in range(5, 11):
    i.put(7, y, VOID[0]); i.put(8, y, VOID[0])
i.put(6, 5, VIOLET[5])
i = orb('sun_heart', FLAME, [(6, 5, 5), (7, 5, 5), (6, 6, 5), (8, 8, 4)])
for x, y in ((7, 0), (8, 0), (0, 7), (0, 8), (15, 7), (15, 8), (7, 15), (8, 15), (2, 2), (13, 2), (2, 13), (13, 13), (7, 1), (8, 14), (1, 8), (14, 7)):
    i.put(x, y, GOLD[4])
i = Icon('frozen_tear')
i.shape(['       ##', '       ##', '      ####', '      ####', '     ######', '     ######', '    ########', '   ##########', '   ##########', '  ############', '  ############', '  ############', '  ############', '   ##########', '    ########'], ICE, grain=.05, seed=2)
for x, y in ((6, 6), (5, 8), (5, 9), (4, 10), (6, 7)):
    i.put(x, y, SNOW[5])
i = orb('heartwood', BARK, [(x, y, 2) for x, y in ((7, 4), (10, 7), (4, 8), (7, 11), (6, 5), (9, 5), (5, 9), (10, 9))], BARK, 3)
for x, y, n in ((7, 7, 5), (8, 7, 5), (7, 8, 4), (8, 8, 4), (6, 7, 3), (9, 8, 3), (7, 6, 3), (8, 9, 3)):
    i.put(x, y, BLOOM[n])
for x, y in ((9, 1), (10, 1), (11, 0), (8, 2), (10, 2)):
    i.put(x, y, LEAF[4 if x % 2 else 3])
i = orb('storm_core', STORM, seed=4)
for x, y in ((9, 3), (8, 4), (8, 5), (7, 6), (6, 7), (7, 7), (8, 7), (9, 7), (8, 8), (7, 9), (7, 10), (6, 11)):
    i.put(x, y, SNOW[5])
i = Icon('buried_crown')
i.shape(['', '', '', '  #    ##    #', ' ###  ####  ###', '  ## ###### ##', '  ############', '  ############', '  ############', '  ############', '  ############', '  ############', '   ##########'], GOLD, seed=5)
for x, y, c in ((7, 9, CLOTH_RED[4]), (8, 9, CLOTH_RED[4]), (7, 8, CLOTH_RED[5]), (8, 8, CLOTH_RED[3]), (4, 9, STORM[4]), (11, 9, STORM[4])):
    i.put(x, y, c)
orb('tide_pearl', SEA, [(6, 5, 5), (5, 6, 5), (6, 6, 5), (9, 10, 4)])
for x, y in ((4, 12), (5, 13), (6, 13), (7, 13), (8, 13), (9, 13), (10, 13), (11, 12), (3, 11), (12, 11)):
    T.DONE['tide_pearl'].load()[x, y] = CORAL[3] + (255,)
i = Icon('laurel')
for e in (0, 1):
    for k in range(9):
        a = math.pi * (.62 + .1 * k)
        x, y = 7.5 + math.cos(a) * 5.5, 7.5 - math.sin(a) * -5.5
        for d, n in ((0, 3), (1, 4)):
            q = (round(x - d * .8), round(y - d))
            i.put(15 - q[0] if e else q[0], 15 - q[1] if False else q[1], GOLD[n])
for x, y in ((6, 13), (7, 14), (8, 14), (9, 13)):
    i.put(x, y, CLOTH_RED[3])
i = Icon('relic_fragment')
i.shape(['', '       ##', '     #####', '    ########', '    #########', '   ##########', '   ###########', '  ############', '  ###########', '   ##########', '   #########', '    ########', '     #####', '      ##'], STONE, grain=.1, seed=6)
for x, y in line((5, 5), (8, 8)) + line((8, 8), (7, 11)) + line((8, 8), (11, 6)):
    i.put(x, y, GOLD[4])

# ---------------------------------------------------------------- weapons
sword('hollow_edge', VOID, VOID, VIOLET)
sword('sunlance', GOLD, FLAME, FLAME)
sword('frostfang', ICE, SNOW, SNOW)
sword('gladius', STEEL, GOLD, None)
i = Icon('stonefist')
handle(i, (2, 14), (8, 7))
i.shape(['', '       ####', '      #######', '     #########', '     ##########', '     ###########', '      ##########', '       #########', '         #######', '          #####', '           ###'], STONE, grain=.1, seed=3)
for x, y in ((8, 4), (9, 5), (10, 6), (9, 4), (11, 7), (12, 6)):
    i.put(x, y, FLAME[4])
i = Icon('thornwhip')
handle(i, (1, 14), (5, 10), BARK)
pts = [(6, 9), (7, 8), (8, 7), (9, 6), (10, 5), (11, 4), (11, 3), (10, 2), (9, 1), (8, 1), (7, 2), (6, 3), (6, 4), (7, 5)]
for k, (x, y) in enumerate(pts):
    i.put(x + 1, y + 1, LEAF[0]); i.put(x, y, LEAF[4 if k % 3 else 3])
for x, y in ((9, 8), (12, 5), (12, 2), (8, 0), (5, 2), (7, 6), (10, 7)):
    i.put(x, y, BLOOM[4])
i = Icon('stormcaller')
handle(i, (2, 14), (10, 5), STEEL)
for x, y in [(9, 3), (9, 4), (10, 2), (11, 1), (12, 1), (13, 2), (14, 3), (14, 4), (13, 5), (12, 6), (11, 6)]:
    i.put(x, y, GOLD[4]); i.put(x + (x > 11), y + 1, GOLD[1]) if y > 4 else None
for x in range(10, 14):
    for y in range(2, 6):
        if (x, y) not in ((10, 2), (13, 2), (13, 5)):
            i.put(x, y, STORM[5 if (x, y) in ((11, 3), (12, 2)) else 4 if x + y < 16 else 3])
i = Icon('tidecaller')
handle(i, (1, 14), (9, 6), GOLD)
for a, b in (((9, 6), (14, 1)), ((7, 5), (11, 1)), ((10, 8), (14, 4))):
    for x, y in line(a, b):
        i.put(x + 1, y + 1, SEA[0]); i.put(x, y, SEA[4])
for x, y in line((7, 5), (10, 8)):
    i.put(x, y, SEA[3])
for x, y in ((14, 1), (11, 1), (14, 4)):
    i.put(x, y, SEA[5])
i = Icon('kings_pick')
handle(i, (2, 14), (11, 4))
for k, (x, y) in enumerate([(4, 2), (5, 1), (6, 1), (7, 1), (8, 1), (9, 2), (10, 2), (11, 3), (12, 4), (13, 5), (13, 6), (14, 7), (14, 8), (14, 9), (14, 10), (13, 11)]):
    i.put(x, y, GOLD[4])
    i.put(x - 1 if k > 7 else x, y if k > 7 else y + 1, GOLD[2])
    i.put(x - 2 if k > 8 and k < 15 else x, y if k > 8 else y + 2, DEEP[1]) if 1 < k < 13 else None
i.put(11, 3, CLOTH_RED[4]); i.put(12, 4, CLOTH_RED[4])

# ---------------------------------------------------------------- things to carry
i = Icon('pathfinder')
i.shape(['', '     ######', '   ##########', '  ############', '  ############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', '  ############', '  ############', '   ##########', '     ######'], BRONZE, seed=2)
for y in range(3, 13):
    for x in range(3, 13):
        if math.hypot(x - 7.5, y - 7.5) < 4.6:
            i.put(x, y, BONE[4] if (x * 3 + y) % 7 else BONE[3])
for x, y in ((7, 4), (8, 4), (7, 5), (8, 5), (6, 6), (9, 6), (6, 7), (9, 7), (5, 10), (6, 10), (7, 10), (8, 10), (9, 10), (10, 10), (6, 8), (9, 8), (6, 9), (9, 9)):
    i.put(x, y, STONE[1])  # a tower on its face
i = Icon('feather_charm')
for k, (x, y) in enumerate(line((3, 13), (13, 2))):
    for d in range(-min(3, k // 2 + 1), min(3, k // 2 + 1) + 1):
        for q in (0, 1):
            i.put(x + d + q, y + d, SNOW[4 if d < 0 else 3] if abs(d) < 3 else SNOW[1])
for x, y in line((3, 13), (13, 2)):
    i.put(x, y, STORM[3])
for x, y in ((2, 14), (1, 15), (3, 12), (2, 12)):
    i.put(x, y, GOLD[4])
i = Icon('delvers_lamp')
i.shape(['      ####', '     #    #', '     #    #', '    ########', '    ########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '    ########', '    ########'], STEEL, seed=5)
for y in range(5, 11):
    for x in range(5, 11):
        i.put(x, y, FLAME[5 if abs(x - 7.5) < 1 and 6 < y < 10 else 4 if abs(x - 7.5) < 2 else 3])
for p, m in T.ARMOUR.items():
    i = Icon(f'relic_{p}')
    i.shape(m, STONE, grain=.09, seed=p)
    for x, y in T.GLINTS[p]:
        i.put(x, y, GOLD[4 if (x + y) % 2 else 3])
worn('worn_relic', STONE, GOLD, False, GOLD)
worn('worn_relic_legs', STONE, GOLD, True)

if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n, im in T.DONE.items():
        im.save(os.path.join(OUT, n + '.png'))
    if len(sys.argv) > 1:
        sheet = Image.new('RGBA', (8 * 136, ((len(T.DONE) + 7) // 8) * 136), (139, 139, 139, 255))
        for k, im in enumerate(T.DONE.values()):
            s = im.resize((im.width * (8 if im.width == 16 else 2), im.height * (8 if im.width == 16 else 2)), 0)
            sheet.paste(s, (k % 8 * 136 + 4, k // 8 * 136 + 4), s)
        sheet.save(sys.argv[1])
    print(len(T.DONE), 'pictures')
