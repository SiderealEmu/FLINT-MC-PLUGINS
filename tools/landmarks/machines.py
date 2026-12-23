"""Places where something moves: clockwork, wheels and mills that run on the Create plugin, and
airships that Skywright flies. Every one of them is whole without those plugins too, only that
it stands still then. The windmill's sails (medium.py) turn as well."""
import math

from kit import *
from small import HAY, OLD, PATH, STONE, TROD, seats, tent

BRICK = {'stone_bricks': 7, 'cracked_stone_bricks': 1, 'mossy_stone_bricks': 1, 'andesite': 1}
PLANK = {'spruce_planks': 5, 'dark_oak_planks': 1}


def shaft(w, a, b, plain=None):
    """A shaft from a to b, both ends included; without Create a rod of iron or a beam."""
    i = next((k for k in range(3) if a[k] != b[k]), 1)
    axis = 'xyz'[i]
    w.line(*a, *b, f'create:shaft[axis={axis}]', plain or CHAIN.replace('axis=y', 'axis=' + axis))


def one(w, x, y, z, name, plain, **props):
    w.put(x, y, z, st('create:' + name, **props), plain)


def gearbox(w, x, y, z, axis, plain='waxed_copper_block'):
    one(w, x, y, z, 'gearbox', plain, axis=axis)


def cog(w, x, y, z, big=False, axis='y'):
    one(w, x, y, z, 'large_cogwheel' if big else 'cogwheel', 'waxed_cut_copper' if big else 'waxed_exposed_cut_copper', axis=axis)


def mill(c, w, x, y, z, n, s, wall):
    """Water that falls past `n` wheels side by side along z, into a pool in the floor (at y).
    The water is on the side `s` (1 or -1) of the wheels, whose middle is at y + 3."""
    q, e = x + s, x + 2 * s
    for k in range(-1, n + 1):
        c.box(q, y - 1, z + k, q, y + 7, z + k, wall); c.box(x, y - 1, z + k, x, y, z + k, wall)
        c.box(e, y - 1, z + k, e, y + 7, z + k, wall)
    for k in range(n):
        c.box(q, y + 1, z + k, q, y + 5, z + k, 'water[level=8]'); c.set(q, y + 6, z + k, 'water[level=0]')
        c.set(q, y, z + k, 'water[level=0]'); c.set(x, y, z + k, 'water[level=0]')
        c.box(x, y + 1, z + k, x, y + 2, z + k, 'air'); c.box(x, y + 4, z + k, x, y + 7, z + k, wall)
        one(w, x, y + 3, z + k, 'water_wheel', 'stripped_dark_oak_log[axis=z]', axis='z')
    c.box(x - s, y - 1, z - 1, x - s, y, z + n, wall)


