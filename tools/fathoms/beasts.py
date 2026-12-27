#!/usr/bin/env python3
"""Shapes, pictures and movements of the animals, monsters and bosses of Fathoms
(plugins/fathoms/assets/mobs/). All of it is made here, from boxes and colour ramps, with the drawing
tools of Landmarks' monsters; nothing comes from another mod.

    python3 tools/fathoms/beasts.py [preview.png [name[:movement:when] ...]]

A model faces north (-z), its feet at y 0, sixteen units to a block.
"""
import json, math, os, sys

import base
import models
from models import BONE, CLOTH_BLACK, COPPER, CORAL, DEAD, DEEP, FLAME, GOLD, ICE, PALE, RUST, SEA, STEEL, WOOD, Model, biped, dots, eyes, moves, preview, ramp
from PIL import Image

models.MODELS.clear()
MODELS = models.MODELS
OUT = os.path.join(base.HOME, 'assets/mobs')
TAU = math.tau

ABYSS = ramp('070a14', '0d1424', '152038', '20304f', '2f466c', '4a658e')
SLATE = ramp('1c2c3b', '2b4155', '3e5a72', '56758f', '7694ab', 'a2bacb')
BELLY = ramp('8794a0', 'a7b3bd', 'c3ccd4', 'dbe2e7', 'eef2f5', 'ffffff')
SHARK = ramp('27313a', '3a4751', '50606b', '697a85', '8797a1', 'adbac1')
TIGER = ramp('2c3528', '424e3a', '5a684d', '758463', '94a27f', 'b8c4a4')
MOON = ramp('6d63b0', '8f88d0', 'b0ace6', 'cdcbf4', 'e6e5fc', 'ffffff')
LUMA = ramp('0a5a6e', '0f8ba0', '1fc0cc', '5ce8e2', 'a6fbef', 'eefffb')
ROSE = ramp('6d1f4d', '9f3270', 'd0528f', 'ec83b0', 'ffb5cf', 'ffe4ee')
GLOW = ramp('0e6b52', '17a077', '37d79a', '7ff7bd', 'c4ffdf', 'ffffff')
AMBER = ramp('6b3305', 'a65a0c', 'df8b1c', 'ffbd45', 'ffdf8a', 'fff8d8')
VOLT = ramp('3b4a05', '64800b', '98bb17', 'd0ee3a', 'eeff8c', 'fdffe0')
KRAKEN = ramp('2a0d1f', '45162f', '661f42', '8c2f57', 'b14c71', 'd67d98')
SUCKER = ramp('7a4a58', 'a06a75', 'c48f94', 'dfb4b3', 'f2d5d0', 'fff1ec')
PEARL = ramp('8a7f9e', 'b1a7c2', 'd3cadf', 'eae4f0', 'f8f4fa', 'ffffff')
BRASS = ramp('3d2708', '6b4811', '9c6f1f', 'c99936', 'e8c15f', 'fbe6a2')
CANVAS = ramp('3a2f20', '5a4a33', '7b6748', '9a8460', 'b9a27c', 'd7c4a0')


def rot(*keys): return {'rotation': list(keys)}


def sway(amount, lag=0.0, axis=1, n=8):
    """A smooth swing that begins and ends at the same place."""
    out = []
    for i in range(n + 1):
        v = [0, 0, 0]
        v[axis] = amount * math.sin(TAU * (i / n - lag))
        out.append((i / n, *v))
    return rot(*out)


def swim(m, chain, idle, walk, axis=1, amount=14, extra=None, dying=(0, 0, 180)):
    """Idle and walk as one wave that runs down `chain` (bones from front to tail), and the rest
    that every swimmer has. `extra`: other bones and how far they swing about which axis."""
    extra = extra or {}
    for name, length, much in (('idle', idle, .45), ('walk', walk, 1)):
        b = {bone: sway(amount * much * (.45 + .4 * i), .16 * i, axis) for i, bone in enumerate(chain)}
        b.update({bone: sway(v * much, lag, ax) for bone, (v, ax, lag) in extra.items()})
        m.anim(name, length, True, **b)
    m.anim('hurt', .3, False, body=rot((0, 0, 0, 0), (.3, 0, 12, 8), (.7, 0, -8, -4), (1, 0, 0, 0)))
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (1, *dying)], 'position': [(0, 0, 0, 0), (1, 0, -3, 0)]})


def bite(m, jaw='jaw', wide=34):
    m.anim('attack', .5, False, **{jaw: rot((0, 0, 0, 0), (.35, wide, 0, 0), (.6, -4, 0, 0), (1, 0, 0, 0)), 'head': rot((0, 0, 0, 0), (.35, -16, 0, 0), (.6, 9, 0, 0), (1, 0, 0, 0)),
                                   'body': {'position': [(0, 0, 0, 0), (.35, 0, 0, 2), (.6, 0, 0, -5), (1, 0, 0, 0)]}})


def belly(r, w, h, rows=2):
    """Paints the lower rows of a box's sides."""
    return {(x, y): r[4 - (h - 1 - y) % 2] for x in range(w) for y in range(h - rows, h)}


def side(r, w, h, rows=2, **more):
    b = belly(r, w, h, rows)
    return {'left': {**b, **more.get('left', {})}, 'right': {**b, **more.get('right', {})}, 'down': {(x, y): r[4] for x in range(64) for y in range(64)}, **{k: v for k, v in more.items() if k not in ('left', 'right')}}


