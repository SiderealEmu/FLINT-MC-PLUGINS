#!/usr/bin/env python3
"""Shapes, pictures and movements of the bosses and champions (plugins/landmarks/assets/mobs/). All of
it is made here, from boxes and colour ramps; nothing comes from another mod.

    python3 tools/landmarks/models.py [preview.png [name ...]]

A model faces north (-z), its feet at y 0, sixteen units to a block.
"""
import json, math, os, random, sys, zlib

from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/landmarks/assets/mobs')
MODELS = {}


def ramp(*c): return [tuple(int(s[i:i + 2], 16) for i in (0, 2, 4)) for s in c]


# From the darkest to the lightest.
STONE = ramp('2b2d2c', '444846', '5d625f', '767c78', '90968f', 'adb3a9')
MOSS = ramp('1d2a14', '2f4420', '45622c', '5d803a', '78a04a', '9bc063')
VOID = ramp('08060d', '130e1f', '201733', '30234a', '453465', '604b87')
VIOLET = ramp('2a0b45', '541a86', '8a35c9', 'b968f0', 'dca6ff', 'fbeaff')
GOLD = ramp('4a2a06', '8a540d', 'c08319', 'e8b32f', 'ffdc6a', 'fff7c9')
SAND = ramp('4d3318', '7a5528', 'a87c40', 'cda25c', 'e6c684', 'f7e6b4')
FLAME = ramp('5a1206', 'a82c08', 'e85c10', 'ff9a26', 'ffd24d', 'fff7b8')
ICE = ramp('1c3a5c', '33679a', '5a9cd0', '8ec7ec', 'c0e6fb', 'f2fdff')
SNOW = ramp('6a7f9c', '93a9c4', 'b8cbe0', 'd6e4f1', 'ebf4fb', 'ffffff')
BARK = ramp('21150d', '382416', '513622', '6b4a30', '866142', 'a37e59')
LEAF = ramp('14260f', '234418', '366625', '4f8a34', '71ad47', '9ccf68')
BLOOM = ramp('5c1036', '992058', 'd33f82', 'f277ac', 'ffb0d0', 'ffe8f2')
STEEL = ramp('1b1e26', '343a47', '525b6c', '768295', '9eaabb', 'd2dbe6')
STORM = ramp('0c1f3a', '153c6b', '2262a6', '3f94db', '7cc7f7', 'dcf5ff')
CLOUD = ramp('5b6577', '808b9c', 'a7b1c0', 'c9d1db', 'e4e9ee', 'fbfdff')
CLOTH_RED = ramp('2c0709', '520d12', '7d171c', 'a62a2a', 'c94b41', 'e67e6b')
CLOTH_BLUE = ramp('0c1434', '172559', '26407f', '3a5fa8', '5c86cc', '92b4ea')
CLOTH_BLACK = ramp('09090c', '15151a', '222229', '32323b', '45454f', '5e5e69')
CLOTH_GREEN = ramp('0b1d17', '143329', '1f4d3c', '2f6b52', '468c6c', '6db191')
SKIN = ramp('4f2f21', '7d4e38', 'a86f50', 'c98d69', 'e0aa85', 'f3cba8')
DEAD = ramp('24301f', '3c4d33', '56694a', '718563', '8fa27e', 'b1c1a0')
BONE = ramp('3d372a', '6b624d', '978c70', 'bfb596', 'ddd5ba', 'f7f2df')
BEARD = ramp('4c1f0c', '7a3413', 'a84e1d', 'cc6d30', 'e59253', 'f8bd85')
GREY = ramp('3b3b40', '5b5b62', '7d7d85', '9f9fa7', 'c2c2c9', 'e6e6ea')
DEEP = ramp('0a0b10', '15171f', '232631', '343946', '49505f', '66707f')
SEA = ramp('0b2a2b', '14494a', '20706d', '349a91', '5cc3b4', 'a5ead9')
CORAL = ramp('5a1531', '98264b', 'd34468', 'ee7488', 'ffa9ad', 'ffdcd8')
COPPER = ramp('3a1a0f', '6d351f', 'a05536', 'c97a50', 'e6a278', 'fccfa9')
WOOD = ramp('1f1510', '3a271b', '573c29', '73523a', '91704f', 'b1926d')
PALE = ramp('5b6f95', '8ea4c8', 'b9cbe6', 'd8e4f6', 'eef4fd', 'ffffff')
NIGHT = ramp('16305c', '24508c', '3873b8', '5a99d8', '86bfee', 'b8defb')
RUST = ramp('2b130a', '4f2412', '7a3b1c', 'a3562a', 'c4773f', 'dd9e65')