def clock_tower():
    c = Build('clock_tower')
    H = 42  # the middle of the dials
    c.box(-8, 0, -8, 8, 0, 8, BRICK)
    c.shell(-7, 0, -7, 7, 33, 7, BRICK, floor={'polished_andesite': 4, 'stone_bricks': 1})
    for x in (-7, 7):  # corners
        for z in (-7, 7):
            sx, sz = x // 7, z // 7
            c.box(x, 0, z, x + sx, 32, z + sz, 'polished_deepslate'); c.box(x + sx, 1, z + sz, x + 2 * sx, 7, z + 2 * sz, {'deepslate_bricks': 3, 'polished_deepslate': 1})
    for y in (10, 20):
        c.walls(-8, y, -8, 8, y, 8, 'polished_deepslate')
        for f, (dx, dz) in SIDES.items():
            for k in range(-6, 7):
                c.set(dx * 8 + dz * k, y + 1, dz * 8 + dx * k, slab('stone_brick'))
    for y in (4, 13, 23):  # tall windows
        for k in (-3, 3):
            for h in range(4):
                for p in ((k, 7), (k, -7), (7, k), (-7, k)):
                    c.set(p[0], y + h, p[1], 'light_gray_stained_glass_pane')
    # the room of the clock hangs over the shaft
    for k, r in ((31, 8), (32, 9)):
        c.walls(-r, k, -r, r, k, r, 'polished_deepslate')
    c.shell(-9, 33, -9, 9, 52, 9, BRICK, floor='spruce_planks', roof='dark_oak_planks')
    for x in (-9, 9):
        for z in (-9, 9):
            c.box(x, 33, z, x, 53, z, 'polished_deepslate'); c.box(x, 54, z, x, 57, z, 'deepslate_brick_wall'); c.set(x, 58, z, lamp())
    # four dials
    for f, (dx, dz) in SIDES.items():
        at = lambda u, v, d=9: (dx * d + dz * u, H + v, dz * d + dx * u)
        for u in range(-9, 10):
            for v in range(-9, 10):
                e = math.hypot(u, v)
                if e <= 7.4:
                    c.set(*at(u, v), 'white_stained_glass')
                elif e <= 8.6:
                    c.set(*at(u, v), 'waxed_cut_copper')
        for h in range(12):
            a = h * TAU / 12
            u, v = round(math.sin(a) * 6.6), round(math.cos(a) * 6.6)
            c.set(*at(u, v), 'gold_block' if h % 3 == 0 else 'polished_blackstone')
            if h % 3 == 0:
                c.set(*at(round(math.sin(a) * 5.6), round(math.cos(a) * 5.6)), 'gold_block')
        c.box(*at(-1, -10), *at(1, -10), 'polished_deepslate')
    # the roof
    c.walls(-10, 53, -10, 10, 53, 10, 'polished_deepslate')
    y = 54
    for r in (10, 9, 8, 8, 7, 7, 6, 6, 5, 5, 4, 4, 3, 3, 2, 2, 1, 1):
        if r < 8:
            c.box(-r, y, -r, r, y, r, 'air'); c.walls(-r, y, -r, r, y, r, {'waxed_oxidized_cut_copper': 5, 'waxed_weathered_cut_copper': 1})
        y += 1 if r < 8 else 0
    c.box(0, y, 0, 0, y + 3, 0, 'lightning_rod[facing=up,powered=false,waterlogged=false]'); top = y
    c.box(-8, 53, -8, 8, 53, 8, 'dark_oak_planks')
    # inside: a stair along the walls, up to the clock
    way = [(x, 6) for x in range(-1, -7, -1)] + [(-6, z) for z in range(5, -7, -1)] + [(x, -6) for x in range(-5, 7)] + [(6, z) for z in range(-5, 7)]
    y = 1
    for i, (x, z) in enumerate(way):
        if y == 34:
            break
        nx, nz = way[min(i + 1, len(way) - 1)]
        px, pz = way[i - 1] if i else (x + 1, z)
        corner = i and (nx - x, nz - z) != (x - px, z - pz)
        f = next((f for f, d in SIDES.items() if d == (x - px, z - pz)), 'west')
        c.box(x, y, z, x, y + 3, z, 'air')
        if corner or i == len(way) - 1:
            c.set(x, y - 1, z, 'spruce_planks')
        else:
            c.set(x, y, z, stairs('spruce', f)); c.set(x, y - 1, z, stairs('spruce', BACK[f], 'top')) if y > 1 else None
            y += 1
    assert y == 34, y
    for y in (12, 22, 31):
        for p in ((-3, 3), (3, 3)):
            c.set(p[0], y, p[1], lamp(hang=True)); c.box(p[0], y + 1, p[1], p[0], 32, p[1], CHAIN)
    # the works: water, a shaft up the middle, a gearbox for each pair of dials
    w = c.work('create', 0, 1, 0)
    mill(c, w, 2, 0, -2, 2, 1, BRICK)
    gearbox(w, 2, 3, -3, 'y'); shaft(w, (1, 3, -3), (1, 3, -3), CHAIN.replace('axis=y', 'axis=x')); w.parts[1, 3, -3] = 'create:shaft[axis=x]'; gearbox(w, 0, 3, -3, 'z')
    c.box(0, 0, -3, 0, 2, -3, 'polished_andesite'); c.box(2, 0, -3, 2, 2, -3, 'polished_andesite')
    shaft(w, (0, 4, -3), (0, H - 1, -3))
    cog(w, 0, 36, -3, True)
    for sx in (-1, 1):
        cog(w, sx, 36, -2); shaft(w, (sx, 37, -2), (sx, 38, -2)); cog(w, sx, 39, -2, True) if sx < 0 else None
    cog(w, 0, 15, -3, True); cog(w, 1, 15, -2); shaft(w, (1, 16, -2), (1, 17, -2)); c.set(1, 14, -2, 'spruce_fence')
    gearbox(w, 0, H, -3, 'x'); gearbox(w, 0, H, 0, 'y')
    shaft(w, (0, H, -2), (0, H, -1)); shaft(w, (0, H, -8), (0, H, -4)); shaft(w, (0, H, 1), (0, H, 8)); shaft(w, (1, H, 0), (8, H, 0)); shaft(w, (-8, H, 0), (-1, H, 0))
    for f, (dx, dz) in SIDES.items():
        one(w, dx * 9, H, dz * 9, 'clockwork_bearing', 'chiseled_copper', facing=f)
        hand = lambda u, v, d: (dx * d + dz * u, H + v, dz * d + dx * u)
        for v in range(-1, 6):
            c.set(*hand(0, v, 10), 'polished_blackstone')
        for u in (-1, 1):
            c.set(*hand(u, 3, 10), 'polished_blackstone'); c.set(*hand(u, 0, 10), 'polished_blackstone')
        for v in range(-2, 8):
            c.set(*hand(0, v, 11), 'black_concrete' if v else 'gold_block')
        w.glue(*hand(-1, -1, 10), *hand(1, 5, 10)); w.glue(*hand(0, -2, 11), *hand(0, 7, 11))
    # who winds it
    c.box(-1, 1, 7, 1, 4, 7, 'air'); c.box(-2, 0, 8, 2, 0, 12, PATH); c.box(-2, 1, 8, -2, 5, 8, 'polished_deepslate'); c.box(2, 1, 8, 2, 5, 8, 'polished_deepslate'); c.box(-2, 6, 8, 2, 6, 8, 'polished_deepslate')
    c.box(-1, 5, 7, 1, 5, 7, 'iron_bars'); c.drape(-3, 5, 8, 'yellow', 'south'); c.drape(3, 5, 8, 'yellow', 'south')
    for x in (-6, 6):
        for z in (-6, 4):
            c.set(x, 34, z, lamp()) if (x, z) != (6, 4) else None
    for p in ((-6, 45, -6), (6, 45, -6), (-6, 45, 6), (6, 45, 6)):
        c.box(p[0], 45, p[2], p[0], 51, p[2], CHAIN); c.set(p[0], 44, p[2], lamp(hang=True))
    c.set(-5, 34, 6, 'crafting_table'); c.set(-6, 34, 5, 'smithing_table'); c.bed(-3, 34, 7, 'west', 'yellow'); c.set(-7, 34, 7, 'bookshelf'); c.set(-7, 35, 7, 'bookshelf'); c.set(-7, 34, 6, 'bookshelf')
    c.chest(-6, 34, 1, 'clockwork', 'east'); w.gift(-6, 34, 1); c.chest(5, 1, -5, 'clockwork', 'west'); c.chest(-5, 1, 2, 'cabin', 'east', 'barrel')
    c.guard(-2, 1, 1, 'zombie', 'Bell Ringer', head='golden_helmet', chest='leather_chestplate', health=30); c.guard(3, 34, 3, 'skeleton', 'Night Watch', head='iron_helmet', hand='bow', health=30); c.guard(-3, 34, -5, 'zombie', 'Keeper of Hours', head='golden_helmet', chest='golden_chestplate', hand='golden_axe', health=50)
    c.vines(.008)
    place('clock_tower', 'Clock Tower', 'Four faces, one for each road. The town is gone, but somebody still winds the clock.', c, land(PLAINS, FOREST, TAIGA, MEADOW, SAVANNA, SNOW), 'land', 10, 'large', icon='clock')


