"""What the animals are built with: a body on four legs, a bird, and what lies on its belly. Boxes
and colour ramps with Landmarks' tools, with coats that run on round the edges of a box."""
import hashlib, itertools, math, os, random, sys, zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '../landmarks'))
import models
from models import Model, ramp, shade

models.MODELS.clear()
MODELS = models.MODELS

DIM = {'right': -.5, 'front': 0, 'left': -.5, 'back': -.4, 'up': 1.2, 'down': -1.4}


def surface(w, h, d):
    """Every pixel of a box: its face, where it is on it, and which cell of the box it shows. x grows
    to the animal's left, y up, z to its tail."""
    for v in range(h):
        for u in range(w):
            yield 'front', u, v, (u, h - 1 - v, 0)
            yield 'back', u, v, (w - 1 - u, h - 1 - v, d - 1)
        for u in range(d):
            yield 'right', u, v, (0, h - 1 - v, d - 1 - u)
            yield 'left', u, v, (w - 1, h - 1 - v, u)
    for v in range(d):
        for u in range(w):
            yield 'up', u, v, (u, h - 1, d - 1 - v)
            yield 'down', u, v, (u, 0, v)


def coat(w, h, d, kind, f, seed=1):
    """Marks for a box from `f(x, y, z)`, which gives a ramp, a colour or None for each cell."""
    rng, out = random.Random(seed), {}
    if f is None:
        return out
    for face, u, v, (x, y, z) in surface(w, h, d):
        r = f(x, y, z)
        if r is None:
            continue
        if isinstance(r, list):
            fw, fh = (w, h) if face in ('front', 'back') else (d, h) if face in ('left', 'right') else (w, d)
            r = r[max(0, min(5, round(shade(kind, r, u, v, fw, fh, rng) + DIM[face])))]
        out.setdefault(face, {})[(u, v)] = r
    return out


def noise(x, y, z, seed=0):
    return int.from_bytes(hashlib.blake2b(f'{x},{y},{z},{seed}'.encode(), digest_size=4).digest(), 'big') / 0xffffffff