def shade(kind, r, x, y, w, h, rng):
    """The step (0 to 5) of one pixel of a face."""
    edge = x in (0, w - 1) or y in (0, h - 1)
    t = 3.2 - 1.6 * y / max(1, h - 1)
    if kind == 'plate':
        if w > 3 and h > 3 and edge:
            return 4.6 if y == 0 or x == 0 else 1
        t = 3.6 - 1.4 * y / h + ((x + y) % 7 == 0) * .4
    elif kind == 'stone':
        t += rng.choice((-1, -.6, 0, 0, .4, .8))
        if edge and rng.random() < .5:
            t -= 1
    elif kind == 'cloth':
        t += (.8, .3, -.4, -.9, -.2)[(x * 2 + (y // 7)) % 5]
        if y >= h - 2:
            t -= .7
    elif kind == 'bark':
        t += (.7, -.9, .2, -.4, .9, -.6)[(x + (rng.random() < .12)) % 6]
    elif kind == 'crystal':
        t = 2.4 + ((x - y) % 6 < 2) * 1.5 + (x == 0) * .8 - (x == w - 1) * .8 + rng.choice((0, 0, .5))
    elif kind == 'glow':
        d = math.hypot((x + .5) / w - .5, (y + .5) / h - .5)
        t = 5.4 - 4.2 * d
    elif kind == 'fur':
        t += rng.choice((-1.1, -.4, .1, .6)) + (((x * 3 + y) % 4) == 0) * .5
    elif kind == 'flat':
        t += rng.choice((-.3, 0, .3))
    return t


class Model:
    def __init__(self, name, seed=None):
        self.name, self.bones, self.cubes, self.anims, self.marks = name, {}, [], {}, []
        self.rng = random.Random(zlib.crc32(name.encode()))
        MODELS[name] = self

    def bone(self, name, pivot, parent=None, rot=None):
        self.bones[name] = dict(name=name, pivot=pivot, parent=parent, rot=rot)
        return name

    def box(self, bone, x, y, z, w, h, d, r, kind='flat', inflate=0, marks=None, rot=None, about=None):
        """A box from its lowest corner. `marks`: {face: {(x, y): colour}} painted on top. `rot`: turned
        by itself, round the point `about`."""
        assert all(float(v).is_integer() for v in (w, h, d)), (self.name, bone, w, h, d)
        self.cubes.append(dict(bone=bone, o=(x, y, z), s=(int(w), int(h), int(d)), r=r, kind=kind, inflate=inflate, marks=marks or {}, rot=rot, about=about))
        return self.cubes[-1]

    def both(self, bone_l, bone_r, x, y, z, w, h, d, r, kind='flat', **k):
        """The same on both sides; x is that of the left one (x above 0)."""
        self.box(bone_l, x, y, z, w, h, d, r, kind, **k)
        self.box(bone_r, -x - w, y, z, w, h, d, r, kind, **k)

    # ---- the picture
    def pack(self):
        """A place in the picture for every box; boxes that look alike share one."""
        spots, order = {}, []
        for c in self.cubes:
            key = (c['s'], id(c['r']), c['kind'], json.dumps([[f, sorted(m.items())] for f, m in c['marks'].items()], default=str))
            c['key'] = key
            if key not in spots:
                spots[key] = None
                order.append(c)
        order.sort(key=lambda c: -(c['s'][1] + c['s'][2]))
        for side in (64, 128, 256, 512):
            x = y = high = 0
            ok = True
            for c in order:
                w, h, d = c['s']
                tw, th = 2 * (w + d), h + d
                if x + tw > side:
                    x, y, high = 0, y + high, 0
                if x + tw > side or y + th > side:
                    ok = False
                    break
                spots[c['key']] = (x, y)
                x, high = x + tw, max(high, th)
            if ok:
                break
        assert ok, self.name
        self.side = side
        im = Image.new('RGBA', (side, side))
        px = im.load()
        for c in order:
            u, v = spots[c['key']]
            w, h, d = c['s']
            for face, (fu, fv, fw, fh, dim) in self.faces(u, v, w, h, d).items():
                for y in range(fh):
                    for x in range(fw):
                        t = shade(c['kind'], c['r'], x, y, fw, fh, self.rng) + dim
                        px[fu + x, fv + y] = c['r'][max(0, min(5, round(t)))] + (255,)
                for (x, y), col in list(c['marks'].get('all', {}).items()) * (face not in ('up', 'down')) + list(c['marks'].get(face, {}).items()):
                    if 0 <= x < fw and 0 <= y < fh:
                        px[fu + x, fv + y] = tuple(col[:3]) + (255 if len(col) < 4 else col[3],)
        for c in self.cubes:
            c['uv'] = spots[c['key']]
        self.im = im
        return im

    @staticmethod
    def faces(u, v, w, h, d):
        return {'right': (u, v + d, d, h, -.5), 'front': (u + d, v + d, w, h, 0), 'left': (u + d + w, v + d, d, h, -.5), 'back': (u + 2 * d + w, v + d, w, h, -.4),
                'up': (u + d, v, w, d, 1.2), 'down': (u + d + w, v, w, d, -1.4)}

    # ---- files
    def geometry(self):
        out = []
        for b in self.bones.values():
            e = {'name': b['name'], 'pivot': list(b['pivot'])}
            if b['parent']:
                e['parent'] = b['parent']
            if b['rot']:
                e['rotation'] = list(b['rot'])
            cubes = []
            for c in self.cubes:
                if c['bone'] == b['name']:
                    q = {'origin': list(c['o']), 'size': list(c['s']), 'uv': list(c['uv'])}
                    if c['inflate']:
                        q['inflate'] = c['inflate']
                    if c.get('rot'):
                        q['pivot'], q['rotation'] = list(c['about']), list(c['rot'])
                    cubes.append(q)
            if cubes:
                e['cubes'] = cubes
            out.append(e)
        return {'format_version': '1.12.0', 'minecraft:geometry': [{'description': {'identifier': 'geometry.' + self.name, 'texture_width': self.side, 'texture_height': self.side,
                'visible_bounds_width': 8, 'visible_bounds_height': 8, 'visible_bounds_offset': [0, 2, 0]}, 'bones': out}]}

    def anim(self, name, length, loop=False, **bones):
        """bones: name -> {'rotation': [(t, x, y, z), ...], 'position': [...]}; t is a share of the length."""
        a = {'animation_length': length, 'bones': {}}
        if loop:
            a['loop'] = True
        for b, ch in bones.items():
            if b not in self.bones:
                continue
            a['bones'][b] = {k: {f'{round(t * length, 3)}': [round(v, 2) for v in xyz] for t, *xyz in keys} for k, keys in ch.items()}
        self.anims[name] = a

    def animations(self):
        return {'format_version': '1.8.0', 'animations': {f'animation.{self.name}.{n}': a for n, a in self.anims.items()}}


def turn(p, rot, about):
    """A point turned as Blockbench turns bones: z, then y, then x, in the file's own axes."""
    x, y, z = (p[i] - about[i] for i in range(3))
    a, b, c = (math.radians(v) for v in rot)
    # In these files x points the other way: signs of y and z turn round with it. A bone turned
    # by z above 0 lowers what is on its +x side.
    a, c = -a, -c
    y, z = y * math.cos(a) - z * math.sin(a), y * math.sin(a) + z * math.cos(a)
    x, z = x * math.cos(b) + z * math.sin(b), -x * math.sin(b) + z * math.cos(b)
    x, y = x * math.cos(c) - y * math.sin(c), x * math.sin(c) + y * math.cos(c)
    return (x + about[0], y + about[1], z + about[2])


def preview(m, yaw=35, pitch=18, scale=6, pose=None, at=0.0):
    """A drawing of the model, each pixel of its picture as a small square."""
    m.pack() if not hasattr(m, 'im') else None
    px = m.im.load()
    quads = []
    moves = m.anims.get(pose, {}).get('bones', {}) if pose else {}

    def key(b, ch):
        k = moves.get(b, {}).get(ch)
        if not k:
            return (0, 0, 0)
        ts = sorted((float(t), v) for t, v in k.items())
        t = at * m.anims[pose]['animation_length']
        for (t0, v0), (t1, v1) in zip(ts, ts[1:]):
            if t0 <= t <= t1:
                f = (t - t0) / max(1e-6, t1 - t0)
                return tuple(a + (b_ - a) * f for a, b_ in zip(v0, v1))
        return ts[0][1] if t < ts[0][0] else ts[-1][1]

    def place(p, bone):
        while bone:
            b = m.bones[bone]
            r = tuple(u + v for u, v in zip(b['rot'] or (0, 0, 0), key(bone, 'rotation')))
            if any(r):
                p = turn(p, r, b['pivot'])
            d = key(bone, 'position')
            p = (p[0] + d[0], p[1] + d[1], p[2] + d[2])
            bone = b['parent']
        return p
    cy, sy, cp, sp = math.cos(math.radians(yaw)), math.sin(math.radians(yaw)), math.cos(math.radians(pitch)), math.sin(math.radians(pitch))

    def view(p):
        x, y, z = p
        x, z = x * cy - z * sy, x * sy + z * cy
        y, z = y * cp - z * sp, y * sp + z * cp
        return x, y, z
    for c in m.cubes:
        (x, y, z), (w, h, d), i = c['o'], c['s'], c['inflate']
        X0, Y0, Z0, X1, Y1, Z1 = x - i, y - i, z - i, x + w + i, y + h + i, z + d + i
        for f, (fu, fv, fw, fh, _) in m.faces(*c['uv'], w, h, d).items():
            corner = {'front': ((X0, Y1, Z0), (X1, Y1, Z0), (X0, Y0, Z0)), 'back': ((X1, Y1, Z1), (X0, Y1, Z1), (X1, Y0, Z1)), 'right': ((X0, Y1, Z1), (X0, Y1, Z0), (X0, Y0, Z1)),
                      'left': ((X1, Y1, Z0), (X1, Y1, Z1), (X1, Y0, Z0)), 'up': ((X0, Y1, Z1), (X1, Y1, Z1), (X0, Y1, Z0)), 'down': ((X0, Y0, Z0), (X1, Y0, Z0), (X0, Y0, Z1))}[f]
            if c.get('rot'):
                corner = tuple(turn(q, c['rot'], c['about']) for q in corner)
            o, a, b = (view(place(q, c['bone'])) for q in corner)
            if fw == 0 or fh == 0:
                continue
            e1 = [(a[k] - o[k]) / fw for k in range(3)]
            e2 = [(b[k] - o[k]) / fh for k in range(3)]
            if e1[0] * -e2[1] - e1[1] * -e2[0] <= 1e-9 and w and h and d:
                continue
            for v in range(fh):
                for u in range(fw):
                    col = px[fu + u, fv + v]
                    if col[3] < 128:
                        continue
                    p = [[o[k] + e1[k] * (u + s) + e2[k] * (v + t) for k in range(3)] for s, t in ((0, 0), (1, 0), (1, 1), (0, 1))]
                    quads.append((sum(q[2] for q in p), p, col))
    quads.sort(key=lambda q: -q[0])
    xs = [q[0] for _, p, _ in quads for q in p]
    ys = [q[1] for _, p, _ in quads for q in p]
    left, high = min(xs), max(ys)
    im = Image.new('RGB', (int((max(xs) - left) * scale) + 20, int((high - min(ys)) * scale) + 20), (120, 140, 160))
    dr = ImageDraw.Draw(im)
    for _, p, col in quads:
        dr.polygon([((q[0] - left) * scale + 10, (high - q[1]) * scale + 10) for q in p], fill=col[:3])
    return im


# ================================================================ a body on two legs
def biped(m, leg, torso, arm, head, skin, shirt=None, trousers=None, sleeve=None, kinds=('flat',) * 4, gap=0, stoop=0):
    """Bones root > torso > head and arms (with a lower half), legs (with a lower half). Gives the
    heights of hip, shoulder and head."""
    (lw, lh, ld), (tw, th, td), (aw, ah, ad), (hw, hh, hd) = leg, torso, arm, head
    hip, top = lh, lh + th
    m.bone('root', (0, 0, 0))
    m.bone('torso', (0, hip, 0), 'root', (stoop, 0, 0) if stoop else None)
    m.bone('head', (0, top, 0), 'torso', (-stoop, 0, 0) if stoop else None)
    shoulder = top - aw / 2
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * (tw / 2 + aw / 2), shoulder, 0), 'torso')
        m.bone('fore_' + s, (e * (tw / 2 + aw / 2), top - ah / 2, 0), 'arm_' + s)
        m.bone('leg_' + s, (e * (gap / 2 + lw / 2), hip, 0), 'root')
        m.bone('shin_' + s, (e * (gap / 2 + lw / 2), hip / 2, 0), 'leg_' + s)
    m.box('torso', -tw / 2, hip, -td / 2, tw, th, td, shirt or skin, kinds[0])
    a1, a2 = ah - ah // 2, ah // 2
    m.both('arm_l', 'arm_r', tw / 2, top - a1, -ad / 2, aw, a1, ad, sleeve or shirt or skin, kinds[1])
    m.both('fore_l', 'fore_r', tw / 2, top - ah, -ad / 2, aw, a2, ad, skin, kinds[2])
    l2 = lh // 2
    m.both('leg_l', 'leg_r', gap / 2, l2, -ld / 2, lw, lh - l2, ld, trousers or skin, kinds[3])
    m.both('shin_l', 'shin_r', gap / 2, 0, -ld / 2, lw, l2, ld, trousers or skin, kinds[3])
    if hw:
        m.box('head', -hw / 2, top, -hd / 2, hw, hh, hd, skin, 'flat')
    return hip, top, shoulder


def moves(m, swing=30, float_=False, heavy=1.0, twohand=False):
    """The movements every fighter on two legs has: five that play by themselves, and slam, cast,
    roar, sweep and rise, which the plugin plays."""
    T = 1.0 * heavy
    b = 1.2 if float_ else .4
    m.anim('idle', 3.2 * heavy, True, root={'position': [(0, 0, 0, 0), (.5, 0, b, 0), (1, 0, 0, 0)]} if float_ else {}, torso={'rotation': [(0, 0, 0, 0), (.5, 1.5, 0, 0), (1, 0, 0, 0)]},
           head={'rotation': [(0, 0, 0, 0), (.3, 1, 4, 0), (.7, -1, -4, 0), (1, 0, 0, 0)]},
           arm_l={'rotation': [(0, 0, 0, -3), (.5, -3, 0, -7), (1, 0, 0, -3)]}, arm_r={'rotation': [(0, 0, 0, 3), (.5, -3, 0, 7), (1, 0, 0, 3)]},
           cape={'rotation': [(0, 4, 0, 0), (.5, 8, 0, 0), (1, 4, 0, 0)]}, halo={'rotation': [(0, 0, 0, 0), (1, 0, 0, 0)]},
           wing_l={'rotation': [(0, 0, 0, 0), (.5, 0, 10, -5), (1, 0, 0, 0)]}, wing_r={'rotation': [(0, 0, 0, 0), (.5, 0, -10, 5), (1, 0, 0, 0)]}, orbit={'rotation': [(0, 0, 0, 0), (.25, 0, 90, 0), (.5, 0, 180, 0), (.75, 0, 270, 0), (1, 0, 360, 0)]})
    s = swing if not float_ else 6
    m.anim('walk', 1.0 * heavy, True, root={'position': [(0, 0, 0, 0), (.25, 0, .8, 0), (.5, 0, 0, 0), (.75, 0, .8, 0), (1, 0, 0, 0)]}, torso={'rotation': [(0, 5, 3, 0), (.5, 5, -3, 0), (1, 5, 3, 0)]},
           leg_l={'rotation': [(0, s, 0, 0), (.5, -s, 0, 0), (1, s, 0, 0)]}, leg_r={'rotation': [(0, -s, 0, 0), (.5, s, 0, 0), (1, -s, 0, 0)]},
           shin_l={'rotation': [(0, 4, 0, 0), (.25, 6, 0, 0), (.75, s, 0, 0), (1, 4, 0, 0)]}, shin_r={'rotation': [(0, 4, 0, 0), (.25, s, 0, 0), (.75, 6, 0, 0), (1, 4, 0, 0)]},
           arm_l={'rotation': [(0, -s * .8, 0, -4), (.5, s * .8, 0, -4), (1, -s * .8, 0, -4)]}, arm_r={'rotation': [(0, s * .8, 0, 4), (.5, -s * .8, 0, 4), (1, s * .8, 0, 4)]},
           cape={'rotation': [(0, 18, 0, 0), (.5, 26, 0, 0), (1, 18, 0, 0)]},
           wing_l={'rotation': [(0, 0, 0, 0), (.5, 0, 14, -8), (1, 0, 0, 0)]}, wing_r={'rotation': [(0, 0, 0, 0), (.5, 0, -14, 8), (1, 0, 0, 0)]})
    up = {'rotation': [(0, 0, 0, 0), (.35, -150, 0, 0), (.55, -50, 0, 0), (1, 0, 0, 0)]}
    m.anim('attack', .55 * T, False, arm_r=up, arm_l=up if twohand else {'rotation': [(0, 0, 0, 0), (.4, 20, 0, -10), (1, 0, 0, 0)]}, torso={'rotation': [(0, 0, 0, 0), (.35, -8, 14, 0), (.55, 18, -14, 0), (1, 0, 0, 0)]})
    m.anim('hurt', .3, False, torso={'rotation': [(0, 0, 0, 0), (.3, -9, 0, 2), (1, 0, 0, 0)]}, head={'rotation': [(0, 0, 0, 0), (.3, -12, 0, 0), (1, 0, 0, 0)]})
    m.anim('death', 1.0, False, root={'position': [(0, 0, 0, 0), (.6, 0, -3, 0), (1, 0, -4, 0)], 'rotation': [(0, 0, 0, 0), (.35, 6, 0, 0), (1, -82, 0, 0)]}, leg_l={'rotation': [(0, 0, 0, 0), (.4, -30, 0, 0), (1, -8, 0, -6)]},
           leg_r={'rotation': [(0, 0, 0, 0), (.4, -30, 0, 0), (1, -4, 0, 8)]}, arm_l={'rotation': [(0, 0, 0, 0), (.5, -60, 0, -40), (1, -10, 0, -70)]}, arm_r={'rotation': [(0, 0, 0, 0), (.5, -60, 0, 40), (1, -10, 0, 70)]})
    both = lambda e: {'rotation': [(0, 0, 0, 0), (.3, -165, 0, e * 8), (.5, -170, 0, e * 8), (.62, -35, 0, -e * 6), (.8, -35, 0, -e * 6), (1, 0, 0, 0)]}
    m.anim('slam', 1.3, False, arm_l=both(-1), arm_r=both(1), torso={'rotation': [(0, 0, 0, 0), (.4, -16, 0, 0), (.62, 34, 0, 0), (.8, 30, 0, 0), (1, 0, 0, 0)]}, root={'position': [(0, 0, 0, 0), (.4, 0, 2, 0), (.62, 0, -2, 0), (1, 0, 0, 0)]})
    cast = lambda e: {'rotation': [(0, 0, 0, 0), (.25, -110, 0, e * 40), (.5, -125, 0, e * 30), (.75, -110, 0, e * 40), (1, 0, 0, 0)]}
    m.anim('cast', 1.6, False, arm_l=cast(-1), arm_r=cast(1), head={'rotation': [(0, 0, 0, 0), (.25, -18, 0, 0), (.75, -18, 0, 0), (1, 0, 0, 0)]}, root={'position': [(0, 0, 0, 0), (.4, 0, 3 if float_ else 0, 0), (1, 0, 0, 0)]})
    m.anim('roar', 1.6, False, torso={'rotation': [(0, 0, 0, 0), (.2, 22, 0, 0), (.4, -16, 0, 0), (.8, -14, 0, 0), (1, 0, 0, 0)]}, head={'rotation': [(0, 0, 0, 0), (.2, 14, 0, 0), (.4, -30, 6, 0), (.6, -30, -6, 0), (.8, -28, 0, 0), (1, 0, 0, 0)]},
           arm_l={'rotation': [(0, 0, 0, 0), (.4, 12, 0, -62), (.8, 10, 0, -58), (1, 0, 0, 0)]}, arm_r={'rotation': [(0, 0, 0, 0), (.4, 12, 0, 62), (.8, 10, 0, 58), (1, 0, 0, 0)]}, jaw={'rotation': [(0, 0, 0, 0), (.4, 32, 0, 0), (.8, 28, 0, 0), (1, 0, 0, 0)]},
           wing_l={'rotation': [(0, 0, 0, 0), (.4, 0, 30, -25), (.8, 0, 30, -25), (1, 0, 0, 0)]}, wing_r={'rotation': [(0, 0, 0, 0), (.4, 0, -30, 25), (.8, 0, -30, 25), (1, 0, 0, 0)]})
    m.anim('sweep', .9, False, torso={'rotation': [(0, 0, 0, 0), (.3, 0, 50, 0), (.55, 6, -60, 0), (1, 0, 0, 0)]}, arm_r={'rotation': [(0, 0, 0, 0), (.3, -80, 40, 30), (.55, -80, -40, 20), (1, 0, 0, 0)]}, arm_l={'rotation': [(0, 0, 0, 0), (.3, -40, 0, -20), (1, 0, 0, 0)]})
    m.anim('rise', 2.4, False, root={'position': [(0, 0, -44, 0), (.1, 0, -44, 0), (.75, 0, 0, 0), (1, 0, 0, 0)]}, arm_l=cast(-1), arm_r=cast(1))


def dots(col, *pts):
    return {p: col for p in pts}


def eyes(w, y, gap, col, size=(2, 1), brow=None):
    """Two eyes on a face `w` wide."""
    out = {}
    for e in (0, 1):
        x0 = (w // 2 - gap // 2 - size[0]) if e == 0 else (w // 2 + (gap + 1) // 2)
        for i in range(size[0]):
            for j in range(size[1]):
                out[(x0 + i, y + j)] = col
            if brow:
                out[(x0 + i, y - 1)] = brow
    return out


# ================================================================ the bosses
def stonewarden():
    m = Model('stonewarden')
    glow = FLAME[4]
    hip, top, _ = biped(m, (8, 14, 8), (20, 16, 12), (8, 24, 9), (0, 0, 0), STONE, kinds=('stone',) * 4, gap=2)
    m.box('torso', -7, hip - 3, -5, 14, 4, 10, STONE, 'stone'); m.box('torso', -11, top - 7, -7, 22, 9, 14, STONE, 'stone', marks={'front': {**dots(FLAME[2], (9, 5), (12, 5), (8, 6), (13, 6)), **dots(glow, (10, 5), (11, 5), (9, 6), (12, 6), (10, 7), (11, 7))}})
    m.box('torso', -3, hip + 4, -7, 6, 6, 1, FLAME, 'glow'); m.box('torso', -4, hip + 3, -6.6, 8, 8, 1, STONE, 'plate')
    m.box('torso', -11.5, top + 1.5, -6, 8, 2, 12, MOSS, 'fur'); m.box('torso', 2, top + 1.6, -4, 9, 1, 9, MOSS, 'fur')
    m.box('head', -5, top + 1, -9, 10, 10, 9, STONE, 'stone', marks={'front': {**eyes(10, 4, 2, glow, (2, 1), STONE[0]), **dots(STONE[0], (2, 8), (3, 8), (4, 8), (5, 8), (6, 8), (7, 8))}})
    m.box('head', -6, top + 8, -10, 12, 4, 11, STONE, 'plate'); m.box('head', -1, top + 3, -10.4, 2, 4, 2, STONE, 'stone')
    for x, h in ((-5, 5), (-1, 7), (3, 4)):
        m.box('head', x, top + 12, -5, 2, h, 2, STONE, 'stone')
    m.both('arm_l', 'arm_r', 10, top - 7, -6, 10, 9, 11, STONE, 'stone'); m.both('arm_l', 'arm_r', 11, top + 2, -4, 7, 1, 7, MOSS, 'fur')
    m.both('fore_l', 'fore_r', 9, top - 25, -6, 10, 10, 11, STONE, 'stone', marks={'front': dots(glow, (2, 2), (3, 3), (4, 2), (5, 3), (6, 2)), 'back': dots(glow, (2, 2), (3, 3), (4, 2))})
    m.both('shin_l', 'shin_r', 0.5, 0, -5.5, 9, 4, 11, STONE, 'stone')
    moves(m, 22, heavy=1.5, twohand=True)


def robe(m, r, w, top, d, flare=4, kind='cloth', bone='root', y0=1):
    """A skirt that widens to the ground, in place of legs."""
    h = top - y0
    n = 3
    for k in range(n):
        a = h * k // n
        b = h * (k + 1) // n
        g = flare * k // (n - 1)
        m.box(bone, -w / 2 - g / 2 * 1, top - b, -d / 2 - g / 2, w + g, b - a, d + g, r, kind)


def watcher():
    m = Model('watcher')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 16, 0), 'root'); m.bone('head', (0, 34, 0), 'torso')
    robe(m, VOID, 10, 20, 7, 6, y0=3)
    for i, x in enumerate((-7, -3, 2, 6)):  # rags
        m.box('root', x, 0 + i % 2, -4 + 2 * (i % 2), 2, 4, 1, VOID, 'cloth')
    m.box('torso', -7, 19, -4, 14, 14, 8, VOID, 'cloth', marks={'front': {(x, y): VIOLET[3] for x, y in ((6, 3), (7, 3), (6, 5), (7, 5), (6, 7), (7, 7), (5, 4), (8, 4), (5, 6), (8, 6))}})
    m.box('torso', -9, 29, -5, 18, 5, 10, VOID, 'plate'); m.box('torso', -3, 32, -3, 6, 3, 5, VOID)
    # the head: a ring round one eye
    m.box('head', -6, 35, -5, 12, 12, 8, VOID, 'plate'); m.box('head', -4, 37, -6, 8, 8, 1, BONE, 'glow')
    m.box('head', -2, 38, -6.6, 4, 6, 1, VIOLET, 'glow', marks={'front': dots(VOID[0], (1, 1), (2, 1), (1, 2), (2, 2), (1, 3), (2, 3), (1, 4), (2, 4))})
    for x, y, w, h in ((-8, 46, 16, 2), (-1, 48, 2, 5), (-8, 48, 2, 3), (6, 48, 2, 3)):
        m.box('head', x, y, -3, w, h, 4, VOID, 'plate')
    m.bone('orbit', (0, 28, 0), 'root')
    for i in range(6):
        a = i / 6 * math.tau
        x, z = math.cos(a) * 15, math.sin(a) * 15
        m.box('orbit', round(x) - 1, 26 + (i % 2) * 5, round(z) - 1, 3, 4, 3, VIOLET if i % 2 else VOID, 'crystal')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * 9, 31, 0), 'torso'); m.bone('fore_' + s, (e * 9, 22, 0), 'arm_' + s)
    m.both('arm_l', 'arm_r', 7, 21, -2, 4, 11, 4, VOID, 'cloth'); m.both('fore_l', 'fore_r', 6.5, 15, -3, 5, 7, 6, VOID, 'cloth')
    for k in (0, 2, 4):
        m.both('fore_l', 'fore_r', 6.5 + k, 9, -1, 1, 6, 1, VIOLET, 'crystal')
    moves(m, float_=True, heavy=1.2)


