"""Deepdelve: a town in halls below the ground, joined by tunnels, with a stair up to a hut."""
import math

import plans
import towns
from base import CHAIN, NS, SIDES, Byte, Build, candle, fire, full, lamp, leaves, mc, pool, put, slab, stairs
from plans import adult, animal, bed_of, guard, post_lamp, who
from shell import fence

ROCK = {'tuff': 5, 'deepslate': 5, 'cobbled_deepslate': 2, 'stone': 2}
BRICK = {'deepslate_bricks': 6, 'polished_deepslate': 2, 'cracked_deepslate_bricks': 1}
UP = 43  # how far below the ground's top the streets lie
CUT = 25  # where the stair leaves the hall


def bare(b):
    """A building without the joint that hangs it on a street."""
    for p, t in list(b.b.items()):
        if t.startswith('jigsaw'):
            f = b.nbt.pop(p)['final_state'].removeprefix('minecraft:')
            b.b[p] = f
    return b


def cavern(s, seed, rx, rz, h, doors=('north', 'south', 'west', 'east'), floor=None, flat=False):
    """A hall of 2 rx + 1 by 2 rz + 1, its floor at 0, rock all round."""
    b = Build(f'deep{seed}')
    ph = [b.r.random() * math.tau for _ in range(4)]
    b.room = set()
    for x in range(-rx, rx + 1):
        for z in range(-rz, rz + 1):
            d = min(rx - abs(x), rz - abs(z))
            corner = math.hypot(max(0, abs(x) - (rx - 9)), max(0, abs(z) - (rz - 9)))
            e = min(d, 9 - corner)  # how far from the wall
            wob = math.sin(x / 3 + ph[0]) + math.sin(z / 3 + ph[1])
            top = min(h, 3 + (e - 2) * 3.2 + wob * .8) if not flat else (h if e >= 2 else 0)
            for y in range(-3, h + 3):
                if e >= 2 and 1 <= y <= top:
                    b.set(x, y, z, 'air')
                    b.room.add((x, y, z))
                elif y == 0 and e >= 1:
                    b.set(x, y, z, b.pick(floor or s.path))
                else:
                    b.set(x, y, z, b.pick(ROCK))
    for f in doors:
        dx, dz = SIDES[f]
        n = rx if dx else rz
        for k in range(n - 6, n + 1):
            for w in range(-3, 4):
                x, z = dx * k + (w if dz else 0), dz * k + (w if dx else 0)
                for y in range(0, 7):
                    if abs(w) == 3 or y == 6:
                        if k > n - 3:
                            b.set(x, y, z, b.pick(BRICK))
                        elif (x, y, z) not in b.room and y < 6 and y and abs(w) < 3:
                            b.set(x, y, z, 'air')
                    else:
                        b.set(x, y, z, b.pick(s.path) if y == 0 else 'air')
        b.joint(dx * n, 1, dz * n, f, 'tunnel', 'tunnel', 'deepdelve/tunnels', 'air', prio=10)
    for f in SIDES:
        if f not in doors:
            pass
    return b


def ceiling(b, x, z, most=60):
    y = 1
    while b.get(x, y, z) == 'air' and y < most:
        y += 1
    return y - 1


def hang(b, x, z, y, what='copper_lantern[hanging=true,waterlogged=false]'):
    t = ceiling(b, x, z)
    if t <= y:
        return
    b.set(x, y, z, what)
    for k in range(y + 1, t + 1):
        b.set(x, k, z, CHAIN)


def chandelier(b, x, z, y):
    t = ceiling(b, x, z)
    if t < y + 2:
        return
    b.box(x - 1, y, z - 1, x + 1, y, z + 1, 'cut_copper_slab[type=bottom,waterlogged=false]')
    b.set(x, y, z, 'shroomlight')
    for i, k in SIDES.values():
        b.set(x + i, y, z + k, 'shroomlight')
    b.set(x, y + 1, z, 'cut_copper')
    for k in range(y + 2, t + 1):
        b.set(x, k, z, CHAIN)


