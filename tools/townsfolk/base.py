"""What all parts of the Townsfolk generator share: the namespace, the canvas and what the
canvas of Landmarks does not know (turning a drawing, corners of stairs, plots at a street).
"""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = os.path.join(HERE, '../../plugins/townsfolk')
sys.path += [os.path.join(HERE, '../landmarks'), os.path.join(HERE, '../emberdeep')]
# The game's own data: `java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --reports --server --output <folder>`.
GAME = os.environ.get('TOWNSFOLK_GAME_DATA', '/tmp/van/run/generated')
NS = 'townsfolk'

import common
import kit
import stand
import structures
from common import FILES, SAVED, Byte, Double, mc, put
from kit import CHAIN, SIDES, BACK, candle, fire, lamp, leaves, log, slab, stairs, st, trapdoor

common.NS = structures.NS = kit.NS = NS

RIGHT = {'north': 'east', 'east': 'south', 'south': 'west', 'west': 'north'}
FULL = {'brick': 'bricks', 'stone_brick': 'stone_bricks', 'mud_brick': 'mud_bricks', 'deepslate_brick': 'deepslate_bricks', 'deepslate_tile': 'deepslate_tiles', 'tuff_brick': 'tuff_bricks', 'prismarine_brick': 'prismarine_bricks',
        'snow_brick': 'snow_bricks', 'packed_ice_brick': 'packed_ice_bricks', 'resin_brick': 'resin_bricks', 'nether_brick': 'nether_bricks', 'red_nether_brick': 'red_nether_bricks', 'quartz': 'quartz_block',
        'polished_blackstone_brick': 'polished_blackstone_bricks', 'mossy_stone_brick': 'mossy_stone_bricks', 'purpur': 'purpur_block'}
WOODS = ('oak', 'spruce', 'birch', 'jungle', 'acacia', 'dark_oak', 'mangrove', 'cherry', 'pale_oak', 'poplar', 'bamboo', 'crimson', 'warped')


def full(kind):
    """The whole block that goes with a kind of stairs."""
    return kind + '_planks' if kind in WOODS else FULL.get(kind, kind)


def turned(s, n):
    """A block's state after `n` quarter turns to the right (north becomes east)."""
    if '[' not in s or not n % 4:
        return s
    name, props = s[:-1].split('[')
    p = dict(q.split('=') for q in props.split(','))
    for _ in range(n % 4):
        q = dict(p)
        if p.get('facing') in RIGHT:
            q['facing'] = RIGHT[p['facing']]
        if p.get('axis') in ('x', 'z'):
            q['axis'] = 'z' if p['axis'] == 'x' else 'x'
        if 'rotation' in p:
            q['rotation'] = str((int(p['rotation']) + 4) % 16)
        if 'north' in p:
            for a, b in RIGHT.items():
                q[b] = p[a]
        if 'orientation' in p:
            q['orientation'] = '_'.join(RIGHT.get(w, w) for w in p['orientation'].split('_'))
        p = q
    return name + '[' + ','.join(f'{k}={v}' for k, v in p.items()) + ']'


