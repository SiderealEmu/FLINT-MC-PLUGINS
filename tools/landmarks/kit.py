"""What every building of Landmarks is drawn with: a canvas of any size, cut into pieces that
the game puts together again, and shorthands for roofs, towers, chests and guards.

The NBT writer and the canvas come from the Emberdeep generator.
"""
import gzip, io, math, os, struct, sys

sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../emberdeep'))
import common
import structures as ember
from common import Byte, FILES, mc, put
from structures import CHAIN, HANG, SIDES, slab, stairs

NS = common.NS = ember.NS = 'landmarks'
TILE = (32, 40, 32)
BACK = ember.BACK
TAU = math.tau

# Everything there is, in the order it is drawn: what the plugin and the readme list.
PLACES = []  # dicts: id, name, size, about, ...
DRAWN = {}  # name -> canvas, for pictures and checks


def st(name, **props):
    return name + '[' + ','.join(f'{k}={str(v).lower()}' for k, v in props.items()) + ']' if props else name


def log(kind, axis='y'):
    return f'{kind}[axis={axis}]'


def lamp(kind='lantern', hang=False):
    return f'{kind}[hanging={str(hang).lower()},waterlogged=false]'


def fire(kind='campfire', lit=True):
    return f'{kind}[facing=north,lit={str(lit).lower()},signal_fire=false,waterlogged=false]'


def trapdoor(kind, facing, half='bottom', open=True):
    return f'{kind}_trapdoor[facing={facing},half={half},open={str(open).lower()},powered=false,waterlogged=false]'


def leaves(kind):
    return f'{kind}_leaves[distance=1,persistent=true,waterlogged=false]'


def candle(n=3, kind='candle'):
    return f'{kind}[candles={n},lit=true,waterlogged=false]'


def armour(item, **ench):
    s = {'id': mc(item), 'count': 1}
    if ench:
        s['components'] = {'minecraft:enchantments': {mc(k): v for k, v in ench.items()}}
    return s


WORKS = []  # everything that moves, for src/engines.rs


class Work:
    def __init__(self, c, needs, at, n):
        self.c, self.needs, self.at, self.n = c, needs, at, n
        self.parts, self.glued, self.started, self.gifts, self.ship = {}, [], [], [], None
        self.id = None

    def put(self, x, y, z, block, plain):
        """A block of the other plugin, and what stands there without it (None: leave it)."""
        if plain:
            self.c.set(x, y, z, plain)
        self.parts[x, y, z] = block

    def line(self, x0, y0, z0, x1, y1, z1, block, plain):
        for x in range(min(x0, x1), max(x0, x1) + 1):
            for y in range(min(y0, y1), max(y0, y1) + 1):
                for z in range(min(z0, z1), max(z0, z1) + 1):
                    self.put(x, y, z, block, plain)

    def glue(self, x0, y0, z0, x1, y1, z1):
        self.glued.append(((x0, y0, z0), (x1, y1, z1)))

    def start(self, x, y, z):
        self.started.append((x, y, z))

    def gift(self, x, y, z):
        """A chest that also gets a few of the plugin's own things."""
        self.gifts.append((x, y, z))

    def sail(self, helm, name, legs, room):
        """The blocks that hang together at `helm` cast off and go this round: (x, y, z of
        the helm, ticks to wait there). Trees that have grown into `room`, a box, go."""
        self.ship = (helm, name, legs, room)

    def done(self, id):
        self.id = f'{id}.{self.n}'
        x, y, z = self.at
        self.c.entities.append(((x + .5, float(y), z + .5), {'id': 'minecraft:marker', 'Tags': ['landmarks.work', 'landmarks.work.' + self.id], 'Rotation': [0.0, 0.0]}))
        WORKS.append(self)


PLAIN = ('air', 'chest', 'spawner', 'barrel', 'pot', 'sign', 'banner', 'bed', 'door', 'skull', 'head', 'suspicious', 'furnace', 'smoker', 'lectern', 'stand', 'campfire', 'jigsaw', 'water', 'lava', 'bubble',
         'torch', 'lantern', 'carpet', 'ladder', 'vine', 'button', 'lever', 'plate', 'rail', 'candle', 'fan', 'rod')


