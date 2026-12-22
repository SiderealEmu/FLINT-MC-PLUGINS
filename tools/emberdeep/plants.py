"""What stands and hangs in the biomes: trees, bones, crystals, vents. Each is a few templates."""
import math

from common import NS, Canvas

VARIANTS = {}  # name -> [(template id, size)]


def shape(name, n, draw):
    out = []
    for i in range(n):
        c = Canvas(f'{name}{i}')
        draw(c, i)
        size = c.save(f'{name}/{i + 1}')
        out.append((f'{NS}:{name}/{i + 1}', size))
    VARIANTS[name] = out


def flat(r, k=1.0):
    a = r.random() * math.tau
    return math.cos(a) * k, math.sin(a) * k


def build():
    # Quartz crystals: bundles of leaning needles.
    def crystal(c, i):
        for k in range(3 + i % 4):
            dx, dz = flat(c.r, .15 + .5 * (k > 0))
            h = c.r.randint(5, 9) + (i * 2 if k == 0 else 0)
            a, b = (dx * 2, 0, dz * 2), (dx * h * .8, h, dz * h * .8)
            c.line(a, b, {'quartz_block': 6, 'smooth_quartz': 3, 'white_stained_glass': 2}, 1.1 if k == 0 and i > 1 else 0)
            m = [(a[j] + b[j]) / 2 for j in range(3)]
            c.line(a, m, {'quartz_block': 5, 'calcite': 2}, 1.3 if k == 0 else 0)
            c.set(round(b[0]), h, round(b[2]), 'pearlescent_froglight[axis=y]')
    shape('crystal', 6, crystal)

    # Charred trees: black trunks with embers still in them.
    char = {'polished_basalt[axis=y]': 5, 'basalt[axis=y]': 3, 'blackstone': 4, 'magma_block': 1}

    def charred(c, i):
        h = c.r.randint(8, 13) + i // 2
        lean = flat(c.r, c.r.random() * 2.5)
        top = (lean[0], h, lean[1])
        c.line((0, 0, 0), top, char, 1.2 if h > 11 else 0)
        for k in range(4):
            dx, dz = flat(c.r, 1.6)
            c.line((0, 1, 0), (dx, -1, dz), 'blackstone')
        for k in range(3 + i % 3):
            t = c.r.uniform(.45, .95)
            s = (lean[0] * t, h * t, lean[1] * t)
            dx, dz = flat(c.r, c.r.uniform(2.5, 5))
            e = (s[0] + dx, s[1] + c.r.uniform(1, 4), s[2] + dz)
            c.line(s, e, char)
            if c.r.random() < .5:
                c.set(round(e[0]), round(e[1]) + 1, round(e[2]), 'shroomlight')
    shape('charred_tree', 7, charred)

    # Ash trees: pale snags with a cap of ash.
    def ashen(c, i):
        h = c.r.randint(5, 10)
        wood = {'tuff': 4, 'light_gray_concrete': 2, 'andesite': 3}
        c.line((0, 0, 0), (0, h, 0), wood)
        for k in range(4):
            dx, dz = flat(c.r, c.r.uniform(2, 4))
            y = c.r.uniform(h * .5, h)
            c.line((0, y, 0), (dx, y + 1.5, dz), wood)
    shape('ashen_tree', 5, ashen)

    # Smoking vents.
    def vent(c, i):
        h = 2 + i % 3
        for y in range(-1, h):
            c.disc(0, y, 0, (h - y) * .9 + 1.2, {'basalt[axis=y]': 3, 'tuff': 4, 'blackstone': 2})
        for y in range(-1, h - 1):
            c.set(0, y, 0, 'hay_block[axis=y]' if y == h - 2 else 'magma_block')
        c.set(0, h - 1, 0, 'campfire[facing=north,lit=true,signal_fire=true,waterlogged=false]')
        for x, z in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            c.set(x, h - 1, z, 'basalt[axis=y]')
    shape('vent', 4, vent)

    # Ribs of something huge.
    def ribs(c, i):
        n, r = 3 + i, 6 + i
        for k in range(n):
            z = k * 4
            rr = r * (1 - abs(k - (n - 1) / 2) / n)
            for s in (-1, 1):
                last = None
                for q in range(0, 11):
                    a = math.pi * (q / 10) * .8
                    p = (s * math.sin(a) * rr * .85, rr * 1.7 - (1 - math.cos(a)) * rr, z + c.r.random() * .5)
                    if last:
                        c.line(last, p, 'bone_block[axis=y]')
                    last = p
            if k + 1 < n:
                c.line((0, rr * 1.7, z), (0, r * (1 - abs(k + 1 - (n - 1) / 2) / n) * 1.7, z + 4), 'bone_block[axis=z]', 1.1 if i > 1 else 0)
    shape('ribs', 4, ribs)

    # Standing stones of the dunes, worn thin at the waist.
    def hoodoo(c, i):
        h = 8 + i * 2 + c.r.randint(0, 3)
        bands = ['red_sandstone', 'smooth_red_sandstone', 'orange_terracotta', 'red_terracotta', 'terracotta', 'cut_red_sandstone', 'yellow_terracotta']
        for y in range(-2, h):
            t = y / h
            rad = 1.6 + 1.6 * abs(t - .55) * 2 + (1.2 if y > h - 3 else 0)
            c.disc(round(math.sin(y * .35) * .8), y, 0, rad + c.r.random() * .4, bands[(y // 2 + i) % len(bands)])
    shape('hoodoo', 5, hoodoo)

    # Trees that grow down from the roof.
    def hanging(c, i):
        h = c.r.randint(8, 14)
        stem = 'stripped_warped_stem[axis=y]' if i % 2 else 'mangrove_wood[axis=y]'
        stem = 'warped_stem[axis=y]' if i % 2 else 'crimson_stem[axis=y]'
        leaf = {'moss_block': 9, 'warped_wart_block': 3, 'verdant_froglight[axis=y]': 1}
        c.box(0, 0, 0, 0, h, 0, stem)
        for k in range(4):
            dx, dz = flat(c.r, 1.8)
            c.line((0, h - 1, 0), (dx, h + 1, dz), stem)
        c.blob(0, 1, 0, 3 + i % 3, 2.2, 3 + i % 3, leaf, .45, keep=True)
        for k in range(2 + i % 3):
            dx, dz = flat(c.r, c.r.uniform(3, 5))
            y = c.r.randint(3, h - 3)
            c.line((0, y + 1, 0), (dx, y, dz), stem)
            c.blob(round(dx), y, round(dz), 2.2, 1.4, 2.2, leaf, .5, keep=True)
        for (x, y, z), s in list(c.b.items()):
            if s == 'moss_block' and (x, y - 1, z) not in c.b and c.r.random() < .35:
                n = c.r.randint(1, 4)
                for q in range(1, n + 1):
                    berries = 'true' if c.r.random() < .3 else 'false'
                    c.set(x, y - q, z, f'cave_vines[age=20,berries={berries}]' if q == n else f'cave_vines_plant[berries={berries}]')
    shape('hanging_tree', 8, hanging)

    # Small volcanoes, open and full of lava.
    def cone(c, i):
        h = 6 + i * 2
        for y in range(-3, h):
            rad = 2.4 + (h - y) * .62
            c.disc(0, y, 0, rad + c.r.random() * .5, {'smooth_basalt': 6, 'blackstone': 4, 'magma_block': 2, 'obsidian': 1})
        for y in range(0, h - 1):
            c.disc(0, y, 0, 1.4, 'lava')
        dx, dz = c.r.choice([(1, 0), (-1, 0), (0, 1), (0, -1)])
        c.set(dx * 2, h - 2, dz * 2, 'lava')
        c.set(dx * 3, h - 2, dz * 3, 'air')
    shape('cone', 4, cone)

    # Gold teeth.
    def tooth(c, i):
        h = 5 + i * 2
        for y in range(-2, h):
            c.disc(0, y, 0, max(.3, (h - y) / h * (1.6 + i * .4)), {'blackstone': 6, 'gilded_blackstone': 4, 'raw_gold_block': 1})
        c.set(0, h, 0, 'gold_block')
    shape('gold_tooth', 5, tooth)

    # Spires that weep.
    def spire(c, i):
        h = 10 + i * 3
        lean = flat(c.r, 2.5)
        for y in range(-3, h):
            t = max(0, y) / h
            c.disc(round(lean[0] * t * t), y, round(lean[1] * t * t), max(.4, (1 - t) * (2.3 + i * .25)), {'obsidian': 7, 'crying_obsidian': 3, 'blackstone': 3})
        for k in range(3):
            dx, dz = flat(c.r, 3)
            hh = c.r.randint(2, 5)
            c.line((dx, -2, dz), (dx * 1.3, hh, dz * 1.3), {'obsidian': 2, 'crying_obsidian': 2})
    shape('spire', 5, spire)

    # Ice needles with a cold light inside.
    def needle(c, i):
        h = 7 + i * 3
        for y in range(-3, h):
            t = max(0, y) / h
            c.disc(0, y, 0, max(.3, (1 - t) * (1.8 + i * .35)), {'packed_ice': 7, 'blue_ice': 3})
        c.box(0, 0, 0, 0, max(1, h // 3), 0, 'sea_lantern')
    shape('ice_needle', 5, needle)
