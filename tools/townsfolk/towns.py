"""How a village is put together: squares, streets, avenues, gates and what lies between."""
import math

import plans
from base import CHAIN, NS, SIDES, Build, candle, fire, full, lamp, leaves, log, pool, pool_nothing, pool_tree, put, slab, stairs, trapdoor
from plans import adult, animal, fountain, guard, joint, kind_stone, open_ground, post_lamp, rail, who
from shell import beam, fence, flower, pot
from special import SPECIAL

FALLBACK = {}
JOB = ('farmer', 'fisherman', 'shepherd', 'fletcher', 'librarian', 'cartographer', 'cleric', 'armorer', 'weaponsmith', 'toolsmith', 'butcher', 'leatherworker', 'mason')


def base(b, s, x0, z0, x1, z1, what=None, legs=True):
    """A square's ground, with room over it."""
    for x in range(x0, x1 + 1):
        for z in range(z0, z1 + 1):
            b.set(x, 0, z, b.pick(what or s.path))
            for h in range(1, 5):
                b.set(x, h, z, 'air')
    if s.wet and legs:
        for x in range(x0, x1 + 1, 6):
            for z in range(z0, z1 + 1, 6):
                b.box(x, -7 if s.id != 'driftmoor' else -1, z, x, -1, z, beam(s))


def heart(b, s, size):
    """The unseen mark by which the plugin knows the village."""
    b.entities.append(((.5, 6.0, .5), {'id': 'minecraft:marker', 'Tags': [f'{NS}.heart', f'{NS}.style.{s.id}', f'{NS}.size.{size}'], 'Rotation': [0.0, 0.0]}))


def bell(b, s, x, z):
    """The bell under a small roof of its own."""
    stone = kind_stone(s)
    b.set(x, 0, z, full(stone))
    for d in (-1, 1):
        b.box(x + d, 1, z, x + d, 3, z, fence(s))
        b.set(x + d, 0, z, full(stone))
    b.box(x - 1, 4, z, x + 1, 4, z, full(s.wood))
    b.set(x, 3, z, 'bell[attachment=ceiling,facing=north,powered=false]', {'id': 'minecraft:bell'})
    for d in (-1, 0, 1):
        b.set(x + d, 5, z, slab(s.wood))


def planter(b, s, x, z, r=1):
    stone = kind_stone(s)
    for i in range(-r, r + 1):
        for k in range(-r, r + 1):
            if max(abs(i), abs(k)) == r:
                b.set(x + i, 1, z + k, slab(stone, 'top'))
            else:
                b.set(x + i, 1, z + k, 'dirt' if s.wet or 'sand' in s.soil else s.soil)
                b.set(x + i, 0, z + k, 'dirt')
    bush = 'oak' if s.bush in ('flowering_azalea', 'azalea', 'orange_poplar', 'mangrove') else s.bush
    b.tree(x, 2, z, 4, bush, s.bush, 2.1)


def seat(b, s, x, z, face):
    b.set(x, 1, z, stairs(s.wood, face))


def stall(b, s, x, z, goods=None):
    """Four posts, a striped cloth and a counter; whoever sells stands behind it."""
    c = b.r.choice(s.rugs)
    c = c if c != 'white' else s.flag
    for i in (-1, 1):
        b.box(x + i, 1, z, x + i, 2, z, fence(s)); b.box(x + i, 1, z + 2, x + i, 2, z + 2, fence(s))
    for i in (-1, 0, 1):
        for k in range(0, 3):
            b.set(x + i, 3, z + k, f'{c}_wool' if i else 'white_wool')
    b.set(x, 1, z, b.r.choice(goods or ('melon', 'pumpkin', 'hay_block[axis=y]', 'dried_kelp_block', full(s.wood))))
    b.person(x, 1, z + 1, who(s, b.r.choice(('man', 'woman', 'worker'))), b.r.choice(('farmer', 'shepherd', 'fisherman', 'butcher', 'fletcher')))


