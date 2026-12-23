"""What is not on land: ships and wrecks at sea, islands in the sky, and everything below ground."""
import math

from big import island
from kit import *
from medium import BRICK, DARKB
from small import OLD

ROCK = {'stone': 5, 'andesite': 2, 'cobblestone': 2, 'tuff': 1}
DEEPROCK = {'deepslate': 6, 'cobbled_deepslate': 2, 'tuff': 1}


# ================================================================ sea
def ship(c, L, W, D, hull, trim, deck, y0=0):
    """A wooden hull along z, bow to the south. The deck lies at y0 + D."""
    for z in range(-L, L + 1):
        t = z / L
        w = W * (math.sqrt(max(0, 1 - max(0, t) ** 2.4)) if t > 0 else 1 - .28 * (-t) ** 3)
        lift = round(2.5 * max(0, t - .5) * 2) + (round(2 * max(0, -t - .55) * 2))
        for y in range(0, D + 2 + lift):
            at = lambda y: w * min(1, .35 + .65 * math.sqrt(min(1, max(0, y) / (D * .8)))) if w > 0 else 0
            q, below = at(y), at(y - 1)
            for x in range(-W - 1, W + 2):
                if abs(x) > q:
                    continue
                edge = abs(x) > min(q - 1, below) or y == 0 or z == -L or abs(z) == L
                if edge:
                    c.set(x, y0 + y, z, trim if y in (D, D + 1 + lift) else c.pick(hull))
                else:
                    c.set(x, y0 + y, z, deck if y == D else 'air')


def mast(c, z, y0, h, wood, sail, widths, torn=0.0):
    c.box(0, y0, z, 0, y0 + h, z, wood + '[axis=y]')
    y = y0 + 5
    for w, k in widths:
        c.box(-w, y + k, z, w, y + k, z, wood + '[axis=x]')
        for x in range(-w + 1, w):
            last = 0
            for q in range(k):
                belly = round(1.6 * math.sin((q + .5) / k * math.pi))
                if c.r.random() >= torn * (1 + (k - q) / k):
                    for d in {last, belly}:  # one cloth, also where it bulges
                        c.set(x, y + q, z + 1 + d, sail)
                last = belly
        y += k + 2


def galleon():
    c = Build('galleon')
    hull = {'dark_oak_planks': 6, 'spruce_planks': 2, 'mossy_cobblestone': .3, 'stripped_dark_oak_log[axis=z]': 1}
    ship(c, 24, 7, 8, hull, 'stripped_dark_oak_log[axis=z]', 'spruce_planks', -4)
    d = 4
    # the stern castle
    c.shell(-5, d, -23, 5, d + 6, -13, hull, floor='spruce_planks', roof='dark_oak_planks')
    for x in (-3, 0, 3):
        c.box(x, d + 2, -23, x + (0 if x else 0), d + 4, -23, 'yellow_stained_glass')
    c.gate(0, d + 1, -13, 'south', 'dark_oak')
    for x in range(-5, 6):
        for z in range(-23, -12):
            if abs(x) == 5 or z in (-23, -13):
                c.set(x, d + 7, z, 'dark_oak_fence')
    c.steps(4, d + 1, -6, 'north', 6, 'spruce', 0, None)
    c.set(4, d + 7, -13, 'air'); c.set(4, d + 7, -12, 'air')
    c.set(0, d + 7, -20, 'dark_oak_log[axis=y]'); c.set(0, d + 8, -20, 'grindstone[face=floor,facing=north]')
    c.bed(-4, d + 1, -21, 'north', 'black'); c.box(0, d + 1, -20, 1, d + 1, -20, 'dark_oak_planks'); c.lectern(3, d + 1, -21, 'south')
    c.chest(4, d + 1, -22, 'galleon_treasure', 'west'); c.set(0, d + 5, -18, lamp('soul_lantern', True))
    # masts, bowsprit, lanterns
    for z, h, ws in ((-7, 27, ((6, 8), (4, 6))), (7, 30, ((7, 9), (5, 7))), (17, 20, ((4, 6), (3, 4)))):
        mast(c, z, d - 7 if z != 17 else d, h, 'stripped_dark_oak_log', 'light_gray_wool', ws, .22)
    c.disc(0, d + 22, 7, 2.3, 'dark_oak_planks'); c.set(0, d + 23, 7, 'stripped_dark_oak_log[axis=y]'); c.box(0, d + 24, 7, 0, d + 26, 7, 'dark_oak_fence')
    c.drape(0, d + 21, 8, 'black', 'south')
    c.line((0, d + 3, 23), (0, d + 8, 32), 'stripped_dark_oak_log[axis=z]')
    for q in ((5, d + 8, -23), (-5, d + 8, -23), (0, d + 4, 21)):
        if (q[0], q[1] - 1, q[2]) in c.b:
            c.set(*q, lamp('soul_lantern'))
    # the hold: cannons, cargo, prisoners of long ago
    for z in range(-10, 12, 5):
        for e in (-1, 1):
            c.set(e * 5, 1, z, 'blast_furnace[facing=' + ('east' if e > 0 else 'west') + ',lit=false]', {'id': 'minecraft:blast_furnace'}); c.set(e * 7, 1, z, 'spruce_trapdoor[facing=' + ('east' if e > 0 else 'west') + ',half=top,open=true,powered=false,waterlogged=false]')
    for y in range(-3, d + 1):
        c.set(2, y, 1, 'ladder[facing=south,waterlogged=false]'); c.set(2, y, 0, 'stripped_dark_oak_log[axis=y]')
    c.set(2, d, 2, 'air'); c.set(2, d, 1, 'ladder[facing=south,waterlogged=false]')
    for x in (-5, -4, -3, -2, 2, 3, 4, 5):
        for z in range(-11, 15, 4):
            if c.get(x, -2, z) == 'air' and c.get(x, -3, z) not in (None, 'air') and c.r.random() < .7:
                c.set(x, -2, z, c.r.choice(['barrel[facing=up,open=false]', 'spruce_planks', HAYB, 'tnt[unstable=false]']))
    c.chest(0, -3, -14, 'galleon', 'south'); c.chest(0, -3, 14, 'galleon', 'north'); c.set(0, 0, 4, lamp('soul_lantern'))
    c.box(-6, 0, -12, 6, 0, 14, 'air') if False else None
    c.champion(0, d + 1, -9, 'captain')
    for q in ((-3, d + 1, 3), (3, d + 1, 10), (-2, d + 1, 14)):
        c.guard(*q, 'drowned' if q[2] < 12 else 'skeleton', 'Lost Sailor', head='leather_helmet', hand='iron_sword' if q[2] < 12 else 'bow', health=28)
    place('ghost_galleon', 'Ghost Galleon', 'It has been sailing without a wind for a hundred years. The captain still gives orders.', c, land(DEEP), 'sea', 7, 'large', icon='black_banner')


HAYB = 'hay_block[axis=y]'