# ================================================================ the gentle ones
def jelly(name, skin, inner, arms=6, long=14):
    m = Model(name)
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 14, 0), 'root'); m.bone('bell', (0, 14, 0), 'body')
    m.box('bell', -6, 14, -6, 12, 5, 12, skin, 'glow', marks={'up': {(x, y): inner[4] for x, y in ((4, 4), (7, 4), (4, 7), (7, 7), (5, 3), (8, 5), (3, 6), (6, 8))}})
    m.box('bell', -4, 19, -4, 8, 2, 8, skin, 'glow'); m.box('bell', -7, 12, -7, 14, 2, 14, skin, 'cloth')
    m.box('body', -2, 9, -2, 4, 5, 4, inner, 'glow')
    wave = {}
    for i in range(arms):
        a = i / arms * TAU
        x, z = round(math.cos(a) * 5), round(math.sin(a) * 5)
        b = m.bone(f'arm{i}', (x, 12, z), 'body')
        m.box(b, x - .5, 12 - long // 2, z - .5, 1, long // 2, 1, skin if i % 2 else inner, 'cloth')
        t = m.bone(f'tip{i}', (x, 12 - long // 2, z), b)
        m.box(t, x - .5, 12 - long, z - .5, 1, long - long // 2, 1, inner, 'glow')
        wave[b] = (math.degrees(.2) * math.cos(a), 2, 0); wave[t] = (16, 0 if i % 2 else 2, .2)
    pulse = lambda k: {'position': [(0, 0, 0, 0), (.3, 0, 2.2 * k, 0), (.6, 0, .4, 0), (1, 0, 0, 0)]}
    for n, length, k in (('idle', 2.4, .7), ('walk', 1.5, 1.2)):
        m.anim(n, length, True, body=pulse(k), bell={'position': [(0, 0, 0, 0), (.3, 0, -1.2 * k, 0), (.6, 0, .3, 0), (1, 0, 0, 0)]}, **{b: sway(v * k, lag, ax) for b, (v, ax, lag) in wave.items()})
    m.anim('hurt', .3, False, bell=rot((0, 0, 0, 0), (.4, 14, 0, 10), (1, 0, 0, 0)))
    m.anim('death', 1.0, False, root={'position': [(0, 0, 0, 0), (1, 0, -8, 0)]}, **{b: rot((0, 0, 0, 0), (1, 50, 0, 20)) for b in wave if b[0] == 'a'})


def moonjelly(): jelly('moonjelly', MOON, ROSE, 6, 14)
def lumajelly(): jelly('lumajelly', LUMA, GLOW, 8, 20)


def mantaray():
    m = Model('mantaray')
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 8, 0), 'root'); m.bone('head', (0, 8, -8), 'body')
    m.box('body', -7, 5, -10, 14, 6, 20, ABYSS, 'fur', marks=side(BELLY, 20, 6, 2, up={(x, y): BELLY[3] for x, y in ((3, 4), (4, 4), (9, 4), (10, 4), (2, 5), (11, 5), (4, 6), (9, 6))}))
    m.box('body', -4, 10.5, -6, 8, 1, 12, ABYSS, 'plate')
    m.box('head', -6, 5.5, -14, 12, 5, 4, ABYSS, 'fur', marks={'left': dots(BELLY[5], (1, 2)), 'right': dots(BELLY[5], (2, 2)), 'front': {(x, 3): ABYSS[0] for x in range(2, 10)}, 'down': {(x, y): BELLY[4] for x in range(12) for y in range(4)}})
    for s, e in (('l', 1), ('r', -1)):
        m.box('head', 4 if e > 0 else -6, 6, -19, 2, 3, 5, ABYSS, 'fur')
        m.bone('wing_' + s, (e * 7, 8, 0), 'body'); m.bone('tip_' + s, (e * 19, 8, 1), 'wing_' + s)
    down = {'down': {(x, y): BELLY[4] for x in range(12) for y in range(18)}}
    m.both('wing_l', 'wing_r', 7, 6, -9, 12, 3, 17, ABYSS, 'fur', marks=down)
    m.both('tip_l', 'tip_r', 19, 7, -5, 9, 2, 11, ABYSS, 'fur', marks=down); m.both('tip_l', 'tip_r', 28, 7.5, -1, 5, 1, 6, ABYSS, 'fur')
    m.bone('tail', (0, 8, 10), 'body'); m.box('tail', -1, 7, 10, 2, 2, 12, ABYSS); m.bone('tail2', (0, 8, 22), 'tail'); m.box('tail2', -.5, 7.5, 22, 1, 1, 14, ABYSS)
    for n, length, k in (('idle', 3.2, 9), ('walk', 1.8, 21)):
        m.anim(n, length, True, wing_l=sway(-k, 0, 2), wing_r=sway(k, 0, 2), tip_l=sway(-k * 1.2, .18, 2), tip_r=sway(k * 1.2, .18, 2), body={'position': [(0, 0, 0, 0), (.25, 0, -k * .06, 0), (.75, 0, k * .06, 0), (1, 0, 0, 0)]}, tail=sway(5, .3, 0), tail2=sway(8, .4, 0))
    m.anim('attack', .5, False, wing_l=rot((0, 0, 0, 0), (.3, 0, 0, -50), (.6, 0, 0, 34), (1, 0, 0, 0)), wing_r=rot((0, 0, 0, 0), (.3, 0, 0, 50), (.6, 0, 0, -34), (1, 0, 0, 0)))
    m.anim('hurt', .3, False, body=rot((0, 0, 0, 0), (.4, 0, 0, 14), (1, 0, 0, 0)))
    m.anim('death', 1.0, False, root=rot((0, 0, 0, 0), (1, 0, 0, 180)))


def bluewhale():
    """Sixty-four units long: the plugin makes it four times as big."""
    m = Model('bluewhale')
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 9, 0), 'root'); m.bone('head', (0, 9, -12), 'body')
    grooves = {'down': {(x, y): (BELLY[4] if x % 2 else SLATE[4]) for x in range(16) for y in range(40)}}
    m.box('body', -8, 2, -12, 16, 14, 18, SLATE, 'fur', marks={**side(BELLY, 18, 14, 4), **grooves})
    m.box('body', -7, 3, 6, 14, 12, 10, SLATE, 'fur', marks=side(BELLY, 10, 12, 3))
    m.box('head', -7, 7, -30, 14, 8, 18, SLATE, 'fur', marks={'left': dots(ABYSS[0], (15, 6), (16, 6)), 'right': dots(ABYSS[0], (1, 6), (2, 6)), 'up': dots(SLATE[1], (6, 13), (7, 13), (6, 14), (7, 14), (6, 11), (7, 11))})
    m.box('head', -6, 14.5, -28, 12, 1, 16, SLATE, 'plate')
    m.bone('jaw', (0, 7, -12), 'head'); m.box('jaw', -7.5, 2, -31, 15, 5, 19, BELLY, 'cloth', marks={f: {(x, y): SLATE[4] for x in range(19) for y in range(1, 5, 2)} for f in ('left', 'right', 'front')})
    m.bone('tail', (0, 10, 16), 'body'); m.box('tail', -5, 5, 16, 10, 9, 9, SLATE, 'fur', marks=side(BELLY, 9, 9, 2))
    m.bone('tail2', (0, 10, 25), 'tail'); m.box('tail2', -3, 7, 25, 6, 6, 8, SLATE, 'fur')
    m.bone('fluke', (0, 10, 33), 'tail2'); m.box('fluke', -3, 9, 33, 6, 2, 4, SLATE); m.both('fluke', 'fluke', 3, 9, 34, 7, 2, 5, SLATE, 'fur'); m.both('fluke', 'fluke', 10, 9.5, 36, 4, 1, 5, SLATE, 'fur')
    m.box('body', -1, 15, 9, 2, 4, 5, SLATE)
    for s, e in (('l', 1), ('r', -1)):
        m.bone('fin_' + s, (e * 8, 4, -6), 'body', (0, -e * 24, e * 18))
    m.both('fin_l', 'fin_r', 8, 3, -9, 11, 2, 6, SLATE, 'fur')
    swim(m, ['tail', 'tail2', 'fluke'], 5.5, 3.2, 0, 15, {'fin_l': (9, 2, 0), 'fin_r': (-9, 2, 0), 'body': (2, 0, .6)})
    m.anim('song', 4.0, False, jaw=rot((0, 0, 0, 0), (.2, 14, 0, 0), (.6, 18, 0, 0), (1, 0, 0, 0)), head=rot((0, 0, 0, 0), (.3, -6, 0, 0), (.7, -6, 0, 0), (1, 0, 0, 0)))
    m.anim('attack', .8, False, tail=rot((0, 0, 0, 0), (.4, -34, 0, 0), (.6, 24, 0, 0), (1, 0, 0, 0)), fluke=rot((0, 0, 0, 0), (.4, -30, 0, 0), (.65, 34, 0, 0), (1, 0, 0, 0)))