def monument(b, s, x, z):
    """What stands in the middle of a big square: every kind of village has its own."""
    stone = kind_stone(s)
    n = 5
    for i in range(-n, n + 1):
        for k in range(-n, n + 1):
            d = math.hypot(i, k)
            if d <= 3.6:
                b.set(x + i, 0, z + k, full(stone)); b.set(x + i, 1, z + k, 'water[level=0]')
            elif d <= 4.7:
                b.set(x + i, 0, z + k, full(stone)); b.set(x + i, 1, z + k, full(stone) if (i * i + k * k) % 3 else slab(stone, 'top'))
    b.box(x - 1, 1, z - 1, x + 1, 2, z + 1, full(stone))
    b.box(x, 3, z, x, 6, z, beam(s) if s.frame.endswith('_log') else full(stone))
    for i, k in SIDES.values():
        b.set(x + i, 3, z + k, stairs(stone, {(0, -1): 'south', (0, 1): 'north', (-1, 0): 'east', (1, 0): 'west'}[i, k]))
    if s.roof[0] == 'cap':
        for i in range(-2, 3):
            for k in range(-2, 3):
                if abs(i) + abs(k) < 4:
                    b.set(x + i, 7, z + k, 'red_mushroom_block'); 
        b.box(x - 1, 8, z - 1, x + 1, 8, z + 1, 'red_mushroom_block')
    else:
        for i, k in SIDES.values():
            b.set(x + i, 6, z + k, fence(s)); b.set(x + i, 5, z + k, lamp(s.lamp, True))
            b.set(x + i, 7, z + k, slab(s.wood))
        b.set(x, 7, z, full(s.wood)); b.set(x, 8, z, f'{s.flag}_banner[rotation=8]', {'id': 'minecraft:banner'})


def small_centre(s, seed, size, n):
    """A well, a fire or a tree where three or four ways meet."""
    b = Build(f'{s.id}{size}{seed}')
    r = 5 if size == 'hamlet' else 9
    soil = s.path if s.wet or size != 'hamlet' else s.soil
    base(b, s, -r, -r, r, r, soil)
    for x in range(-r, r + 1):
        for z in range(-r, r + 1):
            d = math.hypot(x, z)
            if not s.wet:
                b.set(x, 0, z, b.pick(s.path) if d < r - .3 or abs(x) <= 1 or abs(z) <= 1 else s.soil)
    stone = kind_stone(s)
    if n == 0:  # a well
        for x in range(-1, 2):
            for z in range(-1, 2):
                b.set(x, 1, z, full(stone) if x or z else 'water[level=0]')
                b.set(x, 0, z, full(stone))
        for x in (-1, 1):
            for z in (-1, 1):
                b.box(x, 2, z, x, 3, z, fence(s))
        b.box(-1, 4, -1, 1, 4, 1, full(s.wood)); b.set(0, 5, 0, full(s.wood))
        for x, z, f in ((-1, 0, 'east'), (1, 0, 'west'), (0, -1, 'south'), (0, 1, 'north')):
            b.set(x, 5, z, slab(s.wood))
        b.set(0, 3, 0, lamp(s.lamp, True))
    elif n == 1:  # a tree with a seat round it
        planter(b, s, 0, 0, 1)
    else:  # a fire everybody sits at
        b.set(0, 0, 0, full(stone)); b.set(0, 1, 0, fire())
        for x, z, f in ((-2, -1, 'west'), (-2, 1, 'west'), (2, -1, 'east'), (2, 1, 'east'), (-1, 2, 'south'), (1, 2, 'south'), (1, -2, 'north'), (-1, -2, 'north')):
            seat(b, s, x, z, f)
    if size == 'hamlet':
        bell(b, s, 3, 3); post_lamp(b, s, -4, -4); post_lamp(b, s, 4, -4); b.set(-4, 1, 4, 'hay_block[axis=x]')
        guard(b, s, -3, 1, 3)
    else:
        bell(b, s, 5, 5)
        for x, z in ((-8, -8), (8, -8), (-8, 8), (8, 8)):
            post_lamp(b, s, x, z)
        stall(b, s, -5, -6); stall(b, s, 5, -6)
        b.set(-5, 1, 5, 'hay_block[axis=x]'); b.set(-6, 1, 5, 'hay_block[axis=x]'); b.set(-5, 1, 6, leaves(s.bush)); b.set(-6, 1, 6, leaves(s.bush))
        guard(b, s, -3, 1, 4); guard(b, s, 4, 1, -3)
    b.person(2, 1, -4 if r > 5 else -3, adult(b, s)); b.person(-2, 1, -4 if r > 5 else -3, adult(b, s))
    heart(b, s, size)
    for f, (dx, dz) in SIDES.items():
        b.joint(dx * r, 1, dz * r, f, 'street', 'street', f'{s.id}/streets', 'air', prio=10)
    return b