def seabed():
    # a statue that looked over a harbour once
    c = Build('statue')
    s = {'prismarine_bricks': 3, 'stone_bricks': 3, 'mossy_stone_bricks': 3, 'dark_prismarine': 1}
    c.roots(6, 6, s, shape='square'); c.box(-6, 0, -6, 6, 3, 6, s); c.box(-5, 4, -5, 5, 5, 5, s)
    for y in range(6, 24):  # a robe
        r = 4.6 - (y - 6) * .1 + .5 * math.sin(y * .6)
        c.ring(0, y, 0, r, s, 2)
    c.blob(0, 27, 0, 3.2, 3.6, 3.2, s, .05); c.line((3, 21, 0), (8, 26, 3), s, 1); c.line((8, 26, 3), (8, 33, 3), s, 1); c.blob(8, 35, 3, 2, 2, 2, 'sea_lantern', 0)
    c.line((-4, 21, 0), (-6, 14, 2), s, 1); c.box(-7, 8, 2, -7, 25, 2, 'waxed_oxidized_copper')
    for x in (-8, -7, -6):
        c.box(x, 25, 2, x, 27 + (x == -7), 2, 'waxed_oxidized_copper')
    c.chest(0, 6, 0, 'sea', 'south'); c.moss(.06, {'stone_bricks': 'sea_lantern' if False else 'mossy_stone_bricks'})
    c.box(-1, 6, 3, 1, 8, 6, 'water[level=0]')
    c.guard(3, 1, 9, 'drowned', 'Harbour Watch', hand='trident', health=26); c.mob(-6, 8, 8, 'guardian')
    place('drowned_statue', 'Drowned Statue', 'It holds up a light for ships that pass far above.', c, land(OCEAN, DEEP), 'sea', 6, 'medium', height=on_ground(floor=True), icon='sea_lantern')

    # a diving bell with a dry room, on a chain
    c = Build('bell')
    c.roots(4, 4, ROCK); c.disc(0, 0, 0, 4.4, 'waxed_cut_copper')
    m = {'waxed_cut_copper': 4, 'waxed_copper_block': 2, 'waxed_exposed_copper': 1}
    c.tube(0, 1, 5, 0, 4.5, m); c.dome(0, 6, 0, 4.4, m, .8); c.disc(0, 6, 0, 3, 'air')
    for a in range(4):
        x, z = round(math.cos(a * TAU / 4) * 4), round(math.sin(a * TAU / 4) * 4)
        c.set(x, 3, z, 'glass') if a != 1 else None
    c.box(0, 1, 4, 0, 2, 4, 'air'); c.gate(0, 1, 4, 'south', 'spruce')
    c.box(0, 10, 0, 0, 22, 0, CHAIN); c.chest(-2, 1, -1, 'diver', 'east'); c.hang(0, 6, 0); c.set(2, 1, -1, 'crafting_table'); c.set(1, 1, -2, 'barrel[facing=up,open=false]'); c.lectern(-1, 1, -2, 'south')
    place('diving_bell', 'Diving Bell', 'Air for one, and the notes of somebody who went out to look at something large.', c, land(OCEAN, DEEP), 'sea', 7, 'small', height=on_ground(floor=True), icon='copper_block')

    # arches of coral over a mosaic
    c = Build('coral')
    c.disc(0, 0, 0, 12, {'prismarine': 3, 'prismarine_bricks': 2, 'sand': 1, 'dark_prismarine': 1}); c.disc(0, 0, 0, 3, 'sea_lantern'); c.disc(0, 0, 0, 2, 'dark_prismarine')
    kinds = ['tube_coral_block', 'brain_coral_block', 'bubble_coral_block', 'fire_coral_block', 'horn_coral_block']
    for i in range(5):
        a = i / 5 * TAU
        b = a + TAU / 5
        for k in range(30):
            t = k / 29
            x, z = math.cos(a + (b - a) * t) * 11, math.sin(a + (b - a) * t) * 11
            c.blob(x, 1 + 9 * math.sin(t * math.pi), z, 1.5, 1.5, 1.5, kinds[i], .2)
    for _ in range(40):
        x, z = c.r.randint(-11, 11), c.r.randint(-11, 11)
        if 4 < math.hypot(x, z) < 11 and (x, 1, z) not in c.b:
            c.set(x, 1, z, c.r.choice(kinds).replace('_block', '') + '[waterlogged=true]')
    c.chest(0, 1, 0, 'sea', 'south'); c.b[(0, 1, 0)] = 'chest[facing=south,type=single,waterlogged=true]'
    for q in ((4, 3, 3), (-4, 4, 2), (0, 3, -5)):
        c.mob(*q, 'tropical_fish')
    c.guard(5, 1, -4, 'drowned', 'Reef Keeper', hand='trident', health=26)
    place('coral_court', 'Coral Court', 'Five arches grown, not built. Something was crowned here.', c, land(WARM), 'sea', 10, 'medium', height=on_ground(floor=True), icon='fire_coral_block')

    # a ship held in ice
    c = Build('frozen')
    c.r.seed(5)
    for x in range(-17, 18):
        for z in range(-20, 21):
            a = math.atan2(z, x)
            q = 15 * (1 + .12 * math.sin(a * 3 + 1) + .08 * math.sin(a * 5))
            dd = math.hypot(x, z * .8) / q
            if dd < 1:
                top = 1 + round(9 * max(0, 1 - dd) ** .8 * (.6 + .4 * math.sin(x * .4 + z * .23))) * (1 if x > -4 else .4)
                for y in range(-9 + round(dd * 7), round(top) + 1):
                    c.set(x, y, z, 'snow_block' if y == round(top) else c.pick({'packed_ice': 5, 'blue_ice': 1}))
    ship(c, 13, 4, 5, {'spruce_planks': 5, 'stripped_spruce_log[axis=z]': 1, 'packed_ice': .7}, 'stripped_spruce_log[axis=z]', 'spruce_planks', 4)
    mast(c, 1, 5, 16, 'stripped_spruce_log', 'white_wool', ((4, 6),), .4)
    c.chest(0, 5, -9, 'ship', 'south'); c.chest(1, 5, 7, 'frost', 'north'); c.set(0, 9, 1, 'air') if False else None
    for y in range(5, 10):
        c.set(0, y, 0, 'ladder[facing=north,waterlogged=false]')
    c.box(3, 6, -4, 3, 9, -4, 'spruce_planks'); c.set(3, 10, -4, 'air')  # a way aboard from the ice
    for y in range(7, 10):
        c.set(4, y, -4, 'ladder[facing=east,waterlogged=false]')
    c.guard(1, 10, 6, 'stray', 'Frozen Sailor', head='leather_helmet', hand='bow'); c.guard(-1, 10, -7, 'stray', 'Frozen Sailor', head='leather_helmet', hand='iron_sword'); c.guard(0, 5, 4, 'stray', 'Frozen Sailor', hand='bow')
    place('frozen_ship', 'Ship in the Ice', 'The ice closed in one night. The crew are still on watch.', c, land(COLD), 'sea', 14, 'medium', icon='packed_ice')


# ================================================================ sky
def rope(c, x, y, z, dx, dz, wood='dark_oak', y1=2):
    """A living rope that can be climbed: cave vines, down past the end of a plank (its last
    block is x y z, and it points to dx dz) from a gallows over it, so that one can step off."""
    for e in (-1, 1):
        px, pz = x + dz * e, z + dx * e
        c.set(px, y, pz, c.get(x, y, z)); c.box(px, y + 1, pz, px, y + 3, pz, wood + '_fence')
    c.box(x - abs(dz), y + 4, z - abs(dx), x + abs(dz), y + 4, z + abs(dx), wood + '_planks')
    x, z = x + dx, z + dz
    c.set(x, y + 4, z, wood + '_planks')
    for k in range(y + 3, y1, -1):
        c.set(x, k, z, f'cave_vines_plant[berries={str(k % 5 == 0).lower()}]')
    c.set(x, y1, z, 'cave_vines[age=25,berries=true]')


def turf(c, cx, y, cz, r, n):
    for _ in range(n):
        a, d = c.r.random() * TAU, r * math.sqrt(c.r.random())
        p = (cx + round(math.cos(a) * d), y + 1, cz + round(math.sin(a) * d))
        if p not in c.b and (c.get(p[0], y, p[2]) or '').startswith('grass_block'):
            c.set(*p, c.r.choice(['short_grass', 'short_grass', 'fern', 'poppy', 'oxeye_daisy', 'cornflower', 'azure_bluet', 'dandelion']))