def stone_teeth(b, n):
    """What drips from the ceiling where nothing else is."""
    cells = [(x, z) for x, y, z in b.room if y == 1]
    b.r.shuffle(cells)
    for x, z in cells[:n]:
        t = ceiling(b, x, z)
        if t < 9:
            continue
        q = b.r.randint(1, 4)
        for k in range(q):
            b.set(x, t - k, z, 'tuff' if k < q - 1 or q == 1 else 'tuff_wall')


def stair_tower(b):
    """The whole stair, from the hall's floor to the hut on the ground: drawn once and cut in two."""
    r = 4
    for y in range(0, UP + 5):
        for x in range(-r - 1, r + 2):
            for z in range(-r - 1, r + 2):
                d = math.hypot(x, z)
                if d <= r + .4:
                    wall = d > r - .7
                    b.set(x, y, z, (b.pick(BRICK) if y % 6 else 'cut_copper') if wall else 'polished_tuff' if y == 0 else 'air')
    b.spiral(0, 1, UP, 0, 3.2, 'polished_deepslate', 'polished_basalt[axis=y]')
    for x in range(-3, 4):
        for z in range(-3, 4):
            if .5 < math.hypot(x, z) <= 3.2:
                for y in range(UP + 1, UP + 5):
                    b.set(x, y, z, 'air')
    for y in range(5, UP, 6):
        a = y * .72 + 2.4
        x, z = round(math.cos(a) * 3), round(math.sin(a) * 3)
    return b


