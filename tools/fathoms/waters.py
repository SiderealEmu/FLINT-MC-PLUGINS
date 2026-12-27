"""The nine sea biomes of Fathoms: their water and light, the ground, and what grows and stands
on it. All shapes are drawn here, block by block, from vanilla's blocks.

Where each biome lies is said in `shared/seas/src/lib.rs`.
"""
import gzip, io, json, math, random, zlib

from base import NS, VANILLA, crumble, knit
import common
from common import FILES, Byte, mc, put, state

TAU = math.tau
BIOMES = {}  # id -> title
ROCKS, PLANTS = 2, 9  # the game's steps of generation: "local modifications", "vegetal decoration"
FLOOR = {'type': 'minecraft:heightmap', 'heightmap': 'OCEAN_FLOOR_WG'}
TOP = {'type': 'minecraft:heightmap', 'heightmap': 'WORLD_SURFACE_WG'}
SQUARE, HERE = {'type': 'minecraft:in_square'}, {'type': 'minecraft:biome'}


# ---------------------------------------------------------------- how much and where
def rate(n):
    """So many a chunk; below one, one in so many chunks."""
    if n < 1:
        return {'type': 'minecraft:rarity_filter', 'chance': round(1 / n)}
    if n == int(n):
        return {'type': 'minecraft:count', 'count': int(n)}
    part = round((n % 1) * 100)
    return {'type': 'minecraft:count', 'count': {'type': 'minecraft:weighted_list', 'distribution': [{'data': int(n), 'weight': 100 - part}, {'data': int(n) + 1, 'weight': part}]}}


def up(n):
    """Offsets of the game reach 16 blocks at most."""
    out = []
    while n:
        k = max(-16, min(16, n))
        out.append({'type': 'minecraft:offset', 'x': 0, 'y': k, 'z': 0})
        n -= k
    return out


def spread(n):
    around = {'type': 'minecraft:trapezoid', 'min': -n, 'max': n, 'plateau': 0}
    return {'type': 'minecraft:offset', 'x': around, 'y': 0, 'z': around}


def even(a, b):
    return {'type': 'minecraft:uniform', 'min_inclusive': a, 'max_inclusive': b}


def only(blocks, dy=0):
    p = {'type': 'minecraft:matching_blocks', 'blocks': blocks}
    if dy:
        p['offset'] = [0, dy, 0]
    return {'type': 'minecraft:block_predicate_filter', 'predicate': p}


WET = only('minecraft:water')


def under(h):
    """Only where there is still water `h` blocks above the floor."""
    return up(h) + [WET] + up(-h)


def mix(m):
    if isinstance(m, str):
        return state(m)
    return {'type': 'minecraft:weighted', 'entries': [{'data': state(s), 'weight': w} for s, w in m.items()]}


# ---------------------------------------------------------------- the shapes
class Shape(common.Canvas):
    """0 0 0 is the first block above the ground. Nothing may be farther than 15 blocks from the
    middle: a feature can only write into the chunks around its own."""

    def reach(self):
        return max(max(abs(p[0]), abs(p[2])) for p in self.b)


def save(biome, name, draw, variants):
    """The templates of a shape, and the feature that picks one of them."""
    out = []
    for n in range(variants):
        c = Shape(zlib.crc32(f'{biome}/{name}/{n}'.encode()))
        draw(c, c.r)
        knit(c)
        assert c.b and c.reach() <= 15, (biome, name, c.reach())
        lo, hi = c.size()
        size = [hi[i] - lo[i] + 1 for i in range(3)]
        assert max(size) <= 48 or name in ('titan', 'smoker', 'spire'), (name, size)
        file = f'{biome}/{name}_{n + 1}'
        data, _ = c.template()
        FILES[f'{NS}/structure/{file}.nbt'] = data
        common.SAVED.append((file, c))
        # The feature puts a template's middle at the place, and its lowest layer.
        out.append({'feature': {'type': 'minecraft:template', 'templates': [{'data': {'id': f'{NS}:{file}'}, 'weight': 1}]}, 'placement': up(lo[1])})
    return {'type': 'minecraft:simple_random_selector', 'features': out}


