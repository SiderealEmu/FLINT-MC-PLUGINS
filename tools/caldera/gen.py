#!/usr/bin/env python3
"""Makes Caldera's world files: the volcanoes themselves, as structures the server builds into new land.

    python3 tools/caldera/gen.py                writes plugins/caldera/data/ and plugins/caldera/src/files.rs
    python3 tools/caldera/gen.py <picture.png>  and draws every volcano from above and cut open

Everything is computed here; nothing comes from another pack or mod. Needs numpy (and Pillow for the picture).
"""
import gzip, io, json, os, shutil, struct, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(os.path.join(HERE, '../emberdeep'))
import common
from common import mc

HOME = os.path.join(HERE, '../../plugins/caldera')
NS = 'caldera'
T = 48  # the side of a piece
FILES = {}
TAU = 2 * np.pi


def put(path, value):
    FILES[f'{path}.json'] = (json.dumps(value, separators=(',', ':'), sort_keys=True) + '\n').encode()


# ---------------------------------------------------------------- noise
def smooth(t):
    return t * t * (3 - 2 * t)


class Noise:
    """Smooth random numbers from -1 to 1 over two or three numbers."""

    def __init__(self, seed):
        self.t = np.random.default_rng(seed).uniform(-1, 1, 1 << 16)

    def corner(self, *i):
        h = np.zeros_like(i[0], dtype=np.uint32)
        for v, k in zip(i, (0x9E3779B1, 0x85EBCA77, 0xC2B2AE3D)):
            h = (h ^ (v.astype(np.int64).astype(np.uint32) * np.uint32(k))) * np.uint32(0x27D4EB2F)
            h ^= h >> np.uint32(15)
        return self.t[h & 0xffff]

    def at(self, *p):
        p = [np.asarray(v, dtype=np.float64) for v in p]
        i = [np.floor(v) for v in p]
        f = [smooth(v - k) for v, k in zip(p, i)]
        out = 0
        for c in range(1 << len(p)):
            w, q = 1, []
            for k in range(len(p)):
                on = c >> k & 1
                w = w * (f[k] if on else 1 - f[k])
                q.append(i[k] + on)
            out = out + w * self.corner(*q)
        return out

    def more(self, *p, n=3):
        out, a, all = 0, 1.0, 0.0
        for k in range(n):
            out = out + a * self.at(*[v * 2 ** k + 17.3 * k for v in p])
            all += a
            a /= 2
        return out / all


def away(a, b):
    """How far two directions are apart, in radians."""
    return np.abs((a - b + np.pi) % TAU - np.pi)


# ---------------------------------------------------------------- a volcano
VOID = 0