def square(s, seed, size):
    """Of a town (r 19) or a city (r 23): avenues out of the sides, and beside each of them a
    place for one of the big buildings."""
    b = Build(f'{s.id}{size}{seed}')
    r = 19 if size == 'town' else 23
    stone = kind_stone(s)
    base(b, s, -r, -r, r, r)
    for x in range(-r, r + 1):
        for z in range(-r, r + 1):
            m = max(abs(x), abs(z))
            if m == r - 5 or (m > r - 5 and min(abs(x), abs(z)) == 4):
                b.set(x, 0, z, full(stone))
            elif 5 <= math.hypot(x, z) < 6.3:
                b.set(x, 0, z, full(stone))
    monument(b, s, 0, 0)
    for x in (-1, 1):
        for z in (-1, 1):
            planter(b, s, x * 9, z * 9, 1)
            for i, f in ((-2, 'west'), (2, 'east')):
                seat(b, s, x * 9 + i, z * 9, f)
            post_lamp(b, s, x * 13, z * 13, 1, 3); post_lamp(b, s, x * 13, z * 6, 1, 3); post_lamp(b, s, x * 6, z * 13, 1, 3)
    n = 0
    for x in (-11, 11) if size == 'town' else (-12, 12, -16, 16):
        for z in (-4, 2):
            stall(b, s, x, z)
    bell(b, s, 0, -9)
    for x, z in ((-7, 0), (7, 0)) + (((-7, 5), (7, -5)) if size == 'city' else ()):
        guard(b, s, x, 1, z)
    for x, z in ((3, -7), (-3, -7), (5, 6), (-5, 6), (0, 8), (-8, -5), (8, -5))[:5 if size == 'town' else 7]:
        b.person(x, 1, z, adult(b, s))
    heart(b, s, size)
    slots = [('hall', 'north' if size == 'town' else None)]
    c = r // 2 + 3 if size == 'town' else 13
    ways = ('west', 'east', 'south') if size == 'town' else ('north', 'south', 'west', 'east')
    for f in ways:
        dx, dz = SIDES[f]
        b.joint(dx * r, 1, dz * r, f, 'avenue', 'avenue', f'{s.id}/avenues', 'air', prio=30)
    if size == 'town':
        b.joint(0, 1, -r, 'north', 'plot', 'plot', f'{s.id}/hall', 'air', prio=25)
        places = {('west', -1): 'inn', ('west', 1): 'market', ('east', -1): 'temple', ('east', 1): 'watch', ('south', -1): 'special', ('south', 1): 'school'}
    else:
        places = {('north', -1): 'hall', ('north', 1): 'inn', ('west', -1): 'temple', ('west', 1): 'market', ('east', -1): 'special', ('east', 1): 'bath', ('south', -1): 'school', ('south', 1): 'stable'}
    for (f, side), what in places.items():
        dx, dz = SIDES[f]
        x, z = (dx * r, side * c) if dx else (side * c, dz * r)
        b.joint(x, 1, z, f, 'plot', 'plot', f'{s.id}/{what}', 'air', prio=20)
    return b


# ---------------------------------------------------------------- streets: one layer, laid over the land
def way(b, s, cells, width=1):
    for x, z in cells:
        for i in range(-width, width + 1):
            for k in range(-width, width + 1):
                b.set(x + i, 0, z + k, b.pick(s.path))


def ends(b, *at, kind='street', to='streets', s=None, prio=10):
    for x, z, f in at:
        b.joint(x, 1, z, f, kind, kind, f'{s.id}/{to}', 'air', prio=prio)


def plots(b, s, *at, to='homes'):
    for x, z, f in at:
        b.joint(x, 1, z, f, 'plot', 'plot', f'{s.id}/{to}', 'air')


def lay(b, s, w):
    """Only what belongs to the street is in the template; the rest of its box stays as it is."""
    return b