def sunfish():
    m = Model('sunfish')
    r = ramp('4a5358', '667178', '87939a', 'a6b1b7', 'c6ced2', 'e6ebed')
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 11, 0), 'root'); m.bone('head', (0, 11, -7), 'body')
    m.box('body', -2, 3, -7, 4, 16, 15, r, 'fur', marks={f: {(x, y): r[5] for x, y in ((3, 4), (7, 9), (11, 6), (6, 13), (10, 12), (4, 8))} for f in ('left', 'right')})
    m.box('head', -2, 6, -11, 4, 10, 4, r, 'fur', marks={'left': dots((12, 14, 18), (1, 3), (2, 3), (1, 4), (2, 4)), 'right': dots((12, 14, 18), (1, 3), (2, 3), (1, 4), (2, 4))}); m.box('head', -1, 8, -12, 2, 3, 1, r)
    m.bone('top', (0, 18, 4), 'body'); m.box('top', -.5, 18, 2, 1, 13, 5, r, 'fur')
    m.bone('low', (0, 4, 4), 'body'); m.box('low', -.5, -9, 2, 1, 13, 5, r, 'fur')
    m.bone('tail', (0, 11, 8), 'body'); m.box('tail', -1, 4, 8, 2, 14, 3, r, 'cloth')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('fin_' + s, (e * 2, 11, -4), 'body', (0, -e * 40, 0))
    m.both('fin_l', 'fin_r', 2, 9, -4, 4, 4, 1, r)
    swim(m, ['tail'], 3, 1.6, 1, 16, {'top': (17, 2, 0), 'low': (17, 2, .5), 'fin_l': (18, 2, 0), 'fin_r': (18, 2, .5)}, (0, 0, 90))


def seahorse():
    m = Model('seahorse')
    r = AMBER
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 7, 0), 'root')
    m.box('body', -1.5, 5, -1.5, 3, 5, 3, r, 'plate'); m.box('body', -1, 9.5, -1, 2, 2, 2, r, 'plate')
    m.bone('head', (0, 11, 0), 'body'); m.box('head', -1.5, 11, -2, 3, 3, 3, r, 'plate', marks={'left': dots((20, 12, 6), (1, 1)), 'right': dots((20, 12, 6), (1, 1))}); m.box('head', -.5, 11.5, -5, 1, 1, 3, r); m.box('head', -.5, 14, -1, 1, 2, 1, ROSE); m.box('head', -.5, 13, 1, 1, 2, 1, ROSE)
    m.bone('fin', (0, 7, 1.5), 'body'); m.box('fin', -.5, 6, 1.5, 1, 3, 2, ROSE, 'glow')
    m.bone('tail', (0, 5, 0), 'body'); m.box('tail', -1, 2, -1, 2, 3, 2, r, 'plate'); m.bone('tail2', (0, 2, 0), 'tail', (-30, 0, 0)); m.box('tail2', -.5, 0, -.5, 1, 2, 1, r); m.box('tail2', -.5, 0, -2.5, 1, 1, 2, r)
    m.anim('idle', 2, True, body={'position': [(0, 0, 0, 0), (.5, 0, .7, 0), (1, 0, 0, 0)]}, tail=sway(8, 0, 0), tail2=sway(12, .2, 0), head=sway(4, .3, 0), fin=sway(30, 0, 1))
    m.anim('walk', 1, True, body=rot((0, 14, 0, 0), (.5, 18, 0, 0), (1, 14, 0, 0)), tail=sway(14, 0, 0), tail2=sway(18, .2, 0), fin=sway(45, 0, 1))
    m.anim('hurt', .3, False, body=rot((0, 0, 0, 0), (.4, -20, 0, 0), (1, 0, 0, 0))); m.anim('death', .8, False, root=rot((0, 0, 0, 0), (1, 0, 0, 90)))


