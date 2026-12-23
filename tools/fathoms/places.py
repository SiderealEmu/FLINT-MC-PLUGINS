"""The places under the sea, drawn block by block with the kit of Landmarks. 0 0 0 is the middle
of a place at the height of the sea floor's top block (of the water's top block, for what
floats). 'air' makes a cell dry, WATER fills one; cells that nobody draws keep what is there.
"""
import json, math

import kit
from base import crumble, knit
from common import FILES
from kit import CHAIN, NS, SIDES, TAU, Build, fire, lamp, log, on_ground, slab, stairs

WATER = 'water[level=0]'
FLOOR = on_ground(floor=True)
OLD = {'prismarine_bricks': 6, 'prismarine': 3, 'dark_prismarine': 1}
MARBLE = {'smooth_quartz': 5, 'quartz_bricks': 3, 'calcite': 2, 'diorite': 1}
STONE = {'stone_bricks': 5, 'mossy_stone_bricks': 4, 'cracked_stone_bricks': 2, 'cobblestone': 1}
ROCK = {'deepslate': 5, 'cobbled_deepslate': 3, 'tuff': 2, 'blackstone': 1}
HULL = {'waxed_oxidized_cut_copper': 5, 'waxed_oxidized_copper': 4, 'waxed_weathered_copper': 2}
STEEL = {'iron_block': 5, 'polished_andesite': 2, 'light_gray_concrete': 3}
PLANK = {'dark_oak_planks': 4, 'spruce_planks': 3, 'oak_planks': 1}
PEARL = f'{NS}:pearl_block'
SEAS, DEEP = [f'#{NS}:open_sea'], [f'#{NS}:deep_floor']
PLANTS = ['sea_pickle[pickles=3,waterlogged=true]', 'seagrass', 'tube_coral_fan[waterlogged=true]', 'brain_coral[waterlogged=true]', 'horn_coral_fan[waterlogged=true]', 'fire_coral[waterlogged=true]']


def on_circle(n, r, turn=0.0):
    """`n` even points on a circle, with their angles."""
    for i in range(n):
        a = turn + i / n * TAU
        yield round(math.cos(a) * r), round(math.sin(a) * r), a


def toward(x, z):
    """The side of the four that lies toward the middle from here."""
    if abs(x) > abs(z):
        return 'west' if x > 0 else 'east'
    return 'north' if z > 0 else 'south'


def flood(c, *a):
    c.box(*a, WATER)


def leaks(c):
    """Where the sea could come into a dry room from the side or from above."""
    wet = lambda p: (c.b.get(p) or WATER).startswith('water')
    return [p for p, s in c.b.items() if s == 'air' and any(wet((p[0] + dx, p[1] + dy, p[2] + dz)) for dx, dy, dz in ((1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)))]


def seal(c, s):
    """Closes every gap toward the open sea."""
    for (x, y, z) in leaks(c):
        for dx, dy, dz in ((1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)):
            c.b.setdefault((x + dx, y + dy, z + dz), s)


def garden(c, r0, r1, n):
    """Corals and pickles on what lies flat between two circles."""
    for _ in range(n):
        a, d = c.r.random() * TAU, r0 + (r1 - r0) * c.r.random()
        x, z = round(math.cos(a) * d), round(math.sin(a) * d)
        for y in range(1, 6):
            under = c.b.get((x, y - 1, z))
            if under and '[' not in under and under != 'air' and (x, y, z) not in c.b:
                s = c.r.choice(PLANTS)
                if s != 'seagrass' or under in ('sand', 'gravel', 'clay', 'mud'):
                    c.set(x, y, z, s)
                break


def bell(c, x, y, z, mark):
    """What calls a boss: a bell over the boss's own block."""
    c.set(x, y - 1, z, mark)
    c.set(x, y, z, 'bell[attachment=floor,facing=north,powered=false]', {'id': 'minecraft:bell'})


def sea(id, name, about, builds, size, weight, lands=None, height=FLOOR, dry=False, boss=None, icon='stone', radius=None, uneven=None):
    builds = builds if isinstance(builds, list) else [builds]
    kit.place(id, name, about, builds, lands or SEAS, 'sea', weight, size, height=height, boss=boss, icon=icon)
    path = f'{NS}/worldgen/structure/{id}.json'
    d = json.loads(FILES[path])
    if dry:
        d['liquid_settings'] = 'ignore_waterlogging'
    if radius:
        d['flint:level_ground']['radius'] = radius
    if uneven:
        d['flint:level_ground'].update(max_difference=uneven[0], max_step=uneven[1])
    FILES[path] = json.dumps(d, separators=(',', ':')).encode()