def joined(c, z, cells, s):
    """Sets cells of an upright layer and whatever it takes for them to hang together by their
    sides, as glue wants it."""
    for (x, y) in cells:
        c.set(x, y, z, c.pick(s))


def spoke(x0, y0, dx, dy, n):
    """A line whose blocks touch with their sides."""
    out, last = [], None
    for k in range(int(n * 4) + 1):
        p = (x0 + round(dx * k / 4), y0 + round(dy * k / 4))
        if last and p[0] != last[0] and p[1] != last[1]:
            out.append((p[0], last[1]))
        if p != last:
            out.append(p)
        last = p
    return out


def fairground():
    c = Build('fairground')
    c.patch(25, {'grass_block[snowy=false]': 5, 'coarse_dirt': 3, 'dirt_path': 2}); c.clear(23, 14)
    X, Y, Z, R = -6, 15, -4, 11  # the big wheel
    # the engine house behind it
    c.shell(-15, 0, -13, -4, 11, -6, {'white_terracotta': 5, 'light_blue_terracotta': .5}, floor='spruce_planks'); c.gable(-15, -13, -4, -6, 12, 'spruce', 'white_terracotta', 'x'); c.box(-14, 1, -12, -5, 11, -7, 'air')
    for x in (-15, -4):
        for z in (-13, -6):
            c.box(x, 0, z, x, 11, z, 'dark_oak_log[axis=y]')
    c.box(-11, 4, -6, -8, 8, -6, 'glass_pane'); c.box(-4, 1, -10, -4, 3, -9, 'air'); c.set(-5, 10, -11, lamp(hang=True)); c.set(-5, 11, -11, 'spruce_planks')
    w = c.work('create', 0, 1, 0)
    mill(c, w, -11, 0, -9, 2, -1, STONE)
    gearbox(w, -11, 3, -10, 'y'); w.put(-10, 3, -10, 'create:shaft[axis=x]', CHAIN.replace('axis=y', 'axis=x')); gearbox(w, -9, 3, -10, 'z')
    c.box(-9, 1, -10, -9, 2, -10, 'spruce_fence'); c.box(-11, 1, -10, -11, 2, -10, 'stone_bricks')
    shaft(w, (-9, 4, -10), (-9, 4, -10)); cog(w, -9, 5, -10)
    cog(w, -8, 5, -9, True); shaft(w, (-8, 6, -9), (-8, 6, -9)); cog(w, -8, 7, -9)
    cog(w, -7, 7, -8, True); shaft(w, (-7, 8, -8), (-7, 8, -8)); cog(w, -7, 9, -8)
    cog(w, -6, 9, -7, True); shaft(w, (-6, 0, -7), (-6, 8, -7)); shaft(w, (-6, 10, -7), (-6, Y - 1, -7)); gearbox(w, X, Y, -7, 'x')
    shaft(w, (X, Y, -6), (X, Y, -6), CHAIN.replace('axis=y', 'axis=z')); w.parts[X, Y, -6] = 'create:shaft[axis=z]'
    one(w, X, Y, Z - 1, 'mechanical_bearing', 'chiseled_copper', facing='south')
    # the wheel: a rim, spokes, cabins
    for x in range(-R - 1, R + 2):
        for y in range(-R - 1, R + 2):
            if R - 1.6 < math.hypot(x, y) <= R:
                c.set(X + x, Y + y, Z, 'red_concrete' if int((math.atan2(y, x) + TAU) * 12 / TAU) % 2 else 'white_concrete')
    for k in range(8):
        a = k * TAU / 8 + .2
        joined(c, Z, spoke(X, Y, math.cos(a), math.sin(a), R - 1.4), 'dark_oak_planks')
        x, y = X + round(math.cos(a) * (R + .4)), Y + round(math.sin(a) * (R + .4))
        for dx, dy in ((0, 0), (1, 0), (0, 1), (1, 1), (-1, 0), (0, -1)):
            c.set(x + dx, y + dy, Z, ['yellow', 'light_blue', 'lime', 'pink'][k % 4] + '_wool')
    c.set(X, Y, Z, 'gold_block')
    w.glue(X - R - 3, Y - R - 2, Z, X + R + 3, Y + R + 3, Z)
    for e in (-1, 1):  # what carries it
        for z in (Z + 2, Z - 2) if False else (Z + 2,):
            c.line((X + e * 7, 1, z), (X, Y, z), 'dark_oak_log[axis=y]')
        c.set(X + e * 7, 0, Z + 2, 'stone_bricks')
    c.set(X, Y, Z + 1, 'dark_oak_log[axis=z]'); c.box(X - 1, 12, -6, X + 1, Y + 1, -6, 'spruce_planks'); w.put(X, Y, -6, 'create:shaft[axis=z]', CHAIN.replace('axis=y', 'axis=z')); c.box(X, 12, -7, X, 14, -7, 'air')
    shaft(w, (-6, 10, -7), (-6, Y - 1, -7)); gearbox(w, X, Y, -7, 'x')
    # the roundabout, driven from below
    A, B = 10, 7
    gearbox(w, -6, -1, -7, 'x', 'stone_bricks'); shaft(w, (-6, -1, -6), (-6, -1, B - 1), 'stone_bricks'); gearbox(w, -6, -1, B, 'y', 'stone_bricks')
    shaft(w, (-5, -1, B), (A - 1, -1, B), 'stone_bricks'); gearbox(w, A, -1, B, 'z', 'stone_bricks'); shaft(w, (A, 0, B), (A, 0, B), 'stone_bricks')
    c.disc(A, 0, B, 7.6, 'spruce_planks'); w.put(A, 0, B, 'create:shaft[axis=y]', 'spruce_planks')
    one(w, A, 1, B, 'mechanical_bearing', 'chiseled_copper', facing='up')
    c.disc(A, 1, B, 5.4, 'air'); c.set(A, 1, B, 'chiseled_copper')
    c.disc(A, 2, B, 5.6, 'birch_planks'); c.ring(A, 2, B, 5.6, 'red_concrete', 1); c.box(A, 3, B, A, 8, B, 'gold_block'); c.set(A, 9, B, 'gold_block')
    for x in range(-6, 7):
        for z in range(-6, 7):
            q = math.hypot(x, z)
            if q <= 6.4:
                c.set(A + x, 8 if q > 2.4 else 9, B + z, 'red_wool' if int((math.atan2(z, x) + TAU) * 8 / TAU) % 2 else 'white_wool')
            if 5.4 < q <= 6.4:
                c.set(A + x, 7, B + z, 'yellow_wool' if (x + z) % 2 else 'white_wool')
    for k in range(6):
        a = k * TAU / 6 + .3
        x, z = A + round(math.cos(a) * 4), B + round(math.sin(a) * 4)
        f = ('x', 'z')[abs(math.cos(a)) > .7]
        c.box(x, 3, z, x, 7, z, 'oak_fence'); c.set(x, 4, z, ['white', 'brown', 'black'][k % 3] + '_wool')
        n = (x + 1, z) if f == 'x' else (x, z + 1)
        c.set(n[0], 4, n[1], ['white', 'brown', 'black'][k % 3] + '_wool'); c.set(n[0], 5, n[1], ['white', 'brown', 'black'][k % 3] + '_wool')
    w.glue(A - 6, 2, B - 6, A + 6, 9, B + 6)
    # stalls, lights and what is left of the crowd
    for x, z, col in ((3, 17, 'red'), (-5, 17, 'light_blue'), (-16, 6, 'yellow')):
        c.box(x - 2, 1, z - 1, x + 2, 1, z - 1, 'spruce_planks'); c.box(x - 2, 1, z + 1, x + 2, 2, z + 1, 'spruce_planks')
        for u in (-2, 2):
            c.box(x + u, 1, z - 1, x + u, 3, z - 1, 'oak_fence'); c.box(x + u, 1, z + 1, x + u, 3, z + 1, 'oak_fence')
        for u in range(-2, 3):
            for v in (-1, 0, 1):
                c.set(x + u, 4, z + v, (col if u % 2 else 'white') + '_wool')
        c.set(x, 3, z, lamp(hang=True)); c.set(x + 1, 1, z, HAY)
    c.chest(4, 2, 17, 'fair', 'north') if False else c.chest(3, 1, 17, 'fair', 'north'); c.chest(-5, 1, 17, 'fair', 'north'); c.chest(-5, 1, -12, 'clockwork', 'west'); w.gift(-5, 1, -12)
    for k in range(10):
        a = k * TAU / 10 + .1
        x, z = round(math.cos(a) * 21.5), round(math.sin(a) * 21.5)
        c.set(x, 0, z, 'stone_bricks'); c.box(x, 1, z, x, 4, z, 'dark_oak_fence'); c.set(x, 5, z, lamp()); c.set(x, 3, z, 'dark_oak_fence')
    c.box(-3, 1, 22, -3, 6, 22, 'dark_oak_log[axis=y]'); c.box(3, 1, 22, 3, 6, 22, 'dark_oak_log[axis=y]'); c.box(-4, 7, 22, 4, 7, 22, 'red_concrete'); c.box(-2, 6, 22, 2, 6, 22, 'yellow_concrete'); c.set(-1, 5, 22, lamp(hang=True)); c.set(1, 5, 22, lamp(hang=True))
    c.guard(-10, 1, 9, 'zombie', 'Ticket Seller', head='golden_helmet', health=30); c.guard(4, 1, 13, 'zombie', 'Late Guest', head='leather_helmet'); c.guard(15, 1, -8, 'skeleton', 'Sharpshooter', head='leather_helmet', hand='bow'); c.guard(-1, 1, 3, 'zombie', 'Late Guest', head='chainmail_helmet', chest='leather_chestplate')
    place('fairground', 'Forgotten Fairground', 'The lights are on and the wheel is waiting. Nobody has bought a ticket for years.', c, land(PLAINS, SAVANNA, MEADOW, FOREST), 'land', 9, 'large', icon='firework_rocket')