def islets():
    lands = land(PLAINS, FOREST, TAIGA, SAVANNA, MEADOW, SWAMP, JUNGLE, DESERT, SNOW, HILLS)
    Y = 52
    # an orchard
    c = Build('orchard')
    island(c, 0, Y, 0, 14, 11, seed=1); island(c, 19, Y - 7, 11, 5, 5, seed=2)
    for q in ((-7, -4), (0, -8), (7, -5), (-8, 4), (6, 4)):
        c.tree(q[0], Y + 1, q[1], 4, c.r.choice(['cherry', 'oak', 'birch']), r=2.8)
    c.set(0, Y + 1, 0, 'bee_nest[facing=south,honey_level=5]', {'id': 'minecraft:beehive'}); c.set(0, Y, 0, 'oak_log[axis=y]')
    for z in (1, 2):
        c.mob(1, Y + 2, z, 'bee')
    c.chest(-2, Y + 1, 5, 'islet', 'north'); turf(c, 0, Y, 0, 13, 90)
    c.box(12, Y, 0, 14, Y, 0, 'oak_planks'); rope(c, 14, Y, 0, 1, 0)
    place('sky_orchard', 'Sky Orchard', 'Fruit trees where no bird planted them. A vine hangs down to the ground.', c, lands, 'sky', 10, 'medium', icon='cherry_leaves')

    # a lake that runs over the edge
    c = Build('lake')
    island(c, 0, Y, 0, 15, 13, seed=3)
    for x in range(-8, 9):
        for z in range(-8, 9):
            q = math.hypot(x, z)
            if q < 7.5:
                for k in range(0, 3 if q < 5 else 2):
                    c.set(x, Y - k, z, 'water[level=0]')
                c.set(x, Y - (3 if q < 5 else 2), z, c.pick({'clay': 1, 'sand': 2, 'gravel': 1}))
    for x in range(7, 17):  # the brook to the edge, and the fall
        for w in (0,):
            if (x, Y, w) in c.b:
                c.set(x, Y, w, 'water[level=0]'); c.set(x, Y - 1, w, 'stone')
                last = x
    c.set(last + 1, Y, 0, 'water[level=1]')
    for x, z in ((-3, 2), (2, -4), (4, 3)):
        c.set(x, Y + 1, z, 'lily_pad')
    c.tree(-10, Y + 1, -3, 6, 'oak', r=3.2); c.tree(3, Y + 1, 11, 5, 'birch')
    c.box(-3, Y + 1, 5, -3, Y + 1, 10, 'spruce_planks') if False else None
    c.chest(-9, Y + 1, 4, 'islet', 'east'); c.mob(0, Y - 1, 0, 'axolotl'); c.mob(-9, Y + 1, 6, 'allay'); turf(c, 0, Y, 0, 14, 90)
    place('sky_lake', 'Sky Lake', 'The water never runs out. Swim up the fall if you dare.', c, lands, 'sky', 9, 'medium', icon='water_bucket')

    # half a tower that forgot to fall
    c = Build('tower')
    island(c, 0, Y, 0, 9, 9, seed=4)
    c.tube(0, Y - 2, Y + 16, 0, 5.4, OLD, None, 1.4)
    for y in range(Y + 1, Y + 17):
        c.disc(0, y, 0, 4, 'air')
    c.disc(0, Y, 0, 4.4, OLD); c.disc(0, Y + 9, 0, 4, 'oak_planks'); c.crumble(Y + 10, Y + 11, Y + 17)
    for y in range(Y + 1, Y + 10):
        c.set(0, y, -3, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, -4, 'stone_bricks')
    c.box(-1, Y + 1, 4, 1, Y + 3, 6, 'air')
    for i, q in enumerate(((13, 6, 4, 3), (-12, 11, 5, 3), (5, 17, -11, 2.6), (-7, -6, -12, 3))):  # pieces of the rest
        c.blob(q[0], Y + q[1], q[2], q[3], q[3] * .8, q[3], OLD, .35)
    c.chest(2, Y + 10, 1, 'tower', 'west'); c.chest(-2, Y + 1, -1, 'islet', 'east'); c.spawner(0, Y + 1, 0, 'skeleton', 'spider')
    c.box(0, Y, 7, 0, Y, 10, 'oak_planks'); rope(c, 0, Y, 10, 0, 1)
    place('sky_ruin', 'Tower That Forgot to Fall', 'The ground went. The tower did not notice.', c, lands, 'sky', 9, 'medium', icon='cracked_stone_bricks')

    # a shrine of cloud and glass
    c = Build('cloud')
    white = {'white_wool': 4, 'snow_block': 3, 'white_concrete_powder' if False else 'white_stained_glass': 1}
    r = c.r
    for _ in range(15):
        a, d = r.random() * TAU, r.random() * 13
        c.blob(math.cos(a) * d, Y - 2 - r.random() * 2, math.sin(a) * d, 5 + r.random() * 3, 2.4 + r.random(), 5 + r.random() * 2, white, .1)
    c.disc(0, Y, 0, 9.4, {'smooth_quartz': 3, 'quartz_bricks': 1}); c.clear(9, 10, Y + 1)
    for h in range(1, 11):
        c.disc(0, Y + h, 0, 9.4, 'air')
    for i in range(10):
        a = i / 10 * TAU
        x, z = round(math.cos(a) * 8), round(math.sin(a) * 8)
        c.box(x, Y + 1, z, x, Y + 7, z, 'quartz_pillar[axis=y]')
    c.ring(0, Y + 8, 0, 9.4, 'chiseled_quartz_block', 2); c.dome(0, Y + 9, 0, 8.6, {'light_blue_stained_glass': 3, 'white_stained_glass': 1}, .6)
    c.box(-1, Y + 1, -1, 1, Y + 1, 1, 'smooth_quartz'); c.chest(0, Y + 2, 0, 'cloud', 'south')
    for e in (-1, 1):
        c.set(e, Y + 2, 0, candle(4, 'light_blue_candle')); c.guard(e * 5, Y + 1, 0, 'vindicator' if e > 0 else 'evoker', 'Cloud Priest', hand='golden_axe' if e > 0 else None, health=30)
    c.box(0, Y, 10, 0, Y, 16, 'quartz_bricks'); rope(c, 0, Y, 16, 0, 1, 'birch')
    place('cloud_shrine', 'Cloud Shrine', 'Marble on a cloud. The priests pray for better weather, for themselves.', c, lands, 'sky', 7, 'medium', icon='quartz_pillar')