class Biome:
    def __init__(self, id, title, like, water, fog, ground, sky=None, clear=72, particles=None, temperature=.5, keep=(), spawns=None):
        """`keep`: features of the vanilla biome in the last step that stay. `clear`: how far one
        sees under water, in blocks (96 is usual)."""
        self.id = id
        BIOMES[id] = title
        b = json.load(open(f'{VANILLA}/worldgen/biome/{like}.json'))
        a = b['attributes']
        b['effects']['water_color'] = water
        b['temperature'] = temperature
        a['minecraft:visual/water_fog_color'] = fog
        # (Plain numbers, which Bedrock's fog is made from as well. Daybreak's shaders go by the start.)
        a['minecraft:visual/water_fog_start_distance'] = -clear / 12
        a['minecraft:visual/water_fog_end_distance'] = clear
        if particles:
            a['minecraft:visual/ambient_particles'] = {'argument': [{'particle': {'type': mc(particles[0])}, 'probability': particles[1]}], 'modifier': 'append'}
        if spawns:
            m = a['minecraft:gameplay/natural_mob_spawns']['argument']['spawns_by_category']
            m.update(spawns)
        plants = b['features'][PLANTS]
        b['features'][PLANTS] = [f for f in plants if f == 'minecraft:glow_lichen' or f[10:] in keep]
        self.b, self.like, self.n = b, like, 0
        GROUNDS.append((id, ground))
        for t in TAGS_OF(like):
            TAGS.setdefault(t, []).append(f'{NS}:{id}')

    def add(self, step, name, feature, *placement):
        flat = []
        for p in placement:
            flat += p if isinstance(p, list) else [p]
        path = f'{self.id}/{self.n}_{name}'
        self.n += 1
        put(f'{NS}/worldgen/placed_feature/{path}', {'feature': feature, 'placement': flat + [HERE]})
        self.b['features'][step].append(f'{NS}:{path}')
        return self

    def shape(self, n, name, draw, variants=4, over=0, on=FLOOR, lift=0):
        """`over`: how much water must stand over the floor for it to fit."""
        return self.add(ROCKS, name, save(self.id, name, draw, variants), rate(n), SQUARE, on, *([under(over)] if over else []), up(lift))

    def plant(self, n, name, feature, group=1, wide=7):
        around = [{'type': 'minecraft:count', 'count': group}, spread(wide)] if group > 1 else []
        return self.add(PLANTS, name, feature, rate(n), SQUARE, *around, {'type': 'minecraft:heightmap', 'heightmap': 'OCEAN_FLOOR'}, WET)

    def simple(self, n, name, blocks, group=1, wide=7):
        """Single blocks that stand in the water on firm ground."""
        firm = {'type': 'minecraft:block_predicate_filter', 'predicate': {'type': 'minecraft:has_sturdy_face', 'direction': 'up', 'offset': [0, -1, 0]}}
        around = [{'type': 'minecraft:count', 'count': group}, spread(wide)] if group > 1 else []
        return self.add(PLANTS, name, {'type': 'minecraft:simple_block', 'to_place': mix(blocks)}, rate(n), SQUARE, *around, {'type': 'minecraft:heightmap', 'heightmap': 'OCEAN_FLOOR'}, WET, firm)

    def kelp(self, n, lo, hi):
        column = {'type': 'minecraft:block_column', 'direction': 'up', 'prioritize_tip': True, 'allowed_placement': {'type': 'minecraft:matching_blocks', 'blocks': 'minecraft:water'},
                  'layers': [{'height': even(lo, hi), 'provider': state('kelp_plant')}, {'height': 1, 'provider': state('kelp[age=25]')}]}
        firm = {'type': 'minecraft:block_predicate_filter', 'predicate': {'type': 'minecraft:has_sturdy_face', 'direction': 'up', 'offset': [0, -1, 0]}}
        return self.add(PLANTS, 'kelp', column, rate(n), SQUARE, {'type': 'minecraft:heightmap', 'heightmap': 'OCEAN_FLOOR'}, WET, firm)

    def patch(self, n, block, lo, hi, of):
        return self.add(ROCKS, 'patch', {'type': 'minecraft:disk', 'half_height': 1, 'radius': even(lo, hi), 'state_provider': state(block), 'target': {'type': 'minecraft:matching_blocks', 'blocks': [mc(b) for b in of]}},
                        rate(n), SQUARE, FLOOR, up(-1))

    def done(self):
        put(f'{NS}/worldgen/biome/{self.id}', self.b)


GROUNDS, TAGS = [], {}


def TAGS_OF(like):
    import glob, os
    top = f'{VANILLA}/tags/worldgen/biome/'
    for f in sorted(glob.glob(top + '**/*.json', recursive=True)):
        if 'minecraft:' + like in json.load(open(f))['values']:
            yield os.path.relpath(f, top)[:-5]