# ================================================================ small
def small():
    # jars that a ship lost, half in the sand
    builds = []
    for k in range(3):
        c = Build(f'amphora{k}')
        c.patch(6.5, {'sand': 5, 'gravel': 2, 'sandstone': 1}, 0)
        c.disc(0, -1, 0, 5, 'sandstone')
        spots = set()
        while len(spots) < 13:
            a, d = c.r.random() * TAU, 5.4 * math.sqrt(c.r.random())
            x, z = round(math.cos(a) * d), round(math.sin(a) * d)
            if z != k - 1:
                spots.add((x, z))
        for i, (x, z) in enumerate(sorted(spots)):
            c.pot(x, 1 if i % 4 else 0, z, 'amphora' if i % 3 else None)
        for i in range(-5, 6):  # a rib of the ship
            if abs(i) > 2 or c.r.random() < .7:
                c.box(i, 1 if abs(i) < 5 else 2, k - 1, i, 1 if abs(i) < 4 else 2, k - 1, log('stripped_dark_oak_log', 'x'))
        c.dig(0, -1, 0, 'sea') if (0, -1, 0) in c.b else None
        c.set(0, 0, 0, 'sand')
        garden(c, 1, 6, 8)
        builds.append(c)
    sea('amphora_field', 'Amphora Field', 'A ship went down here with its whole cargo. The jars held.', builds, 'small', 10, icon='decorated_pot')

    # an anchor of a ship much larger than any that is known
    c = Build('anchor')
    iron = {'waxed_weathered_copper': 3, 'waxed_oxidized_copper': 4, 'iron_block': 0.4}
    c.patch(10, {'gravel': 3, 'sand': 3}, 0); c.disc(0, -1, 0, 8, 'gravel')
    c.line((0, 0, 0), (4, 13, 0), iron, 1)
    for i in range(-16, 17):  # the arms, a bow that rests on the ground
        a = i / 16 * 1.25
        c.blob(0, 9 - 8.5 * math.cos(a), 9 * math.sin(a), 1.2, 1.2, 1.2, iron, 0)
    for e in (-1, 1):  # the palms, each a blade that ends in a point
        for k in range(5):
            c.box(k // 2 - 2, 5 + k, e * 8, 2 - k // 2, 5 + k, e * 8, iron)
    c.box(-3, 11, 0, 9, 11, 0, log('stripped_dark_oak_log', 'x'))
    for a in range(-2, 3):  # the ring
        for b in range(-2, 3):
            if 2 <= abs(a) + abs(b) < 4 and max(abs(a), abs(b)) > 1 or abs(a) == abs(b) == 1:
                c.set(4, 16 + b, a, 'iron_block')
    c.box(4, 1, 2, 4, 14, 2, 'iron_chain[axis=y,waterlogged=true]')  # and what is left of the chain
    c.box(5, 1, 2, 12, 1, 2, 'iron_chain[axis=x,waterlogged=true]'); c.set(4, 1, 2, 'iron_block'); c.box(5, 0, 2, 12, 0, 2, 'gravel'); c.box(5, -1, 2, 12, -1, 2, 'gravel')
    c.set(-4, 0, -2, 'gravel'); c.set(-4, -1, -2, 'gravel'); c.chest(-4, 1, -2, 'flotsam', 'west')
    garden(c, 2, 6, 10)
    sea('lost_anchor', 'Lost Anchor', 'Whatever was at the other end of the chain is not there any more.', c, 'small', 8, icon='iron_chain')

    # a clam as big as a cart, with steps for those who came to kneel
    c = Build('shrine')
    c.roots(8, 5, OLD); c.disc(0, 0, 0, 8.4, OLD); c.disc(0, 1, 0, 6.4, MARBLE); c.disc(0, 2, 0, 4.4, MARBLE)
    for x, z, a in on_circle(6, 7, .3):
        h = c.r.choice((7, 7, 4, 3))
        c.box(x, 1, z, x, h, z, 'quartz_pillar[axis=y]')
        if h == 7:
            c.set(x, 8, z, 'chiseled_quartz_block'); c.set(x, 9, z, 'sea_lantern')
    for z in range(-3, 4):  # the shell
        for x in range(-3, 4):
            q = math.hypot(x / 3.4, z / 3.4)
            if q <= 1:
                c.set(x, 3, z, 'purpur_block' if q > .75 else 'pink_terracotta')
    lid = lambda x, z: round(4 + (z + 3) * .95 + 1.4 * math.sqrt(max(0, 1 - (x * x + z * z) / 12)))
    for z in range(-3, 4):  # its lid, which opens toward the south
        for x in range(-3, 4):
            if math.hypot(x, z) <= 3.4:
                near = [lid(a, b) for a, b in ((x + 1, z), (x - 1, z), (x, z - 1)) if math.hypot(a, b) <= 3.4]
                c.box(x, min([lid(x, z) - 1] + near), z, x, lid(x, z), z, 'pink_terracotta'); c.set(x, lid(x, z), z, 'purpur_block')
                if z == -3:
                    c.box(x, 4, z, x, lid(x, z), z, 'purpur_block')
    c.set(-1, 4, 1, PEARL); c.chest(1, 4, 1, 'shrine', 'south')
    garden(c, 2, 8, 14)
    sea('sunken_shrine', 'Sunken Shrine', 'Someone still comes to polish the pearl.', c, 'small', 8, icon='pink_terracotta')

    # a raft that went on without its drifter
    c = Build('raft')
    for x in range(-3, 4):
        for z in range(-4, 5):
            c.set(x, 0, z, log('stripped_oak_log' if x % 2 else 'stripped_spruce_log', 'z'))
            if abs(x) == 2:
                c.set(x, -1, z, 'barrel[facing=up,open=false]' if z % 3 == 0 else log('oak_log', 'z'))
            for h in range(1, 4):
                c.set(x, h, z, 'air')
    c.box(0, 1, 0, 0, 8, 0, 'oak_fence')
    for y in range(3, 8):
        for z in range(1, 1 + (8 - y)):
            c.set(0, y, z, 'white_wool' if c.r.random() < .85 else 'light_gray_wool')
    c.set(-2, 1, -3, fire(lit=False)); c.bed(2, 1, -3, 'south', 'light_gray'); c.chest(2, 1, 3, 'flotsam', 'west'); c.set(-2, 1, 3, 'cauldron'); c.skull(1, 1, 2, 6)
    c.set(-3, 1, 0, lamp())
    sea('drifters_raft', "Drifter's Raft", 'A bed, a sail and a tally of days that stops in the middle.', c, 'small', 6, height=on_ground(), icon='oak_boat')

    # a steel ball on a cable
    c = Build('ball')
    c.patch(5, {'gravel': 2, 'sand': 2}, 0); c.disc(0, -1, 0, 4, 'gravel')
    for x in range(-4, 5):
        for y in range(-4, 5):
            for z in range(-4, 5):
                q = math.sqrt(x * x + y * y + z * z)
                if q <= 4.2:
                    c.set(x, y + 4, z, c.pick(HULL) if q > 3.1 else 'air')
    c.box(-1, 4, 4, 1, 5, 4, 'glass'); c.box(-1, 3, 4, 1, 3, 4, HULL); c.box(-4, 4, -1, -4, 5, 1, 'glass')
    # the hatch, open: the ball is full of water now
    for (x, y, z), s in list(c.b.items()):
        if s == 'air':
            c.set(x, y, z, WATER)
    c.box(3, 4, -1, 5, 5, 0, WATER)
    c.box(0, 9, 0, 0, 24, 0, CHAIN.replace('false', 'true')); c.set(0, 9, 0, 'iron_block')
    c.chest(-2, 2, 0, 'bathysphere', 'east'); c.set(0, 7, 0, 'sea_lantern'); c.set(1, 2, -2, 'crafting_table'); c.set(0, 1, 0, 'waxed_copper_block')
    garden(c, 4, 5, 5)
    sea('bathysphere', 'Bathysphere', 'The line went slack at a depth nobody wrote down.', c, 'small', 7, icon='heavy_core')


# ================================================================ medium
def whale():
    c = Build('whale')
    bone = lambda a='y': f'bone_block[axis={a}]'
    c.patch(17, {'sand': 3, 'gravel': 2, 'mud': 1, 'clay': 1}, 0, .5)
    spine = lambda z: (2.2 * math.sin(z / 9), 4 + 4.5 * math.cos(min(1.4, abs(z) / 16)) if z < 16 else 2)
    c.disc(0, 0, -22, 9, {'sand': 3, 'gravel': 2, 'mud': 1})
    low = None
    for z in range(-15, 23):  # it lies on its belly, bow to the north
        x, y = spine(z)
        y = max(1, y - max(0, z - 8) * .45)
        c.box(round(x), min(round(y), low or 99), z, round(x), max(round(y), low or 0), z, bone('z')); low = round(y)
        if z % 2 == 0 and z < 16:
            c.set(round(x), round(y) + 1, z, bone())
        if -10 <= z <= 10 and z % 3 == 0:  # ribs
            w = 7.2 * math.cos(z / 14)
            for e in (-1, 1):
                broken = c.r.random() < .25
                for k in range(15):
                    t = k / 14 * 2.2
                    if broken and k > 6:
                        break
                    px, py = x + e * math.sin(t) * w, y - (1 - math.cos(t)) * y * .72
                    if py > -.6:
                        c.set(round(px), max(0, round(py)), z, bone('x' if t < .8 else 'y'))
    for x in range(-5, 6):  # the skull
        for y in range(1, 9):
            for z in range(-28, -14):
                q = (x / (5.2 - max(0, -18 - z) * .32)) ** 2 + ((y - 3.5) / (4.6 - max(0, -18 - z) * .28)) ** 2 + ((z + 20) / 8.5) ** 2
                if .55 < q <= 1:
                    c.set(x, y, z, bone('z') if c.r.random() < .92 else 'calcite')
    for e in (-1, 1):
        c.blob(e * 4, 5, -17, 1.2, 1.2, 1.2, WATER, 0)
        c.line((e * 5, 1, -15), (e * 2, 1, -31), bone('z'), 0)  # the jaw
        for k in range(9):  # flippers
            c.set(e * (8 + k), 1 if k < 7 else 0, -7 + k // 2, bone('x')); c.set(e * (8 + k), 1, -5 + k // 2, bone('x')) if k % 2 else None
    for k in range(6):
        for e in (-1, 1):
            c.set(round(spine(22)[0]) + e * k, 1, 23 + k // 2, bone('x'))
    c.chest(0, 1, 2, 'whale', 'south'); c.chest(0, 1, -20, 'whale', 'south')
    for _ in range(26):  # what lives on it
        z = c.r.randint(-12, 14); x = c.r.randint(-7, 7)
        if (x, 1, z) not in c.b and (x, 0, z) in c.b and '[' not in c.b[x, 0, z]:
            c.set(x, 1, z, c.r.choice(['dead_tube_coral_fan[waterlogged=true]', 'dead_horn_coral[waterlogged=true]', 'sea_pickle[pickles=4,waterlogged=true]', 'dead_fire_coral_fan[waterlogged=true]']))
    knit(c, 'bone_block')
    c.champion(6, 7, -4, 'hammerhead'); c.champion(-8, 8, 6, 'hammerhead'); c.champion(3, 1, 9, 'reefcrab'); c.champion(-4, 1, -8, 'reefcrab')
    sea('whale_fall', 'Whale Fall', 'One animal fell. A whole town moved in.', c, 'medium', 12, lands=DEEP, icon='bone_block')


def submarine():
    """A boat that broke in two. Its stern still holds air."""
    c = Build('sub')
    c.patch(12, {'gravel': 3, 'sand': 2, 'tuff': 1}, 0, .5)

    def hull(z0, z1, cx, cy, r, tip=0, fill=WATER, tilt=0.0):
        for z in range(z0, z1 + 1):
            end = min(z - z0, 6) if tip < 0 else min(z1 - z, 6) if tip > 0 else 6
            q = r * math.sqrt(max(.12, 1 - ((6 - end) / 6.6) ** 2))
            y0 = cy + (z - (z0 + z1) / 2) * tilt
            for x in range(-r - 1, r + 2):
                for y in range(-r - 1, r + 2):
                    d = math.hypot(x, y)
                    if d <= q:
                        cap = (tip < 0 and z == z0) or (tip > 0 and z == z1)
                        c.set(cx + x, round(y0) + y, z, c.pick(HULL) if d > q - 1.15 or cap else fill)
    # the bow, on its side, open to the sea
    hull(-27, -5, 3, 3, 4, -1, WATER, -.08)
    for x in range(-3, 9):
        for y in range(-3, 10):
            if c.r.random() < .55 and (x, y, -5) in c.b:
                c.set(x, y, -5, WATER)
    c.box(2, 3, -26, 4, 4, -26, 'glass')
    for e in (-1, 1):
        c.set(3 + 2 * e, 3, -24, log('stripped_warped_stem', 'z')); c.set(3 + 2 * e, 3, -23, log('stripped_warped_stem', 'z'))
    low = min(y for y in range(-3, 9) if c.b.get((3, y, -14)) == WATER)
    c.chest(3, low, -14, 'wreck', 'south'); c.set(5, 4, -10, 'redstone_lamp[lit=false]')
    # the stern, whole
    hull(5, 27, -3, 4, 5, 1, 'air')
    for z in range(5, 27):  # a deck in it
        for x in range(-6, 1):
            if c.get(x, 1, z) == 'air':
                c.set(x, 1, z, 'iron_block' if x % 2 else 'polished_andesite')
    for x in range(-8, 3):
        for y in range(-1, 10):
            if math.hypot(x + 3, y - 4) <= 5.2:
                c.set(x, y, 5, WATER if math.hypot(x + 3, y - 4) < 4 and y > 1 else c.pick(HULL))
                c.set(x, y, 9, c.pick(STEEL))  # the bulkhead
    for z in range(6, 9):
        for (x, y, q), s in list(c.b.items()):
            if q == z and s == 'air':
                c.set(x, y, z, WATER)
    # the way in is from below, so that the air stays
    c.box(-4, -1, 14, -2, 1, 16, WATER); c.box(-4, -3, 14, -2, -2, 20, WATER); c.box(-4, -1, 20, -2, 0, 20, WATER)
    for z in range(17, 27):
        for y in range(-3, 0):
            for x in range(-4, -1):
                if z > 19 or y < -1:
                    c.set(x, y, z, WATER)
    c.box(-3, 2, 11, -3, 2, 11, 'iron_block'); c.set(-3, 3, 11, 'daylight_detector[inverted=false,power=0]')
    c.chest(-5, 2, 22, 'wreck', 'east'); c.chest(-1, 2, 12, 'wreck', 'west'); c.furnace(-3, 2, 23, 'north', 'blast_furnace'); c.furnace(-2, 2, 23, 'north', 'blast_furnace')
    c.bed(-6, 2, 18, 'south', 'blue'); c.set(-3, 8, 13, 'sea_lantern'); c.set(-3, 8, 21, 'redstone_lamp[lit=false]'); c.set(-6, 2, 13, 'crafting_table')
    for z in range(8, 14):  # the tower
        for x in (-5, -4, -3, -2, -1):
            for y in (9, 10, 11, 12):
                c.set(x, y, z, c.pick(HULL)) if abs(x + 3) < 3 - (z in (8, 13)) else None
    c.box(-3, 13, 10, -3, 17, 10, 'lightning_rod[facing=up,powered=false,waterlogged=true]')
    for e in ((1, 0), (-1, 0), (0, 1), (0, -1)):  # the screw
        c.box(-3 + e[0], 4 + e[1], 28, -3 + 4 * e[0], 4 + 4 * e[1], 28, 'waxed_copper_block')
    c.set(-3, 4, 28, 'iron_block')
    for _ in range(30):
        x, z = c.r.randint(-10, 11), c.r.randint(-8, 6)
        if (x, 1, z) not in c.b and (x, 0, z) in c.b:
            c.set(x, 1, z, c.pick({'waxed_oxidized_cut_copper': 3, 'iron_block': 1, 'gravel': 2}))
    c.guard(4, 4, -18, 'drowned', 'Lost Crew', head='copper_helmet', hand='trident', health=28); c.guard(3, 4, -9, 'drowned', 'Lost Crew', head='copper_helmet', health=28)
    c.champion(-3, 2, 19, 'deepdiver')
    assert not leaks(c), leaks(c)[:9]
    sea('lost_submarine', 'Lost Submarine', 'Number seven of six. No harbour admits to having built it.', c, 'medium', 12, lands=DEEP, icon='iron_block', dry=True)


def village():
    c = Build('village')
    dirt = {'mud': 3, 'gravel': 3, 'coarse_dirt': 2, 'clay': 1}
    c.patch(28, dirt, 0, .3); c.patch(24, dirt, -1, .2)
    for x in range(-24, 25):  # the street
        for w in (-1, 0, 1):
            c.set(x, 0, w + round(math.sin(x / 7) * 2), c.pick({'cobblestone': 3, 'mossy_cobblestone': 3, 'gravel': 2}))
    dry = lambda s: s.replace('waterlogged=false', 'waterlogged=true')

    def house(x, z, w, d, h, wall, roof, broken, face):
        x0, x1, z0, z1 = x - w, x + w, z - d, z + d
        c.box(x0, 0, z0, x1, 0, z1, 'mossy_cobblestone'); c.box(x0, -4, z0, x1, -1, z1, 'cobblestone')
        c.box(x0, 1, z0, x1, h, z1, WATER)
        c.walls(x0, 1, z0, x1, h + 1, z1, wall)  # up to the roof, whose eaves begin a block outside
        for q in ((x0, z0), (x0, z1), (x1, z0), (x1, z1)):
            c.box(q[0], 1, q[1], q[0], h + 1, q[1], log('stripped_dark_oak_log'))
        top = c.gable(x0, z0, x1, z1, h + 1, roof, wall, 'x' if w > d else 'z')
        zz = z1 if face > 0 else z0
        c.box(x, 1, zz, x, 2, zz, WATER)
        for q in (x0 + 2, x1 - 2):
            c.set(q, 2, zz, 'glass_pane[east=false,north=false,south=false,waterlogged=true,west=false]' if c.r.random() < .5 else WATER)
        if broken:  # part of the roof fell in
            for p in [p for p in c.b if x0 - 1 <= p[0] <= x1 + 1 and z0 - 1 <= p[2] <= z1 + 1 and p[1] > 2]:
                if math.hypot(p[0] - broken[0] - x, p[2] - broken[1] - z) + (p[1] - 6) * -.4 < 4.2:
                    c.set(*p, WATER)
        return top
    A, B = {'spruce_planks': 5, 'oak_planks': 2, 'mossy_cobblestone': 1}, {'mossy_cobblestone': 3, 'cobblestone': 3, 'mossy_stone_bricks': 2}
    house(-17, -9, 4, 3, 4, A, 'dark_oak', (3, 2), 1); house(-6, -10, 3, 4, 4, B, 'spruce', None, 1); house(18, 9, 4, 4, 4, A, 'dark_oak', (-3, -2), -1)
    house(-12, 10, 5, 3, 4, B, 'spruce', (4, 1), -1); house(17, -10, 3, 3, 4, A, 'spruce', None, 1)
    # the church, whose tower still stands
    house(5, 13, 4, 7, 6, STONE, 'dark_prismarine', None, -1)
    c.shell(2, 0, 21, 8, 18, 27, STONE, WATER, 'stone_bricks'); c.box(5, 1, 20, 5, 3, 21, WATER)
    for y in range(13, 17):
        for q in ((5, 21), (5, 27), (2, 24), (8, 24)):
            c.box(q[0] - (q[0] == 5), y, q[1] - (q[0] != 5), q[0] + (q[0] == 5), y, q[1] + (q[0] != 5), WATER)
    c.box(2, 12, 21, 8, 12, 27, STONE); c.box(4, 12, 23, 6, 12, 25, WATER)
    for k in range(3):
        c.box(2 + k - 1, 19 + k * 2, 21 + k - 1, 8 - k + 1, 20 + k * 2, 27 - k + 1, 'dark_prismarine')
    c.box(5, 25, 24, 5, 26, 24, 'waxed_oxidized_copper')
    c.box(3, 18, 24, 7, 18, 24, log('stripped_dark_oak_log', 'x')); c.set(5, 17, 24, 'waxed_oxidized_copper'); c.set(5, 16, 24, 'iron_block')  # no bell: this one was taken
    for z in range(9, 17, 2):
        for x in (3, 7):
            c.box(x - 1, 1, z, x, 1, z, dry(stairs('spruce', 'north'))) if x == 3 else c.box(x, 1, z, x + 1, 1, z, dry(stairs('spruce', 'north')))
    c.box(4, 1, 18, 6, 1, 18, 'stone_bricks'); c.set(5, 2, 18, 'sea_lantern')
    # the well
    c.ring(0, 1, -5, 2.4, {'mossy_cobblestone': 1, 'cobblestone': 1}, 1.2); c.box(-1, -4, -6, 1, 0, -4, WATER); c.chest(0, -4, -5, 'drowned_village', 'south')
    c.chest(-14, 1, -10, 'drowned_village', 'south'); c.chest(19, 1, 11, 'drowned_village', 'north'); c.chest(5, 13, 22, 'drowned_village', 'south'); c.set(5, 12, 22, 'stone_bricks')
    c.chest(-9, 1, 11, 'drowned_village', 'west', 'barrel'); c.set(-15, 1, 11, 'crafting_table'); c.furnace(-6, 1, -13, 'south')
    for x, z in ((-22, 3), (-9, -4), (9, 4), (22, -3)):  # street lamps that still burn
        c.box(x, 1, z, x, 3, z, 'dark_oak_fence[east=false,north=false,south=false,waterlogged=true,west=false]'); c.set(x, 4, z, 'sea_lantern' if c.r.random() < .7 else 'dark_oak_planks')
    for i, q in enumerate(((-17, 1, -9), (5, 1, 11), (17, 1, 9), (-12, 1, 9), (0, 1, 3), (5, 13, 25))):
        c.guard(*q, 'drowned', 'Drowned Villager', chest='leather_chestplate', hand=('iron_hoe', 'trident', None)[i % 3], health=24)
    garden(c, 4, 26, 60)
    for _ in range(50):
        x, z = c.r.randint(-24, 24), c.r.randint(-24, 24)
        if (x, 1, z) not in c.b and c.b.get((x, 0, z)) in ('mud', 'gravel', 'clay', 'coarse_dirt'):
            c.set(x, 1, z, 'seagrass')
    sea('drowned_village', 'Drowned Village', 'The sea rose one night. The lamps have not noticed.', c, 'medium', 11, lands=DEEP, icon='sea_lantern', radius=26, uneven=(9, 5))


def market():
    c = Build('market')
    deck = {'spruce_planks': 4, 'oak_planks': 3, 'birch_planks': 1}

    def raft(x, z, w, d):
        for a in range(x - w, x + w + 1):
            for b in range(z - d, z + d + 1):
                edge = abs(a - x) == w or abs(b - z) == d
                c.set(a, 1, b, log('stripped_spruce_log', 'z' if abs(a - x) == w else 'x') if edge else c.pick(deck))
                for h in range(2, 6):
                    if (a, h, b) not in c.b:
                        c.set(a, h, b, 'air')
        for a in range(x - w + 1, x + w, 3):
            for b in range(z - d + 1, z + d, 3):
                c.set(a, 0, b, 'barrel[facing=up,open=false]')

    def stall(x, z, colour, goods, face):
        for a in (-2, 2):
            for b in (-1, 1):
                c.box(x + a, 2, z + b, x + a, 4, z + b, 'spruce_fence')
        for a in range(-2, 3):
            for b in range(-1, 2):
                c.set(x + a, 5, z + b, (colour if a % 2 else 'white') + '_wool')
            if abs(a) < 2:
                c.set(x + a, 2, z + face, goods[(a + 1) % len(goods)])
        c.set(x, 4, z, lamp(hang=True))
    raft(0, 0, 7, 6); raft(-15, 3, 5, 4); raft(14, -4, 5, 5); raft(2, 15, 5, 4); raft(-4, -15, 5, 4)
    for x0, z0, x1, z1 in ((-9, 2, -8, 3), (8, -3, 8, -2), (1, 7, 2, 10), (-4, -10, -3, -7)):  # planks between
        for x in range(x0 - 1, x1 + 2):
            for z in range(z0, z1 + 1):
                if (x, 1, z) not in c.b:
                    c.set(x, 1, z, 'spruce_slab[type=top,waterlogged=false]')
                    c.box(x, 2, z, x, 4, z, 'air')
    # the middle: the trader's own stall under a great sail
    c.box(0, 2, 0, 0, 14, 0, log('stripped_spruce_log')); c.set(0, 15, 0, lamp())
    for k in range(1, 8):  # a round tent
        c.ring(0, 13 - k, 0, k + .5, 'cyan_wool' if k % 2 else 'white_wool', 2.1)
    for a in (-5, 5):  # its poles, and lamps on the corners of the raft
        for b in (-4, 4):
            c.box(a, 2, b, a, 5, b, 'spruce_fence')
            c.set(a // 5 * 7, 2, b // 4 * 6, 'spruce_fence'); c.set(a // 5 * 7, 3, b // 4 * 6, lamp())
    c.box(-2, 2, 3, 2, 2, 3, 'barrel[facing=up,open=false]'); c.set(-2, 3, 3, 'decorated_pot[cracked=false,facing=north,waterlogged=false]', {'id': 'minecraft:decorated_pot'}); c.set(2, 3, 3, 'sea_pickle[pickles=1,waterlogged=false]'); c.set(1, 3, 3, PEARL)
    c.champion(0, 2, 2, 'pearlmonger')
    stall(-15, 2, 'orange', ['barrel[facing=up,open=false]', 'dried_kelp_block', 'melon'], 1); stall(14, -5, 'red', ['smoker[facing=south,lit=false]', 'barrel[facing=up,open=false]', 'dried_kelp_block'], 1)
    stall(2, 16, 'lime', ['pumpkin', 'hay_block[axis=y]', 'melon'], -1)
    c.bed(-7, 2, -17, 'south', 'cyan'); c.bed(-5, 2, -17, 'south', 'white'); c.set(-2, 2, -14, fire()); c.set(-1, 2, -16, 'cartography_table'); c.gable(-8, -18, -4, -15, 5, 'spruce', None, 'x', 0)
    for a in (-8, -4):
        for b in (-18, -15):
            c.box(a, 2, b, a, 4, b, 'spruce_fence')
    c.mob(-13, 2, 5, 'villager', VillagerData={'profession': 'minecraft:fisherman', 'level': 3, 'type': 'minecraft:swamp'}); c.mob(13, 2, -2, 'villager', VillagerData={'profession': 'minecraft:cartographer', 'level': 2, 'type': 'minecraft:savanna'})
    c.mob(1, 2, 14, 'villager', VillagerData={'profession': 'minecraft:butcher', 'level': 2, 'type': 'minecraft:plains'}); c.mob(-3, 2, -3, 'cat')
    sea('sea_market', 'Sea Market', 'It ties up wherever the fishing is good. Pearls are as good as money here.', c, 'medium', 2, height=on_ground(), icon='barrel', radius=20, uneven=(1, 1), dry=True)


# ================================================================ large
def station():
    """Domes on legs, dry inside, with a pool to come in by. Nothing in it can hold water but
    the pool, or the sea would come in through it."""
    c = Build('station')
    B, H = 7, 'light_gray_concrete'  # the floors' height
    glass = 'light_blue_stained_glass'

    def dome(x, z, r, h, window=True, floor='polished_andesite'):
        c.disc(x, B - 1, z, r + .4, H); c.disc(x, B - 2, z, r - 1.5, H)
        c.disc(x, B, z, r + .4, H); c.disc(x, B, z, r - 1, {floor: 6, 'smooth_stone': 2})
        for y in range(B + 1, B + h + 1):
            c.disc(x, y, z, r - .8, 'air'); c.ring(x, y, z, r + .4, H, 1.4)
        c.ring(x, B + h + 1, z, r + .8, 'waxed_exposed_copper', 1.8); c.ring(x, B, z, r + .8, 'waxed_exposed_copper', 1.4)
        c.dome(x, B + h + 1, z, r, H, .7, 1.3)
        for (px, y, pz), s in list(c.b.items()):  # glass between eight ribs
            if s == H and y > B + h + 1 and math.hypot(px - x, pz - z) <= r + .5:
                if abs(math.sin(math.atan2(pz - z, px - x) * 4)) > .35:
                    c.b[px, y, pz] = glass
        for k in range(int(r * .7) + 1):
            q = r * r - (k / .7) ** 2
            if q > 0 and math.sqrt(q) - 1.4 > 0:
                c.disc(x, B + h + 1 + k, z, math.sqrt(q) - 1.3, 'air')
        top = int(r * .7)
        c.disc(x, B + h + 1 + top, z, math.sqrt(r * r - (top / .7) ** 2) + .2, glass); c.disc(x, B + h + 1 + top, z, 1.6, 'sea_lantern')
        if window:
            for px, pz, a in on_circle(round(r * 5), r - .1):
                if abs(math.sin(a * 4)) < .75:
                    for y in range(B + 2, B + h + 1):
                        c.set(x + px, y, z + pz, glass)
        for px, pz, _ in on_circle(6, r - 2, .5):  # legs
            c.box(x + px, -5, z + pz, x + px, B - 1, z + pz, 'waxed_oxidized_copper'); c.disc(x + px, 0, z + pz, 1.3, 'waxed_oxidized_cut_copper')

    def tube(x0, z0, x1, z1):
        along = 'x' if z0 == z1 else 'z'
        for t in range((x0 if along == 'x' else z0), (x1 if along == 'x' else z1) + 1):
            for w in range(-3, 4):
                for y in range(-1, 6):
                    d = math.hypot(w, y - 2)
                    if d <= 3.3:
                        x, z = (t, z0 + w) if along == 'x' else (x0 + w, t)
                        s = H if t % 6 == 0 or y < 1 else glass
                        c.set(x, B + y, z, s if d > 2.3 or y < 1 else 'air')
    R = 27
    for x, z in ((R, 0), (-R, 0), (0, R), (0, -R)):
        dome(x, z, 9, 4)
    dome(0, 0, 13, 6)
    tube(12, 0, R - 8, 0); tube(-R + 8, 0, -12, 0); tube(0, 12, 0, R - 8); tube(0, -R + 8, 0, -12)
    for s, (x, z) in enumerate(((1, 0), (-1, 0), (0, 1), (0, -1))):  # doorways
        for k in list(range(10, 14)) + list(range(R - 10, R - 6)):
            for w in (-1, 0, 1):
                for y in (1, 2, 3):
                    c.set(x * k + abs(z) * w, B + y, z * k + abs(x) * w, 'air')
    # the pool, in the southern dome: from below straight up into the room
    c.disc(0, B, R, 3.6, 'yellow_concrete')
    for y in range(B - 2, B + 1):
        c.disc(0, y, R, 2.6, WATER)
    c.box(-1, B - 5, R - 1, 1, B - 3, R + 1, WATER)
    for px, pz, _ in on_circle(4, 5, .8):
        c.set(px, B + 1, R + pz, 'iron_block'); c.set(px, B + 2, R + pz, 'sea_lantern')
    for x in (-6, -5, 5, 6):  # lockers
        c.box(x, B + 1, R + 4, x, B + 2, R + 4, 'waxed_copper_block' if x % 2 else 'iron_block')
    c.chest(-6, B + 1, R - 2, 'station', 'east'); c.chest(6, B + 1, R - 2, 'station', 'west')
    # the middle: the Foreman's floor, with the drill
    c.box(-1, B - 6, -1, 1, B - 3, 1, 'iron_block'); c.box(0, -3, 0, 0, B - 6, 0, 'waxed_cut_copper'); c.disc(0, B, 0, 3, 'yellow_concrete'); c.disc(0, B, 0, 2, 'iron_block')
    c.box(-1, B + 1, -1, 1, B + 3, 1, 'waxed_copper_block'); c.box(0, B + 4, 0, 0, B + 13, 0, 'waxed_cut_copper'); c.set(0, B + 2, 1, 'redstone_lamp[lit=true]'); c.set(0, B + 2, -1, 'redstone_lamp[lit=true]')
    for px, pz, a in on_circle(8, 9.4, .39):
        c.set(px, B + 1, pz, 'blast_furnace[facing=' + toward(px, pz) + ',lit=true]', {'id': 'minecraft:blast_furnace'}); c.set(px, B + 2, pz, 'waxed_copper_block' if a % 1 > .4 else 'redstone_lamp[lit=true]')
    c.champion(5, B + 1, 4, 'foreman'); c.champion(-5, B + 1, -5, 'deepdiver')
    # east: bunks and kitchen
    for k, (z, col) in enumerate(((-6, 'blue'), (-3, 'blue'), (3, 'gray'), (6, 'gray'))):
        c.bed(R + 3, B + 1, z, 'east', col)
        c.set(R + 5 if abs(z) < 5 else R + 5, B + 1, z, 'iron_block') if (R + 5, B + 1, z) not in c.b else None
    c.furnace(R - 3, B + 1, -6, 'south', 'smoker', True); c.set(R - 2, B + 1, -7, 'crafting_table'); c.chest(R - 4, B + 1, 6, 'station', 'north', 'barrel'); c.box(R - 1, B + 1, -1, R, B + 1, 1, 'smooth_stone'); c.champion(R - 4, B + 1, 2, 'deepdiver')
    # west: what they studied
    for z in (-4, 0, 4):
        c.box(-R - 5, B + 1, z - 1, -R - 3, B + 1, z + 1, 'iron_block')
        for x in range(-5, -2):
            for w in (-1, 0, 1):
                for y in (2, 3, 4):
                    c.set(-R + x, B + y, z + w, WATER if x == -4 and w == 0 and y < 4 else glass if y < 4 else 'iron_block')
    c.set(-R + 3, B + 1, 6, 'cartography_table'); c.set(-R + 4, B + 1, 5, 'smithing_table'); c.box(-R + 1, B + 1, -7, -R + 4, B + 2, -7, 'bookshelf'); c.chest(-R + 5, B + 1, -5, 'station', 'west'); c.champion(-R + 3, B + 1, -2, 'deepdiver')
    # north: the ore, and what is worth a lock
    for x, z, h in ((-5, -R - 4, 2), (-4, -R - 5, 1), (4, -R - 4, 2), (5, -R - 3, 1), (-6, -R, 1), (6, -R + 1, 1)):
        c.box(x, B + 1, z, x, B + h, z, {'fathoms:abyssal_ore': 1, 'raw_iron_block': 1, 'raw_copper_block': 2, 'cobbled_deepslate': 3})
    c.box(-1, B + 1, -R - 6, 1, B + 1, -R - 5, 'iron_block'); c.chest(0, B + 2, -R - 5, 'station_treasure', 'south'); c.chest(3, B + 1, -R + 4, 'station', 'west'); c.set(0, B + 1, -R, 'fathoms:abyssal_block'); c.champion(3, B + 1, -R - 1, 'deepdiver')
    # lamps outside, and the pipe that takes what the drill brings up out to the sea
    for px, pz, _ in on_circle(8, 21, .39):
        c.box(px, -3, pz, px, 5, pz, 'waxed_oxidized_copper'); c.set(px, 6, pz, 'sea_lantern')
    pipe = [(2, z) for z in range(0, -15, -1)] + [(x, -14) for x in range(3, 38)]
    for k, (x, z) in enumerate(pipe):
        c.box(x, 1, z - 1, x + 1, 2, z, 'waxed_oxidized_cut_copper' if k % 5 == 0 else 'waxed_weathered_copper')
        if k % 10 == 5:
            c.box(x, -3, z, x, 0, z, 'waxed_oxidized_copper')
    c.box(39, -4, -15, 40, 2, -14, 'waxed_weathered_copper'); c.box(38, -4, -16, 41, 0, -13, 'waxed_oxidized_cut_copper')
    seal(c, glass)
    assert not leaks(c), leaks(c)[:9]
    sea('deep_station', 'Deep Station', 'They were paid by the ton. The last shift never clocked out.', c, 'large', 12, lands=DEEP, icon='sea_lantern', dry=True, uneven=(15, 7))


def maw():
    """A ring of rock like teeth around a pit. On the island in the middle hangs the bell; the
    Kraken lies in the pit, 15 blocks from it."""
    c = Build('maw')
    rock = {'blackstone': 4, 'deepslate': 4, 'cobbled_deepslate': 2, 'basalt[axis=y]': 2, 'tuff': 1}
    ground = {'gravel': 3, 'mud': 2, 'blackstone': 2, 'soul_soil': 1}
    for x in range(-34, 35):
        for z in range(-34, 35):
            d = math.hypot(x, z)
            if d > 31.5 + math.sin(math.atan2(z, x) * 9) * 1.5:
                continue
            # shallow round the island (where the arms rise), deep under where the Kraken lies
            deep = 0 if d < 6 else -3 if d < 12.5 else -9 if d < 21 else round(-9 + (d - 21) * .9)
            if 12.5 <= d < 21:
                deep -= round(2 * math.sin((d - 12.5) / 8.5 * math.pi))
            deep = min(0, deep + c.r.choice((0, 0, 0, 1)) * (d > 12.5))
            for k in range(3 if d < 11 or 13.5 < d < 20 else 8):
                c.set(x, deep - k, z, c.pick(ground if k == 0 and d > 6 else rock))
            for y in range(deep + 1, 13 if d < 24 else 1):
                c.set(x, y, z, WATER)
    # the teeth
    for i, (x, z, a) in enumerate(on_circle(17, 28)):
        h = 13 + c.r.randint(-4, 6)
        for y in range(-7, h + 1):
            t = max(0, y) / h
            q = 3.6 * (1 - t) + .7
            q = max(q, 1.05); lean = 5 * t * t
            c.blob(x - math.cos(a) * lean, y, z - math.sin(a) * lean, q, .8, q, rock if t < .8 else {'calcite': 2, 'tuff': 1}, .1)
    for i, (x, z, a) in enumerate(on_circle(11, 32, .2)):
        c.cone(x, -2, z, 2.4, 6 + c.r.randint(0, 4), rock, False)
    # the island, and the ribs that lead to it
    c.disc(0, 0, 0, 5.6, {'polished_blackstone_bricks': 3, 'cracked_polished_blackstone_bricks': 2, 'blackstone': 1}); c.disc(0, 1, 0, 2.6, 'polished_blackstone_bricks')
    for px, pz, a in on_circle(4, 4, TAU / 8):
        c.box(px, 1, pz, px, 5, pz, 'bone_block[axis=y]'); c.set(px, 6, pz, 'sea_lantern' if a < 3 else 'bone_block[axis=y]')
    bell(c, 0, 3, 0, 'crying_obsidian')
    for a in (0.0, 2.2, 4.1):
        for k in range(23):
            d = 5 + k
            c.blob(math.cos(a) * d, -1 + 4 * math.sin(k / 22 * math.pi), math.sin(a) * d, .9, .7, .9, 'bone_block[axis=x]', 0)
    # what it caught: half a ship among the teeth, masts, anchors
    for z in range(-9, 6):
        for x in range(-4, 5):
            for y in range(0, 6):
                q = math.hypot(x / 4.2, (5 - y) / 5.5)
                if .72 < q <= 1 and c.r.random() < .8:
                    c.set(20 + x + z // 4, y - 8 + (z + 9) // 2, z, c.pick(PLANK))
    c.chest(18, -8, -7, 'maw', 'south'); c.set(18, -9, -7, 'dark_oak_planks'); c.set(18, -7, -7, WATER)
    c.line((-19, -9, 8), (-12, 7, 16), log('stripped_dark_oak_log'), 0); c.line((-17, 1, 6), (-13, 1, 15), log('stripped_dark_oak_log', 'x'), 0)
    knit(c, 'stripped_dark_oak_log', 'bone_block', 'calcite', 'tuff'); crumble(c, *PLANK)
    for x, z in ((-20, -10), (6, 22), (-8, -21)):
        c.set(x, -8, z, 'gravel'); c.chest(x, -7, z, 'maw', toward(x, z)); c.set(x + 1, -7, z, 'bone_block[axis=y]')
        c.set(x + 1, -8, z, 'gravel')
    for _ in range(26):
        a, d = c.r.random() * TAU, 22 + c.r.random() * 5
        x, z = round(math.cos(a) * d), round(math.sin(a) * d)
        for y in range(-12, 4):
            if c.b.get((x, y, z)) == WATER and '[' not in c.b.get((x, y - 1, z), '['):
                c.set(x, y, z, c.r.choice(['sea_pickle[pickles=2,waterlogged=true]', 'magma_block', 'dead_brain_coral[waterlogged=true]']))
                break
    sea('krakens_maw', "The Kraken's Maw", 'Ships do not sink here. They are swallowed.', c, 'large', 8, lands=DEEP, boss='kraken', icon='crying_obsidian', uneven=(16, 7), radius=32)


def city():
    """A round city: the Empress's court in the middle, open to all sides, a ring of houses and
    halls, a wall with four gates."""
    c = Build('city')
    pave = {'prismarine_bricks': 5, 'prismarine': 3, 'smooth_quartz': 1}
    R = 56
    for x in range(-R - 4, R + 5):
        for z in range(-R - 4, R + 5):
            d = math.hypot(x, z)
            if d > R + 2.5 + math.sin(math.atan2(z, x) * 11) * 1.2:
                continue
            street = abs(x) < 4 or abs(z) < 4 or 25 < d < 29
            c.set(x, 0, z, c.pick(MARBLE if d < 24 and (int(d) % 6 == 0) else pave if d < 25 or street else {'sand': 4, 'gravel': 1, 'prismarine': 1}))
            c.set(x, -1, z, 'prismarine' if d < 53 else 'stone')
            for y in range(1, 9 if d < 25 else 4):
                c.set(x, y, z, WATER)
    c.roots(R, 14, {'prismarine': 3, 'stone': 2, 'prismarine_bricks': 1}, hole=R - 3)
    # the court: a low round terrace, the bell on it, sixteen columns far enough out to fight in
    c.disc(0, 1, 0, 8.4, MARBLE); c.disc(0, 2, 0, 5.4, MARBLE); c.disc(0, 2, 0, 3.4, 'dark_prismarine')
    bell(c, 0, 4, 0, PEARL); c.set(0, 2, 0, 'sea_lantern')
    for i, (x, z, a) in enumerate(on_circle(16, 22, TAU / 32)):
        h = c.r.choice((14, 14, 14, 9, 5))
        c.box(x - 1, 1, z - 1, x + 1, 1, z + 1, 'quartz_bricks'); c.box(x, 2, z, x, h, z, 'quartz_pillar[axis=y]')
        if h == 14:
            c.box(x - 1, 15, z - 1, x + 1, 15, z + 1, 'quartz_bricks'); c.set(x, 16, z, 'sea_lantern')
    tops = [p for p in on_circle(16, 22, TAU / 32)]
    for i in (0, 1, 2, 5, 6, 9, 12, 13, 14):  # pieces of the ring that lay on them
        (x0, z0, _), (x1, z1, _) = tops[i], tops[(i + 1) % 16]
        if all(c.get(x, 15, z) == 'quartz_bricks' for x, z in ((x0, z0), (x1, z1))):
            c.line((x0, 15, z0), (x1, 15, z1), MARBLE, 1)

    def tower(x, z, r, h, cap):
        c.tube(x, 0, h, z, r, OLD, WATER, 1.3)
        for y in range(4, h - 2, 6):
            for px, pz, _ in on_circle(4, r - .4):
                c.box(x + px, y, z + pz, x + px, y + 2, z + pz, 'light_blue_stained_glass' if y % 4 else WATER)
        c.disc(x, h + 1, z, r + 1.3, MARBLE)
        c.dome(x, h + 2, z, r, cap, 1.1); c.set(x, h + 3 + int(r * 1.1), z, 'sea_lantern'); c.disc(x, 0, z, r - 1, MARBLE)
        t = toward(x, z); dx, dz = SIDES[t]
        for k in range(int(r) - 2, int(r) + 2):
            for w in (-1, 0, 1):
                c.box(x + dx * k + abs(dz) * w, 1, z + dz * k + abs(dx) * w, x + dx * k + abs(dz) * w, 4 - (w != 0), z + dz * k + abs(dx) * w, WATER)

    def house(x, z, w, d, h, ruin):
        c.box(x - w, 0, z - d, x + w, 0, z + d, MARBLE)
        c.box(x - w, 1, z - d, x + w, h, z + d, WATER); c.walls(x - w, 1, z - d, x + w, h, z + d, OLD)
        t = toward(x, z); dx, dz = SIDES[t]
        e = w if dx else d
        for k in (-1, 0, 1):
            c.box(x + dx * e + abs(dz) * k, 1, z + dz * e + abs(dx) * k, x + dx * e + abs(dz) * k, 3, z + dz * e + abs(dx) * k, WATER)
        for k in range(-min(w, d) + 2, min(w, d) - 1, 2):
            for q in ((x + k, z - d), (x + k, z + d), (x - w, z + k), (x + w, z + k)):
                c.set(q[0], h - 2, q[1], 'light_blue_stained_glass' if c.r.random() < .4 else WATER)
        if ruin:
            for p in [p for p in c.b if abs(p[0] - x) <= w and abs(p[2] - z) <= d and p[1] > 1]:
                if p[1] > 2 + 3 * (1 + math.sin(p[0] * .7 + x) + math.sin(p[2] * .6 + z)) / 1.6:
                    c.set(*p, WATER)
        else:
            c.box(x - w, h + 1, z - d, x + w, h + 1, z + d, 'dark_prismarine'); c.box(x - w + 1, h + 2, z - d + 1, x + w - 1, h + 2, z + d - 1, 'dark_prismarine'); c.set(x, h, z, 'sea_lantern')
    # the ring of houses, by quarters, with towers at the corners
    for sx, sz in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
        tower(sx * 33, sz * 33, 6, 13 + 2 * (sx + sz), {'dark_prismarine': 3, 'waxed_oxidized_cut_copper': 2})
        for x, z, w, d, h in ((12, 34, 4, 4, 6), (12, 46, 5, 4, 5), (22, 42, 4, 5, 6), (34, 12, 4, 4, 6), (46, 12, 4, 5, 5), (43, 23, 5, 4, 7)):
            house(sx * x, sz * z, w, d, h, c.r.random() < .45)
        for x, z in ((24, 24), (8, 27), (27, 8)):
            c.box(sx * x, 1, sz * z, sx * x, 4, sz * z, 'quartz_pillar[axis=y]'); c.set(sx * x, 5, sz * z, 'sea_lantern')
    # the wall and its gates
    for x in range(-R - 1, R + 2):
        for z in range(-R - 1, R + 2):
            d, a = math.hypot(x, z), math.atan2(z, x)
            if R - 2 < d <= R:
                gate = min(abs(x), abs(z)) < 5
                h = 0 if gate else 8 + round(2.4 * math.sin(a * 7) + 1.5 * math.sin(a * 17))
                for y in range(1, h):
                    c.set(x, y, z, c.pick(OLD))
    for x, z in ((R - 1, 0), (1 - R, 0), (0, R - 1), (0, 1 - R)):
        for w in (-6, 6):
            px, pz = (x, w) if z == 0 else (w, z)
            c.box(px - 1, 0, pz - 1, px + 1, 14, pz + 1, MARBLE); c.set(px, 15, pz, 'sea_lantern')
        for w in range(-5, 6):
            px, pz = (x, w) if z == 0 else (w, z)
            c.box(px, 12 - abs(w) // 2, pz, px, 13, pz, MARBLE)
    # four great halls on the streets, each with something of its own
    def hall(x, z, name):
        dx, dz = SIDES[toward(x, z)]
        w, d = (9, 6) if dz else (6, 9)
        c.box(x - w, 0, z - d, x + w, 0, z + d, MARBLE); c.box(x - w, 1, z - d, x + w, 9, z + d, WATER)
        for a in range(-w, w + 1):
            for b in range(-d, d + 1):
                if (abs(a) == w or abs(b) == d) and (a + b) % 3 == 0:
                    c.box(x + a, 1, z + b, x + a, 9, z + b, 'quartz_pillar[axis=y]')
        for k in range(5):
            c.box(x - w - 1 + k, 10 + k, z - d - 1 + k, x + w + 1 - k, 10 + k, z + d + 1 - k, 'smooth_quartz' if k == 0 else 'waxed_oxidized_cut_copper')
        c.box(x - w + 2, 10, z - d + 2, x + w - 2, 10, z + d - 2, WATER); c.set(x, 14, z, 'sea_lantern')
        c.chest(x, 2, z, 'city_treasure' if name in ('throne', 'vault') else 'city', toward(x, z)); c.set(x, 1, z, 'chiseled_quartz_block')
        if name == 'vault':
            for a, b in ((2, 0), (-2, 0), (0, 2), (0, -2)):
                c.box(x + a, 1, z + b, x + a, 1 + c.r.randint(0, 1), z + b, c.r.choice(['gold_block', PEARL, 'lapis_block']))
        elif name == 'garden':
            for _ in range(40):
                a, b = c.r.randint(-w + 1, w - 1), c.r.randint(-d + 1, d - 1)
                if c.b.get((x + a, 1, z + b)) == WATER:
                    c.set(x + a, 1, z + b, c.r.choice(['tube_coral_block', 'brain_coral_block', 'fire_coral_block', 'horn_coral_block'] + [p for p in PLANTS if p != 'seagrass']))
        else:
            for a in (-3, 3):
                c.box(x + a * abs(dz), 1, z + a * abs(dx), x + a * abs(dz), 3, z + a * abs(dx), 'gold_block' if name == 'throne' else 'dark_prismarine')
    for (x, z), n in zip(((0, -41), (41, 0), (0, 41), (-41, 0)), ('throne', 'garden', 'vault', 'library')):
        hall(x, z, n)
    for sx, sz in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
        c.chest(sx * 33, 1, sz * 33, 'city', toward(sx, sz * 2)); c.chest(sx * 46, 1, sz * 12, 'city', toward(sx * 2, sz), 'chest') if sx * sz > 0 else c.pot(sx * 12, 1, sz * 46, 'amphora')
        c.champion(sx * 28, 2, sz * 20, 'tigershark' if sx * sz > 0 else 'lumajelly'); c.guard(sx * 20, 1, sz * 28, 'drowned', 'City Guard', head='golden_helmet', chest='golden_chestplate', hand='trident', health=30)
        c.guard(sx * 40, 1, sz * 10, 'drowned', 'City Guard', head='golden_helmet', hand='trident', health=30); c.champion(sx * 14, 7, sz * 38, 'moonjelly')
    crumble(c, *OLD, 'light_blue_stained_glass')
    garden(c, 26, 54, 260)
    sea('sunken_city', 'The Sunken City', 'It did not sink. It was invited.', c, 'large', 11, lands=DEEP, boss='empress', icon='prismarine_bricks', uneven=(18, 7), radius=44)


def draw():
    small(); whale(); submarine(); village(); market(); station(); maw(); city()