def corsair():
    c = Build('corsair')
    Y = 56
    ship(c, 19, 5, 6, {'spruce_planks': 5, 'dark_oak_planks': 2, 'waxed_cut_copper': 1}, 'waxed_copper_block', 'oak_planks', Y)
    d = Y + 6
    # the gas bag
    for z in range(-26, 27):
        t = z / 26
        q = 8.6 * math.sqrt(max(0, 1 - abs(t) ** 2.3))
        for x in range(-9, 10):
            for y in range(-9, 10):
                e = math.hypot(x, y)
                if q - 1.5 < e <= q or abs(z) >= 24 and e <= q:
                    c.set(x, d + 19 + y, z, 'waxed_copper_block' if z % 13 == 0 else 'red_wool' if (math.atan2(y, x) * 8 / TAU) % 2 < 1 else 'black_wool')
    for z in (-12, 0, 12):
        for x in (-4, 4):
            c.line((x, d + 2, z), (x, d + 12, z), 'chain[axis=y]' if False else CHAIN)
    for e in (-1, 1):  # fins and screws
        for z in range(-25, -16):  # each fin begins at the bag
            q = max(0, round(8.6 * math.sqrt(1 - abs(z / 26) ** 2.3)) - 1)
            c.box(e * q, d + 19, z, e * 14, d + 19, z, 'black_wool'); c.box(0, d + 19 + e * q, z, 0, d + 19 + e * 14, z, 'red_wool')
        c.box(e * 3, d - 2, -14, e * 6, d - 2, -14, 'spruce_planks')  # what carries the engine
        c.box(e * 6, d - 2, -15, e * 8, d - 1, -13, 'waxed_copper_block'); c.box(e * 8, d - 4, -16, e * 8, d + 1, -16, 'spruce_planks'); c.box(e * 7 - 1, d - 2, -16, e * 7 + 1, d - 2, -16, 'spruce_planks')
    # cabin aft, below decks
    c.shell(-3, d, -17, 3, d + 5, -9, {'spruce_planks': 4, 'dark_oak_planks': 1}, floor='oak_planks', roof='dark_oak_planks'); c.gate(0, d + 1, -9, 'south', 'spruce'); c.box(-2, d + 2, -17, 2, d + 3, -17, 'yellow_stained_glass')
    c.chest(-2, d + 1, -16, 'corsair_treasure', 'south'); c.bed(2, d + 1, -14, 'north', 'red'); c.set(0, d + 4, -13, lamp(hang=True)); c.set(0, d + 6, -12, 'dark_oak_fence'); c.set(0, d + 7, -12, 'spruce_trapdoor[facing=south,half=bottom,open=true,powered=false,waterlogged=false]')
    for y in range(Y + 1, d + 1):
        c.set(0, y, 0, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, -1, 'stripped_spruce_log[axis=y]')
    c.set(0, d, 1, 'air')
    for z in (-10, -5, 6, 11):
        for e in (-1, 1):
            c.set(e * 2, Y + 1, z, c.r.choice(['barrel[facing=up,open=false]', 'tnt[unstable=false]', HAYB, 'waxed_copper_block', 'spruce_planks']))
    c.furnace(0, Y + 1, -13, 'south', 'blast_furnace', True); c.chest(1, Y + 1, -11, 'airship', 'west'); c.chest(-1, Y + 1, 11, 'airship', 'north'); c.set(0, Y + 4, 6, lamp(hang=True)); c.set(0, Y + 5, 6, 'oak_planks')
    c.box(0, d, 18, 0, d, 24, 'stripped_spruce_log[axis=z]')
    c.flag(0, d + 6, -16, 'black')
    # a rope down, from a plank over the side
    c.box(5, d, 4, 8, d, 4, 'spruce_planks'); c.box(5, d + 1, 4, 5, d + 2, 4, 'air'); rope(c, 8, d, 4, 1, 0)
    c.champion(0, d + 1, 4, 'corsair')
    c.guard(-2, d + 1, 9, 'pillager', 'Sky Corsair', hand='crossbow'); c.guard(2, d + 1, -5, 'pillager', 'Sky Corsair', hand='crossbow'); c.guard(-2, d + 1, -3, 'vindicator', 'Sky Corsair', hand='iron_axe', health=30); c.guard(0, Y + 1, 8, 'vindicator', 'Sky Corsair', hand='iron_axe', health=30)
    place('sky_corsair', 'Sky Corsair', 'A pirate ship under a red and black balloon. They left a rope out, which was careless.', c, land(PLAINS, SAVANNA, DESERT, MEADOW, FOREST, TAIGA), 'sky', 7, 'large', icon='crossbow')