class Volcano:
    """`x`, `z` run from -reach to reach, `y` from -deep up; 0 is the ground's top block."""

    def __init__(self, id, seed, radius, height, crater, pool, deep, tiles, breach, cave):
        self.id, self.radius, self.height, self.crater, self.deep = id, radius, height, crater, deep
        half = T * tiles // 2
        self.half, self.tiles = half, tiles
        self.up = -(-(height + 14) // T)
        self.down = -(-deep // T)
        self.y0 = -self.down * T
        self.palette = ['']
        n, tall = 2 * half, (self.up + self.down) * T
        self.b = np.zeros((tall, n, n), dtype=np.uint8)  # y, z, x
        rough, fine, rock = Noise(seed), Noise(seed + 1), Noise(seed + 2)
        axis = np.arange(-half, half)
        X, Z = np.meshgrid(axis, axis)
        r, a = np.hypot(X, Z), np.arctan2(Z, X)
        ca, sa = np.cos(a), np.sin(a)
        # Not round: the flanks bulge out here and there.
        wide = radius * (1 + .11 * rough.more(ca * 1.3, sa * 1.3))
        rim = crater * (1 + .16 * fine.more(ca * 1.6 + 9, sa * 1.6))
        t = np.clip((wide - r) / (wide - rim), -1, 1)
        flank = height * np.where(t > 0, np.abs(t) ** 1.6, 0)
        # Ridges and gullies that run down it, deepest half way.
        ribs = rough.more(ca * 4.2 + 31, sa * 4.2, r * .012) + .5 * fine.at(ca * 9 + 5, sa * 9, r * .02)
        flank += ribs * 9.5 * np.clip(np.sin(np.pi * np.clip(t, 0, 1)) ** .8, 0, 1) * height / 96
        flank += 1.3 * fine.more(X * .11, Z * .11) * (t > 0)
        # Beyond its foot it goes on down, for ground that lies lower there.
        flank = np.where(r > wide, -(r - wide) * 3.0 - .5, flank)
        # The rim is uneven, and broken on one side: there the lava leaves.
        lip = height + 3.2 * fine.more(ca * 2.1, sa * 2.1 + 3) * 1.4
        gap = np.exp(-(away(a, breach) / .30) ** 2)
        lake = height - pool
        lip = lip - gap * (lip - lake - 1.5)
        gully = np.exp(-(away(a, breach + .12 * np.sin(r * .06)) * np.maximum(r, 8) / 6.5) ** 2) * np.clip(t, 0, 1) ** .5
        flank = flank - gully * 9 * (r > crater * .8)
        inner = lake - 5 + np.clip(r / rim, 0, 1.6) ** 2.6 * (lip - lake + 5)
        top = np.where(r < rim, inner, np.minimum(flank, lip + 1.5))
        top = np.round(top).astype(int)
        self.top, self.lake = top, lake
        Y = np.arange(self.y0, self.up * T)[:, None, None]
        solid = Y <= top
        # Below the ground there is only a wall round its foot, and a floor.
        ring = r > wide - 9
        solid &= (Y >= -4) | (ring & (Y >= -deep))
        # What it is made of: by how deep below the surface, how high, and by chance.
        cover = top - Y
        n3 = rock.more(X[None] * .055, Y * .075, Z[None] * .055, n=2)
        spot = fine.at(X[None] * .31, Y * .31, Z[None] * .31)
        high = np.clip(Y / height, 0, 1)
        put_ = self.paint
        put_(solid, 'stone')
        put_(solid & (n3 > .22), 'tuff')
        put_(solid & (n3 < -.30), 'andesite')
        put_(solid & (r < crater * 1.5) & (Y > 0), 'basalt[axis=y]')
        put_(solid & (r < crater * 1.1) & (spot > .45) & (Y > 0), 'magma_block')
        skin = solid & (cover < 5)
        warm = high + .16 * n3
        put_(skin, 'tuff')
        put_(skin & (n3 < -.12), 'andesite')
        put_(skin & (spot > .52), 'cobblestone')
        put_(skin & (warm > .22), 'tuff')
        put_(skin & (warm > .22) & (n3 > .05), 'smooth_basalt')
        put_(skin & (warm > .42), 'smooth_basalt')
        put_(skin & (warm > .42) & (n3 > .12), 'blackstone')
        put_(skin & (warm > .42) & (n3 < -.18), 'basalt[axis=y]')
        put_(skin & (warm > .72), 'blackstone')
        put_(skin & (warm > .72) & (spot > .1), 'basalt[axis=y]')
        put_(skin & (warm > .80) & (spot > .62), 'magma_block')
        soil = solid & (cover < 2) & (t[None] < .42) & (Y > -2)
        put_(soil & (n3 + spot * .5 > -.05) & (warm < .24), 'coarse_dirt')
        put_(soil & (n3 + spot * .5 > .28) & (warm < .13), 'gravel')
        # Lava has gone down the gully before.
        old = skin & (gully[None] > .45) & (r[None] > rim[None] * .9)
        put_(old, 'basalt[axis=y]')
        put_(old & (spot > -.1), 'blackstone')
        put_(old & (gully[None] > .8) & (spot > .30), 'magma_block')
        # Bare patches at its foot let the land show through.
        self.b[solid & (cover == 0) & (np.abs(Y) <= 1) & (spot > 0) & (t[None] < .1)] = VOID
        # The crater: free air down to the lake, whatever hill it stands in.
        hole = (r[None] < rim[None] * 1.05) & (Y > top[None]) & (Y <= height + 13)
        put_(hole, 'air')
        lava = (r[None] < rim[None]) & (Y > top[None]) & (Y <= lake)
        put_(lava, 'lava')
        self.vent = (0, lake + 1, 0)
        self.extra = {}
        self.entities = [((.5, lake + 1.0, .5), {'id': 'minecraft:marker', 'Tags': [f'{NS}.vent', f'{NS}.{id}'], 'Rotation': [0.0, 0.0]})]
        if cave:
            self.cave(cave, breach + np.pi * .93, X, Y, Z, spot, n3)
        # Nothing at the very edge of the canvas is left hanging.
        self.b[:, 0, :] = self.b[:, -1, :] = VOID
        self.b[:, :, 0] = self.b[:, :, -1] = VOID

    def paint(self, where, block):
        if block not in self.palette:
            self.palette.append(block)
        self.b[where] = self.palette.index(block)

    def set(self, x, y, z, block, nbt=None):
        if block not in self.palette:
            self.palette.append(block)
        self.b[y - self.y0, z + self.half, x + self.half] = self.palette.index(block)
        if nbt:
            self.extra[x, y, z] = nbt

    def cave(self, c, way, X, Y, Z, spot, n3):
        """A chamber below the crater with a pool of lava in it, and an old lava tube that leads in."""
        cy, wide, tall = c
        solid = self.b != VOID
        d = np.sqrt((X[None] / wide) ** 2 + ((Y - cy) / tall) ** 2 + (Z[None] / wide) ** 2) + .16 * n3
        near = (d < 1.28) & solid
        self.paint(near & (d >= 1), 'smooth_basalt')
        self.paint(near & (d >= 1) & (spot > .25), 'blackstone')
        self.paint(near & (d >= 1) & (spot > .58), 'magma_block')
        for s, ore in ((-.66, 'diamond_ore'), (-.60, 'gold_ore')):
            self.paint(near & (d >= 1) & (spot < s), ore)
        room = d < 1
        self.paint(room, 'air')
        pool = cy - tall + 4
        self.paint(room & (Y <= pool), 'lava')
        # The tube comes in a little above the lava, with a ledge of rock on that side.
        ledge = room & (np.cos(np.arctan2(Z, X) - way)[None] * np.hypot(X, Z)[None] > wide * .42) & (Y <= pool + 1)
        self.paint(ledge, 'smooth_basalt')
        a = np.array([np.cos(way) * wide * .8, pool + 4.0, np.sin(way) * wide * .8])
        out = self.radius * .97
        b = np.array([np.cos(way) * out, 0, np.sin(way) * out])
        iz, ix = int(b[2]) + self.half, int(b[0]) + self.half
        b[1] = max(1, self.top[iz, ix]) + 1.5
        steps = 150
        side = np.array([-np.sin(way), 0, np.cos(way)])
        n = Noise(77)
        for k in range(steps + 1):
            t = k / steps
            p = a + (b - a) * t + side * 9 * np.sin(t * TAU * 1.1) * np.sin(np.pi * t)
            rad = 2.6 + .5 * float(n.at(np.array(t * 9.0), np.array(.5)))
            lo = [int(np.floor(p[i] - 6)) for i in range(3)]
            ys, zs, xs = [np.arange(l, l + 13) for l in (lo[1], lo[2], lo[0])]
            gy, gz, gx = np.meshgrid(ys, zs, xs, indexing='ij')
            e = np.sqrt((gx - p[0]) ** 2 + ((gy - p[1]) * 1.1) ** 2 + (gz - p[2]) ** 2)
            cut = (slice(ys[0] - self.y0, ys[-1] + 1 - self.y0), slice(zs[0] + self.half, zs[-1] + 1 + self.half), slice(xs[0] + self.half, xs[-1] + 1 + self.half))
            box, air = self.b[cut], self.palette.index('air')
            wall = (e < rad + 1.3) & (box != VOID) & (box != air) & (box != self.palette.index('lava'))
            box[wall] = self.palette.index('smooth_basalt')
            box[wall & (spot[cut] > .4)] = self.palette.index('magma_block')
            box[(e < rad) & (box != self.palette.index('lava'))] = air
        # Somebody was here before.
        at = [int(round(v)) for v in (np.cos(way) * wide * .62, pool + 2, np.sin(way) * wide * .62)]
        self.set(*at, 'chest[facing=north,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/expedition'})
        for dx, dz, what in ((1, 0, 'crafting_table'), (0, 1, 'soul_lantern[hanging=false,waterlogged=false]')):
            x, z = at[0] + dx, at[2] + dz
            self.set(x, at[1] - 1, z, 'smooth_basalt')
            self.set(x, at[1], z, what)
        self.set(at[0], at[1] - 1, at[2], 'smooth_basalt')

    # ------------------------------------------------------------ pieces
    def pieces(self):
        half, k = self.half, self.tiles // 2
        org = lambda t: (t[0] * T - T // 2, t[1] * T, t[2] * T - T // 2)
        def cut(t):
            o = org(t)
            return self.b[o[1] - self.y0:o[1] - self.y0 + T, o[2] + half:o[2] + half + T, o[0] + half:o[0] + half + T]
        all = [(x, y, z) for x in range(-k, k + 1) for y in range(-self.down, self.up) for z in range(-k, k + 1)]
        full = {t for t in all if cut(t).any()}
        start = (0, 0, 0)
        way, line = {start: None}, [start]
        while line:
            t = line.pop(0)
            for d in ((1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0)):
                n = tuple(a + b for a, b in zip(t, d))
                if n in full and n not in way:
                    way[n] = t
                    line.append(n)
        assert set(way) == full, full - set(way)
        name = lambda t: '_'.join(str(v).replace('-', 'm') for v in t)
        hooks = {t: [] for t in full}
        for t, u in way.items():
            if u is None:
                continue
            d = tuple(a - b for a, b in zip(t, u))
            i = [abs(v) for v in d].index(1)
            p = [T // 2 + (t[0] * 5 + t[2]) % 5 * 2 - 4, T // 2 - 3, T // 2 + (t[2] * 5 + t[0]) % 5 * 2 - 4]
            q = list(p)
            p[i], q[i] = (T - 1, 0) if d[i] > 0 else (0, T - 1)
            hooks[u].append((tuple(p), d, 'from', name(t), f'{NS}:{self.id}/{name(t)}'))
            hooks[t].append((tuple(q), tuple(-v for v in d), name(t), 'from', None))
        for t in sorted(full):
            box, extra, o = cut(t).copy(), {}, org(t)
            for (x, y, z), nbt in self.extra.items():
                q = (x - o[0], y - o[1], z - o[2])
                if all_in(q):
                    extra[q] = nbt
            pal = list(self.palette)
            for p, d, me, target, pool in hooks[t]:
                facing = {(0, 1, 0): 'up_south', (0, -1, 0): 'down_south', (0, 0, -1): 'north_up', (0, 0, 1): 'south_up', (-1, 0, 0): 'west_up', (1, 0, 0): 'east_up'}[d]
                was = box[p[1], p[2], p[0]]
                block = f'jigsaw[orientation={facing}]'
                if block not in pal:
                    pal.append(block)
                box[p[1], p[2], p[0]] = pal.index(block)
                assert p not in extra
                extra[p] = {'id': 'minecraft:jigsaw', 'name': f'{NS}:{me}', 'target': f'{NS}:{target}', 'pool': pool or 'minecraft:empty', 'joint': 'aligned',
                            'final_state': mc(pal[was]) if was else 'minecraft:structure_void', 'selection_priority': 0, 'placement_priority': 0}
            ents = [(tuple(q[i] - o[i] for i in range(3)), n) for q, n in self.entities if all_in([q[i] - o[i] for i in range(3)])]
            FILES[f'{NS}/structure/{self.id}/{name(t)}.nbt'] = template(box, pal, extra, ents)
            put(f'{NS}/worldgen/template_pool/{self.id}/{name(t)}', {'fallback': 'minecraft:empty', 'elements': [{'weight': 1, 'element': {
                'element_type': 'minecraft:single_pool_element', 'location': f'{NS}:{self.id}/{name(t)}', 'processors': 'minecraft:empty', 'projection': 'rigid'}}]})
        deep = max(steps(way, t) for t in full)
        print(self.id, 'pieces', len(full), 'chain', deep, 'blocks', int((self.b > 0).sum()), 'top', self.top.max(), 'lake', self.lake)
        return deep


def all_in(q):
    return all(0 <= v < T for v in q)


def steps(way, t):
    n = 0
    while way[t] is not None:
        t, n = way[t], n + 1
    return n


ROW = np.dtype([('a', 'V10'), ('x', '>i4'), ('y', '>i4'), ('z', '>i4'), ('b', 'V8'), ('s', '>i4'), ('e', 'i1')])
HEAD = b'\x09\0\x03pos\x03' + struct.pack('>i', 3)
HEAD_A, STATE = HEAD, b'\x03\0\x05state'
ROW = np.dtype([('a', f'V{len(HEAD_A)}'), ('x', '>i4'), ('y', '>i4'), ('z', '>i4'), ('b', f'V{len(STATE)}'), ('s', '>i4'), ('e', 'i1')])


def template(box, pal, extra, ents):
    """A structure file. Its list of blocks is put together in one go: a volcano has a million."""
    used = [i for i in np.unique(box) if i]
    ids = np.zeros(len(pal), dtype=int)
    ids[used] = np.arange(len(used))
    y, z, x = np.nonzero(box)
    rows = np.zeros(len(x), dtype=ROW)
    rows['a'], rows['b'] = np.void(HEAD_A), np.void(STATE)
    rows['x'], rows['y'], rows['z'], rows['s'] = x, y, z, ids[box[y, z, x]]
    raw, out, last = rows.tobytes(), io.BytesIO(), 0
    where = {(int(a), int(b), int(c)): i for i, (a, b, c) in enumerate(zip(x, y, z)) if (int(a), int(b), int(c)) in extra} if extra else {}
    assert len(where) == len(extra), (extra, where)
    for p, i in sorted(where.items(), key=lambda e: e[1]):
        cut = i * ROW.itemsize
        out.write(raw[last:cut] + b'\x0a\0\x03nbt')
        common._payload(out, extra[p])
        last = cut
    out.write(raw[last:])
    o = io.BytesIO()
    o.write(b'\x0a\0\0')
    ents = [{'pos': [common.Double(v) for v in q], 'blockPos': [int(np.floor(v)) for v in q], 'nbt': e} for q, e in ents]
    for k, v in (('size', [T] * 3), ('palette', [common.state(pal[i]) for i in used]), ('entities', ents), ('DataVersion', common.DATA_VERSION)):
        o.write(struct.pack('>bH', common._tag(v), len(k)) + k.encode())
        common._payload(o, v)
    o.write(b'\x09\0\x06blocks\x0a' + struct.pack('>i', len(rows)) + out.getvalue() + b'\0')
    return gzip.compress(o.getvalue(), 9, mtime=0)


# ---------------------------------------------------------------- where they stand
B = '#minecraft:'
VOLCANIC = [{'id': f'wildlands:{b}', 'required': False} for b in ('volcanic_peaks', 'volcanic_slopes')]
LAND = VOLCANIC + [B + t for t in ('is_savanna', 'is_badlands', 'is_jungle', 'is_hill', 'is_forest', 'is_taiga')] + ['minecraft:desert', 'minecraft:plains', 'minecraft:stony_peaks', 'minecraft:stony_shore', 'minecraft:meadow']
SEA = [{'id': 'wildlands:volcanic_isle', 'required': False}, 'minecraft:ocean', 'minecraft:lukewarm_ocean', 'minecraft:warm_ocean', 'minecraft:deep_lukewarm_ocean', 'minecraft:deep_ocean']


def structure(id, pool, chain, biomes, ground, map='WORLD_SURFACE_WG'):
    put(f'{NS}/worldgen/structure/{id}', {
        'type': 'minecraft:jigsaw', 'biomes': f'#{NS}:has_structure/{id}', 'step': 'surface_structures', 'spawn_overrides': {}, 'start_pool': f'{NS}:{pool}/0_0_0', 'size': chain,
        'max_distance_from_center': 128, 'use_expansion_hack': False, 'terrain_adaptation': 'none', 'start_height': {'absolute': 0}, 'project_start_to_heightmap': map, 'flint:level_ground': ground})
    put(f'{NS}/tags/worldgen/biome/has_structure/{id}', {'values': biomes})


def loot():
    n = lambda a, b: {'type': 'minecraft:uniform', 'min': a, 'max': b}
    item = lambda i, w, a=1, b=1: {'type': 'minecraft:item', 'name': mc(i), 'weight': w, **({'modifier': {'type': 'minecraft:set_count', 'count': n(a, b)}} if b > 1 else {})}
    put(f'{NS}/loot_table/chests/expedition', {'type': 'minecraft:chest', 'pools': [
        {'rolls': 1, 'entries': [{'type': 'minecraft:item', 'name': 'minecraft:potion', 'modifier': {'type': 'minecraft:set_potion', 'id': 'minecraft:long_fire_resistance'}}]},
        {'rolls': n(3, 5), 'entries': [item('obsidian', 8, 3, 8), item('diamond', 6, 1, 3), item('gold_ingot', 8, 2, 7), item('magma_cream', 6, 1, 4), item('blaze_powder', 3, 1, 3), item('golden_apple', 3), item('netherite_scrap', 1)]},
        {'rolls': n(3, 6), 'entries': [item('bread', 6, 2, 5), item('torch', 8, 4, 12), item('paper', 4, 1, 5), item('iron_ingot', 6, 1, 5), item('leather', 4, 1, 4), item('water_bucket', 3), item('spyglass', 1)]}]})


VOLCANOES = [
    Volcano('great', 11, radius=101, height=98, crater=19, pool=15, deep=46, tiles=5, breach=.5, cave=(17, 21, 12)),
    Volcano('lesser', 29, radius=64, height=56, crater=14, pool=9, deep=36, tiles=3, breach=2.2, cave=None),
]


def write():
    chains = {v.id: v.pieces() for v in VOLCANOES}
    structure('volcano', 'great', chains['great'], LAND, {'radius': 92, 'max_difference': 46, 'max_step': 16, 'max_water': 4})
    structure('lesser_volcano', 'lesser', chains['lesser'], LAND, {'radius': 60, 'max_difference': 34, 'max_step': 14, 'max_water': 4})
    structure('volcano_island', 'great', chains['great'], SEA, {'radius': 80, 'max_difference': 44, 'max_step': 16}, 'OCEAN_FLOOR_WG')
    put(f'{NS}/tags/worldgen/structure/volcano', {'values': [f'{NS}:volcano', f'{NS}:lesser_volcano', f'{NS}:volcano_island']})
    loot()
    data = os.path.join(HOME, 'data')
    shutil.rmtree(data, ignore_errors=True)
    for path, raw in FILES.items():
        os.makedirs(os.path.dirname(os.path.join(data, path)), exist_ok=True)
        with open(os.path.join(data, path), 'wb') as f:
            f.write(raw)
    os.makedirs(os.path.join(HOME, 'src'), exist_ok=True)
    with open(os.path.join(HOME, 'src/files.rs'), 'w') as f:
        f.write('//! The world files, in the order of their paths. Written by tools/caldera/gen.py.\n\n#[rustfmt::skip]\npub static FILES: &[(&str, &[u8])] = &[\n')
        f.writelines(f'    ("{p}", include_bytes!("../data/{p}")),\n' for p in sorted(FILES))
        f.write('];\n')
    print(len(FILES), 'files', sum(map(len, FILES.values())) >> 10, 'KiB')


COLOURS = {'': (120, 170, 220), 'air': (200, 225, 245), 'lava': (255, 120, 20), 'magma_block': (180, 70, 20), 'stone': (125, 125, 125), 'tuff': (108, 109, 102), 'andesite': (136, 136, 136), 'basalt[axis=y]': (80, 81, 86),
           'smooth_basalt': (72, 72, 78), 'blackstone': (42, 36, 41), 'coarse_dirt': (119, 85, 59), 'gravel': (131, 127, 126), 'cobblestone': (127, 127, 127), 'diamond_ore': (90, 230, 230), 'gold_ore': (240, 220, 80)}


def picture(path):
    from PIL import Image
    out = Image.new('RGB', (900, 1100), (255, 255, 255))
    y = 0
    for v in VOLCANOES:
        pal = np.array([COLOURS.get(p, (255, 0, 255)) for p in v.palette], dtype=np.uint8)
        side = v.b[::-1, v.half, :]
        gy, gx = np.gradient(v.top.astype(float))
        shade = np.clip(1 - .28 * (gx + gy), .45, 1.5)
        solid = v.b[::-1] > 1
        first = solid.argmax(0)
        skin = np.take_along_axis(v.b[::-1], first[None], 0)[0]
        top = np.clip(pal[skin] * shade[..., None], 0, 255).astype(np.uint8)
        a, b = Image.fromarray(pal[side]), Image.fromarray(top)
        out.paste(a.resize((a.width * 2 * 100 // 110, a.height * 2), 0), (440, y))
        out.paste(b.resize((b.width * 9 // 5, b.height * 9 // 5)), (0, y))
        y += 440
    out.save(path)


if __name__ == '__main__':
    write()
    if len(sys.argv) > 1:
        picture(sys.argv[1])
