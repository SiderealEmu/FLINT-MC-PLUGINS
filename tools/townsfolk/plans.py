"""What stands in a village: homes, workshops, public buildings, fields and gardens. Every plan
is a function of a style and a seed and gives a plot that hangs on a street by its joint."""
import math

import shell
from base import BACK, CHAIN, NS, SIDES, Build, Byte, candle, fire, full, lamp, leaves, log, mc, slab, st, stairs, trapdoor
from shell import House, beam, fence, flower, pot, roof

CODE = {'oakstead': 'oak', 'timberfall': 'tim', 'amberfield': 'amb', 'petalbrook': 'pet', 'longhall': 'lon', 'frosthold': 'fro', 'sunmarket': 'sun', 'redgrass': 'red', 'claimstake': 'cla', 'canopy': 'can', 'mirefoot': 'mir', 'duskmere': 'dus', 'palewatch': 'pal',
        'capholm': 'cap', 'saltquay': 'sal', 'driftmoor': 'dri', 'highcairn': 'hig', 'deepdelve': 'dee'}


def who(s, look):
    return f'{CODE[s.id]}_{look}'


def adult(b, s):
    return who(s, b.r.choice(('man', 'woman', 'man', 'woman', 'elder')))


def guard(b, s, x, y, z):
    b.entities.append(((x + .5, float(y), z + .5), {'id': f'{NS}:grd_{s.guard}', 'PersistenceRequired': Byte(1)}))


def animal(b, x, y, z, kind, **d):
    b.entities.append(((x + .5, float(y), z + .5), {'id': mc(kind), 'PersistenceRequired': Byte(1), **d}))


