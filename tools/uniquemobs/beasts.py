#!/usr/bin/env python3
"""Shapes, pictures and movements of Unique Mobs' own creatures (plugins/uniquemobs/assets/mobs/): the
giant spider, the lesser ones, the creepers' kin and two of the undead. Built from boxes and
colour ramps with Landmarks' tools; nothing comes from another mod or from the game.

    python3 tools/uniquemobs/beasts.py [preview.png [name[:movement:share[:yaw:pitch]] ...]]

Spiders have, besides what plays by itself: `climb` (belly to the wall in front), `cling` (upside
down under a ceiling), `hang1` to `hang16` (head down on so many blocks of thread) and `spit`.
Creepers have `swell`.
"""
import itertools
import json, math, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '../landmarks'))
import models
from models import BONE, FLAME, ICE, LEAF, MOSS, SAND, SNOW, STEEL, STONE, STORM, VOID, COPPER, BLOOM, GOLD, DEAD, CLOTH_BLACK, DEEP, Model, biped, dots, eyes, moves, preview, ramp

models.MODELS.clear()
MODELS = models.MODELS
OUT = os.path.join(HERE, '../../plugins/uniquemobs/assets/mobs')

ASH = ramp('0b0a0d', '17151b', '25222b', '37323e', '4d4756', '6d6578')
BLOOD = ramp('3a0408', '7a0a12', 'c0161c', 'f03a2c', 'ff7a52', 'ffd2a0')
SILK = ramp('8f8d96', 'b3b1ba', 'd0cfd6', 'e4e3e9', 'f3f3f6', 'ffffff')
PALE = ramp('3f3d52', '5c5974', '7f7b98', 'a5a1bb', 'c8c5d8', 'e9e7f2')
GLOW = ramp('0d4a52', '14808a', '22b9b8', '58e6d4', 'a4ffe9', 'f0fffa')
DUNE = ramp('3d2814', '664525', '94683a', 'bd8f55', 'd9b57b', 'f0d9a8')
PELT = ramp('16210f', '263818', '3a5223', '527031', '6f9145', '97b765')
ROCK = ramp('120c0b', '211716', '332524', '483634', '614b48', '7f6662')
TAR = ramp('1a1422', '2b2138', '40314f', '5a466c', '785f8c', '9d83b0')

# The box of the game's spider (1.4 wide, 0.9 high) and creeper, in sixteenths.
WIDE, HIGH = 11.2, 14.4
THREADS = 16


def still(*k):
    return [(0, 0, 0, 0), *k, (1, 0, 0, 0)]


def held(*xyz):
    return [(0, *xyz), (1, *xyz)]


def wave(*xyz):
    x, y, z = xyz
    return [(0, x, y, z), (.5, -x, -y, -z), (1, x, y, z)]


# ================================================================ spiders
def legs(m, hip, zs, yaws, first, up, r, kind='plate', thick=2, joint=True, tip=None, steep=72):
    """Eight legs whose tips stand on the ground: up from the body by `up` degrees, over the knee
    and down steeply. With `joint` the lower half is a bone of its own."""
    (hx, hy), tip = hip, tip or r
    second = round((hy + first * math.sin(math.radians(up))) / math.sin(math.radians(steep)))
    bend = up + steep
    names = []
    for i, (z, yaw) in enumerate(zip(zs, yaws)):
        for s, e in (('l', 1), ('r', -1)):
            t = thick / 2
            b = m.bone(f'leg_{s}{i}', (e * hx, hy, z), 'root', (0, -e * yaw, -e * up))
            m.box(b, hx if e > 0 else -hx - first, hy - t, z - t, first, thick, thick, r, kind)
            knee = (e * (hx + first), hy, z)
            k, turn = b, dict(rot=(0, 0, e * bend), about=knee)
            if joint:
                k, turn = m.bone(f'shin_{s}{i}', knee, b, (0, 0, e * bend)), {}
                m.box(k, knee[0] - t - .5, hy - t - .5, z - t - .5, thick + 1, thick + 1, thick + 1, tip, kind)
            half = second // 2
            at = lambda d, n: knee[0] + d if e > 0 else knee[0] - d - n
            n = max(1, thick - 1)
            m.box(k, at(0, half), hy - n / 2 - (.5 if n < thick else 0) * 0, z - n / 2, half, n, n, r, kind, **turn)
            m.box(k, at(half, second - half), hy - n / 2 + .1, z - n / 2 + .1, second - half, max(1, n - 1), max(1, n - 1), tip, 'crystal' if joint else kind, **turn)
            names.append((b, k if joint else None, i, e))
    return names