def lanternfish():
    m = Model('lanternfish')
    spots = {(x, 3): GLOW[4] for x in range(0, 8, 2)}
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 3, 0), 'root'); m.bone('head', (0, 3, -3), 'body')
    m.box('body', -1, 1, -3, 2, 4, 6, ABYSS, 'plate', marks={'left': spots, 'right': spots}); m.box('head', -1, 1, -6, 2, 4, 3, ABYSS, 'plate', marks={f: dots(LUMA[5], (1, 1)) for f in ('left', 'right')}); m.box('head', -.5, .5, -6.5, 1, 1, 1, GLOW, 'glow')
    m.box('body', -.5, 5, -1, 1, 1, 3, LUMA, 'glow')
    m.bone('tail', (0, 3, 3), 'body'); m.box('tail', -.5, 2, 3, 1, 2, 2, ABYSS); m.box('tail', -.5, 1, 5, 1, 4, 2, LUMA, 'glow')
    swim(m, ['tail'], 1.2, .5, 1, 30, {'body': (6, 1, .3)}, (0, 0, 90))


def reefcrab():
    m = Model('reefcrab')
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 4, 0), 'root'); m.bone('head', (0, 5, -3), 'body')
    m.box('body', -5, 3, -3, 10, 4, 7, CORAL, 'plate', marks={'up': dots(CORAL[5], (2, 2), (7, 2), (4, 4), (5, 4), (3, 5), (6, 5))}); m.box('body', -4, 2, -2, 8, 1, 5, SUCKER)
    for e in (-1, 1):
        m.box('head', e * 2 - .5, 6.5, -4, 1, 2, 1, CORAL); m.box('head', e * 2 - .5, 8, -4.5, 1, 1, 1, CLOTH_BLACK)
    w = {}
    for s, e in (('l', 1), ('r', -1)):
        a = m.bone('claw_' + s, (e * 5, 5, -2), 'body', (0, e * 24, 0)); big = 1 if e > 0 else 0
        m.box(a, 5 if e > 0 else -8, 4, -4, 3, 2, 2, CORAL); m.box(a, (6 if e > 0 else -9) - big, 3 - big, -10 - big, 3 + big, 3 + big, 6 + big, CORAL, 'plate'); m.box(a, 7 if e > 0 else -8, 6, -11, 1, 1, 5, BONE)
        for i in range(3):
            z = -1 + i * 2
            b = m.bone(f'leg_{s}{i}', (e * 5, 4, z), 'root', (0, 0, -e * 24)); m.box(b, 5 if e > 0 else -9, 3.5, z, 4, 1, 1, CORAL); k = m.bone(f'shin_{s}{i}', (e * 9, 4, z), b, (0, 0, e * 78)); m.box(k, 9 if e > 0 else -13, 3.5, z, 4, 1, 1, CORAL)
            p = 1 if (i + (e > 0)) % 2 else -1
            w[b] = rot((0, 0, p * 18, 0), (.25, 0, 0, -e * 16 * (p > 0)), (.5, 0, -p * 18, 0), (.75, 0, 0, -e * 16 * (p < 0)), (1, 0, p * 18, 0))
    m.anim('idle', 2.6, True, claw_l=rot((0, 0, 0, 0), (.4, -10, 0, 0), (1, 0, 0, 0)), claw_r=rot((0, 0, 0, 0), (.7, -12, 0, 0), (1, 0, 0, 0)), body={'position': [(0, 0, 0, 0), (.5, 0, -.4, 0), (1, 0, 0, 0)]})
    m.anim('walk', .5, True, **w)
    m.anim('attack', .4, False, claw_l=rot((0, 0, 0, 0), (.3, -40, 0, 0), (.6, 10, -20, 0), (1, 0, 0, 0)), claw_r=rot((0, 0, 0, 0), (.3, -40, 0, 0), (.6, 10, 20, 0), (1, 0, 0, 0)))
    m.anim('hurt', .3, False, body=rot((0, 0, 0, 0), (.4, -14, 0, 0), (1, 0, 0, 0))); m.anim('death', .8, False, root={'rotation': [(0, 0, 0, 0), (1, 0, 0, 180)], 'position': [(0, 0, 0, 0), (1, 0, 7, 0)]})


# ================================================================ the others
def shark(name, r, hammer=False, stripes=False):
    m = Model(name)
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 8, 0), 'root'); m.bone('head', (0, 9, -10), 'body')
    bars = {f: {(x, y): r[1] for x in range(1, 16, 4) for y in range(0, 5)} for f in ('left', 'right')} if stripes else {}
    m.box('body', -5, 3, -10, 10, 11, 16, r, 'fur', marks=side(BELLY, 16, 11, 4, **bars))
    m.box('head', -4, 7, -20, 8, 6, 10, r, 'fur', marks={'left': dots((8, 8, 10), (6, 2), (7, 2)) | {(x, 5): BELLY[4] for x in range(10)}, 'right': dots((8, 8, 10), (2, 2), (3, 2)) | {(x, 5): BELLY[4] for x in range(10)}, 'down': {(x, y): SUCKER[1] for x in range(8) for y in range(10)}})
    m.box('head', -3.5, 6, -19.5, 7, 1, 1, BONE, 'crystal'); m.both('head', 'head', 2.5, 6, -19, 1, 1, 7, BONE, 'crystal')
    if hammer:
        m.box('head', -11, 8.5, -21, 22, 3, 5, r, 'fur', marks={'left': dots((8, 8, 10), (1, 1), (2, 1)), 'right': dots((8, 8, 10), (2, 1), (3, 1)), 'down': {(x, y): BELLY[4] for x in range(22) for y in range(5)}})
    else:
        m.box('head', -3, 8.5, -23, 6, 4, 3, r, 'fur', marks={'front': dots(r[0], (1, 2), (4, 2))})
    m.bone('jaw', (0, 6, -11), 'head'); m.box('jaw', -3, 4, -18, 6, 2, 8, BELLY, 'flat', marks={'up': {(x, y): KRAKEN[3] for x in range(1, 5) for y in range(1, 7)}}); m.box('jaw', -2.5, 6, -18, 5, 1, 1, BONE, 'crystal')
    for f in range(3):
        m.both('body', 'body', 4.6, 6, -8 + f * 2, 1, 4, 1, SHARK if r is not SHARK else TIGER, 'cloth')
    m.bone('dorsal', (0, 14, -2), 'body', (-24, 0, 0)); m.box('dorsal', -1, 13, -4, 2, 8 if not hammer else 10, 5, r, 'fur')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('fin_' + s, (e * 5, 5, -4), 'body', (0, -e * 28, -e * 22))
    m.both('fin_l', 'fin_r', 5, 4, -6, 11, 1, 6, r, 'fur')
    m.bone('tail', (0, 9, 6), 'body'); m.box('tail', -3, 5, 6, 6, 7, 9, r, 'fur', marks=side(BELLY, 9, 7, 2)); m.bone('tail2', (0, 9, 15), 'tail'); m.box('tail2', -1.5, 7, 15, 3, 4, 6, r, 'fur')
    b = m.bone('up', (0, 9, 20), 'tail2', (-38, 0, 0)); m.box(b, -.5, 9, 19, 1, 13, 4, r, 'fur'); b = m.bone('dn', (0, 9, 20), 'tail2', (34, 0, 0)); m.box(b, -.5, 1, 19, 1, 8, 4, r, 'fur')
    swim(m, ['body', 'tail', 'tail2'], 2.4, .95, 1, 15, {'head': (-6, 1, 0), 'fin_l': (5, 2, 0), 'fin_r': (-5, 2, 0)})
    bite(m)


