"""What stands in the biomes: trees, crystals, craters, bones, reefs. Each is a few templates."""
import math

import mend
from base import plants
from plants import flat

TAU = math.tau
LOG = 'lastlight:gloam_log[axis=y]'
LEAF = 'lastlight:gloam_leaves'
CAP = 'lastlight:lumen_cap'
ORE = 'lastlight:star_ore'
PALE = 'pale_oak_log[axis=y]'


def shape(name, n, draw):
    """As the kit's, but thin wood holds together and nothing hangs beside what grew."""
    def whole(c, i):
        thick = c.line
        c.line = lambda a, b, s, rad=0.0: thick(a, b, s, rad) if rad or not isinstance(s, str) else mend.rod(c, a, b, s)
        draw(c, i)
        mend.settle(c, 12, 0, None)
    plants.shape(name, n, whole)


def curve(c, a, b, bow, s, rad=0.0, n=8):
    """A bent line from a to b; `bow` is how far its middle is pushed. Gives its points."""
    pts = []
    for i in range(n + 1):
        t = i / n
        k = 4 * t * (1 - t)
        pts.append(tuple(a[j] + (b[j] - a[j]) * t + bow[j] * k for j in range(3)))
    for p, q in zip(pts, pts[1:]):
        c.line(p, q, s, rad)
    return pts


def skull(c, at, s):
    """A dragon's skull, `s` times the size of a small one, looking north."""
    x0, y0, z0 = at
    blob = lambda x, y, z, a, b, d, what: c.blob(round(x0 + x * s), round(y0 + y * s), round(z0 + z * s), a * s, b * s, d * s, what)
    blob(0, 2, 0, 4, 3, 4.5, 'bone_block[axis=y]')
    blob(0, 1.4, -6, 2.7, 1.8, 4.5, 'bone_block[axis=z]')
    blob(0, 1.4, -1, 2.4, 1.6, 3.4, 'air')
    for e in (-1, 1):
        blob(e * 3, 3, -2.6, 1.3, 1.2, 1.6, 'air')
        c.set(round(x0 + e * 2 * s), round(y0 + 3 * s), round(z0 - 1.2 * s), 'crying_obsidian')
        curve(c, (x0 + e * 2.5 * s, y0 + 4 * s, z0 + 2 * s), (x0 + e * 5 * s, y0 + 7 * s, z0 + 7 * s), (e * 1.2, 1.5, 0), 'bone_block[axis=z]', 1.1)
        for k in range(3):
            c.set(round(x0 + e * 1.6 * s), y0, round(z0 + (-9 + k * 2.4) * s), 'quartz_pillar[axis=y]')