# ---- small helpers for the drawings
def lean(c, r, h, base, tip, s, foot=-3, bend=.18, x=0, z=0):
    """A column that narrows and leans: gives the middle of its top."""
    a, k = r.random() * TAU, r.random() * bend
    px, pz = x, z
    for y in range(foot, h):
        t = max(0, y) / h
        q = base + (tip - base) * t ** .8
        px, pz = x + math.cos(a) * k * max(0, y), z + math.sin(a) * k * max(0, y)
        n = int(q) + 1
        for dx in range(-n, n + 1):
            for dz in range(-n, n + 1):
                if math.hypot(dx, dz) <= q + .3 * math.sin(math.atan2(dz, dx) * 3 + y * .3):
                    c.set(round(px) + dx, y, round(pz) + dz, c.pick(s))
    return round(px), round(pz)


def boulder(s, lo, hi, tops=None):
    def draw(c, r):
        q = r.uniform(lo, hi)
        c.blob(0, q * .35, 0, q, q * .75, q * r.uniform(.7, 1.1), s, .3)
        if tops:
            crown(c, r, tops, .3)
    return draw


def crown(c, r, what, share, only_up=True):
    """Something on top of blocks that have nothing over them."""
    for (x, y, z) in [p for p in c.b if (p[0], p[1] + 1, p[2]) not in c.b and p[1] >= 0]:
        if r.random() < share:
            c.set(x, y + 1, z, c.pick(what))


def bone(axis):
    return f'bone_block[axis={axis}]'


# ================================================================ the nine
def abyssal_plain():
    ooze = {'clay': 5, 'light_gray_concrete_powder': 2, 'gravel': 1}
    b = Biome('abyssal_plain', 'Abyssal Plain', 'deep_ocean', '#1d3f73', '#04091c', ['light_gray_concrete_powder:0.25..9', 'mud:-0.5..-0.2', 'gravel:-9..-0.75', 'clay'], clear=64, particles=('white_ash', .01))

    def nodules(c, r):  # lumps of metal that lie about on the ooze
        for _ in range(r.randint(5, 11)):
            c.set(r.randint(-5, 5), 0, r.randint(-5, 5), r.choice(['polished_basalt[axis=y]', 'polished_blackstone', 'smooth_basalt', 'raw_iron_block', 'raw_copper_block', 'smooth_basalt']))

    def glass_sponge(c, r):  # a pale stem with a cup
        h = r.randint(4, 9)
        for y in range(-1, h):
            c.set(0, y, 0, 'calcite')
        for y, q in ((h, 1.2), (h + 1, 2.2), (h + 2, 2.4)):
            c.disc(0, y, 0, q, 'white_stained_glass' if y > h else 'calcite', hollow=y > h)
        c.set(0, h + 1, 0, 'end_rod[facing=up]')

    def mound(c, r):
        q = r.randint(6, 11)
        for x in range(-q, q + 1):
            for z in range(-q, q + 1):
                h = 4.5 * (1 - math.hypot(x, z) / q) + r.random() * .6
                for y in range(-2, int(h)):
                    c.set(x, y, z, c.pick(ooze))
        c.set(0, 4, 0, 'mud')
    b.shape(.3, 'mound', mound).shape(.5, 'boulder', boulder({'tuff': 4, 'deepslate': 2, 'smooth_basalt': 1}, 1.6, 4.2)).shape(.5, 'nodules', nodules).shape(.35, 'glass_sponge', glass_sponge)
    b.simple(.6, 'pickles', {'sea_pickle[pickles=1,waterlogged=true]': 3, 'sea_pickle[pickles=2,waterlogged=true]': 2}, 5, 4).simple(1, 'dead', {'dead_tube_coral_fan[waterlogged=true]': 2, 'dead_horn_coral[waterlogged=true]': 1}, 4, 5)
    b.done()


LAMPS = ['verdant_froglight[axis=y]', 'ochre_froglight[axis=y]', 'pearlescent_froglight[axis=y]', 'sea_lantern', 'shroomlight']


