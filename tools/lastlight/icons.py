#!/usr/bin/env python3
"""Draws Lastlight's items and worn armour (plugins/lastlight/assets/*.png), with the brushes of the
Emberdeep generator. All of it is original art.

    python3 tools/lastlight/icons.py [preview.png]
"""
import math, os, sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path += [os.path.join(HERE, '../emberdeep'), os.path.join(HERE, '../landmarks')]
import textures as T
from textures import BONE, Icon, handle, line, sword, worn
from beasts import BLUESTAR, COPPER, DUSK, GLASS, GOLD, HUSH, MILK, STAR, STEEL, TEAL, VIOLET, VOID, ramp

OUT = os.path.join(HERE, '../../plugins/lastlight/assets')
T.DONE.clear()
METAL = ramp('14142c', '2c3162', '50609f', '86a1d6', 'c0dbf6', 'ffffff')
MEAT = ramp('2a0c2c', '58204f', '8f3a72', 'c25f8e', 'e693ab', 'fbd0d3')
COOKED = ramp('2a1218', '54262a', '824235', 'ab6844', 'd0965f', 'f0c892')
HONEY = ramp('4a2a10', '8f5418', 'd18a26', 'f7bd45', 'ffe08a', 'fffbe0')
STARS = [(7, 1), (8, 1), (7, 14), (8, 14), (1, 7), (1, 8), (14, 7), (14, 8)]


def put(i, pts, c):
    for x, y in pts:
        i.put(x, y, c)


def star(i, x, y, r, ramp_, core=5):
    """A star of four points."""
    for d in range(r, 0, -1):
        put(i, ((x + d, y), (x - d, y), (x, y + d), (x, y - d)), ramp_[max(2, core - d)])
    i.put(x, y, ramp_[core])


# ---------------------------------------------------------------- things to find
i = Icon('raw_star')
i.shape(['', '       ##', '      ####', '     #####', ' ##########', ' ############', '  #############', '   ###########', '   ##########', '    #########', '   ###########', '   ####   ####', '  ###      ###', '  ##        #'], METAL, grain=.14, seed=1)
star(i, 7, 7, 3, BLUESTAR)
put(i, ((5, 9), (10, 6), (9, 10)), STAR[4])

i = Icon('star_ingot')
i.shape(['', '', '', '', '      #######', '    ###########', '   #############', '  ##############', ' ##############', ' #############', ' ###########', '  ########'], METAL, grain=.04, seed=2)
put(i, line((4, 7), (11, 5)), METAL[5]); star(i, 10, 8, 2, BLUESTAR)