def workshop():
    c = Build('workshop')
    c.roots(9, 6, STONE, shape='square')
    c.shell(-7, 0, -5, 7, 8, 5, PLANK, floor={'spruce_planks': 4, 'polished_andesite': 1})
    c.walls(-7, 0, -5, 7, 2, 5, STONE)
    for x in (-7, 7):
        for z in (-5, 5):
            c.box(x, 0, z, x, 8, z, 'stripped_dark_oak_log[axis=y]')
    c.gable(-7, -5, 7, 5, 9, 'dark_oak', 'spruce_planks', 'x'); c.box(-6, 1, -4, 6, 8, 4, 'air'); c.box(-6, 9, -3, 6, 10, 3, 'air')
    for x in (-4, 3):
        c.box(x, 3, 5, x + 1, 4, 5, 'glass_pane'); c.box(x, 3, -5, x + 1, 4, -5, 'glass_pane')
    c.gate(0, 1, 5, 'north', 'spruce'); c.box(-1, 0, 6, 1, 0, 9, PATH)
    c.box(5, 1, 3, 6, 13, 4, 'bricks'); c.box(5, 14, 3, 6, 14, 4, 'brick_wall'); c.furnace(5, 1, 2, 'north', 'blast_furnace', True); c.furnace(6, 1, 2, 'north')
    w = c.work('create', 0, 1, 0)
    mill(c, w, 5, 0, -3, 2, 1, STONE); c.box(6, 1, -4, 6, 7, -4, STONE)
    # the main shaft under the roof and what hangs from it
    gearbox(w, 5, 3, -4, 'y'); w.put(4, 3, -4, 'create:shaft[axis=x]', CHAIN.replace('axis=y', 'axis=x')); gearbox(w, 3, 3, -4, 'z')
    Z = -4
    c.box(3, 1, Z, 3, 2, Z, 'spruce_fence'); c.box(5, 1, Z, 5, 2, Z, 'stone_bricks')
    shaft(w, (3, 4, Z), (3, 4, Z)); gearbox(w, 3, 5, Z, 'z')
    beam = CHAIN.replace('axis=y', 'axis=x')
    shaft(w, (-1, 5, Z), (2, 5, Z), beam); one(w, -2, 5, Z, 'mechanical_press', 'waxed_copper_block', facing='east'); w.put(-3, 5, Z, 'create:shaft[axis=x]', beam)
    gearbox(w, -4, 5, Z, 'z'); shaft(w, (-7, 5, Z), (-5, 5, Z), beam); one(w, -8, 5, Z, 'flywheel', 'waxed_cut_copper', axis='x')
    w.put(-2, 3, Z, 'create:depot', 'polished_andesite'); c.box(-2, 1, Z, -2, 2, Z, 'polished_andesite')
    shaft(w, (-4, 3, Z), (-4, 4, Z)); cog(w, -4, 2, Z); w.put(-4, 2, Z + 1, 'create:millstone', 'smooth_stone'); c.set(-4, 1, Z + 1, 'polished_andesite'); c.set(-4, 1, Z, 'polished_andesite')
    cog(w, -4, 6, Z); w.put(-4, 6, Z + 1, 'create:mechanical_mixer', 'waxed_copper_block')
    c.set(-1, 1, 3, 'crafting_table'); c.set(-2, 1, 3, 'smithing_table'); c.set(-6, 1, 3, 'anvil[facing=west]'); c.set(2, 1, 3, 'fletching_table'); c.box(-6, 1, -2, -6, 1, 1, slab('spruce', 'top')); c.set(-6, 2, 0, candle(2)); c.set(-6, 2, -1, 'waxed_copper_grate[waterlogged=false]')
    c.chest(-6, 1, 2, 'clockwork', 'east'); w.gift(-6, 1, 2); c.chest(3, 1, 3, 'cabin', 'north', 'barrel'); c.set(-6, 1, -3, 'barrel[facing=up,open=false]')
    c.box(-6, 8, 1, 6, 8, 1, 'stripped_dark_oak_log[axis=x]'); c.set(1, 7, 1, lamp(hang=True)); c.set(-4, 7, 1, lamp(hang=True))
    for q in ((9, 3), (9, 2), (-9, 4)):
        c.set(q[0], 1, q[1], c.r.choice(['spruce_log[axis=x]', 'waxed_copper_block', HAY]))
    c.mob(1, 1, 0, 'villager', VillagerData={'type': 'minecraft:plains', 'profession': 'minecraft:toolsmith', 'level': 3}); c.mob(-10, 1, -1, 'cat')
    place('workshop', "Tinker's Workshop", 'Everything in it is half finished, except the part that makes the noise.', c, land(PLAINS, FOREST, TAIGA, MEADOW, SAVANNA), 'land', 11, 'medium', icon='crafting_table')


