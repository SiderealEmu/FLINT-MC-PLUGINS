"""The one building that every kind of village is known for."""
import math

from base import CHAIN, NS, SIDES, Build, candle, fire, full, lamp, leaves, log, slab, stairs, trapdoor
from plans import (adult, animal, board, bell, field, guard, joint, kind_stone, open_ground, post_lamp, rail, spire, straw_roof, tower, who)
from shell import House, beam, fence, pot, roof


def chest(b, x, y, z, facing, table):
    b.set(x, y, z, f'chest[facing={facing},type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/{table}'})


def door(b, s, x, y, z, facing='south'):
    b.gate(x, y, z, facing, s.wood)


def way(b, s, z1, x=0):
    for z in range(0, z1):
        b.set(x, 0, z, b.pick(s.path))


def rungs(b, x, y0, y1, z, back, facing='north'):
    """A ladder with a wall of `back` behind it."""
    dx, dz = SIDES[{'north': 'south', 'south': 'north', 'west': 'east', 'east': 'west'}[facing]]
    for y in range(y0, y1 + 1):
        if back:
            b.over(x + dx, y, z + dz, back)
        b.set(x, y, z, f'ladder[facing={facing},waterlogged=false]')


def windmill(s, seed):
    b, x0, x1 = open_ground(s, seed, 15, 15)
    cx, cz, H = 0, 9, 15
    r = lambda y: 4.5 - (y - 1) / H * 1.2
    for y in range(0, H + 1):
        q = r(y)
        for x in range(-5, 6):
            for z in range(-5, 6):
                d = math.hypot(x, z)
                if d <= q:
                    wall = d > q - 1.3
                    b.set(cx + x, y, cz + z, b.pick(s.found if y < 5 else s.wall) if wall else b.pick(s.floor) if y in (0, 5, 10, H) else 'air')
    for y in (5, 10, H):  # a belt of timber at every floor
        q = r(y)
        for x in range(-5, 6):
            for z in range(-5, 6):
                if q - 1.3 < math.hypot(x, z) <= q:
                    b.set(cx + x, y, cz + z, full(s.wood))
    # The cap.
    for k, q in enumerate((5.2, 4.4, 3.4, 2.4, 1.3)):
        for x in range(-6, 7):
            for z in range(-6, 7):
                d = math.hypot(x, z)
                if d <= q:
                    b.set(cx + x, H + 1 + k, cz + z, full(s.roof[1]) if d > q - 1.7 or k == 4 else 'air')
    zf = cz - 5
    z0 = cz - round(r(1)) + 0
    z0 = next(z for z in range(0, cz) if b.get(cx, 1, z) not in ('air', None))
    door(b, s, cx, 1, z0)
    b.set(cx, 1, z0 + 1, 'air'); b.set(cx, 2, z0 + 1, 'air')
    way(b, s, z0)
    # The sails.
    y = H - 1
    zs = min(z for (x, yy, z), t in b.b.items() if x == cx and yy == y and t != 'air') - 2
    b.set(cx, y, zs + 1, log('stripped_oak_log', 'z')); b.set(cx, y, zs + 2, log('stripped_oak_log', 'z'))
    b.set(cx, y, zs, log('stripped_dark_oak_log', 'z'))
    for dx, dy in ((1, 0), (0, 1), (-1, 0), (0, -1)):
        px, py = -dy, dx
        for k in range(1, 9):
            b.set(cx + dx * k, y + dy * k, zs, 'dark_oak_planks')
            if k > 1:
                b.set(cx + dx * k + px, y + dy * k + py, zs, 'white_wool' if k % 4 else 'dark_oak_planks')
                b.set(cx + dx * k + 2 * px, y + dy * k + 2 * py, zs, 'white_wool' if k % 4 else 'dark_oak_planks')
    rungs(b, cx + 1, 1, H, cz + 1, full(s.wood)) if False else None
    for yy in range(1, H + 1):
        b.set(cx + 2, yy, cz + 1, 'ladder[facing=west,waterlogged=false]')
        b.set(cx + 3, yy, cz + 1, full(s.wood)) if b.free(cx + 3, yy, cz + 1) else None
    for f in (0, 5, 10):
        b.set(cx, f + 4, cz, lamp(s.lamp, True))
        for dx in (-1, 1):
            q = next((k for k in range(2, 7) if b.get(cx + dx * k, f + 2, cz) != 'air'), 4) if dx < 0 else None
            if q:
                b.set(cx - q, f + 2, cz, 'glass_pane')
        b.set(cx - 2, f + 1, cz + 1, 'hay_block[axis=y]' if f else 'composter[level=3]')
        b.set(cx - 1, f + 1, cz + 2, 'barrel[facing=up,open=false]' if f == 0 else 'hay_block[axis=x]')
    b.box(cx, 11, cz, cx, H - 1, cz, log('stripped_oak_log')); b.set(cx, 14, cz, 'lantern[hanging=true,waterlogged=false]') if False else None
    b.set(cx - 1, 11, cz - 1, 'lantern[hanging=false,waterlogged=false]')
    b.set(cx, 11, cz, 'polished_granite')
    chest(b, cx, 1, cz + 2, 'north', 'farm')
    b.set(x0 + 1, 1, 3, 'hay_block[axis=y]'); b.set(x0 + 2, 1, 3, 'hay_block[axis=x]'); b.set(x0 + 1, 2, 3, 'hay_block[axis=x]')
    b.person(-1, 1, cz - 1, who(s, 'farmer'), 'farmer')
    return joint(b)


def sawmill(s, seed):
    b, x0, x1 = open_ground(s, seed, 17, 15)
    for x in range(x0 + 1, x1):
        for z in range(4, 14):
            b.set(x, 0, z, b.pick(s.floor))
    for x in (x0 + 1, x0 + 6, x1 - 6, x1 - 1):
        for z in (4, 13):
            b.box(x, 1, z, x, 4, z, beam(s))
    for x in range(x0 + 1, x1):
        for z in (4, 13):
            b.set(x, 5, z, beam(s, 'x'))
    for z in range(5, 13):
        for x in (x0 + 1, x1 - 1):
            b.set(x, 5, z, beam(s, 'z'))
    for x in range(x0 + 1, x1):  # the back wall
        for y in range(1, 5):
            b.over(x, y, 13, full(s.wood)) if y != 3 or x % 3 else b.over(x, y, 13, 'glass_pane')
    roof(b, s, x0 + 1, 4, x1 - 1, 13, 5, 'x', 'gable')
    # A trunk on the carriage, and the blade.
    for x in range(x0 + 3, x1 - 2):
        b.set(x, 1, 8, 'stone_bricks' if x % 4 == 0 else slab('stone_brick', 'top'))
        if x < 2:
            b.set(x, 2, 8, log('oak_log', 'x'))
        elif x > 3:
            b.set(x, 2, 8, slab('oak'))
    for y in range(1, 5):
        for z in range(6, 11):
            if abs(math.hypot(y - 2.5, z - 8) - 1.6) < .8 or z == 8 and y > 2:
                b.set(2, y, z, 'iron_block' if z == 8 and y == 3 else 'iron_bars')
    b.set(2, 1, 8, 'stone_bricks'); b.set(2, 1, 7, 'stone_bricks'); b.set(2, 1, 9, 'stone_bricks')
    # Stacks outside and in.
    for i, (n, y) in enumerate(((4, 1), (3, 2), (2, 3), (1, 4))):
        for k in range(n):
            for x in range(x0, x0 + 5):
                pass
    for y, w in ((1, 3), (2, 2), (3, 1)):
        for k in range(w):
            b.box(x0 + 1, y, 1 + k, x0 + 5, y, 1 + k, log('birch_log' if (y + k) % 2 else 'oak_log', 'x'))
    for y in (1, 2):
        b.box(x1 - 5, y, 1, x1 - 1, y, 2, full('birch' if y == 1 else 'oak'))
    b.set(x1 - 5, 3, 1, slab('oak'))
    b.set(x0 + 2, 1, 12, 'smithing_table'); chest(b, x0 + 3, 1, 12, 'north', 'smith'); b.set(x1 - 2, 1, 12, 'crafting_table')
    b.bed(x1 - 3, 1, 11, 'south', 'lime') if False else None
    for x in (x0 + 4, x1 - 4):
        b.hang(x, 5, 9, s.lamp)
    b.person(0, 1, 6, who(s, 'worker'), 'toolsmith'); b.person(3, 1, 11, who(s, 'man'))
    return joint(b)