def centre(s, size):
    b = cavern(s, size, 23, 23, 22)
    towns.monument(b, s, 0, 0)
    for x in range(-1, 2):
        for z in range(-1, 2):
            b.set(x, 1, z, 'deepslate_bricks')
    # Four buildings in the corners look at the square; one corner has the stair.
    r = b.r
    for (x, z, turn), what in zip(((8, -8, 3), (8, 17, 3), (-8, 8, 1)), (bare(plans.shop(s, 'dc1', 'librarian')), bare(plans.home(s, 'dc2', 9, 9)), bare(plans.shop(s, 'dc3', 'butcher')))):
        place(b, what, x, z, turn)
    for x, z in ((-6, 9), (5, 9), (-5, -10), (5, -10)):
        towns.stall(b, s, x, z)
    towns.bell(b, s, 0, -9)
    for x, z in ((-7, -7), (7, 7), (-7, 7), (7, -6), (0, 14), (-14, 3), (14, -3)):
        post_lamp(b, s, x, z)
    t = stair_tower(Build('stair'))
    low, high = Build('low'), Build('high')
    X, Z = -13, -13
    for (x, y, z), q in t.b.items():
        (low if y < CUT else high).set(x, y, z, q)
    b.add(low, X, 0, Z)
    for y in (1, 2, 3):  # its door looks at the square
        for k in (3, 4, 5):
            b.set(X + k, y, Z, 'air') if y < 3 else None
    b.set(X + 3, 1, Z, 'air'); b.set(X + 4, 1, Z, 'air')
    b.set(X + 4, 3, Z, 'cut_copper'); b.set(X + 5, 2, Z + 1, 'air')
    b.joint(X, CUT - 1, Z, 'up_north', 'shaft', 'shaft', 'deepdelve/shaft', 'polished_basalt[axis=y]', prio=40)
    for x, z in ((0, 6), (12, 0), (-12, 2), (0, -16), (6, -16), (-4, 17)):
        chandelier(b, x, z, 12)
    stone_teeth(b, 50)
    for x, z in ((3, -7), (-4, -6), (6, 5), (-6, 4), (2, 12)):
        b.person(x, 1, z, adult(b, s))
    guard(b, s, -7, 1, -11); guard(b, s, 8, 1, 0); guard(b, s, -8, 1, 0)
    towns.heart(b, s, size)
    # The part above: earth all round it below the ground, a hut above.
    u = Build('shaft')
    for (x, y, z), q in high.b.items():
        u.set(x, y, z, q)
    Y = UP
    for y in range(Y - 3, Y + 6):
        for x in range(-6, 7):
            for z in range(-6, 7):
                d = math.hypot(x, z)
                if y <= Y and 4.4 < d <= 6.3:
                    u.set(x, y, z, 'cobbled_deepslate' if y == Y else b.pick(ROCK))
                elif y > Y and 4.4 < d <= 6.3:
                    u.set(x, y, z, 'air')
    from plans import spire
    for x in range(-5, 6):
        for z in range(-5, 6):
            d = math.hypot(x, z)
            if d <= 5.4:
                u.set(x, Y + 5, z, 'cut_copper' if d <= 4.4 else slab('cut_copper'))
            for k, q in ((6, 3.6), (7, 2.3), (8, 1.1)):
                if d <= q:
                    u.set(x, Y + k, z, 'cut_copper')
    u.set(0, Y + 9, 0, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    for y in (Y + 1, Y + 2):  # out into the light
        for z in (-3, -4, -5):
            u.set(0, y, z, 'air')
    u.gate(0, Y + 1, -4, 'south', 'dark_oak')
    u.set(1, Y + 2, -5, 'air'); u.set(2, Y + 1, -5, 'polished_deepslate_wall'); u.set(-2, Y + 1, -5, 'polished_deepslate_wall'); u.set(2, Y + 2, -5, lamp()); u.set(-2, Y + 2, -5, lamp())
    for a, y in ((0, Y - 8), (2, Y - 14), (4, Y + 3)):
        pass
    u.joint(0, CUT, 0, 'down_north', 'shaft', 'shaft', None, 'polished_basalt[axis=y]')
    return b, u


def place(b, what, x, z, turn):
    """A house in a hall, its door to where `turn` says (0 north, 1 east, 2 south, 3 west)."""
    lo, hi = what.size()
    for (a, y, c), t in list(what.b.items()):
        if y < 0:
            del what.b[a, y, c]
    b.add(what, x, 0, z, turn)


def dwellings(s, n):
    """Houses round a garden that grows by lamp light."""
    b = cavern(s, f'dw{n}', 23, 23, 19)
    garden(b, s, 7)
    L = [lambda q: plans.cottage(s, q, 9, 7), lambda q: plans.home(s, q, 9, 9), lambda q: plans.shop(s, q, b.r.choice(towns.JOB)), lambda q: plans.home(s, q, 9, 9, 3, along='z')]
    b.r.shuffle(L)
    for i, (x, z, t) in enumerate([(-7, -16, 1), (7, -7, 3), (-7, 7, 1), (7, 16, 3)]):
        w = bare(L[i % len(L)](f'd{n}{i}'))
        place(b, w, x, z, t)
    for x, z in ((0, 0), (0, -13), (0, 13)):
        chandelier(b, x, z, 12)
    for x, z in ((3, -16), (-3, 16), (-16, 3), (16, -3), (3, 10), (-3, -10)):
        if b.get(x, 1, z) == 'air':
            post_lamp(b, s, x, z)
    stone_teeth(b, 40)
    b.person(0, 1, -10, adult(b, s)); b.person(1, 1, 11, adult(b, s))
    return b


def garden(b, s, r):
    for x in range(-r, r + 1):
        for z in range(-r, r + 1):
            d = math.hypot(x, z)
            if d <= r:
                if d < 2.4:
                    b.set(x, 0, z, 'water[level=0]')
                elif d < r - .8:
                    b.set(x, 0, z, 'moss_block')
                    if b.r.random() < .3:
                        b.set(x, 1, z, b.r.choice(('azalea', 'flowering_azalea', 'moss_carpet', 'fern', 'short_grass')))
                else:
                    b.set(x, 1, z, slab('polished_deepslate') if x and z else 'air')
    b.set(0, 0, 0, 'moss_block'); b.set(0, 1, 0, 'verdant_froglight[axis=y]')


def farm(s, n):
    b = cavern(s, f'fa{n}', 19, 19, 13)
    for x, z in ((-12, -10), (6, -10), (-12, 5), (6, 5)):
        bed_of(b, s, x, z, x + 6, z + 6, b.r.choice(s.crops))
        for i, k in ((3, 2), (3, 5)):
            hang(b, x + i, z + k, 4, 'shroomlight')
    for x, z in ((0, -9), (0, 9), (-9, 0), (9, 0)):
        hang(b, x, z, 6)
    b.set(2, 1, 6, 'composter[level=4]'); b.set(-2, 1, -6, 'composter[level=4]')
    b.box(-3, 1, 14, -2, 2, 15, 'hay_block[axis=x]')
    b.person(0, 1, 3, who(s, 'farmer'), 'farmer'); b.person(0, 1, -5, who(s, 'farmer'), 'farmer'); animal(b, 3, 1, 12, 'chicken'); animal(b, 4, 1, 12, 'goat')
    stone_teeth(b, 20)
    return b


def forge(s, n=0):
    """What Deepdelve is known for: a forge that burns the mountain itself."""
    b = cavern(s, 'forge', 21, 21, 21, floor={'polished_deepslate': 4, 'deepslate_tiles': 4, 'polished_basalt[axis=y]': 1})
    for f in range(4):  # four falls of lava behind glass, and channels to the middle
        a = f * math.pi / 2 + math.pi / 4
        cx, cz = round(math.cos(a) * 13), round(math.sin(a) * 13)
        t = ceiling(b, cx, cz)
        for x in range(-2, 3):
            for z in range(-2, 3):
                m = max(abs(x), abs(z))
                for y in range(-1, t + 1):
                    if m == 2 and abs(x) == abs(z):
                        b.set(cx + x, y, cz + z, 'polished_basalt[axis=y]')
                    elif m == 2:
                        b.set(cx + x, y, cz + z, 'orange_stained_glass' if 2 <= y < t - 1 else b.pick(BRICK))
                    else:
                        b.set(cx + x, y, cz + z, 'lava[level=0]' if y > 0 else 'deepslate_bricks')
                b.set(cx + x, t + 1, cz + z, 'deepslate_bricks')
    for r_ in range(-5, 6):
        for z in range(-5, 6):
            d = math.hypot(r_, z)
            if d <= 5:
                b.set(r_, 1, z, 'deepslate_bricks' if d > 3.8 else 'lava[level=0]')
                b.set(r_, 0, z, 'deepslate_bricks')
                if d > 3.8:
                    b.set(r_, 2, z, 'iron_bars')
    b.box(-1, 1, -1, 1, 3, 1, 'polished_basalt[axis=y]'); b.set(0, 4, 0, 'anvil[facing=north]')
    # The great hammer over it.
    t = ceiling(b, 0, 5)
    b.box(-1, 8, -1, 1, 10, 1, 'iron_block'); b.box(0, 11, 0, 0, ceiling(b, 2, 0) + 1, 0, 'polished_basalt[axis=y]')
    for k, (x, z, f, block, d) in enumerate(((-8, -4, 'east', 'blast_furnace[facing=east,lit=true]', {'id': 'minecraft:blast_furnace'}), (-8, -3, 'east', 'blast_furnace[facing=east,lit=true]', {'id': 'minecraft:blast_furnace'}), (8, 4, 'west', 'smithing_table', None), (8, 3, 'west', 'smithing_table', None),
                                          (8, -4, 'west', 'grindstone[face=floor,facing=west]', None), (-8, 4, 'east', 'anvil[facing=north]', None), (-8, 3, 'east', 'water_cauldron[level=3]', None))):
        b.set(x, 1, z, block, d)
    b.set(9, 1, 8, 'chest[facing=west,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/smith'}); b.set(-9, 1, 8, 'chest[facing=east,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/hall'})
    b.box(8, 1, -8, 9, 1, -8, 'raw_iron_block'); b.set(9, 2, -8, 'iron_block'); b.set(8, 1, -9, 'raw_copper_block')
    for x, z, w, j in ((-6, -4, 'worker', 'armorer'), (6, 4, 'worker', 'toolsmith'), (6, -4, 'worker', 'weaponsmith'), (0, -7, 'man', None)):
        b.person(x, 1, z, who(s, w), j)
    stone_teeth(b, 10)
    return b