class Build(kit.Build):
    """0 0 0 is any place at the height of the ground's top block."""

    def __init__(self, seed=0):
        super().__init__(seed)
        self.soil = None

    def add(self, other, x, y, z, turn=0, keep=False):
        """Another drawing, turned to the right `turn` times round its 0 0 0, put at x y z."""
        def at(p):
            a, b, c = p
            for _ in range(turn % 4):
                a, c = -c, a
            return a + x, b + y, c + z
        for p, s in other.b.items():
            q = at(p)
            if keep and q in self.b:
                continue
            self.set(*q, turned(s, turn), other.nbt.get(p))
        for (a, b, c), n in other.entities:
            for _ in range(turn % 4):
                a, c = 1 - c, a
            self.entities.append(((a + x, b + y, c + z), n))

    def free(self, x, y, z):
        return self.b.get((x, y, z), 'air') == 'air'

    def over(self, x, y, z, s, data=None):
        """Only where nothing is yet."""
        if self.free(x, y, z):
            self.set(x, y, z, s, data)

    def ground(self, x0, z0, x1, z1, s, y=0, clear=3):
        """Level ground with room over it, where nothing is drawn."""
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if (x, y, z) not in self.b:
                    self.set(x, y, z, self.pick(s))
                for h in range(1, clear + 1):
                    if (x, y + h, z) not in self.b:
                        self.set(x, y + h, z, 'air')

    def corners(self):
        """Stairs bend round corners as they do when somebody places them."""
        P = {}
        for p, s in self.b.items():
            if '_stairs[' in s:
                P[p] = dict(q.split('=') for q in s[:-1].split('[')[1].split(','))
        def of(p, d):
            return P.get((p[0] + SIDES[d][0], p[1], p[2] + SIDES[d][1]))
        LEFT = {v: k for k, v in RIGHT.items()}
        for p, a in P.items():
            f, half, shape = a['facing'], a['half'], 'straight'
            free = lambda d: not ((n := of(p, d)) and n['facing'] == f and n['half'] == half)
            b = of(p, f)
            if b and b['half'] == half and b['facing'] not in (f, BACK[f]) and free(BACK[b['facing']]):
                shape = 'outer_left' if b['facing'] == LEFT[f] else 'outer_right'
            else:
                b = of(p, BACK[f])
                if b and b['half'] == half and b['facing'] not in (f, BACK[f]) and free(b['facing']):
                    shape = 'inner_left' if b['facing'] == LEFT[f] else 'inner_right'
            self.b[p] = self.b[p].replace('shape=straight', 'shape=' + shape)

    def finish(self):
        if getattr(self, 'done', False):
            return
        self.done = True
        super().finish()
        self.corners()
        self.close_gaps()

    def close_gaps(self):
        """Half slabs with something standing on them or hanging from them become whole, and a
        post that ends one block below what it carries reaches it."""
        air = ('air', 'cave_air', 'structure_void', 'water', 'lava')
        name = lambda s: (s or 'air').split('[')[0].removeprefix('minecraft:')
        light = ('_carpet', '_trapdoor', '_button', 'ladder', 'vine', 'wall_', '_leaves', '_slab', 'snow', 'sign')
        for (x, y, z), s in list(self.b.items()):
            over, under = self.b.get((x, y + 1, z)), self.b.get((x, y - 1, z))
            if name(s).endswith('_slab'):
                low, high = 'type=bottom' in s, 'type=top' in s
                n, u = name(over), name(under)
                stands = n not in air and 'hanging=true' not in over and (not any(w in n for w in light) or n.endswith('_slab') and 'type=bottom' not in over) if low else False
                hangs = high and ('hanging=true' in (under or '') or 'axis=y' in (under or '') or u.endswith(('_fence', '_wall')))
                if stands or hangs:
                    self.b[x, y, z] = s.replace('type=bottom', 'type=double').replace('type=top', 'type=double')
            elif y > 0 and ('axis=y' in s or name(s).endswith(('_fence', '_wall'))) and name(over) in air and under == s:
                top = self.b.get((x, y + 2, z))
                if name(top) not in air and not any(w in name(top) for w in light[:9]) and 'hanging' not in top and not name(top).endswith(('_fence', '_wall')):
                    self.b[x, y + 1, z] = s

    def person(self, x, y, z, kind, job=None):
        """Somebody who lives here. `job` is a trade of the game; who has none takes one up."""
        d = {'id': f'{NS}:{kind}', 'VillagerData': {'profession': mc(job or 'none'), 'level': 1, 'type': 'minecraft:plains'}, 'PersistenceRequired': Byte(1)}
        if job:
            d['Xp'] = 1  # keeps the trade also before they have found their work place
        self.entities.append(((x + .5, float(y), z + .5), d))

    def sign(self, x, y, z, facing, wood, *lines):
        """A board on the wall."""
        lines = list(lines) + [''] * (4 - len(lines))
        side = lambda t: {'messages': t, 'color': 'black', 'has_glowing_text': Byte(0)}
        self.set(x, y, z, f'{wood}_wall_sign[facing={facing},waterlogged=false]', {'id': 'minecraft:sign', 'is_waxed': Byte(1), 'front_text': side(lines), 'back_text': side([''] * 4)})

    def settle(self, lo, hi):
        """Nobody begins in a block or beside somebody else."""
        who = [n for n, (_, d) in enumerate(self.entities) if stand.alive(d['id'])]
        busy = lambda d: 'grd_' in d['id'] or d.get('VillagerData', {}).get('profession', 'minecraft:none') != 'minecraft:none'
        at = stand.settle(self.b, [(self.entities[n][1]['id'], self.entities[n][0], busy(self.entities[n][1])) for n in who], lo, hi)
        for n, p in zip(who, at):
            self.entities[n] = (p, self.entities[n][1])

    def save_piece(self, name):
        """The template as it is, its lowest corner at 0 0 0. Gives where 0 0 0 went."""
        self.finish()
        lo, hi = self.size()
        self.settle(lo, hi)
        assert all(hi[k] - lo[k] < 48 for k in range(3)), (name, lo, hi)
        c = common.Canvas()
        for p, s in self.b.items():
            q = tuple(p[k] - lo[k] for k in range(3))
            c.b[q] = s + WHOLE.get(s, '')
            if p in self.nbt:
                c.nbt[q] = self.nbt[p]
        c.entities = [(tuple(q[k] - lo[k] for k in range(3)), n) for q, n in self.entities]
        FILES[f'{NS}/structure/{name}.nbt'] = kit.tile_nbt(c, [hi[k] - lo[k] + 1 for k in range(3)])
        SAVED.append((name, c))
        kit.DRAWN[name] = self
        return lo, hi


# What the game writes with every one of these.
CAP = '[down=true,east=true,north=true,south=true,up=true,west=true]'
WHOLE = {'mushroom_stem': CAP, 'red_mushroom_block': CAP, 'brown_mushroom_block': CAP, 'deepslate': '[axis=y]', 'podzol': '[snowy=false]'}

POOLS = {}


def pool(name, location, weight=1, projection='rigid', processors='minecraft:empty'):
    POOLS.setdefault(name, []).append({'weight': weight, 'element': {'element_type': 'minecraft:single_pool_element', 'location': f'{NS}:{location}', 'processors': processors, 'projection': projection}})


def pool_tree(name, feature, weight=1):
    # As the game calls them where they look first whether they can stand.
    feature = {'jungle_tree_no_vine': 'jungle_tree', 'oak_bees_005': 'oak_bees_002', 'cherry': 'cherry_checked', 'birch': 'birch_checked', 'dark_oak': 'dark_oak_checked'}.get(feature, feature)
    POOLS.setdefault(name, []).append({'weight': weight, 'element': {'element_type': 'minecraft:feature_pool_element', 'feature': mc(feature), 'projection': 'rigid'}})


def pool_nothing(name, weight=1):
    POOLS.setdefault(name, []).append({'weight': weight, 'element': {'element_type': 'minecraft:empty_pool_element'}})


def write_pools(fallbacks):
    for name, elements in POOLS.items():
        put(f'{NS}/worldgen/template_pool/{name}', {'fallback': f'{NS}:{fallbacks[name]}' if name in fallbacks else 'minecraft:empty', 'elements': elements})