def straight(s, n=25):
    b = Build(f'{s.id}st{n}')
    way(b, s, [(0, z) for z in range(1, n - 1)])
    ends(b, (0, 0, 'north'), (0, n - 1, 'south'), s=s)
    for z in ((6, 18) if n == 25 else (6,)):
        plots(b, s, (-1, z, 'west'), (1, z, 'east'))
    if n == 25:
        lamp_on(b, s, -1, 12)
    return b


def lamp_on(b, s, x, z):
    b.box(x, 1, z, x, 2, z, fence(s))
    b.set(x, 3, z, lamp(s.lamp))


def bend(s, sd):
    """Goes three blocks to one side on its way."""
    b = Build(f'{s.id}bend{sd}')
    n = 25
    for z in range(1, n - 1):
        x = 0 if z < 9 else sd * 3 if z > 14 else round(sd * 3 * (z - 8) / 7)
        for i in (-1, 0, 1):
            b.set(x + i, 0, z, b.pick(s.path))
    for x, z in ((0, 0), (sd * 3, n - 1)):
        for i in (-1, 0, 1):
            b.set(x + i, 0, z, b.pick(s.path))
    ends(b, (0, 0, 'north'), (sd * 3, n - 1, 'south'), s=s)
    plots(b, s, (-sd, 5, 'west' if sd > 0 else 'east'), (sd * 4, 19, 'east' if sd > 0 else 'west'))
    lamp_on(b, s, sd * 3, 5)
    return b


def crossing(s, arms):
    b = Build(f'{s.id}x{arms}')
    way(b, s, [(0, z) for z in range(1, 6)])
    ends(b, (0, 0, 'north'), s=s)
    for a in arms:
        dx, dz = SIDES[a]
        way(b, s, [(dx * k, 6 + dz * k) for k in range(0, 6)])
        ends(b, (dx * 6, 6 + dz * 6, a), s=s)
    if s.id in ('driftmoor',):
        pass
    lamp_on(b, s, 2, 4)
    if 'south' not in arms and len(arms) == 2:
        plots(b, s, (0, 7, 'south'))
        b.set(0, 0, 7, b.pick(s.path))
    return b


def street_end(s):
    """Where a street stops: a round patch with a lamp."""
    b = Build(f'{s.id}end')
    for x in (-1, 0, 1):
        for z in (0, 1, 2):
            if not (z == 2 and x):
                b.set(x, 0, z, b.pick(s.path))
    b.joint(0, 1, 0, 'north', 'street', 'street', None, 'air')
    lamp_on(b, s, 0, 2)
    return b


def avenue(s, n=33):
    b = Build(f'{s.id}ave{n}')
    kerb = full(kind_stone(s)) if not s.wet else full(s.wood)
    for z in range(n):
        for x in range(-3, 4):
            b.set(x, 0, z, kerb if abs(x) == 3 else b.pick(s.path))
    for z in range(4, n - 2, 8):
        for x in (-3, 3):
            b.box(x, 1, z, x, 3, z, fence(s)); b.set(x, 4, z, lamp(s.lamp))
    ends(b, (0, 0, 'north'), (0, n - 1, 'south'), kind='avenue', to='crossings', s=s, prio=30)
    for z in (8, 24):
        plots(b, s, (-3, z, 'west'), (3, z, 'east'), to='town')
    b.person(1, 1, 14, adult(b, s))
    return b


def avenue_cross(s):
    b = Build(f'{s.id}avex')
    kerb = full(kind_stone(s)) if not s.wet else full(s.wood)
    for x in range(-5, 6):
        for z in range(0, 11):
            if abs(x) <= 3 or 2 <= z <= 8:
                b.set(x, 0, z, b.pick(s.path) if abs(x) < 3 or 3 < z < 7 else kerb)
    # A small round thing in the middle to go round.
    b.set(0, 0, 5, kerb); b.set(0, 1, 5, kerb)
    b.box(0, 2, 5, 0, 3, 5, fence(s)); b.set(0, 4, 5, lamp(s.lamp))
    ends(b, (0, 0, 'north'), (0, 10, 'south'), kind='avenue', to='avenues', s=s, prio=30)
    ends(b, (-5, 5, 'west'), (5, 5, 'east'), s=s)
    return b