def barn(s, seed):
    b, x0, x1 = open_ground(s, seed, 17, 19)
    X0, X1, Z0, Z1, F = -6, 6, 3, 17, 0
    for x in range(X0, X1 + 1):
        for z in range(Z0, Z1 + 1):
            rim = x in (X0, X1) or z in (Z0, Z1)
            b.set(x, 0, z, b.pick(s.found) if rim else b.r.choice(('coarse_dirt', 'packed_mud')))
            for y in range(1, 6):
                post = x in (X0, X1) and (z - Z0) % 7 == 0 or z in (Z0, Z1) and x in (X0, -2, 2, X1)
                b.set(x, y, z, 'air' if not rim else beam(s) if post else 'red_terracotta' if y > 1 else b.pick(s.found))
    # A roof with a bend, as barns have.
    line = [(7, 5), (6, 6), (6, 7), (5, 8), (5, 9), (4, 10), (3, 11), (2, 11), (1, 12), (0, 12)]
    k = s.roof[1]
    for z in range(Z0 - 1, Z1 + 2):
        for i, (a, y) in enumerate(line):
            for sd in (-1, 1):
                b.set(a * sd, y, z, full(k) if i and a else slab(k, 'top') if i == 0 else slab(k))
                if i and a == 0:
                    b.set(0, y, z, full(k))
        b.set(0, 13, z, slab(s.roof[2]))
        if z in (Z0, Z1):
            for x in range(X0 + 1, X1):
                for y in range(6, 12):
                    if b.free(x, y, z) and y < {5: 8, 4: 10, 3: 11, 2: 11}.get(abs(x), 12):
                        b.set(x, y, z, 'white_terracotta' if (abs(x) + y) % 5 == 0 else 'red_terracotta')
        elif Z0 < z < Z1:
            for x in range(X0 + 1, X1):
                for y in range(6, 12):
                    b.over(x, y, z, 'air')
    # The wide gate, and a hatch with a beam over it.
    for x in (-1, 0, 1):
        for y in (1, 2, 3):
            b.set(x, y, Z0, 'air')
        b.set(x, 4, Z0, beam(s, 'x'))
    for x in (-2, 2):
        b.set(x, 1, Z0 - 1, trapdoor(s.wood, 'north', 'bottom', True)); b.set(x, 2, Z0 - 1, trapdoor(s.wood, 'north', 'bottom', True))
    for x in (0,):
        b.set(x, 7, Z0, 'air'); b.set(x, 8, Z0, 'air'); b.set(x, 10, Z0 - 1, beam(s, 'z')); b.set(x, 10, Z0, beam(s, 'z')); b.set(x, 9, Z0 - 1, CHAIN); b.set(x, 8, Z0 - 1, 'hay_block[axis=y]')
    # The loft.
    for x in range(X0 + 1, X1):
        for z in range(9, Z1):
            b.set(x, 5, z, b.pick(s.floor))
    for x in range(X0 + 1, X1):
        b.set(x, 6, 9, fence(s)) if x != 4 else None
    for y in range(1, 6):
        b.set(4, y, 8, 'ladder[facing=north,waterlogged=false]'); b.over(4, y, 9, beam(s))
    b.set(4, 5, 9, b.pick(s.floor))
    for _ in range(26):
        x, z = b.r.randint(-5, 5), b.r.randint(11, 16)
        y = next(y for y in range(6, 12) if b.free(x, y, z))
        if y < 9 and not (x == 4 and z < 12):
            b.set(x, y, z, b.r.choice(('hay_block[axis=x]', 'hay_block[axis=z]')))
    for sd in (-1, 1):  # stalls
        for z in (5, 8, 11, 14):
            if sd > 0 and z in (8,):
                continue
            b.set(sd * 5, 1, z, fence(s)); b.set(sd * 4, 1, z, fence(s)) if not (sd > 0 and z < 9) else None
        for z in (12, 15):
            b.set(sd * 5, 1, z + 1, 'hay_block[axis=z]')
            animal(b, sd * 4, 1, z if z < 14 else 16, b.r.choice(('cow', 'horse', 'sheep')))
    for z in (6, 11, 15):
        b.hang(0, 4 if z > 8 else 8, z, s.lamp) if z > 8 else b.hang(0, 7, z, s.lamp)
    b.hang(-3, 9, 10, s.lamp)
    chest(b, 5, 1, 4, 'west', 'farm'); b.set(-5, 1, 4, 'composter[level=6]')
    for x, z in ((-5, 1), (-6, 2), (5, 1), (6, 2), (4, 1)):
        b.set(x, 1, z, b.r.choice(('pumpkin', 'carved_pumpkin[facing=north]', 'jack_o_lantern[facing=north]')))
    way(b, s, Z0)
    b.person(-1, 1, 6, who(s, 'farmer'), 'farmer'); b.person(1, 1, 7, who(s, 'woman'))
    return joint(b)