def lantern_deep():
    b = Biome('lantern_deep', 'Lantern Deep', 'deep_lukewarm_ocean', '#173a6e', '#080c33', ['sculk:0.45..9', 'blackstone:-9..-0.6', 'mud:-0.6..-0.05', 'black_concrete_powder'], clear=90, particles=('glow', .004))

    def polyp(c, r):  # a stem with a bowl of light, arms round it
        h, lamp = r.randint(5, 14), r.choice(LAMPS[:4])
        x, z = lean(c, r, h, 1.1, .4, {'warped_hyphae[axis=y]': 3, 'stripped_warped_hyphae[axis=y]': 1}, bend=.25)
        c.blob(x, h + 1, z, 2.1, 1.8, 2.1, lamp, .15)
        for k in range(6):
            a = k / 6 * TAU + r.random() * .5
            for t in range(1, r.randint(3, 5)):
                c.set(x + round(math.cos(a) * (2 + t * .5)), h + 1 + t, z + round(math.sin(a) * (2 + t * .5)), 'warped_wart_block' if t < 3 else lamp)

    def fan(c, r):  # a flat fan, veined with light
        q, a = r.randint(5, 8), r.random() * TAU
        lamp = r.choice(LAMPS[1:4])
        for u in range(-q, q + 1):
            for v in range(0, int(q * 1.3)):
                d = math.hypot(u, v - 1)
                if d <= q and r.random() > .08:
                    vein = abs(math.sin(math.atan2(v + 1, u) * 5)) < .22
                    c.set(round(math.cos(a) * u), v, round(math.sin(a) * u), lamp if vein and v > 2 else 'purpur_block' if d < q - 1 else 'magenta_terracotta')
        c.box(0, -3, 0, 0, 1, 0, 'purpur_pillar[axis=y]')

    def lily(c, r):  # three bells on one foot
        for _ in range(3):
            x, z = lean(c, r, h := r.randint(3, 8), .5, .3, 'prismarine', bend=.7, x=r.randint(-2, 2), z=r.randint(-2, 2))
            c.disc(x, h, z, 1.5, 'amethyst_block'); c.set(x, h - 1, z, r.choice(LAMPS))
    b.shape(1.4, 'polyp', polyp, 6).shape(.5, 'fan', fan, 5).shape(1, 'lily', lily, 5).shape(.5, 'boulder', boulder({'blackstone': 4, 'basalt[axis=y]': 1, 'gilded_blackstone': .15}, 1.5, 4, {'sea_pickle[pickles=3,waterlogged=true]': 1}))
    b.simple(3, 'pickles', {f'sea_pickle[pickles={n},waterlogged=true]': 5 - n for n in (1, 2, 3, 4)}, 7, 6)
    b.done()


def smoker_fields():
    b = Biome('smoker_fields', 'Smoker Fields', 'deep_ocean', '#2b4a4d', '#0c1212', ['magma_block:-0.04..0.05', 'black_concrete_powder:0.35..9', 'basalt:-9..-0.4', 'blackstone:0.05..0.35', 'smooth_basalt'], clear=36, temperature=.8, particles=('ash', .02))
    rock = {'basalt[axis=y]': 5, 'smooth_basalt': 3, 'blackstone': 3, 'raw_copper_block': .25, 'raw_iron_block': .25, 'yellow_terracotta': .4}

    def smoker(c, r):
        for k in range(r.randint(1, 3)):
            h = r.randint(9, 15) if k else r.randint(16, 34)
            x0, z0 = (0, 0) if not k else (r.choice([-5, 5]), r.randint(-4, 4))
            x, z = lean(c, r, h, 2.2 + h * .06, 1.3, rock, bend=.1, x=x0, z=z0)
            c.set(x, h - 1, z, 'magma_block'); c.set(x, h - 2, z, 'magma_block')
            for a in range(4):  # shelves where the hot water leaks
                y = r.randint(3, h - 2)
                c.disc(x0 + round((x - x0) * y / h), y, z0 + round((z - z0) * y / h), 3 + h * .03, {'basalt[axis=y]': 2, 'yellow_terracotta': 1, 'orange_terracotta': 1})
        crown(c, r, {'bubble_coral_fan[waterlogged=true]': 0.0001, 'sea_pickle[pickles=1,waterlogged=true]': 1}, .02)

    def worms(c, r):  # a thicket of tube worms: white tubes, red plumes
        for _ in range(r.randint(14, 26)):
            x, z = round(r.gauss(0, 2.6)), round(r.gauss(0, 2.6))
            h = r.randint(1, 5)
            c.box(x, 0, z, x, h - 1, z, bone('y'))
            c.set(x, h, z, r.choice(['red_wool', 'red_wool', 'fire_coral[waterlogged=true]', 'fire_coral_block']))

    def crust(c, r):
        for _ in range(3):
            c.disc(r.randint(-4, 4), -1, r.randint(-4, 4), r.uniform(1.5, 3.5), {'yellow_terracotta': 3, 'orange_terracotta': 2, 'raw_copper_block': .5, 'magma_block': 1})
    b.shape(.55, 'smoker', smoker, 7, over=36).shape(.45, 'low', lambda c, r: lean(c, r, r.randint(5, 9), 2.6, 1, rock), 5).shape(1.2, 'worms', worms, 5).shape(1.5, 'crust', crust)
    b.done()