def gate(s):
    """The end of an avenue is a gate, with somebody watching who comes."""
    b = Build(f'{s.id}gate')
    stone = kind_stone(s)
    base(b, s, -5, 0, 5, 6, s.path)
    for sd in (-1, 1):
        for x in (4, 5):
            for z in (2, 3, 4):
                b.box(sd * x, 0, z, sd * x, 7, z, b.pick(s.found) if not s.wet else beam(s))
                for y in range(0, 8):
                    b.set(sd * x, y, z, b.pick(s.found) if not s.wet else beam(s))
        b.box(sd * 5, 8, 2, sd * 5, 8, 4, fence(s)); b.set(sd * 5, 9, 3, lamp(s.lamp))
        b.drape(sd * 4, 5, 1, s.flag, 'north'); b.drape(sd * 4, 5, 5, s.flag, 'south')
        b.set(sd * 5, 1, 1, 'hay_block[axis=x]' if not s.deep else 'polished_deepslate')
    b.box(-3, 6, 2, 3, 6, 4, full(s.wood)); b.box(-3, 7, 2, 3, 7, 2, fence(s)); b.box(-3, 7, 4, 3, 7, 4, fence(s))
    for x in (-3, 3):
        b.set(x, 5, 3, stairs(s.wood, 'west' if x < 0 else 'east', 'top'))
    for z in (2, 4):
        for x in (-4, 4):
            b.set(x, 8, z, slab(stone))
    b.hang(0, 5, 3, s.lamp)
    guard(b, s, -2, 1, 5); guard(b, s, 2, 1, 1)
    if s.wet:
        for x in (-5, 5):
            b.box(x, -7 if s.id != 'driftmoor' else -1, 3, x, -1, 3, beam(s))
    b.joint(0, 1, 0, 'north', 'avenue', 'avenue', None, 'air')
    return b


# ---------------------------------------------------------------- what fills small gaps
def small(s, seed, n):
    b, x0, x1 = open_ground(s, seed, 5, 5)
    if s.wet:
        for x in range(x0, x1 + 1):
            for z in range(5):
                for y in range(-7, 0):
                    if b.get(x, y, z) and (x, z) != (0, 2):
                        del b.b[x, y, z]
        b.box(0, -7 if s.id != 'driftmoor' else -1, 2, 0, -1, 2, beam(s))
    k = n % 6
    if k == 0:  # a bench
        b.set(-1, 1, 3, stairs(s.wood, 'south')); b.set(0, 1, 3, stairs(s.wood, 'south')); b.set(1, 1, 3, stairs(s.wood, 'south')); post_lamp(b, s, 2, 3)
        b.set(-2, 1, 3, leaves(s.bush))
    elif k == 1:  # wood or hay in a heap
        what = beam(s, 'x') if s.frame.endswith('_log') else 'hay_block[axis=x]'
        b.box(-1, 1, 3, 1, 1, 3, what); b.box(-1, 1, 2, 1, 1, 2, what); b.box(-1, 2, 3, 0, 2, 3, what)
    elif k == 2:  # a small bed of flowers or food
        if s.wet or s.soil.split('[')[0] not in ('grass_block', 'mycelium', 'moss_block'):
            b.set(0, 1, 2, 'decorated_pot[cracked=false,facing=north,waterlogged=false]', {'id': 'minecraft:decorated_pot'}); b.set(-1, 1, 3, 'decorated_pot[cracked=false,facing=north,waterlogged=false]', {'id': 'minecraft:decorated_pot'}); b.set(1, 1, 3, leaves(s.bush))
        else:
            for x in range(-1, 2):
                for z in (2, 3):
                    b.set(x, 1, z, flower(b, s))
            for x in (-2, 2):
                b.set(x, 1, 2, fence(s)); b.set(x, 1, 3, fence(s))
    elif k == 3:  # a cart
        b.set(-1, 1, 2, slab(s.wood, 'top')); b.set(0, 1, 2, slab(s.wood, 'top')); b.set(1, 1, 2, stairs(s.wood, 'west'))
        b.set(-1, 1, 1, trapdoor(s.wood, 'north', 'bottom', True)); b.set(-1, 1, 3, trapdoor(s.wood, 'south', 'bottom', True))
        b.set(-1, 2, 2, b.r.choice(('hay_block[axis=y]', 'melon', 'pumpkin'))); b.set(0, 2, 2, f'{s.flag}_carpet')
    elif k == 4:  # a hen house
        for x in (-1, 0, 1):
            b.set(x, 1, 3, fence(s) if x else fence(s)); b.set(x, 2, 3, full(s.wood)); b.set(x, 2, 2, full(s.wood)); b.set(x, 1, 2, fence(s)) if x else None
            b.set(x, 3, 2, slab(s.wood)); b.set(x, 3, 3, slab(s.wood))
        animal(b, 0, 1, 1, 'chicken'); animal(b, 1, 1, 1, 'chicken')
    else:  # a lamp with a board
        b.box(0, 1, 2, 0, 3, 2, fence(s)); b.set(-1, 3, 2, fence(s)); b.set(1, 3, 2, fence(s)); b.set(-1, 2, 2, lamp(s.lamp, True)); b.set(1, 2, 2, lamp(s.lamp, True)); b.set(0, 4, 2, slab(s.wood))
        b.set(-2, 1, 4, leaves(s.bush)); b.set(2, 1, 4, leaves(s.bush))
    return joint(b)