class Build(ember.Build):
    """0 0 0 is the middle of the building at the height of the ground's top block."""

    def __init__(self, seed=0):
        super().__init__(seed)
        self.name = str(seed)
        self.loose = []
        self.works = []

    # ---- shapes
    def shell(self, x0, y0, z0, x1, y1, z1, wall, inside='air', floor=None, roof=None):
        self.box(x0, y0, z0, x1, y1, z1, inside)
        self.walls(x0, y0, z0, x1, y1, z1, wall)
        if floor:
            self.box(x0, y0, z0, x1, y0, z1, floor)
        if roof:
            self.box(x0, y1, z0, x1, y1, z1, roof)

    def ring(self, cx, y, cz, r, s, thick=1.0):
        n = int(r) + 1
        for x in range(-n, n + 1):
            for z in range(-n, n + 1):
                if r - thick < math.hypot(x, z) <= r:
                    self.set(cx + x, y, cz + z, self.pick(s))

    def tube(self, cx, y0, y1, cz, r, wall, inside='air', thick=1.0):
        for y in range(y0, y1 + 1):
            if inside:
                self.disc(cx, y, cz, r - thick, inside)
            self.ring(cx, y, cz, r(y) if callable(r) else r, wall, thick)

    def cone(self, cx, y0, cz, r, h, s, hollow=True):
        for k in range(h + 1):
            q = r * (1 - k / h) + .4
            (self.ring if hollow and q > 1.5 else self.disc)(cx, y0 + k, cz, q, s, *((1.6,) if hollow and q > 1.5 else ()))

    def dome(self, cx, y0, cz, r, s, squash=1.0, thick=1.2):
        for k in range(int(r * squash) + 1):
            q = math.sqrt(max(0, r * r - (k / squash) ** 2))
            n = math.sqrt(max(0, (r - thick) ** 2 - (k / squash) ** 2)) if k / squash < r - thick else 0
            # A course reaches in under the next one, or a flat dome comes apart in rings.
            n = min(n, max(0, math.sqrt(max(0, r * r - ((k + 1) / squash) ** 2)) - 1))
            self.ring(cx, y0 + k, cz, q, s, q - n) if n else self.disc(cx, y0 + k, cz, q, s)

    def gable(self, x0, z0, x1, z1, y, kind, wall=None, along='z', over=1, ridge=None):
        """A pitched roof of stairs over a rectangle; the ridge runs along `along`."""
        if along == 'z':
            a, b, c0, c1 = x0 - over, x1 + over, z0 - over, z1 + over
        else:
            a, b, c0, c1 = z0 - over, z1 + over, x0 - over, x1 + over
        at = (lambda p, q: (p, q)) if along == 'z' else (lambda p, q: (q, p))
        lo, hi = ('east', 'west') if along == 'z' else ('south', 'north')
        k = 0
        while a + k <= b - k:
            for c in range(c0, c1 + 1):
                x, z = at(a + k, c)
                if a + k == b - k:
                    self.set(x, y + k, z, ridge or slab(kind))
                else:
                    self.set(x, y + k, z, stairs(kind, lo))
                    x, z = at(b - k, c)
                    self.set(x, y + k, z, stairs(kind, hi))
                    if b - k - (a + k) == 1:
                        continue
            if wall:
                for p in range(a + k + 1, b - k):
                    for c in (c0 + over, c1 - over):
                        x, z = at(p, c)
                        self.set(x, y + k, z, self.pick(wall))
            k += 1
        return y + k

    def pillar(self, x, y0, y1, z, s, cap=None, r=0):
        self.box(x - r, y0, z - r, x + r, y1, z + r, s)
        if cap:
            self.box(x - r - 1, y0, z - r - 1, x + r + 1, y0, z + r + 1, cap)
            self.box(x - r - 1, y1, z - r - 1, x + r + 1, y1, z + r + 1, cap)

    def roots(self, r, depth, s, inner=None, shape='round', hole=0):
        """What a big building stands on, so that no slope leaves it in the air: a wall round
        its foot that goes down, widening like a mound."""
        for k in range(1, depth + 1):
            q = r + k * .35
            n = int(q) + 1
            for x in range(-n, n + 1):
                for z in range(-n, n + 1):
                    d = math.hypot(x, z) if shape == 'round' else max(abs(x), abs(z))
                    if q - 2.2 < d <= q or (k == 1 and d <= q and d >= hole):
                        self.set(x, -k, z, self.pick(s if d > q - 2.2 else inner or s))

    def ruin(self, share, y0, top, keep=()):
        """Knock blocks out, more the higher they are."""
        for p in list(self.b):
            s = self.b[p]
            if p[1] > y0 and s != 'air' and not any(k in s for k in keep) and p not in self.nbt and self.r.random() < share * (p[1] - y0) / (top - y0):
                self.b[p] = 'air'

    def crumble(self, y0, lo, hi, keep=(), scale=4.0):
        """Break walls off along a ragged line, so that nothing hangs in the air: every column
        ends somewhere between `lo` and `hi`."""
        k = [self.r.random() * TAU for _ in range(6)]
        for (x, y, z), s in list(self.b.items()):
            if y <= y0 or s == 'air' or any(q in s for q in keep):
                continue
            n = (math.sin(x / scale + k[0]) + math.sin(z / scale + k[1]) + math.sin((x + z) / scale * .7 + k[2]) + math.sin((x - z) / scale * 1.7 + k[3])) / 8 + .5
            if y > lo + (hi - lo) * n + (hash((x, z, 7)) % 3 - 1) * .5:
                self.set(x, y, z, 'air')

    def rubble(self, r, n, s, r0=0):
        for _ in range(n):
            a, d = self.r.random() * TAU, r0 + (r - r0) * math.sqrt(self.r.random())
            x, z = round(math.cos(a) * d), round(math.sin(a) * d)
            if (x, 1, z) not in self.b:
                self.set(x, 1, z, self.pick(s))

    def patch(self, r, s, y=0, rough=.25):
        """Ground of another kind, ragged at its edge."""
        n = int(r) + 1
        for x in range(-n, n + 1):
            for z in range(-n, n + 1):
                if math.hypot(x, z) <= r * (1 - rough * self.r.random()):
                    self.set(x, y, z, self.pick(s))

    def clear(self, r, h, y=1):
        """Nothing in the way over a round place."""
        n = int(r)
        for x in range(-n, n + 1):
            for z in range(-n, n + 1):
                if math.hypot(x, z) <= r + .3:
                    for k in range(h):
                        if (x, y + k, z) not in self.b:
                            self.set(x, y + k, z, 'air')

    def moss(self, share, swap):
        """Some blocks grow old: {'stone_bricks': 'mossy_stone_bricks'}."""
        for p, s in list(self.b.items()):
            if s in swap and self.r.random() < share:
                self.b[p] = swap[s]

    def vines(self, share, y0=1):
        """Vines on the outer faces of walls."""
        full = [(p, s) for p, s in self.b.items() if p[1] >= y0 and s != 'air' and '[' not in s and not any(k in s for k in PLAIN)]
        for (x, y, z), _ in full:
            for f, (dx, dz) in SIDES.items():
                q = (x + dx, y, z + dz)
                if q not in self.b and self.r.random() < share:
                    side = ','.join(f'{d}={str(d == BACK[f]).lower()}' for d in sorted(SIDES))
                    for k in range(self.r.randint(1, 5)):
                        if (q[0], q[1] - k, q[2]) in self.b or q[1] - k < y0:
                            break
                        self.b[(q[0], q[1] - k, q[2])] = f'vine[{side},up=false]'

    def steps(self, x, y, z, facing, n, kind, wide=1, fill=None):
        """Stairs that climb towards `facing`, `wide` to each side."""
        dx, dz = SIDES[facing]
        for k in range(n):
            for w in range(-wide, wide + 1):
                px, pz = x + dx * k + abs(dz) * w, z + dz * k + abs(dx) * w
                self.set(px, y + k, pz, stairs(kind, facing))
                for h in range(1, 4):
                    self.set(px, y + k + h, pz, 'air')
                if fill:
                    self.box(px, min(y, y + k - 1), pz, px, y + k - 1, pz, fill) if k else None

    def spiral(self, cx, y0, y1, cz, r, s, post=None):
        """A winding stair of slabs and blocks round a post, inside a round tower."""
        a = 0.0
        for h in range((y1 - y0) * 2):
            y = y0 + h // 2
            for t in range(3):
                b = a + t * .16
                for d in range(1, int(r) + 1):
                    x, z = cx + round(math.cos(b) * d), cz + round(math.sin(b) * d)
                    if (x, z) == (cx, cz):
                        continue
                    self.set(x, y, z, slab(s, 'top' if h % 2 else 'bottom'))
                    for u in (1, 2, 3):
                        if 'slab' not in (self.get(x, y + u, z) or ''):
                            self.set(x, y + u, z, 'air')
            a += .36
        if post:
            self.box(cx, y0, cz, cx, y1, cz, post)

    # ---- things
    def gate(self, x, y, z, facing, kind='oak', hinge='left'):
        for half, k in (('lower', 0), ('upper', 1)):
            self.set(x, y + k, z, f'{kind}_door[facing={facing},half={half},hinge={hinge},open=false,powered=false]')

    def bed(self, x, y, z, facing, colour='red'):
        dx, dz = SIDES[facing]
        self.set(x, y, z, f'{colour}_bed[facing={facing},occupied=false,part=foot]')
        self.set(x + dx, y, z + dz, f'{colour}_bed[facing={facing},occupied=false,part=head]')

    def flag(self, x, y, z, colour, rot=8):
        self.set(x, y, z, f'{colour}_banner[rotation={rot}]', {'id': 'minecraft:banner'})

    def drape(self, x, y, z, colour, facing):
        self.set(x, y, z, f'{colour}_wall_banner[facing={facing}]', {'id': 'minecraft:banner'})

    def skull(self, x, y, z, rot=0, kind='skeleton_skull'):
        self.set(x, y, z, f'{kind}[powered=false,rotation={rot}]', {'id': 'minecraft:skull'})

    def pot(self, x, y, z, table=None):
        d = {'id': 'minecraft:decorated_pot'}
        if table:
            d['LootTable'] = f'{NS}:chests/{table}'
        self.set(x, y, z, 'decorated_pot[cracked=false,facing=north,waterlogged=false]', d)

    def dig(self, x, y, z, table, kind='sand'):
        self.set(x, y, z, f'suspicious_{kind}[dusted=0]', {'id': 'minecraft:brushable_block', 'LootTable': f'{NS}:archaeology/{table}'})

    def furnace(self, x, y, z, facing='north', kind='furnace', lit=False):
        self.set(x, y, z, f'{kind}[facing={facing},lit={str(lit).lower()}]', {'id': 'minecraft:' + kind})

    def lectern(self, x, y, z, facing='north'):
        self.set(x, y, z, f'lectern[facing={facing},has_book=false,powered=false]', {'id': 'minecraft:lectern'})

    def seal(self, x, y, z, mark):
        """What wakes a boss: a lodestone on the boss's own block, candles round it."""
        self.set(x, y - 1, z, mark)
        self.set(x, y, z, 'lodestone')
        for dx, dz in ((-1, -1), (1, 1), (-1, 1), (1, -1)):
            self.set(x + dx, y, z + dz, candle(3))

    def guard(self, x, y, z, kind, name=None, head=None, chest=None, legs=None, feet=None, hand=None, off=None, health=None, **data):
        """A monster that stays where it was put, armed, whose arms rarely drop."""
        eq = {k: armour(v) if isinstance(v, str) else v for k, v in (('head', head), ('chest', chest), ('legs', legs), ('feet', feet), ('mainhand', hand), ('offhand', off)) if v}
        if eq:
            data['equipment'] = eq
            data['drop_chances'] = {k: .03 for k in eq}
        if name:
            data['CustomName'] = name
        if health:
            data['attributes'] = [{'id': 'minecraft:max_health', 'base': common.Double(health)}]
            data['Health'] = float(health)
        self.mob(x, y, z, kind, **data)

    def champion(self, x, y, z, id):
        """One of the plugin's own strong monsters."""
        self.entities.append(((x + .5, float(y), z + .5), {'id': f'{NS}:{id}', 'PersistenceRequired': Byte(1)}))

    def tree(self, x, y, z, h, wood='oak', leaf=None, r=2.6):
        self.blob(x, y + h, z, r, r * .8, r, leaves(leaf or wood), rough=.35, keep=True)
        self.box(x, y, z, x, y + h - 1, z, log(wood + '_log'))

    def stand(self, deep):
        """Walls below the foot of a big building, so that it stands on steep land too and does
        not hang over it. Below level ground nobody sees them."""
        low = {}
        for (x, y, z), s in self.b.items():
            if s != 'air' and y < low.get((x, z), 0):
                low[x, z] = y
        for (x, z), y0 in low.items():
            if all((x + dx, z + dz) in low for dx, dz in SIDES.values()):
                continue
            s = self.b[x, y0, z]
            own = '[' not in s and s.endswith(('stone', 'bricks', 'tuff', 'tiles', 'deepslate', 'planks', 'sandstone', 'packed_ice', 'obsidian', 'blackstone', 'concrete')) or s.split('[')[0].endswith(('_log', '_wood'))
            for y in range(-deep + self.r.randrange(4), y0):
                if (x, y, z) not in self.b:
                    self.set(x, y, z, s if own else self.pick({'cobblestone': 5, 'mossy_cobblestone': 2, 'stone_bricks': 3}))

    # ---- what moves
    def work(self, needs, x, y, z):
        """Something that runs with another plugin's blocks (`create` or `skywright`). The
        building is whole without them: they are put in when the plugin is there
        (src/works.rs). An unseen marker at x y z says where, and which way it is turned."""
        w = Work(self, needs, (x, y, z), len(self.works))
        self.works.append(w)
        return w

    def hang(self, x, y, z, kind='lantern', most=40):
        """A lamp on a chain from whatever is above it."""
        self.set(x, y, z, lamp(kind, True))
        for k in range(1, most):
            if self.get(x, y + k, z) not in (None, 'air'):
                return
            self.set(x, y + k, z, CHAIN)
        raise ValueError((self.name, x, y, z, 'nothing to hang a lamp from'))

    def line(self, a, b, s, rad=0.0):
        """As in the shared kit, but a thin line's blocks touch by their sides, not by edges."""
        super().line(a, b, s, rad)
        if rad >= 1:
            return
        n = int(max(abs(b[i] - a[i]) for i in range(3)) * 2) + 1
        old = None
        for i in range(n + 1):
            p = [round(a[k] + (b[k] - a[k]) * i / n) for k in range(3)]
            for k in (0, 2, 1) if old else ():
                if old[k] != p[k] and sum(u != v for u, v in zip(old, p)) > 1:
                    old[k] = p[k]
                    self.set(*old, self.pick(s))
            old = p

    def path(self, points, s):
        """A thin line through many points, all of one piece."""
        points = [[round(v) for v in p] for p in points]
        for a, b in zip(points, points[1:]):
            self.line(a, b, s)

    def crumbs(self, n=12):
        """Takes away what a ruin's holes have left in the air: up to `n` blocks that touch
        nothing by their sides."""
        left = {p for p, s in self.b.items() if s != 'air' and not s.startswith(('water', 'lava'))}
        while left:
            line = [left.pop()]
            part = list(line)
            while line:
                x, y, z = line.pop()
                stair = '_stairs' in self.b[x, y, z]  # a flight of stairs holds by its edges
                for a, b, d in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)) + (((1, 1, 0), (-1, 1, 0), (0, 1, 1), (0, 1, -1), (1, -1, 0), (-1, -1, 0), (0, -1, 1), (0, -1, -1)) if stair else ()):
                    q = (x + a, y + b, z + d)
                    if q in left and (abs(a) + abs(b) + abs(d) == 1 or '_stairs' in self.b[q]):
                        left.discard(q)
                        line.append(q)
                        part.append(q)
            if len(part) <= n and min(p[1] for p in part) > 1 and not any(p in self.nbt for p in part):
                for p in part:
                    self.set(*p, 'air')

    def reach(self):
        """Walls and posts that end just below a roof go on up to it."""
        of = lambda p: self.b.get(p) or 'air'
        roof = lambda s: s.endswith(('_planks', '_wood', 'moss_block')) or '_stairs' in s or '_slab' in s or '_log' in s
        rock = ('stone', 'deepslate', 'tuff', 'basalt', 'bone_block', 'dirt', 'grass_block', 'snow_block', 'packed_ice')
        for (x, y, z), s in sorted(self.b.items()):
            name = s.split('[')[0]
            post = name.endswith(('_fence', '_wall', '_log', '_wood')) and 'axis=x' not in s and 'axis=z' not in s
            if y < 1 or s == 'air' or of((x, y + 1, z)) != 'air' or (x, y, z) in self.nbt or not post and ('[' in s or name in rock):
                continue
            if not all(of((x, y - k, z)) not in ('air', 'water') and (not post or of((x, y - k, z)).split('[')[0] == name) for k in ((1,) if post else (1, 2))):
                continue
            for k in (2, 3) if post else (2,):
                over = of((x, y + k, z))
                if roof(over) and 'type=top' not in over:
                    for h in range(1, k):
                        self.set(x, y + h, z, s)
                    self.closed = getattr(self, 'closed', 0) + k - 1
                if over != 'air':
                    break

    def rails(self):
        """Railings that go round slantwise get the corner they lack, so that nobody slips
        between two posts."""
        solid = lambda p: (self.b.get(p) or ('air' if p[1] > 0 else 'stone')) != 'air' and not self.b.get(p, '').endswith('_fence')
        posts = {p for p, s in self.b.items() if s.endswith(('_fence', '_bars')) and solid((p[0], p[1] - 1, p[2])) and self.b.get((p[0], p[1] + 1, p[2]), 'air') == 'air'}
        for x, y, z in sorted(posts):
            for a in (-1, 1):
                if (x + a, y, z + 1) not in posts:
                    continue
                gaps = [(x + a, y, z), (x, y, z + 1)]
                if any(self.b.get(p, 'air') != 'air' for p in gaps):
                    continue
                firm = [p for p in gaps if solid((p[0], y - 1, p[2]))]
                if firm:
                    self.set(*max(firm, key=lambda p: p[0] ** 2 + p[2] ** 2), self.b[x, y, z])

    # ---- into files
    def finish(self):
        """Nothing stands or hangs on air."""
        self.reach()
        self.rails()
        again = True
        while again:
            again = False
            for (x, y, z), s in list(self.b.items()):
                n = s.split('[')[0]
                under, over = self.b.get((x, y - 1, z)), self.b.get((x, y + 1, z))
                drop = False
                if (n.endswith('_banner') and 'wall' not in n) or n.endswith(('carpet', 'candle', 'skull', '_door', 'torch')) and 'wall' not in n or 'hanging=false' in s or n in ('short_grass', 'fern', 'poppy', 'oxeye_daisy', 'cornflower', 'azure_bluet', 'dandelion'):
                    drop = under == 'air'
                elif 'hanging=true' in s:
                    drop = over == 'air'
                elif n.startswith('ladder') or 'wall_' in n and 'facing=' in s:
                    f = s.split('facing=')[1].split(',')[0].rstrip(']')
                    dx, dz = SIDES[BACK[f]]
                    drop = self.b.get((x + dx, y, z + dz)) == 'air'
                    if drop and n == 'ladder':
                        self.loose.append((x, y, z))
                        drop = False
                if drop:
                    self.set(x, y, z, 'air')
                    again = True
        super().finish()
        # Bars and panes take hold of walls and walls of them, fences of their gates.
        of = lambda p: self.b.get(p, '').split('[')[0]
        for p, s in list(self.b.items()):
            n = s.split('[')[0]
            kin = ('_wall',) if n.endswith(('_bars', '_pane')) else ('_bars', '_pane', '_fence_gate') if n.endswith('_wall') else ('_fence_gate',) if n.endswith('_fence') else ()
            for f, (dx, dz) in SIDES.items() if kin else ():
                if of((p[0] + dx, p[1], p[2] + dz)).endswith(kin):
                    s = s.replace(f'{f}=false', f'{f}=true').replace(f'{f}=none', f'{f}=low')
            self.b[p] = s

    def bounds(self):
        lo, hi = self.size()
        return lo, hi

    def pieces(self, name):
        """Cut into tiles, each hung on its neighbour by one jigsaw block. Gives the pool the
        first is in and how deep the chain is."""
        self.finish()
        DRAWN[name] = self
        lo, hi = self.size()
        # The first tile's floor is what the game puts on the ground, its middle over the start.
        half = (TILE[0] // 2, 0, TILE[2] // 2)
        of = lambda p: tuple((p[i] + half[i]) // TILE[i] for i in range(3))
        cells = {}
        for p in self.b:
            cells.setdefault(of(p), set()).add(p)
        a, b = of(lo), of(hi)
        start = (0, 0, 0)
        # The shortest way to each tile, through tiles that have something in them if it can be.
        way, line = {start: None}, [(0, start)]
        import heapq
        cost = {start: 0}
        while line:
            c, t = heapq.heappop(line)
            if c > cost[t]:
                continue
            for i in range(3):
                for s in (-1, 1):
                    n = tuple(t[j] + (s if j == i else 0) for j in range(3))
                    if not all(min(a[j], 0) <= n[j] <= max(b[j], 0) for j in range(3)):
                        continue
                    k = c + (1 if n in cells else 3)
                    if k < cost.get(n, 1e9):
                        cost[n], way[n] = k, t
                        heapq.heappush(line, (k, n))
        need = set()
        for t in cells:
            while t is not None and t not in need:
                need.add(t)
                t = way[t]
        depth = 0
        joints = {}
        used = set()
        for t in need - {start}:
            u, n = t, 0
            while u != start:
                u, n = way[u], n + 1
            depth = max(depth, n)
            joints[t] = self.joint_cells(way[t], t, half, used)
        where = lambda t: '_'.join(str(v).replace('-', 'm') for v in t)
        reach = 0
        for t in sorted(need):
            org = [t[i] * TILE[i] - half[i] for i in range(3)]
            c = common.Canvas()
            for p in cells.get(t, ()):
                q = tuple(p[i] - org[i] for i in range(3))
                c.b[q] = self.b[p]
                if p in self.nbt:
                    c.nbt[q] = self.nbt[p]
            for k, (outer, inner, d) in joints.items():
                if way[k] == t:
                    self.hook(c, outer, org, d, 'from', where(k), f'{name}/{where(k)}')
                if k == t:
                    self.hook(c, inner, org, tuple(-v for v in d), where(k), 'from', None)
            for q, n in self.entities:
                if of([math.floor(v) for v in q]) == t:
                    c.entities.append((tuple(q[i] - org[i] for i in range(3)), n))
            size = [TILE[i] for i in range(3)]
            if len(need) == 1:
                hi_ = [max(p[i] for p in c.b) for i in range(3)]
                size = [h + 1 for h in hi_]
            data = tile_nbt(c, size)
            FILES[f'{NS}/structure/{name}/{where(t)}.nbt'] = data
            common.SAVED.append((f'{name}/{where(t)}', c))
            put(f'{NS}/worldgen/template_pool/{name}/{where(t)}', {'fallback': 'minecraft:empty', 'elements': [{'weight': 1, 'element': {
                'element_type': 'minecraft:single_pool_element', 'location': f'{NS}:{name}/{where(t)}', 'processors': 'minecraft:empty', 'projection': 'rigid'}}]})
            reach = max(reach, *(abs(org[i]) for i in (0, 2)), *(abs(org[i] + TILE[i]) for i in (0, 2)))
        assert depth <= 20 and reach <= 128, (name, depth, reach)
        return f'{NS}:{name}/{where(start)}', depth, len(need)

    def joint_cells(self, a, b, half, used):
        """The two blocks, one on each side of the face between two tiles, that become jigsaws."""
        d = tuple(b[i] - a[i] for i in range(3))
        i = next(k for k in range(3) if d[k])
        org = [a[k] * TILE[k] - half[k] for k in range(3)]
        face = org[i] + (TILE[i] - 1 if d[i] > 0 else 0)
        j, k = [q for q in range(3) if q != i]
        best = None
        for u in range(TILE[j]):
            for v in range(TILE[k]):
                p = [0, 0, 0]
                p[i], p[j], p[k] = face, org[j] + u, org[k] + v
                p = tuple(p)
                q = tuple(p[n] + d[n] for n in range(3))
                if p in self.nbt or q in self.nbt or p in used or q in used:
                    continue
                s = sum(1 for c in (p, q) if c in self.b)
                if best is None or s < best[0]:
                    best = (s, p, q)
        used.update(best[1:])
        return best[1], best[2], d

    def hook(self, c, p, org, d, name, target, pool):
        facing = {(0, 1, 0): 'up_south', (0, -1, 0): 'down_south', (0, 0, -1): 'north_up', (0, 0, 1): 'south_up', (-1, 0, 0): 'west_up', (1, 0, 0): 'east_up'}[d]
        q = tuple(p[i] - org[i] for i in range(3))
        final = self.b.get(p, 'structure_void')
        c.b[q] = f'jigsaw[orientation={facing}]'
        c.nbt[q] = {'id': 'minecraft:jigsaw', 'name': f'{NS}:{name}', 'target': f'{NS}:{target}', 'pool': f'{NS}:{pool}' if pool else 'minecraft:empty', 'joint': 'aligned',
                    'final_state': mc(final), 'selection_priority': 0, 'placement_priority': 0}


def tile_nbt(c, size):
    """A template of exactly this size. Writes the list of blocks by hand: there are a million."""
    pal, idx, out = [], {}, io.BytesIO()
    pos = struct.Struct('>bH3sbiiii bH5si b'.replace(' ', ''))
    n = 0
    for p in sorted(c.b, key=lambda p: (p[1], p[2], p[0])):
        s = c.b[p]
        if s not in idx:
            idx[s] = len(pal)
            pal.append(common.state(s))
        if p in c.nbt:
            out.write(b'\x0a\0\x03nbt')
            common._payload(out, c.nbt[p])
        out.write(pos.pack(9, 3, b'pos', 3, 3, *p, 3, 5, b'state', idx[s], 0))
        n += 1
    ents = [{'pos': [common.Double(v) for v in q], 'blockPos': [int(math.floor(v)) for v in q], 'nbt': e} for q, e in c.entities]
    o = io.BytesIO()
    o.write(b'\x0a\0\0')
    for k, v in (('size', size), ('palette', pal), ('entities', ents), ('DataVersion', common.DATA_VERSION)):
        o.write(struct.pack('>bH', common._tag(v), len(k)) + k.encode())
        common._payload(o, v)
    o.write(b'\x09\0\x06blocks\x0a' + struct.pack('>i', n) + out.getvalue() + b'\0')
    return gzip.compress(o.getvalue(), 7, mtime=0)


def on_ground(offset=0, floor=False):
    return {'start_height': {'absolute': offset}, 'project_start_to_heightmap': 'OCEAN_FLOOR_WG' if floor else 'WORLD_SURFACE_WG'}


def between(a, b):
    return {'start_height': {'type': 'minecraft:uniform', 'min_inclusive': {'absolute': a}, 'max_inclusive': {'absolute': b}}}


SETS = {}  # set -> [(id, weight)]

# How uneven the ground may be where a place of a size stands: blocks from the lowest to the
# highest, the most it may jump within six blocks, the deepest water, and how far around the place that is asked
# for. Flint reads it (`flint:level_ground`); the game itself passes over keys it does not know.
LEVEL = {'small': (4, 4, 1, 3), 'medium': (8, 5, 1, 4), 'large': (12, 6, 2, 6), 'colossal': (22, 7, 3, 6)}


def level_ground(id, group, size, builds, height):
    hm = height.get('project_start_to_heightmap')
    lo = [min(b.size()[0][k] for b in builds) for k in range(3)]
    hi = [max(b.size()[1][k] for b in builds) for k in range(3)]
    # What hangs in the sky or lies in caves does not care.
    if not hm or lo[1] > 1 or id in FLOATS:
        return {}
    most, jump, water, around = LEVEL[size]
    radius = max(hi[0], hi[2], -lo[0], -lo[2])
    radius, most = UNEVEN.get(id, (radius, most))
    rule = {'radius': radius + around, 'max_difference': most, 'max_step': jump}
    if group != 'sea' and id not in WET:
        rule['max_water'] = water
    return {'flint:level_ground': rule}


FLOATS = ('sky_ruin', 'sky_orchard', 'sky_lake', 'cloud_shrine', 'sky_corsair', 'star_observatory')
WET = ('fishers_dock', 'lighthouse', 'stilt_village', 'ice_hut')
# Only the gate of the Deep Hold is above the ground, a pyramid's foot may lie in a slope; a viaduct is there to cross a dip, but
# not a gorge. Ships need water all round. The rest have a radius of their own size.
UNEVEN = {'deep_hold': (24, 12), 'sun_ziggurat': (40, 24), 'frost_citadel': (34, 22), 'sitting_colossus': (36, 22), 'broken_viaduct': (49, 18), 'ghost_galleon': (32, 1), 'frozen_ship': (19, 1)}


def place(id, name, about, builds, lands, group, weight, size, height=None, adapt='none', step='surface_structures', boss=None, spawns=None, icon='stone'):
    """Make a structure of one canvas, or of several to choose from (each no larger than a tile)."""
    builds = builds if isinstance(builds, list) else [builds]
    for w in builds[0].works:
        w.done(id)
    if len(builds) == 1 and adapt == 'none':
        if group == 'land' and id not in ('dragon_bones', 'elder_tree', 'skyhold', 'deep_hold'):
            builds[0].stand(26 if size in ('large', 'colossal') else 20)
        pool, depth, tiles = builds[0].pieces(id)
    else:
        elements = []
        for i, b in enumerate(builds):
            lo, hi = b.size()
            assert all(hi[k] - lo[k] < 48 for k in range(3)), (id, lo, hi)
            b.finish()
            DRAWN[f'{id}/{i + 1}'] = b
            c = common.Canvas()
            # The floor (y 0) is the template's lowest layer: what lies deeper counts too.
            for p, s in b.b.items():
                q = tuple(p[k] - lo[k] for k in range(3))
                c.b[q] = s
                if p in b.nbt:
                    c.nbt[q] = b.nbt[p]
            c.entities = [(tuple(q[k] - lo[k] for k in range(3)), n) for q, n in b.entities]
            assert lo[1] == builds[0].size()[0][1], (id, 'the floors differ')
            FILES[f'{NS}/structure/{id}/{i + 1}.nbt'] = tile_nbt(c, [hi[k] - lo[k] + 1 for k in range(3)])
            common.SAVED.append((f'{id}/{i + 1}', c))
            elements.append({'weight': 1, 'element': {'element_type': 'minecraft:single_pool_element', 'location': f'{NS}:{id}/{i + 1}', 'processors': 'minecraft:empty', 'projection': 'rigid'}})
        pool, depth, tiles = f'{NS}:{id}', 1, 1
        put(f'{NS}/worldgen/template_pool/{id}', {'fallback': 'minecraft:empty', 'elements': elements})
    height = height or on_ground()
    if tiles == 1 and 'project_start_to_heightmap' in height:
        height = dict(height, start_height={'absolute': height['start_height']['absolute'] + min(b.size()[0][1] for b in builds)})
    put(f'{NS}/worldgen/structure/{id}', {
        'type': 'minecraft:jigsaw', 'biomes': f'#{NS}:has_structure/{id}', 'step': step, 'spawn_overrides': spawns or {}, 'start_pool': pool, 'size': max(1, depth),
        'max_distance_from_center': 128 if adapt == 'none' else 116, 'use_expansion_hack': False, 'terrain_adaptation': adapt, **height, **level_ground(id, group, size, builds, height)})
    put(f'{NS}/tags/worldgen/biome/has_structure/{id}', {'values': [v if v.startswith('#') else mc(v) for v in lands]})
    SETS.setdefault(group, []).append((id, weight))
    blocks = max(len(b.b) for b in builds)
    lo, hi = [min(b.size()[0][k] for b in builds) for k in range(3)], [max(b.size()[1][k] for b in builds) for k in range(3)]
    PLACES.append(dict(id=id, name=name, about=about, group=group, weight=weight, size=size, boss=boss, icon=icon, blocks=blocks, box=[hi[k] - lo[k] + 1 for k in range(3)], low=lo[1], radius=max(hi[0], hi[2], -lo[0], -lo[2])))
    return builds


# Which land a building likes, in the game's own tags: biomes that other plugins and packs add
# to them get the buildings too.
T = '#minecraft:'
PLAINS = ['plains', 'sunflower_plains', T + 'has_structure/village_plains']
FOREST = ['forest', 'flower_forest', 'birch_forest', 'old_growth_birch_forest', 'dark_forest', T + 'is_forest']
DARK = ['dark_forest', 'pale_garden', T + 'has_structure/woodland_mansion']
TAIGA = [T + 'is_taiga']
SNOW = ['snowy_plains', 'ice_spikes', T + 'has_structure/village_snowy', T + 'has_structure/igloo']
DESERT = ['desert', T + 'has_structure/village_desert', T + 'has_structure/desert_pyramid']
SAVANNA = ['savanna', 'savanna_plateau', T + 'is_savanna']
JUNGLE = [T + 'is_jungle']
SWAMP = ['swamp', 'mangrove_swamp', T + 'has_structure/swamp_hut', T + 'has_structure/ruined_portal_swamp']
BADLANDS = [T + 'is_badlands']
HILLS = [T + 'is_hill', 'stony_shore']
MEADOW = ['meadow', 'cherry_grove']
BEACH = ['beach', 'snowy_beach', T + 'is_beach']
OCEAN = [T + 'is_ocean']
DEEP = [T + 'is_deep_ocean']
WARM = ['warm_ocean', 'lukewarm_ocean', 'deep_lukewarm_ocean']
COLD = ['frozen_ocean', 'deep_frozen_ocean', 'cold_ocean', 'deep_cold_ocean']
ANY = [T + 'is_overworld']
GREEN = PLAINS + FOREST + TAIGA + MEADOW


def land(*lists):
    out = []
    for l in lists:
        out += [b for b in l if b not in out]
    return out