def devourer():
    """A lion of sandstone with the sun for a mane."""
    m = Model('devourer')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 20, 0), 'root')
    m.box('torso', -8, 14, -10, 16, 15, 24, SAND, 'stone', marks={'left': {(x, y): GOLD[4] for x, y in ((4, 5), (5, 4), (6, 5), (10, 5), (11, 4), (12, 5), (16, 5), (17, 4), (18, 5))}, 'right': {(x, y): GOLD[4] for x, y in ((4, 5), (5, 4), (6, 5), (10, 5), (11, 4), (12, 5), (16, 5), (17, 4), (18, 5))}})
    m.box('torso', -9, 15, -13, 18, 16, 10, SAND, 'stone'); m.box('torso', -6, 29, -8, 12, 2, 20, GOLD, 'plate')
    m.bone('head', (0, 27, -12), 'torso')
    m.box('head', -6, 22, -22, 12, 12, 10, SAND, 'stone', marks={'front': {**eyes(12, 4, 4, FLAME[5], (2, 1), SAND[0])}})
    m.box('head', -4, 22, -27, 8, 6, 6, SAND, 'flat', marks={'front': dots(SAND[0], (3, 1), (4, 1), (2, 1), (5, 1), (3, 2), (4, 2))}); m.bone('jaw', (0, 22, -20), 'head'); m.box('jaw', -4, 19, -26, 8, 3, 8, SAND, 'flat', marks={'up': dots(FLAME[3], *[(x, y) for x in range(2, 6) for y in range(1, 6)])})
    for e in (-1, 1):
        m.box('head', -3.5 if e < 0 else 2.5, 20.5, -26.5, 1, 2, 1, BONE)
        m.box('head', e * 5 - 1.5, 33, -17, 3, 4, 2, SAND)
    m.bone('halo', (0, 28, -14), 'head')  # rays of the mane
    for i in range(12):
        b = m.bone(f'ray{i}', (0, 28, -13), 'halo', (0, 0, i * 30))
        m.box(b, -2, 35, -14, 4, 8 if i % 2 == 0 else 5, 2, FLAME if i % 2 == 0 else GOLD, 'glow' if i % 2 == 0 else 'plate')
    m.box('halo', -9, 19, -13, 18, 18, 3, GOLD, 'plate')
    for n, x, z in (('leg_l', 5, -9), ('leg_r', -5, -9), ('hind_l', 5, 9), ('hind_r', -5, 9)):
        m.bone(n, (x, 17, z), 'root')
        m.box(n, x - 3, 0, z - 3, 6, 17, 6, SAND, 'stone'); m.box(n, x - 3.5, 0, z - 5, 7, 4, 9, SAND, 'flat', marks={'front': dots(GOLD[4], (1, 3), (3, 3), (5, 3))}); m.box(n, x - 3.5, 9, z - 3.5, 7, 2, 7, GOLD, 'plate')
    m.bone('tail', (0, 26, 14), 'torso', (-30, 0, 0)); m.box('tail', -1.5, 24.5, 14, 3, 3, 16, SAND); m.box('tail', -3, 23, 29, 6, 6, 6, FLAME, 'glow')
    w = lambda s: {'rotation': [(0, s, 0, 0), (.5, -s, 0, 0), (1, s, 0, 0)]}
    m.anim('idle', 3.0, True, torso={'position': [(0, 0, 0, 0), (.5, 0, .5, 0), (1, 0, 0, 0)]}, tail={'rotation': [(0, 0, -14, 0), (.5, 0, 14, 0), (1, 0, -14, 0)]}, head={'rotation': [(0, 0, 0, 0), (.5, 3, 5, 0), (1, 0, 0, 0)]}, halo={'rotation': [(0, 0, 0, 0), (1, 0, 0, 30)]})
    m.anim('walk', .8, True, leg_l=w(28), leg_r=w(-28), hind_l=w(-28), hind_r=w(28), torso={'position': [(0, 0, 0, 0), (.25, 0, 1, 0), (.5, 0, 0, 0), (.75, 0, 1, 0), (1, 0, 0, 0)]}, tail={'rotation': [(0, 0, -20, 0), (.5, 0, 20, 0), (1, 0, -20, 0)]})
    m.anim('attack', .5, False, head={'rotation': [(0, 0, 0, 0), (.3, -25, 0, 0), (.55, 25, 0, 0), (1, 0, 0, 0)], 'position': [(0, 0, 0, 0), (.55, 0, -2, -5), (1, 0, 0, 0)]}, jaw={'rotation': [(0, 0, 0, 0), (.3, 35, 0, 0), (.6, 0, 0, 0), (1, 0, 0, 0)]})
    m.anim('hurt', .3, False, torso={'rotation': [(0, 0, 0, 0), (.3, -5, 0, 3), (1, 0, 0, 0)]})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (1, 0, 0, 85)], 'position': [(0, 0, 0, 0), (1, 0, 6, 0)]}, head={'rotation': [(0, 0, 0, 0), (1, 20, 0, 0)]})
    rear = [(0, 0, 0, 0), (.35, -38, 0, 0), (.5, -38, 0, 0), (.62, 6, 0, 0), (.8, 4, 0, 0), (1, 0, 0, 0)]
    m.anim('slam', 1.3, False, torso={'rotation': rear}, leg_l={'rotation': [(0, 0, 0, 0), (.4, -70, 0, 0), (.62, 0, 0, 0), (1, 0, 0, 0)], 'position': [(0, 0, 0, 0), (.4, 0, 14, 4), (.62, 0, 0, 0), (1, 0, 0, 0)]}, leg_r={'rotation': [(0, 0, 0, 0), (.4, -70, 0, 0), (.62, 0, 0, 0), (1, 0, 0, 0)], 'position': [(0, 0, 0, 0), (.4, 0, 14, 4), (.62, 0, 0, 0), (1, 0, 0, 0)]})
    m.anim('roar', 1.6, False, head={'rotation': [(0, 0, 0, 0), (.2, 14, 0, 0), (.4, -32, 6, 0), (.6, -32, -6, 0), (.8, -28, 0, 0), (1, 0, 0, 0)]}, jaw={'rotation': [(0, 0, 0, 0), (.4, 38, 0, 0), (.8, 34, 0, 0), (1, 0, 0, 0)]}, halo={'rotation': [(0, 0, 0, 0), (1, 0, 0, 180)]})
    m.anims['cast'] = m.anims['roar']; m.anims['sweep'] = m.anims['attack']
    m.anim('rise', 2.4, False, root={'position': [(0, 0, -40, 0), (.1, 0, -40, 0), (.75, 0, 0, 0), (1, 0, 0, 0)]})