def crawl(m, limbs, pace, body='torso', stride=16, lift=16, belly=2.0, breath=2.6):
    """What every spider does with its body and legs."""
    go = {}
    for b, _, i, e in limbs:
        p = 1 if (i + (e > 0)) % 2 else -1
        up = -e * lift
        go[b] = {'rotation': [(0, 0, p * stride, 0), (.25, 0, 0, up * (p > 0)), (.5, 0, -p * stride, 0), (.75, 0, 0, up * (p < 0)), (1, 0, p * stride, 0)]}
    m.anim('walk', pace, True, belly={'rotation': wave(0, 4, 0)}, **{body: {'position': still((.25, 0, .5, 0), (.5, 0, 0, 0), (.75, 0, .5, 0))}}, **go)
    m.anim('idle', breath, True, belly={'rotation': still((.5, belly, 0, 0))}, **{body: {'position': still((.5, 0, -.5, 0))}}, palp_l={'rotation': still((.2, 14, 0, 0), (.4, 0, 0, 0), (.6, 9, 0, 0))}, palp_r={'rotation': still((.3, 12, 0, 0), (.5, 0, 0, 0), (.75, 14, 0, 0))})
    front = lambda e, i: {'rotation': still((.35, 0, -e * 6, -e * (44 - 14 * i)), (.6, 0, e * 14, e * 10))}
    m.anim('attack', .45, False, head={'rotation': still((.35, -20, 0, 0), (.6, 24, 0, 0)), 'position': still((.6, 0, -1, -4))}, fang_l={'rotation': still((.35, -40, 0, 0), (.6, 18, 0, 0))}, fang_r={'rotation': still((.35, -40, 0, 0), (.6, 18, 0, 0))},
           **{b: front(e, i) for b, _, i, e in limbs if i < 2})
    m.anim('hurt', .3, False, **{body: {'rotation': still((.3, -7, 0, 5)), 'position': still((.3, 0, -1.5, 0))}})
    curl = {b: {'rotation': [(0, 0, 0, 0), (.5, 0, 0, -e * 26), (1, 0, 0, -e * 34)]} for b, _, _, e in limbs}
    curl.update({k: {'rotation': [(0, 0, 0, 0), (1, 0, 0, e * 46)]} for _, k, _, e in limbs if k})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (.6, 0, 0, 170), (1, 0, 0, 180)], 'position': [(0, 0, 0, 0), (.35, 0, 14, 0), (.6, 0, HIGH, 0), (1, 0, HIGH - 1, 0)]}, **curl)
    # The belly to what is in front, under it, or on a thread.
    m.anim('climb', 1.0, True, root={'rotation': held(-90, 0, 0), 'position': held(0, HIGH / 2, -WIDE)})
    m.anim('cling', 1.0, True, root={'rotation': held(0, 0, 180), 'position': held(0, HIGH, 0)})
    m.anim('spit', .7, False, belly={'rotation': still((.3, 34, 0, 0), (.5, 52, 0, 0), (.7, 52, 0, 0))}, head={'rotation': still((.4, -16, 0, 0), (.7, -16, 0, 0))}, **{body: {'position': still((.4, 0, 3, 0), (.7, 0, 3, 0))}})
    m.anim('rear', 1.6, False, **{body: {'rotation': still((.2, 10, 0, 0), (.35, -30, 0, 0), (.8, -28, 0, 0)), 'position': still((.35, 0, 5, 4), (.8, 0, 5, 4))}},
           fang_l={'rotation': still((.35, -46, 0, 14), (.5, -20, 0, 0), (.65, -46, 0, 14), (.8, -40, 0, 0))}, fang_r={'rotation': still((.35, -46, 0, -14), (.5, -20, 0, 0), (.65, -46, 0, -14), (.8, -40, 0, 0))},
           **{b: {'rotation': still((.35, 0, -e * 10, -e * (58 - 16 * i)), (.5, 0, -e * 20, -e * (46 - 12 * i)), (.65, 0, -e * 4, -e * (62 - 16 * i)), (.8, 0, -e * 10, -e * (54 - 14 * i)))} for b, _, i, e in limbs if i < 2})


def thread(m, spinneret, y, long, size, limbs):
    """The thread it hangs on: a small box inside the belly that is drawn out. `size`: how large the
    plugin makes the mob, as the thread is measured in blocks."""
    m.bone('silk', (0, y, spinneret - long), 'root')
    m.box('silk', -.5, y - .5, spinneret - long, 1, 1, long, SILK, 'flat')
    gather = {b: {'rotation': [(0, 0, -e * (26 - 17 * i), -e * 22), (.5, 0, -e * (26 - 17 * i), -e * 16), (1, 0, -e * (26 - 17 * i), -e * 22)]} for b, _, i, e in limbs}
    for n in range(1, THREADS + 1):
        far = (HIGH + n * 16 / size) - HIGH / 2 - (spinneret - long)
        m.anim(f'hang{n}', 3.0, True, root={'rotation': [(0, 90, -4, 0), (.5, 90, 4, 0), (1, 90, -4, 0)], 'position': held(0, HIGH / 2, y)}, silk={'scale': [(0, 1, 1, round(far / long, 2)), (1, 1, 1, round(far / long, 2))]}, **gather)


def small(name, size, coat, skin, mark, eye, pattern, kind='fur', high=6, belly=(9, 7, 10), first=8, up=38, extra=None):
    """A spider of the common sort. Few bones: many of them can be about."""
    m = Model(name)
    bw, bh, bd = belly
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, high, 0), 'root')
    m.box('torso', -4, high - 2, -5, 8, 5, 8, coat, kind)
    m.bone('belly', (0, high + 1, 2), 'torso', (-10, 0, 0))
    at = {(x, y): mark[4 if (x + y) % 2 else 3] for x, y in pattern}
    m.box('belly', -bw / 2, high - 1, 2, bw, bh, bd, coat, kind, marks={'up': at})
    m.bone('head', (0, high, -5), 'torso')
    lit = {**eyes(6, 1, 2, eye[4], (2, 2)), **dots(eye[5], (2, 1), (3, 1)), **dots(eye[3], (0, 0), (5, 0))}
    m.box('head', -3, high - 2, -10, 6, 5, 5, skin, kind, marks={'front': lit, 'left': dots(eye[3], (1, 1)), 'right': dots(eye[3], (3, 1))})
    m.both('head', 'head', .5, high - 4, -11, 2, 3, 2, coat, 'plate')
    if extra:
        extra(m, high, belly)
    limbs = legs(m, (3, high), (-3.5, -1.5, .5, 2.5), (-42, -14, 16, 44), first, up, coat, 'plate', 2, joint=False, tip=skin, steep=62)
    crawl(m, limbs, .5)
    thread(m, 2 + bd - 1, high + 2, bd - 4, size, limbs)
    return m


