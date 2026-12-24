"""The colossal ones. Each has a boss that wakes when its seal is touched."""
import math

from kit import *
from medium import BRICK, DARKB, battlement
from small import OLD, PATH, STONE, TROD


def colossus():
    """A stone giant, sat down long ago with one hand on its knee. A stair in its leg leads up
    to the hall where its heart was, and on to the eyes."""
    c = Build('colossus')
    # Not mostly raw stone: the land puts springs of lava into that.
    s = {'stone': 4, 'polished_andesite': 4, 'cobblestone': 4, 'polished_tuff': 2, 'mossy_cobblestone': 1}
    joint = {'chiseled_tuff_bricks': 1, 'polished_tuff': 3}

    def limb(a, b, r0, r1, m=s):
        n = int(math.dist(a, b)) + 1
        for i in range(n + 1):
            t = i / n
            r = r0 + (r1 - r0) * t
            p = [a[k] + (b[k] - a[k]) * t for k in range(3)]
            q = int(r) + 1
            for x in range(-q, q + 1):
                for y in range(-q, q + 1):
                    for z in range(-q, q + 1):
                        d = (abs(x) ** 3 + abs(y) ** 3 + abs(z) ** 3) ** (1 / 3)
                        if d <= r:
                            k = (round(p[0]) + x, round(p[1]) + y, round(p[2]) + z)
                            if k not in c.b and k[1] >= -12:
                                c.b[k] = c.pick(m)
    # seat, hips, torso, shoulders: rounded blocks, wider at the shoulders
    c.roots(22, 10, s, shape='square')
    for y in range(-2, 9):
        c.box(-19, y, -22, 19, y, -2, s)
    def slab_(y, w, d0, d1):
        for x in range(-w, w + 1):
            for z in range(d0, d1 + 1):
                if abs(x) == w and z in (d0, d1):
                    continue
                c.set(x, y, z, c.pick(s))
    for y in range(9, 52):
        t = (y - 9) / 42
        w = round(15 + 6 * math.sin(t * 2.2) - (3 if y > 48 else 0))
        lean = round(t * t * 5)
        slab_(y, w, -21 + lean, 1 + lean + (2 if 26 < y < 46 else 0))
    for e in (-1, 1):  # legs: thighs forward, shins down
        limb((e * 11, 6, -4), (e * 12, 13, 22), 7.5, 7, s); limb((e * 12, 12, 23), (e * 12, -6, 25), 6.6, 6, s)
        c.box(e * 12 - 6, -6, 20, e * 12 + 6, 3, 36, s); c.box(e * 12 - 7, 10, 28, e * 12 + 7, 16, 30, joint)
    limb((25, 45, -6), (31, 28, 2), 6.4, 5.5); limb((31, 28, 2), (14, 20, 24), 5, 4.6); limb((12, 21, 24), (8, 20, 30), 5, 3.6)
    limb((-25, 45, -6), (-33, 24, -4), 6.4, 5.5); limb((-33, 24, -4), (-32, 2, 10), 5, 4.6); limb((-32, 1, 11), (-31, -2, 18), 5.4, 4)
    for e in (-1, 1):
        c.blob(e * 23, 48, -6, 8, 6, 8, joint, .1)
    # neck and head, bowed a little
    c.box(-6, 51, -8, 6, 56, 4, s)
    for y in range(55, 78):
        t = (y - 55) / 22
        w = round(9 + 2 * math.sin(t * 3) - (2 if t < .12 or t > .9 else 0))
        c.box(-w, y, -9, w, y, 9, s)
    c.box(-10, 69, 10, 10, 71, 11, joint); c.box(-2, 62, 10, 2, 70, 12, s); c.box(-6, 57, 10, 6, 59, 10, s)
    for e in (-1, 1):
        c.box(e * 4, 65, 9, e * 7, 68, 10, 'air'); c.box(e * 4, 65, 8, e * 7, 68, 8, 'orange_stained_glass'); c.box(e * 11, 62, -3, e * 13, 70, 3, joint)
    c.box(-11, 76, -10, 11, 79, 10, joint); c.box(-9, 80, -8, 9, 80, 8, s)
    for k in range(7):
        a = k / 7 * TAU
        c.box(round(math.cos(a) * 9), 80, round(math.sin(a) * 8), round(math.cos(a) * 9), 84 + k % 3, round(math.sin(a) * 8), joint)
    # inside: a door in the left shin, up the leg, hall of the heart
    c.box(11, 1, 28, 13, 4, 37, 'air'); c.box(8, 1, 20, 16, 6, 28, 'air'); c.box(8, 0, 20, 16, 0, 36, 'polished_tuff')
    for k in range(11):
        c.box(9, 1 + k, 19 - k * 2, 15, 6 + k, 20 - k * 2, 'air'); c.box(9, 1 + k - 1, 19 - k * 2, 15, 1 + k - 1, 20 - k * 2, 'polished_tuff')
        c.box(9, k, 20 - k * 2, 15, k, 20 - k * 2, stairs('polished_tuff', 'north')) if k else None
    c.shell(-14, 10, -19, 15, 19, -2, 'polished_tuff', floor='polished_tuff'); c.box(9, 11, -2, 15, 16, -1, 'air')
    c.steps(-11, 11, -4, 'north', 12, 'polished_tuff', 1, 'polished_tuff')
    # the hall
    c.shell(-15, 23, -17, 15, 45, 4, joint, floor={'polished_tuff': 4, 'chiseled_tuff': 1}, roof=joint)
    c.box(-12, 19, -16, -10, 26, -10, 'air'); c.steps(-11, 11, -4, 'north', 13, 'polished_tuff', 1, 'polished_tuff')
    for k in range(5):  # the shaft comes out behind the wall of the hall
        c.box(-12, 20 + k, -16, -10, 27, -14 - 0, 'air')
    c.steps(-11, 11, -4, 'north', 13, 'polished_tuff', 1, 'polished_tuff')
    c.box(-9, 24, -14, -9, 24, -9, 'polished_tuff_wall'); c.box(-13, 24, -9, -10, 24, -9, 'polished_tuff_wall'); c.box(-13, 24, -14, -13, 24, -10, 'polished_tuff_wall')
    for x in (-10, 0, 10):
        for z in (-13, 0):
            if (x, z) != (-10, -13):
                c.box(x, 24, z, x, 44, z, 'polished_tuff'); c.set(x, 30, z, 'ochre_froglight[axis=y]')
    c.blob(0, 38, -6, 4, 5, 4, {'redstone_block': 2, 'magma_block': 2, 'shroomlight': 1}, .2)
    for x, z in ((2, -6), (0, -3), (-2, -8)):  # it hangs from the ceiling
        y = 44
        c.set(x, 45, z, 'polished_tuff')
        while c.get(x, y, z) == 'air':
            c.set(x, y, z, CHAIN); y -= 1
    c.seal(0, 24, -6, 'chiseled_tuff_bricks')
    c.chest(13, 24, 2, 'colossus', 'north'); c.chest(-13, 24, 2, 'colossus', 'north'); c.chest(12, 11, -17, 'tower', 'south')
    for y in range(24, 46):  # to the head
        c.set(0, y, -17, 'polished_tuff')
    c.box(0, 45, -16, 0, 50, -16, 'polished_tuff')
    for y in range(45, 63):
        c.set(0, y, -7, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, -8, 'polished_tuff'); c.set(0, y, -6, 'air')
    c.box(0, 46, -15, 0, 48, -7, 'air'); c.box(0, 45, -15, 0, 45, -15, 'ladder[facing=south,waterlogged=false]'); c.box(0, 46, -15, 0, 47, -15, 'air')
    for y in range(24, 47):
        c.set(0, y, -15, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, -16, 'polished_tuff')
    c.box(0, 47, -15, 0, 48, -6, 'air'); c.box(0, 46, -14, 0, 46, -8, 'polished_tuff')
    for y in range(46, 62):
        c.set(0, y, -7, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, -6, 'air' if y > 46 else 'polished_tuff')
    for y in (47, 48):  # the way in comes from behind, so these hang on the side
        c.set(-1, y, -7, 'polished_tuff'); c.set(0, y, -7, 'ladder[facing=east,waterlogged=false]')
    c.box(-8, 61, -7, 8, 73, 7, 'air'); c.box(-8, 61, -7, 8, 61, 7, 'polished_tuff'); c.set(0, 61, -7, 'ladder[facing=south,waterlogged=false]')
    c.chest(-7, 62, -6, 'colossus_treasure', 'east'); c.set(0, 72, 0, lamp(hang=True)); c.set(0, 73, 0, 'polished_tuff')
    c.guard(11, 11, -10, 'skeleton', 'Stone Pilgrim', head='chainmail_helmet', hand='bow'); c.guard(0, 11, -10, 'zombie', 'Stone Pilgrim', head='chainmail_helmet', hand='stone_axe', health=30); c.guard(-5, 11, -14, 'zombie', 'Stone Pilgrim', head='chainmail_helmet', hand='stone_pickaxe', health=30); c.guard(3, 62, 0, 'skeleton', 'Stone Pilgrim', hand='bow')
    c.moss(.10, {'stone': 'moss_block', 'polished_andesite': 'mossy_cobblestone'}); c.vines(.012)
    for x in range(-20, 21):  # grass on the lap, the shoulders and the head
        for z in range(-20, 20):
            top = max((y for y in range(8, 82) if (x, y, z) in c.b and c.b[(x, y, z)] != 'air'), default=None)
            if top and c.r.random() < .3 and '[' not in c.b[(x, top, z)] and top != 23:
                c.set(x, top, z, 'grass_block[snowy=false]')
    place('sitting_colossus', 'Sitting Colossus', 'A stone giant that sat down to rest. There is a door in its foot, and its heart is still beating.', c, land(PLAINS, SAVANNA, MEADOW, HILLS, TAIGA), 'land', 5, 'colossal', boss='stonewarden', icon='chiseled_tuff')