def winterqueen():
    m = Model('winterqueen')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 20, 0), 'root'); m.bone('head', (0, 34, 0), 'torso')
    robe(m, SNOW, 8, 20, 6, 10, y0=0)
    for i in range(8):  # icicles round the hem
        a = i / 8 * math.tau
        m.box('root', round(math.cos(a) * 9) - 1, 0, round(math.sin(a) * 8) - 1, 2, 4 + i % 3, 2, ICE, 'crystal')
    m.box('torso', -4, 20, -3, 8, 13, 6, ICE, 'plate', marks={'front': {(x, y): SNOW[5] for x, y in ((3, 2), (4, 2), (2, 1), (5, 1), (3, 4), (4, 4), (3, 6), (4, 6))}}); m.box('torso', -6, 30, -4, 12, 3, 8, SNOW, 'fur')
    m.box('head', -4, 34, -4, 8, 8, 8, PALE, 'flat', marks={'front': {**eyes(8, 4, 2, STORM[3], (2, 1), NIGHT[1]), (3, 6): NIGHT[2], (4, 6): NIGHT[2]}}); m.box('head', -4.5, 33, -1, 9, 10, 6, NIGHT, 'cloth'); m.box('head', -4, 20, 3, 8, 14, 2, NIGHT, 'cloth')
    for i, (x, h) in enumerate(((-5, 6), (-3, 9), (-1, 13), (1, 9), (3, 6))):
        m.box('head', x, 41, -4, 2, h, 2, ICE, 'crystal')
    m.box('head', -5, 40, -5, 10, 2, 10, ICE, 'crystal')
    m.bone('cape', (0, 32, 3), 'torso', (6, 0, 0)); m.box('cape', -8, 4, 3, 16, 28, 1, CLOTH_BLUE, 'cloth', marks={'back': {(x, y): ICE[4] for x in range(16) for y in range(28) if (x - 8) ** 2 + (y - 10) ** 2 in (16, 17, 9, 4, 25) or x == 8 and 4 < y < 17}})
    for i, x in enumerate((-8, -5, 5, 8)):
        b = m.bone(f'spike{i}', (x, 30, 3), 'torso', (-20, 0, -x * 5)); m.box(b, x - 1, 30, 3, 2, 12 + 3 * (abs(x) < 6), 2, ICE, 'crystal')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * 6, 31, 0), 'torso'); m.bone('fore_' + s, (e * 6, 25, 0), 'arm_' + s)
    m.both('arm_l', 'arm_r', 4, 24, -2, 4, 8, 4, SNOW, 'cloth'); m.both('fore_l', 'fore_r', 4, 17, -2, 4, 7, 4, ICE, 'flat')
    m.box('fore_r', -7, 17, -12, 2, 2, 22, ICE, 'crystal'); m.box('fore_r', -8, 16, -17, 4, 4, 5, ICE, 'crystal'); m.box('fore_r', -7, 17, -23, 2, 2, 6, SNOW, 'crystal')
    moves(m, float_=True, heavy=1.1)