def nave(s):
    """The hall of the elders, on pillars."""
    b = cavern(s, 'nave', 15, 23, 20, doors=('north', 'west', 'east'))
    for x in (-7, 7):
        for z in range(-16, 20, 6):
            if abs(z) < 4:
                continue
            t = ceiling(b, x, z)
            for y in range(1, t + 2):
                for i in (-1, 0, 1):
                    for k in (-1, 0, 1):
                        if abs(i) + abs(k) < 2 or y in (1, t, t + 1):
                            b.set(x + i, y, z + k, 'polished_deepslate' if y in (1, t, t + 1) else 'polished_basalt[axis=y]' if i == k == 0 else 'deepslate_bricks')
            b.drape(x - 2 if x > 0 else x + 2, 5, z, s.flag, 'west' if x > 0 else 'east')
            b.set(x - 2 if x > 0 else x + 2, 5, z, 'air')
    for z in range(-15, 13):
        b.set(0, 1, z, 'red_carpet')
    for z in range(-10, 8, 3):
        for x in (-4, -3, 3, 4):
            b.set(x, 1, z, stairs('dark_oak', 'north'))
    b.box(-4, 1, 13, 4, 1, 19, 'polished_tuff')
    for x in range(-2, 3):
        b.set(x, 1, 13, stairs('polished_tuff', 'south'))
    b.set(0, 2, 17, 'polished_deepslate'); b.set(0, 3, 17, stairs('polished_deepslate', 'south')); b.set(0, 2, 16, stairs('polished_deepslate', 'south'))
    for x in (-3, 3):
        b.set(x, 2, 17, 'polished_deepslate_wall'); b.set(x, 3, 17, fire())
    b.set(-3, 2, 14, 'lectern[facing=north,has_book=false,powered=false]', {'id': 'minecraft:lectern'}); b.set(3, 2, 14, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    b.set(-4, 2, 18, 'chest[facing=north,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/hall'}); b.set(4, 2, 18, 'chest[facing=north,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/potions'})
    for z in (-12, -3, 6, 14):
        chandelier(b, 0, z, 10)
    b.person(1, 2, 15, who(s, 'elder'), 'librarian'); b.person(-1, 2, 15, who(s, 'scholar'), 'cleric'); b.person(2, 1, -6, adult(b, s)); guard(b, s, 2, 1, 11); guard(b, s, -2, 1, 11)
    return b