def whalefall_flats():
    b = Biome('whalefall_flats', 'Whalefall Flats', 'deep_ocean', '#2f5f84', '#0b1b30', ['gravel:-9..-0.55', 'clay:0.3..0.6', 'sand'], particles=('white_ash', .008))

    def ribs(c, r):
        n, q, along = r.randint(4, 7), r.randint(4, 6), r.random() < .5
        at = (lambda u, y, v, s: c.set(u, y, v, s)) if along else (lambda u, y, v, s: c.set(v, y, u, s))
        for i in range(-n * 2, n * 2 + 1):
            at(i, 0, 0, bone('x' if along else 'z'))
            if i % 3 == 0 and r.random() > .1:
                k = q * (1 - (i / (n * 2.6)) ** 2)
                for e in (-1, 1):
                    end = r.uniform(1.6, 2.7)
                    for t in range(int(k * 4)):
                        a = t / (k * 4) * end
                        at(i, round(math.sin(a) * k * 1.25), e * round((1 - math.cos(a)) * k * .75 + .6 * math.sin(a)), bone('y'))

    def skull(c, r):
        c.blob(0, 1, 0, 3.4, 2.4, 3, bone('y'), .1); c.blob(4, 0, 0, 4, 1.4, 1.8, bone('x'), .1)
        for z in (-2, 2):
            c.box(1, 1, z, 1, 1, z + (1 if z > 0 else -1), 'water[level=0]')
        for x in range(-1, 9):
            for z in (-3, 3):
                c.set(x, -1, z, bone('x'))
        crown(c, r, {'sea_pickle[pickles=2,waterlogged=true]': 1}, .08)

    def spine(c, r):
        for x in range(-13, 14, 2):
            y = round(1.2 * math.sin(x * .3))
            c.box(x, min(y, 0), round(2 * math.sin(x * .17)), x, y, round(2 * math.sin(x * .17)), bone('x'))
            if r.random() < .6:
                c.set(x, y + 1, round(2 * math.sin(x * .17)), bone('y'))
    b.shape(.3, 'ribs', ribs, 6).shape(.12, 'skull', skull, 3).shape(.2, 'spine', spine, 3).shape(.35, 'boulder', boulder({'andesite': 3, 'stone': 2, 'tuff': 1}, 1.4, 3))
    b.plant(1, 'grass', 'minecraft:seagrass_short', 18).simple(1, 'pickles', {'sea_pickle[pickles=1,waterlogged=true]': 1, 'sea_pickle[pickles=3,waterlogged=true]': 1}, 4, 4)
    b.done()