def rootmother():
    m = Model('rootmother')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 14, 0), 'root', (8, 0, 0)); m.bone('head', (0, 34, 0), 'torso', (-8, 0, 0))
    for i in range(8):  # a skirt of roots to walk on
        a = i / 8 * math.tau + .3
        x, z = math.cos(a), math.sin(a)
        n = 'leg_l' if i in (0, 3, 6) else 'leg_r' if i in (1, 4, 7) else f'root{i}'
        if n not in m.bones:
            m.bone(n, (0, 14, 0), 'root')
        b = m.bone(f'rt{i}', (x * 4, 14, z * 4), n, (z * -38, 0, x * -38 * -1 * -1))
        m.box(b, x * 4 - 2, 2, z * 4 - 2, 4, 13, 4, BARK, 'bark')
        m.box(n, round(x * 13) - 2, 0, round(z * 13) - 2, 4, 5, 4, BARK, 'bark')
    m.box('torso', -8, 12, -6, 16, 14, 12, BARK, 'bark', marks={'front': {(x, y): BLOOM[4] for x, y in ((7, 5), (8, 5), (6, 6), (9, 6), (7, 7), (8, 7))}}); m.box('torso', -10, 24, -7, 20, 10, 14, BARK, 'bark'); m.box('torso', -9, 33, -6, 18, 2, 12, MOSS, 'fur'); m.box('torso', -3, 15, -7, 6, 7, 1, BLOOM, 'glow')
    m.box('head', -5, 34, -8, 10, 11, 9, BARK, 'bark', marks={'front': {**eyes(10, 5, 4, BLOOM[5], (2, 2), BARK[0]), **{(x, 9): BARK[0] for x in range(2, 8)}, (3, 8): BARK[0], (6, 8): BARK[0]}}); m.box('head', -2, 38, -10, 4, 4, 3, BARK, 'bark')
    m.box('head', -8, 45, -8, 16, 4, 12, LEAF, 'fur'); m.box('head', -5, 48, -6, 10, 4, 8, LEAF, 'fur')
    for x, y, z in ((-7, 49, -7), (4, 49, -9), (-2, 52, -4), (6, 47, 1)):
        m.box('head', x, y, z, 3, 2, 3, BLOOM, 'glow')
    for e in (-1, 1):  # antlers of wood
        b = m.bone('antler_' + ('l' if e > 0 else 'r'), (e * 5, 46, -3), 'head', (0, 0, -e * 35)); m.box(b, e * 5 - 1, 46, -4, 2, 14, 2, BARK, 'bark'); m.box(b, e * 5 - (0 if e > 0 else 5) + (1 if e > 0 else -1), 52, -4, 5, 2, 2, BARK, 'bark')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * 12, 32, 0), 'torso'); m.bone('fore_' + s, (e * 12, 20, 0), 'arm_' + s)
    m.both('arm_l', 'arm_r', 9, 18, -3, 6, 16, 6, BARK, 'bark'); m.both('arm_l', 'arm_r', 8, 32, -4, 9, 3, 8, MOSS, 'fur'); m.both('fore_l', 'fore_r', 8, 4, -4, 8, 15, 8, BARK, 'bark'); m.both('fore_l', 'fore_r', 8, 10, -4.5, 8, 2, 9, LEAF, 'fur')
    for k in (0, 3, 6):
        m.both('fore_l', 'fore_r', 8 + k, -1, -4, 2, 6, 2, BARK, 'bark')
    moves(m, 14, heavy=1.4, twohand=True)


def regent():
    m = Model('regent')
    hip, top, _ = biped(m, (5, 16, 5), (12, 14, 7), (4, 15, 5), (8, 8, 8), STEEL, kinds=('plate',) * 4, gap=1)
    m.box('torso', -7, top - 7, -5, 14, 7, 10, STEEL, 'plate', marks={'front': {(x, y): STORM[5] for x, y in ((8, 0), (7, 1), (7, 2), (6, 3), (7, 3), (8, 3), (7, 4), (6, 5), (6, 6))}}); m.box('torso', -6.5, hip - 1, -4, 13, 3, 8, GOLD, 'plate')
    m.box('torso', -3, hip - 11, -4, 6, 11, 1, CLOTH_BLUE, 'cloth'); m.box('torso', -5, hip - 10, 3, 10, 10, 1, CLOTH_BLUE, 'cloth')
    m.box('head', -5, top, -5, 10, 9, 10, STEEL, 'plate', marks={'front': {**{(x, 4): STORM[5] for x in range(2, 8)}, **{(x, 3): STEEL[0] for x in range(1, 9)}, **{(x, 5): STEEL[0] for x in range(1, 9)}, (4, 6): STEEL[0], (5, 6): STEEL[0], (4, 7): STEEL[0], (5, 7): STEEL[0]}})
    m.box('head', -1, top + 9, -5, 2, 4, 11, CLOTH_BLUE, 'fur'); m.box('head', -6, top + 6, -6, 12, 2, 12, GOLD, 'plate')
    for e in (-1, 1):
        b = m.bone('plume_' + ('l' if e > 0 else 'r'), (e * 5, top + 6, 0), 'head', (0, 0, -e * 25)); m.box(b, e * 5 + (0 if e > 0 else -2), top + 6, -1, 2, 9, 4, CLOUD, 'fur')
        w = m.bone('wing_' + ('l' if e > 0 else 'r'), (e * 3, top - 3, 4), 'torso', (0, e * 25, 0))
        for k, (l, h) in enumerate(((10, 6), (16, 5), (20, 5), (18, 4), (13, 4))):
            m.box(w, 3 if e > 0 else -3 - l, top + 3 - k * 5, 4 + k * .2, l, h, 2, CLOUD if k else GOLD, 'fur' if k else 'plate')
        m.box(w, 3 if e > 0 else -25, top + 2, 4, 22, 2, 2, GOLD, 'plate')
    m.both('arm_l', 'arm_r', 5.5, top - 5, -4, 7, 6, 8, GOLD, 'plate')
    m.box('fore_r', -9, top - 15, -18, 2, 2, 34, STEEL, 'plate'); m.box('fore_r', -10, top - 16, -24, 4, 4, 7, STORM, 'crystal'); m.box('fore_r', -9, top - 15, -31, 2, 2, 8, STORM, 'glow'); m.box('fore_r', -12, top - 15, -19, 8, 2, 2, GOLD, 'plate')
    moves(m, 28, heavy=1.1)