def build():
    # Gloamwood: bent trunks, wide dark crowns, and strings of leaves with a light at the end.
    def gloam(c, i):
        h = 7 + i + c.r.randint(0, 2)
        dx, dz = flat(c.r, 1.5 + i * .35)
        top = (dx, h, dz)
        curve(c, (0, -2, 0), top, (-dx * .6, 0, -dz * .6), LOG, 1.2 if i > 3 else 0)
        for _ in range(4 if i > 1 else 2):
            x, z = flat(c.r, 1.7)
            c.line((0, 1, 0), (x, -2, z), LOG)
        crowns = [(top, 3.2 + i * .35)]
        for k in range(i // 2 + 1):
            x, z = flat(c.r, 3.5 + i * .4)
            e = (dx + x, h - c.r.randint(1, 3), dz + z)
            c.line((dx * .6, h * .6, dz * .6), e, LOG)
            crowns.append((e, 2.4 + i * .15))
        for (x, y, z), r in crowns:
            c.blob(round(x), round(y) + 1, round(z), r, 1.7, r, LEAF, .35, keep=True)
        low = {}
        for (x, y, z), s in c.b.items():
            if s == LEAF and y < low.get((x, z), 99):
                low[x, z] = y
        for (x, z), y in sorted(low.items()):
            if c.r.random() < .17 and (x, y - 1, z) not in c.b:
                n = c.r.randint(1, 4)
                for q in range(1, n + 1):
                    c.set(x, y - q, z, LEAF)
                if c.r.random() < .55:
                    c.set(x, y - n - 1, z, CAP)
    shape('gloam_tree', 8, gloam)

    def bush(c, i):
        c.set(0, 0, 0, LOG)
        c.blob(0, 1, 0, 1.6 + i * .4, 1.3, 1.6 + i * .3, LEAF, .3, keep=True)
    shape('gloam_bush', 3, bush)

    # Round pale boulders with moss on top.
    def boulder(c, i):
        r = 1.6 + i * .7
        c.blob(0, 0, 0, r, r * .8, r * 1.1, {'end_stone': 8, 'end_stone_bricks': 1}, .2)
        for (x, y, z), s in list(c.b.items()):
            if (x, y + 1, z) not in c.b and y > 0:
                c.set(x, y, z, 'lastlight:moonmoss')
    shape('boulder', 4, boulder)

    # Great chorus: arches and coils as thick as a tower.
    def coil(c, i):
        flesh = {'purpur_block': 6, 'purple_terracotta': 3, 'magenta_terracotta': 2}
        if i % 2:
            w, h = 10 + i * 2, 9 + i * 2
            pts = [(math.cos(math.pi * t / 12) * w / 2, math.sin(math.pi * t / 12) * h - 2, math.sin(t * .5) * 2) for t in range(13)]
        else:
            pts = [(math.cos(t * .55) * (3.5 - t * .12), t * (1.0 + i * .1) - 2, math.sin(t * .55) * (3.5 - t * .12)) for t in range(16 + i)]
        for p, q in zip(pts, pts[1:]):
            c.line(p, q, flesh, 1.6)
        for p in pts[2::3]:
            x, z = flat(c.r, 2.4)
            c.blob(round(p[0] + x), round(p[1]) + 1, round(p[2] + z), 1.3, 1.3, 1.3, {'amethyst_block': 3, 'pearlescent_froglight[axis=y]': 1}, keep=True)
    shape('coil', 6, coil)

    # Craters: a bowl, a rim of broken rock, and what fell in the middle of it.
    def crater(c, i):
        r = 5 + i * 1.5
        n = int(r) + 3
        rock = {'end_stone': 6, 'blackstone': 3, 'tuff': 2}
        for x in range(-n, n + 1):
            for z in range(-n, n + 1):
                d = math.hypot(x, z) + c.r.random() * .7
                if d > r + 2.4:
                    continue
                floor = round(-(r * .45) * (1 - (d / r) ** 2)) if d < r else 0
                if d < r:
                    for y in range(floor, 5):
                        c.set(x, y, z, 'air')
                    for k in (1, 2):
                        c.set(x, floor - k, z, c.pick({'blackstone': 5, 'magma_block': 1, 'tuff': 3} if d < r * .55 else rock))
                elif c.r.random() < .5:
                    for y in range(0, c.r.choice((1, 1, 1, 2))):
                        c.set(x, y, z, c.pick(rock))
        y = round(-r * .45)
        c.blob(0, y, 0, 1.3 + i * .3, 1.2 + i * .25, 1.3 + i * .3, {'blackstone': 4, ORE: 3, 'obsidian': 2, 'magma_block': 1}, .15)
    shape('crater', 5, crater)

    # Shards of a star, still bright inside.
    def star(c, i):
        for k in range(1 + i % 3):
            dx, dz = flat(c.r, .25 + .35 * (k > 0))
            h = 5 + i * 1.6 - k * 2
            c.line((0, -2, 0), (dx * h, h, dz * h), {'amethyst_block': 4, 'calcite': 2, 'white_stained_glass': 2}, 1.4 if k == 0 and i > 1 else 0)
            c.line((0, -1, 0), (dx * h * .6, h * .6, dz * h * .6), {ORE: 1, 'pearlescent_froglight[axis=y]': 2})
    shape('star_shard', 5, star)

    # Blades of dark glass.
    def blade(c, i):
        glass = {'tinted_glass': 5, 'purple_stained_glass': 4, 'magenta_stained_glass': 2, 'black_stained_glass': 1}
        for k in range(2 + i % 4):
            dx, dz = flat(c.r, .2 + c.r.random() * .5)
            h = c.r.randint(5, 9) + i * 2 - k
            x0, z0 = flat(c.r, k * 1.3)
            a, b = (x0, -2, z0), (x0 + dx * h, h, z0 + dz * h)
            c.line(a, b, glass, 1.3 if i > 2 and k == 0 else 0)
            c.line((a[0] + (abs(dz) > abs(dx)), a[1], a[2] + (abs(dx) >= abs(dz))), tuple(a[j] + (b[j] - a[j]) * .7 + (0 if j == 1 else .6) for j in range(3)), glass)
            c.line(a, tuple(a[j] + (b[j] - a[j]) * .35 for j in range(3)), {'amethyst_block': 3, 'budding_amethyst': 1})
    shape('glass_blade', 7, blade)

    # Dunes.
    def dune(c, i):
        rx, rz = 5 + i * 1.5, 3 + i * .8
        c.blob(0, -1, 0, rx, 2.4 + i * .5, rz, 'lastlight:dust', .06)
        for p in [p for p in c.b if p[1] < -2]:
            del c.b[p]
    shape('dune', 5, dune)

    # What dragons leave: ribs along a spine, or a skull half sunk.
    def bones(c, i):
        if i < 3:
            n, r = 4 + i * 2, 5 + i
            for k in range(n):
                z, rr = k * 3 - n, r * (1 - .7 * abs(k - (n - 1) / 2) / n)
                for s in (-1, 1):
                    last = None
                    for q in range(11):
                        a = math.pi * q / 10 * .82
                        p = (s * math.sin(a) * rr * .9, rr * 1.5 - (1 - math.cos(a)) * rr, z + math.sin(a) * 1.2)
                        if last:
                            c.line(last, p, 'bone_block[axis=y]')
                        last = p
                c.line((0, rr * 1.5, z), (0, rr * 1.5 - .3, z + 3), 'bone_block[axis=z]', 1.1 if i else 0)
        else:
            skull(c, (0, 0, 0), 1 + (i - 3) * .35)
    shape('dragon_bones', 5, bones)

    # Ice.
    def rime(c, i):
        ice = {'packed_ice': 7, 'blue_ice': 3, 'light_blue_stained_glass': 1}
        if i < 4:
            h = 7 + i * 4
            lean = flat(c.r, 1.5 + i * .5)
            for y in range(-3, h):
                t = max(0, y) / h
                c.disc(round(lean[0] * t * t), y, round(lean[1] * t * t), max(.3, (1 - t) * (1.7 + i * .45)), ice)
            c.box(0, 0, 0, 0, h // 3, 0, 'sea_lantern')
        else:
            w = 9 + (i - 4) * 5
            curve(c, (-w / 2, -2, 0), (w / 2, -2, 1), (0, 8 + (i - 4) * 4, 0), ice, 1.7)
    shape('rime_spire', 6, rime)

    # Fangs of the Umbral Reach, veined with sculk.
    def fang(c, i):
        h = 8 + i * 3
        lean = flat(c.r, 2 + i * .6)
        for y in range(-3, h):
            t = max(0, y) / h
            c.disc(round(lean[0] * t ** 2), y, round(lean[1] * t ** 2), max(.4, (1 - t) * (2 + i * .35)), {'lastlight:hushstone': 12, 'sculk': 2, 'blackstone': 2})
    shape('hush_fang', 6, fang)

    # The Void Reef: islets with fans and branches on them, bright as coral.
    def reef(c, i):
        r = 3.2 + i * .7
        c.blob(0, -r * .4, 0, r, r * .55, r, {'end_stone': 8, 'purpur_block': 1}, .12)
        c.blob(0, -r * .8, 0, r * .5, r * .8, r * .5, 'end_stone', .25, keep=True)
        tops = [(x, y, z) for (x, y, z) in c.b if (x, y + 1, z) not in c.b]
        kinds = [('magenta_terracotta', 'pink_terracotta'), ('cyan_terracotta', 'light_blue_terracotta'), ('orange_terracotta', 'yellow_terracotta'), ('purple_terracotta', 'pearlescent_froglight[axis=y]'), ('lime_terracotta', 'verdant_froglight[axis=y]')]
        for k in range(3 + i):
            x, y, z = c.r.choice(tops)
            a, b = c.r.choice(kinds)
            if k % 2:
                for _ in range(3):
                    dx, dz = flat(c.r, 1.6)
                    n = c.r.randint(3, 5)
                    c.line((x, y + 1, z), (x + dx, y + n, z + dz), a)
                    c.set(round(x + dx), y + n + 1, round(z + dz), b)
            else:
                n = c.r.randint(2, 3)
                for u in range(-n, n + 1):
                    for v in range(0, 2 * n):
                        if math.hypot(u, v - n + .5) <= n + .2 and c.r.random() < .85:
                            c.set(x + u, y + 1 + v, z, a if math.hypot(u, v - n) < n - 1 else b)
                c.set(x, y + 1, z, a)
    shape('reef_islet', 7, reef)

    # Shrooms that light the hollows.
    def shroom(c, i):
        h = 3 + i * 2 + c.r.randint(0, 1)
        dx, dz = flat(c.r, i * .4)
        c.line((0, -1, 0), (dx, h, dz), 'mushroom_stem', 1.1 if i > 3 else 0)
        r = 2 + i * .55
        for k in range(2 + i // 3):
            for x in range(-9, 10):
                for z in range(-9, 10):
                    d = math.hypot(x, z)
                    if d <= r - k * .9 and (k or d > r - 1.7):
                        c.set(round(dx) + x, h + k, round(dz) + z, CAP if (k == 0 or c.r.random() < .3) else c.pick({'blue_terracotta': 1, 'cyan_terracotta': 2}))
        c.disc(round(dx), h + 1 + i // 3, round(dz), max(1, r - 1), {'cyan_terracotta': 3, 'blue_terracotta': 1})
    shape('lumen_shroom_tree', 6, shroom)

    # Trees of the high isles: white bark, blossom like clouds.
    def cloud(c, i):
        h = 5 + i
        dx, dz = flat(c.r, 1.5)
        curve(c, (0, -1, 0), (dx, h, dz), (dx, 0, -dz), PALE)
        leaf = {'cherry_leaves[distance=1,persistent=true,waterlogged=false]': 5, 'flowering_azalea_leaves[distance=1,persistent=true,waterlogged=false]': 1}
        for k in range(3 + i // 2):
            x, z = flat(c.r, c.r.uniform(0, 2.6))
            c.blob(round(dx + x), h + c.r.randint(-1, 1), round(dz + z), 2.4, 1.5, 2.4, leaf, .3, keep=True)
    shape('cloud_tree', 5, cloud)

    # A pond on an isle. Its water runs over one side.
    def pond(c, i):
        r = 3 + i
        for x in range(-r - 1, r + 2):
            for z in range(-r - 1, r + 2):
                d = math.hypot(x, z)
                if d <= r + .9:
                    c.set(x, -2, z, 'end_stone')
                    c.set(x, -1, z, 'end_stone')
                    c.set(x, 0, z, 'water[level=0]' if d <= r - .4 else 'lastlight:moonmoss')
                    if d <= r - 1.6:
                        c.set(x, -1, z, 'water[level=0]' if c.r.random() < .9 else 'sea_lantern')
    shape('isle_pond', 3, pond)