# ---------------------------------------------------------------- all of it
SIZE = {  # depth, reach, how uneven the ground may be: within, most, step, and how deep the water
    'hamlet': (3, 50, 28, 14, 8, 4), 'village': (6, 80, 48, 22, 9, 6), 'town': (11, 116, 66, 34, 10, 9), 'city': (14, 116, 84, 42, 10, 11)}


def draw(s):
    """Every piece of one style, and the lists that say what may stand where."""
    id = s.id
    street = f'{NS}:{id}_street'
    def save(b, name):
        b.save_piece(f'{id}/{name}')
        return f'{id}/{name}'
    for name, plan, w in plans.HOMES:
        for v in 'ab':
            pool(f'{id}/homes', save(plan(s, name + v), name + v), w)
    for name, plan, w in plans.TALL:
        t = save(plan(s, name), name)
        pool(f'{id}/homes', t, w); pool(f'{id}/town', t, w * 2)
    for job in plans.SHOP:
        t = save(plans.shop(s, 'shop' + job, job), 'shop_' + job)
        pool(f'{id}/homes', t, 2 if job != 'farmer' else 1); pool(f'{id}/town', t, 2)
    for name, plan, w in plans.FARMS:
        for v in 'ab' if name in ('field', 'pen') else 'a':
            pool(f'{id}/homes', save(plan(s, name + v), name + v), w)
    for name, plan, w in plans.PARKS:
        for v in 'ab' if name == 'green' else 'a':
            t = save(plan(s, name + v), name + v)
            pool(f'{id}/homes', t, w); pool(f'{id}/town', t, w)
    for name, plan, w in plans.LARGE:
        t = save(plan(s, name), name)
        pool(f'{id}/town', t, w); pool(f'{id}/{name}', t)
        FALLBACK[f'{id}/{name}'] = f'{id}/town'
    pool(f'{id}/hall', save(plans.hall(s, 1), 'hall')); FALLBACK[f'{id}/hall'] = f'{id}/town'
    t = save(SPECIAL[id][1](s, 1), 'special')
    pool(f'{id}/special', t); FALLBACK[f'{id}/special'] = f'{id}/town'
    for k in range(6):
        pool(f'{id}/decor', save(small(s, f'dec{k}', k), f'decor_{k}'), 2)
    for t in s.trees:
        pool_tree(f'{id}/decor', t, 3)
    pool_nothing(f'{id}/decor', 1)
    FALLBACK[f'{id}/homes'] = f'{id}/decor'
    FALLBACK[f'{id}/town'] = f'{id}/homes'
    # Streets.
    tm = dict(projection='terrain_matching', processors=street)
    pool(f'{id}/streets', save(straight(s), 'street'), 9, **tm); pool(f'{id}/streets', save(straight(s, 13), 'street_short'), 2, **tm)
    pool(f'{id}/streets', save(bend(s, 1), 'bend_a'), 5, **tm); pool(f'{id}/streets', save(bend(s, -1), 'bend_b'), 5, **tm)
    for arms, w in ((('west', 'east', 'south'), 3), (('west', 'east'), 3), (('west', 'south'), 2), (('east', 'south'), 2), (('west',), 2), (('east',), 2)):
        pool(f'{id}/streets', save(crossing(s, arms), 'cross_' + ''.join(a[0] for a in arms)), w, **tm)
    pool(f'{id}/ends', save(street_end(s), 'end'), 1, **tm)
    FALLBACK[f'{id}/streets'] = f'{id}/ends'
    if 'town' in s.sizes:
        pool(f'{id}/avenues', save(avenue(s), 'avenue'), 1, **tm); pool(f'{id}/crossings', save(avenue_cross(s), 'avenue_cross'), 1, **tm)
        pool(f'{id}/gates', save(gate(s), 'gate'))
        FALLBACK[f'{id}/avenues'] = FALLBACK[f'{id}/crossings'] = f'{id}/gates'
    low = {}  # where the lowest legs of a square end, which is what the game puts on the ground
    for size in s.sizes:
        for n in range(3) if size in ('hamlet', 'village') else (0,):
            c = small_centre(s, n, size, n) if size in ('hamlet', 'village') else square(s, n, size)
            pool(f'{id}/start_{size}', save(c, f'{size}_{n}'))
            low[size] = c.size()[0][1]
    # Over water the way is of planks, and here and there grass comes through.
    rules = []
    over = s.over if isinstance(s.over, str) else max(s.over, key=s.over.get)
    names = list(s.path) + [full(kind_stone(s))]
    if not s.wet:
        for n in dict.fromkeys(names):
            rules.append({'input_predicate': {'predicate_type': 'minecraft:block_match', 'block': f'minecraft:{n}'}, 'location_predicate': {'predicate_type': 'minecraft:block_match', 'block': 'minecraft:water'}, 'output_state': over_state(over)})
        for n in s.path:
            rules.append({'input_predicate': {'predicate_type': 'minecraft:random_block_match', 'block': f'minecraft:{n}', 'probability': .07}, 'location_predicate': {'predicate_type': 'minecraft:always_true'}, 'output_state': over_state(s.soil)})
    put(f'{NS}/worldgen/processor_list/{id}_street', {'processors': [{'processor_type': 'minecraft:rule', 'rules': rules}] if rules else []})
    for size in s.sizes:
        depth, reach, within, most, step, water = SIZE[size]
        if id == 'highcairn':
            most, step = most * 2, step + 5
        if id in ('petalbrook', 'palewatch', 'capholm', 'saltquay'):  # their land is rare enough
            most, step, water = most * 3 // 2, step + 3, water + 6
        j = {'type': 'minecraft:jigsaw', 'biomes': f'#{NS}:has_structure/{id}', 'step': 'surface_structures', 'terrain_adaptation': 'none' if s.wet else 'beard_thin', 'spawn_overrides': {}, 'start_pool': f'{NS}:{id}/start_{size}',
             'size': depth, 'start_height': {'absolute': low[size]}, 'project_start_to_heightmap': 'WORLD_SURFACE_WG', 'max_distance_from_center': reach if s.wet and reach < 116 else min(reach, 116), 'use_expansion_hack': True,
             'flint:level_ground': {'radius': within, 'max_difference': most if id != 'driftmoor' else 3, 'max_step': step, 'max_water': 200 if id == 'driftmoor' else 12 if s.wet else water}}
        if not s.wet:
            # Streets that climb gently, with stairs, the ground made to fit them, and posts where it falls away.
            j['flint:even_ground'] = {'max_slope': .5 if id == 'highcairn' else .34, 'max_change': 11 if id == 'highcairn' else 7, 'stairs': f'minecraft:{kind_stone(s)}_stairs', 'bridge': f'minecraft:{over}', 'posts': 'minecraft:' + beam(s).split('[')[0]}
        put(f'{NS}/worldgen/structure/{id}_{size}', j)
    from base import mc
    put(f'{NS}/tags/worldgen/biome/has_structure/{id}', {'values': [{'id': mc(v) if not v.startswith('#') else v, 'required': False} for v in s.biomes]})


def over_state(s):
    name, _, p = s.partition('[')
    d = {'id': f'minecraft:{name}'}
    if p:
        d['properties'] = dict(q.split('=') for q in p[:-1].split(','))
    return d