def king_below():
    m = Model('king_below')
    hip, top, _ = biped(m, (7, 9, 8), (18, 17, 13), (7, 18, 8), (10, 10, 9), SKIN, DEEP, DEEP, DEEP, ('plate', 'plate', 'plate', 'plate'), gap=2)
    m.box('torso', -10, top - 7, -8, 20, 8, 16, DEEP, 'plate', marks={'front': {(x, y): GOLD[4] for x in range(20) for y in (0, 7)}}); m.box('torso', -9.5, hip, -7, 19, 3, 14, GOLD, 'plate', marks={'front': {(x, y): CLOTH_RED[4] for x in (8, 9, 10) for y in (0, 1, 2)}})
    m.box('head', -4, top - 7, -8, 8, 10, 4, BEARD, 'cloth'); m.box('head', -5, top - 1, -6, 10, 5, 3, BEARD, 'cloth'); m.box('head', -3, top - 12, -7.5, 2, 6, 2, BEARD, 'cloth'); m.box('head', 1, top - 12, -7.5, 2, 6, 2, BEARD, 'cloth'); m.box('head', -3, top - 9, -8, 2, 1, 3, GOLD); m.box('head', 1, top - 9, -8, 2, 1, 3, GOLD)
    m.box('head', -1.5, top + 3, -6.5, 3, 3, 2, SKIN); m.box('head', -4, top + 5, -5, 8, 1, 1, SKIN, 'flat', marks={'front': {(1, 0): GOLD[5], (2, 0): GOLD[5], (5, 0): GOLD[5], (6, 0): GOLD[5]}}); m.box('head', -4, top + 6, -5.5, 8, 1, 1, BEARD); m.box('head', -5.5, top, -1, 11, 10, 6, BEARD, 'cloth')
    m.box('head', -6, top + 8, -5.5, 12, 3, 11, GOLD, 'plate', marks={'front': {(5, 1): CLOTH_RED[4], (6, 1): CLOTH_RED[4], (2, 1): STORM[4], (9, 1): STORM[4]}})
    for x, z in ((-6, -5.5), (-1, -5.5), (4, -5.5), (-6, 3.5), (4, 3.5), (-1, 3.5)):
        m.box('head', x, top + 11, z, 2, 4 + (x == -1), 2, GOLD, 'plate')
    m.bone('cape', (0, top - 1, 8), 'torso', (5, 0, 0)); m.box('cape', -9, 1, 8, 18, top - 2, 1, CLOTH_RED, 'cloth', marks={'back': {(x, y): GOLD[3] for x in range(18) for y in range(23) if x in (0, 17) or y == 22}}); m.box('torso', -11, top - 1, -7, 22, 3, 15, GREY, 'fur')
    m.both('arm_l', 'arm_r', 8, top - 6, -5.5, 10, 8, 11, GOLD, 'plate'); m.both('fore_l', 'fore_r', 8.5, top - 19, -4.5, 8, 5, 9, GOLD, 'plate')
    m.box('fore_r', -14, top - 18, -24, 3, 3, 34, WOOD, 'bark'); m.box('fore_r', -19, top - 22, -31, 13, 11, 9, DEEP, 'plate', marks={'all': {(x, y): GOLD[4] for x in range(13) for y in (2, 8)}}); m.box('fore_r', -17, top - 20, -32, 9, 7, 1, GOLD, 'plate')
    m.both('shin_l', 'shin_r', 0.5, 0, -6, 8, 4, 11, GOLD, 'plate')
    moves(m, 24, heavy=1.3, twohand=False)


def choirmaster():
    m = Model('choirmaster')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 18, 0), 'root'); m.bone('head', (0, 34, 0), 'torso')
    robe(m, CLOTH_GREEN, 10, 18, 8, 6, y0=4)
    for i in range(8):  # arms of a squid under the robe
        a = i / 8 * math.tau
        x, z = math.cos(a) * 6, math.sin(a) * 5
        n = 'leg_l' if i % 2 else 'leg_r'
        if n not in m.bones:
            m.bone(n, (0, 10, 0), 'root')
        m.box(n, round(x) - 1, 0, round(z) - 1, 3, 6, 3, SEA, 'flat', marks={'front': dots(CORAL[4], (1, 1), (1, 3), (1, 5))}); m.box(n, round(x * 1.5) - 1, 0, round(z * 1.5) - 1, 3, 2, 3, SEA)
    m.box('torso', -7, 18, -4, 14, 15, 8, CLOTH_GREEN, 'cloth'); m.box('torso', -2, 8, -7, 4, 25, 1, GOLD, 'cloth', marks={'front': {(x, y): SEA[5] for y in range(2, 25, 5) for x in (1, 2)}}); m.box('torso', -9, 29, -6, 18, 5, 12, CORAL, 'fur'); m.box('torso', -8, 33, -5, 16, 2, 10, SEA, 'fur')
    m.box('head', -5, 34, -5, 10, 9, 9, SEA, 'flat', marks={'front': {**eyes(10, 3, 4, GOLD[5], (2, 2), SEA[0])}})
    for i, (x, h) in enumerate(((-5, 7), (-3, 10), (-1, 8), (1, 11), (3, 7))):
        m.box('head', x, 38 - h, -7 + i % 2, 2, h, 2, SEA, 'flat', marks={'front': dots(CORAL[4], (0, h - 2), (1, h - 5))})
    m.box('head', -5, 43, -4, 10, 9, 7, CLOTH_GREEN, 'cloth', marks={'front': {(x, y): GOLD[4] for x in range(10) for y in range(9) if x in (4, 5) or y in (4, 8)}}); m.box('head', -3, 52, -3, 6, 4, 5, CLOTH_GREEN, 'cloth'); m.box('head', -1, 56, -1, 2, 2, 2, GOLD, 'glow')
    for e in (-1, 1):
        b = m.bone('fin_' + ('l' if e > 0 else 'r'), (e * 5, 39, 0), 'head', (0, 0, -e * 20)); m.box(b, e * 5 + (0 if e > 0 else -6), 36, 0, 6, 8, 1, CORAL, 'fur')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * 9, 31, 0), 'torso'); m.bone('fore_' + s, (e * 9, 23, 0), 'arm_' + s)
    m.both('arm_l', 'arm_r', 7, 22, -3, 5, 11, 6, CLOTH_GREEN, 'cloth'); m.both('fore_l', 'fore_r', 6, 15, -4, 7, 8, 8, CLOTH_GREEN, 'cloth'); m.both('fore_l', 'fore_r', 8, 11, -2, 3, 5, 4, SEA)
    m.box('fore_r', -11, 12, -22, 2, 2, 34, GOLD, 'plate'); m.box('fore_r', -14, 12, -24, 8, 2, 2, GOLD, 'plate')
    for x in (-14, -11, -8):
        m.box('fore_r', x, 12, -31, 2, 2, 8, SEA, 'crystal')
    moves(m, 12, float_=False, heavy=1.2)


def undefeated():
    m = Model('undefeated')
    hip, top, _ = biped(m, (6, 14, 6), (14, 14, 8), (6, 16, 6), (8, 8, 8), SKIN, SKIN, SKIN, SKIN, ('flat',) * 4, gap=1)
    m.box('torso', -7.5, hip - 1, -4.5, 15, 4, 9, COPPER, 'plate')
    for x in range(-7, 7, 3):  # a skirt of leather straps
        m.box('torso', x, hip - 7, -4.6, 2, 7, 1, RUST, 'cloth'); m.box('torso', x, hip - 7, 3.6, 2, 7, 1, RUST, 'cloth')
    m.box('torso', -7, top - 9, -5, 14, 3, 1, RUST); m.bone('strap', (0, top - 7, 0), 'torso', (0, 0, 35)); m.box('strap', -9, top - 8, -4.7, 18, 3, 1, RUST, 'plate'); m.box('torso', -2, top - 9, -5.6, 4, 4, 1, GOLD, 'glow')
    m.box('head', -5, top, -5, 10, 10, 10, COPPER, 'plate', marks={'front': {**{(x, y): CLOTH_BLACK[0] for x in (1, 2, 3, 6, 7, 8) for y in (4, 5)}, (2, 5): FLAME[4], (7, 5): FLAME[4], **{(x, y): COPPER[0] for x in (3, 6) for y in (7, 8, 9)}, (4, 8): COPPER[0], (5, 8): COPPER[0]}})
    m.box('head', -6.5, top + 6, -6.5, 13, 1, 13, COPPER, 'plate'); m.box('head', -1, top + 10, -6, 2, 5, 14, CLOTH_RED, 'fur'); m.box('head', -1, top + 2, 5, 2, 9, 3, CLOTH_RED, 'fur')
    m.box('arm_l', 6, top - 6, -4.5, 9, 8, 9, COPPER, 'plate'); m.box('arm_l', 7, top + 1, -3, 5, 3, 6, COPPER, 'plate'); m.both('fore_l', 'fore_r', 6.5, top - 15, -3.5, 7, 5, 7, COPPER, 'plate'); m.both('shin_l', 'shin_r', 0, 1, -3.5, 7, 6, 7, COPPER, 'plate')
    m.box('fore_l', 13, top - 21, -8, 2, 16, 16, COPPER, 'plate', marks={'left': {(x, y): GOLD[5] if (x - 8) ** 2 + (y - 8) ** 2 < 9 else CLOTH_RED[3] for x in range(16) for y in range(16) if (x - 7.5) ** 2 + (y - 7.5) ** 2 < 30}}); m.box('fore_l', 15, top - 15, -2, 1, 4, 4, GOLD, 'glow')
    m.box('fore_r', -11, top - 16, -8, 2, 2, 9, WOOD); m.box('fore_r', -13, top - 16.5, -9, 6, 3, 2, GOLD, 'plate'); m.box('fore_r', -11.5, top - 16, -29, 3, 2, 20, STEEL, 'crystal'); m.box('fore_r', -11, top - 16, -32, 2, 2, 3, STEEL, 'crystal')
    m.bone('cape', (0, top - 1, 4), 'torso', (5, 0, 0)); m.box('cape', -7, 6, 4, 14, top - 7, 1, CLOTH_RED, 'cloth')
    moves(m, 32, heavy=.95)


# ================================================================ the champions
def human(name, skin, shirt, trousers, face, sleeve=None, kinds=('cloth', 'cloth', 'flat', 'cloth'), swing=30, **k):
    m = Model(name)
    hip, top, _ = biped(m, (4, 12, 4), (8, 12, 4), (4, 12, 4), (8, 8, 8), skin, shirt, trousers, sleeve, kinds, **k)
    m.cubes[-1]['marks'] = {'front': face}
    return m, hip, top