def workings(s):
    """Where they dig."""
    b = cavern(s, 'mine', 17, 15, 12, doors=('north', 'south'), floor={'gravel': 1, 'tuff': 4, 'cobbled_deepslate': 3})
    for (x, y, z), t in list(b.b.items()):
        if t in ('tuff', 'deepslate', 'stone') and any(b.get(x + i, y + j, z + k) == 'air' for i, j, k in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))) and b.r.random() < .16:
            b.set(x, y, z, b.r.choice(('deepslate_iron_ore', 'deepslate_copper_ore', 'deepslate_coal_ore', 'deepslate_coal_ore', 'deepslate_redstone_ore[lit=false]', 'deepslate_gold_ore', 'deepslate_lapis_ore')))
    for z in range(-10, 11):
        if b.get(5, 1, z) == 'air':
            b.set(5, 1, z, 'rail[shape=north_south,waterlogged=false]')
    b.entities.append(((5.5, 1.0, 2.5), {'id': 'minecraft:minecart'}))
    for z in (-7, 0, 7):
        for x in (-6, 8):
            t = ceiling(b, x, z)
            b.box(x, 1, z, x, t, z, 'stripped_dark_oak_log[axis=y]')
        for x in range(-5, 8):
            t = min(ceiling(b, -6 + 1, z), 7)
            if b.get(x, 7, z) == 'air':
                b.set(x, 7, z, 'stripped_dark_oak_log[axis=x]')
        b.set(1, 6, z, lamp('lantern', True)) if b.get(1, 7, z) != 'air' else None
    b.set(-9, 1, 3, 'stonecutter[facing=east]'); b.box(-10, 1, -3, -9, 2, -2, 'cobbled_deepslate'); b.set(-9, 1, -1, 'raw_iron_block')
    b.set(-9, 1, 5, 'chest[facing=east,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/mine'})
    b.person(-6, 1, 3, who(s, 'worker'), 'mason'); b.person(2, 1, -3, who(s, 'man'))
    return b