def dreadweave():
    """The giant: a mask of bone, a crown of eyes, a belly that glows through its cracks, and
    eight jointed legs that end in spikes."""
    m = Model('dreadweave')
    Y = 13
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, Y, 0), 'root')
    seam = {(x, y): BLOOD[3] for x, y in ((6, 1), (6, 2), (5, 3), (7, 3), (4, 4), (8, 4), (6, 5), (6, 6), (5, 7), (7, 7), (6, 9), (6, 10))}
    m.box('torso', -6, Y - 4, -8, 13 - 1, 8, 13, ASH, 'plate', marks={'up': seam})
    m.box('torso', -4, Y + 4, -6, 8, 2, 9, ASH, 'plate'); m.box('torso', -5, Y - 5, -6, 10, 1, 9, PALE, 'plate')
    # The belly, with an hourglass of embers and thorns along its back.
    m.bone('belly', (0, Y + 1, 5), 'torso', (-18, 0, 0))
    glow = lambda w, h: {(x, y): BLOOD[4 if abs(x - (w - 1) / 2) < 1 else 3] for x in range(w) for y in range(h) if abs(abs(y - (h - 1) / 2) * .55 + .4 - abs(x - (w - 1) / 2)) < .75 and 2 < y < h - 3}
    crack = {(x, y): BLOOD[3] for x, y in ((2, 3), (3, 4), (4, 4), (5, 5), (7, 4), (8, 5), (9, 7), (11, 6), (12, 7), (13, 9), (15, 5), (16, 6), (6, 9), (7, 10), (10, 11), (11, 12))}
    m.box('belly', -8, Y - 5, 6, 16, 13, 19, ASH, 'fur', marks={'up': glow(16, 19), 'left': crack, 'right': crack, 'back': glow(16, 13)})
    m.box('belly', -6, Y + 8, 9, 12, 2, 13, ASH, 'plate', marks={'up': glow(12, 13)}); m.box('belly', -9, Y - 3, 9, 18, 8, 12, ASH, 'fur', marks={'left': crack, 'right': crack}); m.box('belly', -3, Y - 3, 24, 6, 6, 4, PALE, 'plate')
    for i, (x, z, h, rx, rz) in enumerate(((0, 9, 8, 30, 0), (0, 14, 10, 38, 0), (0, 19, 8, 48, 0), (-5, 11, 6, 30, 26), (5, 11, 6, 30, -26), (-5, 17, 7, 42, 30), (5, 17, 7, 42, -30))):
        m.box('belly', x - 1, Y + 8, z - 1, 2, h, 2, BONE, 'crystal', rot=(rx, 0, -rz), about=(x, Y + 8, z))
    # The head behind its mask.
    m.bone('head', (0, Y, -8), 'torso')
    m.box('head', -5, Y - 4, -15, 10, 9, 8, ASH, 'fur')
    face = {**eyes(10, 4, 2, BLOOD[4], (2, 2)), **dots(BLOOD[5], (3, 4), (6, 4)), **dots(BLOOD[3], (1, 3), (8, 3), (1, 1), (8, 1), (3, 1), (6, 1)), **dots(ASH[0], (4, 7), (5, 7), (4, 8), (5, 8), (2, 6), (7, 6), (2, 4), (7, 4)), **dots(BONE[1], (0, 5), (9, 5), (1, 7), (8, 7), (4, 0))}
    m.box('head', -5, Y - 3, -16, 10, 9, 1, BONE, 'plate', marks={'front': face})
    m.box('head', -3, Y + 5, -16, 6, 2, 4, BONE, 'plate')
    for x, h, rz in ((-4, 7, 24), (-1.5, 9, 7), (1.5, 9, -7), (4, 7, -24)):
        m.box('head', x - 1, Y + 5, -14, 2, h, 2, BONE, 'crystal', rot=(28, 0, -rz), about=(x, Y + 5, -13))
    for s, e in (('l', 1), ('r', -1)):
        f = m.bone('fang_' + s, (e * 2.5, Y - 3, -15), 'head', (12, 0, 0)); m.box(f, e * 2.5 - 1.5, Y - 7, -17, 3, 5, 3, ASH, 'plate'); m.box(f, e * 2.5 - 1, Y - 12, -16.5, 2, 5, 2, BONE, 'crystal', marks={'front': dots(BLOOD[3], (0, 4), (1, 4), (0, 3))})
        p = m.bone('palp_' + s, (e * 4.5, Y - 2, -14), 'head', (0, -e * 14, 0)); m.box(p, e * 4.5 - 1, Y - 3, -20, 2, 2, 7, ASH, 'fur'); m.box(p, e * 4.5 - 1, Y - 9, -21, 2, 7, 2, ASH, 'fur')
    limbs = legs(m, (5, Y), (-6, -3, 0, 3), (-46, -16, 14, 42), 16, 42, ASH, 'plate', 3, joint=True, tip=BONE)
    for b, k, i, e in limbs:  # hairs and a red band
        z = (-6, -3, 0, 3)[i]
        m.box(b, 14 if e > 0 else -18, Y - 2, z - 2, 4, 4, 4, ASH, 'fur'); m.box(b, 11 if e > 0 else -12, Y - 1.6, z - 1.6, 1, 3, 3, BLOOD, 'glow', inflate=.2)
    crawl(m, limbs, .9, stride=13, lift=13, breath=3.4)
    m.anim('spit', 1.1, False, belly={'rotation': still((.3, 40, 0, 0), (.5, 66, 0, 0), (.75, 62, 0, 0))}, head={'rotation': still((.4, -18, 0, 0), (.75, -18, 0, 0))}, torso={'position': still((.4, 0, 4, 0), (.75, 0, 4, 0))})
    m.anim('slam', .8, False, torso={'position': still((.2, 0, -6, 0), (.5, 0, -5, 0))}, head={'rotation': still((.25, 14, 0, 0))}, **{b: {'rotation': still((.2, 0, 0, -e * 20), (.5, 0, 0, -e * 14))} for b, _, _, e in limbs})
    m.anim('brace', 1.0, False, torso={'position': still((.4, 0, -5, 0), (.8, 0, -6, 0)), 'rotation': still((.4, 8, 0, 0), (.8, 10, 0, 0))}, **{b: {'rotation': still((.4, 0, 0, -e * 14), (.8, 0, 0, -e * 18))} for b, _, _, e in limbs})
    twitch = {b: {'rotation': [(k / 6, 0, 0, -e * (30 + (12 if (k + i) % 2 else 0))) for k in range(7)]} for b, _, i, e in limbs}
    m.anim('stunned', 1.2, True, root={'rotation': [(0, 0, 0, 176), (.5, 0, 0, 184), (1, 0, 0, 176)], 'position': held(0, HIGH + 6, 0)}, **twitch)
    thread(m, 24, Y + 2, 14, 2.4, limbs)