def monolith():
    """A black slab as high as a mountain, with nine floors in it."""
    c = Build('monolith')
    W, D, H = 19, 12, 128
    s = {'polished_blackstone': 5, 'blackstone': 2, 'polished_deepslate': 3, 'deepslate_tiles': 2}
    c.box(-W, -14, -D, W, 0, D, s) if False else None
    for y in range(-16, H + 1):
        c.walls(-W, y, -D, W, y, D, s); c.walls(-W + 1, y, -D + 1, W - 1, y, D - 1, 'obsidian' if y % 14 == 0 else 'polished_blackstone')
    c.box(-W, H, -D, W, H, D, s)
    r = c.r
    for z, f in ((-D, 0), (D, 0)):  # writing in light, on the two broad faces
        for k in range(26):
            x, y = r.randint(-W + 3, W - 3), r.randint(6, H - 8)
            for _ in range(r.randint(4, 14)):
                c.set(x, y, z, r.choice(['crying_obsidian', 'crying_obsidian', 'sea_lantern', 'purpur_block']))
                if r.random() < .5: y += r.choice((-1, 1))
                else: x += r.choice((-1, 1))
                x, y = max(-W + 2, min(W - 2, x)), max(4, min(H - 4, y))
    floors = list(range(0, 99, 14))
    for i, y in enumerate(floors):
        c.box(-W + 2, y, -D + 2, W - 2, y, D - 2, {'polished_deepslate': 3, 'deepslate_tiles': 2, 'purpur_block': 1} if i % 2 else {'polished_blackstone_bricks': 4, 'polished_blackstone': 2})
        c.box(-W + 2, y + 1, -D + 2, W - 2, y + 13, D - 2, 'air')
        for x in (-W + 6, 0, W - 6):
            for z in (-D + 4, D - 4):
                c.box(x, y + 1, z, x, y + 13, z, 'polished_blackstone_bricks'); c.set(x, y + 5, z, 'pearlescent_froglight[axis=y]')
    for i, y in enumerate(floors[:-1]):  # stairs along the narrow ends, one side then the other
        e = 1 if i % 2 else -1
        x = e * (W - 3)
        c.box(x - 1, y + 14, D - 17, x + 1, y + 14, D - 5, 'air')
        c.steps(x, y + 1, D - 4 - 0, 'north', 14, 'polished_blackstone_brick', 1, 'polished_blackstone_bricks')
        for z in range(D - 16, D - 3):  # a railing round the hole, open where the stair comes up
            c.set(x - e * 2, y + 15, z, 'polished_blackstone_brick_wall')
        c.box(x - 1, y + 15, D - 4, x + 1, y + 15, D - 4, 'polished_blackstone_brick_wall')
        m = i % 7
        if m == 0:  # the door hall
            c.box(-3, 1, D - 1, 3, 7, D, 'air'); c.box(-4, 1, D, -4, 8, D, 'crying_obsidian'); c.box(4, 1, D, 4, 8, D, 'crying_obsidian'); c.box(-4, 8, D, 4, 8, D, 'crying_obsidian')
            c.steps(0, -4, D + 5, 'north', 5, 'polished_blackstone_brick', 3, 'blackstone'); c.pot(6, 1, 0, 'pots'); c.pot(-6, 1, 2, 'pots')
            c.guard(-3, 1, -4, 'enderman'); c.guard(5, 1, -5, 'skeleton', 'Hollow Acolyte', head='netherite_helmet', hand='bow')
        elif m == 1:  # library of blank books
            for q in range(-10, 11, 4):
                c.box(q, y + 1, -5, q, y + 4, 5, 'bookshelf') if q else None
            c.chest(0, y + 1, -7, 'mage', 'south'); c.guard(2, y + 1, 0, 'vex', LifeTicks=999999) if False else c.guard(2, y + 1, 0, 'evoker', 'Hollow Reader')
        elif m == 2:  # a floor that is mostly missing
            for px in range(-12, 13):
                for pz in range(-8, 9):
                    if r.random() < .5 and abs(px) not in (0, 13) and (px, pz) not in ((0, 0),):
                        c.set(px, y, pz, 'air')
            c.chest(0, y + 1, 0, 'monolith', 'south'); c.set(0, y, 0, 'crying_obsidian'); c.spawner(0, y + 5, 0, 'spider', 'cave_spider'); c.box(0, y + 6, 0, 0, y + 13, 0, CHAIN)
        elif m == 3:  # garden of glass
            for _ in range(26):
                q = (r.randint(-13, 13), r.randint(-8, 8))
                if (q[0], y + 1, q[1]) in c.b and c.b[(q[0], y + 1, q[1])] == 'air' and c.b[(q[0], y, q[1])] != 'air':
                    c.set(q[0], y, q[1], 'amethyst_block'); c.set(q[0], y + 1, q[1], 'amethyst_cluster[facing=up,waterlogged=false]')
            c.guard(0, y + 1, 0, 'enderman'); c.guard(4, y + 1, 3, 'enderman'); c.chest(8, y + 1, -8, 'monolith', 'south')
        elif m == 4:  # cells
            for q in range(-12, 13, 6):
                c.box(q, y + 1, -10, q, y + 6, -5, DARKB)
            c.box(-12, y + 1, -5, 12, y + 5, -5, 'iron_bars')
            for q in (-9, -3, 3, 9):
                c.box(q, y + 1, -5, q, y + 2, -5, 'air'); c.skull(q + 1, y + 1, -9, 6)
            c.spawner(-3, y + 1, -8, 'zombie', 'skeleton'); c.chest(9, y + 1, -10, 'crypt', 'south'); c.guard(0, y + 1, 4, 'vindicator', 'Hollow Jailer', head='netherite_helmet', hand='iron_axe', health=36)
        else:  # the mirror hall
            c.box(-6, y + 1, -10, 6, y + 9, -10, 'tinted_glass'); c.chest(3, y + 1, -8, 'monolith', 'south'); c.guard(-4, y + 1, 0, 'evoker', 'Hollow Reader'); c.guard(4, y + 1, 0, 'vindicator', 'Hollow Jailer', head='netherite_helmet', hand='iron_axe', health=36)
    y = floors[-1]  # the top: one tall room
    c.box(-W + 2, y + 1, -D + 2, W - 2, H - 1, D - 2, 'air')
    c.disc(0, y, 0, 9.5, {'crying_obsidian': 1, 'purpur_block': 3}); c.disc(0, y, 0, 7, 'polished_deepslate'); c.seal(0, y + 1, 0, 'purpur_pillar[axis=y]')
    for x in (-13, 13):
        for z in (-8, 8):
            c.box(x, y + 1, z, x, H - 1, z, 'purpur_pillar[axis=y]'); c.set(x, y + 6, z, 'pearlescent_froglight[axis=y]')
    c.dome(0, H - 9, 0, 6, {'tinted_glass': 2, 'purple_stained_glass': 1}, 1, 1.1); c.box(-1, H - 8, -1, 1, H - 6, 1, 'sea_lantern'); c.box(0, H - 5, 0, 0, H - 4, 0, 'purpur_pillar[axis=y]'); c.box(-1, H - 2, -1, 1, H - 1, 1, 'purpur_block')
    c.chest(-12, y + 1, 0, 'monolith_treasure', 'east'); c.chest(W - 3, y + 1, 3, 'monolith', 'west')
    place('black_monolith', 'Black Monolith', 'A slab of black stone as high as a mountain. It has a door, eight floors and an eye.', c, land(PLAINS, TAIGA, SNOW, SAVANNA, FOREST, DESERT), 'land', 5, 'colossal', boss='watcher', icon='obsidian')