# ---- airships

def balloon(c, x, y, z, half, r, cloth, squash=1.0, hole=0):
    """A bag of cloth round (x, y, z), pointed at both ends, long along z; no gaps by the
    sides of its blocks. Gives its cells."""
    def inside(p):
        t = (p[2] - z) / (half + .5)
        if abs(t) >= 1:
            return False
        q = r * math.sqrt(1 - abs(t) ** 2.4)
        return math.hypot(p[0] - x, (p[1] - y) / squash) <= q
    n = int(r * max(1, squash)) + 1
    skin = {}
    for a in range(-n, n + 1):
        for b in range(-n, n + 1):
            for d in range(-half, half + 1):
                p = (x + a, y + b, z + d)
                if inside(p) and not all(inside((p[0] + i, p[1] + j, p[2] + k)) for i, j, k in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))):
                    skin[p] = cloth(a, b, d)
    sewn(skin, inside, lambda p: cloth(p[0] - x, p[1] - y, p[2] - z))
    low = min(p[1] for p in skin if p[0] == x and abs(p[2] - z) <= hole)
    for d in range(-hole, hole + 1):
        for k in range(3):
            skin.pop((x, low + k, z + d), None)
    # Crumbs that hung on what the hole took away.
    whole = bag_of(skin, (x, max(p[1] for p in skin if p[0] == x and p[2] == z), z))
    assert len(skin) - len(whole) < 8
    skin = {p: b for p, b in skin.items() if p in whole}
    for p, s in skin.items():
        c.set(*p, s)
    return skin, low


NEXT = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))


def sewn(skin, inside, cloth):
    """Where a round bag's blocks meet only at their edges, a few more inside it, so that all
    of it hangs together by its sides."""
    near = lambda p: [(p[0] + i, p[1] + j, p[2] + k) for i, j, k in NEXT]
    part = {}
    def spread(p, n):
        line = [p]
        part[p] = n
        while line:
            for q in near(line.pop()):
                if q in skin and part.get(q) != n:
                    part[q] = n
                    line.append(q)
    for n, p in enumerate(sorted(skin)):
        if p not in part:
            spread(p, n)
    for p in sorted({q for p in skin for q in near(p) if q not in skin and inside(q)}):
        if len({part[q] for q in near(p) if q in part}) > 1:
            skin[p] = cloth(p)
            spread(p, part[next(q for q in near(p) if q in part)])
    assert len(set(part.values())) == 1, 'the bag falls apart'


def bag_of(skin, p):
    seen, line = {p}, [p]
    while line:
        q = line.pop()
        for d in NEXT:
            n = (q[0] + d[0], q[1] + d[1], q[2] + d[2])
            if n in skin and n not in seen:
                seen.add(n)
                line.append(n)
    return seen


def hull(c, at):
    """What hangs together at a place by its sides: what Skywright will take along."""
    seen, line = {at}, [at]
    while line:
        p = line.pop()
        for d in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)):
            q = tuple(p[i] + d[i] for i in range(3))
            if q not in seen and c.b.get(q, 'air') != 'air' and q[1] > 0:
                seen.add(q)
                line.append(q)
    return seen