def baron():
    m, hip, top = human('baron', DEEP, STEEL, STEEL, eyes(8, 4, 2, STORM[5]), kinds=('plate',) * 4)
    m.box('head', -5, top - .5, -5, 10, 9, 10, STEEL, 'plate', marks={'front': {**{(x, y): DEEP[0] for x in range(2, 8) for y in (4, 5)}, (3, 4): STORM[5], (6, 4): STORM[5], **{(4, y): DEEP[0] for y in range(6, 9)}, **{(5, y): DEEP[0] for y in range(6, 9)}}}); m.box('head', -5.5, top + 7, -5.5, 11, 2, 11, GOLD, 'plate')
    for x in (-5, -1, 3):
        m.box('head', x, top + 9, -5.5, 2, 3, 2, GOLD, 'plate'); m.box('head', x, top + 9, 3.5, 2, 3, 2, GOLD, 'plate')
    m.box('torso', -4.5, hip, -3, 9, 12, 6, CLOTH_RED, 'cloth', marks={'front': {(x, y): GOLD[4] for x, y in ((4, 2), (3, 3), (4, 3), (5, 3), (4, 4), (4, 5), (4, 6), (3, 6), (5, 6))}}); m.both('arm_l', 'arm_r', 3, top - 4, -3.5, 7, 5, 7, STEEL, 'plate')
    m.bone('cape', (0, top, 3), 'torso', (6, 0, 0)); m.box('cape', -6, 2, 3, 12, 21, 1, CLOTH_RED, 'cloth'); m.box('torso', -6, top - 1, -3, 12, 2, 7, GREY, 'fur')
    m.box('fore_r', -7, top - 12, -7, 2, 2, 9, WOOD); m.box('fore_r', -10, top - 12.5, -9, 8, 3, 2, GOLD, 'plate'); m.box('fore_r', -7.5, top - 12, -28, 3, 2, 19, STEEL, 'crystal')
    moves(m)


def arcanist():
    m, hip, top = human('arcanist', SKIN, CLOTH_BLUE, CLOTH_BLUE, {**eyes(8, 3, 2, VIOLET[4], (2, 1), GREY[4]), (3, 6): SKIN[0], (4, 6): SKIN[0]})
    robe(m, CLOTH_BLUE, 8, hip + 2, 5, 4, y0=0)
    m.box('torso', -4.5, hip, -2.6, 9, 12, 5, CLOTH_BLUE, 'cloth', marks={'front': {(4, y): GOLD[4] for y in range(12)}}); m.box('head', -3, top - 6, -5, 6, 9, 2, GREY, 'cloth'); m.box('head', -4.5, top - 1, 0, 9, 7, 5, GREY, 'cloth'); m.box('head', -1, top + 2, -5.5, 2, 3, 2, SKIN)
    m.box('head', -7, top + 6, -7, 14, 1, 14, CLOTH_BLUE, 'cloth'); m.box('head', -4, top + 7, -4, 8, 4, 8, CLOTH_BLUE, 'cloth', marks={'front': {(x, 3): GOLD[4] for x in range(8)}}); m.bone('tip', (0, top + 11, 0), 'head', (-14, 0, 10)); m.box('tip', -2.5, top + 10, -2.5, 5, 5, 5, CLOTH_BLUE, 'cloth'); m.box('tip', -1, top + 15, -1, 2, 4, 2, CLOTH_BLUE, 'cloth')
    m.both('fore_l', 'fore_r', 3, top - 11, -3, 6, 5, 6, CLOTH_BLUE, 'cloth')
    m.box('fore_r', -7, top - 12, -14, 2, 2, 24, WOOD, 'bark'); m.box('fore_r', -8, top - 13, -18, 4, 4, 4, VIOLET, 'glow')
    m.bone('orbit', (0, 20, 0), 'root')
    for i in range(3):
        a = i / 3 * math.tau
        m.box('orbit', round(math.cos(a) * 11) - 2, 20 + i * 2, round(math.sin(a) * 11) - 2, 4, 5, 2, CLOTH_RED if i % 2 else VIOLET, 'plate')
    moves(m, 10)


def chief():
    m, hip, top = human('chief', SKIN, RUST, CLOTH_BLACK, {**eyes(8, 3, 2, SNOW[5], (1, 1), BEARD[0]), (5, 3): CLOTH_BLACK[0], (6, 3): CLOTH_BLACK[0], (5, 2): CLOTH_BLACK[0], (6, 2): CLOTH_BLACK[0], (4, 2): CLOTH_BLACK[0], (7, 1): CLOTH_BLACK[0], (3, 6): SKIN[0], (4, 6): SKIN[0], (5, 6): SKIN[0]}, sleeve=SKIN)
    m.box('head', -4.5, top - 2, -4.6, 9, 4, 4, BEARD, 'cloth'); m.box('head', -4.5, top + 5, -4.5, 9, 4, 9, CLOTH_RED, 'cloth'); m.box('head', 2, top + 1, 3.5, 2, 6, 2, CLOTH_RED, 'cloth')
    m.box('torso', -5, hip + 5, -3, 10, 8, 6, BARK, 'fur'); m.box('torso', -4.5, hip, -2.6, 9, 3, 5, WOOD, 'plate', marks={'front': dots(GOLD[4], (4, 1), (4, 0), (3, 1), (5, 1))}); m.both('arm_l', 'arm_r', 3, top - 3, -3.5, 7, 5, 7, BARK, 'fur'); m.both('fore_l', 'fore_r', 3.5, top - 10, -2.5, 5, 4, 5, RUST, 'plate'); m.both('shin_l', 'shin_r', -.5, 0, -3, 5, 5, 6, RUST, 'cloth')
    m.box('fore_r', -7, top - 12, -14, 2, 2, 20, WOOD, 'bark'); m.box('fore_r', -7, top - 18, -14, 2, 13, 6, STEEL, 'crystal'); m.box('fore_r', -7, top - 16, -17, 2, 9, 3, STEEL, 'crystal')
    moves(m)


def gravekeeper():
    m, hip, top = human('gravekeeper', BONE, CLOTH_BLACK, CLOTH_BLACK, {**eyes(8, 3, 2, MOSS[5], (2, 2), BONE[0]), (3, 5): BONE[0], (4, 5): BONE[0], **{(x, 7): BONE[0] for x in (1, 3, 5)}}, stoop=12)
    robe(m, CLOTH_BLACK, 8, hip + 1, 5, 3, y0=1); m.box('torso', -4.5, hip, -2.6, 9, 12, 5, CLOTH_BLACK, 'cloth'); m.box('head', -5, top - 1, -4, 10, 10, 10, CLOTH_BLACK, 'cloth', marks={'front': {(x, y): (0, 0, 0, 0) for x in range(1, 9) for y in range(2, 9)}}); m.box('torso', -6, top - 2, -4, 12, 3, 8, CLOTH_BLACK, 'cloth')
    m.box('fore_r', -7, top - 12, -16, 2, 2, 26, WOOD, 'bark'); m.box('fore_r', -9, top - 12, -24, 6, 2, 9, STEEL, 'plate'); m.box('fore_l', 4, top - 18, -4, 5, 6, 5, STEEL, 'plate', marks={'all': dots(MOSS[5], (2, 2), (2, 3), (1, 3), (3, 3), (2, 4))}); m.box('fore_l', 6, top - 13, -2, 1, 2, 1, STEEL)
    moves(m, 16)


def captain():
    m, hip, top = human('captain', SEA, CLOTH_BLACK, CLOTH_BLACK, {**eyes(8, 3, 2, SNOW[5], (2, 1), SEA[0])})
    m.box('head', -4, top - 5, -5, 8, 6, 2, SEA, 'cloth'); m.box('head', -2, top - 9, -5, 2, 5, 2, SEA); m.box('head', 1, top - 8, -5, 2, 4, 2, SEA)
    m.box('head', -7, top + 6, -5, 14, 2, 10, CLOTH_BLACK, 'cloth', marks={'front': {(x, 0): GOLD[4] for x in range(14)}}); m.box('head', -5, top + 8, -5.5, 10, 4, 3, CLOTH_BLACK, 'cloth', marks={'front': {(4, 1): BONE[5], (5, 1): BONE[5], (4, 2): BONE[5], (5, 2): BONE[5], (3, 3): BONE[4], (6, 3): BONE[4], (3, 0): BONE[4], (6, 0): BONE[4]}}); m.box('head', -4, top + 8, -2, 8, 3, 6, CLOTH_BLACK, 'cloth')
    m.box('torso', -4.5, hip - 6, -3, 9, 18, 6, CLOTH_BLUE, 'cloth', marks={'front': {**{(x, y): BONE[4] for x in (3, 4, 5) for y in range(0, 11)}, **{(2, y): GOLD[4] for y in range(1, 17, 3)}, **{(6, y): GOLD[4] for y in range(1, 17, 3)}}}); m.both('arm_l', 'arm_r', 3.5, top - 3, -3, 6, 4, 6, GOLD, 'plate'); m.both('fore_l', 'fore_r', 3.5, top - 9, -2.5, 5, 3, 5, CLOTH_BLUE, 'plate')
    m.box('fore_r', -7, top - 12, -6, 2, 2, 7, WOOD); m.box('fore_r', -8, top - 14, -7, 4, 6, 1, GOLD, 'plate'); m.box('fore_r', -6.5, top - 12, -24, 1, 3, 17, STEEL, 'crystal'); m.box('fore_r', -6.5, top - 11, -28, 1, 3, 5, STEEL, 'crystal'); m.box('fore_l', 5, top - 16, -4, 2, 5, 2, STEEL, 'crystal'); m.box('fore_l', 5, top - 16, -6, 2, 2, 3, STEEL, 'crystal')
    moves(m)