i = Icon('void_silk')
for k in range(5):
    for t in range(40):
        a = t / 40 * math.tau
        x, y = 7.5 + math.cos(a) * (5.6 - k * .9), 7.5 + math.sin(a) * (4.4 - k * .75)
        i.put(round(x), round(y), DUSK[1 + (k + (t // 5)) % 5])
put(i, line((11, 11), (15, 15)), DUSK[4]); put(i, ((6, 5), (9, 9), (4, 8)), TEAL[4])

i = Icon('queen_facet')
i.shape(['', '     ######', '    ########', '   ##########', '  ############', ' ##############', ' ##############', '  ############', '   ##########', '    ########', '     ######', '      ####', '       ##'], GLASS, grain=.05, seed=3)
put(i, line((1, 6), (14, 6)), GLASS[4]); put(i, line((5, 1), (5, 5)) + line((10, 1), (10, 5)) + line((5, 7), (7, 12)) + line((10, 7), (8, 12)), GLASS[5])

i = Icon('blank_page')
i.shape(['   #########', '   ##########', '   ###########', '   ###########', '   ###########', '   ###########', '  ############', '  ###########', '  ###########', '  ###########', '  ###########', ' ############', ' ###########', ' ###########', '  #  ### ##'], MILK, seed=4)
for x, y in ((3, 3), (11, 6), (10, 11), (4, 12)):
    i.put(x, y, MILK[2])
for y in range(4, 11):
    for x in range(5, 10):
        i.put(x, y, MILK[5 if (x + y) % 5 else 4])
put(i, ((11, 0), (12, 1), (11, 1)), MILK[1])

i = Icon('last_ember')
for y in range(16):
    for x in range(16):
        d = math.hypot(x - 7.5, y - 7.5)
        if d < 3.6:
            i.put(x, y, VOID[1 if d > 2 else 0])
        elif d < 5.2:
            i.put(x, y, STAR[5 if d < 4.4 else 3])
        elif d < 6.1:
            i.put(x, y, GOLD[1])
put(i, STARS, STAR[4]); put(i, ((7, 0), (8, 0), (0, 7), (15, 8), (7, 15), (0, 8), (15, 7), (8, 15), (3, 3), (12, 3), (3, 12), (12, 12)), STAR[3]); i.put(8, 7, STAR[5]); i.put(7, 8, STAR[3])

# ---------------------------------------------------------------- weapons and tools
sword('dawnbreaker', STAR, GOLD, STAR)
sword('prismblade', GLASS, VIOLET, MILK)

i = Icon('unwriter')
handle(i, (2, 14), (11, 4), STEEL)
for k, (x, y) in enumerate([(12, 2), (11, 1), (10, 1), (9, 1), (8, 1), (7, 1), (6, 2), (5, 2), (4, 3), (3, 4), (2, 5), (2, 6), (1, 8)]):
    i.put(x, y, MILK[5]); i.put(x, y + 1, MILK[3 if k < 9 else 1])
    if k < 9:
        i.put(x, y + 2, HUSH[4]); i.put(x, y + 3, HUSH[2]) if 1 < k < 7 else None
put(i, ((12, 1), (13, 2), (13, 3), (12, 3)), HUSH[3]); put(i, ((3, 12), (4, 11)), MILK[4])


def bow(name, pull):
    i = Icon(name)
    for k, (x, y) in enumerate([(3, 1), (4, 1), (5, 1), (6, 1), (7, 2), (8, 2), (9, 3), (10, 4), (11, 5), (12, 6), (13, 7), (13, 8), (14, 9), (14, 10), (14, 11), (14, 12)]):
        i.put(x, y, METAL[5] if k % 5 == 2 else METAL[3]); i.put(x - 1 if k > 7 else x, y if k > 7 else y + 1, METAL[1])
    mid = (7 - pull, 8 + pull)
    for a in ((3, 2), (13, 12)):
        put(i, line(a, mid), BLUESTAR[3])
    if pull:
        put(i, line(mid, (mid[0] + 7, mid[1] - 7)), STAR[3]); star(i, mid[0] + 7, mid[1] - 7, 1 + (pull > 2), STAR)


bow('starfall_bow', 0)
for n in range(1, 4):
    bow(f'starfall_bow_{n}', n)

i = Icon('herders_crook')
handle(i, (2, 14), (9, 6), BONE)
for x, y in [(9, 5), (8, 4), (8, 3), (9, 2), (10, 1), (11, 1), (12, 1), (13, 2), (14, 3), (14, 4), (13, 5)]:
    i.put(x, y, BONE[4]); i.put(x + 1, y + 1, BONE[1]) if x < 13 else None
star(i, 11, 4, 1, TEAL)

i = Icon('star_pick')
handle(i, (2, 14), (11, 4))
for k, (x, y) in enumerate([(4, 2), (5, 1), (6, 1), (7, 1), (8, 1), (9, 2), (10, 2), (11, 3), (12, 4), (13, 5), (13, 6), (14, 7), (14, 8), (14, 9), (14, 10), (13, 11)]):
    i.put(x, y, METAL[5 if k % 5 == 2 else 4]); i.put(x - 1 if k > 7 else x, y if k > 7 else y + 1, METAL[2])
    i.put(x - 2 if k > 8 and k < 15 else x, y if k > 8 else y + 2, METAL[0]) if 1 < k < 13 else None
put(i, ((11, 4), (12, 5)), STAR[4])

# ---------------------------------------------------------------- things to carry
i = Icon('starhook')
for x, y in line((2, 13), (9, 6)):
    i.put(x, y, DUSK[4 if (x + y) % 2 else 3]); i.put(x + 1, y, DUSK[1])
put(i, ((1, 11), (1, 12), (1, 13), (2, 14), (3, 14), (4, 14)), DUSK[3])
for a, b in (((9, 6), (14, 1)), ((9, 6), (9, 1)), ((9, 6), (14, 6))):
    put(i, line(a, b), METAL[4])
put(i, ((8, 2), (8, 1), (13, 7), (14, 7), (15, 1), (15, 2), (13, 0)), METAL[2]); star(i, 10, 5, 2, STAR)

i = Icon('void_feather')
for k, (x, y) in enumerate(line((3, 13), (13, 2))):
    w = min(3, k // 2 + 1)
    for d in range(-w, w + 1):
        for q in (0, 1):
            i.put(x + d + q, y + d, VOID[4 if d < 0 else 3] if abs(d) < 3 else VOID[1])
put(i, line((3, 13), (13, 2)), VIOLET[4]); put(i, ((2, 14), (1, 15)), VIOLET[3]); put(i, ((9, 4), (6, 8), (11, 7)), STAR[4])

i = Icon('star_compass')
i.shape(['', '     ######', '   ##########', '  ############', '  ############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', ' ##############', '  ############', '  ############', '   ##########', '     ######'], METAL, seed=5)
for y in range(3, 13):
    for x in range(3, 13):
        if math.hypot(x - 7.5, y - 7.5) < 4.6:
            i.put(x, y, VOID[1 if (x * 3 + y) % 7 else 3])
star(i, 7, 7, 3, STAR); put(i, ((10, 5), (5, 10), (10, 10)), BLUESTAR[4])

# ---------------------------------------------------------------- food
STEAK = ['', '', '      ######', '    #########', '   ###########', '  #############', '  #############', ' ##############', ' #############', ' #############', '  ##########', '  ########', '   #####']
for n, r in (('raw_venison', MEAT), ('cooked_venison', COOKED)):
    i = Icon(n)
    i.shape(STEAK, r, grain=.12, seed=n)
    put(i, line((5, 5), (9, 4)) + line((4, 9), (8, 8)) + [(11, 7), (12, 6)], r[5]); put(i, ((6, 7), (10, 9)), STAR[4])
i = Icon('moth_honey')
i.shape(['      ####', '      ####', '       ##', '      ####', '    ########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '   ##########', '    ########'], HONEY, seed=6)
put(i, ((6, 0), (7, 0), (8, 0), (9, 0), (6, 1), (9, 1)), COOKED[3]); put(i, ((5, 5), (5, 6), (4, 7)), HONEY[5]); star(i, 8, 8, 2, STAR)
i = Icon('lumen_stew')
i.shape(['', '', '', '', '', '   ##########', ' ##############', ' ##############', ' ##############', ' ##############', '  ############', '  ############', '   ##########', '    ########'], T.WOOD, seed=7)
for x in range(2, 14):
    i.put(x, 6, TEAL[4 if x % 4 else 5]); i.put(x, 7, TEAL[3])
put(i, ((4, 5), (5, 5), (9, 5), (10, 5), (4, 4), (5, 4)), TEAL[5]); put(i, ((7, 5), (12, 6)), GLASS[3])

for p, m in T.ARMOUR.items():
    i = Icon(f'star_{p}')
    i.shape(m, METAL, grain=.09, seed=p)
    for x, y in T.GLINTS[p]:
        i.put(x, y, STAR[4 if (x + y) % 2 else 3])
worn('worn_star', METAL, STAR, False, STAR)
worn('worn_star_legs', METAL, STAR, True)

if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n, im in T.DONE.items():
        im.save(os.path.join(OUT, n + '.png'))
    if len(sys.argv) > 1:
        ims = [im for im in T.DONE.values() if im.size == (16, 16)]
        sheet = Image.new('RGB', (8 * 136, (len(ims) + 7) // 8 * 136), (90, 90, 100))
        for k, im in enumerate(ims):
            big = im.resize((128, 128), 0)
            sheet.paste(big, (k % 8 * 136 + 4, k // 8 * 136 + 4), big)
        sheet.save(sys.argv[1])
    print(len(T.DONE), 'pictures')