def ziggurat():
    c = Build('ziggurat')
    s = {'cut_sandstone': 4, 'smooth_sandstone': 3, 'sandstone': 3}
    red = {'cut_red_sandstone': 3, 'smooth_red_sandstone': 2}
    B, T, H = 40, 7, 7
    for k in range(1, 15):
        c.walls(-B - k // 3, -k, -B - k // 3, B + k // 3, -k, B + k // 3, s); c.walls(-B + 1, -k, -B + 1, B - 1, -k, B - 1, s)
    for t in range(T):
        q = B - t * 5
        for y in range(t * H, t * H + H):
            c.box(-q, y, -q, q, y, q, 'sandstone')
            c.walls(-q, y, -q, q, y, q, s if y % H not in (0, H - 1) else red)
        c.box(-q, t * H + H - 1, -q, q, t * H + H - 1, q, s)
        c.walls(-q, t * H + H - 1, -q, q, t * H + H - 1, q, red)
        for x in range(-q + 3, q - 2, 6):  # niches
            for e in (-q, q):
                if abs(x) > 5:
                    c.box(x, t * H + 2, e, x + 1, t * H + 4, e, 'orange_terracotta'); c.box(e, t * H + 2, x, e, t * H + 4, x + 1, 'orange_terracotta')
        for x in (-q, q):
            for z in (-q, q):
                c.set(x, t * H + H, z, fire())
    top = T * H  # 49
    for t in range(T * H):  # the great stair, south
        z = B - 1 - round(t * 30 / (T * H)) + 6 - 6
        q = B + 8 - t
    for y in range(1, top + 1):
        z = B + 19 - y  # comes out at the top's edge, so its foot lies well before the wall
        if z < 10:
            break
        if z > B:
            c.box(-5, 0, z, 5, y - 1, z, s); c.box(-5, -10, z, 5, -1, z, s) if y < 3 else c.walls(-5, -10, z, 5, -1, z, s)
        c.box(-4, max(0, y - 6), z, 4, y - 1, z, s); c.box(-4, y, z, 4, y, z, stairs('smooth_sandstone', 'north')); c.box(-4, y + 1, z, 4, y + 5, z, 'air')
        for e in (-5, 5):
            c.box(e, max(0, y - 5), z, e, y + 1, z, red)
        for x in range(-5, 6):  # solid down to the terrace below it
            k = y - (7 if abs(x) < 5 else 6)
            while k >= 0 and c.b.get((x, k, z), 'air') == 'air':
                c.set(x, k, z, 'sandstone' if abs(x) < 5 else c.pick(s)); k -= 1
    last = B + 9 - 10
    # the temple on top
    c.box(-9, top - 1, -9, 9, top - 1, 10, 'smooth_red_sandstone')
    c.shell(-7, top, -8, 7, top + 9, 6, s, roof=red); c.box(-2, top, 6, 2, top + 5, 6, 'air'); c.walls(-8, top + 9, -9, 8, top + 9, 7, red)
    for k in range(4):
        c.box(-7 + k, top + 10 + k, -8 + k, 7 - k, top + 10 + k, 6 - k, s if k % 2 else red)
    c.box(-1, top + 14, -2, 1, top + 16, 0, 'gold_block'); c.disc(0, top + 17, -1, 2.4, 'ochre_froglight[axis=y]')
    c.box(-5, top, -7, 5, top, -5, red); c.set(0, top + 1, -6, 'gold_block'); c.chest(-4, top + 1, -6, 'temple', 'south'); c.chest(4, top + 1, -6, 'temple', 'south'); c.set(0, top + 8, 0, lamp(hang=True))
    for x in (-5, 5):
        for z in (-3, 3):
            c.box(x, top, z, x, top + 8, z, 'chiseled_sandstone')
    # down from the temple: a well with a ladder into the galleries
    c.box(0, 29, 2, 0, top, 2, 'air')
    for y in range(29, top + 0):
        c.set(0, y, 2, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, 1, 'cut_sandstone'); c.set(0, y, 3, 'cut_sandstone') if y < top - 1 and y > 33 else None
    def hall(x0, y, z0, x1, h, z1, f=red):
        c.shell(x0, y, z0, x1, y + h, z1, s, floor=f)
    hall(-14, 28, -10, 14, 6, 12)
    for y in range(29, top):
        c.set(0, y, 2, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, 1, 'cut_sandstone')
    c.set(0, top - 1, 2, 'ladder[facing=south,waterlogged=false]')
    for x in (-10, -5, 5, 10):
        c.box(x, 29, -4, x, 33, -4, 'chiseled_sandstone'); c.box(x, 29, 6, x, 33, 6, 'chiseled_sandstone'); c.set(x, 32, 5, 'wall_torch[facing=north]')
    c.chest(-12, 29, -8, 'temple', 'south'); c.pot(12, 29, -8, 'pots'); c.pot(11, 29, -8, 'pots'); c.spawner(0, 29, -7, 'husk')
    c.guard(-8, 29, 0, 'husk', 'Sun Guard', head='golden_helmet', chest='golden_chestplate', hand='golden_sword', health=36); c.guard(8, 29, 0, 'parched', 'Sun Archer', head='golden_helmet', hand='bow')
    # a trapped gallery, then the stair to the hall of the sun
    c.box(12, 23, 9, 14, 33, 11, 'air')
    c.steps(12, 28, 10, 'east', 1, 'sandstone', 1)
    for k in range(20):  # winds down along the east side
        y = 28 - k
        c.box(12, y, 9 - k, 14, y + 4, 9 - k, 'air'); c.box(12, y, 9 - k, 14, y, 9 - k, stairs('smooth_sandstone', 'south')); c.box(12, y - 1, 9 - k, 14, y - 1, 9 - k, 'cut_sandstone')
        c.box(11, y, 9 - k, 11, y + 4, 9 - k, s) if y < 27 else None
        c.box(15, y, 9 - k, 15, y + 4, 9 - k, s)
    c.shell(-26, 1, -26, 26, 7, -12, s, floor=red) if False else None
    c.shell(-22, 0, -22, 22, 21, 22, s, floor={'smooth_red_sandstone': 5, 'red_sandstone': 1}); c.box(-22, 21, -22, 22, 21, 22, s)
    for k in range(20):
        y = 28 - k
        if y <= 21:
            c.box(12, y, 9 - k, 14, y + 4, 9 - k, 'air'); c.box(12, y, 9 - k, 14, y, 9 - k, stairs('smooth_sandstone', 'south')); c.box(12, y - 1, 9 - k, 14, y - 1, 9 - k, 'cut_sandstone')
    for k in range(9):  # and turns west for the last bit
        c.box(12 - k - 1, 8 - k, -12, 12 - k - 1, 8 - k, -10, stairs('smooth_sandstone', 'east')); c.box(12 - k - 1, 9 - k, -12, 12 - k - 1, 12 - k, -10, 'air')
    c.box(12, 8, -12, 14, 8, -10, 'cut_sandstone'); c.box(12, 9, -12, 14, 12, -11, 'air')
    c.disc(0, 0, 0, 13, 'orange_terracotta'); c.disc(0, 0, 0, 11, {'smooth_red_sandstone': 5, 'yellow_terracotta': 1}); c.disc(0, 0, 0, 3, 'gold_block'); c.seal(0, 1, 0, 'chiseled_sandstone')
    for a in range(8):
        t = a / 8 * TAU + TAU / 16
        x, z = round(math.cos(t) * 17), round(math.sin(t) * 17)
        if not (x > 6 and -15 < z < -6):
            c.box(x - 1, 1, z - 1, x + 1, 1, z + 1, 'chiseled_sandstone'); c.box(x, 1, z, x, 20, z, 'cut_sandstone'); c.box(x - 1, 20, z - 1, x + 1, 20, z + 1, 'chiseled_sandstone'); c.set(x, 4, z, 'ochre_froglight[axis=y]')
    c.disc(0, 21, 0, 4, 'ochre_froglight[axis=y]'); c.disc(0, 21, 0, 2, 'gold_block')
    c.chest(-20, 1, 0, 'temple_treasure', 'east'); c.chest(-20, 1, 3, 'temple', 'east'); c.chest(20, 1, 3, 'temple', 'west')
    # a small way in at the foot, for those who find it
    c.box(-24, 1, 23, -22, 1, 24, s) if False else None
    c.box(-18, 1, 22, -17, 3, 39, 'air'); c.box(-18, 0, 22, -17, 0, 40, 'cut_sandstone'); c.box(-18, 1, 39, -17, 3, 40, 'suspicious_sand[dusted=0]') if False else c.box(-18, 1, 40, -17, 3, 40, 'sand')
    c.box(-19, 1, 28, -16, 3, 33, 'air'); c.spawner(-19, 1, 30, 'husk', 'spider')
    c.guard(-10, 1, -8, 'husk', 'Sun Guard', head='golden_helmet', chest='golden_chestplate', hand='golden_sword', health=36); c.guard(-8, 1, 10, 'parched', 'Sun Archer', head='golden_helmet', hand='bow')
    place('sun_ziggurat', 'Ziggurat of the Sun', 'Seven terraces and a temple. Below it, in a hall without a window, somebody keeps a sun.', c, land(DESERT, BADLANDS, JUNGLE, SAVANNA), 'land', 7, 'colossal', boss='devourer', icon='chiseled_sandstone')


def citadel():
    c = Build('citadel')
    ice = {'packed_ice': 6, 'blue_ice': 2, 'snow_block': 1}
    wall = {'packed_ice': 3, 'light_blue_terracotta': 1, 'smooth_quartz': 1, 'snow_block': 3, 'polished_diorite': 3}
    c.roots(30, 14, ice); c.disc(0, 0, 0, 30.4, {'snow_block': 5, 'packed_ice': 2})
    for y in range(1, 30):
        c.disc(0, y, 0, 29, 'air') if y < 22 else None
    # an outer ring wall with six spires
    for y in range(1, 9):
        c.ring(0, y, 0, 30, wall, 2)
    for i in range(48):
        a = i / 48 * TAU
        x, z = round(math.cos(a) * 29), round(math.sin(a) * 29)
        if c.get(x, 8, z) not in (None, 'air'):
            c.box(x, 9, z, x, 9 + i % 2, z, 'packed_ice')
    def spire(x, z, r, h, tip):
        for y in range(-6, h):
            q = r * (1 - .25 * y / h)
            c.ring(x, y, z, q, wall if y % 9 else 'blue_ice', 1.3) if y > 0 else c.disc(x, y, z, q, ice)
        for k in range(tip):
            q = r * .75 * (1 - k / tip) + .3
            c.ring(x, h + k, z, q, ice, 1.5) if q > 1.8 else c.disc(x, h + k, z, q, 'blue_ice')
        c.disc(x, h - 1, z, r * .75, 'packed_ice')
    for i in range(6):
        a = i / 6 * TAU + TAU / 12
        x, z = round(math.cos(a) * 29), round(math.sin(a) * 29)
        spire(x, z, 4.6, 18 + 5 * (i % 2), 12)
    for e in (-1, 1):
        spire(e * 14, -14, 5, 40, 20)
    # the palace: a round hall under a glass dome, and the great spire behind it
    for y in range(1, 21):
        c.disc(0, y, 0, 18.4, 'air'); c.ring(0, y, 0, 19.6, wall, 1.8)
    c.disc(0, 0, 0, 19, {'packed_ice': 3, 'polished_diorite': 3, 'light_blue_glazed_terracotta[facing=north]': 0.2}); c.disc(0, 0, 0, 12, 'blue_ice'); c.disc(0, 0, 0, 10.5, {'polished_diorite': 4, 'packed_ice': 1})
    for i in range(16):
        a = i / 16 * TAU
        x, z = math.cos(a), math.sin(a)
        for y in range(5, 17):
            c.set(round(x * 18.8), y, round(z * 18.8), 'light_blue_stained_glass'); c.set(round(x * 18), y, round(z * 18), 'light_blue_stained_glass')
        if i % 2:
            c.box(round(x * 15), 1, round(z * 15), round(x * 15), 19, round(z * 15), 'quartz_pillar[axis=y]'); c.set(round(x * 15), 7, round(z * 15), 'sea_lantern')
    c.dome(0, 21, 0, 19, {'light_blue_stained_glass': 4, 'white_stained_glass': 2, 'packed_ice': 1}, .75, 1.3)
    for i in range(8):
        a = i / 8 * TAU
        for k in range(15):
            q = 19.4 * math.sqrt(max(0, 1 - (k / 14.5) ** 2))
            c.set(round(math.cos(a) * q), 21 + k, round(math.sin(a) * q), 'blue_ice')
    c.box(0, 35, 0, 0, 46, 0, 'blue_ice'); c.disc(0, 36, 0, 2, 'packed_ice')
    c.box(-3, 1, 17, 3, 8, 32, 'air'); c.box(-3, 0, 17, 3, 0, 34, 'packed_ice'); c.box(-4, 1, 17, -4, 9, 20, ice); c.box(4, 1, 17, 4, 9, 20, ice); c.steps(0, -3, 36, 'north', 4, 'stone_brick', 3, 'packed_ice')
    # throne and seal
    c.box(-4, 1, -17, 4, 1, -12, 'polished_diorite'); c.box(-2, 2, -17, 2, 2, -14, 'packed_ice'); c.box(-1, 3, -16, 1, 9, -16, 'blue_ice'); c.set(0, 3, -15, stairs('quartz', 'north')); c.box(-3, 2, -16, -3, 7, -16, 'blue_ice'); c.box(3, 2, -16, 3, 7, -16, 'blue_ice')
    c.seal(0, 1, 0, 'chiseled_quartz_block'); c.chest(-3, 2, -13, 'frost_treasure', 'south'); c.chest(3, 2, -13, 'frost', 'south')
    # the two tall spires are towers to climb
    for e in (-1, 1):
        x, z = e * 14, -14
        for y in range(1, 39):
            c.disc(x, y, z, 5 * (1 - .25 * y / 40) - 1.4, 'air')
        for y in (12, 25, 35):
            c.disc(x, y, z, 3.4, 'packed_ice')
        for y in range(1, 36):
            c.set(x, y, z - 2, 'ladder[facing=south,waterlogged=false]'); c.set(x, y, z - 3, 'packed_ice')
        c.box(x - e * 5, 1, z + 2, x - e * 1, 3, z + 3, 'air'); c.chest(x + e, 36, z, 'frost', 'west' if e > 0 else 'east'); c.set(x, 11, z + 1, lamp('soul_lantern', True)); c.set(x, 24, z + 1, lamp('soul_lantern', True))
        c.guard(x, 13, z + 1, 'stray', 'Rime Archer', head='iron_helmet', hand='bow'); c.guard(x, 26, z + 1, 'stray', 'Rime Archer', head='iron_helmet', hand='bow')
    for i in range(10):  # shards of ice in the court
        a = i / 10 * TAU + .5
        x, z = round(math.cos(a) * 24.5), round(math.sin(a) * 24.5)
        if z < 20:
            c.line((x, 0, z), (x + c.r.randint(-1, 1), 4 + c.r.randint(0, 5), z + c.r.randint(-1, 1)), 'blue_ice')
    for q in ((-8, 1, 24), (8, 1, 24), (20, 1, 12)):
        c.guard(*q, 'stray', 'Rime Guard', head='iron_helmet', chest='iron_chestplate', hand='iron_sword', health=34)
    c.mob(-22, 1, 8, 'polar_bear')
    c.crumbs()
    place('frost_citadel', 'Frost Citadel', 'A palace of ice under a glass sky. Its queen has not had visitors for an age.', c, land(SNOW, ['grove', 'snowy_slopes', 'snowy_taiga', 'frozen_peaks']), 'land', 12, 'colossal', boss='winterqueen', icon='blue_ice')


def eldertree():
    c = Build('eldertree')
    bark = {'oak_wood[axis=y]': 5, 'dark_oak_wood[axis=y]': 2, 'moss_block': .4}
    leaf = {leaves('oak'): 6, leaves('azalea'): 2, leaves('dark_oak'): 2, leaves('flowering_azalea'): .6}
    r = c.r
    H = 62
    ang = [i / 9 * TAU + r.random() * .3 for i in range(9)]
    def radius(y, a):
        base = 9.5 - y * .055 + (7.5 * math.exp(-(y + 2) / 6) if y > -14 else 0)
        return base + math.sin(a * 5 + y * .05) * .8
    for y in range(-12, H + 1):
        for x in range(-22, 23):
            for z in range(-22, 23):
                d = math.hypot(x, z)
                q = radius(max(y, 0), math.atan2(z, x))
                if d <= q:
                    if d > q - 2.6 or (y < 0 and d > 6):
                        c.set(x, y, z, c.pick(bark))
                    elif y > 0:
                        c.set(x, y, z, 'air')
    for y in range(H + 1, H + 12):  # the trunk closes, and goes on into the crown
        for x in range(-9, 10):
            for z in range(-9, 10):
                if math.hypot(x, z) <= radius(H, math.atan2(z, x)) * math.sqrt(1 - ((y - H) / 13) ** 2):
                    c.set(x, y, z, c.pick(bark))
    for a in ang:  # roots over the ground
        p = (math.cos(a) * 13, 4, math.sin(a) * 13); q = (math.cos(a + .2) * 27, -4, math.sin(a + .2) * 27)
        c.line(p, q, bark, 2)
    tips = []
    for i in range(12):  # boughs
        a = i / 12 * TAU + r.random() * .4
        y0 = 38 + (i % 4) * 7
        L = 26 - (y0 - 38) * .45
        a0 = (math.cos(a) * 6, y0, math.sin(a) * 6)
        b0 = (math.cos(a) * L * .6, y0 + 6, math.sin(a) * L * .6)
        e0 = (math.cos(a + .3) * L, y0 + 12, math.sin(a + .3) * L)
        c.line(a0, b0, bark, 2); c.line(b0, e0, bark, 1)
        tips += [(b0, 7), (e0, 8.5)]
    for p, q in tips + [((0, H + 10, 0), 13), ((8, H + 6, 4), 9), ((-7, H + 7, -5), 9)]:
        n = int(q) + 1
        for x in range(-n, n + 1):
            for y in range(-n, n + 1):
                for z in range(-n, n + 1):
                    d = math.sqrt(x * x + (y * 1.7) ** 2 + z * z)
                    if q - 2.4 - r.random() * 1.4 < d <= q - r.random() * .9:  # hollow crowns
                        k = (round(p[0]) + x, round(p[1]) + y + 2, round(p[2]) + z)
                        if k not in c.b:
                            c.b[k] = c.pick(leaf)
    for (x, y, z), s in list(c.b.items()):  # lights and hanging roots under the crown
        if 'leaves' in s and (x, y - 1, z) not in c.b and r.random() < .012:
            n = r.randint(1, 4)
            for k in range(1, n):
                if (x, y - k, z) not in c.b:
                    c.b[(x, y - k, z)] = CHAIN
            if (x, y - n, z) not in c.b:
                c.b[(x, y - n, z)] = lamp(hang=True)
                if n == 1:  # leaves hold nothing: it would fall at the first change near it
                    c.b[(x, y, z)] = 'oak_wood[axis=y]'
    # inside: a winding stair, three floors with rooms, a door between two roots
    a = ang[0] + .35
    c.spiral(0, 1, 57, 0, 4, 'dark_oak', 'stripped_oak_log[axis=y]')
    for y in (19, 38, 57):
        for x in range(-9, 10):
            for z in range(-9, 10):
                d = math.hypot(x, z)
                if 4.6 < d < 8 and c.get(x, y, z) == 'air':
                    c.set(x, y, z, 'oak_planks')
    for y in (4, 12, 24, 32, 44, 52):
        for t in range(3):
            for k in range(11, 40):  # in the inner side of the bark
                x, z = round(math.cos(t * 2.1 + y) * k / 2), round(math.sin(t * 2.1 + y) * k / 2)
                if c.get(x, y, z) != 'air':
                    c.set(x, y, z, 'shroomlight')
                    break
    for d in range(4, 22):
        x, z = round(math.cos(1.57) * d), round(math.sin(1.57) * d)
        c.box(x - 1, 1, z, x + 1, 4, z, 'air'); c.box(x - 1, 0, z, x + 1, 0, z, 'oak_planks' if d < 14 else 'moss_block')
    # platforms and houses round the trunk
    for y, a in ((20, .6), (20, 3.6), (39, 2.2), (39, 5.2)):
        cx, cz = round(math.cos(a) * 14), round(math.sin(a) * 14)
        c.disc(cx, y - 1, cz, 6, 'oak_planks'); c.line((cx, y - 2, cz), (math.cos(a) * 8, y - 7, math.sin(a) * 8), 'stripped_oak_wood[axis=y]')
        for k in range(5, 15):
            x, z = round(math.cos(a) * k), round(math.sin(a) * k)
            c.box(x - 1, y - 1, z - 1, x + 1, y - 1, z + 1, 'oak_planks') if k < 10 else None
            c.box(x, y, z, x, y + 2, z, 'air'); c.box(x + (abs(math.sin(a)) > .7), y, z + (abs(math.sin(a)) <= .7), x + (abs(math.sin(a)) > .7), y + 2, z + (abs(math.sin(a)) <= .7), 'air')
        for h in range(4):
            c.ring(cx, y + h, cz, 4.6, {'stripped_oak_wood[axis=y]': 3, 'mud_bricks': 1}, 1.2) if h < 4 else None
            c.disc(cx, y + h, cz, 3.4, 'air')
        c.cone(cx, y + 4, cz, 5.8, 5, {'moss_block': 3, 'oak_planks': 1})
        k = 14 - 5
        for j in (9, 10, 11):
            x, z = round(math.cos(a) * j), round(math.sin(a) * j)
            c.box(x, y, z, x, y + 1, z, 'air')
        for j in range(16, 25):  # the door, towards the trunk
            x, z = round(math.cos(a) * j / 2), round(math.sin(a) * j / 2)
            for p in ((x, z), (x + 1, z), (x, z + 1)):
                if math.hypot(p[0] - cx, p[1] - cz) > 3.2:
                    c.box(p[0], y, p[1], p[0], y + 1, p[1], 'air')
        c.chest(cx, y, cz, 'elder', 'north'); c.bed(cx + 1, y, cz, 'south', 'green'); c.hang(cx, y + 3, cz)
        c.guard(cx - 1, y, cz, 'skeleton' if y > 30 else 'zombie', 'Rootbound', head='leather_helmet', hand='bow' if y > 30 else 'wooden_axe', health=28)
    c.box(-5, 58, -5, 5, 60, 5, 'air') if False else None
    c.chest(5, 58, 3, 'elder', 'west') if c.get(5, 57, 3) else None
    # below: the hollow between the roots
    for x in range(-20, 21):
        for z in range(-20, 21):
            d = math.hypot(x, z)
            if d <= 20:
                h = round(11 * math.sqrt(1 - (d / 20.5) ** 2))
                for y in range(-28, -28 + h + 4):
                    in_ = d < 18.6 and y < -28 + h + 2 - (d > 17)
                    c.set(x, y, z, 'air' if in_ and y > -28 else c.pick({'moss_block': 4, 'rooted_dirt': 3, 'mud': 1} if y == -28 else {'rooted_dirt': 3, 'oak_wood[axis=y]': 3, 'mud': 1}))
    for i in range(11):
        a = i / 11 * TAU
        c.line((math.cos(a) * 9, -14, math.sin(a) * 9), (math.cos(a) * 17, -27, math.sin(a) * 17), 'oak_wood[axis=y]')
        c.set(round(math.cos(a + .28) * 15), -27, round(math.sin(a + .28) * 15), 'verdant_froglight[axis=y]')
    c.box(-3, -16, 5, 3, 0, 8, 'air') if False else None
    for y in range(-27, 1):  # a shaft from the trunk's floor
        c.set(4, y, 0, 'air'); c.set(3, y, 0, 'ladder[facing=east,waterlogged=false]'); c.set(2, y, 0, 'oak_wood[axis=y]'); c.set(5, y, 0, 'oak_wood[axis=y]') if -15 < y < 0 else None; c.set(4, y, 1, 'oak_wood[axis=y]') if -15 < y < 0 else None; c.set(4, y, -1, 'oak_wood[axis=y]') if -15 < y < 0 else None
    c.disc(0, 0, 0, 7, {'oak_planks': 3, 'moss_block': 1}); c.set(3, 0, 0, 'ladder[facing=east,waterlogged=false]'); c.set(4, 0, 0, 'air'); c.box(3, 1, 0, 4, 2, 0, 'air')
    c.seal(-6, -27, 0, 'pale_oak_wood[axis=y]'); c.chest(-16, -27, 3, 'elder_treasure', 'east'); c.chest(-16, -27, -3, 'elder', 'east')
    c.guard(6, -27, 8, 'bogged', 'Rootbound', hand='bow'); c.guard(-3, -27, -10, 'zombie', 'Rootbound', health=30)
    c.mob(3, 1, -4, 'fox'); c.mob(-15, 1, 15, 'rabbit')
    place('elder_tree', 'Elder Tree', 'The oldest tree there is. People lived in it once; now its roots have a keeper.', c, land(FOREST, TAIGA, JUNGLE, SWAMP, DARK), 'land', 6, 'colossal', boss='rootmother', icon='oak_sapling')


def island(c, cx, y, cz, r, depth, top='grass_block[snowy=false]', stone=None, seed=1.0):
    """A floating rock: flat on top, ragged and pointed below."""
    # Not mostly raw stone: the land puts springs of lava into that.
    stone = stone or {'stone': 3, 'cobblestone': 3, 'polished_andesite': 2, 'mossy_cobblestone': 1, 'calcite': .5}
    n = int(r * 1.2) + 1
    for x in range(-n, n + 1):
        for z in range(-n, n + 1):
            a = math.atan2(z, x)
            q = r * (1 + .10 * math.sin(a * 3 + seed) + .06 * math.sin(a * 7 + seed * 2))
            d = math.hypot(x, z) / q
            if d < 1:
                bottom = depth * (1 - d ** 1.4) * (.75 + .25 * math.sin(x * .5 + seed) * math.cos(z * .45)) + 1.5
                for k in range(0, int(bottom) + 1):
                    # Hollow where nobody sees it, to keep the file small.
                    c.set(cx + x, y - k, cz + z, top if k == 0 else 'dirt' if k < 3 else c.pick(stone))


def skyhold():
    """A fortress on a floating island, moored to the ground by a pillar with a lift in it."""
    c = Build('skyhold')
    Y = 104
    m = {'smooth_quartz': 3, 'quartz_bricks': 4, 'polished_diorite': 2, 'white_concrete': 1}
    blue = {'waxed_oxidized_cut_copper': 3, 'dark_prismarine': 1}
    # the landing stage on the ground, with the foot of the lift
    c.roots(11, 9, {'stone_bricks': 3, 'cobblestone': 1}); c.disc(0, 0, 0, 11.4, {'stone_bricks': 3, 'polished_andesite': 2}); c.clear(10, 9)
    for a in range(8):
        t = a / 8 * TAU + TAU / 16
        x, z = round(math.cos(t) * 9), round(math.sin(t) * 9)
        c.box(x, 1, z, x, 7, z, 'quartz_pillar[axis=y]'); c.set(x, 8, z, 'sea_lantern')
    for y in range(-2, Y + 2):  # water in glass
        for x in range(-2, 3):
            for z in range(-2, 3):
                if max(abs(x), abs(z)) == 2:
                    if abs(x) == abs(z):
                        c.set(x, y, z, 'waxed_oxidized_copper' if y % 12 else 'waxed_copper_bulb[lit=true,powered=false]')
                    else:
                        c.set(x, y, z, 'light_blue_stained_glass' if y > 0 else 'stone_bricks')
                else:
                    c.set(x, y, z, 'bubble_column[drag=false]' if y >= 0 else 'soul_sand' if y == -1 else 'stone_bricks')
    for x in (-1, 0, 1):  # a way in through the water: signs would do, doors look better
        c.set(x, 1, 2, 'air'); c.set(x, 2, 2, 'air')
    c.gate(0, 1, 2, 'south', 'iron') if False else None
    for x in (-1, 0, 1):
        for y in (1, 2):
            c.set(x, y, 2, 'oak_wall_sign[facing=south,waterlogged=false]' if False else 'light_blue_stained_glass' if x else 'spruce_fence_gate[facing=south,in_wall=false,open=true,powered=false]')
    # the chain of small rocks beside the lift
    for i in range(9):
        a = i * 1.3
        y = 14 + i * 9
        island(c, round(math.cos(a) * 11), y, round(math.sin(a) * 11), 3.4 + (i % 3), 5, seed=i)
        c.tree(round(math.cos(a) * 11), y + 1, round(math.sin(a) * 11), 4, r=2) if i % 3 == 1 else None
    island(c, 0, Y, 0, 40, 30, seed=2.4)
    for y in range(Y - 30, Y + 2):  # the lift again, through the rock
        for x in range(-2, 3):
            for z in range(-2, 3):
                if max(abs(x), abs(z)) == 2:
                    c.set(x, y, z, 'waxed_oxidized_copper' if abs(x) == abs(z) else 'light_blue_stained_glass')
                else:
                    c.set(x, y, z, 'bubble_column[drag=false]')
    for p, q, d, s in (((46, Y + 6, 20), 10, 9, 5.0), ((-48, Y - 6, 12), 9, 8, 6.0), ((-30, Y + 6, -42), 9, 9, 7.0), ((38, Y - 4, -34), 11, 10, 8.0)):
        island(c, *p, q, d, seed=s)
        c.tree(p[0] + 2, p[1] + 1, p[2] - 2, 6, 'birch' if s < 7 else 'cherry')
    for a, b in (((36, Y + 1, 14), (42, Y + 6, 18)), ((-36, Y + 1, 8), (-42, Y - 5, 11)), ((28, Y + 1, -26), (32, Y - 3, -30)), ((-22, Y + 1, -32), (-27, Y + 6, -38))):
        x, y, z = a
        way = [a]
        while (x, z) != (b[0], b[2]):  # one block at a time, so that every step can be walked
            if abs(b[0] - x) >= abs(b[2] - z):
                x += 1 if b[0] > x else -1
            else:
                z += 1 if b[2] > z else -1
            y += (b[1] > y) - (b[1] < y)
            way.append((x, y, z))
        for x, y, z in way:
            for w in (0, 1):
                c.set(x, y, z + w, 'quartz_bricks'); c.set(x, y - 1, z + w, 'quartz_bricks')
        for x, y, z in way:
            for w in (0, 1):
                for h in (1, 2, 3):
                    if c.get(x, y + h, z + w) != 'quartz_bricks':
                        c.set(x, y + h, z + w, 'air')
    # court and keep
    y = Y
    c.disc(0, y, 6, 25, {'smooth_quartz': 3, 'polished_diorite': 2}); c.disc(0, y, 6, 16, 'light_blue_terracotta'); c.disc(0, y, 6, 14, {'smooth_quartz': 4, 'polished_diorite': 1})
    for h in range(y - 2, y + 2):
        for x in range(-2, 3):
            for z in range(-2, 3):
                if max(abs(x), abs(z)) < 2:
                    c.set(x, h, z, 'bubble_column[drag=false]' if h < y + 1 else 'water')
                elif h <= y:
                    c.set(x, h, z, 'quartz_bricks')
                else:
                    c.set(x, h, z, slab('quartz')) if False else c.set(x, h, z, 'air')
    for x in range(-1, 2):
        for z in range(-1, 2):
            c.set(x, y + 1, z, 'air'); c.set(x, y, z, 'bubble_column[drag=false]')
    for k in range(20):  # columns round the court
        a = k / 20 * TAU
        x, z = round(math.cos(a) * 24), 6 + round(math.sin(a) * 24)
        if z > -9:
            h = 9 if c.r.random() < .8 else 4
            c.box(x, y + 1, z, x, y + h, z, 'quartz_pillar[axis=y]'); c.set(x, y + 1, z, 'chiseled_quartz_block'); c.set(x, y + h, z, 'chiseled_quartz_block' if h == 9 else slab('quartz'))
    c.seal(0, y + 1, 16, 'chiseled_copper') if False else c.seal(0, y + 1, 15, 'waxed_chiseled_copper')
    c.shell(-13, y, -30, 13, y + 15, -11, m, floor={'smooth_quartz': 3, 'light_blue_terracotta': 1}, roof=m)
    c.box(-3, y + 1, -11, 3, y + 8, -11, 'air'); c.box(-2, y + 9, -11, 2, y + 9, -11, 'air')
    for x in (-13, 13):
        for z in range(-27, -12, 4):
            c.box(x, y + 4, z, x, y + 10, z, 'light_blue_stained_glass')
    c.gable(-13, -30, 13, -11, y + 16, 'waxed_oxidized_cut_copper', m, 'x') if False else None
    for k in range(9):
        c.box(-14 + k, y + 16 + k, -31 + k, 14 - k, y + 16 + k, -10 - k, blue) if k < 9 else None
    for x, z, h in ((-15, -31, 40), (15, -31, 40), (-15, -10, 28), (15, -10, 28)):
        c.tube(x, y - 4, y + h, z, 4.6, m, None, 1.4)
        for q in range(y + 1, y + h):
            c.disc(x, q, z, 3.2, 'air')
        for q in (y, y + 13, y + h - 1) if h < 30 else (y, y + 13, y + 26, y + h - 1):
            c.disc(x, q, z, 3.4, 'smooth_quartz')
        c.ring(x, y + h, z, 5.6, m, 2); c.cone(x, y + h + 1, z, 5.4, 13, blue); c.box(x, y + h + 14, z, x, y + h + 18, z, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
        e = 1 if x < 0 else -1
        for q in range(y + 1, y + h):
            c.set(x - e * 3, q, z, f'ladder[facing={"east" if e > 0 else "west"},waterlogged=false]')
        c.box(x + e * 1, y + 1, z + (2 if z < -20 else -2), x + e * 6, y + 3, z + (3 if z < -20 else -3), 'air')
        c.chest(x, y + h, z + 0, 'sky', 'south') if h > 30 else c.chest(x, y + 14, z, 'tower', 'south')
        c.guard(x + e, y + 14, z + 1, 'skeleton', 'Sky Sentinel', head='iron_helmet', hand='bow', health=26)
    c.box(-5, y + 1, -29, 5, y + 1, -25, 'smooth_quartz'); c.set(0, y + 2, -28, stairs('quartz', 'north')); c.box(-1, y + 3, -29, 1, y + 6, -29, 'gold_block'); c.chest(-4, y + 2, -28, 'sky_treasure', 'south'); c.chest(4, y + 2, -28, 'sky', 'south')
    for x in (-8, 8):
        for z in (-26, -20, -15):
            c.box(x, y + 1, z, x, y + 14, z, 'quartz_pillar[axis=y]'); c.set(x, y + 6, z + 1, 'sea_lantern')
    for x, z in ((-28, 20), (28, 24), (-30, -8), (20, 30), (31, -6)):
        c.tree(x, y + 1, z, 6, c.r.choice(['birch', 'cherry', 'oak']))
    c.box(18, y - 1, 10, 24, y - 1, 16, 'clay') if False else None
    for q in ((-10, y + 1, 0), (10, y + 1, 0), (0, y + 1, -20)):
        c.guard(*q, 'skeleton' if q[2] else 'zombie', 'Sky Sentinel', head='iron_helmet', chest='iron_chestplate', hand='bow' if q[2] else 'iron_spear', health=34)
    c.chest(47, Y + 7, 21, 'sky', 'north'); c.chest(-49, Y - 5, 13, 'islet', 'north'); c.chest(-31, Y + 7, -41, 'islet', 'north'); c.chest(37, Y - 3, -35, 'islet', 'north')
    c.mob(20, y + 1, 20, 'allay')
    place('skyhold', 'Skyhold', 'A white fortress on a floating island. The water in the glass pillar carries you up.', c, land(PLAINS, FOREST, SAVANNA, TAIGA, DESERT, SNOW, SWAMP), 'land', 5, 'colossal', boss='regent', icon='feather')


def deephold():
    """A buried city hall: a gate on the surface, a long stair, and a hall with a king in it."""
    c = Build('deephold')
    F = -70
    s = {'deepslate_bricks': 6, 'cracked_deepslate_bricks': 1, 'deepslate_tiles': 2, 'polished_deepslate': 2}
    floor = {'polished_deepslate': 4, 'deepslate_tiles': 3, 'polished_blackstone': 1}
    # the gate: a stone face in a mound
    c.blob(0, 1, -4, 14, 11, 13, {'stone': 3, 'cobblestone': 3, 'mossy_cobblestone': 1, 'polished_andesite': 2}, .2); c.roots(12, 8, {'stone': 3, 'cobblestone': 1})
    c.box(-7, 0, 5, 7, 12, 9, s); c.box(-3, 1, -4, 3, 7, 10, 'air'); c.box(-2, 8, 5, 2, 8, 10, 'air'); c.box(-7, 0, 5, 7, 0, 14, floor); c.box(-6, 1, 10, 6, 9, 14, 'air')
    for e in (-1, 1):
        c.box(e * 5, 1, 10, e * 6, 9, 11, s); c.box(e * 5, 10, 10, e * 6, 10, 11, 'gold_block'); c.box(e * 5, 5, 12, e * 5, 5, 12, lamp('soul_lantern', False)); c.set(e * 5, 4, 12, 'deepslate_brick_wall')
    c.box(-3, 10, 10, 3, 11, 10, 'chiseled_deepslate')
    # a square stair round a well, down to the hall
    c.box(-8, F, -13, 8, -1, 4, s) if False else None
    for y in range(F, 1):
        c.walls(-8, y, -13, 8, y, 3, s)
    c.box(-7, F + 1, -12, 7, 3, 2, 'air'); c.box(-3, 1, 2, 3, 7, 5, 'air'); c.box(-3, 0, 1, 3, 0, 5, floor)
    x0, z0, x1, z1 = -7, -12, 7, 2
    path = [(x, z1) for x in range(3, x0 - 1, -1)] + [(x0, z) for z in range(z1 - 1, z0 - 1, -1)] + [(x, z0) for x in range(x0 + 1, x1 + 1)] + [(x1, z) for z in range(z0 + 1, z1 + 1)] + [(x, z1) for x in range(x1 - 1, 3, -1)]
    y, i = 0, 0
    while y > F:
        x, z = path[i % len(path)]
        side = 'z1' if z == z1 and x0 < x < x1 else 'x0' if x == x0 and z0 < z < z1 else 'z0' if z == z0 and x0 < x < x1 else 'x1' if x == x1 and z0 < z < z1 else 'corner'
        inward = {'z1': (0, -1), 'x0': (1, 0), 'z0': (0, 1), 'x1': (-1, 0)}
        up = {'z1': 'east', 'x0': 'south', 'z0': 'west', 'x1': 'north'}
        if side != 'corner':
            dx, dz = inward[side]
            for w in range(3):
                q = (x + dx * w, z + dz * w)
                if x0 + 2 < q[0] < x1 - 2 or side in ('x0', 'x1'):
                    if side in ('x0', 'x1') and not z0 + 2 < z < z1 - 2:
                        c.set(q[0], y, q[1], 'polished_deepslate'); continue
                    c.set(q[0], y, q[1], stairs('deepslate_brick', up[side])); c.set(q[0], y - 1, q[1], 'deepslate_bricks')
                else:
                    c.set(q[0], y, q[1], 'polished_deepslate')
            if (side in ('z1', 'z0') and x0 + 2 < x < x1 - 2) or (side in ('x0', 'x1') and z0 + 2 < z < z1 - 2):
                y -= 1
        i += 1
    for h in range(-10, F, -12):
        for q in ((-8, -5), (8, -5)):
            c.box(q[0], h, q[1], q[0], h + 1, q[1], 'sea_lantern') if False else c.set(q[0], h, q[1], 'pearlescent_froglight[axis=y]')
        c.set(0, h, -13, 'pearlescent_froglight[axis=y]'); c.set(0, h, 3, 'pearlescent_froglight[axis=y]')
    c.box(-7, F, -12, 7, F, 2, floor)
    # the great hall lies south of the stair, 60 long and 26 high
    W, L0, L1, H = 17, 3, 66, 26
    c.shell(-W, F, L0, W, F + H, L1, s, floor=floor, roof=s); c.box(-3, F + 1, L0, 3, F + 9, L0, 'air'); c.box(-2, F + 10, L0, 2, F + 10, L0, 'air')
    for z in range(9, 50, 8):
        for e in (-1, 1):
            x = e * 11
            c.box(x - 1, F + 1, z - 1, x + 1, F + H - 1, z + 1, 'polished_deepslate'); c.box(x - 2, F + 1, z - 2, x + 2, F + 2, z + 2, 'chiseled_deepslate'); c.box(x - 2, F + H - 3, z - 2, x + 2, F + H - 1, z + 2, 'deepslate_tiles')
            for q in ((x - e * 2, z),):
                c.set(q[0], F + 7, q[1], 'pearlescent_froglight[axis=y]'); c.set(q[0], F + 15, q[1], 'pearlescent_froglight[axis=y]')
        for x in range(-9, 10):  # ribs that carry the vault
            c.box(x, F + H - 8 + round(math.sqrt(1 - (x / 10) ** 2) * 6), z, x, F + H - 1, z, 'polished_deepslate')
    c.box(-2, F, 3, 2, F, 60, 'red_nether_bricks') ; c.box(-1, F, 3, 1, F, 60, 'polished_blackstone')
    for z in range(12, 48, 9):
        for e in (-1, 1):
            c.box(e * 6, F, z, e * 7, F, z + 5, 'lava'); c.walls(min(e * 5, e * 8), F, z - 1, max(e * 5, e * 8), F, z + 6, 'gilded_blackstone')
    c.disc(0, F, 50, 13, floor); c.disc(0, F, 50, 5, 'gilded_blackstone'); c.disc(0, F, 50, 3.5, 'polished_blackstone'); c.seal(0, F + 1, 50, 'chiseled_polished_blackstone')
    c.box(-6, F + 1, 60, 6, F + 1, 65, 'polished_blackstone'); c.box(-4, F + 2, 62, 4, F + 2, 65, 'polished_blackstone_bricks'); c.box(-2, F + 3, 64, 2, F + 11, 65, 'gold_block'); c.box(-1, F + 3, 63, 1, F + 5, 64, 'polished_blackstone'); c.set(0, F + 4, 63, 'air'); c.set(0, F + 5, 63, 'air'); c.chest(-3, F + 3, 64, 'deep_treasure', 'north'); c.chest(3, F + 3, 64, 'deep', 'north')
    # halls at the sides
    def wing(e, z, w, d, h, draw):
        x0, x1 = (W, W + w) if e > 0 else (-W - w, -W)
        c.shell(x0, F, z - d // 2, x1, F + h, z + d // 2, s, floor=floor, roof=s); c.box(e * W, F + 1, z - 1, e * W, F + 4, z + 1, 'air'); c.box(e * W, F + 1, z - 2, e * W, F + 5, z - 2, 'gilded_blackstone'); c.box(e * W, F + 1, z + 2, e * W, F + 5, z + 2, 'gilded_blackstone'); c.box(e * W, F + 5, z - 2, e * W, F + 5, z + 2, 'gilded_blackstone')
        m = (x0 + x1) // 2
        c.set(m, F + h - 1, z, 'pearlescent_froglight[axis=y]'); draw(m, z, x0, x1, d // 2)
    def forge(m, z, x0, x1, d):
        c.box(m - 2, F, z - d + 2, m + 2, F, z - d + 4, 'lava'); c.set(m, F + 1, z, 'anvil[facing=north]'); c.furnace(m + 3, F + 1, z - d + 1, 'south', 'blast_furnace', True); c.furnace(m - 3, F + 1, z - d + 1, 'south', 'blast_furnace', True); c.set(m + 2, F + 1, z, 'smithing_table'); c.chest(m, F + 1, z + d - 1, 'arms', 'north'); c.guard(m, F + 1, z + 2, 'zombie', 'Deep Smith', head='iron_helmet', hand='iron_axe', health=36)
    def archive(m, z, x0, x1, d):
        for q in range(z - d + 2, z + d - 1, 3):
            c.box(x0 + 3, F + 1, q, x1 - 3, F + 4, q, 'bookshelf'); c.box(m, F + 1, q, m, F + 4, q, 'air')
        c.chest(m, F + 1, z + d - 1, 'library', 'north'); c.guard(m, F + 1, z, 'evoker', 'Deep Scholar')
    def tombs(m, z, x0, x1, d):
        for q in range(z - d + 3, z + d - 1, 4):
            for x in (m - 4, m + 4):
                c.box(x - 1, F + 1, q, x + 1, F + 1, q + 1, 'polished_deepslate'); c.box(x - 1, F + 2, q, x + 1, F + 2, q + 1, slab('polished_deepslate'))
        c.spawner(m, F + 1, z, 'skeleton', 'zombie'); c.chest(m - 1, F + 1, z + d - 1, 'crypt', 'north'); c.chest(m + 1, F + 1, z - d + 1, 'crypt', 'south')
    def vault(m, z, x0, x1, d):
        for _ in range(9):
            q = (c.r.randint(x0 + 2, x1 - 2), c.r.randint(z - d + 2, z + d - 2))
            c.box(q[0], F + 1, q[1], q[0], F + c.r.randint(1, 3), q[1], c.r.choice(['gold_block', 'raw_gold_block', 'gilded_blackstone', 'raw_copper_block', 'iron_block']))
        c.chest(m, F + 1, z, 'deep', 'north'); c.guard(m + 2, F + 1, z, 'zombie', 'Deep Guard', head='golden_helmet', chest='iron_chestplate', hand='iron_axe', health=40); c.guard(m - 2, F + 1, z, 'zombie', 'Deep Guard', head='golden_helmet', chest='iron_chestplate', hand='iron_axe', health=40)
    def farm(m, z, x0, x1, d):
        c.box(x0 + 2, F, z - d + 2, x1 - 2, F, z + d - 2, 'mycelium[snowy=false]')
        for q in ((m - 4, z - 3), (m + 4, z + 3)):
            c.box(q[0], F + 1, q[1], q[0], F + 5, q[1], 'mushroom_stem'); c.disc(q[0], F + 6, q[1], 2.5, 'red_mushroom_block')
        c.chest(m, F + 1, z + d - 1, 'farm', 'north'); c.spawner(m, F + 1, z, 'cave_spider')
    wing(1, 14, 16, 16, 9, forge); wing(-1, 14, 16, 18, 9, archive); wing(1, 34, 18, 18, 9, tombs); wing(-1, 34, 16, 14, 8, vault); wing(-1, 52, 16, 14, 9, farm)
    for q in ((-4, 20), (4, 28), (-4, 36)):
        c.guard(q[0], F + 1, q[1], 'skeleton' if q[0] < 0 else 'zombie', 'Deep Guard', head='golden_helmet', chest='iron_chestplate', hand='bow' if q[0] < 0 else 'iron_axe', health=36)
    c.guard(0, 1, 3, 'zombie', 'Gate Guard', head='golden_helmet', hand='iron_axe', health=30)
    place('deep_hold', 'Deep Hold', 'A stone gate in a mound, seventy steps down, and a hall built for giants. The king never left.', c, land(HILLS, TAIGA, FOREST, PLAINS, SNOW, MEADOW, SAVANNA, BADLANDS), 'land', 6, 'colossal', boss='king_below', icon='gilded_blackstone')


def cathedral():
    """Under the sea, and dry inside."""
    c = Build('cathedral')
    s = {'prismarine_bricks': 4, 'dark_prismarine': 2, 'stone_bricks': 3, 'mossy_stone_bricks': 2, 'prismarine': 1}
    W, L, H = 13, 30, 15
    c.box(-W - 1, -10, -L - 1, W + 1, -1, L + 1, s) if False else None
    for y in range(-12, 1):
        c.walls(-W - 1, y, -L - 1, W + 1, y, L + 1, s)
    c.box(-W, 0, -L, W, 0, L, {'dark_prismarine': 3, 'polished_andesite': 2, 'prismarine_bricks': 2})
    c.shell(-W, 1, -L, W, H, L, s); c.walls(-W - 1, 1, -L - 1, W + 1, H, L + 1, s)
    for z in range(-L + 5, L - 4, 6):  # windows of thick glass
        for x in (-W, W):
            e = 1 if x > 0 else -1
            for y in range(4, 13):
                for w in ((0, 1, 2) if y < 12 else (1,)):
                    c.set(x, y, z + w, 'cyan_stained_glass'); c.set(x + e, y, z + w, c.pick({'cyan_stained_glass': 3, 'blue_stained_glass': 1, 'lime_stained_glass': 1}))
            c.box(x + e * 2, -8, z - 2, x + e * 3, 11, z - 2, s)
    # a vault in the shape of an upturned ship
    for z in range(-L - 1, L + 2):
        for x in range(-W - 1, W + 2):
            h = H + round(math.sqrt(max(0, 1 - (x / (W + 2)) ** 2)) * 10)
            for y in range(H, h + 1):
                c.set(x, y, z, c.pick(s) if y > h - 2 or abs(z) >= L or abs(x) >= W else 'air')
        if z % 6 == 0 and abs(z) < L:
            under = lambda x: H - 2 + round(math.sqrt(1 - (x / (W + 2)) ** 2) * 10)
            for x in range(-W + 1, W):  # ribs along the inside of the vault
                c.box(x, min(under(x), under(x - 1 if x < 0 else x + 1) + 1), z, x, under(x), z, 'waxed_oxidized_copper')
    for z in range(-L + 7, L - 6, 6):
        for x in (-8, 8):
            c.box(x, 1, z, x, H + 4, z, 'prismarine_bricks'); c.box(x - 1, 1, z - 1, x + 1, 1, z + 1, 'dark_prismarine'); c.set(x, 6, z, 'sea_lantern')
        for x in ((-6, -3), (3, 6)):
            if 4 < z < L - 6 and c.r.random() < .8:
                c.box(x[0], 1, z, x[1], 1, z, stairs('dark_oak', 'south')); c.box(x[0], 1, z + 3, x[1], 1, z + 3, stairs('dark_oak', 'south'))
    # the bell towers in front, and the way in through a lock with two doors
    for e in (-1, 1):
        c.box(e * 8, 0, L - 2, e * 15, 24, L + 5, s); c.box(e * 9, 1, L - 1, e * 14, 22, L + 4, 'air'); c.box(e * 8 + (0 if e > 0 else 0), 1, L - 1, e * 8, 3, L, 'air') if False else None
        c.box(e * 10, 1, L - 3, e * 11, 3, L - 1, 'air'); c.set(e * 12, 22, L + 1, 'bell[attachment=ceiling,facing=north,powered=false]', {'id': 'minecraft:bell'})
        for y in range(1, 20):
            c.set(e * 14, y, L + 2, f'ladder[facing={"west" if e > 0 else "east"},waterlogged=false]')
        c.box(e * 9, 19, L - 1, e * 14, 19, L + 4, 'dark_oak_planks'); c.set(e * 14, 19, L + 2, f'ladder[facing={"west" if e > 0 else "east"},waterlogged=false]')
        c.chest(e * 10, 20, L + 3, 'sea', 'north'); c.set(e * 11, 10, L + 5, 'sea_lantern')
        for k in range(5):
            q = 4 - k
            c.box(e * 11 - q + (1 if e > 0 else -1) - (0 if e > 0 else 0), 25 + k, L + 1 - q, e * 11 + q + (1 if e > 0 else -1), 25 + k, L + 2 + q, s)
    c.box(-4, 0, L + 2, 4, 7, L + 7, s); c.box(-2, 1, L + 2, 2, 4, L + 6, 'air'); c.box(-1, 1, L - 1, 1, 3, L + 2, 'air')
    c.box(-1, 1, L + 7, 1, 3, L + 7, s); c.gate(0, 1, L + 7, 'south', 'dark_oak'); c.box(-1, 1, L + 1, 1, 3, L + 1, s); c.gate(0, 1, L + 1, 'south', 'dark_oak')
    c.set(0, 4, L + 4, 'sea_lantern'); c.box(-3, 0, L + 8, 3, 0, L + 11, s)
    for q in ((3, L + 8), (-3, L + 8)):
        c.box(q[0], 1, q[1], q[0], 4, q[1], 'prismarine_wall'); c.set(q[0], 5, q[1], 'sea_lantern')
    # the choir
    for k in range(3):
        c.box(-9 + k, 1 + k, -L + 1, 9 - k, 1 + k, -L + 8 - k, 'dark_prismarine')
    c.box(-6, 4, -L + 1, 6, 12, -L + 1, 'dark_oak_planks')
    for x in range(-6, 7):  # organ pipes
        h = 14 - abs(x) // 2 * 1 + (x % 2)
        c.box(x, 7, -L + 2, x, h, -L + 2, 'waxed_copper_block' if x % 2 else 'waxed_exposed_copper')
    c.box(-2, 4, -L + 3, 2, 4, -L + 3, 'note_block[instrument=harp,note=0,powered=false]')
    c.chest(-7, 3, -L + 2, 'sea_treasure', 'south'); c.chest(7, 3, -L + 2, 'sea', 'south')
    c.disc(0, 0, -8, 9, {'prismarine': 2, 'dark_prismarine': 1}); c.disc(0, 0, -8, 4, 'sea_lantern'); c.disc(0, 0, -8, 3, 'dark_prismarine'); c.seal(0, 1, -8, 'prismarine_bricks')
    for q in ((-4, 1, 10), (4, 1, 14), (0, 1, 4)):
        c.guard(*q, 'drowned', 'Drowned Chorister', head='golden_helmet', hand='trident' if not q[0] else 'golden_sword', health=32)
    c.guard(6, 1, 20, 'drowned', 'Drowned Chorister', head='golden_helmet', health=32)
    for _ in range(60):  # weed and coral on the roof
        x, z = c.r.randint(-W, W), c.r.randint(-L, L)
        y = max(k[1] for k in c.b if k[0] == x and k[2] == z) if _ < 24 else None
        if y and c.b[(x, y, z)].split('[')[0] in s:
            c.set(x, y + 1, z, c.r.choice(['brain_coral_block', 'tube_coral_block', 'fire_coral_block', 'seagrass', 'sea_pickle[pickles=3,waterlogged=true]']))
    place('sunken_cathedral', 'Sunken Cathedral', 'It went down whole, and stayed dry. The doors hold the sea back. You can hear singing.', c, land(DEEP, ['deep_ocean', 'deep_cold_ocean', 'deep_lukewarm_ocean']), 'sea', 5, 'colossal', height=on_ground(floor=True), boss='choirmaster', icon='prismarine')


def build():
    colossus(); monolith(); ziggurat(); citadel(); eldertree(); skyhold(); deephold(); cathedral()
