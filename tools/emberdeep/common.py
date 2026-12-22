"""Shared pieces of the Emberdeep generator: JSON shorthands, an NBT writer and a voxel canvas."""
import gzip, io, json, os, random, struct

NS = 'emberdeep'
DATA_VERSION = 5141  # Minecraft 26.4.1
FILES = {}  # path below data/ -> bytes
SAVED = []  # (name, canvas) of every template, for check.py


def put(path, value):
    """Add a JSON file; the path is below data/ without its ending."""
    assert path not in FILES, path
    FILES[path + '.json'] = (json.dumps(value, separators=(',', ':'), sort_keys=True) + '\n').encode()


def mc(name):
    return name if ':' in name else 'minecraft:' + name


def state(s):
    """'basalt[axis=y]' as the object data packs use."""
    if isinstance(s, dict):
        return s
    if '[' not in s:
        return {'id': mc(s)}
    name, props = s[:-1].split('[')
    return {'id': mc(name), 'properties': dict(p.split('=') for p in props.split(','))}


# ---------------------------------------------------------------- NBT
class Byte(int): pass
class Double(float): pass


def _tag(v):
    if isinstance(v, Byte): return 1
    if isinstance(v, bool): return 1
    if isinstance(v, int): return 3
    if isinstance(v, Double): return 6
    if isinstance(v, float): return 5
    if isinstance(v, str): return 8
    if isinstance(v, (list, tuple)): return 9
    if isinstance(v, dict): return 10
    raise TypeError(v)


def _payload(o, v):
    t = _tag(v)
    if t == 1: o.write(struct.pack('>b', int(v)))
    elif t == 3: o.write(struct.pack('>i', v))
    elif t == 5: o.write(struct.pack('>f', v))
    elif t == 6: o.write(struct.pack('>d', v))
    elif t == 8:
        b = v.encode(); o.write(struct.pack('>H', len(b)) + b)
    elif t == 9:
        o.write(struct.pack('>bi', _tag(v[0]) if v else 0, len(v)))
        for x in v: _payload(o, x)
    else:
        for k in sorted(v):
            b = k.encode()
            o.write(struct.pack('>bH', _tag(v[k]), len(b)) + b)
            _payload(o, v[k])
        o.write(b'\0')


def nbt(v):
    o = io.BytesIO()
    o.write(b'\x0a\0\0')
    _payload(o, v)
    return gzip.compress(o.getvalue(), 9, mtime=0)


# ---------------------------------------------------------------- voxels
class Canvas:
    """Blocks by position. What is never set stays as the land has it."""

    def __init__(self, seed=0):
        self.b, self.nbt, self.entities = {}, {}, []
        self.r = random.Random(seed)

    def set(self, x, y, z, s, data=None):
        p = (int(x), int(y), int(z))
        self.b[p] = s
        self.nbt.pop(p, None)
        if data is not None:
            self.nbt[p] = data

    def get(self, x, y, z):
        return self.b.get((x, y, z))

    def pick(self, s):
        """A block, or one of a weighted {block: weight}."""
        return self.r.choices(list(s), list(s.values()))[0] if isinstance(s, dict) else s

    def box(self, x0, y0, z0, x1, y1, z1, s):
        for x in range(min(x0, x1), max(x0, x1) + 1):
            for y in range(min(y0, y1), max(y0, y1) + 1):
                for z in range(min(z0, z1), max(z0, z1) + 1):
                    self.set(x, y, z, self.pick(s))

    def walls(self, x0, y0, z0, x1, y1, z1, s):
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if x in (x0, x1) or z in (z0, z1):
                    self.box(x, y0, z, x, y1, z, s)

    def disc(self, cx, y, cz, rad, s, hollow=False):
        n = int(rad) + 1
        for x in range(-n, n + 1):
            for z in range(-n, n + 1):
                d = (x * x + z * z) ** .5
                if d <= rad and (not hollow or d > rad - 1):
                    self.set(cx + x, y, cz + z, self.pick(s))

    def blob(self, cx, cy, cz, rx, ry, rz, s, rough=0.0, keep=False):
        for x in range(-int(rx) - 1, int(rx) + 2):
            for y in range(-int(ry) - 1, int(ry) + 2):
                for z in range(-int(rz) - 1, int(rz) + 2):
                    d = (x / max(rx, .5)) ** 2 + (y / max(ry, .5)) ** 2 + (z / max(rz, .5)) ** 2
                    p = (int(cx) + x, int(cy) + y, int(cz) + z)
                    if d <= 1 - self.r.random() * rough and not (keep and p in self.b):
                        self.set(*p, self.pick(s))

    def line(self, a, b, s, rad=0.0):
        n = int(max(abs(b[i] - a[i]) for i in range(3)) * 2) + 1
        for i in range(n + 1):
            p = [a[k] + (b[k] - a[k]) * i / n for k in range(3)]
            if rad < 1:
                self.set(round(p[0]), round(p[1]), round(p[2]), self.pick(s))
            else:
                self.blob(round(p[0]), round(p[1]), round(p[2]), rad, rad, rad, s, keep=True)

    def size(self):
        lo = [min(p[i] for p in self.b) for i in range(3)]
        hi = [max(p[i] for p in self.b) for i in range(3)]
        return lo, hi

    def template(self, fit=True):
        """The structure template's bytes and its size. `fit`: cut it to what is in it."""
        lo, hi = self.size() if fit else ([0, 0, 0], self.size()[1])
        pal, idx, blocks = [], {}, []
        for p in sorted(self.b, key=lambda p: (p[1], p[2], p[0])):
            s = state(self.b[p])
            k = json.dumps(s, sort_keys=True)
            if k not in idx:
                idx[k] = len(pal)
                pal.append(s)
            e = {'pos': [p[i] - lo[i] for i in range(3)], 'state': idx[k]}
            if p in self.nbt:
                e['nbt'] = self.nbt[p]
            blocks.append(e)
        size = [hi[i] - lo[i] + 1 for i in range(3)]
        ents = [{'pos': [Double(q[i] - lo[i]) for i in range(3)], 'blockPos': [int(q[i]) - lo[i] for i in range(3)], 'nbt': n} for q, n in self.entities]
        return nbt({'size': size, 'palette': pal, 'blocks': blocks, 'entities': ents, 'DataVersion': DATA_VERSION}), size

    def save(self, name, fit=True):
        data, size = self.template(fit)
        FILES[f'{NS}/structure/{name}.nbt'] = data
        SAVED.append((name, self))
        return size


def write_all(root):
    import shutil
    shutil.rmtree(root, ignore_errors=True)
    for p, b in FILES.items():
        f = os.path.join(root, p)
        os.makedirs(os.path.dirname(f), exist_ok=True)
        open(f, 'wb').write(b)