def spiders():
    mottle = [(x, y) for x in range(9) for y in range(10) if (x * 5 + y * 3) % 7 < 2]

    def mossy(m, h, b):  # moss, a sprig and two toadstools on its back
        m.box('belly', -5, h + 5, 4, 10, 2, 6, MOSS, 'fur'); m.box('belly', -3, h + 7, 5, 4, 1, 4, LEAF, 'fur')
        m.box('belly', 1, h + 7, 7, 1, 3, 1, SILK); m.box('belly', 0, h + 9, 6, 3, 2, 3, BLOOM, 'plate'); m.box('belly', -4, h + 7, 8, 1, 2, 1, SILK); m.box('belly', -5, h + 8, 7, 3, 1, 3, BLOOM, 'plate')
        m.box('torso', -4.5, h + 2.5, -3, 9, 1, 5, MOSS, 'fur')
    small('mosscrawl', 1.1, PELT, PELT, MOSS, GOLD, [], extra=mossy)

    def lamp(m, h, b):
        m.box('belly', -3, h - 2, 5, 6, 8, 6, GLOW, 'glow', inflate=.6)
    small('glowspin', .95, PALE, PALE, GLOW, GLOW, [(x, y) for x in range(8) for y in range(11) if (x in (1, 6) and y % 3) or (x in (3, 4) and y % 4 == 0)], 'flat', 6, (8, 8, 11), 11, 48, lamp)

    def shield(m, h, b):  # a flat, plated digger with heavy fangs
        m.box('belly', -6, h + 4, 3, 12, 2, 9, DUNE, 'stone'); m.box('torso', -5, h + 2, -5, 10, 2, 7, DUNE, 'stone')
        m.both('head', 'head', 1.5, h - 4, -14, 2, 3, 4, BONE, 'crystal')
        for z in (4, 7, 10):
            m.both('belly', 'belly', 5, h + 3, z, 3, 2, 1, BONE, 'crystal')
    m = small('dunestalk', 1.2, DUNE, DUNE, SAND, FLAME, [], 'stone', 5, (11, 5, 10), 9, 30, shield)
    # Into the sand, and out of it.
    m.anim('dig', .7, False, root={'position': [(0, 0, 0, 0), (.3, 0, 2, 0), (1, 0, -20, 0)], 'rotation': [(0, 0, 0, 0), (.3, -14, 0, 0), (.6, 24, 40, 0), (1, 20, 90, 0)]})
    m.anims['dig']['loop'] = 'hold_on_last_frame'
    m.anim('under', 1.0, True, root={'position': held(0, -20, 0)})
    m.anim('rise', .5, False, root={'position': [(0, 0, -20, 0), (.45, 0, 9, 0), (1, 0, 0, 0)], 'rotation': still((.3, -50, 0, 0), (.6, -20, 0, 0))}, fang_l={'rotation': still((.4, -40, 0, 0))})

    def ice(m, h, b):
        for x, z, n, rx, rz in ((-3, 5, 7, 18, 20), (0, 7, 10, 26, 0), (3, 5, 7, 18, -20), (-2, 10, 6, 44, 12), (2, 10, 6, 44, -12)):
            m.box('belly', x - 1, h + 5, z - 1, 2, n, 2, ICE, 'crystal', rot=(rx, 0, -rz), about=(x, h + 5, z))
        m.box('torso', -4.5, h + 2, -4, 9, 2, 6, SNOW, 'fur')
    small('rimecrawl', 1.05, SNOW, ICE, ICE, STORM, mottle, extra=ice)

    def young(m, h, b):
        m.box('head', -3, h - 2, -10.5, 6, 5, 1, BONE, 'plate', marks={'front': {**eyes(6, 1, 2, BLOOD[4], (1, 2)), **dots(BLOOD[3], (0, 0), (5, 0))}})
    small('weaverling', .6, ASH, ASH, BLOOD, BLOOD, [(4, 2), (3, 3), (5, 3), (4, 4), (4, 6), (3, 7), (5, 7), (4, 8)], extra=young)