def tigershark(): shark('tigershark', TIGER, stripes=True)
def hammerhead(): shark('hammerhead', SHARK, hammer=True)


def anglerfish():
    m = Model('anglerfish')
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 8, 0), 'root'); m.bone('head', (0, 8, -2), 'body')
    r = ramp('120c10', '221820', '352631', '4a3744', '624d5a', '83707b')
    m.box('body', -5, 3, -2, 10, 11, 10, r, 'stone'); m.box('head', -6, 7, -10, 12, 8, 9, r, 'stone', marks={'left': dots(LUMA[5], (5, 2), (6, 2), (5, 3)), 'right': dots(LUMA[5], (2, 2), (3, 2), (3, 3))})
    for x in (-5, -3, -1, 1, 3):
        m.box('head', x + .5, 3.5 if x % 4 else 4.5, -10, 1, 4 if x % 4 else 3, 1, BONE, 'crystal')
    m.bone('jaw', (0, 5, -2), 'head', (16, 0, 0)); m.box('jaw', -6.5, 1, -11, 13, 4, 10, r, 'stone', marks={'up': {(x, y): KRAKEN[2] for x in range(1, 12) for y in range(1, 9)}})
    for x in (-6, -4, -2, 1, 3, 5):
        m.box('jaw', x, 5, -11, 1, 5 if x in (-4, 3) else 3, 1, BONE, 'crystal')
    m.bone('rod', (0, 15, -5), 'head', (24, 0, 0)); m.box('rod', -.5, 15, -5, 1, 9, 1, r); m.bone('rod2', (0, 24, -5), 'rod', (62, 0, 0)); m.box('rod2', -.5, 24, -5, 1, 7, 1, r); m.box('rod2', -1.5, 30, -6, 3, 3, 3, GLOW, 'glow')
    m.box('body', -.5, 14, 1, 1, 3, 6, r, 'cloth'); m.bone('tail', (0, 8, 8), 'body'); m.box('tail', -2, 5, 8, 4, 6, 4, r, 'stone'); m.bone('tail2', (0, 8, 12), 'tail'); m.box('tail2', -.5, 3, 12, 1, 10, 5, r, 'cloth')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('fin_' + s, (e * 5, 7, 2), 'body', (0, -e * 35, 0))
    m.both('fin_l', 'fin_r', 5, 5, 2, 5, 4, 1, r, 'cloth')
    swim(m, ['tail', 'tail2'], 2.6, 1, 1, 24, {'rod': (7, 0, 0), 'rod2': (13, 0, .2), 'fin_l': (18, 1, 0), 'fin_r': (-18, 1, 0), 'jaw': (4, 0, 0)})
    bite(m, wide=30)