def titan_kelp_forest():
    b = Biome('titan_kelp_forest', 'Titan Kelp Forest', 'deep_cold_ocean', '#2c7a66', '#0a3a30', ['moss_block:0.4..9', 'gravel:-9..-0.35', 'clay:-0.1..0', 'sand'], clear=52)
    blade = {'jungle_leaves[distance=1,persistent=true,waterlogged=true]': 3, 'azalea_leaves[distance=1,persistent=true,waterlogged=true]': 1}

    def titan(high):
        def draw(c, r):
            h = high - r.randint(0, 4)
            a, sway = r.random() * TAU, r.uniform(.6, 1.6)
            for y in range(-3, h):
                x, z = round(math.cos(a + y * .05) * sway * math.sin(y * .16)), round(math.sin(a + y * .05) * sway * math.sin(y * .16))
                for dx, dz in ((0, 0), (1, 0), (0, 1), (1, 1)):
                    c.set(x + dx, y, z + dz, c.pick({'jungle_wood[axis=y]': 3, 'mossy_cobblestone': .0001, 'moss_block': 1, 'dried_kelp_block': 1}))
                if y > 4 and y % 5 == 0:
                    t = r.random() * TAU
                    for k in (0, 1, 2):
                        c.b.setdefault((x + round(math.cos(t) * k), y, z + round(math.sin(t) * k)), c.pick(blade))
                    c.set(x + round(math.cos(t) * 2), y, z + round(math.sin(t) * 2), 'ochre_froglight[axis=y]')  # the float at the foot of a blade
                    for k in range(3, r.randint(6, 9)):
                        for w in (0, 1):
                            c.set(x + round(math.cos(t) * k) + w * (abs(math.sin(t)) > .5), y + round(1.4 * math.sin(k * .5)) - k // 5, z + round(math.sin(t) * k) + w * (abs(math.cos(t)) > .5), c.pick(blade))
            for k in range(8):  # the holdfast
                t = k / 8 * TAU
                c.line((0, 1, 0), (round(math.cos(t) * 4), -2, round(math.sin(t) * 4)), 'jungle_wood[axis=y]')
            for _ in range(30):
                q = r.uniform(0, 4)
                t = r.random() * TAU
                c.set(round(math.cos(t) * q), h + r.randint(-2, 0), round(math.sin(t) * q), c.pick(blade))
            knit(c); crumble(c, 'jungle_leaves', 'azalea_leaves', fill=None)
        return draw
    # The tallest that still ends under water.
    for h, n in ((22, .55), (34, .6), (46, .6)):
        b.shape(n, f'titan_{h}' if h < 40 else 'titan', titan(h), 3, over=h + 1)
    b.shape(.6, 'boulder', boulder({'mossy_cobblestone': 3, 'stone': 2, 'andesite': 1, 'moss_block': 1}, 1.6, 3.8))
    b.kelp(26, 8, 34).plant(1.5, 'grass', 'minecraft:seagrass_short', 24).simple(1, 'moss', {'sea_pickle[pickles=2,waterlogged=true]': 1}, 3, 5)
    b.done()


CORALS = ['tube', 'brain', 'bubble', 'fire', 'horn']


def pearl_shoals():
    fish = {'water_ambient': [{'type': 'minecraft:tropical_fish', 'count': 8, 'weight': 25}, {'type': 'minecraft:pufferfish', 'count': 1, 'weight': 3}]}
    b = Biome('pearl_shoals', 'Pearl Shoals', 'lukewarm_ocean', '#5fd3e8', '#2f9ec0', ['calcite:0.55..0.75', 'white_concrete_powder:0.05..0.3', 'sand'], clear=136, temperature=.8, spawns=fish)

    def clam(c, r):  # open, a pearl in it
        e = r.choice([-1, 1])
        turn = r.random() < .5
        at = (lambda x, y, z, s: c.set(x, y, z, s)) if turn else (lambda x, y, z, s: c.set(z, y, x, s))
        for x in range(-3, 4):
            for z in range(-3, 4):
                if math.hypot(x * .85, z) <= 3.1:
                    at(x, -1, z, 'calcite'); at(x, 0, z, 'pink_terracotta' if math.hypot(x * .85, z) < 2.2 else ('smooth_quartz' if (x + 9) % 2 else 'calcite'))
                    lift = 1 + round((3 - e * z) * .75)
                    at(x, lift, z, 'smooth_quartz' if (x + 9) % 2 else 'calcite')
        for x in range(-2, 3):
            at(x, 1, e * 3, 'calcite')
        at(0, 1, 0, 'pearlescent_froglight[axis=y]')

    def bush(c, r):
        k = r.choice(CORALS)
        for _ in range(r.randint(3, 6)):
            a, h = r.random() * TAU, r.randint(3, 6)
            c.line((0, -1, 0), (round(math.cos(a) * 3), h, round(math.sin(a) * 3)), f'{k}_coral_block')
        crown(c, r, {f'{k}_coral[waterlogged=true]': 2, f'{k}_coral_fan[waterlogged=true]': 2}, .5)

    def table(c, r):
        k, h = r.choice(CORALS), r.randint(3, 5)
        c.box(0, -1, 0, 0, h, 0, f'{k}_coral_block'); c.disc(0, h, 0, r.uniform(2.5, 4.4), f'{k}_coral_block'); crown(c, r, {f'{k}_coral[waterlogged=true]': 1, f'{k}_coral_fan[waterlogged=true]': 1, 'sea_pickle[pickles=3,waterlogged=true]': .5}, .25)
    b.shape(.3, 'clam', clam).shape(1.2, 'bush', bush, 8).shape(.8, 'table', table, 6).shape(.3, 'boulder', boulder({'calcite': 3, 'sandstone': 2, 'smooth_sandstone': 1}, 1.4, 2.8))
    b.plant(1, 'grass', 'minecraft:seagrass_short', 20).simple(1, 'pickles', {'sea_pickle[pickles=2,waterlogged=true]': 1, 'sea_pickle[pickles=4,waterlogged=true]': 1}, 5, 5)
    b.done()


def drowned_wood():
    b = Biome('drowned_wood', 'Drowned Wood', 'ocean', '#4b6b52', '#1c3327', ['moss_block:0.35..9', 'mud:-9..-0.3', 'coarse_dirt:-0.3..-0.05', 'rooted_dirt'], clear=28)

    def snag(c, r):  # a dead tree that still stands
        h = r.randint(8, 15)
        log = r.choice(['dark_oak', 'spruce', 'stripped_dark_oak'])
        x, z = lean(c, r, h, 1.2, .4, f'{log}_wood[axis=y]', bend=.16)
        for k in range(r.randint(4, 7)):
            a, y = r.random() * TAU, r.randint(h // 2, h - 1)
            t = y / h
            n = r.randint(3, 6)
            c.line((x * t, y, z * t), (x * t + math.cos(a) * n, y + r.randint(1, 3), z * t + math.sin(a) * n), f'{log}_wood[axis=y]')
        for k in range(5):
            a = k / 5 * TAU
            c.line((0, 1, 0), (math.cos(a) * 3.6, -2, math.sin(a) * 3.6), f'{log}_wood[axis=y]')
        for (px, py, pz) in list(c.b):  # weed that hangs from the boughs
            if py > 4 and (px, py - 1, pz) not in c.b and r.random() < .35:
                c.set(px, py - 1, pz, 'hanging_roots[waterlogged=true]')

    def fallen(c, r):
        n, along = r.randint(5, 9), r.random() < .5
        for i in range(-n, n + 1):
            for u, v in ((0, 0), (0, 1), (1, 0), (1, 1)):
                c.set(*((i, v, u) if along else (u, v, i)), f'dark_oak_log[axis={"x" if along else "z"}]')
        crown(c, r, {'moss_carpet': .0001, 'sea_pickle[pickles=1,waterlogged=true]': 1, 'seagrass': .0001}, .1)

    def tangle(c, r):
        for _ in range(6):
            a, q = r.random() * TAU, r.uniform(2, 5)
            c.line((0, r.randint(1, 4), 0), (math.cos(a) * q, -1, math.sin(a) * q), 'mangrove_roots[waterlogged=true]')
        c.box(0, 1, 0, 0, 5, 0, 'mangrove_wood[axis=y]')
    b.shape(1.7, 'snag', snag, 8, over=8).shape(.5, 'fallen', fallen).shape(.7, 'tangle', tangle).shape(.4, 'boulder', boulder({'mossy_cobblestone': 3, 'cobblestone': 2, 'moss_block': 1}, 1.3, 2.8))
    b.plant(2, 'grass', 'minecraft:seagrass_short', 30).kelp(5, 3, 12)
    b.done()


def frost_deep():
    b = Biome('frost_deep', 'Frost Deep', 'deep_frozen_ocean', '#3b6fb8', '#123060', ['snow_block:0.3..9', 'packed_ice:-0.12..0.02', 'gravel:-9..-0.4', 'light_blue_concrete_powder:-0.4..-0.3', 'gravel'], clear=88, temperature=0, particles=('snowflake', .003))
    ice = {'packed_ice': 4, 'blue_ice': 2}

    def spire(c, r):
        for k in range(r.randint(2, 4)):
            h = r.randint(7, 14) if k else r.randint(15, 34)
            lean(c, r, h, 1.6 + h * .07, .3, ice, bend=.35 if k else .12, x=r.randint(-4, 4) if k else 0, z=r.randint(-4, 4) if k else 0)

    def flower(c, r):  # a frost flower: flat blades from one point
        for k in range(8):
            a = k / 8 * TAU
            for t in range(1, r.randint(5, 8)):
                c.set(round(math.cos(a) * t), round(t * .75), round(math.sin(a) * t), 'blue_ice' if t < 4 else 'light_blue_stained_glass')
        c.blob(0, 0, 0, 1.5, 1.3, 1.5, 'blue_ice'); c.set(0, 2, 0, 'sea_lantern')

    def arch(c, r):
        n, h = r.randint(8, 12), r.randint(9, 15)
        for i in range(60):
            t = i / 59
            c.blob(round(n * (2 * t - 1)), round(h * math.sin(t * math.pi)) - 1, round(2 * math.sin(t * 5)), 2, 2, 2, ice, .2, keep=True)
    b.shape(.5, 'spire', spire, 6, over=35).shape(.7, 'low', lambda c, r: [lean(c, r, r.randint(5, 10), 1.7, .3, ice, bend=.5, x=r.randint(-3, 3), z=r.randint(-3, 3)) for _ in range(3)], 4).shape(.35, 'flower', flower, 3).shape(.14, 'arch', arch)
    b.shape(.4, 'boulder', boulder({'packed_ice': 2, 'snow_block': 2, 'stone': 2}, 1.5, 4))
    b.done()


def sargasso_sea():
    b = Biome('sargasso_sea', 'Sargasso Sea', 'deep_lukewarm_ocean', '#3f9a8c', '#1a5a55', ['gravel:-9..-0.45', 'clay:0.4..0.7', 'sand'], temperature=.7, clear=44, keep=('seagrass_deep_warm', 'kelp_warm'))
    weed = {'azalea_leaves[distance=1,persistent=true,waterlogged=true]': 5, 'flowering_azalea_leaves[distance=1,persistent=true,waterlogged=true]': 1, 'mangrove_leaves[distance=1,persistent=true,waterlogged=true]': 3}

    def mat(c, r):  # 0 is the water's top block
        q = r.uniform(5, 11)
        k = [r.random() * TAU for _ in range(3)]
        n = int(q) + 1
        for x in range(-n, n + 1):
            for z in range(-n, n + 1):
                a = math.atan2(z, x)
                e = q * (.8 + .14 * math.sin(a * 2 + k[0]) + .1 * math.sin(a * 5 + k[1]))
                d = math.hypot(x, z)
                if d <= e and r.random() > .12 + .3 * (d / e) ** 3:
                    c.set(x, 0, z, c.pick(weed) if d < e - 1 or r.random() < .6 else 'water[level=0]')
                    if d < e * .75 and r.random() < .5:
                        c.set(x, -1, z, c.pick(weed))
                    if r.random() < .1:  # streamers
                        for y in range(1, r.randint(3, 11)):
                            c.set(x, -y, z, 'mangrove_roots[waterlogged=true]' if y < 3 else 'jungle_leaves[distance=1,persistent=true,waterlogged=true]')
                    if c.get(x, 0, z) and 'leaves' in c.get(x, 0, z) and r.random() < .22:
                        c.set(x, 1, z, r.choice(['moss_carpet', 'moss_carpet', 'pink_petals[facing=north,flower_amount=3]' if False else 'moss_carpet', 'azalea']) if r.random() < .8 else 'moss_carpet')

    def raft(c, r):  # wood that the weed has caught
        n = r.randint(3, 5)
        for x in range(-n, n + 1):
            for z in range(-2, 3):
                if r.random() > .2:
                    c.set(x, 0, z, r.choice(['spruce_planks', 'oak_planks', 'spruce_log[axis=x]']))
        c.set(0, 1, 0, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel', 'LootTable': f'{NS}:chests/flotsam'})
    b.shape(1.8, 'mat', mat, 8, on=TOP, lift=-1).shape(.03, 'raft', raft, 3, on=TOP, lift=-1)
    b.shape(.35, 'boulder', boulder({'stone': 3, 'mossy_cobblestone': 1, 'andesite': 1}, 1.4, 3))
    b.done()


# ================================================================ the ground
def when(cond, then):
    return {'type': 'minecraft:condition', 'if_true': cond, 'then_run': then}


def seq(rules):
    return {'type': 'minecraft:sequence', 'sequence': rules}


HOLDS = {'sand': 'sandstone', 'gravel': 'stone'}


def block(b):
    r = {'type': 'minecraft:block', 'result_state': state(b) if '[' in b else mc(b)}
    if b.endswith('powder') or b in HOLDS:  # nothing falls into a cave below
        return seq([when('minecraft:on_ceiling', {'type': 'minecraft:block', 'result_state': mc(HOLDS.get(b, 'stone'))}), r])
    return r


def ground(entries):
    def one(e):
        if ':' not in e:
            return block(e)
        b, span = e.split(':')
        lo, hi = map(float, span.split('..'))
        return when({'type': 'minecraft:noise_threshold', 'noise': 'minecraft:surface', 'min_threshold': lo, 'max_threshold': hi}, block(b))
    rules = [one(e) for e in entries]
    return seq([when('minecraft:on_floor', seq(rules)), when('minecraft:under_floor', block(entries[-1]))])


def material():
    """The ground of all nine. What follows it (the plugin knows) is the rest of the overworld."""
    rules = [when({'type': 'minecraft:biome', 'biome_is': f'{NS}:{id}'}, ground(g)) for id, g in GROUNDS]
    put(f'{NS}/worldgen/material_rule/sea_floor', when({'type': 'minecraft:above_preliminary_surface'}, seq(rules)))


def draw():
    abyssal_plain(); lantern_deep(); smoker_fields(); whalefall_flats(); titan_kelp_forest(); pearl_shoals(); drowned_wood(); frost_deep(); sargasso_sea()
    material()