# ================================================================ creepers' kin
def fuse(name, body, head, foot, bark, face, lit, kind='fur', extra=None, w=8, tall=12, swell=1.0, squat=6):
    """Four short legs, a trunk and a head. `lit` glows in the eyes and the mouth."""
    m = Model(name)
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, squat, 0), 'root')
    d = max(4, w - 3)
    m.box('torso', -w / 2, squat, -d / 2, w, tall, d, body, kind)
    m.bone('head', (0, squat + tall, 0), 'torso')
    s = 8 if w >= 6 else 6
    a = s // 2 - 1
    f = {**dots(face, (a - 2, 2), (a - 1, 2), (a - 2, 3), (a - 1, 3), (a + 2, 2), (a + 3, 2), (a + 2, 3), (a + 3, 3)), **dots(lit[4], (a - 1, 3), (a + 2, 3)), **dots(face, *[(x, s - 3) for x in range(a - 1, a + 3)], (a - 2, s - 2), (a + 3, s - 2), (a, s - 2), (a + 1, s - 2)), **dots(lit[3], (a, s - 3), (a + 1, s - 3))}
    m.box('head', -s / 2, squat + tall, -s / 2, s, s, s, head, kind, marks={'front': f})
    for n, x, z in (('leg_l', 1, -1), ('leg_r', -1, -1), ('hind_l', 1, 1), ('hind_r', -1, 1)):
        q = 4 if w >= 6 else 3
        cx, cz = x * (w / 2 - q / 2 + .5), z * (d / 2 + q / 2 - 1)
        m.bone(n, (cx, squat, cz), 'root'); m.box(n, cx - q / 2, 0, cz - q / 2, q, squat, q, foot, bark)
    if extra:
        extra(m, squat, squat + tall, s)
    m.anim('idle', 3.0, True, head={'rotation': still((.3, 0, 8, 2), (.7, 0, -8, -2))}, torso={'position': still((.5, 0, -.3, 0))}, orbit={'rotation': [(k / 4, 0, 90 * k, 0) for k in range(5)]})
    m.anim('walk', .7, True, leg_l={'rotation': wave(30, 0, 0)}, leg_r={'rotation': wave(-30, 0, 0)}, hind_l={'rotation': wave(-30, 0, 0)}, hind_r={'rotation': wave(30, 0, 0)}, torso={'rotation': wave(0, 0, 3)}, orbit={'rotation': [(k / 4, 0, 90 * k, 0) for k in range(5)]})
    m.anim('attack', .4, False, head={'rotation': still((.4, 26, 0, 0))})
    m.anim('hurt', .3, False, torso={'rotation': still((.3, -9, 0, 4))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (.4, 0, 0, 8), (1, 0, 0, 86)], 'position': [(0, 0, 0, 0), (1, 0, 3, 0)]})
    # Shakes and grows until the bang; stays so if it is late.
    keys, size = [], []
    for k in range(13):
        g = 1 + (.10 + .20 * k / 12) * swell * (k % 2) + .10 * swell * k / 12
        keys.append((k / 12, 0, 0, (k % 2 * 2 - 1) * (2 + k * .35))); size.append((k / 12, g, 1 + (g - 1) * .5, g))
    m.anim('swell', 1.5, False, torso={'rotation': keys, 'scale': size}, head={'rotation': [(0, 0, 0, 0), (.3, -18, 0, 0), (1, -26, 0, 0)]})
    return m