def volteel():
    m = Model('volteel')
    r = ramp('111a2b', '1b2a41', '283d5a', '395576', '527296', '7c9bbb')
    dash = {f: {(x, 2): VOLT[4] for x in range(0, 12, 3)} | {(x + 1, 3): VOLT[3] for x in range(0, 12, 3)} for f in ('left', 'right')}
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 8, -6), 'root'); m.bone('head', (0, 8, -8), 'body')
    m.box('head', -3, 5, -17, 6, 5, 9, r, 'plate', marks={'left': dots(VOLT[5], (7, 1), (7, 2)), 'right': dots(VOLT[5], (1, 1), (1, 2))}); m.bone('jaw', (0, 6, -9), 'head'); m.box('jaw', -2.5, 4, -16, 5, 2, 8, BELLY); m.box('jaw', -2, 6, -16, 4, 1, 1, BONE, 'crystal')
    m.box('body', -3.5, 4.5, -8, 7, 7, 9, r, 'plate', marks=dash); m.box('body', -.5, 11, -7, 1, 3, 8, VOLT, 'glow')
    last, chain = 'body', ['body']
    for i, (w, h) in enumerate(((6, 6), (5, 6), (4, 5), (3, 4))):
        z = 1 + i * 8
        b = m.bone(f'seg{i}', (0, 8, z), last)
        m.box(b, -w / 2, 8 - h / 2, z, w, h, 8, r, 'plate', marks=dash); m.box(b, -.5, 8 + h / 2, z, 1, 3 - i // 2, 8, VOLT, 'glow'); chain.append(b); last = b
    m.box(last, -.5, 4, 33, 1, 8, 5, VOLT, 'glow')
    swim(m, chain, 2.4, 1.1, 1, 13, {'head': (-9, 1, 0)})
    bite(m)
    m.anim('shock', 1.0, False, body=rot((0, 0, 0, 0), (.15, 0, 9, 0), (.3, 0, -9, 0), (.45, 0, 9, 0), (.6, 0, -9, 0), (1, 0, 0, 0)), jaw=rot((0, 0, 0, 0), (.3, 30, 0, 0), (1, 0, 0, 0)))


def deepdiver():
    """A diver in brass and canvas who has been down here for a long time."""
    m = Model('deepdiver')
    hip, top, _ = biped(m, (5, 11, 5), (10, 12, 6), (4, 12, 5), (0, 0, 0), CANVAS, kinds=('cloth',) * 4, gap=0, stoop=6)
    m.both('shin_l', 'shin_r', -.5, -.2, -3.5, 6, 3, 7, BRASS, 'plate'); m.box('torso', -5.5, hip - .5, -3.5, 11, 2, 7, WOOD, 'plate', marks={'front': dots(BRASS[4], (5, 0), (5, 1))}); m.box('torso', -6, top - 3, -4, 12, 4, 8, BRASS, 'plate')
    m.box('torso', -3, hip + 3, -4, 6, 5, 1, STEEL, 'plate'); m.box('torso', -4, hip + 2, 3, 8, 10, 4, BRASS, 'plate')
    m.box('head', -5, top, -5, 10, 10, 10, BRASS, 'plate', marks={'front': {**{(x, y): BRASS[1] for x in range(2, 8) for y in range(2, 8)}, **{(x, y): ABYSS[2] for x in range(3, 7) for y in range(3, 7)}, **dots(LUMA[4], (4, 4), (5, 5), (3, 5))}, 'left': {(x, y): ABYSS[1] for x in range(4, 7) for y in range(3, 6)}, 'right': {(x, y): ABYSS[1] for x in range(3, 6) for y in range(3, 6)}})
    m.box('head', -2, top + 10, -2, 4, 1, 4, BRASS, 'plate'); m.box('head', -1, top + 9, 4, 2, 3, 3, COPPER); m.box('head', -4.5, top + 8, -5.6, 3, 2, 1, SEA, 'fur')
    m.both('fore_l', 'fore_r', 4.8, top - 12.5, -3, 5, 4, 6, DEAD, 'stone')
    m.box('fore_r', -8, top - 12, -18, 1, 1, 24, STEEL); m.box('fore_r', -8.5, top - 12.5, -21, 2, 2, 3, STEEL, 'plate'); m.box('fore_r', -7.5 - 2, top - 11.5, -17, 4, 1, 1, STEEL)
    moves(m, 24, heavy=1.1)


def foreman():
    """The champion of the Deep Station: a walking pressure suit."""
    m = Model('foreman')
    r = ramp('2a2f27', '444c3e', '606a57', '7d8772', '9ba48f', 'bfc6b4')
    hip, top, _ = biped(m, (8, 13, 8), (18, 16, 13), (7, 20, 8), (0, 0, 0), r, kinds=('plate',) * 4, gap=2)
    m.box('torso', -10, top - 9, -8, 20, 10, 16, r, 'plate', marks={'front': {(x, y): AMBER[3] for x in range(3, 17, 4) for y in (8,)}}); m.box('torso', -7, hip + 3, 6, 14, 14, 6, COPPER, 'plate')
    m.both('torso', 'torso', 3, hip + 5, 11, 4, 14, 4, BRASS, 'plate')
    m.box('head', -7, top - 3, -10, 14, 13, 14, BRASS, 'plate', marks={'front': {**{(x, y): STEEL[1] for x in range(2, 12) for y in range(3, 11)}, **{(x, y): AMBER[4] for x in range(3, 11) for y in range(4, 10) if x not in (5, 8)}}}); m.box('head', -3, top + 10, -5, 6, 2, 6, STEEL, 'plate'); m.box('head', -2, top + 12, -4, 4, 2, 4, AMBER, 'glow')
    m.both('arm_l', 'arm_r', 8, top - 6, -5, 9, 8, 10, r, 'plate'); m.both('fore_l', 'fore_r', 8, top - 20, -5, 9, 8, 10, r, 'plate')
    for x in (8, 11, 14):
        m.box('fore_l', x, top - 26, -3 if x != 11 else 1, 3, 7, 3, STEEL, 'plate')
    m.box('fore_r', -16, top - 24, -6, 7, 6, 12, COPPER, 'plate'); d = m.bone('drill', (-12.5, top - 24, 0), 'fore_r')
    for k, w in enumerate((6, 4, 2)):
        m.box(d, -12.5 - w / 2, top - 28 - k * 4, -w / 2, w, 4, w, STEEL, 'crystal')
    m.both('shin_l', 'shin_r', .5, 0, -6, 9, 4, 12, STEEL, 'plate')
    moves(m, 18, heavy=1.5, twohand=True)


# ================================================================ the two great ones
def kraken():
    m = Model('kraken')
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 22, 0), 'root'); m.bone('head', (0, 22, 0), 'body'); m.bone('mantle', (0, 30, 3), 'body', (-22, 0, 0))
    spots = {f: {(x, y): KRAKEN[5] for x, y in ((3, 4), (4, 4), (9, 7), (14, 3), (13, 10), (6, 13), (17, 14), (10, 17), (3, 19), (15, 20), (16, 20))} for f in ('front', 'back', 'left', 'right')}
    m.box('mantle', -11, 30, -8, 22, 24, 21, KRAKEN, 'fur', marks=spots); m.box('mantle', -9, 54, -6, 18, 8, 17, KRAKEN, 'fur'); m.box('mantle', -6, 62, -3, 12, 5, 11, KRAKEN, 'fur')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('fin_' + s, (e * 11, 48, 3), 'mantle')
    m.both('fin_l', 'fin_r', 11, 40, 2, 10, 16, 2, KRAKEN, 'cloth'); m.both('fin_l', 'fin_r', 21, 44, 2, 4, 8, 2, KRAKEN, 'cloth')
    eye = {(x, y): AMBER[4] for x in range(1, 6) for y in range(1, 5)} | {(3, y): (10, 5, 8) for y in range(1, 5)} | {(2, 2): AMBER[5]}
    m.box('head', -10, 16, -10, 20, 14, 18, KRAKEN, 'fur')
    for e in (-1, 1):
        m.box('head', e * 8 - 3.5, 20, -13, 7, 6, 4, KRAKEN, 'plate', marks={'front': eye}); m.box('head', e * 8 - 4, 26, -13.5, 8, 2, 5, KRAKEN, 'plate')
    m.bone('jaw', (0, 17, -8), 'head'); m.box('head', -3, 15, -13, 6, 5, 4, BONE, 'plate'); m.box('head', -1.5, 13, -15, 3, 4, 3, BONE, 'plate'); m.box('jaw', -2.5, 11, -12, 5, 4, 4, BONE, 'plate')
    wave, reach, crush = {}, {}, {}
    for i in range(8):
        a = (i + .5) / 8 * TAU
        yaw = -math.degrees(a)
        x, z = math.cos(a) * 7, math.sin(a) * 7
        # Each arm points along +x of its own bone, turned about the middle.
        b0 = m.bone(f'arm{i}', (0, 16, 0), 'body', (0, yaw, 0))
        b1 = m.bone(f'arm{i}a', (6, 16, 0), b0, (0, 0, 34)); b2 = m.bone(f'arm{i}b', (18, 16, 0), b1, (0, 0, -28)); b3 = m.bone(f'arm{i}c', (30, 16, 0), b2, (0, 0, -30))
        suck = {'down': {(x, y): SUCKER[4] for x in range(1, 12, 3) for y in (1, 3)}}
        m.box(b1, 5, 13, -3, 14, 6, 6, KRAKEN, 'fur', marks={'down': {(x, y): SUCKER[4] for x in range(1, 14, 3) for y in (1, 4)}}); m.box(b2, 18, 13.5, -2.5, 13, 5, 5, KRAKEN, 'fur', marks=suck); m.box(b3, 30, 14.5, -1.5, 13, 3, 3, KRAKEN, 'fur', marks={'down': {(x, 1): SUCKER[4] for x in range(1, 13, 2)}})
        wave[b1] = (7, 2, i * .13); wave[b2] = (12, 2, i * .13 + .15); wave[b3] = (20, 2, i * .13 + .3)
        reach[b1] = rot((0, 0, 0, 0), (.3, 0, 0, -50), (.55, 0, 0, 30), (.8, 0, 0, 20), (1, 0, 0, 0)); reach[b2] = rot((0, 0, 0, 0), (.3, 0, 0, -30), (.55, 0, 0, 24), (1, 0, 0, 0))
        crush[b1] = rot((0, 0, 0, 0), (.3, 0, 0, 56), (.7, 0, 0, 60), (1, 0, 0, 0)); crush[b2] = rot((0, 0, 0, 0), (.3, 0, 0, 40), (.7, 0, 0, 44), (1, 0, 0, 0)); crush[b3] = rot((0, 0, 0, 0), (.3, 0, 0, 50), (1, 0, 0, 0))
    for n, length, k in (('idle', 3.6, .8), ('walk', 1.8, 1.5)):
        m.anim(n, length, True, mantle={'rotation': [(0, 0, 0, 0), (.5, 5 * k, 0, 0), (1, 0, 0, 0)]}, fin_l=sway(14 * k, 0, 1), fin_r=sway(-14 * k, 0, 1), **{b: sway(v * k, lag, ax) for b, (v, ax, lag) in wave.items()})
    m.anim('attack', .7, False, **reach); m.anim('slam', 1.3, False, **reach, mantle=rot((0, 0, 0, 0), (.3, -20, 0, 0), (.55, 18, 0, 0), (1, 0, 0, 0)))
    m.anim('grab', 1.5, False, **crush); m.anim('roar', 1.6, False, jaw=rot((0, 0, 0, 0), (.25, 40, 0, 0), (.8, 36, 0, 0), (1, 0, 0, 0)), mantle=rot((0, 0, 0, 0), (.3, -18, 0, 0), (.7, -14, 4, 0), (1, 0, 0, 0)), **{b: rot((0, 0, 0, 0), (.3, 0, 0, -34), (.8, 0, 0, -30), (1, 0, 0, 0)) for b in wave if b.endswith('a')})
    m.anim('ink', 1.2, False, mantle=rot((0, 0, 0, 0), (.3, -26, 0, 0), (.5, 24, 0, 0), (1, 0, 0, 0)), **{b: rot((0, 0, 0, 0), (.4, 0, 0, 40), (1, 0, 0, 0)) for b in wave if b.endswith('b')})
    m.anim('hurt', .3, False, mantle=rot((0, 0, 0, 0), (.4, -9, 0, 5), (1, 0, 0, 0))); m.anim('death', 1.0, False, root={'position': [(0, 0, 0, 0), (1, 0, -14, 0)], 'rotation': [(0, 0, 0, 0), (1, 50, 0, 20)]})
    m.anim('rise', 2.4, False, root={'position': [(0, 0, -50, 0), (.75, 0, 0, 0), (1, 0, 0, 0)]})


