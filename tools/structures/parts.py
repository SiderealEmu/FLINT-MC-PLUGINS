"""Reads any plugin's structures out of its `data` folder: templates (.nbt) put together again
where a jigsaw pool leaves no choice, so that a building cut into tiles is looked at whole.
Pieces that the game picks at random are looked at one by one.
"""
import glob, gzip, json, os, re, struct

DIRS = {'north': (0, 0, -1), 'south': (0, 0, 1), 'west': (-1, 0, 0), 'east': (1, 0, 0), 'up': (0, 1, 0), 'down': (0, -1, 0)}


def nbt(raw):
    if raw[:2] == b'\x1f\x8b':
        raw = gzip.decompress(raw)
    at = 0

    def take(f):
        nonlocal at
        v = struct.unpack_from('>' + f, raw, at)
        at += struct.calcsize('>' + f)
        return v[0]

    def text():
        nonlocal at
        n = take('H')
        at += n
        return raw[at - n:at].decode('utf-8', 'replace')

    def value(t):
        nonlocal at
        if t in (1, 2, 3, 4, 5, 6):
            return take(' bhiqfd'[t])
        if t == 8:
            return text()
        if t == 9:
            k, n = take('b'), take('i')
            return [value(k) for _ in range(n)]
        if t == 10:
            d = {}
            while (k := take('b')):
                name = text()
                d[name] = value(k)
            return d
        n = take('i')
        return [take({7: 'b', 11: 'i', 12: 'q'}[t]) for _ in range(n)]

    t = take('b')
    text()
    return value(t)


def state(name, props):
    name = name.removeprefix('minecraft:')
    return name + ('[' + ','.join(f'{k}={v}' for k, v in sorted(props.items())) + ']' if props else '')


def split(s):
    """'oak_slab[type=top]' -> ('oak_slab', {'type': 'top'})"""
    if '[' not in s:
        return s.removeprefix('minecraft:'), {}
    n, p = s.rstrip(']').split('[', 1)
    return n.removeprefix('minecraft:'), dict(q.split('=') for q in p.split(',') if q)


def tidy(s):
    return state(*split(s))


class Template:
    def __init__(self, path):
        d = nbt(open(path, 'rb').read())
        pal = d.get('palette') or d['palettes'][0]
        pal = [state(p.get('id') or p['Name'], p.get('properties') or p.get('Properties') or {}) for p in pal]
        self.size, self.b, self.nbt, self.joints = d['size'], {}, {}, []
        for b in d['blocks']:
            p, s = tuple(b['pos']), pal[b['state']]
            if s.startswith('structure_void'):
                continue
            if s.startswith('jigsaw'):
                n = b['nbt']
                self.joints.append((p, split(s)[1]['orientation'].split('_')[0], n['name'], n['target'], n['pool']))
                s = tidy(n['final_state'])
                if s.startswith('structure_void'):
                    continue
            self.b[p] = s
            if 'nbt' in b and not b['nbt'].get('id', '').endswith('jigsaw'):
                self.nbt[p] = b['nbt']
        self.entities = [(tuple(e['pos']), e['nbt']) for e in d.get('entities', [])]


class Whole:
    """One building: blocks by place, and at which height the ground's top block is (None: it
    does not stand on the ground, or nobody says)."""

    def __init__(self, name):
        self.name, self.b, self.nbt, self.entities, self.ground, self.parts = name, {}, {}, [], None, 0
        self.buried = False  # rock all round, where nothing is said

    def add(self, t, org):
        at = lambda p: tuple(p[i] + org[i] for i in range(3))
        self.b.update({at(p): s for p, s in t.b.items()})
        self.nbt.update({at(p): s for p, s in t.nbt.items()})
        self.entities += [(at(p), n) for p, n in t.entities]
        self.parts += 1

    def box(self):
        solid = [p for p, s in self.b.items() if s != 'air'] or [(0, 0, 0)]
        return [min(p[i] for p in solid) for i in range(3)], [max(p[i] for p in solid) for i in range(3)]


def load(data, want=()):
    """Every building under a `data` folder whose name holds one of `want` (all without)."""
    paths, pools, structures = {}, {}, {}
    for path in glob.glob(os.path.join(data, '**', '*.nbt'), recursive=True):
        rel = os.path.relpath(path, data)[:-4].replace(os.sep, '/')
        ns, _, name = rel.partition('/structure/')
        if not name:  # kept without a namespace of its own
            ns, name = os.path.basename(os.path.dirname(os.path.abspath(data))), rel.removeprefix('structure/')
        paths[f'{ns}:{name}'] = path
    for path in glob.glob(os.path.join(data, '*', 'worldgen', '**', '*.json'), recursive=True):
        rel = os.path.relpath(path, data)[:-5].replace(os.sep, '/')
        for kind, out in (('template_pool', pools), ('structure', structures)):
            ns, _, name = rel.partition(f'/worldgen/{kind}/')
            if name:
                out[f'{ns}:{name}'] = json.load(open(path))
    of_pool = lambda p: sorted(set(re.findall(r'"location": ?"([^"]+)"', json.dumps(pools.get(p, {})))) & set(paths))
    ground, buried = {}, set()
    for id, s in structures.items():
        h = s.get('start_height', {}).get('absolute')
        if s.get('project_start_to_heightmap') and h is not None and 'start_pool' in s:
            for loc in of_pool(s['start_pool']):
                ground[loc] = -h
        elif 'start_pool' in s and not s.get('project_start_to_heightmap'):
            buried |= set(of_pool(s['start_pool']))
    cache = {}
    get = lambda n: cache.setdefault(n, Template(paths[n]))
    # What always hangs on one and the same other piece is not looked at by itself.
    def follow(first):
        w = Whole(first)
        seen, line = set(), [(first, (0, 0, 0))]
        while line:
            n, org = line.pop()
            if n in seen:
                continue
            seen.add(n)
            t = get(n)
            w.add(t, org)
            for p, face, _, target, pool in t.joints:
                loc = of_pool(pool)
                if len(loc) != 1 or loc[0] in seen:
                    continue
                d = DIRS[face]
                back = [q for q in get(loc[0]).joints if q[2] == target and DIRS[q[1]] == tuple(-v for v in d)]
                if len(back) == 1:
                    line.append((loc[0], tuple(org[i] + p[i] + d[i] - back[0][0][i] for i in range(3))))
        w.ground, w.buried = ground.get(first), first in buried
        return w, seen
    names = sorted(paths)
    if want:
        names = [n for n in names if any(k in n for k in want)]
    starts = {l for s in structures.values() if 'start_pool' in s for l in of_pool(s['start_pool'])}
    out, done = [], set()
    for n in sorted(names, key=lambda n: (n not in starts, n)):
        if n in done:
            continue
        w, seen = follow(n)
        done |= seen
        out.append(w)
    # Tiles are named after where they lie; the building's own name says enough.
    for w in out:
        if w.parts > 1 and re.search(r'/[m\d]+_[m\d]+_[m\d]+$', w.name):
            w.name = w.name.rsplit('/', 1)[0]
    return sorted(out, key=lambda w: w.name)