def fuses():
    def bramble(m, lo, hi, s):
        m.box('torso', -6, lo + 3, -5, 12, 10, 10, LEAF, 'fur'); m.box('torso', -7, lo + 5, -6, 14, 5, 12, MOSS, 'fur'); m.box('head', -5, hi + 5, -5, 10, 4, 10, LEAF, 'fur'); m.box('head', -3, hi + 9, -3, 6, 2, 6, MOSS, 'fur')
        for x, y, z in ((5, lo + 9, -5), (-7, lo + 6, -3), (3, lo + 5, -7), (-4, lo + 11, 5), (6, lo + 6, 3), (-2, lo + 12, -6)):
            m.box('torso', x, y, z, 2, 2, 2, BLOOM, 'glow')
        m.box('head', -4, hi + 8, -5, 3, 3, 3, BLOOM, 'glow')
        for x, y, z, rz in ((7, lo + 7, 0, 50), (-7, lo + 8, 1, -50), (6, lo + 11, 3, 35), (-6, lo + 4, -4, -65)):
            m.box('torso', x - .5, y, z - .5, 1, 5, 1, BONE, 'crystal', rot=(0, 0, rz), about=(x, y, z))
    m = fuse('briarfuse', MOSS, MOSS, LEAF, 'bark', VOID[0], GOLD, extra=bramble)
    # A bush, as long as nobody comes near: legs drawn in, the head among the leaves.
    m.anim('hide', 2.0, True, torso={'position': held(0, -8, 0), 'scale': held(1.15, .85, 1.15)}, head={'position': held(0, -7, 1), 'rotation': held(24, 0, 0)}, **{n: {'scale': held(1, .2, 1), 'position': held(0, -4, 0)} for n in ('leg_l', 'leg_r', 'hind_l', 'hind_r')})

    def rime(m, lo, hi, s):
        for x, z, h, rx, rz in ((0, 0, 11, -8, 0), (-3, 1, 8, -14, 24), (3, 1, 8, -14, -24), (0, 3, 7, -36, 0)):
            m.box('head', x - 1, hi + 7, z - 1, 2, h, 2, ICE, 'crystal', rot=(-rx, 0, -rz), about=(x, hi + 7, z))
        for e in (-1, 1):
            m.box('torso', e * 5 - 1.5, hi - 5, -2, 3, 9, 3, ICE, 'crystal', rot=(0, 0, e * 38), about=(e * 5, hi - 5, 0))
        m.box('torso', -5, lo - 1, -3.5, 10, 4, 7, SNOW, 'fur'); m.box('torso', -4.5, hi - 3, -3, 9, 3, 6, SNOW, 'fur')
        for i in range(4):
            m.box('torso', -4 + i * 2.3, lo - 4 + i % 2, -3.4, 1, 4, 1, ICE, 'crystal')
    fuse('rimefuse', ICE, SNOW, ICE, 'crystal', DEEP[0], STORM, 'flat', rime)

    def ember(m, lo, hi, s):
        crack = {(x, y): FLAME[4 - (x + y) % 2] for x, y in ((1, 2), (2, 3), (2, 4), (3, 5), (5, 4), (6, 3), (7, 5), (4, 7), (5, 8), (6, 9), (3, 9), (8, 8), (1, 7))}
        m.box('torso', -5, lo + 1, -4, 10, 11, 8, ROCK, 'stone', marks={f: crack for f in ('front', 'back', 'left', 'right')})
        m.box('torso', -3, hi - 7, -4.5, 6, 5, 1, FLAME, 'glow')
        m.box('head', -4.5, hi + 5, -4.5, 9, 4, 9, ROCK, 'stone', marks={'up': {(x, y): FLAME[4] for x in range(2, 7) for y in range(2, 7)}})
        for x, z, h in ((-3, -1, 3), (0, 1, 5), (2, -2, 4)):
            m.box('head', x - 1, hi + 9, z - 1, 2, h, 2, FLAME, 'glow')
    fuse('emberfuse', ROCK, ROCK, ROCK, 'stone', FLAME[1], FLAME, 'stone', ember, w=9, tall=11, squat=5)

    def storm(m, lo, hi, s):
        for i in range(4):  # a coil
            m.box('torso', -5, lo + 1 + i * 3, -4, 10, 1, 8, COPPER, 'plate')
        m.box('head', -1, hi + 8, -1, 2, 7, 2, COPPER, 'plate'); m.box('head', -2, hi + 14, -2, 4, 4, 4, STORM, 'glow')
        m.both('head', 'head', 4, hi + 2, -1, 2, 3, 3, COPPER, 'plate')
        m.bone('orbit', (0, lo + 7, 0), 'root')
        for i in range(4):
            a = i / 4 * math.tau + .4
            m.box('orbit', round(math.cos(a) * 11) - 1, lo + 2 + (i * 5) % 9, round(math.sin(a) * 11) - 1, 2, 2, 2, STORM, 'glow')
    fuse('stormfuse', STEEL, STEEL, COPPER, 'plate', DEEP[0], STORM, 'plate', storm, w=7, tall=13)

    def sacks(m, lo, hi, s):
        for x, y, z, n in ((-6, lo + 6, 0, 6), (3, lo + 7, 1, 6), (-2, hi - 3, 4, 6), (-5, lo, 3, 5), (3, lo + 1, -5, 5)):
            m.box('torso', x, y, z, n, n, n, TAR, 'plate', marks={'front': {**dots(BLOOM[3], (1, 2), (n - 2, 2)), **dots(VOID[0], *[(k, 4) for k in range(1, n - 1)])}, 'left': dots(BLOOM[3], (2, 2)), 'right': dots(BLOOM[3], (2, 2))})
        m.box('head', -3, hi + 8, -3, 6, 2, 6, TAR, 'plate')
    fuse('splitfuse', TAR, TAR, TAR, 'plate', VOID[0], BLOOM, 'plate', sacks, w=9, tall=12)

    def wick(m, lo, hi, s):
        m.box('head', -.5, hi + 6, -.5, 1, 3, 1, SILK); m.box('head', -1, hi + 8, -1, 2, 2, 2, FLAME, 'glow')
    fuse('fuseling', TAR, TAR, TAR, 'plate', VOID[0], BLOOM, 'plate', wick, w=5, tall=5, squat=3)