def observatory():
    """Rings round a glass sphere, on a rock high up."""
    c = Build('observatory')
    Y = 70
    island(c, 0, Y, 0, 20, 17, top='moss_block', stone={'calcite': 3, 'diorite': 2, 'amethyst_block': .6, 'smooth_basalt': 1}, seed=6)
    m = {'polished_diorite': 3, 'calcite': 2, 'smooth_quartz': 2}
    c.disc(0, Y, 0, 14, {'polished_deepslate': 3, 'deepslate_tiles': 1}); c.ring(0, Y, 0, 14.4, 'waxed_cut_copper', 1.4)
    c.tube(0, Y + 1, Y + 9, 0, 11, m); c.disc(0, Y + 10, 0, 11, m); c.ring(0, Y + 11, 0, 11, 'waxed_cut_copper'); c.disc(0, Y + 10, 0, 6, 'air')
    for a in range(12):  # tall windows
        x, z = round(math.cos(a / 12 * TAU) * 10.4), round(math.sin(a / 12 * TAU) * 10.4)
        for y in range(Y + 3, Y + 8):
            if (x, y, z) in c.b:
                c.set(x, y, z, 'purple_stained_glass')
    c.box(-1, Y + 1, 9, 1, Y + 4, 12, 'air')
    for y in range(4):  # what carries the sphere
        c.ring(0, Y + 11 + y, 0, 10.4, m, 1.4)
    c.ring(0, Y + 15, 0, 10.4, 'waxed_cut_copper', 2)
    for y in range(0, 25):  # the sphere
        q = math.sqrt(max(0, 12.2 ** 2 - (y - 12) ** 2)); k = math.sqrt(max(0, 11 ** 2 - (y - 12) ** 2))
        if y > 3:
            c.ring(0, Y + 11 + y, 0, q, {'tinted_glass': 5, 'black_stained_glass': 2, 'glass': 1}, max(1, q - k))
    r = c.r
    for i in range(3):  # the rings
        t, turn, last = i * 1.05 + .3, i * 1.3, None
        for k in range(201):
            a = k / 200 * TAU
            x, y, z = math.cos(a) * (16 + i), math.sin(a) * math.sin(t) * (16 + i), math.sin(a) * math.cos(t) * (16 + i)
            x, z = x * math.cos(turn) - z * math.sin(turn), x * math.sin(turn) + z * math.cos(turn)
            p = [round(x), round(Y + 23 + y), round(z)]
            old, last = last, p
            if old and min(old[1], p[1]) > Y + 12:
                for j in range(3):  # a corner between two that touch by an edge
                    if old[j] != p[j]:
                        old = old[:j] + [p[j]] + old[j + 1:]
                        c.set(*old, 'waxed_copper_block' if i % 2 else 'gold_block' if k % 25 == 0 else 'waxed_cut_copper')
    for _ in range(26):  # stars inside
        p = [r.gauss(0, 1) for _ in range(3)]; n = math.sqrt(sum(v * v for v in p)) or 1
        c.set(round(p[0] / n * 9), Y + 23 + round(abs(p[1]) / n * 8), round(p[2] / n * 9), r.choice(['sea_lantern', 'pearlescent_froglight[axis=y]', 'end_rod[facing=up]' if False else 'sea_lantern']))
    # stairs to the lens
    for k in range(22):
        a = k * .2 + 1.2
        for q in (7, 8, 9):
            for w in (0, .09):
                x, z = round(math.cos(a + w) * q), round(math.sin(a + w) * q)
                c.set(x, Y + 1 + k // 2, z, 'polished_diorite_slab[type=' + ('top' if k % 2 else 'bottom') + ',waterlogged=false]')
                for u in (1, 2, 3):
                    if 'slab' not in (c.get(x, Y + 1 + k // 2 + u, z) or ''):
                        c.set(x, Y + 1 + k // 2 + u, z, 'air')
    c.line((0, Y + 1, 0), (0, Y + 14, 0), 'polished_deepslate', 1); c.line((0, Y + 15, 0), (4, Y + 21, 4), 'waxed_copper_block', 1); c.set(5, Y + 22, 5, 'amethyst_block')
    c.chest(-6, Y + 1, -5, 'mage', 'east'); c.chest(7, Y + 1, 0, 'observatory', 'west') if False else c.chest(-7, Y + 1, 0, 'observatory', 'east'); c.lectern(-5, Y + 1, 4, 'north'); c.set(5, Y + 1, -6, 'enchanting_table', {'id': 'minecraft:enchanting_table'}); c.set(4, Y + 1, -7, 'bookshelf'); c.set(6, Y + 1, -7, 'bookshelf')
    c.guard(4, Y + 1, 3, 'evoker', 'Star Reader'); c.guard(-3, Y + 1, 6, 'enderman'); c.guard(3, Y + 1, -4, 'enderman')
    c.box(0, Y, 14, 0, Y, 24, 'waxed_cut_copper'); rope(c, 0, Y, 24, 0, 1)
    place('star_observatory', 'Star Observatory', 'A ball of dark glass with the night inside it, by day too.', c, land(MEADOW, TAIGA, SNOW, SAVANNA, HILLS, PLAINS), 'sky', 5, 'large', icon='spyglass')


# ================================================================ below
def cavern(c, rx, ry, rz, wall, floor, y=0, cy=None, cx=0, cz=0):
    """A hollow in the rock: rough walls, a level floor at `y`."""
    cy = y + ry * .35 if cy is None else cy
    k = [c.r.random() * TAU for _ in range(4)]
    for x in range(-int(rx) - 4, int(rx) + 5):
        for z in range(-int(rz) - 4, int(rz) + 5):
            for h in range(y - 2, int(cy + ry) + 5):
                n = .10 * math.sin(x * .5 + k[0]) + .09 * math.sin(z * .55 + k[1]) + .08 * math.sin(h * .7 + k[2] + x * .3)
                d = math.sqrt((x / rx) ** 2 + ((h - cy) / ry) ** 2 + (z / rz) ** 2) + n
                p = (cx + x, h, cz + z)
                if d < 1 and h > y:
                    c.set(*p, 'air')
                elif d < 1 + 2.2 / min(rx, ry, rz) and c.get(*p) != 'air':
                    c.set(*p, c.pick(floor if h <= y else wall))


def tunnel(c, x, y, z, a, n, wall, floor, r=2.2):
    """A way out that wanders off into the rock."""
    for i in range(n):
        x, z, a = x + math.cos(a), z + math.sin(a), a + (c.r.random() - .5) * .35
        for dx in range(-4, 5):
            for dz in range(-4, 5):
                for h in range(-1, 6):
                    d = math.sqrt(dx * dx + dz * dz + max(0, h - 1.5) ** 2)
                    p = (round(x) + dx, y + h, round(z) + dz)
                    if d <= r and h >= 1:
                        c.set(*p, 'air')
                    elif d <= r + 1.2 and c.get(*p) != 'air':
                        c.set(*p, c.pick(floor if h < 1 else wall))


def dress(c, n, things, y=0, test=lambda x, z: True):
    """Scatter small things over a floor."""
    free = [p for p, s in c.b.items() if p[1] == y + 1 and s == 'air' and not (c.get(p[0], y, p[2]) or 'air').startswith(('air', 'water', 'lava')) and test(p[0], p[2])]
    c.r.shuffle(free)
    for p in free[:n]:
        c.set(*p, c.pick(things))


def drips(c, share, block, tip=None):
    """What hangs from a ceiling."""
    for (x, y, z), s in list(c.b.items()):
        if s == 'air' and (c.get(x, y + 1, z) or 'air') != 'air' and '[' not in c.get(x, y + 1, z) and c.get(x, y - 3, z) == 'air' and c.r.random() < share:
            n = c.r.randint(1, 3)
            for k in range(n):
                if c.get(x, y - k, z) == 'air':
                    c.set(x, y - k, z, tip if tip and k == n - 1 else block)


def below():
    high, low = between(0, 40), between(-45, -8)
    # a camp of people who dig
    c = Build('refuge')
    cavern(c, 11, 7, 10, ROCK, ROCK); tunnel(c, 9, 0, 0, 0, 14, ROCK, ROCK); tunnel(c, -8, 0, 3, 2.7, 14, ROCK, ROCK)
    from small import tent
    tent(c, -5, -4, 'orange'); tent(c, 4, -5, 'brown'); c.set(0, 1, 1, fire()); c.set(0, 0, 1, HAYB)
    c.chest(-1, 1, -5, 'miners', 'south'); c.set(2, 1, 5, 'crafting_table'); c.furnace(3, 1, 5, 'north', lit=False); c.set(-3, 1, 5, 'barrel[facing=up,open=false]'); c.set(-4, 1, 5, 'anvil[facing=north]')
    for q in ((-6, 3), (6, 2)):
        c.box(q[0], 1, q[1], q[0], 3, q[1], 'oak_fence'); c.set(q[0], 4, q[1], lamp()) 
    for q in ((9, 2, -4, 'coal_ore'), (-9, 2, -3, 'iron_ore'), (3, 3, -9, 'copper_ore'), (-4, 2, 9, 'gold_ore')):
        for (x, y, z), s in list(c.b.items()):
            if s != 'air' and s in ROCK and math.dist((x, y, z), q[:3]) < 2.6 and c.r.random() < .6:
                c.set(x, y, z, q[3])
    c.mob(2, 1, 2, 'villager', VillagerData={'profession': 'minecraft:toolsmith', 'level': 2, 'type': 'minecraft:plains'}); c.mob(-2, 1, 3, 'villager', VillagerData={'profession': 'minecraft:mason', 'level': 2, 'type': 'minecraft:plains'})
    place('miners_refuge', "Miners' Refuge", 'A fire, two tents and people who have not seen the sun since spring. They trade.', c, ANY, 'under', 12, 'medium', height=high, step='underground_structures', icon='torch')

    # a hollow full of mushrooms
    c = Build('hollow')
    my = {'mycelium[snowy=false]': 5, 'moss_block': 2, 'podzol[snowy=false]': 1}
    cavern(c, 17, 13, 16, {'stone': 4, 'moss_block': 2, 'tuff': 2}, my); tunnel(c, 14, 0, 2, .2, 14, ROCK, my); tunnel(c, -13, 0, -4, 3.3, 14, ROCK, my)
    for i, (x, z, h, r) in enumerate(((-7, -6, 8, 4), (6, -7, 10, 5), (8, 6, 6, 3.4), (-6, 7, 9, 4.2), (0, -11, 5, 3))):
        c.box(x, 1, z, x, h, z, 'mushroom_stem'); cap = 'red_mushroom_block' if i % 2 else 'brown_mushroom_block'
        c.disc(x, h + 1, z, r, cap); c.ring(x, h, z, r, cap, 1.2); c.disc(x, h + 2, z, r * .55, cap)
        for _ in range(3):
            a = c.r.random() * TAU
            p = (x + round(math.cos(a) * r * .6), h, z + round(math.sin(a) * r * .6))
            if c.get(*p) == 'air':
                c.set(*p, 'shroomlight')
    c.disc(0, 0, 1, 3.4, 'water[level=0]'); c.disc(0, -1, 1, 3.6, 'clay')  # a pool with a house by it
    for h in range(1, 5):
        c.ring(-1, h, 10, 3, 'mushroom_stem', 1.2); c.disc(-1, h, 10, 1.9, 'air')
    c.cone(-1, 5, 10, 4.6, 4, {'red_mushroom_block': 4, 'white_wool': 1}); c.box(-1, 1, 7, -1, 2, 8, 'air'); c.gate(-1, 1, 7, 'north', 'spruce'); c.chest(-1, 1, 11, 'mushroom', 'north'); c.set(-1, 5, 10, 'air'); c.hang(-1, 4, 10)
    dress(c, 70, {'red_mushroom': 3, 'brown_mushroom': 4, 'moss_carpet': 4, 'fern': 1}); drips(c, .05, 'hanging_roots[waterlogged=false]')
    c.mob(4, 1, 0, 'mooshroom'); c.mob(-5, 1, 1, 'mooshroom'); c.mob(3, 1, 9, 'mooshroom')
    place('mushroom_hollow', 'Mushroom Hollow', 'Warm, wet and glowing. The cows here are red.', c, ANY, 'under', 9, 'medium', height=high, step='underground_structures', icon='red_mushroom_block')

    # a library under the earth
    c = Build('library')
    s = {'stone_bricks': 5, 'polished_andesite': 2, 'cracked_stone_bricks': 1}
    c.shell(-14, 0, -11, 14, 13, 11, s, floor={'dark_oak_planks': 3, 'spruce_planks': 1}, roof=s)
    for x in range(-11, 12, 4):
        for z0, z1 in ((-10, -4), (4, 10)):
            c.box(x, 1, z0, x, 5, z1, 'bookshelf'); c.box(x, 1, (z0 + z1) // 2, x, 3, (z0 + z1) // 2, 'air'); c.box(x, 6, z0, x, 6, z1, 'dark_oak_slab[type=bottom,waterlogged=false]')
    for x in (-13, 13):
        c.box(x, 1, -10, x, 9, 10, 'bookshelf')
    for z in (-10, 10):  # a gallery
        c.box(-12, 7, z - (2 if z > 0 else 0), 12, 7, z + (2 if z < 0 else 0), 'dark_oak_planks'); c.box(-12, 8, z - (2 if z > 0 else -2), 12, 8, z - (2 if z > 0 else -2), 'dark_oak_fence'); c.box(-12, 8, z, 12, 11, z, {'bookshelf': 5, 'chiseled_bookshelf[facing=north,slot_0_occupied=false,slot_1_occupied=false,slot_2_occupied=false,slot_3_occupied=false,slot_4_occupied=false,slot_5_occupied=false]' if False else 'cobweb': 1})
    for (x, y, z), s in list(c.b.items()):  # shelves under the gallery carry it
        if y == 6 and '_slab' in s and c.get(x, 7, z) != 'air':
            c.set(x, 6, z, 'dark_oak_planks')
    for y in range(1, 8):
        c.set(12, y, 8, 'ladder[facing=west,waterlogged=false]'); c.set(12, y, -8, 'ladder[facing=west,waterlogged=false]')
    for x in (-8, 0, 8):
        c.box(x, 10, 0, x, 12, 0, CHAIN); c.set(x, 9, 0, lamp(hang=True)); c.set(x, 13, 0, 'polished_andesite')
    c.box(-3, 1, -1, 3, 1, 1, 'dark_oak_planks'); c.lectern(0, 2, 0, 'south'); c.set(2, 2, 0, candle(3)); c.set(-2, 2, 1, candle(2))
    c.chest(-3, 2, -1, 'library', 'south'); c.chest(-10, 8, 9, 'library', 'north'); c.chest(9, 8, -9, 'library', 'south')
    c.box(-15, 1, -1, -14, 3, 1, 'air'); c.box(14, 1, -1, 14, 3, 1, 'air'); c.box(-13, 1, -1, -13, 3, 1, 'air'); c.box(13, 1, -1, 13, 3, 1, 'air')
    tunnel(c, -15, 0, 0, math.pi, 14, ROCK, ROCK, 1.9); tunnel(c, 14, 0, 0, 0, 14, ROCK, ROCK, 1.9)
    c.guard(5, 1, 2, 'evoker', 'Silent Librarian'); c.guard(-6, 1, -2, 'vindicator', 'Silent Librarian', hand='iron_axe'); c.spawner(0, 8, 9, 'vex' if False else 'silverfish', 'cave_spider')
    place('buried_library', 'Buried Library', 'Every book is overdue. The librarians collect the fines in person.', c, ANY, 'under', 8, 'medium', height=high, step='underground_structures', icon='bookshelf')

    # crystals round a shrine
    c = Build('crystal')
    wall = {'calcite': 7, 'smooth_basalt': 1, 'amethyst_block': 1}
    cavern(c, 15, 13, 15, wall, {'smooth_basalt': 8, 'amethyst_block': 1}); tunnel(c, 0, 0, 12, 1.57, 15, DEEPROCK, DEEPROCK); tunnel(c, -12, 0, -4, 3.4, 15, DEEPROCK, DEEPROCK)
    for i in range(12):
        a = i / 12 * TAU + .2
        q = 9 + c.r.random() * 3
        x, z = math.cos(a) * q, math.sin(a) * q
        if z > 8 and abs(x) < 4 or x < -8 and -7 < z < 0:
            continue
        h = 4 + c.r.random() * 6
        c.line((x, 0, z), (x * (.75 + .2 * c.r.random()), h, z * (.75 + .2 * c.r.random())), {'amethyst_block': 4, 'purple_stained_glass': 1, 'magenta_stained_glass': 1}, 1)
    c.disc(0, 0, 0, 5, 'polished_deepslate'); c.disc(0, 1, 0, 3.2, 'polished_deepslate'); c.disc(0, 1, 0, 1.4, 'sea_lantern'); c.set(0, 2, 0, 'budding_amethyst'); c.set(0, 3, 0, 'amethyst_cluster[facing=up,waterlogged=false]')
    for e in (-1, 1):
        c.chest(e * 2, 2, 0, 'crystal', 'south') if e > 0 else c.pot(e * 2, 2, 0, 'pots'); c.set(e, 2, 2, candle(4, 'purple_candle'))
    dress(c, 26, {'amethyst_cluster[facing=up,waterlogged=false]': 2, 'medium_amethyst_bud[facing=up,waterlogged=false]': 1})
    c.guard(4, 1, 5, 'skeleton', 'Crystal Warden', head='diamond_helmet', hand='bow', health=30); c.guard(-5, 1, 4, 'zombie', 'Crystal Warden', head='diamond_helmet', hand='iron_sword', health=36); c.mob(2, 4, -4, 'allay')
    place('crystal_shrine', 'Crystal Shrine', 'It hums. Stand still and you can tell which note.', c, ANY, 'under', 8, 'medium', height=low, step='underground_structures', icon='amethyst_cluster')

    # the brood
    c = Build('nest')
    cavern(c, 16, 9, 15, {'deepslate': 4, 'cobbled_deepslate': 2, 'white_wool': .5}, {'deepslate': 3, 'cobbled_deepslate': 2, 'coarse_dirt': 2}); tunnel(c, 13, 0, 0, 0, 16, DEEPROCK, DEEPROCK); tunnel(c, -7, 0, 11, 2.1, 16, DEEPROCK, DEEPROCK); tunnel(c, -6, 0, -11, 4.2, 12, DEEPROCK, DEEPROCK)
    for p, v in list(c.b.items()):
        if v == 'air' and p[1] > 1 and c.r.random() < (.05 if p[1] < 5 else .16) and math.hypot(p[0], p[2]) > 6:
            c.set(*p, 'cobweb')
    for i in range(9):  # eggs
        a = i / 9 * TAU + .3
        x, z = round(math.cos(a) * 9.5), round(math.sin(a) * 9)
        if x < 8:
            c.blob(x, 2, z, 1.6, 2.2, 1.6, {'white_wool': 3, 'bone_block[axis=y]': 1}, .1)
            if i % 3 == 0:
                c.spawner(x, 2, z, 'cave_spider', 'spider')
    for q in ((3, 8), (-5, 7)):  # what is wrapped up and hangs
        for y in range(4, 7):
            c.set(q[0], y, q[1], 'white_wool')
        while c.get(q[0], y + 1, q[1]) in ('air', 'cobweb'):  # by a thread
            y += 1; c.set(q[0], y, q[1], 'cobweb')
    c.set(3, 5, 8, 'cobweb'); c.chest(3, 4, 8, 'nest', 'south'); c.set(-2, 2, -8, 'cobweb'); c.chest(-2, 1, -8, 'nest', 'south'); c.skull(1, 1, -7, 3); c.skull(-6, 1, 3, 9); c.champion(0, 1, 0, 'broodmother')
    place('spider_nest', 'Brood Nest', 'The threads lead to the middle. She felt you come in.', c, ANY, 'under', 8, 'medium', height=low, step='underground_structures', icon='cobweb')

    # smugglers
    c = Build('smugglers')
    cavern(c, 12, 8, 12, ROCK, {'stone': 3, 'gravel': 2, 'sand': 1}); tunnel(c, 0, 0, 10, 1.57, 16, ROCK, ROCK)
    c.box(-12, 0, -4, 12, 0, 0, 'water[level=0]'); c.box(-12, -1, -4, 12, -1, 0, 'water[level=0]'); c.box(-13, -2, -5, 13, -2, 1, 'stone')
    c.box(-13, -1, -5, 13, -1, -5, 'stone'); c.box(-13, -1, 1, 13, -1, 1, 'stone')
    for x in (-13, 13):
        c.box(x, -1, -5, x, 0, 1, 'stone')
    c.box(-2, 0, -5, 0, 0, 1, 'spruce_planks'); c.box(4, 0, 1, 7, 0, 2, 'spruce_planks')
    for x, z, h in ((-6, 4, 3), (-5, 4, 2), (-6, 5, 1), (6, 5, 2), (7, 5, 3), (7, 4, 1), (-6, -7, 2), (5, -7, 2)):
        for y in range(1, h + 1):
            c.set(x, y, z, c.r.choice(['barrel[facing=up,open=false]', 'spruce_planks', 'tnt[unstable=false]', HAYB]))
    c.box(-3, 1, -9, 3, 4, -8, 'iron_bars'); c.box(-2, 1, -9, 2, 3, -9, 'air'); c.chest(0, 1, -9, 'smugglers', 'south'); c.chest(-1, 1, -9, 'bandits', 'south'); c.set(2, 1, -9, 'gold_block'); c.gate(1, 1, -8, 'north', 'iron'); c.set(1, 2, -8, c.get(1, 2, -8)); c.set(2, 1, -7, 'stone_button[face=floor,facing=north,powered=false]') if False else c.set(3, 2, -7, 'lever[face=wall,facing=south,powered=false]')
    c.set(0, 1, 5, fire()); c.box(-6, 1, 0, -6, 3, 0, 'air')
    for q in ((-4, 6), (4, 7), (8, 2)):
        if c.get(q[0], 1, q[1]) == 'air':
            c.box(q[0], 1, q[1], q[0], 2, q[1], 'spruce_fence'); c.set(q[0], 3, q[1], lamp())
    c.guard(2, 1, 4, 'pillager', 'Smuggler', hand='crossbow'); c.guard(-3, 1, 3, 'vindicator', 'Smuggler', hand='iron_axe'); c.guard(-1, 1, -6, 'pillager', 'Smuggler', hand='crossbow')
    place('smugglers_vault', "Smugglers' Vault", 'No taxes were ever paid on any of this.', c, ANY, 'under', 9, 'medium', height=high, step='underground_structures', icon='barrel')

    # a railway station nobody comes to
    c = Build('station')
    b = {'bricks': 5, 'stone_bricks': 2, 'mud_bricks': 1}
    for z in range(-44, 45):  # the line
        big_ = abs(z) < 24
        w, h = (11, 11) if big_ else (3, 5)
        for x in range(-w - 1, w + 2):
            top = round(h * math.sqrt(max(0, 1 - (x / (w + 1.5)) ** 2)) * .75 + h * .3) if big_ else (h if abs(x) < 2 else h - 1)
            for y in range(-1, top + 1):
                edge = abs(x) > w or y in (-1, top) or (big_ and abs(z) == 23 and not (abs(x) < 3 and 0 < y < 5))
                c.set(x, y, z, c.pick(b if big_ else {'cobblestone': 2, 'stone_bricks': 3}) if edge else 'air')
        c.set(0, 0, z, 'powered_rail[powered=false,shape=north_south,waterlogged=false]' if z % 9 == 0 else 'rail[shape=north_south,waterlogged=false]'); c.box(-1, -1, z, 1, -1, z, 'gravel' if z % 2 else 'spruce_planks')
        if c.r.random() < .1 and not big_:
            c.set(0, 0, z, 'air')
        if z % 8 == 0 and big_:
            for x in (-10, 10):
                c.box(x, 1, z, x, 7, z, 'stripped_dark_oak_log[axis=y]')
            c.set(0, 9, z, lamp(hang=True)); c.box(0, 10, z, 0, 12, z, CHAIN)
    for e in (-1, 1):  # platforms
        c.box(e * 3, 0, -22, e * 11, 0, 22, {'polished_andesite': 4, 'stone_bricks': 1}); c.box(e * 3, 0, -22, e * 3, 0, 22, 'yellow_terracotta' if False else 'smooth_stone')
        for z in range(-18, 20, 9):
            c.set(e * 7, 1, z, stairs('oak', 'west' if e > 0 else 'east')); c.set(e * 7, 1, z + 1, stairs('oak', 'west' if e > 0 else 'east'))
            c.box(e * 5, 1, z + 4, e * 5, 4, z + 4, 'dark_oak_fence'); c.set(e * 5, 5, z + 4, lamp('lantern' if (z + e) % 2 else 'soul_lantern'))
    c.shell(6, 0, -6, 11, 5, 4, 'dark_oak_planks', floor='oak_planks', roof='dark_oak_planks'); c.box(6, 2, -4, 6, 3, -2, 'glass_pane'); c.gate(6, 1, 1, 'west', 'dark_oak'); c.chest(10, 1, -5, 'station', 'south'); c.set(9, 1, -5, 'barrel[facing=up,open=false]'); c.set(8, 4, -1, lamp(hang=True))
    c.set(-10, 6, 0, 'waxed_copper_block'); c.set(-9, 6, 0, 'bell[attachment=single_wall,facing=west,powered=false]', {'id': 'minecraft:bell'})
    c.entities.append(((.5, .1, 8.5), {'id': 'minecraft:chest_minecart', 'LootTable': f'{NS}:chests/station'})); c.entities.append(((.5, .1, 6.5), {'id': 'minecraft:minecart'}))
    c.guard(-6, 1, 6, 'zombie', 'Late Passenger', head='leather_helmet', chest='leather_chestplate'); c.guard(-8, 1, -9, 'zombie', 'Late Passenger', head='leather_helmet'); c.guard(5, 1, 12, 'zombie', 'Late Passenger', chest='leather_chestplate'); c.guard(8, 1, -2, 'skeleton', 'Station Master', head='golden_helmet', hand='golden_sword', health=40); c.spawner(-9, 1, 18, 'zombie')
    place('old_station', 'Old Railway Station', 'The next train is late. It has been for some time, and people are still waiting.', c, ANY, 'under', 7, 'large', height=high, step='underground_structures', icon='powered_rail')

    # where the quiet is kept
    c = Build('echo')
    dk = {'deepslate_bricks': 4, 'deepslate_tiles': 3, 'cracked_deepslate_tiles': 1, 'reinforced_deepslate' if False else 'chiseled_deepslate': .5}
    c.shell(-13, 0, -13, 13, 14, 13, dk, floor=dk, roof=dk); c.shell(-14, -1, -14, 14, 15, 14, 'air') if False else None
    for x in range(-12, 13):
        for z in range(-12, 13):
            if c.r.random() < .55 * (1 - math.hypot(x, z) / 20):
                c.set(x, 0, z, 'sculk')
    for x in (-8, 8):
        for z in (-8, 8):
            c.box(x - 1, 1, z - 1, x + 1, 13, z + 1, 'polished_deepslate'); c.box(x - 1, 5, z - 1, x + 1, 5, z + 1, 'sculk'); c.set(x, 6, z + (2 if z < 0 else -2), lamp('soul_lantern')) if False else None
            c.set(x + (2 if x < 0 else -2), 4, z, 'soul_lantern[hanging=false,waterlogged=false]'); c.set(x + (2 if x < 0 else -2), 3, z, 'deepslate_brick_wall'); c.set(x + (2 if x < 0 else -2), 2, z, 'deepslate_brick_wall'); c.set(x + (2 if x < 0 else -2), 1, z, 'deepslate_brick_wall')
    c.disc(0, 1, 0, 4.4, 'polished_deepslate'); c.disc(0, 2, 0, 2.6, 'polished_deepslate'); c.chest(0, 3, 0, 'echo', 'south'); c.set(1, 3, 0, 'sculk_catalyst[bloom=false]'); c.set(-1, 3, 0, 'sculk_catalyst[bloom=false]')
    for q in ((5, 5), (-5, 5), (0, -7)):
        c.set(q[0], 1, q[1], 'sculk_sensor[power=0,sculk_sensor_phase=inactive,waterlogged=false]')
    c.set(0, 1, 7, 'sculk_shrieker[can_summon=true,shrieking=false,waterlogged=false]'); c.set(-6, 1, 0, 'sculk_shrieker[can_summon=false,shrieking=false,waterlogged=false]')
    c.chest(-11, 1, -11, 'echo', 'south'); c.chest(11, 1, -11, 'crypt', 'south')
    c.box(-1, 1, 13, 1, 4, 13, 'air'); c.box(-1, 1, -13, 1, 4, -13, 'air'); tunnel(c, 0, 0, 13, 1.57, 14, DEEPROCK, DEEPROCK); tunnel(c, 0, 0, -13, -1.57, 14, DEEPROCK, DEEPROCK)
    place('echo_vault', 'Vault of Echoes', 'Take your boots off. Really.', c, ANY, 'under', 5, 'medium', height=between(-46, -28), step='underground_structures', icon='sculk_shrieker')

    # the forge
    c = Build('forge')
    s = {'polished_blackstone_bricks': 4, 'cracked_polished_blackstone_bricks': 1, 'deepslate_bricks': 2, 'blackstone': 1}
    cavern(c, 18, 13, 16, {'basalt[axis=y]': 2, 'deepslate': 4, 'blackstone': 2, 'magma_block': .4}, s); tunnel(c, -15, 0, 0, math.pi, 16, DEEPROCK, DEEPROCK); tunnel(c, 0, 0, 13, 1.57, 14, DEEPROCK, DEEPROCK)
    c.ring(0, 0, 0, 10.5, 'lava[level=0]', 2.4); c.ring(0, -1, 0, 10.8, 'blackstone', 3); c.ring(0, 0, 0, 11.6, s, 1.1)
    for e in ((0, 1), (1, 0), (-1, 0), (0, -1)):
        for k in range(8, 12):
            for w in (-1, 0, 1):
                c.set(e[0] * k + e[1] * w, 0, e[1] * k + e[0] * w, 'polished_blackstone')
    c.disc(0, 0, 0, 7.6, {'polished_blackstone': 3, 'gilded_blackstone': .4}); c.box(-1, 1, -1, 1, 1, 1, 'iron_block'); c.set(0, 2, 0, 'anvil[facing=north]')
    for i in range(4):  # chimneys
        a = i * TAU / 4 + TAU / 8
        x, z = round(math.cos(a) * 9.8), round(math.sin(a) * 9.8)
        c.box(x - 1, 0, z - 1, x + 1, 11, z + 1, s); c.box(x, 1, z, x, 3, z, 'lava[level=0]') if False else None
        c.furnace(x - (1 if x > 0 else -1), 1, z, 'west' if x > 0 else 'east', 'blast_furnace', True); c.set(x, 6, z + (-1 if z > 0 else 1), 'shroomlight')
    c.champion(0, 1, 4, 'forgemaster'); c.chest(-6, 1, -3, 'forge_treasure', 'east') if False else c.box(-1, 1, -12, 1, 3, -12, 'air'); c.crumbs(); c.chest(0, 1, -12, 'forge_treasure', 'south'); c.chest(-3, 1, -5, 'arms', 'south'); c.set(4, 1, -4, 'smithing_table'); c.set(-5, 1, 2, 'cauldron'); c.set(5, 1, 2, 'grindstone[face=floor,facing=north]')
    c.guard(13, 1, 3, 'zombie', 'Forge Hand', hand='iron_pickaxe', chest='leather_chestplate', health=30); c.guard(-13, 1, -4, 'zombie', 'Forge Hand', hand='iron_axe', chest='leather_chestplate', health=30)
    drips(c, .02, CHAIN)
    place('deep_forge', 'Deep Forge', 'The hammer never stops. Bring something to put the fire out, or bring steel.', c, ANY, 'under', 7, 'large', height=between(-42, -14), step='underground_structures', icon='blast_furnace')

    # a giant, laid to rest
    c = Build('titan')
    cavern(c, 15, 12, 30, DEEPROCK, {'deepslate': 3, 'gravel': 1, 'soul_sand': 1, 'cobbled_deepslate': 2}); tunnel(c, 12, 0, 14, .3, 14, DEEPROCK, DEEPROCK); tunnel(c, -12, 0, -10, 3.3, 14, DEEPROCK, DEEPROCK)
    bone = 'bone_block[axis=y]'
    c.blob(0, 4, -20, 5, 4.6, 6, bone, 0); c.blob(0, 4, -20, 3.6, 3, 4.6, 'air', 0)  # the skull looks up at the ceiling
    for e in (-1, 1):
        c.blob(e * 2, 8, -21, 1.5, 1.6, 1.5, 'air', 0); c.set(e * 2, 6, -21, 'soul_lantern[hanging=false,waterlogged=false]'); c.set(e * 2, 5, -21, bone)
    c.box(-1, 1, -15, 1, 3, -13, 'air'); c.box(-2, 7, -16, 2, 8, -16, bone)
    for z in range(-13, 14):
        c.set(0, 1, z, 'bone_block[axis=z]'); c.set(0, 2, z, 'bone_block[axis=z]') if z % 2 else None
    for i, z in enumerate(range(-10, 5, 3)):  # ribs
        w = 7 - abs(i - 1.5) * .6
        c.path([(math.cos(k / 21 * math.pi) * w, 1 + round(math.sin(k / 21 * math.pi) * w), z) for k in range(22)], bone)
    c.box(-5, 1, 12, 5, 2, 14, bone)
    for e in (-1, 1):
        c.line((e * 4, 1, 14), (e * 5, 1, 26), 'bone_block[axis=z]', 1); c.line((e * 9, 2, -11), (e * 11, 1, 2), 'bone_block[axis=z]')
    c.box(-1, 1, 1, 1, 1, 3, 'polished_blackstone'); c.box(0, 2, 2, 0, 3, 2, 'polished_blackstone'); c.chest(0, 3, 2, 'titan', 'south'); c.box(0, 2, 2, 0, 2, 2, 'gilded_blackstone')
    c.chest(0, 1, -20, 'crypt_treasure', 'south'); c.spawner(6, 1, 8, 'skeleton', 'zombie'); c.set(-3, 1, 20, 'soul_campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]'); c.set(5, 1, -13, 'soul_campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]')
    for q in ((3, 1, 6), (-4, 1, 8), (-4, 1, -5), (4, 1, -14)):
        c.guard(*q, 'skeleton' if q[0] > 0 else 'zombie', 'Tomb Keeper', head='golden_helmet', chest='chainmail_chestplate', hand='bow' if q[0] > 0 else 'golden_axe', health=30)
    place('titans_tomb', "Titan's Tomb", 'He lies on his back, and looks at a sky that is not there.', c, ANY, 'under', 6, 'large', height=between(-40, -5), step='underground_structures', icon='bone_block')


def build():
    galleon(); seabed(); islets(); corsair(); observatory(); below()