def tentacle():
    """One arm of the Kraken that comes out of the ground."""
    m = Model('tentacle')
    m.bone('root', (0, 0, 0)); last, y, chain = 'root', 0, []
    m.box('root', -7, -3, -7, 14, 4, 14, KRAKEN, 'fur')
    for i, (w, h) in enumerate(((10, 12), (9, 12), (7, 11), (5, 10), (3, 10))):
        b = m.bone('head' if i == 4 else f'seg{i}', (0, y, 0), last, (0, 0, 0) if not i else ((-1) ** i * 7, 0, 5))
        m.box(b, -w / 2, y, -w / 2, w, h, w, KRAKEN, 'fur', marks={'front': {(x, k): SUCKER[4] for x in ((1, 2, w - 3, w - 2) if w > 5 else (1,)) for k in range(1, h, 3)}}); chain.append(b); last, y = b, y + h
    for n, length, k in (('idle', 2.6, 1), ('walk', 1.6, 1.5)):
        m.anim(n, length, True, **{b: {'rotation': [(t / 8, 7 * k * math.sin(TAU * (t / 8 - i * .12)), 0, 9 * k * math.cos(TAU * (t / 8 - i * .12)) - 9 * k * math.cos(TAU * i * .12)) for t in range(9)]} for i, b in enumerate(chain)})
    whip = lambda a, b: rot((0, 0, 0, 0), (.4, a, 0, 0), (.6, b, 0, 0), (1, 0, 0, 0))
    m.anim('attack', .7, False, **{b: whip(12, -24) for b in chain}); m.anims['slam'] = m.anims['attack']
    m.anim('hurt', .3, False, **{b: rot((0, 0, 0, 0), (.4, 0, 0, 9), (1, 0, 0, 0)) for b in chain[1:]}); m.anim('death', 1.0, False, root={'position': [(0, 0, 0, 0), (1, 0, -40, 0)]}); m.anim('rise', 1.2, False, root={'position': [(0, 0, -52, 0), (1, 0, 0, 0)]})