# ================================================================ the undead
def gravecrawl():
    """Half a dead man, faster on two arms than most are on two legs."""
    m = Model('gravecrawl')
    Y = 6
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, Y, 2), 'root', (12, 0, 0))
    ribs = {(x, y): BONE[4 if y % 2 else 1] for x in (1, 2, 5, 6) for y in range(4, 9)}
    m.box('torso', -4, Y - 2, -6, 8, 5, 12, CLOTH_BLACK, 'cloth', marks={'up': {(x, y): DEAD[3] for x in range(2, 6) for y in range(5, 9)}, 'down': ribs})
    for i, n in enumerate((3, 3, 2, 2)):  # the spine trails behind
        b = m.bone(f'spine{i}', (0, Y, 6 + i * 3), 'torso' if i == 0 else f'spine{i - 1}'); m.box(b, -n / 2, Y - n / 2, 6 + i * 3, n, n, 3, BONE, 'plate')
        if i < 2:
            m.box(b, -3 + i, Y - .5, 7 + i * 3, 6 - 2 * i, 1, 1, BONE, 'crystal')
    m.bone('head', (0, Y + 1, -6), 'torso', (-12, 0, 0))
    m.box('head', -4, Y - 2, -14, 8, 8, 8, DEAD, 'flat', marks={'front': {**eyes(8, 3, 2, GOLD[4], (2, 1)), **dots(VOID[0], (1, 2), (2, 2), (5, 2), (6, 2), (2, 6), (3, 6), (4, 6), (5, 6), (2, 7), (5, 7)), **dots(BONE[5], (3, 7), (4, 7))}, 'up': {(x, y): BONE[4] for x in range(4, 7) for y in range(3, 6)}})
    m.bone('jaw', (0, Y - 1, -7), 'head', (14, 0, 0)); m.box('jaw', -3, Y - 4, -13.5, 6, 2, 6, DEAD, 'flat', marks={'up': {(x, 0): BONE[5] for x in range(0, 6, 2)}})
    for s, e in (('l', 1), ('r', -1)):
        a = m.bone('arm_' + s, (e * 5, Y + 1, -4), 'torso', (-52, -e * 12, e * 14)); m.box(a, e * 5 - 1.5, Y - 6, -5.5, 3, 8, 3, DEAD, 'flat')
        f = m.bone('fore_' + s, (e * 5, Y - 6, -4), a, (-18, 0, 0)); m.box(f, e * 5 - 1.5, Y - 12, -5.5, 3, 7, 3, DEAD, 'flat', marks={'front': dots(BONE[4], (1, 1), (1, 2), (1, 3))})
        for k in range(3):
            m.box(f, e * 5 - 1.5 + k, Y - 14, -6, 1, 3, 1, BONE, 'crystal')
    pull = lambda p: {'rotation': [(0, p * 38, 0, 0), (.25, 0, 0, 0), (.5, -p * 38, 0, 0), (.75, -8, 0, 0), (1, p * 38, 0, 0)]}
    tail = {f'spine{i}': {'rotation': wave(0, 9, 0)} for i in range(4)}
    m.anim('idle', 2.4, True, head={'rotation': still((.3, 0, 12, 6), (.7, 0, -12, -6))}, torso={'position': still((.5, 0, -.5, 0))}, jaw={'rotation': still((.5, 10, 0, 0))}, **tail)
    m.anim('walk', .55, True, arm_l=pull(1), arm_r=pull(-1), torso={'rotation': wave(0, 9, 4)}, **tail)
    m.anim('attack', .45, False, torso={'position': still((.4, 0, 3, -5)), 'rotation': still((.4, -24, 0, 0))}, jaw={'rotation': still((.3, 40, 0, 0), (.55, -8, 0, 0))}, arm_l={'rotation': still((.4, -50, 0, 0))}, arm_r={'rotation': still((.4, -50, 0, 0))})
    m.anim('hurt', .3, False, torso={'rotation': still((.3, -10, 0, 6))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (.6, 0, 0, 170), (1, 0, 0, 180)], 'position': [(0, 0, 0, 0), (.4, 0, 12, 0), (1, 0, 10, 0)]})
    under = [(0, 0, -22, 0), (.15, 0, -22, 0), (.6, 0, 2, 0), (1, 0, 0, 0)]
    m.anim('under', 1.0, True, root={'position': held(0, -22, 0)})
    m.anim('rise', 1.0, False, root={'position': under, 'rotation': still((.3, -50, 0, 0), (.6, -34, 0, 0))}, arm_l={'rotation': still((.3, -90, 0, 0), (.6, -40, 0, 0))}, arm_r={'rotation': still((.3, -70, 0, 0), (.6, -60, 0, 0))})