# ---------------------------------------------------------------- tunnels
def tube(b, s, cells, ribs=6):
    """A way five wide through rock."""
    floor = set()
    for x, y, z in cells:
        for i in range(-2, 3):
            for k in range(-2, 3):
                floor.add((x + i, y, z + k))
    air = {(x, y + h, z) for x, y, z in floor for h in range(1, 6)}
    for x, y, z in floor | air:
        for i in (-1, 0, 1):
            for j in (-1, 0, 1):
                for k in (-1, 0, 1):
                    p = (x + i, y + j, z + k)
                    if p not in air and p not in floor and p not in b.b:
                        b.b[p] = b.pick(BRICK if j >= 0 and p[1] > y - 1 else ROCK)
    for p in air:
        b.set(*p, 'air')
    for p in floor - air:
        b.set(*p, b.pick(s.path))


def cut(b, x0, x1, z0, z1):
    b.b = {p: t for p, t in b.b.items() if x0 <= p[0] <= x1 and z0 <= p[2] <= z1}


def ribs(b, z, y=0, x=0):
    for i in (-2, 2):
        b.box(x + i, y + 1, z, x + i, y + 4, z, 'polished_basalt[axis=y]')
    b.box(x - 2, y + 5, z, x + 2, y + 5, z, 'cut_copper')
    b.set(x, y + 4, z, lamp('copper_lantern', True))


def mouth(b, *at, to='halls'):
    for x, y, z, f in at:
        b.joint(x, y, z, f, 'tunnel', 'tunnel', f'deepdelve/{to}', 'air', prio=10)


def tunnels(s):
    out = {}
    b = Build('tu1')
    tube(b, s, [(0, 0, z) for z in range(-2, 19)]); cut(b, -3, 3, 0, 16)
    for z in (3, 8, 13):
        ribs(b, z)
    mouth(b, (0, 1, 0, 'north'), (0, 1, 16, 'south')); b.person(1, 1, 9, adult(b, s)); out['tunnel'] = (b, 4)
    for name, up in (('stairs_up', 1), ('stairs_down', -1)):
        b = Build('tu' + name)
        line = [(0, 0, z) for z in range(-2, 4)] + [(0, (z - 3) * up, z) for z in range(4, 10)] + [(0, 6 * up, z) for z in range(10, 18)]
        H = {z: y for _, y, z in line}
        for z in range(0, 16):
            y = H[z]
            for x in range(-3, 4):
                for h in range(-2, 9):
                    b.set(x, y + h, z, 'air' if abs(x) < 3 and 1 <= h <= 6 else b.pick(s.path) if h == 0 and abs(x) < 3 else b.pick(BRICK))
        for z in range(1, 15):
            if H[z] != H[z - 1]:
                hi = max(H[z], H[z - 1])
                q = z if up > 0 else z - 1
                for x in range(-2, 3):
                    b.set(x, hi, q, stairs('deepslate_tile', 'south' if up > 0 else 'north'))
        for z in (1, 14):
            for x in (-2, 2):
                b.box(x, H[z] + 1, z, x, H[z] + 5, z, 'polished_basalt[axis=y]')
            b.box(-2, H[z] + 6, z, 2, H[z] + 6, z, 'cut_copper'); b.set(0, H[z] + 5, z, lamp('copper_lantern', True))
        mouth(b, (0, 1, 0, 'north'), (0, 6 * up + 1, 15, 'south')); out[name] = (b, 2)
    for arms, w in ((('west', 'east'), 2), (('west', 'east', 'south'), 3), (('east',), 1), (('west',), 1)):
        b = Build('tx' + ''.join(arms))
        cells = [(0, 0, z) for z in range(-2, 5)]
        for a in arms:
            dx, dz = SIDES[a]
            cells += [(dx * k, 0, 4 + dz * k) for k in range(0, 9)]
        tube(b, s, cells); cut(b, -7 if 'west' in arms else -3, 7 if 'east' in arms else 3, 0, 11 if 'south' in arms else 7)
        b.set(0, 5, 4, 'cut_copper') if False else None
        b.set(0, 5, 4, lamp('copper_lantern', True))
        mouth(b, (0, 1, 0, 'north'), *[(SIDES[a][0] * 7, 1, 4 + SIDES[a][1] * 7, a) for a in arms])
        out['cross_' + ''.join(a[0] for a in arms)] = (b, w)
    # Where nobody has dug on: a niche with a statue.
    b = Build('tend')
    tube(b, s, [(0, 0, z) for z in range(-2, 1)]); cut(b, -3, 3, 0, 4)
    for x in range(-3, 4):
        for y in range(-1, 7):
            b.set(x, y, 4, b.pick(ROCK)); b.over(x, y, 3, b.pick(BRICK)) if (x, y, 3) not in b.b or b.b[x, y, 3] != 'air' else None
    b.set(0, 1, 2, 'polished_deepslate'); b.set(0, 2, 2, 'polished_deepslate_wall'); b.set(0, 3, 2, 'chiseled_deepslate')
    b.set(-2, 1, 2, lamp('lantern')); b.set(2, 1, 2, lamp('lantern'))
    b.joint(0, 1, 0, 'north', 'tunnel', 'tunnel', None, 'air')
    out['niche'] = (b, 0)
    return out