def spots(r, share=.16, seed=0, low=1):
    """Spots of two by one cells."""
    return lambda x, y, z: r if y >= low and noise(x // 2, y // 2, z // 2, seed) < share and noise(x, y, z, seed) < .8 else None


def stripes(r, every=4, thick=1, low=1, lean=0, wobble=1):
    return lambda x, y, z: r if y >= low and (z + round(y * lean) + round(math.sin(y * 1.3 + z * .4) * wobble * .6)) % every < thick else None


def patches(r, share=.4, seed=0, cell=4):
    def f(x, y, z):
        near = min(((x - (i + noise(i, j, k, seed)) * cell) ** 2 + (y - (j + noise(j, k, i, seed)) * cell) ** 2 + (z - (k + noise(k, i, j, seed)) * cell) ** 2, noise(i, j, k, seed + 7))
                   for i in range(x // cell - 1, x // cell + 2) for j in range(y // cell - 1, y // cell + 2) for k in range(z // cell - 1, z // cell + 2))
        return r if near[1] < share else None
    return f


def net(line, cell=4, seed=0, wide=1.1):
    """Patches with lines between them, as on a giraffe."""
    def f(x, y, z):
        d = sorted(math.dist((x, y, z), ((i + noise(i, j, k, seed)) * cell, (j + noise(j, k, i, seed)) * cell, (k + noise(k, i, j, seed)) * cell))
                   for i in range(x // cell - 1, x // cell + 2) for j in range(y // cell - 1, y // cell + 2) for k in range(z // cell - 1, z // cell + 2))
        return line if d[1] - d[0] < wide else None
    return f


def under(r, rows):
    """The belly."""
    return lambda x, y, z: r if y < rows else None


def first(*fs):
    def f(x, y, z):
        for g in fs:
            r = g(x, y, z) if g else None
            if r is not None:
                return r
    return f


def rump(r, n):
    return lambda x, y, z: r if z >= n else None


def saddle(r, y0):
    return lambda x, y, z: r if y >= y0 else None


# ================================================================ movements
def still(*k):
    return [(0, 0, 0, 0), *k, (1, 0, 0, 0)]


def held(*xyz):
    return [(0, *xyz), (1, *xyz)]


def wave(*xyz):
    x, y, z = xyz
    return [(0, x, y, z), (.5, -x, -y, -z), (1, x, y, z)]


def formula(m, name, **bones):
    """An animation of formulas alone."""
    m.anims[name] = {'loop': True, 'bones': {b: ch for b, ch in bones.items() if b in m.bones}}


def join(m, name, **bones):
    """Formulas for more bones of an animation that has keys."""
    for b, ch in bones.items():
        if b in m.bones:
            m.anims[name]['bones'].setdefault(b, {}).update(ch)


# How far a movement of walking has come up, 0 to 1. An animal that strolls has a move speed of 0.1 to 0.3
# only, and it takes whole steps all the same (they follow the ground, so slow ones are not wrong).
GOES = 'math.min(1, q.modified_move_speed * 8)'


def swing(leg, size, amp, phase=0, sign=1):
    """A leg that keeps step with the ground, however fast it goes. (0 to 360 for a stride.)"""
    f = round(38.17 * 12 / (leg * size), 2)
    return f'math.cos(q.modified_distance_moved * {f} + {phase}) * {sign * amp} * {GOES}'


def common(m, legs, high, wide, breath=3.0):
    """What everyone has: hurt, dead, asleep, glad."""
    m.anim('hurt', .3, False, torso={'rotation': still((.3, -6, 0, 5))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (.5, 0, 0, 84), (.62, 0, 0, 78), (.75, 0, 0, 90), (1, 0, 0, 90)], 'position': [(0, 0, 0, 0), (.5, 0, wide / 2, 0), (1, 0, wide / 2, 0)]},
           **{b: {'rotation': [(0, 0, 0, 0), (1, a, 0, 0)]} for b, a in legs})
    m.anim('glad', .9, False, torso={'position': still((.2, 0, 2, 0), (.4, 0, 0, 0), (.6, 0, 2, 0), (.8, 0, 0, 0)), 'rotation': still((.2, 0, 0, 3), (.6, 0, 0, -3))}, tail={'rotation': still((.15, 0, 22, 0), (.35, 0, -22, 0), (.55, 0, 22, 0), (.75, 0, -22, 0))})


# ================================================================ on four legs
EARS = {}


def quad(name, body, leg, fur, *, size=1.0, kind='fur', pattern=None, belly=None, neck=(4, 4, 4, 40), head=(6, 6, 6), snout=None, eye=(20, 16, 14), white=None, hunter=False,
         ears=None, tail=('thin', 6), sock=None, legs=None, mane=None, nose=(30, 24, 24), face=None, hump=0, hoof=None, stance=None, extra=None, sway=26, seed=0):
    """body (w, h, l), leg (w, length), neck (w, length, depth, how far it leans), head and snout (w, h, d).
    `extra(m, at)` adds the rest; `at` tells where things are."""
    m = Model(name)
    (bw, bh, bl), (lw, ll), (nw, nl, nd, na), (hw, hh, hd) = body, leg, neck, head
    seed = seed or zlib.crc32(name.encode()) % 1000
    f = first(pattern, under(belly, max(1, bh // 4)) if belly else None)
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, ll + bh / 2, 0), 'root')
    m.box('torso', -bw / 2, ll, -bl / 2, bw, bh, bl, fur, kind, marks=coat(bw, bh, bl, kind, f, seed))
    if hump:
        m.box('torso', -bw / 2 + 1, ll + bh, -bl / 2 + 1, bw - 2, hump, bl // 2, fur, kind)
    # The neck leans forward from the shoulders, the head sits on its end.
    a = math.radians(na)
    root = (0, ll + bh - max(1, nd / 2), -bl / 2 + nd / 2)
    m.bone('neck', root, 'torso')
    end = (0, root[1] + nl * math.cos(a), root[2] - nl * math.sin(a))
    # A low head must stand out in front of the chest: no more than a seventh of it is in the body. The neck
    # grows as far forward as that takes.
    share = max(0, min(1, (ll + bh + hump - end[1] + hh * .35) / hh))
    push = max(0, round(end[2] + nd / 2 + bl / 2 - hd / 7 / max(.01, share), 1))
    if push:
        end = (0, end[1], end[2] - push)
        reach = math.dist(root, end)
        nl, a = max(1, round(reach)), math.atan2(root[2] - end[2], end[1] - root[1])
        na = math.degrees(a)
    if nl:
        m.box('neck', -nw / 2, root[1], root[2] - nd / 2, nw, nl, nd, fur, kind, marks=coat(nw, nl, nd, kind, pattern, seed + 1) if pattern else None, rot=(na, 0, 0), about=root)
    if mane:
        m.box('neck', -1, root[1] + 1, root[2] + nd / 2 - .5, 2, max(1, nl), 2, mane, 'fur', rot=(na, 0, 0), about=root)
    hy, hz = round(end[1] - hh * .35, 1), round(end[2] - hd + nd / 2, 1)
    m.bone('head', (0, end[1], end[2]), 'neck')
    ink = tuple(eye)
    marks = coat(hw, hh, hd, kind, pattern, seed + 2) if pattern else {}
    ey = max(0, min(max(1, hh // 3), hh - (snout[1] if snout else 0) - 1))
    fr = marks.setdefault('front', {})
    if hunter:
        lit = white or (236, 190, 70)
        i = 1 if hw >= 6 else 0
        fr.update({(i, ey): lit, (hw - 1 - i, ey): lit, (i + 1, ey): ink, (hw - 2 - i, ey): ink})
    else:
        fr.update({(0, ey): ink, (hw - 1, ey): ink})
        marks.setdefault('left', {}).update({(0, ey): ink, (1, ey): white or (245, 240, 230)})
        marks.setdefault('right', {}).update({(hd - 1, ey): ink, (hd - 2, ey): white or (245, 240, 230)})
    if face:
        for g, d in face.items():
            marks.setdefault(g, {}).update(d)
    m.box('head', -hw / 2, hy, hz, hw, hh, hd, fur, kind, marks=marks)
    if snout:
        sw, sh, sd, sr = snout
        top = {(x, 0): nose for x in range(sw // 2 - 1, sw - sw // 2 + 1) if 0 <= x < sw}
        m.box('head', -sw / 2, hy, hz - sd, sw, sh, sd, sr or fur, kind, marks={'front': top})
    at = dict(push=push, ll=ll, top=ll + bh, front=-bl / 2, back=bl / 2, head=(hy, hz), crown=hy + hh, hz1=hz + hd, hw=hw, hh=hh, hd=hd, snout=snout, bw=bw, end=end, lip=hz - (snout[2] if snout else 0))
    if ears:
        how, ew, eh, *r = ears
        r = r[0] if r else fur
        z, y = hz + hd // 2 - (hd > 6), hy + hh
        inner = {'front': {(x, k): (r[4] if how != 'pink' else (214, 140, 136)) for x in range(1, ew - 1) for k in range(1, eh)}}
        if how in ('up', 'pink'):
            m.both('head', 'head', hw / 2 - ew + (0 if ew < 3 else .5), y - .5, z, ew, eh, 1, r, kind, marks=inner)
        elif how == 'round':
            m.both('head', 'head', hw / 2 - ew + 1, y - 1, z, ew, eh, 1, r, kind, marks=inner)
        elif how == 'side':  # stand out to the sides
            for e in (1, -1):
                m.box('head', hw / 2 - .5 if e > 0 else -hw / 2 - eh + .5, y - ew - .5, z, eh, ew, 1, r, kind, rot=(0, 0, -e * 18), about=(e * hw / 2, y - ew, z))
        elif how == 'flop':
            for e in (1, -1):
                m.box('head', hw / 2 if e > 0 else -hw / 2 - 1, y - eh, z - 1, 1, eh, ew, r, kind, rot=(0, 0, -e * 14), about=(e * hw / 2, y, z))
    if tail:
        how, tl, *r = tail
        r = r[0] if r else fur
        y, z = ll + bh - 2, bl / 2
        m.bone('tail', (0, y + 1, z), 'torso')
        if how == 'thin':
            m.box('tail', -.5, y + 1 - tl, z, 1, tl, 1, r, kind, rot=(-14, 0, 0), about=(0, y + 1, z))
        elif how == 'tuft':
            m.box('tail', -.5, y + 1 - tl, z, 1, tl, 1, r, kind, rot=(-14, 0, 0), about=(0, y + 1, z)); m.box('tail', -1, y - 1 - tl, z - .5, 2, 3, 2, tail[3] if len(tail) > 3 else r, 'fur', rot=(-14, 0, 0), about=(0, y + 1, z))
        elif how == 'bushy':
            k = max(3, bw // 2)
            tip = tail[3] if len(tail) > 3 else None
            ring = tail[4] if len(tail) > 4 else None
            m.box('tail', -k / 2, y - k + 2, z - 1, k, k, tl, r, 'fur', marks=coat(k, k, tl, 'fur', lambda x, yy, zz: tip if tip and zz >= tl - 3 else ring if ring and zz % 4 < 2 else None), rot=(-24, 0, 0), about=(0, y, z))
        elif how == 'cat':
            tip = tail[3] if len(tail) > 3 else None
            m.box('tail', -1, y - 1, z - 1, 2, 2, tl, r, 'fur', marks=coat(2, 2, tl, 'fur', lambda x, yy, zz: tip if tip and (zz >= tl - 2 or zz % 4 == 3) else None), rot=(-50, 0, 0), about=(0, y, z)); 
        elif how == 'horse':
            m.box('tail', -1.5, y + 2 - tl, z - .5, 3, tl, 3, r, 'fur', rot=(-16, 0, 0), about=(0, y + 1, z))
        elif how == 'stub':
            m.box('tail', -1.5, y - 1, z - 1, 3, 3, 2, r, 'fur')
        elif how == 'flat':
            m.box('tail', -3, ll + 1, z - 1, 6, 1, tl, r, 'plate')
        elif how == 'thick':  # tapers off along the ground
            for i in range(3):
                n = max(1, bh - 2 - 2 * i) if bh > 5 else max(1, 3 - i)
                m.box('tail', -max(1, bw // 2 - i) / 2, ll + (1 if i == 0 else 0) + .1 * i, z - 1 + i * tl / 3, max(1, bw // 2 - i), n, math.ceil(tl / 3), r, kind)
    r = legs or fur
    sx, sz = (bw / 2 - lw / 2, bl / 2 - lw / 2) if not stance else stance
    paw = {k: {(x, y): (hoof or sock)[2] if isinstance(hoof or sock, list) else hoof for x in range(lw) for y in range(ll - (1 if hoof else 0) - (0 if hoof else max(1, ll // 3)), ll)} for k in ('front', 'back', 'left', 'right')} if (sock or hoof) else {}
    if sock and hoof:
        for k in paw:
            paw[k].update({(x, y): sock[3 if (x + y) % 3 else 4] for x in range(lw) for y in range(ll // 2, ll - 1)})
    for n, x, z in (('leg_fl', 1, -1), ('leg_fr', -1, -1), ('leg_bl', 1, 1), ('leg_br', -1, 1)):
        cx, cz = x * sx, z * sz + (1 if z < 0 else 0)
        m.bone(n, (cx, ll + min(2, bh / 3), cz), 'root')
        m.box(n, cx - lw / 2 + x * .1, 0, cz - lw / 2, lw, ll + min(2, bh // 3), lw, r, kind, marks={k: {(u, v + min(2, bh // 3)): c for (u, v), c in d.items()} for k, d in paw.items()})
    if extra:
        extra(m, at)
    # The neck goes down as far as the mouth needs to touch the ground; what is short of neck kneels a little.
    muzzle = (hd * .6 + (snout[2] if snout else 0)) * math.sin(math.radians(52))
    need = (muzzle - root[1]) / max(1, nl)
    kneel = 0 if need > -.9 else min(13, math.degrees(math.asin(min(.9, (-.9 - need) * nl / bl))))
    drop = min(158, math.degrees(math.acos(max(-1, min(1, need + bl * math.sin(math.radians(kneel)) / max(1, nl)))))) - na
    nod = 52 - drop - kneel
    sink = bl * .4 * math.sin(math.radians(kneel))
    L = max(4, ll)
    m.anim('idle', 3.4, True, neck={'rotation': still((.5, 2, 0, 0))}, head={'rotation': still((.3, 2, 5, 0), (.7, -2, -5, 0))}, torso={'position': still((.5, 0, -.2, 0))}, tail={'rotation': [(0, 0, -7, 0), (.25, 0, 7, 0), (.5, 0, -7, 0), (.75, 0, 7, 0), (1, 0, -7, 0)]})
    formula(m, 'walk', leg_fl={'rotation': [swing(L, size, sway), 0, 0]}, leg_br={'rotation': [swing(L, size, sway), 0, 0]}, leg_fr={'rotation': [swing(L, size, sway, sign=-1), 0, 0]}, leg_bl={'rotation': [swing(L, size, sway, sign=-1), 0, 0]},
            neck={'rotation': [swing(L, size / 2, 3), 0, 0]}, tail={'rotation': [0, 'math.sin(q.anim_time * 400) * 9', 0]})
    m.anim('attack', .5, False, neck={'rotation': still((.3, -16, 0, 0), (.55, 30, 0, 0))}, torso={'position': still((.3, 0, 0, 1), (.55, 0, 0, -4))})
    common(m, (('leg_fl', -14), ('leg_fr', 10), ('leg_bl', 12), ('leg_br', -12)), ll + bh, bw)
    if nl:
        m.anim('graze', 4.0, False, torso={'rotation': still((.15, kneel, 0, 0), (.85, kneel, 0, 0)), 'position': still((.15, 0, -sink, 0), (.85, 0, -sink, 0))}, neck={'rotation': still((.15, drop, 0, 0), (.85, drop, 0, 0))}, head={'rotation': still((.15, nod, 0, 0), (.3, nod + 6, 4, 0), (.45, nod, 0, 0), (.6, nod + 6, -4, 0), (.85, nod, 0, 0))})
    else:
        m.anim('graze', 3.0, False, head={'rotation': still((.15, 26, 0, 0), (.3, 32, 8, 0), (.5, 26, -8, 0), (.7, 32, 0, 0), (.85, 26, 0, 0))}, torso={'rotation': still((.15, 6, 0, 0), (.85, 6, 0, 0))})
    fold = {'leg_fl': 82, 'leg_fr': 82, 'leg_bl': -82, 'leg_br': -82}
    m.anim('rest', 3.6, True, root={'position': [(0, 0, -ll + 1, 0), (.5, 0, -ll + .7, 0), (1, 0, -ll + 1, 0)]}, head={'rotation': [(0, 8, 0, 0), (.5, 11, 0, 0), (1, 8, 0, 0)]}, **{b: {'rotation': held(r, 0, 0), 'position': held(0, lw / 2 - 1 - min(2, bh / 3), 0)} for b, r in fold.items()})
    m.anim('dig', 1.6, False, neck={'rotation': still((.2, 40, 0, 0), (.8, 40, 0, 0))}, head={'rotation': still((.2, 10, 0, 0), (.4, 10, 10, 0), (.6, 10, -10, 0), (.8, 10, 0, 0))}, leg_fl={'rotation': still((.2, -40, 0, 0), (.35, 20, 0, 0), (.5, -40, 0, 0), (.65, 20, 0, 0), (.8, -40, 0, 0))}, leg_fr={'rotation': still((.2, 20, 0, 0), (.35, -40, 0, 0), (.5, 20, 0, 0), (.65, -40, 0, 0), (.8, 20, 0, 0))})
    m.anim('call', 1.3, False, neck={'rotation': still((.2, 10, 0, 0), (.4, -24, 0, 0), (.8, -22, 0, 0))}, head={'rotation': still((.4, -14, 0, 0), (.6, -14, 8, 0), (.8, -14, 0, 0))})
    m.at = at
    m.size = size
    return m


def egg(base, dots):
    """A spawn egg: an oval of one ramp with spots of another."""
    from PIL import Image
    im = Image.new('RGBA', (16, 16))
    for y in range(1, 15):
        w = (0, 2, 3, 4, 4, 5, 5, 6, 6, 6, 6, 6, 5, 4, 3)[y]
        for x in range(8 - w, 8 + w):
            edge = x in (8 - w, 7 + w) or y in (1, 14)
            t = 1 if edge else min(5, max(1, round(4.6 - (x - 4) * .22 - (y - 3) * .18)))
            im.putpixel((x, y), (dots if (x * 5 + y * 3) % 11 < 3 and not edge else base)[t] + (255,))
    return im


def rear(m, ll, bl, up=62):
    """Stands up on its hind legs."""
    m.anim('stand', 3.0, False, root={}, torso={'rotation': still((.15, -up, 0, 0), (.85, -up, 0, 0)), 'position': still((.15, 0, bl * .32, bl * .22), (.85, 0, bl * .32, bl * .22))}, neck={'rotation': still((.15, up * .8, 0, 0), (.85, up * .8, 0, 0))},
           **{b: {'rotation': still((.15, -22, 0, 0), (.5, -30, 0, 0), (.85, -22, 0, 0)), 'position': still((.15, 0, bl * .75, bl * .2), (.85, 0, bl * .75, bl * .2))} for b in ('leg_fl', 'leg_fr')})


# ================================================================ birds
def bird(name, body, leg, plume, *, size=1.0, neck=(3, 3, 3, 10), head=(4, 4, 4), beak=(2, 1, 3), bill=None, wing=None, breast=None, pattern=None, wings=None, tips=None, tail=(3, 5), tails=None, foot=None, cap=None, eye=(16, 12, 12), ring=None,
         tilt=14, flap=900, span=1.7, web=False, hook=False, extra=None, waddle=False, swims=False):
    """body (w, h, l), leg (thick, length), wing (h, l)."""
    flap = round(flap / 120) * 120  # so that `idle`, three seconds long, runs on smoothly
    m = Model(name)
    (bw, bh, bl), (lw, ll), (nw, nl, nd, na), (hw, hh, hd), (kw, kh, kd) = body, leg, neck, head, beak
    wh, wl = wing or (bh - 1, bl - 1)
    bill, foot, wings, tails = bill or ramp('5a3208', '8a5210', 'c47a18', 'e89a26', 'ffba40', 'ffdc80'), foot or ramp('4a2a0a', '7a4a12', 'a86a1c', 'd08a2a', 'eaa43c', 'ffc468'), wings or plume, tails or wings or plume
    seed = zlib.crc32(name.encode()) % 1000
    f = first(pattern, (lambda x, y, z: breast if z < bl * .35 or y < bh * .3 else None) if breast else None)
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, ll + bh / 2, 0), 'root', (-tilt, 0, 0) if tilt else None)
    m.box('torso', -bw / 2, ll, -bl / 2, bw, bh, bl, plume, 'fur', marks=coat(bw, bh, bl, 'fur', f, seed))
    root = (0, ll + bh - 1, -bl / 2 + nd / 2)
    a = math.radians(na)
    m.bone('neck', root, 'torso', (tilt, 0, 0) if tilt else None)
    if nl:
        m.box('neck', -nw / 2, root[1], root[2] - nd / 2, nw, nl, nd, breast if breast and not cap else plume, 'fur', rot=(na, 0, 0), about=root)
    end = (0, root[1] + nl * math.cos(a), root[2] - nl * math.sin(a))
    hy, hz = round(end[1] - 1, 1), round(end[2] - hd / 2 - .5, 1)
    m.bone('head', end, 'neck')
    c = cap or plume
    ey = max(1, hh // 3)
    q = {'left': {(1, ey): tuple(eye)}, 'right': {(hd - 2, ey): tuple(eye)}}
    if ring:
        q['left'][(2, ey)] = ring; q['right'][(hd - 3, ey)] = ring
    m.box('head', -hw / 2, hy, hz, hw, hh, hd, c, 'fur', marks=q)
    ky = hy + max(0, hh // 2 - kh)
    m.box('head', -kw / 2, ky, hz - kd, kw, kh, kd, bill, 'flat')
    if hook:
        m.box('head', -kw / 2 + .1, ky - 1, hz - kd - .1, kw, 1, 1, bill, 'flat')
    for s, e in (('l', 1), ('r', -1)):
        w = m.bone('wing_' + s, (e * bw / 2, ll + bh - 1, -bl / 2 + 2), 'torso')
        x = bw / 2 if e > 0 else -bw / 2 - 1
        m.box(w, x, ll + bh - 1 - wh, -bl / 2 + 1, 1, wh, wl, wings, 'cloth', marks=coat(1, wh, wl, 'cloth', (lambda x, y, z: tips if y < max(1, wh * .35) or z >= wl - 2 else None) if tips else None))
        lx = e * max(1, bw / 4)
        g = m.bone('leg_' + s, (lx, ll + 1, 0), 'root')
        m.box(g, lx - lw / 2, 0, -lw / 2, lw, ll + 1, lw, foot, 'flat')
        t = lw + 2 if web or lw < 3 else lw
        m.box(g, lx - t / 2, 0, -lw / 2 - 2, t, 1, 2 + (1 if lw > 1 else 0), foot, 'flat')
    if tail:
        tw, tl = tail
        m.bone('tail', (0, ll + bh - 2, bl / 2), 'torso')
        m.box('tail', -tw / 2, ll + bh - 3, bl / 2 - 1, tw, 1, tl, tails, 'cloth', marks=coat(tw, 1, tl, 'cloth', (lambda x, y, z: tips if z >= tl - 2 else None) if tips else None), rot=(8, 0, 0), about=(0, ll + bh - 3, bl / 2))
    at = dict(ll=ll, top=ll + bh, head=(hy, hz), crown=hy + hh, hw=hw, hh=hh, hd=hd, end=end, back=bl / 2, front=-bl / 2, bw=bw, beak=(ky, hz - kd))
    if extra:
        extra(m, at)
    air = lambda on, off: f'q.is_on_ground ? {on} : ({off})'
    if swims:
        air = lambda on, off: f'(q.is_on_ground || q.is_in_water) ? {on} : ({off})'
    fly = {}
    for s, e in (('l', 1), ('r', -1)):
        fly['wing_' + s] = {'rotation': [0, 0, air(0, f'{-e * 82} + math.sin(q.anim_time * {flap}) * {-e * 38}')], 'scale': [1, air(1, span), 1]}
    tuck = {'leg_l': {'rotation': [air(0, 60), 0, 0]}, 'leg_r': {'rotation': [air(0, 60), 0, 0]}}
    m.anim('idle', 3.0, True, torso={'position': still((.5, 0, -.15, 0))}, tail={'rotation': still((.1, 8, 0, 0), (.2, 0, 0, 0))})
    join(m, 'idle', head={'rotation': [0, 'math.round(math.sin(q.anim_time * 120)) * 16 * (q.is_on_ground ? 1 : 0)', 0]}, **fly, **tuck)
    step = lambda s: air(swing(max(3, ll), size, 40, sign=s), 60)
    formula(m, 'walk', leg_l={'rotation': [step(1), 0, 0]}, leg_r={'rotation': [step(-1), 0, 0]}, torso={'rotation': [air(0, tilt), 0, air(swing(max(3, ll), size, 9), 0) if waddle else 0]}, neck={'rotation': [air(swing(max(3, ll), size / 2, 8), f'{-tilt} + {20 if nl > 5 else 0}'), 0, 0]}, **fly)
    m.anim('attack', .4, False, neck={'rotation': still((.25, -18, 0, 0), (.5, 46, 0, 0))}, wing_l={'rotation': still((.4, 0, 0, -50))}, wing_r={'rotation': still((.4, 0, 0, 50))})
    common(m, (('leg_l', 20), ('leg_r', -10)), ll + bh, bw)
    # (Down to the ground, where the neck is long enough.)
    p = max(52, min(118, math.degrees(math.acos(max(-1, min(1, (kd * .7 - ll - bh + 3) / max(1, nl))))) - na - 22))
    m.anim('graze', 2.0, False, head={'rotation': still((.15, 52 - p, 0, 0), (.85, 52 - p, 0, 0))}, torso={'rotation': still((.15, 22, 0, 0), (.85, 22, 0, 0))}, neck={'rotation': still((.15, p - 24, 0, 0), (.25, p, 0, 0), (.35, p - 20, 0, 0), (.5, p, 0, 0), (.6, p - 20, 0, 0), (.75, p, 0, 0), (.85, p - 24, 0, 0))})
    m.anim('rest', 3.6, True, root={'position': [(0, 0, -ll + .5, 0), (.5, 0, -ll + .3, 0), (1, 0, -ll + .5, 0)]}, leg_l={'rotation': held(84, 0, 0), 'position': held(0, lw / 2 - 1.4, 0)}, leg_r={'rotation': held(84, 0, 0), 'position': held(0, lw / 2 - 1.4, 0)}, head={'rotation': held(10, 0, 0)})
    m.anim('call', 1.2, False, neck={'rotation': still((.2, -20, 0, 0), (.8, -20, 0, 0))}, head={'rotation': still((.2, -16, 0, 0), (.4, -8, 0, 0), (.6, -16, 0, 0), (.8, -10, 0, 0))}, wing_l={'rotation': still((.3, 0, 0, -46), (.5, 0, 0, -12), (.7, 0, 0, -46))}, wing_r={'rotation': still((.3, 0, 0, 46), (.5, 0, 0, 12), (.7, 0, 0, 46))})
    m.at = at
    m.size = size
    return m


# ================================================================ the finish
def apart(m):
    """Two sides in one plane flicker: the smaller of the two boxes grows a little."""
    side = lambda c, i, end: c['o'][i] + (c['s'][i] + c['inflate'] if end else -c['inflate'])

    def meet(a, b):
        for i in range(3):
            over = all(min(side(a, j, 1), side(b, j, 1)) - max(side(a, j, 0), side(b, j, 0)) > .01 for j in range(3) if j != i)
            if over and any(abs(side(a, i, end) - side(b, i, end)) < .02 for end in (0, 1)):
                return True
    for _ in range(4):
        for a, b in itertools.combinations([c for c in m.cubes if not c['rot']], 2):
            if a['bone'] == b['bone'] and meet(a, b):
                small = min(a, b, key=lambda c: c['s'][0] * c['s'][1] * c['s'][2])
                small['inflate'] = round(small['inflate'] + .05, 2)