def room(ship, down=0, up=0, low=-99):
    """The box a ship fills, and so far below and above it."""
    lo, hi = [min(p[i] for p in ship) - 1 for i in range(3)], [max(p[i] for p in ship) + 1 for i in range(3)]
    return (lo[0], max(low, lo[1] - down), lo[2]), (hi[0], hi[1] + up, hi[2])


def airship(c, w, x, y, z, half, r, cloth, table='airship'):
    """A blimp whose deck is at y, her nose to the north, at home at x z. Gives her helm."""
    sw = lambda name, X, Y, Z, plain, **k: w.put(X, Y, Z, st('skywright:' + name, **k), plain)
    c.box(x - 2, y, z - 6, x + 2, y, z + 6, 'spruce_planks'); c.box(x - 1, y - 1, z - 5, x + 1, y - 1, z + 5, 'dark_oak_planks'); c.box(x, y - 2, z - 3, x, y - 2, z + 3, 'stripped_dark_oak_log[axis=z]')
    c.box(x - 1, y, z - 7, x + 1, y, z - 7, 'spruce_planks')
    c.walls(x - 2, y + 1, z - 6, x + 2, y + 1, z + 6, 'dark_oak_fence')
    for e in (-2, 2):  # ways aboard
        c.set(x + e, y + 1, z, f'dark_oak_fence_gate[facing={"east" if e > 0 else "west"},in_wall=false,open=false,powered=false]')
    # the cabin with the engine, aft
    c.box(x - 2, y + 1, z + 3, x + 2, y + 3, z + 6, PLANK); c.box(x - 1, y + 1, z + 4, x + 1, y + 3, z + 5, 'air'); c.box(x - 2, y + 4, z + 3, x + 2, y + 4, z + 6, slab('dark_oak'))
    for e in (-2, 2):  # where the rigging holds the roof
        c.set(x + e, y + 4, z + 6, 'dark_oak_planks')
    c.box(x, y + 1, z + 3, x, y + 2, z + 3, 'air')
    for e in (-2, 2):
        c.box(x + e, y + 2, z + 4, x + e, y + 2, z + 5, 'yellow_stained_glass')
    c.chest(x + 1, y + 1, z + 5, table, 'north'); sw('clatter_engine', x - 1, y + 1, z + 5, 'waxed_copper_block')
    # airscrews on booms, fins on the bag
    for e in (-1, 1):
        c.set(x + e * 3, y, z + 5, 'spruce_planks'); c.set(x + e * 3, y + 1, z + 5, 'spruce_planks'); sw('airscrew', x + e * 3, y + 1, z + 6, 'waxed_cut_copper', facing='south')
        sw('bench', x + e, y + 1, z + 2, stairs('spruce', 'south'))
    sw('helm', x, y + 1, z - 5, 'loom[facing=south]', facing='south')
    c.set(x, y + 1, z - 7, 'dark_oak_fence'); c.set(x, y + 2, z - 7, lamp())
    cy = y + 7 + math.ceil(r) - 1
    skin, low = balloon(c, x, cy, z, half, r, cloth, hole=2)
    for d in range(-2, 3):
        sw('ember_box', x, low - 2, z + d, 'shroomlight')
        for e in (-1, 1):
            if d % 2 == 0:
                c.box(x + e, low - 2, z + d, x + e, low - 1, z + d, 'dark_oak_fence')
                while (x + e, low, z + d) not in skin and c.b.get((x + e, low, z + d)) is None:
                    c.set(x + e, low, z + d, 'dark_oak_fence')
    for dx in (-2, 2):
        for dz in (-6, -2, 2, 6):
            Y = y + (2 if dz < 3 else 5)
            while (x + dx, Y, z + dz) not in skin:
                c.set(x + dx, Y, z + dz, CHAIN)
                Y += 1
                assert Y < y + 20, 'the rigging finds no bag'
    for e in (-1, 1):
        q = round(r * .62)
        for k in range(5):
            for v in range(2 + k // 2):
                c.set(x + e * (q + v), cy, z + half - 6 + k, cloth(9, 0, 0)) if (x + e * (q + v), cy, z + half - 6 + k) not in skin else None
                p = (x, cy + e * (q + v), z + half - 6 + k)
                c.set(*p, cloth(9, 0, 0)) if p not in skin else None
        sw('fin', x + e * (q + 3), cy, z + half - 2, cloth(9, 0, 0)); sw('fin', x, cy + e * (q + 3), z + half - 2, cloth(9, 0, 0))
    helm = (x, y + 1, z - 5)
    ship = hull(c, helm)
    lost = [p for p in skin if p not in ship]
    assert not lost and len(ship) <= 1100, (len(lost), len(ship))
    print('airship of', len(ship), 'blocks')
    return helm, ship


def around(helm, r, side=-1, n=16, up=0):
    """A round that leaves north from the pier and comes back from the south."""
    x, y, z = [v + .5 for v in helm]
    return [(x + side * r - side * r * math.cos(k * TAU / n), y + up, z - r * math.sin(k * TAU / n), 0) for k in range(1, n)]


def bands(a, b):
    """Cloth in stripes from nose to tail."""
    def cloth(x, y, z):
        return f'{a}_wool' if x == 9 or int((math.atan2(y, x) + TAU + .2) * 12 / TAU) % 2 else f'{b}_wool'
    return cloth


def hoops(a, b, n=5):
    def cloth(x, y, z):
        return f'{a}_wool' if x == 9 or z % n == 0 or abs(z) > 15 else f'{b}_wool'
    return cloth


def mast():
    c = Build('airship_mast')
    D = 30  # the deck of the ship, and the platform
    c.patch(12, TROD); c.disc(0, 0, 0, 6.4, STONE)
    c.shell(-4, 0, -4, 4, 6, 4, BRICK, floor='spruce_planks', roof='spruce_planks'); c.box(0, 1, 4, 0, 2, 4, 'air'); c.gate(0, 1, 4, 'north', 'spruce'); c.walls(-5, 6, -5, 5, 6, 5, slab('dark_oak', 'top'))
    for f, (dx, dz) in SIDES.items():
        if f != 'south':
            c.box(dx * 4 - dz, 2, dz * 4 - dx, dx * 4 + dz, 3, dz * 4 + dx, 'glass_pane')
    # a frame of iron and beams, narrower towards the top
    for y in range(7, D):
        r = 3 if y < 16 else 2
        for x in (-r, r):
            for z in (-r, r):
                c.set(x, y, z, 'stripped_dark_oak_log[axis=y]')
        if y % 6 == 0 or y == 15:
            c.walls(-r, y, -r, r, y, r, 'stripped_spruce_log[axis=x]')
    for y in range(1, D + 1):
        c.set(0, y, 0, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, -1, 'stripped_spruce_log[axis=y]')
    c.box(-4, D, -4, 4, D, 4, 'spruce_planks'); c.set(0, D, 0, 'ladder[facing=south,waterlogged=false]'); c.set(0, D, -1, 'stripped_spruce_log[axis=y]'); c.walls(-4, D + 1, -4, 4, D + 1, 4, 'dark_oak_fence')
    c.walls(-3, D - 1, -3, 3, D - 1, 3, 'dark_oak_planks')
    # the gangway
    S = 12
    c.box(4, D, -1, S - 4, D, 1, 'spruce_planks'); c.box(4, D + 1, 0, 4, D + 1, 0, 'air'); c.box(5, D + 1, -1, S - 4, D + 1, -1, 'dark_oak_fence'); c.box(5, D + 1, 1, S - 4, D + 1, 1, 'dark_oak_fence'); c.box(4, D - 1, 0, S - 5, D - 1, 0, 'stripped_dark_oak_log[axis=x]')
    c.box(S - 4, D - 1, -1, S - 3, D - 1, 1, 'spruce_planks')  # a step down before the ship: at one height the two would be one
    for e in (-1, 1):
        c.set(S - 4, D + 2, e, lamp())
    for x, z in ((-4, -4), (-4, 4)):
        c.box(x, D + 1, z, x, D + 4, z, 'dark_oak_fence'); c.set(x, D + 5, z, lamp())
    c.box(-4, D + 1, 0, -4, D + 9, 0, 'stripped_dark_oak_log[axis=y]'); c.flag(-4, D + 10, 0, 'orange', 4)
    w = c.work('skywright', 0, 1, 1)
    helm, ship = airship(c, w, S, D, 0, 17, 5.1, hoops('orange', 'white'))
    home = [v + .5 for v in helm]
    w.sail(helm, 'The Morning Post', [(*home, 900)] + around(helm, 46), room(ship))
    # the harbour master's things
    c.chest(3, 1, -3, 'airship', 'west'); c.chest(-3, D + 1, -3, 'airship', 'south', 'barrel'); c.set(-3, 1, -3, 'cartography_table'); c.bed(-3, 1, 1, 'south', 'orange'); c.set(3, 1, 2, 'barrel[facing=up,open=false]'); c.set(3, 1, 3, HAY); c.set(2, 5, 2, lamp(hang=True)); c.set(-2, 5, -2, lamp(hang=True)); c.furnace(3, 1, 0, 'west')
    c.set(3, D + 1, 3, 'barrel[facing=up,open=false]'); c.set(2, D + 1, 3, 'spruce_planks'); c.set(3, D + 2, 3, lamp())
    c.mob(1, 1, 2, 'villager', VillagerData={'type': 'minecraft:plains', 'profession': 'minecraft:cartographer', 'level': 3}); c.mob(2, D + 1, 1, 'villager')
    place('airship_mast', 'Airship Mast', 'The mail comes by air here. She never stays long, but she always comes back.', c, land(PLAINS, SAVANNA, MEADOW, DESERT, TAIGA, SNOW), 'land', 11, 'large', icon='orange_wool')


def wandering():
    c = Build('wandering_blimp')
    Y = 44
    # where she comes down
    c.patch(9, {'grass_block[snowy=false]': 4, 'coarse_dirt': 2, 'gravel': 1})
    for k in range(8):
        a = k * TAU / 8 + .2
        x, z = round(math.cos(a) * 11), round(math.sin(a) * 14)
        c.set(x, 0, z, 'stone_bricks'); c.set(x, 1, z, lamp())
    c.box(-12, 1, -3, -12, 6, -3, 'dark_oak_fence'); c.box(-11, 6, -3, -9, 6, -3, 'red_wool'); c.box(-11, 5, -3, -11, 5, -3, 'white_wool'); c.set(-12, 0, -3, 'stone_bricks')
    # steps to her deck, which lies four blocks up when she is down
    for k in range(4):
        c.box(8 - k, k + 1, -1, 8 - k, k + 1, 1, stairs('spruce', 'west')); c.box(8 - k, 1, -1, 8 - k, k, 1, 'spruce_planks') if k else None
    c.box(4, 4, -1, 4, 4, 1, 'spruce_planks'); c.box(4, 1, -1, 4, 3, -1, 'dark_oak_fence'); c.box(4, 1, 1, 4, 3, 1, 'dark_oak_fence')
    for z in (-2, 2):
        c.box(5, 1, z, 5, 5, z, 'dark_oak_fence'); c.set(5, 6, z, lamp())
    c.box(-11, 1, 6, -9, 1, 6, 'spruce_planks'); c.chest(-12, 1, 6, 'camp', 'south', 'barrel')
    w = c.work('skywright', 0, 1, 0)
    helm, ship = airship(c, w, 0, Y, 0, 17, 5.1, bands('red', 'white'))
    # a rope down to the field, while nobody flies her
    rope(c, w, 3, Y, 0)
    home = [v + .5 for v in helm]
    # She rises, goes round, and comes down to let people on.
    w.sail(helm, 'The Idle Duchess', [(home[0], home[1] - Y + 4, home[2], 900)] + around(helm, 70, 1, 20), room([(x, y - Y + 4, z) for x, y, z in ship], low=3))

    place('wandering_blimp', 'Wandering Blimp', 'She goes round and round. Nobody has told her that she may stop.', c, land(PLAINS, SAVANNA, MEADOW, DESERT, SNOW), 'land', 10, 'large', icon='red_wool')


def rope(c, w, x, y, z, y1=2):
    """Down past the end of a plank at deck height, from a beam over it."""
    c.box(x, y, z - 1, x, y, z + 1, 'spruce_planks')
    for e in (-1, 1):
        w.put(x, y + 1, z + e, 'minecraft:air', 'dark_oak_fence'); w.put(x, y + 2, z + e, 'minecraft:air', 'dark_oak_fence'); w.put(x, y + 3, z + e, 'minecraft:air', 'dark_oak_fence')
    for a, b in ((0, -1), (0, 0), (0, 1), (1, 0)):
        w.put(x + a, y + 4, z + b, 'minecraft:air', 'dark_oak_planks')
    x += 1
    for k in range(y + 3, y1, -1):
        w.put(x, k, z, 'minecraft:air', f'cave_vines_plant[berries={str(k % 5 == 0).lower()}]')
    w.put(x, y1, z, 'minecraft:air', 'cave_vines[age=25,berries=true]')


def balloonist():
    out = []
    c = Build('balloon_camp')
    c.patch(11, TROD); c.clear(9, 15)
    tent(c, -8, -2, 'light_blue'); c.set(-4, 0, 4, 'cobblestone'); c.set(-4, 1, 4, fire()); c.chest(-7, 1, 5, 'airship', 'east'); c.set(-8, 1, 5, 'crafting_table'); c.set(-7, 1, 6, 'barrel[facing=up,open=false]'); c.set(-6, 1, 3, 'stripped_spruce_log[axis=z]'); c.set(-6, 1, 4, 'stripped_spruce_log[axis=z]')
    w = c.work('skywright', 0, 1, -7)
    X, Z = 3, 0
    sw = lambda name, x, y, z, plain, **k: w.put(X + x, y, Z + z, st('skywright:' + name, **k), plain)
    c.box(X - 1, 1, Z - 1, X + 1, 1, Z + 1, 'birch_planks'); c.box(X - 2, 1, Z - 1, X + 2, 1, Z + 1, 'birch_planks'); c.box(X - 1, 1, Z - 2, X + 1, 1, Z + 2, 'birch_planks')
    for x in range(-2, 3):
        for z in range(-2, 3):
            if max(abs(x), abs(z)) == 2 and min(abs(x), abs(z)) < 2:
                c.set(X + x, 2, Z + z, 'birch_fence')
    c.set(X - 2, 2, Z, 'air')
    sw('helm', 0, 2, -1, 'loom[facing=south]', facing='south'); sw('bench', 1, 2, 1, stairs('birch', 'south')); c.set(X - 1, 2, Z + 1, 'barrel[facing=up,open=false]')
    cloth = lambda a, b, d: ['yellow_wool', 'light_blue_wool', 'white_wool'][int((math.atan2(d, a) + TAU) * 12 / TAU) % 3] if b < 4 else 'light_blue_wool'
    bag = {}
    ins = lambda a, b, d: (lambda q: math.hypot(a, d) <= q)(4.5 * math.sqrt(max(0, 1 - ((b - 1) / 5.2) ** 2)) if b >= 1 else 4.5 - (1 - b) * .8) and b >= -3
    for a in range(-5, 6):
        for b in range(-3, 8):
            for d in range(-5, 6):
                if ins(a, b, d) and not all(ins(a + i, b + j, d + k) for i, j, k in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))):
                    if not (b == -3 and abs(a) + abs(d) == 0):
                        bag[X + a, 10 + b, Z + d] = cloth(a, b, d)
    hole = (X, 7, Z)
    sewn(bag, lambda p: p != hole and ins(p[0] - X, p[1] - 10, p[2] - Z), lambda p: cloth(p[0] - X, p[1] - 10, p[2] - Z))
    for p, s in bag.items():
        c.set(*p, s)
    for x in (-1, 1):
        for z in (-2, 2):
            y = 3
            while (X + x, y, Z + z) not in bag:
                c.set(X + x, y, Z + z, 'birch_fence'); y += 1
                assert y < 14
    c.box(X - 1, 5, Z - 2, X + 1, 5, Z - 2, 'birch_fence'); c.box(X - 1, 5, Z + 2, X + 1, 5, Z + 2, 'birch_fence'); c.box(X, 5, Z - 1, X, 5, Z + 1, CHAIN.replace('axis=y', 'axis=z')); sw('ember_box', 0, 5, 0, 'shroomlight')
    c.set(X, 1, Z + 3, 'birch_planks'); sw('clatter_engine', 0, 2, 3, 'waxed_copper_block'); sw('airscrew', 0, 3, 3, 'waxed_cut_copper', facing='south')
    helm = (X, 2, Z - 1)
    ship = hull(c, helm)
    assert all(p in ship for p in bag) and len(ship) < 400, (len(ship), len(bag), sum(p not in ship for p in bag))
    print('balloon of', len(ship), 'blocks')
    home = [v + .5 for v in helm]
    w.sail(helm, 'Wind and Weather', [(*home, 900), (home[0], home[1] + 40, home[2], 0)] + around(helm, 26, 1, 12, 40) + [(home[0], home[1] + 40, home[2], 40)], room(ship, up=14, low=2))
    c.mob(-3, 1, 1, 'villager', VillagerData={'type': 'minecraft:plains', 'profession': 'minecraft:cartographer', 'level': 2})
    place('balloon_camp', "Balloonist's Camp", 'The balloon goes up, looks around and comes back down. So does the balloonist.', c, land(PLAINS, SAVANNA, MEADOW, DESERT, SNOW), 'wayside', 9, 'small', icon='light_blue_wool')


def build():
    clock_tower(); fairground(); workshop(); mast(); wandering(); balloonist()