def open_ground(s, seed, w, d):
    """An empty plot of w x d behind the street, level, with its joint. On the water a raft."""
    b = Build(f'{s.id}{seed}')
    x0 = -(w // 2)
    x1 = x0 + w - 1
    for x in range(x0, x1 + 1):
        for z in range(0, d):
            b.set(x, 0, z, b.pick(s.floor) if s.wet else b.pick(s.soil))
            for h in range(1, 5):
                b.set(x, h, z, 'air')
    if s.wet:
        for x in (x0, 0, x1):
            for z in (0, d // 2, d - 1):
                b.box(x, -7 if s.id != 'driftmoor' else -1, z, x, -1, z, beam(s))
    return b, x0, x1


def joint(b, x=0, z=0, y=1):
    b.joint(x, y, z, 'north', 'plot', 'plot', None, b.get(x, y, z) or 'air')
    return b


def post_lamp(b, s, x, z, y=1, h=2):
    b.box(x, y, z, x, y + h - 1, z, fence(s))
    b.set(x, y + h, z, lamp(s.lamp))


def rail(b, s, x0, z0, x1, z1, y=1, gate=None):
    for x in range(x0, x1 + 1):
        for z in range(z0, z1 + 1):
            if x in (x0, x1) or z in (z0, z1):
                if (x, z) == gate:
                    b.set(x, y, z, f'{s.wood}_fence_gate[facing=north,in_wall=false,open=false,powered=false]')
                else:
                    b.set(x, y, z, fence(s))


# ================================================================ homes
def cottage(s, seed, w=7, d=7, along=None):
    h = House(s, w, d, 1, seed, along=along)
    h.bed(0)
    if w * d >= 60:
        h.bed(0)
    h.chest(0, 'home')
    h.table(0)
    h.cosy(0, 3)
    h.light(0)
    h.rug(0)
    n = 2 if w * d >= 60 else 1
    h.people(*[(adult(h.b, s), None) for _ in range(n)])
    return h.plot(side=(1, 1 + h.b.r.randint(0, 1)))


def home(s, seed, w=9, d=9, floors=2, along=None, beds=2):
    h = House(s, w, d, floors, seed, along=along)
    h.table(0)
    h.bed(0)
    h.cosy(0, 4)
    for l in range(1, floors):
        for _ in range(beds):
            h.bed(l)
        h.cosy(l, 3)
    h.chest(floors - 1, 'home')
    for l in range(floors):
        h.light(l)
        h.rug(l)
    h.people(*[(adult(h.b, s), None) for _ in range(min(3, beds * (floors - 1) + 1))])
    return h.plot()


# ================================================================ work
SHOP = {  # trade: work place, look, names for the board, table of the chest
    'armorer': ('blast_furnace[facing={f},lit=false]', 'worker', ('The Full Plate', 'Dent & Sons', 'Good Iron'), 'smith'),
    'toolsmith': ('smithing_table', 'worker', ('Hammer & Haft', 'Odd Jobs', 'Third Anvil'), 'smith'),
    'weaponsmith': ('grindstone[face=floor,facing={f}]', 'worker', ('The Keen Edge', 'Sparks', 'Points & Blades'), 'smith'),
    'butcher': ('smoker[facing={f},lit=false]', 'worker', ('The Red Apron', 'Prime Cuts', 'Hoof & Horn'), 'food'),
    'leatherworker': ('water_cauldron[level=3]', 'worker', ('Hide & Stitch', 'Old Boots', 'The Tannery'), 'leather'),
    'mason': ('stonecutter[facing={f}]', 'worker', ('Cut Stone', 'Square & Level', 'The Quarrymen'), 'mason'),
    'librarian': ('lectern[facing={f},has_book=false,powered=false]', 'scholar', ('Quiet Please', 'Ink & Paper', 'The Long Shelf'), 'books'),
    'cartographer': ('cartography_table', 'scholar', ('Here Be Maps', 'True North', 'Far & Farther'), 'maps'),
    'cleric': ('brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', 'scholar', ('Salves & Cures', 'The Apothecary', 'Red Drops'), 'potions'),
    'fletcher': ('fletching_table', 'man', ('Straight Arrow', 'Feather & Flint', 'Bows Mended'), 'fletcher'),
    'shepherd': ('loom[facing={f}]', 'woman', ('Warp & Weft', 'Good Wool', 'The Dyer'), 'wool'),
    'fisherman': ('barrel[facing=up,open=false]', 'man', ('Fresh Today', 'Hook & Line', 'The Net Loft'), 'fish'),
    'farmer': ('composter[level=0]', 'farmer', ('Seeds & Greens', 'The Granary', 'Root Cellar'), 'farm'),
}
DATA = {'armorer': 'blast_furnace', 'butcher': 'smoker', 'librarian': 'lectern', 'cleric': 'brewing_stand', 'fisherman': 'barrel'}


def board(h, name):
    """The name of the house beside its door."""
    b, s = h.b, h.s
    if s.deep and False:
        return
    y = h.F + 3
    for q in (h.door + 2, h.door - 2, h.door + 3, h.door - 3):
        z = -1
        if 0 <= q < h.w and b.free(q, y, z) and not b.free(q, y, 0) and 'pane' not in b.get(q, y, 0) and (q, z) not in ():
            words, lines = name.split(' '), ['']
            for w in words:
                if len(lines[-1]) + len(w) > 12 and lines[-1]:
                    lines.append('')
                lines[-1] += (' ' if lines[-1] else '') + w
            b.sign(q, y, z, 'north', s.wood, *(([''] if len(lines) < 3 else []) + lines))
            return


def shop(s, seed, job):
    block, look, names, table = SHOP[job]
    r = Build(seed).r
    w, d, floors = r.choice(((9, 9, 1), (9, 7, 1), (7, 9, 1))) if s.foot != 'round' else (9, 9, 1)
    smith = job in ('armorer', 'toolsmith', 'weaponsmith')
    if job in ('librarian', 'cartographer'):
        w, d, floors = 9, 9, 2
    h = House(s, w, d, floors, seed)
    b = h.b
    data = {'id': mc(DATA[job])} if job in DATA else None
    h.put(0, block, data)
    if job in ('fisherman', 'farmer', 'leatherworker'):
        h.put(0, block, data)
    h.bed(floors - 1)
    h.chest(0, table)
    y = h.F + 1
    extra = {'armorer': ['anvil[facing={f}]', 'iron_block'], 'toolsmith': ['anvil[facing={f}]', 'crafting_table'], 'weaponsmith': ['chipped_anvil[facing={f}]', 'target[power=0]'], 'butcher': ['hay_block[axis=y]', 'melon'],
             'leatherworker': ['brown_wool', 'note_block[instrument=harp,note=0,powered=false]'], 'mason': ['stone_bricks', 'chiseled_stone_bricks', 'polished_andesite', 'bricks'], 'librarian': ['bookshelf'] * 6, 'cartographer': ['bookshelf', 'bookshelf', 'crafting_table'],
             'cleric': ['red_wool', 'gold_block', 'nether_wart_block'], 'fletcher': ['target[power=0]', 'hay_block[axis=y]', 'crafting_table'], 'shepherd': ['white_wool', 'blue_wool', 'yellow_wool', 'red_wool'], 'fisherman': ['dried_kelp_block', 'dried_kelp_block', 'crafting_table'], 'farmer': ['hay_block[axis=y]', 'hay_block[axis=y]', 'pumpkin']}[job]
    for e in extra:
        if job == 'cleric' and e == 'gold_block':
            e = 'chiseled_stone_bricks'
        if e == 'bookshelf':
            h.put(b.r.randrange(floors), e, high='bookshelf')
        elif e == 'nether_wart_block':
            h.put(0, 'crying_obsidian')
        else:
            h.put(0, e)
    if floors > 1:
        for _ in range(3):
            h.put(1, 'bookshelf', high='bookshelf')
        h.cosy(1, 2)
        h.light(1)
        h.rug(1)
    h.cosy(0, 1)
    h.light(0)
    h.rug(0)
    h.people((who(s, look), job), *([(adult(b, s), None)] if floors > 1 else []))
    board(h, b.r.choice(names))
    wings = {'armorer': forge, 'toolsmith': forge, 'weaponsmith': forge, 'mason': stones, 'leatherworker': racks, 'butcher': racks, 'fletcher': butts, 'shepherd': clothes, 'fisherman': racks, 'cleric': herbs, 'farmer': herbs}
    side = 0
    if job in wings and not s.F and not s.wet:
        side = wings[job](h)
    return h.plot(side=(1, 1 + side), back=1)


def shade(h, x0, z0, x1, z1, y, kind=None):
    """A roof on posts at the side of a house."""
    b, s = h.b, h.s
    k = kind or (s.roof[1] if s.roof[1] not in ('hay', 'red_mushroom_block') else s.wood)
    for x in range(x0, x1 + 1):
        for z in range(z0, z1 + 1):
            b.set(x, y, z, slab(k, 'bottom' if x == x1 else 'top'))
            for q in range(1, y):
                b.over(x, q, z, 'air')
    for z in (z0, z1):
        b.box(x1, 1, z, x1, y - 1, z, fence(s))
        b.set(x1, y, z, full(k))


def forge(h):
    b, s = h.b, h.s
    x, zs = h.w, range(1, min(6, h.d))
    shade(h, x, 1, x + 3, zs[-1], 4)
    for q in range(x, x + 4):
        for z in zs:
            b.set(q, 0, z, b.pick(s.found))
    zb = zs[-1]
    b.box(x + 1, 1, zb - 1, x + 2, 1, zb - 1, 'cobblestone')
    b.box(x, 1, zb, x + 3, 2, zb, 'cobblestone') if False else None
    for q, block in ((x, 'cobblestone'), (x + 1, 'lava'), (x + 2, 'cobblestone')):
        b.set(q, 1, zb, block) if block != 'lava' else b.set(q, 1, zb, 'magma_block')
    b.set(x + 1, 1, zb - 1, fire('campfire'))
    b.set(x + 2, 1, zb - 1, 'cobblestone')
    b.set(x, 1, zb - 1, 'cobblestone')
    b.set(x + 2, 1, zb - 2, 'anvil[facing=east]')
    b.set(x, 1, 1, 'water_cauldron[level=3]')
    b.set(x + 1, 3, zb - 1, 'air')
    return 4


def stones(h):
    b, s = h.b, h.s
    x = h.w + 1
    for i, k in enumerate(('stone', 'andesite', 'granite', 'sandstone', 'bricks')[:max(2, (h.d - 1) // 2)]):
        z = 1 + i * 2
        b.box(x, 1, z, x + 1, 1 + b.r.randint(0, 1), z, k)
        b.set(x, 0, z, 'gravel')
    return 3


def racks(h):
    b, s = h.b, h.s
    x, d = h.w + 1, min(h.d - 1, 6)
    for z in (1, d):
        b.box(x + 1, 1, z, x + 1, 2, z, fence(s))
    for z in range(1, d + 1):
        b.set(x + 1, 3, z, slab(s.wood))
    for z in range(2, d):
        b.set(x + 1, 2, z, trapdoor(s.wood, 'east', 'top', True))
    b.set(x, 1, 1, 'hay_block[axis=y]')
    return 3


def butts(h):
    b, s = h.b, h.s
    x = h.w + 1
    b.box(x, 1, h.d - 1, x + 2, 2, h.d - 1, 'hay_block[axis=y]')
    b.set(x + 1, 2, h.d - 2, 'target[power=0]')
    b.set(x + 1, 1, h.d - 2, fence(s))
    return 4


def clothes(h):
    b, s = h.b, h.s
    x, d = h.w + 1, min(h.d - 1, 7)
    for z in (1, d):
        b.box(x + 1, 1, z, x + 1, 3, z, fence(s))
    for z in range(2, d):
        b.set(x + 1, 3, z, fence(s))
        if z % 2 == 0:
            b.box(x + 1, 1 + (z % 4 == 0), z, x + 1, 2, z, b.r.choice(('white', 'red', 'blue', 'yellow', 'lime', 'magenta')) + '_wool')
    return 3


def herbs(h):
    b, s = h.b, h.s
    x = h.w + 1
    for z in range(1, h.d - 1):
        b.set(x + 1, 0, z, s.soil)
        if s.soil.startswith('grass'):
            b.set(x + 1, 1, z, b.r.choice(('allium', 'azure_bluet', 'dandelion', 'poppy', 'oxeye_daisy')))
    return 2


# ================================================================ fields and animals
def bed_of(b, s, x0, z0, x1, z1, crop):
    """A bed of crops with water down its middle. On sand and rafts it is walled in."""
    y = 1 if s.wet or 'sand' in s.soil or s.soil == 'moss_block' else 0
    m = (x0 + x1) // 2
    for x in range(x0, x1 + 1):
        for z in range(z0, z1 + 1):
            if x in (x0, x1) or z in (z0, z1):
                b.set(x, y, z, log(s.frame if s.frame.endswith('_log') else 'stripped_oak_log', 'x' if z in (z0, z1) else 'z'))
            elif x == m:
                b.set(x, y, z, 'water[level=0]')
                if y == 0:
                    b.set(x, 1, z, 'air')
            else:
                if crop in ('melon', 'pumpkin'):
                    b.set(x, y, z, 'grass_block[snowy=false]')
                    if (x * 7 + z * 3) % 5 < 2:
                        b.set(x, y + 1, z, crop)
                elif crop == 'sugar_cane':
                    b.set(x, y, z, 'dirt')
                    if abs(x - m) == 1:
                        b.box(x, y + 1, z, x, y + 2, z, 'sugar_cane[age=0]')
                    else:
                        b.set(x, y, z, 'mud')
                        b.set(x, y + 1, z, 'blue_orchid')
                elif crop.startswith('sweet'):
                    b.set(x, y, z, 'grass_block[snowy=false]')
                    b.set(x, y + 1, z, crop)
                else:
                    b.set(x, y, z, 'farmland[moisture=7]')
                    if b.r.random() < .92:
                        a = crop
                        b.set(x, y + 1, z, a)
    return y


def field(s, seed, beds=2):
    b, x0, x1 = open_ground(s, seed, 7 * beds + 1, 11)
    for i in range(beds):
        bed_of(b, s, x0 + i * 7 + (1 if i else 0), 3, x0 + i * 7 + 6 + (1 if i else 0), 10, b.r.choice(s.crops))
    b.set(x0 + 1, 1, 1, 'composter[level=3]')
    b.set(x0 + 2, 1, 1, 'hay_block[axis=x]')
    # Somebody keeps the birds away.
    b.box(x1, 1, 1, x1, 2, 1, fence(s))
    b.set(x1, 3, 1, 'carved_pumpkin[facing=north]')
    post_lamp(b, s, x1 - 2, 1)
    b.person(-1, 1, 1, who(s, 'farmer'), 'farmer')
    return joint(b)


def pen(s, seed):
    b, x0, x1 = open_ground(s, seed, 11, 11)
    rail(b, s, x0, 1, x1, 10, gate=(0, 1))
    kinds = s.animals
    for _ in range(4):
        x, z = b.r.randint(x0 + 2, x1 - 2), b.r.randint(5, 8)
        animal(b, x, 1, z, b.r.choice(kinds))
    b.box(x0 + 1, 1, 9, x0 + 2, 1, 9, 'hay_block[axis=x]')
    b.set(x1 - 1, 1, 9, 'water_cauldron[level=3]')
    # A shed in the corner.
    for x in (x0 + 1, x0 + 5):
        b.box(x, 1, 7, x, 3, 7, fence(s))
        b.box(x, 1, 9, x, 3, 9, fence(s)) if x != x0 + 1 else b.box(x, 2, 9, x, 3, 9, fence(s))
    k = s.roof[1] if s.roof[1] not in ('hay', 'red_mushroom_block') else s.wood
    b.box(x0, 4, 6, x0 + 6, 4, 10, slab(k))
    for x in (x0 + 1, x0 + 5):
        for z in (7, 9):
            b.set(x, 4, z, full(k))
    if b.get(0, 0, 0) and not s.wet:
        b.set(0, 0, 0, b.pick(s.path))
    return joint(b)


def farmhouse(s, seed):
    if s.wet or s.F >= 3:
        return field(s, seed, 2)
    h = House(s, 9, 7, 1, seed)
    b = h.b
    h.bed(0); h.bed(0); h.put(0, 'composter[level=0]'); h.chest(0, 'farm'); h.cosy(0, 2); h.light(0); h.rug(0)
    n = h.w
    if s.foot == 'round':
        bed_of(b, s, n + 1, 0, n + 7, 6, b.r.choice(s.crops))
    else:
        bed_of(b, s, n + 1, -1, n + 7, 7, b.r.choice(s.crops))
    h.people((who(s, 'farmer'), 'farmer'), (adult(b, s), None))
    return h.plot(side=(1, 8))


# ================================================================ the larger ones
def spire(b, s, x0, z0, x1, z1, y, kind=None):
    """A steep pointed roof on a tower."""
    k0 = kind or (s.roof[1] if s.roof[1] not in ('hay', 'red_mushroom_block') else s.wood)
    k, yy = 0, y
    x0, z0, x1, z1 = x0 - 1, z0 - 1, x1 + 1, z1 + 1
    while x0 + k <= x1 - k:
        a, c, e, g = x0 + k, x1 - k, z0 + k, z1 - k
        for x in range(a, c + 1):
            for z in range(e, g + 1):
                if x in (a, c) or z in (e, g):
                    f = 'south' if z == e else 'north' if z == g else 'east' if x == a else 'west'
                    if a == c:
                        b.box(x, yy - 1, z, x, yy + 1, z, full(k0))
                        b.set(x, yy + 2, z, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
                    else:
                        if k:
                            b.set(x, yy, z, full(k0))
                        b.set(x, yy + (1 if k else 0), z, stairs(k0, f))
                else:
                    b.over(x, yy, z, 'air')
                    b.over(x, yy + 1, z, 'air')
        yy += 2 if k else 1
        k += 1
    return yy


def tower(b, s, x0, z0, w, y0, y1, top='spire', openings=True):
    """A square tower with a ladder inside, open at the top."""
    x1, z1 = x0 + w - 1, z0 + w - 1
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                c = x in (x0, x1) and z in (z0, z1)
                if x in (x0, x1) or z in (z0, z1):
                    b.set(x, y, z, beam(s) if c else b.pick(s.found if y < y0 + 3 else s.wall))
                else:
                    b.set(x, y, z, b.pick(s.floor) if y == y0 else 'air')
    m, n = (x0 + x1) // 2, (z0 + z1) // 2
    for y in range(y0 + 5, y1 - 4, 5):
        for x, z in ((m, z0), (m, z1), (x0, n), (x1, n)):
            if b.free(x + (x == x1) - (x == x0), y, z + (z == z1) - (z == z0)):
                b.set(x, y, z, s.glass)
    # The room at the top: posts, a rail, and the wind.
    for x in range(x0, x1 + 1):
        for z in range(z0, z1 + 1):
            c = x in (x0, x1) and z in (z0, z1)
            rim = x in (x0, x1) or z in (z0, z1)
            b.set(x, y1 + 1, z, b.pick(s.floor))
            for h in range(2, 5):
                b.set(x, y1 + h, z, beam(s) if c else fence(s) if rim and h == 2 else 'air')
            b.set(x, y1 + 5, z, beam(s, 'x' if z in (z0, z1) else 'z') if rim else b.pick(s.floor))
    lx, lz = x0 + 1, z0 + 1
    for y in range(y0 + 1, y1 + 2):
        b.set(lx, y, lz, 'ladder[facing=south,waterlogged=false]')
    for h in (2, 3):
        b.set(lx, y1 + h, lz, 'air')
    b.set(m, y1 + 4, n, lamp(s.lamp, True)) if (m, n) != (lx, lz) else None
    if top == 'spire':
        return spire(b, s, x0, z0, x1, z1, y1 + 5)
    return y1 + 5


def bell(b, x, y, z, how='floor'):
    b.set(x, y, z, f'bell[attachment={how},facing=north,powered=false]', {'id': 'minecraft:bell'})


def hall(s, seed):
    """The town hall, with a tower in its front."""
    w, d = 17, 13
    if s.foot == 'round':
        return round_hall(s, seed)
    h = House(s, w, d, 2, seed, along='x', tall=4)
    b, f = h.b, h.F
    # The great room: benches before a high table.
    y = f + 1
    for x in range(5, w - 4):
        b.set(x, y, d - 4, slab(s.wood, 'top'))
        h.take(0, (x, d - 4), (x, d - 3))
        if x % 2 == 0:
            b.set(x, y, d - 3, stairs(s.wood, 'south'))
    for z in (4, 6):
        for x in list(range(4, 7)) + list(range(w - 7, w - 4)):
            b.set(x, y, z, stairs(s.wood, 'north'))
            h.take(0, (x, z))
    for z in range(1, d - 4):
        b.over(h.door, y, z, f'{s.flag}_carpet')
        h.take(0, (h.door, z), (h.door - 1, z), (h.door + 1, z))
    for x in (3, w - 4):
        b.drape(x, f + 4, d - 2, s.flag, 'north') if (0, x, d - 1) not in h.panes else None
    for _ in range(3):
        h.put(0, 'bookshelf', high='bookshelf')
    h.chest(0, 'hall')
    for _ in range(3):
        h.bed(1)
    h.put(1, 'lectern[facing={f},has_book=false,powered=false]', {'id': 'minecraft:lectern'})
    h.put(1, 'cartography_table')
    for _ in range(3):
        h.put(1, 'bookshelf', high='bookshelf')
    h.chest(1, 'hall')
    h.cosy(1, 5)
    h.light(0); h.light(1); h.rug(1)
    # Banners at the door.
    for q in (h.door - 3, h.door + 3):
        if b.free(q, f + 4, -1) and not b.free(q, f + 4, 0) and 'pane' not in b.get(q, f + 4, 0):
            b.drape(q, f + 4, -1, s.flag, 'north')
    # The clock tower grows out of the roof.
    x0, z0 = w // 2 - 2, d // 2 - 2
    y0 = h.top_y
    if s.roof[0] != 'flat' or True:
        top = max(h.peak, y0) + 2
        for y in range(y0, top + 6):
            for x in range(x0, x0 + 5):
                for z in range(z0, z0 + 5):
                    rim, c = x in (x0, x0 + 4) or z in (z0, z0 + 4), x in (x0, x0 + 4) and z in (z0, z0 + 4)
                    if y < top and not rim:
                        b.set(x, y, z, b.pick(s.floor) if y == y0 else 'air')
                    elif rim:
                        b.set(x, y, z, beam(s) if c else b.pick(s.up) if y < top + 5 else beam(s))
                    elif y > y0:
                        b.set(x, y, z, 'air')
        cy = top + 2
        for x, z, (ax, az) in ((x0 + 2, z0, (1, 0)), (x0 + 2, z0 + 4, (1, 0)), (x0, z0 + 2, (0, 1)), (x0 + 4, z0 + 2, (0, 1))):  # the faces
            for i in (-1, 0, 1):
                for k in (-1, 0, 1):
                    b.set(x + ax * i, cy + k, z + az * i, 'gold_block' if False else 'white_concrete')
            b.set(x, cy, z, 'black_concrete')
            b.set(x, cy + 1, z, 'black_concrete')
        spire(b, s, x0, z0, x0 + 4, z0 + 4, top + 5)
    h.people((who(s, 'elder'), 'librarian'), (who(s, 'scholar'), 'cartographer'), (adult(b, s), None))
    guard(b, s, h.door + 2, f + 1 if s.F else 1, -1) if False else None
    board(h, 'Town Hall')
    return h.plot(side=(1, 1), front=2)


def round_hall(s, seed):
    h = House(s, 17, 17, 1, seed, tall=5)
    b, c, y = h.b, h.w // 2, h.F + 1
    b.set(c, y, c, fire())
    for dx, dz in ((-1, 0), (1, 0), (0, 1), (0, -1)):
        b.set(c + dx, y - 1, c + dz, 'bricks')
    h.take(0, *[(c + i, c + k) for i in range(-1, 2) for k in range(-1, 2)])
    for k in range(12):
        a = k / 12 * math.tau
        x, z = c + round(math.cos(a) * 4), c + round(math.sin(a) * 4)
        if abs(x - c) < 2 and z < c:
            continue
        b.set(x, y, z, slab(s.wood))
        h.take(0, (x, z))
    for _ in range(4):
        h.bed(0)
    for _ in range(4):
        h.put(0, 'bookshelf', high='bookshelf')
    h.put(0, 'lectern[facing={f},has_book=false,powered=false]', {'id': 'minecraft:lectern'})
    h.put(0, 'cartography_table')
    h.chest(0, 'hall'); h.chest(0, 'hall')
    h.cosy(0, 5)
    for k in range(4):
        a = (k + .5) / 4 * math.tau
        x, z = c + round(math.cos(a) * 5), c + round(math.sin(a) * 5)
        t = next((q for q in range(y + 2, y + 24) if not b.free(x, q, z)), None)
        if t:
            b.set(x, max(y + 3, t - 4), z, lamp(s.lamp, True))
            for q in range(max(y + 3, t - 4) + 1, t):
                b.set(x, q, z, CHAIN)
    h.people((who(s, 'elder'), 'librarian'), (who(s, 'scholar'), 'cartographer'), (adult(b, s), None))
    board(h, 'Town Hall')
    return h.plot(side=(1, 1), front=2)


INNS = ('The Sleeping Goat', 'Last Lantern', 'Half a Pie', 'The Crooked Spoon', 'Two Chimneys', 'The Dry Boot', 'Mother Goose', 'The Lucky Hen')


def inn(s, seed):
    w, d = (13, 13) if s.foot != 'round' else (15, 15)
    h = House(s, w, d, 2, seed)
    b, f = h.b, h.F
    y = f + 1
    W, D = h.w, h.d
    # The bar at the back, barrels behind it.
    if not h.round:
        for x in range(W - 6, W - 1):
            b.set(x, y, D - 4, full(s.wood) if x % 2 else slab(s.wood, 'top'))
            h.take(0, (x, D - 4), (x, D - 3))
        b.set(W - 2, y, D - 4, 'air')
        for x in range(W - 6, W - 2):
            b.set(x, y, D - 2, 'barrel[facing=north,open=false]', {'id': 'minecraft:barrel'} | ({'LootTable': f'{NS}:chests/food'} if x % 2 else {}))
            b.over(x, y + 1, D - 2, slab(s.wood)) if (0, x, D - 1) not in h.panes else None
            h.take(0, (x, D - 2))
        spots = [(4, 3), (4, D - 5), (W - 4, 4)]
    else:
        c = W // 2
        spots = [(c - 3, c), (c + 3, c)]
        h.put(0, 'barrel[facing={f},open=false]', {'id': 'minecraft:barrel', 'LootTable': f'{NS}:chests/food'})
    for x, z in spots:
        if all(b.free(x + i, y, z) and (0, x + i, z) not in h.used and h.inside(x + i, z, 0) == 1 for i in (-1, 0, 1)):
            b.set(x, y, z, fence(s)); b.set(x, y + 1, z, f'{s.flag}_carpet')
            b.set(x - 1, y, z, stairs(s.wood, 'west')); b.set(x + 1, y, z, stairs(s.wood, 'east'))
            h.take(0, (x - 1, z), (x, z), (x + 1, z))
    h.put(0, 'smoker[facing={f},lit=false]', {'id': 'minecraft:smoker'})
    h.cosy(0, 3)
    for _ in range(5):
        h.bed(1)
    h.chest(1, 'home')
    h.cosy(1, 4)
    h.light(0); h.light(1); h.rug(1)
    h.people((who(s, 'worker'), 'butcher'), (adult(b, s), None), (adult(b, s), None), (adult(b, s), None))
    board(h, b.r.choice(INNS))
    return h.plot(side=(1, 1), front=2)


def temple(s, seed):
    """A place for quiet, with a bell in its tower."""
    round_ = s.foot == 'round'
    h = House(s, 9 if not round_ else 11, 13 if not round_ else 11, 1, seed, along='z', tall=5, chimney=False)
    b, f, c = h.b, h.F, h.door
    y = f + 1
    D = h.d
    b.set(c, y, D - 3, 'chiseled_stone_bricks')
    b.set(c, y + 1, D - 3, candle(4, 'white_candle'))
    h.take(0, (c, D - 3), (c, D - 4))
    b.set(c - 2, y, D - 3, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    h.take(0, (c - 2, D - 3))
    if not round_:
        for z in range(4, D - 5, 2):
            for x in (2, 3, 5, 6):
                b.set(x, y, z, stairs(s.wood, 'north'))
                h.take(0, (x, z))
        for z in range(2, D - 3):
            b.over(c, y, z, f'{s.flag}_carpet'); h.take(0, (c, z))
        for z in (3, 6, 9):  # tall windows of coloured glass
            for x in (0, h.w - 1):
                col = ('red', 'yellow', 'blue')[z // 3 - 1]
                for q in range(2, 5):
                    b.set(x, f + q, z, f'{col}_stained_glass_pane')
        for q in range(2, 6):
            b.set(c, f + q, D - 1, f'{s.flag}_stained_glass_pane')
    h.bed(0)
    h.chest(0, 'potions')
    h.put(0, 'bookshelf', high='bookshelf')
    h.light(0)
    # The bell tower stands at the back.
    x0, z0 = h.w, D - 5 if not round_ else D // 2 - 2
    if s.wet or s.F >= 3:
        b.box(x0, 0, z0, x0 + 4, f, z0 + 4, 'air')
        for x in (x0, x0 + 4):
            for z in (z0, z0 + 4):
                b.box(x, -7 if s.wet else 0, z, x, f, z, beam(s))
    top = max(h.peak, h.top_y + 3)
    tower(b, s, x0, z0, 5, f if s.F >= 3 or s.wet else 0, top)
    bell(b, x0 + 2, top + 4, z0 + 2, 'ceiling')
    yb = f if s.F >= 3 or s.wet else 0
    b.set(x0 + 2, yb + 1, z0, f'{s.wood}_door[facing=south,half=lower,hinge=left,open=false,powered=false]')
    b.set(x0 + 2, yb + 2, z0, f'{s.wood}_door[facing=south,half=upper,hinge=left,open=false,powered=false]')
    if s.wet or s.F >= 3:  # reached from the deck
        for z in range(-1, z0):
            for x in range(x0 + 1, x0 + 4):
                b.set(x, f, z, slab(s.wood, 'top'))
                for q in (1, 2, 3):
                    b.set(x, f + q, z, 'air')
            b.set(x0 + 4, f, z, full(s.wood)); b.set(x0 + 4, f + 1, z, fence(s))
        for x in range(x0 + 1, x0 + 5):
            b.set(x, f + 1, -1, fence(s)); b.set(x, f, -1, full(s.wood))
        b.box(x0 + 4, -7 if s.wet else 0, -1, x0 + 4, f - 1, -1, beam(s))
        b.set(x0 + 1, f, -2, full(s.wood)); b.set(x0 + 1, f + 1, -2, fence(s))
        b.set(x0, f, -1, slab(s.wood, 'top')); b.set(x0, f, -2, slab(s.wood, 'top')) if b.free(x0, f, -2) else None
        for q in (1, 2, 3):
            b.set(x0, f + q, -1, 'air')
        for z in range(0, z0):
            b.set(x0, f, z, slab(s.wood, 'top')) if b.free(x0, f, z) else None
    h.people((who(s, 'scholar'), 'cleric'))
    board(h, 'House of Quiet')
    return h.plot(side=(1, 1), front=2)


def market(s, seed):
    """A roof on posts with four stalls below."""
    b, x0, x1 = open_ground(s, seed, 15, 11)
    for x in range(x0 + 1, x1):
        for z in range(1, 10):
            b.set(x, 0, z, b.pick(s.floor) if s.wet else b.pick(s.path))
    for x in (x0 + 1, x0 + 5, x1 - 5, x1 - 1):
        for z in (1, 9):
            b.box(x, 1, z, x, 4, z, beam(s))
    for x in range(x0 + 1, x1):
        for z in (1, 9):
            b.set(x, 5, z, beam(s, 'x'))
    for x in (x0 + 1, x1 - 1):
        for z in range(1, 10):
            b.set(x, 5, z, beam(s, 'z') if z not in (1, 9) else beam(s))
    # A round roof would not fit on posts at the corners.
    roof(b, s, x0 + 1, 1, x1 - 1, 9, 5, 'x', 'gable' if s.foot == 'round' and s.roof[1] != 'hay' else 'hip' if s.roof[0] in ('flat',) else None) if s.foot != 'round' else straw_roof(b, s, x0, 0, x1, 10, 5)
    goods = [('barrel[facing=up,open=false]', None), ('melon', None), ('hay_block[axis=y]', None), ('pumpkin', None), (full(s.wood), pot(b, s)), (full(s.wood), candle(3)), ('white_wool', None), ('orange_wool', None), ('dried_kelp_block', None)]
    for i, (cx, face) in enumerate(((x0 + 3, 1), (x0 + 3, -1), (x1 - 3, 1), (x1 - 3, -1))):
        z = 3 if face > 0 else 7
        b.r.shuffle(goods)
        for k in (-1, 0, 1):
            g, on = goods[k + 1]
            b.set(cx + k, 1, z, g, {'id': 'minecraft:barrel', 'LootTable': f'{NS}:chests/food'} if g.startswith('barrel') else None)
            if on:
                b.set(cx + k, 2, z, on)
        b.set(cx - 2, 1, z, slab(s.wood, 'top')) if b.free(cx - 2, 1, z) else None
    for x in (x0 + 3, 0, x1 - 3):
        t = next((q for q in range(3, 20) if not b.free(x, q, 5)), None)
        if t and t > 4:
            b.set(x, max(4, t - 4), 5, lamp(s.lamp, True))
            for q in range(max(4, t - 4) + 1, t):
                b.set(x, q, 5, CHAIN)
    b.person(x0 + 3, 1, 4, who(s, 'farmer'), 'farmer')
    b.person(x1 - 3, 1, 4, who(s, 'woman'), 'shepherd')
    b.person(x1 - 3, 1, 6, who(s, 'man'), 'fisherman')
    return joint(b)


def straw_roof(b, s, x0, z0, x1, z1, y):
    k = 0
    m = s.straw if s.roof[1] == 'hay' else full(s.roof[1])
    while x0 + k <= x1 - k and z0 + k <= z1 - k:
        for x in range(x0 + k, x1 - k + 1):
            for z in range(z0 + k, z1 - k + 1):
                if b.free(x, y + k, z) and (x in (x0 + k, x1 - k) or z in (z0 + k, z1 - k)):
                    b.set(x, y + k, z, m)
                else:
                    b.over(x, y + k, z, 'air')
        k += 1


def stable(s, seed):
    b, x0, x1 = open_ground(s, seed, 15, 10)
    for x in range(x0, x1 + 1):
        for z in range(3, 10):
            b.set(x, 0, z, b.pick(s.floor) if s.wet else b.r.choice(('coarse_dirt', 'packed_mud')))
    for x in range(x0, x1 + 1):
        for y in range(1, 5):
            b.set(x, y, 9, beam(s) if (x - x0) % 7 == 0 else b.pick(s.found) if y == 1 else full(s.wood))
    for x in (x0, x0 + 7, x1):
        for z in range(4, 9):
            b.box(x, 1, z, x, 2, z, full(s.wood))
        b.box(x, 1, 3, x, 4, 3, beam(s))
        b.box(x, 3, 4, x, 4, 8, 'air')
        for z in range(4, 9):
            b.set(x, 4, z, beam(s, 'z'))
    for x in range(x0 + 1, x1):
        if (x - x0) % 7:
            g = (x - x0) % 7 == 3
            b.set(x, 1, 3, f'{s.wood}_fence_gate[facing=north,in_wall=false,open=false,powered=false]' if g else fence(s))
            b.set(x, 4, 3, beam(s, 'x'))
    (roof(b, s, x0, 3, x1, 9, 5, 'x', 'low' if s.roof[0] not in ('gable', 'steep', 'low') else None) if s.foot != 'round' and s.roof[0] != 'flat' else straw_roof(b, s, x0 - 1, 2, x1 + 1, 10, 5) if s.roof[0] != 'flat' else roof(b, s, x0, 3, x1, 9, 5, 'x', 'flat', deco=False))
    if s.roof[0] not in ('flat',) and s.foot != 'round':
        for x in range(x0, x1 + 1):
            for z in (3, 9):
                b.set(x, 5, z, beam(s, 'x')) if b.free(x, 5, z) else None
    for q in (x0 + 3, x1 - 3):
        b.box(q - 1, 1, 8, q, 1, 8, 'hay_block[axis=x]')
        b.set(q + 1, 1, 8, 'water_cauldron[level=3]')
        b.set(q, 3, 8, 'wall_torch[facing=north]')
        for _ in range(2):
            animal(b, q, 1, 6, 'camel' if s.id == 'sunmarket' else 'donkey' if b.r.random() < .25 else 'horse' if not s.wet else 'chicken')
    b.person(-2, 1, 1, who(s, 'worker'), 'leatherworker')
    b.set(x0 + 1, 1, 1, 'water_cauldron[level=3]')
    post_lamp(b, s, x1 - 1, 1)
    return joint(b)


def watch(s, seed):
    b, x0, x1 = open_ground(s, seed, 9, 9)
    y0 = 0
    tower(b, s, -2, 2, 5, y0, 13 if s.foot != 'round' else 10)
    for y, half in ((1, 'lower'), (2, 'upper')):
        b.set(0, y, 2, f'{s.wood}_door[facing=south,half={half},hinge=left,open=false,powered=false]')
    b.set(0, 1, 1, 'air')
    b.set(1, 1, 5, 'chest[facing=west,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/guard'})
    b.drape(1, 7, 1, s.flag, 'north'); b.drape(-1, 7, 1, s.flag, 'north')
    b.set(-3, 1, 4, 'target[power=0]'); b.set(3, 1, 4, 'hay_block[axis=y]')
    guard(b, s, 3, 1, 1); guard(b, s, -3, 1, 1)
    return joint(b)


def storehouse(s, seed):
    if s.foot == 'round' or s.F >= 3:
        return shop(s, seed, 'fisherman' if s.wet else 'farmer')
    h = House(s, 11, 13, 1, seed, along='z', tall=5, chimney=False)
    b, f = h.b, h.F
    y = f + 1
    c = h.door
    for x in (c - 1, c + 1):  # a wide gate
        b.set(x, y, 0, 'air'); b.set(x, y + 1, 0, 'air')
    b.set(c, y, 0, 'air'); b.set(c, y + 1, 0, 'air'); b.box(c - 1, y + 2, 0, c + 1, y + 2, 0, 'air')
    b.box(c - 1, y + 3, 0, c + 1, y + 3, 0, beam(s, 'x'))
    if s.F == 1:
        for x in (c - 1, c, c + 1):
            b.set(x, 1, -1, stairs(s.wood, 'south')); b.set(x, 0, -1, b.pick(s.found))
            for q in (2, 3, 4):
                b.set(x, q, -1, 'air')
    else:
        for x in (c - 1, c, c + 1):
            for q in (3, 4):
                b.set(x, q, -1, 'air')
    for z in range(3, 12, 3):
        for x in (1, 2, 8, 9):
            for q in range(b.r.randint(1, 3)):
                b.set(x, y + q, z, 'hay_block[axis=x]' if b.r.random() < .6 else 'barrel[facing=up,open=false]')
            h.take(0, (x, z))
    h.chest(0, 'farm'); h.chest(0, 'food')
    h.put(0, 'composter[level=5]')
    h.bed(0)
    h.light(0)
    h.people((who(s, 'farmer'), 'farmer'))
    board(h, 'Storehouse')
    return h.plot(side=(1, 1), front=2)


def school(s, seed):
    h = House(s, 11 if s.foot != 'round' else 13, 9 if s.foot != 'round' else 13, 1, seed, tall=4)
    b, y = h.b, h.F + 1
    W, D = h.w, h.d
    for x in range(W // 2 - 1, W // 2 + 2):
        b.set(x, y + 1, D - 1, 'black_concrete'); b.set(x, y + 2, D - 1, 'black_concrete')
        h.panes.pop((0, x, D - 1), None)
    b.set(W // 2 + 2 if not h.round else W // 2 + 1, y, D - 3, 'lectern[facing=north,has_book=false,powered=false]', {'id': 'minecraft:lectern'})
    h.take(0, (W // 2 + 2, D - 3), (W // 2 + 1, D - 3))
    for x in (W // 2 - 3, W // 2 - 1, W // 2 + 1, W // 2 + 3):
        z = 4
        if h.inside(x, z, 0) == 1 and b.free(x, y, z) and x != h.chim:
            b.set(x, y, z, slab(s.wood, 'top')); b.set(x, y, z - 1, stairs(s.wood, 'north')) if (0, x, z - 1) not in h.used else None
            h.take(0, (x, z), (x, z - 1))
    for _ in range(2):
        h.put(0, 'bookshelf', high='bookshelf')
    h.bed(0)
    h.light(0)
    h.chest(0, 'books')
    h.people((who(s, 'scholar'), 'librarian'), (adult(b, s), None))
    board(h, 'School')
    return h.plot()


def bath(s, seed):
    if s.F >= 3:
        return inn(s, seed)
    h = House(s, 11 if s.foot != 'round' else 13, 11 if s.foot != 'round' else 13, 1, seed, tall=4, chimney=False)
    b, F = h.b, h.F
    y = F + 1
    c, m = h.w // 2, h.d // 2 + 1
    for x in range(c - 3, c + 4):
        for z in range(m - 2, m + 3):
            if h.inside(x, z, 0) != 1:
                continue
            rim = x in (c - 3, c + 3) or z in (m - 2, m + 2)
            b.set(x, y, z, slab('smooth_quartz' if s.id != 'deepdelve' else 'polished_tuff') if rim else 'air')
            if rim:
                b.set(x, F, z, 'smooth_quartz' if s.id != 'deepdelve' else 'polished_tuff')
            else:
                b.set(x, F, z, 'water[level=0]')
                if F > 0:
                    b.set(x, F - 1, z, 'magma_block' if (x + z) % 3 == 0 else 'prismarine')
            h.take(0, (x, z))
    for _ in range(3):
        h.put(0, slab(s.wood), None)
    h.put(0, full(s.wood), on=pot(b, s)); h.put(0, 'white_wool'); h.put(0, 'light_blue_wool')
    h.bed(0)
    h.light(0)
    h.people((adult(b, s), None))
    board(h, 'Hot Baths')
    return h.plot()


# ================================================================ gardens
def orchard(s, seed):
    b, x0, x1 = open_ground(s, seed, 13, 12)
    if s.wet:
        return field(s, seed, 1)
    rail(b, s, x0, 1, x1, 11, gate=(0, 1))
    for x in (x0 + 3, x1 - 3):
        for z in (4, 9):
            b.tree(x, 1, z, 4, 'oak' if s.bush in ('flowering_azalea', 'azalea', 'orange_poplar', 'mangrove') else s.bush, s.bush, 2.3)
            b.set(x, 0, z, 'dirt')
    for z in range(2, 11):
        b.set(0, 0, z, b.pick(s.path))
    b.set(1, 1, 6, 'bee_nest[facing=west,honey_level=3]' if False else 'beehive[facing=north,honey_level=2]', {'id': 'minecraft:beehive'})
    b.set(1, 0, 6, s.soil)
    b.set(-1, 1, 6, 'composter[level=2]')
    b.person(2, 1, 0, who(s, 'farmer'), 'farmer')  # outside: they cannot open the gate
    return joint(b)


def pond(s, seed):
    if s.wet or 'sand' in s.soil and False:
        return pen(s, seed)
    b, x0, x1 = open_ground(s, seed, 11, 10)
    for x in range(x0, x1 + 1):
        for z in range(1, 10):
            d = math.hypot(x / 4.2, (z - 5.5) / 3.4)
            if d < .85:
                b.set(x, 0, z, 'water[level=0]')
                if b.r.random() < .12 and not s.deep:
                    b.set(x, 1, z, 'lily_pad')
            elif d < 1.15:
                b.set(x, 0, z, b.pick(s.found) if b.r.random() < .4 else s.soil)
                if b.r.random() < .3 and s.soil.startswith('grass'):
                    b.set(x, 1, z, 'short_grass')
    # A layer below, so that the water has a ground.
    for x in (-1, 1):
        b.set(x0 + 1 if x < 0 else x1 - 1, 1, 1, stairs(s.wood, 'north'))
    post_lamp(b, s, x0, 1); b.set(x1, 1, 9, leaves(s.bush)); b.set(x0, 1, 9, leaves(s.bush))
    return joint(b)


def graves(s, seed):
    if s.wet:
        return pen(s, seed)
    b, x0, x1 = open_ground(s, seed, 11, 11)
    stone = 'stone_brick' if s.id != 'sunmarket' else 'sandstone'
    for x in range(x0, x1 + 1):
        for z in range(1, 11):
            if x in (x0, x1) or z in (1, 10):
                b.set(x, 1, z, stone + '_wall') if x or z != 1 else None
    for z in range(1, 10):
        b.set(0, 0, z, b.pick(s.path))
    for x in (-3, 3):
        for z in (3, 6, 8):
            if b.r.random() < .85:
                b.set(x, 1, z, b.r.choice((stone + '_wall', slab(stone, 'top'), full(stone))))
                b.set(x, 0, z - 1, 'podzol[snowy=false]' if s.soil.startswith('grass') else s.soil)
                if b.r.random() < .6 and s.flowers and s.flowers[0] != 'dead_bush':
                    b.set(x, 1, z - 1, flower(b, s))
    b.set(0, 1, 9, full(stone)); b.set(0, 2, 9, 'soul_lantern[hanging=false,waterlogged=false]')
    return joint(b)


def green(s, seed):
    """Benches round a statue."""
    b, x0, x1 = open_ground(s, seed, 11, 11)
    for x in range(x0, x1 + 1):
        for z in range(1, 11):
            d = math.hypot(x, z - 5.5)
            if d < 4.6 and d > 1.8 or x == 0 and z < 5:
                b.set(x, 0, z, b.pick(s.path) if not s.wet else b.pick(s.floor))
    b.set(0, 0, 0, b.pick(s.path) if not s.wet else b.pick(s.floor))
    stone = kind_stone(s)
    k = b.r.randrange(4)
    if k == 0:  # somebody on a plinth
        b.box(-1, 1, 5, 1, 1, 7, full(stone)); b.box(0, 2, 6, 0, 4, 6, stone + '_wall' if stone in ('stone_brick', 'cobblestone', 'sandstone', 'polished_deepslate', 'red_sandstone', 'brick') else full(stone))
        b.set(0, 5, 6, 'carved_pumpkin[facing=north]')
    elif k == 1:  # an anchor, a wheel, a ring: a ring
        for q in range(8):
            a = q / 8 * math.tau
            b.set(round(math.cos(a) * 2), 4 + round(math.sin(a) * 2), 6, full(stone))
        b.box(-1, 1, 6, 1, 1, 6, full(stone)); b.set(0, 2, 6, full(stone)); b.set(0, 4, 6, 'air')
        for x, y in ((-2, 3), (2, 3), (-1, 2), (1, 2), (-2, 5), (2, 5), (-1, 6), (1, 6)):
            b.set(x, y, 6, full(stone))
    elif k == 2:  # a fountain
        fountain(b, s, 0, 6, 2)
    else:
        b.box(0, 1, 6, 0, 3, 6, beam(s)) if s.wet else b.tree(0, 1, 6, 4, 'oak' if s.bush in ('flowering_azalea', 'azalea', 'orange_poplar', 'mangrove') else s.bush, s.bush, 2.4)
        if s.wet:
            b.set(0, 4, 6, lamp(s.lamp))
    for x, f in ((-4, 'west'), (4, 'east')):
        for z in (5, 6):
            b.set(x, 1, z, stairs(s.wood, f))
    post_lamp(b, s, x0, 1); post_lamp(b, s, x1, 10)
    return joint(b)


def kind_stone(s):
    f = s.found if isinstance(s.found, str) else max(s.found, key=s.found.get)
    return {'cobblestone': 'cobblestone', 'stone_bricks': 'stone_brick', 'bricks': 'brick', 'cut_sandstone': 'sandstone', 'red_sandstone': 'red_sandstone', 'polished_deepslate': 'polished_deepslate', 'cobbled_deepslate': 'polished_deepslate',
            'polished_tuff': 'polished_tuff', 'packed_mud': 'mud_brick'}.get(f, 'stone_brick')


def fountain(b, s, cx, cz, r):
    stone = kind_stone(s)
    n = r + 1
    for x in range(-n, n + 1):
        for z in range(-n, n + 1):
            d = math.hypot(x, z)
            if d <= r - .4:
                b.set(cx + x, 0, cz + z, full(stone)); b.set(cx + x, 1, cz + z, 'water[level=0]')
            elif d <= r + .65:
                b.set(cx + x, 0, cz + z, full(stone)); b.set(cx + x, 1, cz + z, full(stone))
    b.box(cx, 1, cz, cx, 2 + (r > 2), cz, full(stone))
    b.set(cx, 3 + (r > 2), cz, lamp('sea_lantern') if False else 'sea_lantern')
    b.set(cx, 4 + (r > 2), cz, slab(stone))


HOMES = [('cot_a', lambda s, n: cottage(s, n, 7, 7), 6), ('cot_b', lambda s, n: cottage(s, n, 9, 7), 6), ('cot_c', lambda s, n: cottage(s, n, 7, 9), 5), ('cot_d', lambda s, n: cottage(s, n, 9, 9, 'z'), 4), ('cot_e', lambda s, n: cottage(s, n, 7, 7, 'z'), 5)]
TALL = [('home_a', lambda s, n: home(s, n, 9, 9), 5), ('home_b', lambda s, n: home(s, n, 9, 11, along='z'), 4), ('home_c', lambda s, n: home(s, n, 11, 9), 4), ('home_d', lambda s, n: home(s, n, 9, 9, 3, along='z'), 3)]
FARMS = [('field', field, 5), ('farmhouse', farmhouse, 5), ('pen', pen, 4), ('orchard', orchard, 2)]
PARKS = [('green', green, 2), ('pond', pond, 2), ('graves', graves, 1)]
LARGE = [('inn', inn, 3), ('temple', temple, 2), ('market', market, 3), ('stable', stable, 3), ('watch', watch, 3), ('storehouse', storehouse, 2), ('school', school, 2), ('bath', bath, 2)]