def shrine(s, seed):
    b, x0, x1 = open_ground(s, seed, 17, 21)
    # The gate over the path.
    for x in (-3, 3):
        b.box(x, 1, 2, x, 6, 2, 'mangrove_planks'); b.set(x, 0, 2, 'stone_bricks'); b.set(x, 1, 2, 'polished_blackstone')
    b.box(-4, 5, 2, 4, 5, 2, 'mangrove_planks'); b.box(-5, 7, 2, 5, 7, 2, 'mangrove_planks')
    b.set(0, 6, 2, 'mangrove_planks')
    for x in (-5, 5):
        b.set(x, 8, 2, slab('deepslate_tile'))
    b.box(-4, 8, 2, 4, 8, 2, slab('deepslate_tile'))
    # A pond with a bridge.
    for x in range(-6, 7):
        for z in range(4, 9):
            if math.hypot(x / 6.4, (z - 6) / 2.6) < 1:
                b.set(x, 0, z, 'water[level=0]')
                if abs(x) > 2 and b.r.random() < .16:
                    b.set(x, 1, z, 'lily_pad')
    for x in (-1, 0, 1):
        b.set(x, 1, 4, stairs('cherry', 'south')); b.set(x, 1, 8, stairs('cherry', 'north'))
        b.set(x, 0, 4, 'stone_bricks'); b.set(x, 0, 8, 'stone_bricks')
        for z in (5, 6, 7):
            b.set(x, 1, z, slab('cherry', 'top'))
    for x in (-1, 1):
        for z in (5, 7):
            b.set(x, 1, z, full('cherry'))
            b.set(x, 2, z, fence(s))
        b.set(x, 1, 6, full('cherry')); b.set(x, 2, 6, fence(s))
    # Three roofs, one over the other.
    cz = 14
    b.box(-5, 0, cz - 5, 5, 0, cz + 5, 'stone_bricks')
    y, r = 1, 4
    for l in range(3):
        h = 4 if l == 0 else 3
        for x in range(-r, r + 1):
            for z in range(-r, r + 1):
                c, rim = abs(x) == r and abs(z) == r, max(abs(x), abs(z)) == r
                for k in range(h):
                    b.set(x, y + k, cz + z, 'mangrove_planks' if c else 'white_concrete' if rim else 'air')
                if not rim and l:
                    b.set(x, y - 1, cz + z, 'cherry_planks')
        for x, z in ((0, r), (r, 0), (-r, 0)) + (((0, -r),) if l else ()):
            b.set(x, y + 1, cz + z, s.glass)
        for x in range(-r - 2, r + 3):
            for z in range(-r - 2, r + 3):
                m = max(abs(x), abs(z))
                f = 'south' if z == -m else 'north' if z == m else 'east' if x == -m else 'west'
                if m == r + 2:
                    b.set(x, y + h, cz + z, full('deepslate_tile') if abs(x) == abs(z) else slab('deepslate_tile'))
                    if abs(x) == abs(z):
                        b.set(x, y + h + 1, cz + z, slab('cherry'))
                elif m == r + 1:
                    b.set(x, y + h, cz + z, slab('deepslate_tile', 'top'))
                elif m == r:
                    b.set(x, y + h, cz + z, 'mangrove_planks'); b.set(x, y + h + 1, cz + z, stairs('deepslate_tile', f))
                elif l < 2:
                    b.set(x, y + h, cz + z, 'cherry_planks' if m < r else 'air')
                else:
                    b.set(x, y + h, cz + z, 'air')
        if l < 2:
            y += h + 1
            r -= 1
        else:
            top = y + h + 1
    for k in range(0, r + 1):  # the last roof closes to a spike
        q = r - k
        for x in range(-q, q + 1):
            for z in range(-q, q + 1):
                m = max(abs(x), abs(z))
                if m == q and q:
                    f = 'south' if z == -m else 'north' if z == m else 'east' if x == -m else 'west'
                    b.set(x, top + k, cz + z, stairs('deepslate_tile', f))
                elif q:
                    b.set(x, top + k, cz + z, 'air')
        if q == 0:
            b.box(0, top + k, cz, 0, top + k + 1, cz, 'deepslate_tiles'); b.set(0, top + k + 2, cz, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    door(b, s, 0, 1, cz - 4)
    for yy in range(1, 10):
        b.set(-1, yy, cz + 1, 'ladder[facing=east,waterlogged=false]'); b.set(-2, yy, cz + 1, 'cherry_planks') if b.free(-2, yy, cz + 1) else None
    b.set(0, 1, cz + 2, 'chiseled_stone_bricks'); b.set(0, 2, cz + 2, candle(4, 'pink_candle'))
    b.set(2, 1, cz + 3, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    chest(b, 2, 6, cz + 1, 'west', 'potions'); b.set(1, 11, cz + 1, 'decorated_pot[cracked=false,facing=north,waterlogged=false]', {'id': 'minecraft:decorated_pot'})
    for yy in (4, 8, 12):
        b.set(0, yy, cz, lamp(s.lamp, True))
    for x in (-6, 6):
        b.tree(x, 1, 11, 4, 'cherry', 'cherry', 2.2) if x > 0 else None
        b.set(x, 1, 3, 'stone_brick_wall'); b.set(x, 2, 3, lamp())
    for z in list(range(0, 4)) + [9]:
        b.set(0, 0, z, b.pick(s.path))
    b.person(1, 1, cz - 1, who(s, 'scholar'), 'cleric')
    return joint(b)


def mead(s, seed):
    b, x0, x1 = open_ground(s, seed, 17, 27)
    X, Z0, Z1 = 6, 3, 25
    for x in range(-X, X + 1):
        for z in range(Z0, Z1 + 1):
            rim = abs(x) == X or z in (Z0, Z1)
            b.set(x, 0, z, b.pick(s.found) if rim else b.pick(s.floor))
            for y in range(1, 4):
                post = rim and ((z - Z0) % 4 == 2 or z in (Z0, Z1) and x in (-6, -3, 3, 6))
                b.set(x, y, z, 'air' if not rim else beam(s) if post else b.pick(s.found) if y == 1 else b.pick(s.wall))
    for z in range(Z0, Z1 + 1):
        for x in (-X, X):
            if (z - Z0) % 4 == 0 and z not in (Z0, Z1):
                b.set(x, 2, z, 'glass_pane')
    # A roof like a ship turned over.
    prof = [(7, 3), (6, 4), (6, 5), (5, 6), (5, 7), (4, 8), (4, 9), (3, 10), (2, 11), (1, 12)]
    for z in range(Z0 - 2, Z1 + 3):
        lift = 0
        for a, y in prof:
            for sd in (-1, 1):
                b.set(a * sd, y, z, full(s.roof[1]) if a < 7 else slab(s.roof[1], 'top'))
        b.set(0, 12, z, full(s.roof[1])); b.set(0, 13, z, slab(s.roof[1]))
        for x in range(-5, 6):
            for y in range(4, 12):
                if b.free(x, y, z):
                    if z in (Z0, Z1) and y < {5: 6, 4: 8, 3: 10, 2: 11}.get(abs(x), 12):
                        b.set(x, y, z, beam(s) if x == 0 or abs(x) == 3 else b.pick(s.up))
                    elif Z0 < z < Z1:
                        b.set(x, y, z, 'air')
    for z, d in ((Z0 - 2, -1), (Z1 + 2, 1)):  # heads of beasts at both ends of the ridge
        b.set(0, 13, z, full(s.wood)); b.box(0, 13, z + d, 0, 14, z + d, full(s.wood)); b.set(0, 12, z + d, full(s.wood))
        b.set(0, 15, z + d, stairs(s.wood, 'north' if d < 0 else 'south')); b.set(0, 14, z + 2 * d, slab(s.wood, 'top'))
    for z in range(Z0 + 4, Z1, 6):  # beams across, with lamps
        b.box(-5, 6, z, 5, 6, z, beam(s, 'x')) if False else b.box(-4, 7, z, 4, 7, z, beam(s, 'x'))
        for x in (-4, 4):
            b.set(x, 6, z, lamp(s.lamp, True)) if b.free(x, 6, z) else None
        b.drape(0, 5, z, s.flag, 'north') if False else None
    for x in (0,):
        for y, hf in ((1, 'lower'), (2, 'upper')):
            b.set(-1, y, Z0, f'{s.wood}_door[facing=south,half={hf},hinge=left,open=false,powered=false]')
            b.set(0, y, Z0, f'{s.wood}_door[facing=south,half={hf},hinge=right,open=false,powered=false]')
    b.set(-1, 0, 2, b.pick(s.path))
    # The fire down the middle, and a table on each side.
    for z in (9, 10, 14, 15):
        b.set(0, 0, z, 'cobblestone'); b.set(0, 1, z, fire('campfire'))
    for z in (8, 11, 13, 16):
        b.set(0, 1, z, slab('cobblestone'))
    for sd in (-1, 1):
        for z in range(7, 19):
            b.set(sd * 3, 1, z, slab(s.wood, 'top'))
            b.set(sd * 4, 1, z, stairs(s.wood, 'east' if sd > 0 else 'west'))
            if z % 3 == 0:
                b.set(sd * 3, 2, z, candle(b.r.randint(1, 3)))
    for x in range(-2, 3):
        b.set(x, 1, 23, slab(s.wood)); b.set(x, 1, 24, slab(s.wood))
    b.set(0, 1, 24, full(s.wood)); b.set(0, 2, 24, stairs(s.wood, 'south')); b.set(0, 1, 23, stairs(s.wood, 'south'))
    for x in (-2, 2):
        b.drape(x, 4, 24, s.flag, 'north')
    for x in (3, 4, 5):
        b.set(x, 1, 24, 'barrel[facing=north,open=false]', {'id': 'minecraft:barrel', 'LootTable': f'{NS}:chests/food'} if x == 4 else {'id': 'minecraft:barrel'}); b.set(x, 2, 24, 'barrel[facing=north,open=false]', {'id': 'minecraft:barrel'})
    b.set(5, 1, 23, 'barrel[facing=west,open=false]', {'id': 'minecraft:barrel'})
    chest(b, -4, 1, 24, 'north', 'hall'); b.set(-5, 1, 24, 'smoker[facing=north,lit=false]', {'id': 'minecraft:smoker'})
    b.bed(-5, 1, 4, 'south', 'red'); b.bed(5, 1, 4, 'south', 'brown')
    way(b, s, 3); way(b, s, 3, -1)
    b.person(1, 1, 21, who(s, 'elder')); b.person(-2, 1, 12, who(s, 'man')); b.person(2, 1, 8, who(s, 'worker'), 'butcher'); b.person(-1, 1, 19, who(s, 'woman'))
    return joint(b)


def onion(b, cx, y, cz, r, s, tip='gold_block'):
    """A dome with a waist and a point."""
    prof = {4: (3.4, 4.4, 4.7, 4.4, 3.6, 2.6, 1.7, .9), 2: (1.6, 2.5, 2.3, 1.5, .7)}[r]
    for k, q in enumerate(prof):
        n = int(q) + 1
        after = prof[k + 1] if k + 1 < len(prof) else 0
        for x in range(-n, n + 1):
            for z in range(-n, n + 1):
                d = math.hypot(x, z)
                if d <= q:
                    b.set(cx + x, y + k, cz + z, b.pick(s) if d > min(q, after) - 1.5 or q < 1.8 else 'air')
    t = y + len(prof)
    b.set(cx, t, cz, tip); b.set(cx, t + 1, cz, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    return t + 1


def domes(s, seed):
    b, x0, x1 = open_ground(s, seed, 19, 19)
    X, Z0, Z1 = 6, 4, 16
    cz = 10
    for x in range(-X, X + 1):
        for z in range(Z0, Z1 + 1):
            rim = abs(x) == X or z in (Z0, Z1)
            c = abs(x) == X and z in (Z0, Z1)
            b.set(x, 0, z, 'stone_bricks' if rim else b.r.choice(('spruce_planks', 'spruce_planks', 'polished_andesite')))
            for y in range(1, 8):
                b.set(x, y, z, 'air' if not rim else 'stripped_spruce_log[axis=y]' if c or (x in (-2, 2) or z in (8, 12)) else 'stone_bricks' if y == 1 else 'snow_bricks' if y < 7 else 'light_blue_terracotta')
            b.set(x, 8, z, 'spruce_planks' if not rim else 'stripped_spruce_log[axis=x]')
            b.set(x, 9, z, slab('packed_ice_brick') if rim or math.hypot(x, z - cz) > 4 else 'air')
    for q in range(3, 6):
        for x, z in ((-X, 6), (X, 6), (-X, 14), (X, 14), (-X, cz), (X, cz), (-4, Z0), (4, Z0), (-4, Z1), (4, Z1), (0, Z1)):
            b.set(x, q, z, 'light_blue_stained_glass_pane')
    # The drum in the middle is open to below.
    for y in range(8, 13):
        for x in range(-4, 5):
            for z in range(-4, 5):
                d = math.hypot(x, z)
                if d <= 4.4:
                    wall = d > 3.3
                    b.set(x, y, cz + z, ('blue_stained_glass' if (x == 0 or z == 0) and y in (10, 11) else 'snow_bricks' if y > 8 else 'stripped_spruce_log[axis=x]') if wall else 'air')
    onion(b, 0, 13, cz, 4, {'blue_wool': 3, 'light_blue_wool': 1})
    for x in (-5, 5):
        for z in (5, 15):
            for y in (9, 10, 11):
                for i in range(-1, 2):
                    for k in range(-1, 2):
                        b.set(x + i, y, z + k, 'snow_bricks' if (i or k) else 'air')
            onion(b, x, 12, z, 2, {'light_blue_wool': 1, 'white_wool': 1} if x * (z - 10) > 0 else 'cyan_wool')
    for x in (-1, 0):
        for y, hf in ((1, 'lower'), (2, 'upper')):
            b.set(x, y, Z0, f'spruce_door[facing=south,half={hf},hinge={"left" if x else "right"},open=false,powered=false]')
    for x in range(-2, 2):
        b.set(x, 3, Z0 - 1, stairs('packed_ice_brick', 'south'))
    # In the middle the fire that never goes out.
    for x in (-1, 0, 1):
        for z in (-1, 0, 1):
            b.set(x, 0, cz + z, 'stone_bricks'); b.set(x, 1, cz + z, 'magma_block' if False else slab('stone_brick') if x or z else fire())
    for sd in (-1, 1):
        for z in (6, 7, 13, 14):
            b.set(sd * 3, 1, z, stairs('spruce', 'north')); b.set(sd * 4, 1, z, stairs('spruce', 'north'))
        b.set(sd * 5, 1, 15, 'bookshelf'); b.set(sd * 5, 2, 15, 'bookshelf')
        b.hang(sd * 4, 6, cz, 'lantern'); b.hang(sd * 3, 6, 6, 'lantern'); b.hang(sd * 3, 6, 14, 'lantern')
    b.set(0, 1, 14, 'chiseled_stone_bricks'); b.set(0, 2, 14, candle(4, 'light_blue_candle')); b.set(1, 1, 15, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    chest(b, -1, 1, 15, 'north', 'potions')
    way(b, s, Z0); way(b, s, Z0, -1)
    b.person(0, 1, 12, who(s, 'scholar'), 'cleric'); b.person(-2, 1, 8, who(s, 'elder'))
    return joint(b)


def bazaar(s, seed):
    b, x0, x1 = open_ground(s, seed, 19, 20)
    X, Z0, Z1, cz = 8, 2, 18, 10
    for x in range(-X, X + 1):
        for z in range(Z0, Z1 + 1):
            rim = abs(x) == X or z in (Z0, Z1)
            b.set(x, 0, z, 'chiseled_sandstone' if (x + z) % 6 == 0 else 'cut_sandstone' if (x + z) % 2 else 'smooth_sandstone')
            q = min(abs(x), abs(z - cz)) if rim else 0
            arch = rim and (q in (0, 1, 5, 6, 4) )
            for y in range(1, 6):
                open_ = rim and ((abs(q) <= 1 and y <= 4 - (q == 1)) or (4 <= q <= 6 and y <= 3 - (q != 5) + 1 - 1))
                b.set(x, y, z, 'air' if not rim or open_ else b.pick(s.wall) if y > 1 else 'cut_sandstone')
            b.set(x, 6, z, 'cut_sandstone' if rim else 'smooth_sandstone')
            if rim:
                b.set(x, 7, z, 'cut_sandstone' if (x + z) % 2 else slab('sandstone'))
            else:
                b.set(x, 7, z, 'air')
    for y in range(6, 9):
        for x in range(-6, 7):
            for z in range(-6, 7):
                d = math.hypot(x, z)
                if d <= 5.6:
                    b.set(x, y, cz + z, ('orange_stained_glass' if y == 7 and (x + z) % 2 == 0 else 'smooth_sandstone' if y != 8 else 'waxed_cut_copper') if d > 4.5 else 'air')
    b.dome(0, 9, cz, 5.6, 'waxed_oxidized_cut_copper', thick=1.5)
    b.set(0, 15, cz, 'waxed_oxidized_cut_copper'); b.set(0, 16, cz, 'gold_block'); b.set(0, 17, cz, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    for x in (-7, 7):  # slender towers at the front corners
        for y in range(6, 15):
            for i in (-1, 0, 1):
                for k in (-1, 0, 1):
                    b.set(x + i, y, 3 + k, 'smooth_sandstone' if y % 4 else 'cut_sandstone') if abs(i) + abs(k) < 2 else None
        for i, k in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            b.set(x + i, 15, 3 + k, slab('sandstone'))
        b.set(x, 15, 3, 'waxed_oxidized_cut_copper'); b.set(x, 16, 3, 'waxed_oxidized_cut_copper'); b.set(x, 17, 3, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    # A fountain, and stalls under coloured cloth.
    for x in range(-2, 3):
        for z in range(-2, 3):
            d = max(abs(x), abs(z)) if abs(x) + abs(z) < 4 else 9
            if d <= 2:
                b.set(x, 1, cz + z, 'water[level=0]' if d < 2 and abs(x) + abs(z) else 'cut_sandstone')
    for x, z in ((2, 1), (2, -1), (-2, 1), (-2, -1), (1, 2), (1, -2), (-1, 2), (-1, -2)):
        b.set(x, 1, cz + z, 'cut_sandstone')
    b.set(0, 1, cz, 'cut_sandstone'); b.set(0, 2, cz, 'sea_lantern')
    for i, (x, z) in enumerate(((-6, 6), (6, 6), (-6, 14), (6, 14))):
        c = ('red', 'cyan', 'yellow', 'orange')[i]
        ix = 1 if x < 0 else -1
        for k in (-1, 0, 1):
            b.set(x + ix, 1, z + k, b.r.choice(('melon', 'pumpkin', 'jungle_planks', 'orange_wool', 'terracotta', 'hay_block[axis=y]')))
            b.set(x + ix, 3, z + k, f'{c}_wool' if k else 'white_wool'); b.set(x, 3, z + k, f'{c}_wool' if k else 'white_wool')
        for k in (-1, 1):
            b.set(x + ix, 2, z + k, 'jungle_fence')
        b.person(x, 1, z, who(s, ('man', 'woman', 'worker', 'scholar')[i]), ('shepherd', 'farmer', 'leatherworker', 'cartographer')[i])
    chest(b, -7, 1, 17, 'north', 'market'); chest(b, 7, 1, 17, 'north', 'food')
    for x in (-5, 5):
        b.hang(x, 5, cz, 'lantern'); b.hang(x, 5, 4, 'lantern'); b.hang(x, 5, 16, 'lantern')
    b.hang(0, 9, cz, 'lantern')
    return joint(b)


def baobab(s, seed):
    b, x0, x1 = open_ground(s, seed, 19, 19)
    cz, H = 10, 15
    for y in range(0, H + 1):
        q = 4.4 - max(0, y - 7) * .08 + (1.3 if y == 0 else .6 if y == 1 else 0)
        for x in range(-6, 7):
            for z in range(-6, 7):
                d = math.hypot(x, z)
                if d <= q:
                    b.set(x, y, cz + z, 'acacia_wood[axis=y]' if d > q - 1.4 - (.9 if y < 2 else 0) or y == H else 'acacia_planks' if y in (0, 6, 12) else 'air')
    tips = []
    for k in range(7):
        a = k / 7 * math.tau + .3
        end = (round(math.cos(a) * 6.5), H + 3 + k % 3, cz + round(math.sin(a) * 6.5))
        b.line((round(math.cos(a) * 2), H - 1, cz + round(math.sin(a) * 2)), end, 'acacia_wood[axis=y]', 1.1)
        tips.append(end)
    for x, y, z in tips + [(0, H + 4, cz)]:
        b.blob(x, y + 1, z, 3.3, 1.7, 3.3, leaves('acacia'), rough=.3, keep=True)
    door(b, s, 0, 1, next(z for z in range(0, cz) if b.get(0, 2, z) not in ('air', None)))
    zf = next(z for z in range(0, cz) if b.get(0, 2, z) not in ('air', None))
    for z in range(zf - 2, cz):
        if z != zf:
            for y in (1, 2):
                if b.get(0, y, z) != 'air':
                    b.set(0, y, z, 'air')
    way(b, s, zf)
    for y in range(1, 13):
        b.set(2, y, cz + 1, 'ladder[facing=west,waterlogged=false]'); b.over(3, y, cz + 1, 'acacia_planks')
    # A balcony round the second floor.
    for x in range(-7, 8):
        for z in range(-7, 8):
            d = math.hypot(x, z)
            if 3.6 < d <= 6.6 and b.free(x, 6, cz + z):
                b.set(x, 6, cz + z, slab('acacia', 'top') if d <= 5.6 else 'acacia_planks')
                if d > 5.6:
                    b.set(x, 7, cz + z, 'acacia_fence')
    for y in (7, 8):
        for z in range(cz - 6, cz - 1):
            if b.get(0, y, z) != 'air' and 'fence' not in (b.get(0, y, z) or 'fence'):
                b.set(0, y, z, 'air')
    for f in (0, 6):
        b.set(0, f + 5, cz, lamp('lantern', True))
    b.set(0, 14, cz, lamp('lantern', True))
    b.set(-2, 1, cz + 1, 'bookshelf'); b.set(-2, 2, cz + 1, 'bookshelf'); b.set(-1, 1, cz + 2, 'lectern[facing=north,has_book=false,powered=false]', {'id': 'minecraft:lectern'})
    b.bed(-2, 7, cz, 'south', 'orange'); chest(b, 0, 7, cz + 2, 'north', 'hall'); chest(b, 0, 13, cz + 2, 'north', 'home')
    b.set(-1, 13, cz + 1, 'orange_carpet'); b.set(0, 13, cz, 'red_carpet'); b.set(-1, 13, cz, 'yellow_carpet')
    b.person(0, 1, cz, who(s, 'elder'), 'librarian'); b.person(-1, 1, cz, who(s, 'scholar'), 'cleric')
    for x in (-5, 5):
        b.set(x, 1, 2, stairs('acacia', 'south')); b.set(x // 2, 1, 1, 'acacia_fence'); b.set(x // 2, 2, 1, lamp())
    return joint(b)


def headframe(s, seed):
    b, x0, x1 = open_ground(s, seed, 17, 19)
    cz, T = 9, 4
    # The mouth of the mine, walled with what came out of it, and a deck on top.
    for x in range(-4, 5):
        for z in range(-4, 5):
            m = max(abs(x), abs(z))
            for y in range(0, T + 1):
                inside = m <= 2 or x < 0 and abs(z) <= 1
                b.set(x, y, cz + z, 'gravel' if y == 0 else 'spruce_planks' if y == T and m > 1 else ('air' if inside else b.pick({'red_sandstone': 5, 'granite': 3, 'cut_red_sandstone': 1})) if y < T else 'air')
            if m == 4:
                b.set(x, T + 1, cz + z, fence(s))
    for z in (-2, 2):
        b.box(-4, 1, cz + z, -4, 3, cz + z, 'stripped_dark_oak_log[axis=y]')
    b.box(-4, 3, cz - 1, -4, 3, cz + 1, 'stripped_dark_oak_log[axis=z]')
    for x, z in ((-2, -2), (2, -2), (-2, 2), (2, 2)):
        b.box(x, 1, cz + z, x, 3, cz + z, 'stripped_dark_oak_log[axis=y]')
    for x, z, o in ((2, 0, 'gold_ore'), (1, 2, 'raw_gold_block'), (0, -2, 'gold_ore')):
        b.set(x, 1, cz + z, o)
    chest(b, 1, 1, cz - 2, 'south', 'mine'); b.set(-1, 1, cz + 2, lamp('lantern'))
    for x in range(-1, 2):  # a rail round the hole
        for z in range(-1, 2):
            pass
    for x in range(-2, 3):
        for z in range(-2, 3):
            if max(abs(x), abs(z)) == 2:
                b.set(x, T + 1, cz + z, fence(s))
    for y in range(1, T + 1):  # up from the path
        b.set(0, y, cz - 5, 'ladder[facing=north,waterlogged=false]')
    b.set(0, T + 1, cz - 4, f'{s.wood}_fence_gate[facing=north,in_wall=false,open=false,powered=false]')
    # The frame.
    for sx in (-1, 1):
        for sz in (-1, 1):
            b.path([(sx * 4, T + 1, cz + sz * 4), (sx * 3, T + 6, cz + sz * 3), (sx * 2, T + 13, cz + sz * 2)], 'stripped_dark_oak_log[axis=y]')
    for y, q in ((T + 6, 3), (T + 13, 2)):
        for x in range(-q, q + 1):
            for z in range(-q, q + 1):
                if max(abs(x), abs(z)) == q:
                    b.set(x, y, cz + z, 'stripped_dark_oak_log[axis=' + ('x' if abs(z) == q else 'z') + ']')
    b.box(-3, T + 14, cz - 3, 3, T + 14, cz + 3, slab('dark_oak')); b.box(-2, T + 14, cz - 2, 2, T + 14, cz + 2, 'dark_oak_planks'); b.box(-1, T + 15, cz - 1, 1, T + 15, cz + 1, slab('dark_oak'))
    b.box(0, T + 13, cz - 1, 0, T + 13, cz + 1, 'stripped_dark_oak_log[axis=z]')
    for y in (-1, 0, 1):  # the wheel
        for z in (-1, 0, 1):
            b.set(0, T + 11 + y, cz + z, 'iron_block' if y == z == 0 else 'spruce_planks')
    b.set(0, T + 12, cz, 'spruce_planks')
    for y in range(3, T + 10):
        b.set(0, y, cz, CHAIN)
    b.set(0, 2, cz, 'iron_block'); b.set(0, 1, cz, 'air')
    # Rails to the heap, and the hut where gold is weighed.
    for x in range(-8, -1):
        b.set(x, 0, cz, 'gravel'); b.set(x, 1, cz, 'rail[shape=east_west,waterlogged=false]')
    b.entities.append(((-6.5, 1.0, cz + .5), {'id': 'minecraft:minecart'}))
    for x, z, h in ((-7, 12, 2), (-6, 12, 3), (-6, 13, 2), (-7, 13, 1), (-5, 13, 1), (-6, 14, 1), (-5, 12, 1)):
        b.box(x, 1, z, x, h, z, b.r.choice(('gravel', 'gold_ore', 'raw_gold_block' if h == 1 else 'granite', 'red_sandstone')))
    for x in range(4, 9):
        for z in range(13, 18):
            rim = x in (4, 8) or z in (13, 17)
            b.set(x, 0, z, 'spruce_planks')
            for y in (1, 2, 3):
                b.set(x, y, z, 'air' if not rim else beam(s) if x in (4, 8) and z in (13, 17) else 'spruce_planks')
            b.set(x, 4, z, 'oak_planks')
    for x in range(3, 10):
        for z in range(12, 19):
            b.set(x, 5 if 5 <= x <= 7 else 4, z, slab('dark_oak')) if x in (3, 9) or z in (12, 18) or 5 <= x <= 7 else b.set(x, 5, z, slab('dark_oak'))
    b.set(6, 5, 15, 'dark_oak_planks')
    door(b, s, 6, 1, 13); b.set(8, 2, 15, 'glass_pane'); chest(b, 7, 1, 16, 'north', 'mine'); b.set(5, 1, 16, 'stonecutter[facing=north]'); b.set(6, 3, 15, lamp('lantern', True))
    b.set(5, 1, 14, 'spruce_planks'); b.set(5, 2, 14, candle(2))
    for z in range(0, 5):
        b.set(0, 0, z, b.pick(s.path))
    b.person(6, 1, 15, who(s, 'man'), 'mason'); b.person(-4, 1, 7, who(s, 'worker'), 'toolsmith')
    post_lamp(b, s, 3, 2)
    return joint(b)


def treehouse(s, seed):
    b, x0, x1 = open_ground(s, seed, 19, 19)
    cz, H = 10, 24
    for y in range(0, H):
        q = 2.6 + (2.2 if y < 1 else 1.2 if y == 1 else .5 if y < 4 else 0)
        b.disc(0, y, cz, q, 'jungle_wood[axis=y]')
    for k in range(6):
        a = k / 6 * math.tau
        e = (round(math.cos(a) * 6), H + k % 3, cz + round(math.sin(a) * 6))
        b.line((0, H - 4, cz), e, 'jungle_wood[axis=y]', 1.0)
        b.blob(e[0], e[1] + 1, e[2], 3.4, 2.2, 3.4, leaves('jungle'), rough=.3, keep=True)
    b.blob(0, H + 3, cz, 5, 3, 5, leaves('jungle'), rough=.3, keep=True)
    # Stairs wind round the trunk up to two floors.
    n = 0
    for h in range(0, 28):
        a = -math.pi / 2 + h * .3
        y = 1 + h // 2
        for d in (3.4, 4.2, 5):
            x, z = round(math.cos(a) * d), cz + round(math.sin(a) * d)
            b.set(x, y, z, slab('bamboo', 'top' if h % 2 else 'bottom'))
            for u in (1, 2, 3):
                if 'slab' not in (b.get(x, y + u, z) or ''):
                    b.set(x, y + u, z, 'air')
    last = -math.pi / 2 + 27 * .3
    def deck(y, r, gap):
        for x in range(-9, 10):
            for z in range(-9, 10):
                d = math.hypot(x, z)
                a = (math.atan2(z, x) - gap + math.tau * 2) % math.tau
                if 2.6 < d <= r and not (d < 5.7 and a > math.tau - 1.9):
                    b.set(x, y, cz + z, 'bamboo_mosaic' if d < r - 1 else 'jungle_planks')
                    for u in (1, 2, 3):
                        b.set(x, y + u, cz + z, 'air')
                    if d > r - 1:
                        b.set(x, y + 1, cz + z, 'jungle_fence')
    deck(15, 8.4, last)
    for k in range(8):
        a = k / 8 * math.tau
        b.line((round(math.cos(a) * 2), 9, cz + round(math.sin(a) * 2)), (round(math.cos(a) * 7), 15, cz + round(math.sin(a) * 7)), 'jungle_wood[axis=y]')
        if k % 2:
            x, z = round(math.cos(a) * 7.6), cz + round(math.sin(a) * 7.6)
            b.set(x, 15, z, 'jungle_planks'); b.set(x, 16, z, 'jungle_fence'); b.set(x, 17, z, 'jungle_fence'); b.set(x, 18, z, lamp('lantern'))
    # The hut of the elder on the deck, on the side away from the stairs.
    for x in range(-3, 4):
        for z in range(4, 8):
            rim = abs(x) == 3 or z in (4, 7)
            b.set(x, 15, cz + z, 'bamboo_mosaic')
            for y in (16, 17, 18):
                b.set(x, y, cz + z, 'air' if not rim else 'jungle_log[axis=y]' if abs(x) == 3 and z in (4, 7) else 'bamboo_planks')
    for k in range(5):
        for x in range(-4, 5):
            z = cz + 3 + k
            b.set(x, 19 + min(k, 5 - k if k < 5 else 0) // 1 if False else 19 + (1 if k in (1, 3) else 2 if k == 2 else 0), z, slab('jungle') if k in (0, 4) else 'jungle_planks')
            if k == 2:
                b.set(x, 20, z, 'jungle_planks')
    for x in range(-4, 5):
        b.set(x, 19, cz + 8, slab('jungle'))
        b.set(x, 19, cz + 7, 'jungle_planks')
    b.set(0, 16, cz + 4, 'air'); b.set(0, 17, cz + 4, 'air'); b.set(-3, 17, cz + 5, 'air'); b.set(3, 17, cz + 6, 'air'); b.set(3, 17, cz + 5, 'air')
    chest(b, 2, 16, cz + 6, 'north', 'hall'); b.set(-2, 16, cz + 6, 'lectern[facing=north,has_book=false,powered=false]', {'id': 'minecraft:lectern'}); b.bed(-2, 16, cz + 5, 'east', 'green')
    b.set(0, 19, cz + 5, lamp('lantern', True))
    b.person(1, 16, cz + 5, who(s, 'elder'), 'librarian'); b.person(0, 1, 3, who(s, 'scholar'), 'cleric')
    animal(b, 1, 16, cz + 3, 'parrot', Variant=2)
    way(b, s, 5)
    b.vines(.02, 4)
    return joint(b)


def frog(s, seed):
    """A shrine in the shape of what lives here: one walks in through its mouth."""
    b, x0, x1 = open_ground(s, seed, 17, 19)
    skin = {'green_wool': 3, 'moss_block': 4, 'green_concrete_powder': 0.0001} if False else {'green_wool': 3, 'moss_block': 5}
    cz = 11
    b.box(-7, 0, 1, 7, 0, 18, 'mangrove_planks')
    for x in range(-7, 8):
        for y in range(1, 11):
            for z in range(-8, 8):
                q = (x / 7.3) ** 2 + ((y - 2.5) / 6.5) ** 2 + (z / 7.4) ** 2
                if q <= 1:
                    n = ((x / 6.1) ** 2 + ((y - 2.2) / 5.4) ** 2 + (z / 6.1) ** 2) <= 1
                    b.set(x, y, cz + z, 'air' if n else 'yellow_terracotta' if y < 4 and z < -2 else b.pick(skin))
    for sx in (-1, 1):
        for x in range(-2, 3):
            for y in range(-2, 3):
                for z in range(-2, 3):
                    if math.sqrt(x * x + y * y + z * z) <= 2.3:
                        b.set(sx * 4 + x, 9 + y, cz - 4 + z, b.pick(skin))
        b.set(sx * 4, 9, cz - 6, 'black_concrete'); b.set(sx * 4 - 1, 9, cz - 6, 'ochre_froglight[axis=y]'); b.set(sx * 4 + 1, 9, cz - 6, 'ochre_froglight[axis=y]'); b.set(sx * 4, 10, cz - 6, 'ochre_froglight[axis=y]'); b.set(sx * 4, 8, cz - 6, 'ochre_froglight[axis=y]')
        # feet
        for z in range(3, 6):
            b.box(sx * 5 - 1, 1, z, sx * 5 + 1, 1 + (z > 4), z, b.pick(skin))
        for x in (-1, 0, 1):
            b.set(sx * 5 + x, 1, 2, slab('moss_block') if False else 'moss_carpet')
    for x in range(-2, 3):  # the mouth
        for y in range(1, 4):
            for z in range(cz - 8, cz - 4):
                b.set(x, y, z, 'air')
    for z in range(1, cz - 4):  # and its tongue
        for x in (-1, 0, 1):
            b.set(x, 0, z, 'pink_wool')
    for x in range(-3, 4):
        z = next((z for z in range(0, cz) if b.get(x, 4, z) not in ('air', None)), None)
        if z is not None:
            b.set(x, 4, z, 'mangrove_planks')
    b.set(0, 1, cz + 3, 'chiseled_mud_bricks' if False else 'mud_bricks'); b.set(0, 2, cz + 3, 'verdant_froglight[axis=y]'); b.set(1, 1, cz + 3, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    chest(b, -1, 1, cz + 3, 'north', 'potions'); b.set(-4, 1, cz, 'brown_mushroom_block' if False else 'bookshelf'); b.set(4, 1, cz, 'mangrove_planks'); b.set(4, 2, cz, 'potted_blue_orchid')
    b.bed(-3, 1, cz + 1, 'south', 'green')
    b.hang(0, 5, cz, 'lantern'); b.hang(-3, 4, cz, 'lantern'); b.hang(3, 4, cz, 'lantern')
    for x in (-7, 7):
        b.set(x, 1, 1, 'mangrove_fence'); b.set(x, 2, 1, lamp())
    b.person(0, 1, cz, who(s, 'scholar'), 'cleric'); animal(b, 2, 1, cz - 1, 'frog'); animal(b, -5, 1, 1, 'frog')
    return joint(b)


def chapel(s, seed):
    b, x0, x1 = open_ground(s, seed, 17, 27)
    X, Z0, Z1, W = 5, 7, 25, 9
    for x in range(-X, X + 1):
        for z in range(Z0, Z1 + 1):
            rim = abs(x) == X or z in (Z0, Z1)
            b.set(x, 0, z, 'polished_deepslate' if rim or x == 0 else 'dark_oak_planks')
            for y in range(1, W + 1):
                pier = rim and (z - Z0) % 6 == 0 or abs(x) == X and z in (Z0, Z1)
                b.set(x, y, z, 'air' if not rim else 'polished_deepslate' if pier or y == 1 else b.pick({'deepslate_bricks': 6, 'cobbled_deepslate': 1}))
    for sd in (-1, 1):  # buttresses, and a tall window between each two
        for z in range(Z0, Z1 + 1, 6):
            b.box(sd * (X + 1), 0, z, sd * (X + 1), 7, z, 'polished_deepslate'); b.box(sd * (X + 2), 0, z, sd * (X + 2), 4, z, 'polished_deepslate')
            b.set(sd * (X + 1), 8, z, stairs('deepslate_tile', 'west' if sd > 0 else 'east')); b.set(sd * (X + 2), 5, z, stairs('deepslate_tile', 'west' if sd > 0 else 'east'))
            if z < Z1:
                for q in (2, 3, 4):
                    for y in range(3, 8 if q == 3 else 7):
                        b.set(sd * X, y, z + q, b.r.choice(('purple', 'magenta', 'blue')) + '_stained_glass_pane')
    roof(b, s, -X, Z0, X, Z1, W + 1, 'z', 'steep')
    for z in range(Z0, Z1 + 1):
        for x in (-X, X):
            b.set(x, W + 1, z, 'polished_deepslate')
    for x in range(-X, X + 1):
        b.set(x, W + 1, Z1, 'polished_deepslate') if b.get(x, W + 1, Z1) not in (None, 'air') else None
    for x in range(-2, 3):  # the rose window at the back
        for y in range(-2, 3):
            if math.hypot(x, y) < 2.4:
                b.set(x, 7 + y, Z1, 'glowstone' if False else ('yellow' if x == y == 0 else 'purple' if (x + y) % 2 else 'magenta') + '_stained_glass')
    # The tower before the nave.
    for y in range(0, 23):
        for x in range(-3, 4):
            for z in range(1, 8):
                rim, c = abs(x) == 3 or z in (1, 7), abs(x) == 3 and z in (1, 7)
                b.set(x, y, z, ('polished_deepslate' if c or y in (0, 8, 15, 22) else b.pick({'deepslate_bricks': 6, 'cobbled_deepslate': 1})) if rim else 'dark_oak_planks' if y in (0, 15, 22) else 'air')
    for y in range(17, 21):
        for x, z in ((0, 1), (0, 7), (-3, 4), (3, 4)):
            for i in (-1, 0, 1):
                if y < 20 or not i:
                    b.set(x + (i if x == 0 else 0), y, z + (i if x else 0), 'air' if y > 17 else 'dark_oak_fence')
    bell(b, 0, 21, 4, 'ceiling')
    for y in range(1, 16):
        b.set(2, y, 6, 'ladder[facing=west,waterlogged=false]')
    b.set(2, 15, 6, 'ladder[facing=west,waterlogged=false]')
    for k in range(0, 5):  # a needle of a roof
        q = 3 - k * .75
        for y in range(23 + k * 3, 26 + k * 3):
            n = round(q)
            for x in range(-n, n + 1):
                for z in range(-n, n + 1):
                    b.set(x, y, 4 + z, 'deepslate_tiles')
    b.box(0, 38, 4, 0, 39, 4, 'deepslate_tile_wall'); b.set(0, 40, 4, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    for x in (-3, 3):
        for z in (1, 7):
            b.set(x, 23, z, 'deepslate_tile_wall'); b.set(x, 24, z, 'deepslate_tile_wall')
    for z in (1, 7):
        for x, h in ((-1, 'left'), (0, 'right')):
            if z == 1:
                b.gate(x, 1, z, 'south', 'dark_oak', h)
            else:
                b.box(x, 1, z, x, 3, z, 'air')
    b.set(1, 1, 7, 'air'); b.set(1, 2, 7, 'air'); b.set(1, 3, 7, 'air')
    b.set(0, 5, 1, 'purple_stained_glass_pane'); b.set(0, 6, 1, 'purple_stained_glass_pane')
    for z in range(10, 20, 2):
        for x in (-4, -3, -2, 2, 3, 4):
            b.set(x, 1, z, stairs('dark_oak', 'north'))
    for z in range(8, 22):
        b.set(0, 1, z, 'purple_carpet')
    b.set(0, 1, 23, 'chiseled_deepslate'); b.set(0, 2, 23, candle(4, 'white_candle'))
    b.set(-1, 1, 23, 'deepslate_brick_wall'); b.set(1, 1, 23, 'deepslate_brick_wall'); b.set(-1, 2, 23, candle(2, 'purple_candle')); b.set(1, 2, 23, candle(2, 'purple_candle'))
    b.set(3, 1, 24, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'}); chest(b, -3, 1, 24, 'north', 'potions')
    b.bed(-4, 1, 22, 'south', 'purple')
    for z in (11, 17, 23):
        b.hang(0, 9, z, 'lantern')
    b.set(0, 7, 4, 'air'); b.hang(0, 12, 4, 'lantern')
    way(b, s, 1); b.set(-1, 0, 0, b.pick(s.path))
    b.person(0, 1, 21, who(s, 'scholar'), 'cleric'); b.person(1, 1, 9, who(s, 'elder'))
    return joint(b)


def lamphouse(s, seed):
    b, x0, x1 = open_ground(s, seed, 15, 15)
    cz, H = 8, 22
    for y in range(0, H + 1):
        q = 4.6 if y < 2 else 4.0 if y < 8 else 3.5
        for x in range(-5, 6):
            for z in range(-5, 6):
                d = math.hypot(x, z)
                if d <= q:
                    wall = d > q - 1.25
                    b.set(x, y, cz + z, ('tuff_bricks' if y < 3 or y in (8, 15, H) else 'pale_oak_log[axis=y]' if abs(abs(x) - abs(z)) < 1 else 'resin_bricks') if wall else 'pale_oak_planks' if y in (0, 8, 15, H) else 'air')
    for x in range(-6, 7):  # a gallery and the lamp
        for z in range(-6, 7):
            d = math.hypot(x, z)
            if d <= 5.4:
                b.set(x, H, cz + z, 'polished_tuff')
                if d > 4.3:
                    b.set(x, H + 1, cz + z, 'pale_oak_fence')
            if d <= 2.9:
                for y in range(H + 1, H + 6):
                    b.set(x, y, cz + z, 'orange_stained_glass' if d > 1.9 else 'shroomlight' if d < 1.3 else 'air')
            if d <= 3.7:
                b.set(x, H + 6, cz + z, 'tuff_bricks')
            if d <= 2.6:
                b.set(x, H + 7, cz + z, 'tuff_bricks')
            if d <= 1.3:
                b.set(x, H + 8, cz + z, 'tuff_bricks')
    b.set(0, H + 9, cz, 'tuff_brick_wall'); b.set(0, H + 10, cz, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    zf = next(z for z in range(0, cz) if b.get(0, 2, z) not in ('air', None))
    for z in range(0, cz - 2):
        for y in (1, 2):
            if z != zf and b.get(0, y, z) != 'air':
                b.set(0, y, z, 'air')
    door(b, s, 0, 1, zf); way(b, s, zf)
    for y in range(1, H + 1):
        x = 2
        b.set(x, y, cz + 1, 'ladder[facing=west,waterlogged=false]'); b.over(3, y, cz + 1, 'pale_oak_planks')
    # Out through a hatch onto the gallery.
    b.set(2, H + 1, cz + 1, 'air'); b.set(2, H + 2, cz + 1, 'air'); b.set(2, H + 1, cz + 2, 'air'); b.set(2, H + 2, cz + 2, 'air')
    b.set(3, H + 1, cz + 1, 'air'); b.set(3, H + 2, cz + 1, 'air')
    b.set(1, H + 1, cz + 1, 'orange_stained_glass'); b.set(1, H + 2, cz + 1, 'orange_stained_glass'); b.set(1, H + 1, cz + 2, 'orange_stained_glass'); b.set(1, H + 2, cz + 2, 'orange_stained_glass')
    for y in (4, 11, 18):
        for x, z in ((-4, 0), (0, 4), (0, -4)):
            q = next(((x * k // 4, z * k // 4) for k in (5, 4, 3) if b.get(x * k // 4, y, cz + z * k // 4) not in ('air', None)), None)
            if q and (y > 4 or z >= 0):
                b.set(q[0], y, cz + q[1], 'orange_stained_glass')
    b.bed(-2, 1, cz, 'south', 'orange'); b.set(0, 1, cz + 2, 'cartography_table'); b.set(-1, 9, cz + 2, 'bookshelf'); b.set(0, 9, cz + 2, 'bookshelf'); b.set(-2, 9, cz, 'pale_oak_planks'); b.set(-2, 10, cz, 'potted_open_eyeblossom'); chest(b, -1, 16, cz + 1, 'north', 'maps')
    for y in (7, 14, 21):
        b.set(0, y, cz, lamp('lantern', True))
    b.person(0, 1, cz, who(s, 'elder'), 'cartographer')
    guard(b, s, 3, 1, 1)
    return joint(b)


def bigcap(s, seed):
    b, x0, x1 = open_ground(s, seed, 19, 19)
    cz = 10
    def cap(cx, y, z0, r, h, kind):
        for x in range(-r - 1, r + 2):
            for z in range(-r - 1, r + 2):
                d = math.hypot(x, z) / (r + .3)
                if d <= 1:
                    t = h * math.sqrt(1 - d * d)
                    for k in range(int(t) + 1):
                        if k > t - 1.4 or d > 1 - 1.3 / r:
                            spot = kind.startswith('red') and (math.sin(x * 1.3 + z * .4) + math.sin(z * 1.1 - x * .7 + 1)) > 1.15
                            b.set(cx + x, y + k, z0 + z, 'mushroom_stem' if spot else kind)
                        elif k or b.free(cx + x, y, z0 + z):
                            b.set(cx + x, y + k, z0 + z, 'air') if k else None
                    if d * r > 3.2 and d < 1 - 1.3 / r:
                        b.set(cx + x, y, z0 + z, 'shroomlight' if (x * 3 + z * 5) % 13 == 0 else 'mushroom_stem')
    H = 24
    for y in range(0, H):
        q = 3.7 + (1 if y == 0 else .5 if y == 1 else 0)
        for x in range(-5, 6):
            for z in range(-5, 6):
                d = math.hypot(x, z)
                if d <= q:
                    b.set(x, y, cz + z, 'mushroom_stem' if d > q - 1.4 else 'birch_planks' if y in (0, 6, 12, 18) else 'air')
    cap(0, 11, cz, 7, 3, 'brown_mushroom_block'); cap(0, 22, cz, 8, 7, 'red_mushroom_block')
    for y in range(11, H):  # the stem again, through the lower cap
        for x in range(-3, 4):
            for z in range(-3, 4):
                d = math.hypot(x, z)
                if d <= 3.7:
                    b.set(x, y, cz + z, 'mushroom_stem' if d > 2.3 else 'birch_planks' if y in (12, 18) else 'air')
    for x in range(-2, 3):
        for z in range(-2, 3):
            if math.hypot(x, z) <= 2.3:
                b.set(x, 23, cz + z, 'birch_planks')
    zf = next(z for z in range(0, cz) if b.get(0, 2, z) not in ('air', None))
    for z in range(0, cz - 2):
        for y in (1, 2):
            if z != zf and b.get(0, y, z) != 'air':
                b.set(0, y, z, 'air')
    door(b, s, 0, 1, zf); way(b, s, zf)
    for y in range(1, 24):
        b.set(2, y, cz, 'ladder[facing=west,waterlogged=false]')
    for y in (3, 9, 20):
        for x, z in ((-3, 0), (0, 3)) + (((0, -3),) if y > 5 else ()):
            b.set(x, y, cz + z, 'glass_pane')
    for f in (0, 6, 12, 18):
        b.set(0, f + 5 if f < 18 else 22, cz, lamp('lantern', True))
    b.set(-2, 1, cz, 'bookshelf'); b.set(-2, 2, cz, 'bookshelf'); b.set(0, 1, cz + 2, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    b.bed(-1, 7, cz + 1, 'east', 'red'); b.bed(-1, 19, cz + 1, 'east', 'pink'); chest(b, 0, 13, cz + 2, 'north', 'potions'); chest(b, 0, 24, cz + 2, 'north', 'hall')
    b.set(-1, 13, cz + 1, 'red_mushroom_block'); b.set(-1, 14, cz + 1, 'potted_brown_mushroom')
    b.set(0, 24, cz, lamp('lantern')) 
    for x, z, c in ((-7, 3, 'red_mushroom_block'), (7, 4, 'brown_mushroom_block'), (6, 16, 'red_mushroom_block')):
        b.box(x, 1, z, x, 3, z, 'mushroom_stem'); b.box(x - 1, 4, z - 1, x + 1, 4, z + 1, c)
    b.person(0, 1, cz, who(s, 'scholar'), 'cleric'); b.person(-1, 1, cz + 1, who(s, 'elder'))
    return joint(b)


def lighthouse(s, seed):
    b, x0, x1 = open_ground(s, seed, 17, 17)
    cz, H = 9, 25
    for y in range(0, H + 1):
        q = 4.4 - y * .045 + (1 if y == 0 else 0)
        for x in range(-6, 7):
            for z in range(-6, 7):
                d = math.hypot(x, z)
                if d <= q:
                    wall = d > q - 1.3 - (1 if y == 0 else 0)
                    b.set(x, y, cz + z, ('stone_bricks' if y < 3 else 'red_concrete' if (y - 3) // 5 % 2 == 0 else 'white_concrete') if wall else 'oak_planks' if y % 7 == 0 and y < H else 'air')
    for x in range(-5, 6):
        for z in range(-5, 6):
            d = math.hypot(x, z)
            if d <= 4.7:
                b.set(x, H, cz + z, 'polished_andesite')
                if d > 3.7:
                    b.set(x, H + 1, cz + z, 'iron_bars')
            if d <= 2.6:
                for y in range(H + 1, H + 5):
                    b.set(x, y, cz + z, 'glass' if d > 1.7 else 'sea_lantern' if d < .5 and y < H + 4 else 'air')
                b.set(x, H + 5, cz + z, 'red_concrete')
            if d <= 1.6:
                b.set(x, H + 6, cz + z, 'red_concrete')
    b.set(0, H + 7, cz, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    zf = next(z for z in range(0, cz) if b.get(0, 2, z) not in ('air', None))
    for z in range(0, cz - 2):
        for y in (1, 2):
            if z != zf and b.get(0, y, z) != 'air':
                b.set(0, y, z, 'air')
    door(b, s, 0, 1, zf); way(b, s, zf)
    for y in range(1, H + 1):
        b.set(1, y, cz + 1, 'ladder[facing=west,waterlogged=false]'); b.set(2, y, cz + 1, 'oak_planks') if b.free(2, y, cz + 1) else None
    b.set(1, H + 1, cz + 1, 'ladder[facing=west,waterlogged=false]'); b.set(2, H + 1, cz + 1, 'polished_andesite')
    b.set(-2, H + 1, cz, 'air'); b.set(-2, H + 2, cz, 'air'); b.set(-3, H + 1, cz, 'air')
    b.gate(-2, H + 1, cz, 'east', 'oak')
    for y in (4, 11, 18):
        for dx, dz in ((-1, 0), (0, 1), (0, -1)):
            q = next((k for k in range(2, 6) if b.get(dx * k, y, cz + dz * k) not in ('air',)), None)
            if q and (y > 4 or dz >= 0):
                b.set(dx * q, y, cz + dz * q, 'glass_pane')
    b.set(-2, 1, cz, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel', 'LootTable': f'{NS}:chests/fish'}); b.set(-1, 1, cz + 2, 'cartography_table')
    b.bed(-1, 8, cz + 1, 'north', 'blue'); chest(b, 0, 8, cz + 2, 'north', 'maps'); b.set(-1, 15, cz + 1, 'bookshelf'); b.set(0, 15, cz + 2, 'bookshelf'); b.set(0, 22, cz + 2, 'crafting_table')
    for y in (6, 13, 20):
        b.set(0, y, cz, lamp('lantern', True))
    b.person(0, 1, cz, who(s, 'elder'), 'cartographer'); b.person(-3, 1, 1, who(s, 'man'), 'fisherman')
    # An old rowing boat on the grass.
    for z in range(2, 6):
        b.set(6, 1, z, 'spruce_planks' if z in (2, 5) else slab('spruce')); b.set(5, 1, z, stairs('spruce', 'west')) if z in (3, 4) else None; b.set(7, 1, z, stairs('spruce', 'east')) if z in (3, 4) else None
    return joint(b)


def ship(s, seed):
    """An old ship that will not sail again, now the best inn of the town."""
    b = Build(f'{s.id}{seed}')
    L0, L1 = 5, 39
    def half(z, y):
        t = (z - L0) / (L1 - L0)
        w = 6.0 * math.sin(min(1, t * 1.9 + .06) * math.pi / 2) if t < .55 else 6.0 - max(0, t - .8) * 9
        return w * {-3: .35, -2: .6, -1: .8, 0: .92, 1: 1, 2: 1.05}.get(y, 1.05)
    for z in range(L0, L1 + 1):
        for y in range(-3, 4):
            w = round(half(z, y))
            for x in range(-w, w + 1):
                nxt = min(round(half(z - 1, y)) if z > L0 else -1, round(half(z + 1, y)) if z < L1 else -1)
                low = round(half(z, y - 1)) if y > -3 else -1
                hull = abs(x) >= w or abs(x) > nxt or y == -3 or abs(x) > low
                b.set(x, y, z, ('stripped_dark_oak_log[axis=z]' if y == 2 else 'dark_oak_planks' if y < 1 else 'spruce_planks') if hull else 'oak_planks' if y == 3 else 'spruce_planks' if y == -2 else 'air')
        w = round(half(z, 3))
        for x in (-w, w):
            b.set(x, 4, z, 'dark_oak_fence') if z != 21 or x > 0 else None
        for x in range(-w + 1, w):
            for y in (4, 5, 6):
                b.over(x, y, z, 'air')
        if z in (L0, L1):
            for x in range(-w, w + 1):
                b.set(x, 4, z, 'dark_oak_fence')
        elif min(round(half(z - 1, 3)), round(half(z + 1, 3))) < w:
            for x in range(min(round(half(z - 1, 3)), round(half(z + 1, 3))), w):
                b.set(x, 4, z, 'dark_oak_fence') if x else None; b.set(-x, 4, z, 'dark_oak_fence') if x else None
    # The house at the stern.
    for x in range(-4, 5):
        for z in range(31, 39):
            rim = abs(x) == 4 or z in (31, 38)
            for y in range(4, 8):
                b.set(x, y, z, 'air' if not rim else 'stripped_spruce_log[axis=y]' if abs(x) == 4 and z in (31, 38) else 'spruce_planks')
            b.set(x, 8, z, 'spruce_planks'); b.set(x, 9, z, 'dark_oak_fence' if rim and not (x == 3 and z == 31) else 'air')
    for z in (33, 34, 36):
        b.set(-4, 6, z, 'cyan_stained_glass_pane'); b.set(4, 6, z, 'cyan_stained_glass_pane')
    for x in (-2, 0, 2):
        b.set(x, 6, 38, 'cyan_stained_glass_pane')
    b.gate(0, 4, 31, 'south', 'spruce')
    for y in range(4, 9):
        b.set(3, y, 30, 'ladder[facing=north,waterlogged=false]')
    b.set(3, 9, 31, 'air')
    b.bed(-3, 4, 36, 'south', 'cyan'); b.bed(3, 4, 36, 'south', 'white'); chest(b, 0, 4, 37, 'north', 'hall'); b.set(-3, 4, 33, 'cartography_table'); b.set(2, 4, 33, 'spruce_planks'); b.set(2, 5, 33, candle(3)); b.set(0, 7, 35, lamp('lantern', True))
    # Below deck: tables, barrels and hammocks.
    for y in range(-1, 4):
        b.set(0, y, 28, 'ladder[facing=north,waterlogged=false]'); b.set(0, y, 29, 'spruce_planks')
    for z in (14, 18, 22):
        for sd in (-1, 1):
            b.set(sd * 3, -1, z, 'spruce_fence'); b.set(sd * 3, 0, z, 'cyan_carpet'); b.set(sd * 3, -1, z - 1, stairs('spruce', 'north')); b.set(sd * 3, -1, z + 1, stairs('spruce', 'south'))
        b.set(0, 2, z, lamp('lantern', True))
    b.set(0, 2, 32, lamp('lantern', True)); b.set(0, 2, 11, lamp('lantern', True))
    for z in (31, 34):
        b.bed(-3, -1, z, 'south', 'cyan'); b.bed(3, -1, z, 'south', 'white')
    for x in (-2, -1, 1, 2):
        b.set(x, -1, 9, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel', 'LootTable': f'{NS}:chests/food'} if x == 1 else {'id': 'minecraft:barrel'})
    b.set(3, -1, 25, 'smoker[facing=west,lit=false]', {'id': 'minecraft:smoker'})
    # Masts and what is left of the sails.
    for z, h, w in ((14, 21, 6), (25, 25, 7)):
        b.box(0, -2, z, 0, h, z, 'stripped_spruce_log[axis=y]')
        for y in (10, h - 3):
            q = w if y == 10 else w - 2
            b.box(-q, y + (h - 14 if False else 0), z, q, y, z, 'stripped_spruce_log[axis=x]')
        for y in range(11, h - 3):
            q = w - 1 - (y - 10) // 5
            for x in range(-q, q + 1):
                b.set(x, y, z - 1, 'white_wool' if (y // 3) % 2 else 'cyan_wool')
        b.set(0, h + 1, z, 'cyan_banner[rotation=8]', {'id': 'minecraft:banner'})
    b.line((0, 4, L0), (0, 8, 0), 'stripped_spruce_log[axis=z]'); b.set(0, 7, 0, lamp('lantern', True))
    b.set(0, 4, L0 + 1, 'dark_oak_planks'); 
    # A gangway to the street, that comes along the side of the bow.
    return b


def moored(s, seed):
    """The ship beside a pier of its own, its bow to the street."""
    b = Build(f'{s.id}{seed}b')
    b.add(ship(s, seed), 9, 0, 0)
    for z in range(0, 36):
        for x in range(-2, 3):
            b.over(x, 0, z, b.pick(s.path))
            for y in (1, 2, 3, 4):
                b.over(x, y, z, 'air')
    for z in (0, 9, 18, 27, 35):
        b.set(-2, -1, z, 'stripped_spruce_log[axis=y]'); b.set(-2, 1, z, 'spruce_fence'); b.set(-2, 2, z, lamp())
        b.set(1, -1, z, 'stripped_spruce_log[axis=y]')
    for k in range(3):
        z = 19 + k
        b.set(1, 1 + k, z, stairs('spruce', 'south'))
        for y in range(1, 1 + k):
            b.set(1, y, z, 'spruce_planks')
        for y in range(2 + k, 5 + k):
            b.set(1, y, z, 'air')
    b.set(2, 3, 21, 'spruce_planks'); b.set(1, 4, 22, 'spruce_fence'); b.box(1, 1, 22, 1, 3, 22, 'spruce_planks')
    for x in (2, 3):
        for y in (4, 5, 6):
            b.set(x, y, 21, 'air')
    for x, z in ((-1, 12), (0, 12), (0, 13), (-1, 30), (0, 31)):
        b.set(x, 1, z, 'barrel[facing=up,open=false]' if z % 2 else 'dried_kelp_block')
    b.person(9, 4, 20, who(s, 'elder'), 'cartographer'); b.person(9, 4, 18, who(s, 'worker'), 'butcher'); b.person(8, 4, 24, who(s, 'man')); b.person(0, 1, 8, who(s, 'woman'))
    return joint(b)


def keep(s, seed):
    b, x0, x1 = open_ground(s, seed, 17, 17)
    X, Z0, Z1, H = 5, 3, 13, 17
    rock = {'cobblestone': 5, 'stone_bricks': 4, 'andesite': 2, 'mossy_cobblestone': 1}
    cz = 8
    for y in range(0, H + 1):
        for x in range(-X, X + 1):
            for z in range(Z0, Z1 + 1):
                rim = abs(x) >= X - (y < 6) or z <= Z0 + (y < 6) or z >= Z1 - (y < 6)
                b.set(x, y, z, b.pick(rock) if rim else 'spruce_planks' if y in (0, 6, 11, H) else 'air')
    for x in range(-X - 1, X + 2):
        for z in range(Z0 - 1, Z1 + 2):
            m = abs(x) == X + 1 or z in (Z0 - 1, Z1 + 1)
            if m:
                b.set(x, H, z, 'stone_bricks'); b.set(x, H - 1, z, stairs('stone_brick', 'south' if z == Z0 - 1 else 'north' if z == Z1 + 1 else 'east' if x < 0 else 'west', 'top')); b.set(x, H + 1, z, 'stone_bricks')
                if (x + z) % 2 == 0:
                    b.set(x, H + 2, z, 'stone_bricks')
            else:
                b.set(x, H, z, 'stone_bricks' if (x + z) % 5 else 'andesite')
                for y in (1, 2, 3):
                    b.set(x, H + y, z, 'air')
    # The warning fire.
    for x in (-1, 0, 1):
        for z in (-1, 0, 1):
            b.set(x, H + 1, cz + z, 'cobblestone')
    b.set(0, H + 2, cz, fire()); 
    for x, z in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        b.set(x, H + 2, cz + z, 'cobblestone_wall')
    b.gate(0, 1, Z0, 'south', 'spruce'); b.set(0, 1, Z0 + 1, 'air'); b.set(0, 2, Z0 + 1, 'air')
    way(b, s, Z0)
    for y in range(1, H + 1):
        b.set(3, y, 11, 'ladder[facing=west,waterlogged=false]')
        if b.get(4, y, 11) == 'air':
            b.set(4, y, 11, 'cobblestone')
    for y in (3, 8, 13):
        for x, z in ((-X, cz), (X, cz), (0, Z1)) + (((0, Z0),) if y > 3 else ()):
            for t in (0, 1):
                b.set(x, y + t, z, 'iron_bars')
                if y == 3:
                    b.set(x - (x > 0) + (x < 0), y + t, z - (z == Z1), 'air') if x or z == Z1 else None
    b.set(-3, 1, 11, 'smithing_table'); b.set(-3, 1, 9, 'grindstone[face=floor,facing=east]'); b.set(-3, 1, 5, 'anvil[facing=east]'); chest(b, -1, 1, 11, 'north', 'guard')
    for z in (5, 8, 11):
        b.bed(-4 + 1, 7, z, 'west', 'white')
    b.bed(2, 7, 5, 'east', 'gray') if False else None
    chest(b, 0, 7, 12, 'north', 'home'); b.set(0, 12, cz, 'spruce_fence'); b.set(0, 13, cz, 'gray_carpet'); b.set(-1, 12, cz, stairs('spruce', 'west')); b.set(1, 12, cz, stairs('spruce', 'east')); b.set(-4, 12, 12, 'bookshelf'); b.set(-3, 12, 12, 'bookshelf'); b.set(-4, 12, 11, 'cartography_table'); chest(b, 1, 12, 12, 'north', 'hall')
    for y in (5, 10, 16):
        b.set(0, y, 6, lamp('lantern', True)); b.set(0, y, 10, lamp('lantern', True))
    for x in (-3, 3):
        b.drape(x, 9, Z0 - 1, s.flag, 'north')
    b.person(-1, 1, 7, who(s, 'worker'), 'weaponsmith'); b.person(1, 1, 8, who(s, 'elder'))
    guard(b, s, -2, 1, 1); guard(b, s, 2, 1, 1); guard(b, s, 1, H + 1, 5) if False else None
    return joint(b)


SPECIAL = {'oakstead': ('The Windmill', windmill), 'timberfall': ('The Sawmill', sawmill), 'amberfield': ('The Harvest Barn', barn), 'petalbrook': ('The Petal Shrine', shrine), 'longhall': ('The Mead Hall', mead), 'frosthold': ('The Blue Domes', domes),
           'sunmarket': ('The Bazaar', bazaar), 'redgrass': ('The Old Baobab', baobab), 'claimstake': ('The Headframe', headframe), 'canopy': ('The Treehouse', treehouse), 'mirefoot': ('The Great Frog', frog), 'duskmere': ('The Violet Chapel', chapel),
           'palewatch': ('The Lamp House', lamphouse), 'capholm': ('The Tall Cap', bigcap), 'saltquay': ('The Lighthouse', lighthouse), 'driftmoor': ('The Moored Ship', moored), 'highcairn': ('The Watch Keep', keep)}
ALL_NAMED = [('special', lambda s, n: SPECIAL[s.id][1](s, n))] 