def rattler():
    """Bones that were never properly introduced to each other. Fell it and it falls apart; it puts
    itself together again unless the heap is broken too."""
    m = Model('rattler')
    hip, top, _ = biped(m, (2, 12, 2), (8, 11, 4), (2, 13, 2), (8, 8, 8), BONE, kinds=('plate',) * 4, gap=3)
    m.cubes = [c for c in m.cubes if c['bone'] != 'torso']  # ribs and a spine for a chest
    m.box('torso', -1, hip, -1, 2, 11, 2, BONE, 'plate'); m.box('torso', -4, hip, -2, 8, 2, 4, BONE, 'plate')
    for i in range(3):
        m.box('torso', -4, hip + 4 + i * 2.4, -2.5, 8, 1, 5, BONE, 'plate')
    m.box('torso', -5, top - 1, -1.5, 10, 2, 3, BONE, 'plate'); m.box('torso', -1.5, hip + 6, -1.5, 3, 3, 3, GLOW, 'glow')
    m.cubes = [c for c in m.cubes if c['bone'] != 'head']
    m.box('head', -4, top + 2, -4, 8, 6, 8, BONE, 'plate', marks={'front': {**dots(VOID[0], (1, 2), (2, 2), (1, 3), (2, 3), (5, 2), (6, 2), (5, 3), (6, 3)), **dots(GLOW[4], (2, 3), (5, 3))}})
    m.bone('jaw', (0, top + 2, 2), 'head', (8, 0, 0)); m.box('jaw', -3, top, -4, 6, 2, 6, BONE, 'plate', marks={'front': {(x, 0): VOID[0] for x in range(1, 6, 2)}})
    m.box('head', -4.5, top + 7, -4.5, 9, 2, 9, STEEL, 'plate'); m.box('head', -1, top + 9, -3, 2, 3, 6, BLOOD, 'cloth')
    m.box('arm_l', 4, top - 2, -2, 4, 3, 4, STEEL, 'plate')
    m.box('fore_r', -6.5, hip - 3, -12, 1, 2, 12, BONE, 'plate'); m.box('fore_r', -7, hip - 4, -15, 2, 4, 4, BONE, 'plate')  # a thigh bone, somebody's
    moves(m, 32)
    m.anims['idle']['bones']['jaw'] = {'rotation': {'0.0': [0, 0, 0], '0.2': [16, 0, 0], '0.4': [0, 0, 0], '0.6': [16, 0, 0], '0.8': [0, 0, 0], '3.2': [0, 0, 0]}}
    # Fallen apart: every bone lies where it dropped.
    heap = dict(torso=((0, -11, 1), (84, 20, 0)), head=((3, -22, -6), (-70, 40, 60)), arm_l=((7, -19, 3), (80, 40, 20)), arm_r=((-6, -20, -5), (86, -50, 0)), leg_l=((5, -10.5, 2), (88, -30, 0)), leg_r=((-5, -10.5, 1), (84, 60, 0)), fore_r=((0, 0, 0), (0, 0, 88)))
    for b in ('head', 'arm_l', 'arm_r'):  # they hang on the root now, not on the chest
        m.bones[b]['parent'] = 'root'
    lie = {b: {'position': held(*p), 'rotation': held(*r)} for b, (p, r) in heap.items()}
    m.anim('heap', 2.0, True, **lie)
    m.anim('collapse', .45, False, **{b: {'position': [(0, 0, 0, 0), (.35 + .1 * (i % 3), p[0], p[1] * .6, p[2]), (1, *p)], 'rotation': [(0, 0, 0, 0), (1, *r)]} for i, (b, (p, r)) in enumerate(heap.items())})
    m.anims['collapse']['loop'] = 'hold_on_last_frame'
    m.anim('mend', 1.4, False, **{b: {'position': [(0, *p), (.15 + .1 * i, *p), (.55 + .06 * i, 0, 5, 0), (1, 0, 0, 0)], 'rotation': [(0, *r), (.15 + .1 * i, *r), (.6 + .06 * i, 0, 180, 0), (1, 0, 360, 0)]} for i, (b, (p, r)) in enumerate(heap.items())})


dreadweave(); spiders(); fuses(); gravecrawl(); rattler()


def egg(base, spots):
    """A spawn egg: an oval of one ramp with spots of another."""
    from PIL import Image
    im = Image.new('RGBA', (16, 16))
    for y in range(1, 15):
        w = (0, 2, 3, 4, 4, 5, 5, 6, 6, 6, 6, 6, 5, 4, 3)[y]
        for x in range(8 - w, 8 + w):
            edge = x in (8 - w, 7 + w) or y in (1, 14)
            t = 1 if edge else min(5, max(1, round(4.6 - (x - 4) * .22 - (y - 3) * .18)))
            r = spots if (x * 5 + y * 3) % 11 < 3 and not edge else base
            im.putpixel((x, y), r[t] + (255,))
    return im


EGGS = {'dreadweave': (ASH, BLOOD), 'weaverling': (ASH, BONE), 'mosscrawl': (PELT, BLOOM), 'glowspin': (PALE, GLOW), 'dunestalk': (DUNE, FLAME), 'rimecrawl': (SNOW, ICE), 'briarfuse': (LEAF, BLOOM), 'rimefuse': (ICE, STORM),
        'emberfuse': (ROCK, FLAME), 'stormfuse': (STEEL, STORM), 'splitfuse': (TAR, BLOOM), 'fuseling': (TAR, FLAME), 'gravecrawl': (DEAD, BONE), 'rattler': (BONE, GLOW)}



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


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n, m in MODELS.items():
        apart(m)
        m.pack().save(f'{OUT}/{n}.png')
        assert len(m.bones) <= 64 and len(m.cubes) <= 512 and len(n) <= 10 and len(m.anims) <= 64, n
        json.dump(m.geometry(), open(f'{OUT}/{n}.geo.json', 'w'), separators=(',', ':'))
        json.dump(m.animations(), open(f'{OUT}/{n}.animation.json', 'w'), separators=(',', ':'))
    for n, two in EGGS.items():
        egg(*two).save(f'{OUT}/{n}_egg.png')
    if len(sys.argv) > 1:
        from PIL import Image
        ims = []
        for n in sys.argv[2:] or MODELS:
            n, *p = n.split(':')
            yaw, pitch = (float(p[2]), float(p[3])) if len(p) > 3 else (30, -14)
            i = preview(MODELS[n], yaw, pitch, 6, *(p[0], float(p[1])) if p else ())
            i.thumbnail((470, 440)); ims.append(i)
        rows = [ims[k:k + 4] for k in range(0, len(ims), 4)]
        sheet = Image.new('RGB', (1900, sum(max(i.height for i in r) + 6 for r in rows)), (120, 140, 160))
        y = 0
        for r in rows:
            for k, i in enumerate(r):
                sheet.paste(i, (k * 476, y))
            y += max(i.height for i in r) + 6
        sheet.save(sys.argv[1])
    print(len(MODELS), 'mobs', {n: (m.side, len(m.bones), len(m.cubes)) for n, m in MODELS.items()})