def empress():
    """The Pearl Empress: a woman to the waist, below it a long eel's tail, round her a shell."""
    m = Model('empress')
    silk = ramp('1b3a5e', '2a5a86', '3f82ab', '66b0cc', '9cd9e3', 'd7f6f5')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 24, 0), 'root'); m.bone('head', (0, 40, 0), 'torso')
    m.box('torso', -5, 24, -3, 10, 8, 6, silk, 'cloth'); m.box('torso', -6, 31, -3.5, 12, 8, 7, PEARL, 'plate', marks={'front': dots(ROSE[3], (5, 2), (6, 2), (5, 3), (6, 3))}); m.box('torso', -8, 37, -4, 16, 3, 8, PEARL, 'plate'); m.box('torso', -2, 39, -2, 4, 2, 4, PALE)
    m.box('head', -4, 40, -4, 8, 8, 8, PALE, 'flat', marks={'front': {**eyes(8, 3, 2, ROSE[4], (2, 1), PALE[1]), **dots(PALE[1], (3, 6), (4, 6))}}); m.box('head', -4.5, 41, -1, 9, 8, 6, silk, 'cloth'); m.box('head', -4, 28, 2, 8, 14, 3, silk, 'cloth')
    for k in range(7):  # the crown: a fan of shell
        b = m.bone(f'ray{k}', (0, 44, 1), 'head', (0, 0, (k - 3) * 24)); m.box(b, -1.5, 49, 0, 3, 8 if k % 2 else 10, 2, PEARL, 'plate')
    m.box('head', -1.5, 47, -5, 3, 3, 2, ROSE, 'glow')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * 8, 38, 0), 'torso'); m.bone('fore_' + s, (e * 8, 30, 0), 'arm_' + s)
    m.both('arm_l', 'arm_r', 6, 30, -2, 4, 9, 4, PALE); m.both('arm_l', 'arm_r', 5.5, 37, -3, 6, 4, 6, PEARL, 'plate'); m.both('fore_l', 'fore_r', 6, 21, -2, 4, 9, 4, PALE); m.both('fore_l', 'fore_r', 5.5, 23, -2.5, 5, 4, 5, silk, 'cloth')
    m.box('fore_r', -8.5, 8, -1, 1, 38, 1, PEARL, 'crystal')  # a sceptre with a pearl
    m.box('fore_r', -10, 46, -2.5, 4, 4, 4, ROSE, 'glow'); m.box('fore_r', -11, 44, -1, 6, 2, 1, PEARL, 'plate')
    last, chain = 'root', []
    for i, (w, ln) in enumerate(((9, 9), (8, 10), (6, 10), (5, 10), (3, 9))):  # the tail goes down, then back
        y, z = (24 - 8 * min(i, 2), 0) if i < 2 else (6, (i - 2) * 10)
        b = m.bone(f'tail{i}', (0, 24 - i * 9 if i < 2 else 7, 0 if i < 2 else (i - 2) * 10 - 1), last)
        if i < 2:
            m.box(b, -w / 2, 24 - (i + 1) * 9, -w / 2 + i, w, 9, w, silk, 'plate')
        else:
            m.box(b, -w / 2, 7 - w / 2, (i - 2) * 10 - 1, w, w, 10, silk, 'plate'); m.box(b, -.5, 7 + w / 2, (i - 2) * 10, 1, 3, 9, ROSE, 'glow')
        chain.append(b); last = b
    m.both(last, last, 1, 6.5, 27, 7, 1, 8, ROSE, 'cloth')
    m.bone('halo', (0, 34, 6), 'torso')
    for k in range(9):  # the great shell behind her
        b = m.bone(f'fan{k}', (0, 26, 7), 'halo', (0, 0, (k - 4) * 22)); m.box(b, -2.5, 34, 7, 5, 18 - abs(k - 4), 1, PEARL, 'cloth' if k % 2 else 'plate')
    m.bone('orbit', (0, 30, 0), 'root')
    for k in range(5):
        a = k / 5 * TAU
        m.box('orbit', round(math.cos(a) * 17) - 1, 27 + k % 2 * 5, round(math.sin(a) * 17) - 1, 3, 3, 3, PEARL, 'glow')
    moves(m, float_=True, heavy=1.1)
    for n in ('idle', 'walk'):
        m.anims[n]['bones'].update({b: {'rotation': {f'{round(t * m.anims[n]["animation_length"], 3)}': [0, round((6 + 5 * i) * math.sin(TAU * (t - i * .14)), 2), 0] for t in (0, .125, .25, .375, .5, .625, .75, .875, 1)}} for i, b in enumerate(chain[1:])})


BEASTS = [moonjelly, lumajelly, mantaray, bluewhale, sunfish, seahorse, lanternfish, reefcrab, tigershark, hammerhead, anglerfish, volteel, deepdiver, foreman, kraken, tentacle, empress]
for f in BEASTS:
    f()


def sheet(names, path):
    ims = []
    for n in names or MODELS:
        n, *p = n.split(':')
        ims.append(preview(MODELS[n], 35, -16, 6, *(p[0], float(p[1])) if p else ()))
    rows, x = [[]], 0
    for im in ims:
        im.thumbnail((470, 420))
        if x + im.width > 1900:
            rows.append([]); x = 0
        rows[-1].append(im); x += im.width + 6
    out = Image.new('RGB', (1900, sum(max(i.height for i in r) + 6 for r in rows)), (120, 140, 160))
    y = 0
    for r in rows:
        x = 0
        for im in r:
            out.paste(im, (x, y)); x += im.width + 6
        y += max(i.height for i in r) + 6
    out.save(path)


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n, m in MODELS.items():
        m.pack().save(f'{OUT}/{n}.png')
        assert len(m.bones) <= 64 and len(m.cubes) <= 512 and len(n) <= 11, n
        json.dump(m.geometry(), open(f'{OUT}/{n}.geo.json', 'w'), separators=(',', ':'))
        json.dump(m.animations(), open(f'{OUT}/{n}.animation.json', 'w'), separators=(',', ':'))
    if len(sys.argv) > 1:
        sheet(sys.argv[2:], sys.argv[1])
    print(len(MODELS), 'mobs', {n: (m.side, len(m.bones), len(m.cubes)) for n, m in MODELS.items()})