def draw(s):
    id = s.id
    def save(b, name):
        b.save_piece(f'{id}/{name}')
        return f'{id}/{name}'
    for size in s.sizes:
        c, u = centre(s, size)
        pool(f'{id}/{size}', save(c, size))
    pool(f'{id}/shaft', save(u, 'shaft'))
    for n in range(4):
        pool(f'{id}/halls', save(dwellings(s, n), f'dwellings_{n}'), 5)
    pool(f'{id}/halls', save(farm(s, 0), 'farm_0'), 3); pool(f'{id}/halls', save(farm(s, 1), 'farm_1'), 3)
    pool(f'{id}/halls', save(forge(s), 'forge'), 4); pool(f'{id}/halls', save(nave(s), 'nave'), 3); pool(f'{id}/halls', save(workings(s), 'workings'), 3)
    for name, (b, w) in tunnels(s).items():
        t = save(b, name)
        if w:
            pool(f'{id}/tunnels', t, w)
        else:
            pool(f'{id}/niches', t)
        if name.startswith('cross'):
            pool(f'{id}/halls', t, 1)
    towns.FALLBACK[f'{id}/tunnels'] = towns.FALLBACK[f'{id}/halls'] = f'{id}/niches'
    put(f'{NS}/tags/worldgen/biome/has_structure/{id}', {'values': [{'id': v, 'required': False} for v in (
        ['#minecraft:is_forest', '#minecraft:is_taiga', '#minecraft:is_savanna', '#minecraft:is_hill', '#minecraft:is_badlands', '#minecraft:is_jungle'] + ['minecraft:' + n for n in ('plains', 'sunflower_plains', 'meadow', 'snowy_plains', 'desert', 'cherry_grove', 'dappled_forest', 'pale_garden')])]})
    for size, depth, reach in (('village', 3, 80), ('town', 5, 116)):
        put(f'{NS}/worldgen/structure/{id}_{size}', {'type': 'minecraft:jigsaw', 'biomes': f'#{NS}:has_structure/{id}', 'step': 'underground_structures', 'terrain_adaptation': 'none', 'spawn_overrides': {'monster': {'bounding_box': 'piece', 'spawns': []}}, 'start_pool': f'{NS}:{id}/{size}', 'size': depth,
             'start_height': {'absolute': -(UP + 3)}, 'project_start_to_heightmap': 'WORLD_SURFACE_WG', 'max_distance_from_center': reach, 'use_expansion_hack': False, 'dimension_padding': 6, 'liquid_settings': 'ignore_waterlogging',
             'flint:level_ground': {'radius': 40, 'max_difference': 18, 'max_step': 9, 'max_water': 1}})