def corsair():
    m, hip, top = human('corsair', SKIN, CLOTH_RED, WOOD, {(3, 6): SKIN[0], (4, 6): SKIN[0], (5, 6): SKIN[0]})
    m.box('head', -4.5, top + 3, -5, 9, 3, 2, WOOD, 'plate', marks={'front': {**dots(STORM[4], (1, 1), (2, 1), (6, 1), (7, 1)), (4, 1): WOOD[0]}}); m.box('head', -4.5, top + 4, -4.5, 9, 5, 9, WOOD, 'cloth'); m.box('head', -5.5, top, -3, 2, 6, 5, GREY, 'fur'); m.box('head', 3.5, top, -3, 2, 6, 5, GREY, 'fur')
    m.box('torso', -4.5, hip - 5, -2.8, 9, 17, 6, CLOTH_RED, 'cloth', marks={'front': {**{(4, y): GOLD[4] for y in range(1, 17, 2)}, **{(x, 11): WOOD[1] for x in range(9)}}}); m.box('torso', -4, top - 11, 3, 8, 10, 4, COPPER, 'plate'); m.box('torso', -3, top - 1, 4, 2, 4, 2, COPPER, 'plate'); m.box('torso', 1, top - 1, 4, 2, 6, 2, COPPER, 'plate')
    for e in (-1, 1):  # small folded wings of canvas
        w = m.bone('wing_' + ('l' if e > 0 else 'r'), (e * 4, top - 3, 5), 'torso', (0, e * 20, 0)); m.box(w, 4 if e > 0 else -16, top - 2, 5, 12, 1, 1, COPPER, 'plate'); m.box(w, 4 if e > 0 else -15, top - 10, 5, 11, 8, 1, SAND, 'cloth')
    m.both('arm_l', 'arm_r', 3.5, top - 3, -3, 6, 4, 6, COPPER, 'plate'); m.box('fore_r', -6.5, top - 12, -5, 2, 4, 4, WOOD); m.box('fore_r', -7, top - 10, -16, 3, 3, 12, COPPER, 'plate'); m.box('fore_r', -7.5, top - 10.5, -18, 4, 4, 2, GOLD, 'plate'); m.both('shin_l', 'shin_r', -.5, 0, -3, 5, 6, 6, CLOTH_BLACK, 'plate')
    moves(m)


def forgemaster():
    m = Model('forgemaster')
    hip, top, _ = biped(m, (6, 10, 6), (16, 14, 10), (6, 18, 7), (8, 8, 8), RUST, RUST, DEEP, RUST, ('flat', 'flat', 'flat', 'plate'), gap=2)
    m.cubes[-1]['marks'] = {'front': {**eyes(8, 3, 2, FLAME[5], (2, 1), DEEP[0])}}
    m.box('torso', -6, hip - 5, -6, 12, 15, 1, WOOD, 'cloth', marks={'front': dots(FLAME[3], (3, 4), (8, 7), (5, 10), (2, 12))}); m.box('torso', -8.5, hip, -5.5, 17, 3, 11, DEEP, 'plate'); m.box('head', -4.5, top - 4, -6, 9, 7, 3, DEEP, 'cloth'); m.box('head', -5, top + 5, -5, 10, 5, 10, DEEP, 'plate', marks={'front': {(x, 3): FLAME[4] for x in range(2, 8)}}); m.box('head', -2, top + 10, -2, 4, 4, 4, DEEP, 'plate'); m.box('head', -1, top + 14, -1, 2, 2, 2, FLAME, 'glow')
    m.box('torso', -5, top - 8, 5, 10, 11, 5, DEEP, 'plate', marks={'back': {(x, y): FLAME[4] for x in range(2, 8) for y in (4, 6, 8)}}); m.both('fore_l', 'fore_r', 7.5, top - 19, -4.5, 7, 8, 9, DEEP, 'plate', marks={'front': dots(FLAME[4], (2, 2), (3, 2), (4, 2))}); m.both('arm_l', 'arm_r', 7.5, top - 4, -4.5, 8, 6, 9, DEEP, 'plate')
    m.box('fore_r', -12, top - 17, -18, 2, 2, 26, WOOD, 'bark'); m.box('fore_r', -16, top - 20, -25, 10, 8, 8, DEEP, 'plate', marks={'front': {(x, y): FLAME[4] for x in range(1, 9) for y in range(1, 7)}})
    moves(m, 22, heavy=1.2)


def broodmother():
    m = Model('broodmother')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 9, 0), 'root')
    chitin = CLOTH_BLACK
    m.box('torso', -6, 6, -7, 12, 8, 12, chitin, 'fur'); m.bone('belly', (0, 11, 5), 'torso', (-12, 0, 0)); m.box('belly', -10, 4, 5, 20, 16, 20, chitin, 'fur', marks={'back': {(x, y): CORAL[3] for x, y in ((9, 4), (10, 4), (8, 5), (11, 5), (9, 7), (10, 7), (8, 9), (9, 9), (10, 9), (11, 9))}, 'up': {(x, y): CORAL[3] for x in range(20) for y in range(20) if abs(x - 9.5) < 1 + abs(y % 8 - 4) and y % 8 != 4 and 3 < y < 18}}); m.box('belly', -7, 20, 8, 14, 2, 14, chitin, 'fur')
    for x, y, z in ((-6, 21, 10), (3, 21, 12), (-2, 21, 17), (4, 21, 18), (-8, 15, 24), (4, 13, 24)):  # eggs she carries
        m.box('belly', x, y, z, 4, 4, 4, BONE, 'glow')
    m.bone('head', (0, 10, -7), 'torso'); m.box('head', -5, 6, -15, 10, 8, 8, chitin, 'fur', marks={'front': {**eyes(10, 2, 2, CORAL[3], (2, 2)), **dots(CORAL[4], (0, 1), (9, 1), (3, 0), (6, 0), (1, 5), (8, 5))}})
    for e in (-1, 1):
        j = m.bone('jaw_' + ('l' if e > 0 else 'r'), (e * 3, 7, -15), 'head', (20, 0, e * 8)); m.box(j, e * 3 - 1, 2, -17, 2, 6, 2, BONE, 'crystal')
    w = {}
    for i in range(4):
        for s, e in (('l', 1), ('r', -1)):
            z = -5 + i * 3
            yaw = (-38, -14, 12, 36)[i]
            b = m.bone(f'leg_{s}{i}', (e * 5, 10, z), 'root', (0, -e * yaw, -e * 28)); m.box(b, 5 if e > 0 else -17, 9, z - 1, 12, 3, 3, chitin, 'fur')
            k = m.bone(f'shin_{s}{i}', (e * 17, 10, z), b, (0, 0, e * 78)); m.box(k, 17 if e > 0 else -33, 9.5, z - .5, 16, 2, 2, CORAL if i in (0, 3) else chitin, 'fur')
            p = 1 if (i + (e > 0)) % 2 else -1
            w[b] = {'rotation': [(0, 0, p * 16, 0), (.25, 0, 0, -e * 12 * (p > 0)), (.5, 0, -p * 16, 0), (.75, 0, 0, -e * 12 * (p < 0)), (1, 0, p * 16, 0)]}
    m.anim('idle', 2.4, True, torso={'position': [(0, 0, 0, 0), (.5, 0, -.8, 0), (1, 0, 0, 0)]}, belly={'rotation': [(0, 0, 0, 0), (.5, 5, 0, 0), (1, 0, 0, 0)]})
    m.anim('walk', .7, True, **w)
    m.anim('attack', .5, False, torso={'rotation': [(0, 0, 0, 0), (.3, -18, 0, 0), (.55, 10, 0, 0), (1, 0, 0, 0)], 'position': [(0, 0, 0, 0), (.55, 0, 0, -5), (1, 0, 0, 0)]}, jaw_l={'rotation': [(0, 0, 0, 0), (.3, 0, 0, 30), (.55, 0, 0, -10), (1, 0, 0, 0)]}, jaw_r={'rotation': [(0, 0, 0, 0), (.3, 0, 0, -30), (.55, 0, 0, 10), (1, 0, 0, 0)]})
    m.anim('hurt', .3, False, torso={'rotation': [(0, 0, 0, 0), (.3, -7, 0, 0), (1, 0, 0, 0)]})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (1, 0, 0, 178)], 'position': [(0, 0, 0, 0), (.5, 0, 14, 0), (1, 0, 20, 0)]})
    m.anim('cast', 1.4, False, torso={'rotation': [(0, 0, 0, 0), (.3, -26, 0, 0), (.7, -26, 0, 0), (1, 0, 0, 0)]}, belly={'rotation': [(0, 0, 0, 0), (.3, 30, 0, 0), (.45, 38, 0, 0), (.6, 30, 0, 0), (1, 0, 0, 0)]})
    for n in ('slam', 'roar', 'sweep'):
        m.anims[n] = m.anims['cast']


BOSSES = [stonewarden, watcher, devourer, winterqueen, rootmother, regent, king_below, choirmaster, undefeated]
CHAMPIONS = [baron, arcanist, chief, gravekeeper, captain, corsair, forgemaster, broodmother]
for f in BOSSES + CHAMPIONS:
    f()

if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n, m in MODELS.items():
        m.pack().save(f'{OUT}/{n}.png')
        assert len(m.bones) <= 64 and len(m.cubes) <= 512, n
        json.dump(m.geometry(), open(f'{OUT}/{n}.geo.json', 'w'), separators=(',', ':'))
        json.dump(m.animations(), open(f'{OUT}/{n}.animation.json', 'w'), separators=(',', ':'))
    if len(sys.argv) > 1:
        ims = []
        for n in sys.argv[2:] or MODELS:
            n, *p = n.split(':')
            ims.append(preview(MODELS[n], 30, -14, 6, *(p[0], float(p[1])) if p else ()))
        w = 1900
        rows, x = [[]], 0
        for im in ims:
            im.thumbnail((470, 440))
            if x + im.width > w:
                rows.append([]); x = 0
            rows[-1].append(im); x += im.width + 6
        sheet = Image.new('RGB', (w, sum(max(i.height for i in r) + 6 for r in rows)), (120, 140, 160))
        y = 0
        for r in rows:
            x = 0
            for im in r:
                sheet.paste(im, (x, y)); x += im.width + 6
            y += max(i.height for i in r) + 6
        sheet.save(sys.argv[1])
    print(len(MODELS), 'mobs', {n: (m.side, len(m.bones), len(m.cubes)) for n, m in MODELS.items()})
