#!/usr/bin/env python3
"""Shapes, pictures and movements of Wilderkin's animals (plugins/wilderkin/assets/mobs/). All of it is made
here, from boxes and colour ramps; nothing comes from another mod or from the game.

    python3 tools/wilderkin/animals.py [preview.png [name[:movement:share[:yaw:pitch]] ...]]

Besides what plays by itself, every animal has `graze`, `rest`, `call` and `glad`; four-legged ones
`dig`, some `stand`, `curl`, `roll` or `charge`.
"""
import json, math, os, sys

from kit import MODELS, Model, apart, bird, coat, common, egg, first, formula, held, join, net, noise, patches, quad, ramp, rear, rump, saddle, spots, still, stripes, swing, under, wave
from models import BLOOM, BONE, CLOUD, FLAME, GOLD, GREY, ICE, LEAF, MOSS, SNOW, STONE, STORM, VIOLET, biped, dots, moves, preview

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/wilderkin/assets/mobs')

FAWN = ramp('4a2d18', '6e4526', '935f36', 'b07a49', 'c89561', 'dcb383')
RED = ramp('4d2010', '74321a', '9c4824', 'bd6132', 'd67e47', 'eaa06a')
UMBER = ramp('20140d', '342116', '4a3020', '61412c', '7a553b', '967053')
SOOT = ramp('0d0c0e', '18171a', '252428', '343338', '47464c', '605f66')
CREAM = ramp('8d7c63', 'b09e81', 'cdbc9e', 'e2d4b9', 'f1e7d2', 'fbf6ea')
WHITE = ramp('8f959d', 'b3b9bf', 'd2d6da', 'e6e9eb', 'f4f5f6', 'ffffff')
DUST = ramp('5c4a34', '7f694b', '9f8662', 'bba17a', 'd1b993', 'e4d2b1')
TAWNY = ramp('6b4419', '936127', 'b98138', 'd19c4d', 'e2b569', 'f0cd8c')
SLATE = ramp('2d3036', '43474f', '5b606a', '757b86', '9197a1', 'afb4bc')
HIDE = ramp('3c3a3c', '555254', '6e6a6b', '878283', '9f9a9a', 'b8b3b2')
PINK = ramp('7c4a48', 'a0625e', 'c17f79', 'd99b94', 'eab7b0', 'f6d3cd')
ORANGE = ramp('6a2c08', '97440e', 'c46016', 'e07b22', 'f29a3e', 'fbbd6c')
OLIVE = ramp('23270f', '363c18', '4b5323', '626b30', '7b8541', '99a25b')
JADE = ramp('0f2f1a', '1b4c2a', '2b6c3c', '3f8d50', '5cad69', '86cb8b')
MOLE = ramp('2b221d', '40342c', '56473d', '6d5b4f', '867265', 'a08c7e')
SKY = ramp('123a5e', '1d5a8e', '2f7dbb', '4e9ed8', '7dbfec', 'b4defa')
TEAL = ramp('07302f', '0d4c49', '16706a', '25958b', '48b9ab', '86dccf')
BERRY = ramp('4c0d16', '741521', '9f212e', 'c5343e', 'df5a5d', 'f08e8a')
ROSE = ramp('8a3a4a', 'b25365', 'd47284', 'ea94a2', 'f6b6bf', 'fdd8dc')
HORN = ramp('3a2f22', '574733', '766247', '95805f', 'b39e7a', 'd0bd9a')
SUN = ramp('8a4e06', 'b8720c', 'dd961a', 'f4b730', 'ffd35a', 'ffeb9a')
DUSK = ramp('141a3a', '1f2a57', '2e3f7a', '4259a0', '6480c4', '95aee2')
GLOW = ramp('1c6a86', '2f9ab4', '54c6d8', '8de6ec', 'c5f8f6', 'f4ffff')
BLACK = SOOT
INK = (20, 16, 14)
DARK = (24, 20, 20)


def antlers(m, at, r, reach, points, bone='head', palm=False):
    """Beams that go up and out from the crown, with points on them."""
    y, z = at['crown'], at['hz1'] - 3
    for e in (1, -1):
        b = (e * (at['hw'] / 2 - 1), y - .5, z)
        lean = (-14, 0, e * 34)
        m.box(bone, b[0] - .5, b[1], b[2] - .5, 1, reach, 1, r, 'flat', rot=lean, about=b)
        if palm:
            m.box(bone, b[0] - (0 if e > 0 else 5), b[1] + reach - 4, b[2] - .5, 5, 7, 1, r, 'plate', rot=(-14, 0, e * 52), about=b)
        for k in range(points):
            up = reach * (.35 + .5 * k / max(1, points - 1))
            a = math.radians(34)
            p = (b[0] + e * math.sin(a) * up, b[1] + math.cos(a) * up, b[2] + math.sin(math.radians(14)) * up)
            n = max(2, reach // 2 - k)
            m.box(bone, p[0] - .5, p[1], p[2] - .5, 1, n, 1, r, 'flat', rot=(26 - 20 * k, 0, e * (4 + 6 * k)), about=p)


def horns(m, at, r, length, *, lean=-20, out=20, thick=2, bend=0, bone='head', back=3):
    y, z = at['crown'], at['hz1'] - back
    for e in (1, -1):
        b = (e * (at['hw'] / 2 - thick / 2), y - .5, z)
        m.box(bone, b[0] - thick / 2, b[1], b[2] - thick / 2, thick, length, thick, r, 'bark', rot=(lean, 0, e * out), about=b)
        if bend:
            a, o = math.radians(-lean), math.radians(out)
            p = (b[0] + e * math.sin(o) * length, b[1] + math.cos(a) * math.cos(o) * length, b[2] + math.sin(a) * length)
            t = max(1, thick - 1)
            m.box(bone, p[0] - t / 2, p[1] - .5, p[2] - t / 2, t, max(2, length * 2 // 3), t, r, 'bark', rot=(lean + bend, 0, e * out), about=p)


def tusks(m, at, n, thick=1, out=.5, rot=(0, 0, 0)):
    y, z = at['head'][0], at['lip']
    w = at['snout'][0] / 2
    for e in (1, -1):
        b = (e * (w + out - .5), y + 1, z + 1.5)
        m.box('head', b[0] - thick / 2, b[1], b[2] - thick / 2, thick, n, thick, BONE, 'flat', rot=(rot[0], 0, e * rot[2]), about=b)


# ================================================================ woods and meadows
def woods():
    dappled = lambda x, y, z: CREAM if y >= 3 and x in (1, 6) and z % 3 == 1 else None
    quad('doe', (8, 8, 15), (2, 11), FAWN, belly=CREAM, neck=(4, 8, 4, 32), head=(5, 5, 6), snout=(3, 3, 3, CREAM), ears=('side', 2, 4), tail=('stub', 3, WHITE), hoof=DARK, sway=32)

    def stag(m, at):
        antlers(m, at, HORN, 11, 3)
        m.box('neck', -3, at['top'] - 5, at['front'] - 1.5, 6, 8, 5, UMBER, 'fur', rot=(30, 0, 0), about=(0, at['top'] - 3, at['front'] + 2))
    quad('stag', (9, 9, 17), (2, 13), RED, belly=CREAM, neck=(4, 9, 5, 30), head=(6, 5, 7), snout=(3, 3, 3, UMBER), ears=('side', 2, 4), tail=('stub', 3, CREAM), hoof=DARK, extra=stag, sway=32)

    def moose(m, at):
        antlers(m, at, HORN, 8, 2, palm=True)
        m.box('neck', -1, at['end'][1] - 9, at['end'][2] - 1, 2, 5, 3, UMBER, 'fur')
    quad('moose', (12, 13, 22), (3, 17), UMBER, neck=(6, 8, 7, 52), head=(7, 7, 8), snout=(5, 5, 7, MOLE), ears=('side', 2, 4), tail=('stub', 3), sock=DUST, hump=3, extra=moose, size=1.15, sway=24)

    def boar(m, at):
        tusks(m, at, 3, rot=(-24, 0, 30))
        for i in range(5):
            m.box('torso', -1, at['top'] - .5, at['front'] + 1 + i * 3, 2, 3 - (i > 2), 2, SOOT, 'fur', rot=(-16, 0, 0), about=(0, at['top'], at['front'] + 1 + i * 3))
        m.box('neck', -1, at['crown'] - .5, at['hz1'] - 6, 2, 2, 6, SOOT, 'fur')
    m = quad('boar', (10, 10, 17), (3, 6), UMBER, neck=(8, 2, 8, 70), head=(8, 8, 8), snout=(4, 4, 5, MOLE), nose=(70, 44, 44), ears=('up', 3, 3), tail=('tuft', 4, UMBER, SOOT), sock=SOOT, extra=boar, sway=34)
    charge(m)
    st = lambda x, y, z: CREAM if y in (3, 5) else None
    quad('bison', (14, 15, 22), (4, 10), UMBER, neck=(12, 3, 12, 62), head=(9, 10, 9), snout=(6, 5, 3, SOOT), ears=('side', 2, 3), tail=('tuft', 9, UMBER, SOOT), hump=5, sock=SOOT, size=1.15, sway=26,
         extra=lambda m, at: (horns(m, at, HORN, 4, lean=0, out=62, bend=0), m.box('head', -3, at['head'][0] - 4, at['head'][1] + 1, 6, 5, 5, SOOT, 'fur'), m.box('torso', -8, at['ll'] + 3, -10, 16, 14, 10, MOLE, 'fur')))
    for c in MODELS['bison'].cubes:
        if c['bone'] == 'head' and c['r'] is UMBER:
            c['r'] = SOOT
        elif c['bone'] == 'head' and c['s'] == (6, 5, 3):
            c['r'] = MOLE
    charge(MODELS['bison'])

    def bear(m, at):
        rear(m, at['ll'], 22)
        for e in (1, -1):
            for s in (-1, 0, 1):
                m.box('leg_fl' if e > 0 else 'leg_fr', e * 4.1 + s * 1.4 - .5, 0, at['front'] - .6, 1, 1, 2, BONE, 'flat')
    quad('bear', (14, 13, 22), (5, 8), UMBER, neck=(10, 3, 9, 68), head=(9, 8, 8), snout=(5, 4, 4, FAWN), ears=('round', 3, 3), tail=('stub', 2), hump=3, hunter=True, white=(120, 74, 36), extra=bear, sway=28)
    quad('blackbear', (11, 11, 18), (4, 7), SOOT, neck=(8, 3, 8, 66), head=(8, 7, 7), snout=(4, 4, 3, FAWN), ears=('round', 3, 3), tail=('stub', 2), hunter=True, white=(120, 74, 36), extra=lambda m, at: rear(m, at['ll'], 18), sway=28)
    mask = {'front': {**{(x, 2): SOOT[1] for x in range(8)}, **{(x, 3): SOOT[1] for x in (0, 1, 2, 5, 6, 7)}, **{(x, 1): GREY[5] for x in (0, 1, 2, 5, 6, 7)}, (1, 2): (250, 250, 250), (6, 2): (250, 250, 250)}, 'left': {(0, 2): SOOT[1], (1, 2): SOOT[1]}, 'right': {(6, 2): SOOT[1], (5, 2): SOOT[1]}}
    m = quad('raccoon', (8, 8, 13), (2, 5), GREY, neck=(6, 1, 6, 60), head=(8, 7, 7), snout=(3, 3, 3, WHITE), ears=('up', 3, 3, SOOT), tail=('bushy', 11, GREY, SOOT, SOOT), sock=SOOT, face=mask, size=.75, sway=36)
    rear(m, 5, 13, 70)
    band = {'front': {(x, y): SOOT[1] for x in (1, 2, 6, 7) for y in range(1, 7)}, 'up': {(x, y): SOOT[1] for x in (1, 2, 6, 7) for y in range(8)}}
    quad('badger', (10, 7, 15), (3, 3), GREY, belly=SOOT, pattern=under(SOOT, 2), neck=(7, 1, 6, 70), head=(9, 6, 8), snout=(4, 3, 4, WHITE), ears=('round', 2, 2, SOOT), tail=('stub', 3, WHITE), sock=SOOT, legs=SOOT, face={'front': {**{(x, y): WHITE[4] for x in range(9) for y in range(6)}, **band['front'], (2, 2): (250, 250, 250), (6, 2): (250, 250, 250)}, 'up': {**{(x, y): WHITE[4] for x in range(9) for y in range(8)}, **band['up']}}, size=.8, sway=36)

    def skunk(m, at):
        m.bones['tail']['rot'] = (42, 0, 0)
    line = lambda x, y, z: WHITE if y >= 5 and x in (1, 2, 5, 6) else None
    m = quad('skunk', (8, 7, 13), (2, 4), SOOT, pattern=line, neck=(5, 1, 5, 60), head=(6, 5, 6), snout=(3, 2, 2, SOOT), ears=('round', 2, 2), tail=('bushy', 12, SOOT, WHITE), extra=skunk, face={'up': {(x, y): WHITE[4] for x in (2, 3) for y in range(6)}, 'front': {(2, 0): WHITE[4], (3, 0): WHITE[4], (2, 1): WHITE[4], (3, 1): WHITE[4]}}, size=.72, sway=36)
    m.anim('spray', 1.4, False, torso={'rotation': still((.25, 24, 0, 0), (.8, 24, 0, 0)), 'position': still((.25, 0, 2, 0), (.8, 0, 2, 0))}, **{b: {'rotation': still((.25, 24, 0, 0), (.8, 24, 0, 0)), 'position': still((.25, 0, 4.5, 0), (.8, 0, 4.5, 0))} for b in ('leg_bl', 'leg_br')}, tail={'rotation': still((.25, 40, 0, 0), (.4, 40, 14, 0), (.6, 40, -14, 0), (.8, 40, 0, 0))})

    def spines(r, n, long, back=-62):
        def f(m, at):
            for i in range(n):
                for x in range(-2, 3):
                    if (i + x) % 2 == 0:
                        z = at['front'] + 2 + i * 1.6
                        b = (x * at['bw'] / 5.2, at['top'] - .6 - abs(x) * .5, z)
                        m.box('quills', b[0] - .5, b[1], b[2] - .5, 1, long - abs(x) % 2, 1, r, 'flat', rot=(back + i * 2, 0, x * 16), about=b)
        return lambda m, at: (m.bone('quills', (0, at['top'], 0), 'torso'), f(m, at))
    prick = lambda x, y, z: (BONE if (x + y + z) % 3 == 0 else UMBER) if y >= 2 and z >= 1 else None
    m = quad('hedgehog', (10, 8, 12), (2, 2), FAWN, pattern=prick, neck=(6, 0, 5, 40), head=(6, 5, 4), snout=(3, 3, 3, CREAM), ears=('round', 2, 2), tail=None, extra=spines(DUST, 7, 3), size=.55, sway=40)
    ball(m, 10)
    m = quad('porcupine', (11, 9, 15), (3, 3), SOOT, pattern=None, neck=(7, 1, 6, 60), head=(7, 6, 6), snout=(4, 3, 2, MOLE), ears=('round', 2, 2), tail=('stub', 3, SOOT), extra=spines(ramp('2a2522', '514a44', '8b8378', 'c0b8aa', 'e6e0d4', 'ffffff'), 9, 7), size=.8, sway=36)
    m.anim('bristle', 1.2, False, quills={'rotation': still((.2, 36, 0, 0), (.4, 30, 0, 4), (.6, 36, 0, -4), (.8, 36, 0, 0)), 'position': still((.2, 0, 1, -3), (.8, 0, 1, -3))}, torso={'position': still((.2, 0, -1, 0), (.8, 0, -1, 0))})

    def bush(m, at):  # the tail stands up behind its back
        m.bone('tail', (0, at['ll'] + 1, at['back']), 'torso')
        m.box('tail', -2, at['ll'] + 1, at['back'] - 1, 4, 8, 4, RED, 'fur'); m.box('tail', -2.5, at['ll'] + 7, at['back'], 5, 6, 5, RED, 'fur', marks=coat(5, 6, 5, 'fur', lambda x, y, z: ORANGE if z > 2 else None)); rear(m, 3, 9, 74)
    quad('squirrel', (6, 6, 9), (2, 3), RED, belly=CREAM, neck=(4, 1, 4, 30), head=(5, 5, 5), snout=(3, 2, 1, CREAM), ears=('up', 2, 3), tail=None, extra=bush, size=.55, sway=44)

    def flat(m, at):
        m.box('head', -1, at['head'][0] - .6, at['lip'] + .4, 2, 2, 1, ORANGE, 'flat'); rear(m, at['ll'], 15, 66)
    paddle = ramp('17110d', '261c16', '372a21', '4a3a2f', '5f4c3f', '766153')
    quad('beaver', (10, 9, 15), (3, 3), UMBER, belly=FAWN, neck=(7, 1, 7, 60), head=(7, 7, 7), snout=(5, 4, 2, FAWN), ears=('round', 2, 2), tail=('flat', 9, paddle), extra=flat, size=.8, sway=34)
    quad('otter', (7, 6, 17), (2, 4), UMBER, belly=CREAM, neck=(5, 4, 5, 60), head=(6, 5, 6), snout=(4, 3, 2, CREAM), ears=('round', 2, 1), tail=('thick', 11), extra=lambda m, at: rear(m, at['ll'], 17, 70), size=.8, sway=38)
    quad('lynx', (8, 9, 16), (3, 9), DUST, pattern=spots(UMBER, .2), belly=CREAM, neck=(5, 3, 6, 56), head=(7, 6, 6), snout=(4, 3, 2, WHITE), ears=('up', 3, 4), tail=('stub', 3, SOOT), hunter=True, extra=lambda m, at: (m.both('head', 'head', 2.4, at['crown'] + 3, at['hz1'] - 3, 1, 2, 1, SOOT), m.both('head', 'head', 3, at['head'][0] - 1.5, at['hz1'] - 4, 1, 4, 2, CREAM, 'fur')), size=.9, sway=32)


def charge(m):
    m.anim('charge', .5, True, neck={'rotation': held(26, 0, 0)}, torso={'rotation': [(0, 3, 0, 0), (.5, -3, 0, 0), (1, 3, 0, 0)]})
    m.anim('paw', 1.2, False, neck={'rotation': still((.15, 24, 0, 0), (.85, 24, 0, 0))}, leg_fr={'rotation': still((.2, -34, 0, 0), (.35, 26, 0, 0), (.5, -34, 0, 0), (.65, 26, 0, 0), (.8, -34, 0, 0))}, torso={'position': still((.2, 0, -.6, 1), (.85, 0, -.6, 1))})


def ball(m, w):
    """Rolled up: head and legs drawn in."""
    m.anim('curl', 2.0, True, torso={'position': [(0, 0, -2, 0), (.5, 0, -1.8, 0), (1, 0, -2, 0)], 'scale': held(1.05, 1.1, .92)}, head={'rotation': held(70, 0, 0), 'position': held(0, -1, 5), 'scale': held(.8, .8, .8)}, **{b: {'scale': held(.5, .1, .5), 'position': held(0, 1, 0)} for b in ('leg_fl', 'leg_fr', 'leg_bl', 'leg_br')})


# ================================================================ grasslands
def plains():
    quad('zebra', (10, 10, 20), (3, 12), WHITE, pattern=stripes(SOOT, 4, 2, 0, .35, 2), neck=(5, 9, 7, 30), head=(6, 6, 8), snout=(5, 5, 4, SOOT), ears=('up', 2, 3), tail=('tuft', 9, WHITE, SOOT), mane=SOOT, hoof=DARK, sway=30, legs=WHITE)
    striped_legs(MODELS['zebra'], SOOT, 3)
    quad('gazelle', (7, 7, 13), (2, 11), TAWNY, pattern=first(lambda x, y, z: CREAM if y < 2 else SOOT if y == 2 and 1 < z < 12 else None), neck=(3, 7, 4, 26), head=(5, 5, 5), snout=(3, 3, 3, CREAM), ears=('side', 2, 3), tail=('stub', 3, SOOT), hoof=DARK, extra=lambda m, at: horns(m, at, SOOT, 7, lean=-24, out=10, thick=1, bend=30), sway=36)

    def giraffe(m, at):
        for e in (1, -1):
            m.box('head', e * 2 - .5, at['crown'], at['hz1'] - 3, 1, 3, 1, TAWNY); m.box('head', e * 2 - 1, at['crown'] + 3, at['hz1'] - 3.5, 2, 2, 2, SOOT, 'fur')
    quad('giraffe', (11, 12, 17), (3, 22), ORANGE, pattern=net(CREAM, 5, 3, .55), neck=(5, 25, 5, 16), head=(6, 6, 8), snout=(4, 4, 4, CREAM), ears=('side', 2, 4), tail=('tuft', 9, ORANGE, SOOT), mane=UMBER, sock=CREAM, hoof=DARK, extra=giraffe, size=1.2, sway=20, legs=TAWNY)

    def elephant(m, at):
        hy, hz = at['head']
        m.bone('trunk', (0, hy + 4, hz), 'head')
        for i, (n, k) in enumerate(((5, 7), (4, 7), (3, 7))):
            m.box('trunk', -n / 2, hy + 4 - 7 * (i + 1), hz - 4 + i * .6, n, k, n, SLATE, 'cloth')
        for e in (1, -1):
            b = m.bone('ear_l' if e > 0 else 'ear_r', (e * 6, hy + 11, hz + 8), 'head', (0, e * 24, 0))
            m.box(b, 6 if e > 0 else -15, hy - 1, hz + 7, 9, 13, 1, SLATE, 'fur', marks={'front': {(x, y): PINK[1] for x in range(2, 7) for y in range(3, 10)}})
            m.box('head', e * 4 - 1, hy - 3, hz - 7, 2, 2, 9, BONE, 'plate', rot=(-14, -e * 6, 0), about=(e * 4, hy - 2, hz))
        flap = lambda e: {'rotation': still((.1, 0, e * 26, 0), (.2, 0, 0, 0), (.3, 0, e * 26, 0), (.4, 0, 0, 0))}
        m.idle_more = dict(ear_l=flap(1), ear_r=flap(-1), trunk={'rotation': still((.3, 6, 0, 8), (.7, 6, 0, -8))})
    m = quad('elephant', (20, 20, 28), (7, 15), HIDE, kind='cloth', neck=(12, 5, 12, 50), head=(12, 13, 11), ears=None, tail=('tuft', 12, HIDE, SOOT), extra=elephant, size=1.3, sway=18, eye=(30, 22, 18))
    more(m, 'idle', **m.idle_more)
    m.anim('trumpet', 1.8, False, neck={'rotation': still((.2, -14, 0, 0), (.8, -14, 0, 0))}, trunk={'rotation': still((.2, -118, 0, 0), (.4, -128, 0, 6), (.6, -128, 0, -6), (.8, -118, 0, 0))}, ear_l={'rotation': still((.3, 0, -30, 0), (.8, 0, -30, 0))}, ear_r={'rotation': still((.3, 0, 30, 0), (.8, 0, 30, 0))})
    m.anim('graze', 4.0, False, neck={'rotation': still((.15, 12, 0, 0), (.85, 12, 0, 0))}, trunk={'rotation': still((.15, -8, 0, 0), (.3, -4, 0, 10), (.45, 62, 0, 0), (.6, 62, 0, 0), (.75, -6, 0, -8), (.85, -8, 0, 0))})
    m.anim('shower', 2.4, False, trunk={'rotation': still((.15, 30, 0, 0), (.3, 30, 0, 0), (.5, -140, 0, 0), (.8, -140, 0, 0))})
    charge(m)

    def rhino(m, at):
        hy, hz = at['head']
        m.box('head', -1.5, hy + 5, at['lip'], 3, 8, 3, HORN, 'bark', rot=(-22, 0, 0), about=(0, hy + 5, at['lip'] + 1)); m.box('head', -1, hy + 6, hz + 1, 2, 4, 2, HORN, 'bark', rot=(-14, 0, 0), about=(0, hy + 6, hz + 2))
        m.box('torso', -8.5, at['ll'] + 2, -4, 17, 13, 1, SLATE, 'plate'); m.box('torso', -8.5, at['ll'] + 2, 6, 17, 13, 1, SLATE, 'plate')
    m = quad('rhino', (16, 15, 26), (5, 9), SLATE, kind='stone', neck=(11, 3, 11, 72), head=(9, 9, 10), snout=(7, 6, 6, SLATE), ears=('up', 3, 4), tail=('tuft', 7, SLATE, SOOT), extra=rhino, size=1.15, sway=26)
    charge(m)

    def hippo(m, at):
        hy, hz = at['head']
        m.bone('jaw', (0, hy + 1, at['hz1'] - 3), 'head'); m.box('jaw', -6, hy - 3, at['lip'] + .5, 12, 4, 15, PINK, 'fur')
        for e in (1, -1):
            m.box('jaw', e * 4 - 1, hy + .5, at['lip'] + 1, 2, 3, 2, BONE, 'plate')
    m = quad('hippo', (18, 15, 25), (5, 6), MOLE, kind='cloth', belly=PINK, neck=(12, 2, 11, 70), head=(10, 9, 9), snout=(12, 6, 7, MOLE), ears=('round', 2, 2), tail=('thin', 4), extra=hippo, size=1.15, sway=28, nose=(70, 50, 48))
    m.anim('yawn', 2.2, False, neck={'rotation': still((.3, -14, 0, 0), (.7, -14, 0, 0))}, head={'rotation': still((.3, -26, 0, 0), (.7, -26, 0, 0))}, jaw={'rotation': still((.3, 52, 0, 0), (.7, 52, 0, 0))})
    more(m, 'attack', jaw={'rotation': still((.3, 44, 0, 0), (.6, 0, 0, 0))}, head={'rotation': still((.3, -20, 0, 0), (.6, 6, 0, 0))})

    def mane(m, at):
        hy, hz = at['head']
        m.box('neck', -7, hy - 5, hz + 3, 14, 15, 5, UMBER, 'fur'); m.box('neck', -6, hy - 6, hz + 7, 12, 15, 5, RED, 'fur'); m.box('head', -5, hy + 7, hz + 1.5, 10, 2, 4, UMBER, 'fur')
    cat = dict(neck=(6, 4, 7, 58), snout=(4, 4, 3, CREAM), ears=('round', 3, 3), hunter=True, belly=CREAM, sway=30)
    m = quad('lion', (11, 11, 21), (4, 10), TAWNY, head=(8, 8, 7), tail=('tuft', 12, TAWNY, UMBER), extra=mane, **cat)
    m = quad('lioness', (10, 10, 20), (4, 10), TAWNY, head=(8, 7, 7), tail=('tuft', 12, TAWNY, UMBER), **cat)
    quad('hyena', (10, 10, 17), (3, 9), DUST, pattern=spots(UMBER, .26, 4), neck=(6, 5, 7, 52), head=(7, 7, 6), snout=(5, 4, 4, SOOT), ears=('round', 3, 4), tail=('bushy', 6, UMBER, SOOT), mane=UMBER, hunter=True, white=(230, 170, 60), sock=UMBER, sway=32, size=.9)
    quad('cheetah', (8, 8, 18), (2, 11), TAWNY, pattern=spots(SOOT, .3, 9, 2), neck=(4, 4, 5, 50), head=(6, 6, 6), snout=(3, 3, 2, CREAM), ears=('round', 2, 2), tail=('cat', 14, TAWNY, SOOT), hunter=True, belly=CREAM, sway=36, face={'front': {(1, 3): SOOT[1], (4, 3): SOOT[1], (1, 4): SOOT[1], (4, 4): SOOT[1]}})

    def warts(m, at):
        tusks(m, at, 4, rot=(-20, 0, 40)); m.both('head', 'head', 3.5, at['head'][0] + 2, at['head'][1], 1, 2, 2, MOLE)
    m = quad('warthog', (9, 9, 15), (3, 7), MOLE, neck=(7, 2, 7, 66), head=(7, 7, 8), snout=(5, 4, 5, MOLE), ears=('up', 2, 3), tail=('tuft', 6, MOLE, SOOT), mane=RED, extra=warts, size=.9, sway=36, nose=(80, 52, 50))
    charge(m)
    m = quad('meerkat', (6, 5, 11), (2, 4), DUST, belly=CREAM, pattern=stripes(FAWN, 3, 1, 3), neck=(4, 3, 4, 50), head=(5, 5, 5), snout=(3, 2, 2, CREAM), ears=('round', 2, 2, SOOT), tail=('cat', 9, DUST, SOOT), size=.65, sway=44, face={'front': {(0, 1): SOOT[1], (4, 1): SOOT[1], (1, 1): SOOT[1], (3, 1): SOOT[1]}})
    rear(m, 4, 11, 82)


def striped_legs(m, r, every):
    for c in m.cubes:
        if c['bone'].startswith('leg'):
            w, h, d = c['s']
            for f in ('front', 'back', 'left', 'right'):
                for x in range(w):
                    for y in range(1, h - 1):
                        if y % every == 0:
                            c['marks'].setdefault(f, {})[(x, y)] = r[2]


def more(m, anim, **bones):
    """Keys for more bones of an animation."""
    a = m.anims[anim]
    for b, ch in bones.items():
        a['bones'].setdefault(b, {}).update({k: {f"{round(t * a['animation_length'], 3)}": [round(v, 2) for v in xyz] for t, *xyz in keys} for k, keys in ch.items()})


# ================================================================ jungle and swamp
def jungle():
    m = quad('tiger', (11, 11, 22), (4, 9), ORANGE, pattern=stripes(SOOT, 4, 1, 2, .3, 2), belly=WHITE, neck=(7, 4, 7, 62), head=(8, 8, 7), snout=(5, 4, 3, WHITE), ears=('round', 3, 3), tail=('cat', 13, ORANGE, SOOT), hunter=True, sway=30)
    striped_legs(m, SOOT, 3)
    quad('tapir', (10, 10, 18), (3, 7), SOOT, pattern=lambda x, y, z: WHITE if 7 <= z < 16 and y > 1 else None, neck=(7, 3, 7, 62), head=(7, 7, 7), snout=(3, 4, 5, SOOT), ears=('round', 2, 3), tail=('stub', 2), sway=30)
    quad('capybara', (11, 10, 17), (3, 5), FAWN, neck=(7, 2, 7, 58), head=(7, 7, 8), snout=(6, 5, 3, UMBER), ears=('round', 2, 2, UMBER), tail=None, sock=UMBER, size=.9, sway=32)

    def sloth(m, at):
        for e in (1, -1):
            for b in ('leg_fl', 'leg_bl') if e > 0 else ('leg_fr', 'leg_br'):
                x, _, z = m.bones[b]['pivot']
                m.both(b, b, 0, 0, 0, 0, 0, 0, BONE) if False else [m.box(b, x + k - .5, 0, z - 4, 1, 1, 3, BONE) for k in (-1, 1)]
        m.box('torso', -4, at['top'] - .5, -4, 8, 1, 9, MOSS, 'fur')
    m = quad('sloth', (9, 8, 13), (3, 6), MOLE, neck=(6, 2, 6, 50), head=(7, 7, 5), snout=(3, 2, 1, UMBER), ears=None, tail=None, extra=sloth, size=.8, sway=20, face={'front': {**{(x, y): CREAM[3] for x in range(7) for y in range(1, 7)}, (1, 2): SOOT[1], (0, 3): SOOT[1], (5, 2): SOOT[1], (6, 3): SOOT[1], (1, 3): INK, (5, 3): INK}})
    m.anim('hang', 4.0, True, root={'rotation': held(0, 0, 180), 'position': held(0, 14, 0)}, neck={'rotation': [(0, -20, 0, 0), (.5, -20, 24, 0), (1, -20, 0, 0)]})

    # On their knuckles.
    def ape(m, at):
        m.box('head', -4, at['crown'] - 1, at['head'][1] + 1, 8, 3, 6, SOOT, 'fur')
        m.box('torso', -6, at['top'] - 2, 1, 12, 3, 8, GREY, 'fur')
        m.anim('drum', 1.6, False, torso={'rotation': still((.15, -52, 0, 0), (.85, -52, 0, 0)), 'position': still((.15, 0, 6, 4), (.85, 0, 6, 4))}, neck={'rotation': still((.15, 40, 0, 0), (.85, 34, 0, 0))},
               leg_fl={'rotation': still((.15, -70, 0, 20), (.3, -50, 0, 44), (.4, -78, 0, 14), (.5, -50, 0, 44), (.6, -78, 0, 14), (.7, -50, 0, 44), (.85, -70, 0, 20)), 'position': still((.15, 0, 12, 2), (.85, 0, 12, 2))},
               leg_fr={'rotation': still((.15, -70, 0, -20), (.3, -78, 0, -14), (.4, -50, 0, -44), (.5, -78, 0, -14), (.6, -50, 0, -44), (.7, -78, 0, -14), (.85, -70, 0, -20)), 'position': still((.15, 0, 12, 2), (.85, 0, 12, 2))})
    m = quad('gorilla', (14, 12, 15), (5, 10), SOOT, neck=(8, 2, 8, 50), head=(8, 8, 7), snout=(6, 4, 2, SLATE), ears=None, tail=None, extra=ape, sway=24, face={'front': {**{(x, y): SLATE[2] for x in range(1, 7) for y in range(2, 5)}, (1, 2): SOOT[0], (2, 2): SOOT[0], (5, 2): SOOT[0], (6, 2): SOOT[0], (2, 3): (90, 50, 24), (5, 3): (90, 50, 24)}})

    def curly(m, at):
        m.bone('tail', (0, at['top'] - 2, at['back']), 'torso', (20, 0, 0)); m.box('tail', -.5, at['top'] - 2, at['back'] - 1, 1, 1, 9, UMBER); m.box('tail', -.5, at['top'] - 2, at['back'] + 7, 1, 8, 1, UMBER); m.box('tail', -.5, at['top'] + 5, at['back'] + 4, 1, 1, 4, UMBER)
        rear(m, at['ll'], 9, 70)
    quad('monkey', (6, 7, 10), (2, 8), UMBER, belly=CREAM, neck=(4, 2, 4, 30), head=(6, 6, 5), snout=(4, 3, 1, CREAM), ears=('side', 2, 2, CREAM), tail=None, extra=curly, size=.75, sway=38, face={'front': {**{(x, y): CREAM[4] for x in range(1, 5) for y in range(1, 5)}, (1, 2): INK, (4, 2): INK}})

    def croc(m, at):
        hy, hz = at['head']
        m.bone('jaw', (0, hy + 1, hz + 5), 'head'); m.box('jaw', -3.5, hy - 1, at['lip'] + .5, 7, 2, 17, OLIVE, 'stone', marks={'up': {(x, y): BONE[5] if (y % 2 == 0 and x in (0, 6)) else BERRY[2] for x in range(7) for y in range(15)}})
        m.both('head', 'head', 1.5, hy + 4, hz + 1, 2, 2, 3, OLIVE, 'stone', marks={'front': {(0, 0): SUN[4], (1, 0): SUN[4]}, 'left': {(1, 0): INK, (0, 0): SUN[4], (2, 0): SUN[4]}, 'right': {(1, 0): INK, (0, 0): SUN[4], (2, 0): SUN[4]}})
        for i in range(9):
            for x in (-3, 0, 3) if i < 6 else (0,):
                m.box('torso' if i < 6 else 'tail', x - .5, at['top'] - .4 - (0 if i < 6 else (i - 5) * .6), at['front'] + 2 + i * 4, 1, 2, 2, OLIVE, 'plate')
    m = quad('crocodile', (12, 7, 25), (3, 3), OLIVE, kind='stone', belly=CREAM, neck=(9, 1, 6, 80), head=(9, 4, 8), snout=(6, 3, 10, OLIVE), ears=None, tail=('thick', 21), extra=croc, sway=36, nose=(30, 34, 18), eye=OLIVE[2], white=OLIVE[2])
    more(m, 'attack', jaw={'rotation': still((.3, 42, 0, 0), (.6, 0, 0, 0))}, head={'rotation': still((.3, -22, 0, 0), (.6, 0, 0, 0))}, torso={'position': still((.55, 0, 1, -8))})
    m.anim('bask', 4.0, True, root={'position': held(0, -2.5, 0)}, jaw={'rotation': [(0, 26, 0, 0), (.5, 30, 0, 0), (1, 26, 0, 0)]}, head={'rotation': held(-10, 0, 0)}, leg_fl={'rotation': held(0, 0, -60)}, leg_fr={'rotation': held(0, 0, 60)}, leg_bl={'rotation': held(0, 0, -60)}, leg_br={'rotation': held(0, 0, 60)})

    def crest(m, at):
        for i in range(5):
            m.box('torso', -.5, at['top'] - .3, at['front'] + 1 + i * 2.6, 1, 3 - i // 2, 2, LEAF, 'crystal', rot=(-20, 0, 0), about=(0, at['top'], at['front'] + 2 + i * 2.6))
        m.box('head', -1.5, at['head'][0] - 2, at['head'][1] + 1, 3, 3, 3, SUN, 'flat')
    quad('iguana', (7, 5, 13), (2, 4), JADE, kind='stone', pattern=stripes(LEAF, 4, 1, 1), neck=(5, 2, 4, 60), head=(5, 4, 6), snout=(4, 3, 2, JADE), ears=None, tail=('thick', 14), extra=crest, size=.75, sway=40, eye=(200, 120, 20), white=INK)


# ================================================================ dry land
def desert():
    quad('coyote', (8, 8, 15), (2, 9), DUST, belly=CREAM, pattern=saddle(MOLE, 6), neck=(5, 4, 5, 46), head=(6, 6, 5), snout=(3, 3, 4, CREAM), ears=('up', 2, 4), tail=('bushy', 9, DUST, SOOT), hunter=True, size=.85, sway=34)
    quad('fennec', (6, 6, 11), (2, 5), CREAM, belly=WHITE, neck=(4, 2, 4, 40), head=(6, 5, 5), snout=(2, 2, 3, WHITE), ears=('pink', 4, 7), tail=('bushy', 8, CREAM, UMBER), size=.65, sway=42)

    def shell(r, spot):
        def f(m, at):
            m.box('torso', -6, at['ll'] + 5, -7, 12, 4, 14, r, 'plate', marks=coat(12, 4, 14, 'plate', net(spot, 4, 5, 1.0))); m.box('torso', -4, at['ll'] + 9, -5, 8, 2, 10, r, 'plate', marks=coat(8, 2, 10, 'plate', net(spot, 4, 6, 1.0)))
            m.anim('hide', 2.0, True, torso={'position': held(0, -at['ll'] + .5, 0)}, neck={'position': held(0, -1, 6)}, head={'position': held(0, -.5, 5), 'scale': held(.8, .8, .8)}, **{b: {'scale': held(.8, .3, .8), 'position': held(0, 1.5 - at['ll'] * .4, 0)} for b in ('leg_fl', 'leg_fr', 'leg_bl', 'leg_br')})
        return f
    quad('tortoise', (14, 5, 16), (4, 4), DUST, kind='plate', neck=(4, 4, 4, 62), head=(5, 5, 6), ears=None, tail=('stub', 2, OLIVE), legs=OLIVE, extra=shell(UMBER, TAWNY), size=.8, sway=24)
    for c in MODELS['tortoise'].cubes:
        if c['bone'] in ('neck', 'head'):
            c['r'] = OLIVE
    m = quad('monitor', (9, 6, 19), (3, 4), DUST, kind='stone', pattern=stripes(UMBER, 5, 2, 2), neck=(6, 5, 5, 74), head=(6, 5, 7), snout=(4, 3, 4, DUST), ears=None, tail=('thick', 18), sway=36, size=.9, hunter=True, extra=lambda m, at: (m.bone('tongue', (0, at['head'][0] + 1, at['lip']), 'head'), m.box('tongue', -.5, at['head'][0] + .6, at['lip'] - 1, 1, 1, 4, BERRY)))
    more(m, 'idle', tongue={'position': still((.4, 0, 0, 0), (.44, 0, 0, -3), (.48, 0, 0, -1), (.52, 0, 0, -3), (.56, 0, 0, 0))})

    def leap(m, at):
        m.box('leg_bl', 2, 0, 1, 2, 1, 5, DUST, 'fur'); m.box('leg_br', -4, 0, 1, 2, 1, 5, DUST, 'fur')
    quad('jerboa', (6, 6, 7), (1, 4), DUST, belly=WHITE, neck=(4, 0, 4, 20), head=(5, 5, 5), snout=(2, 2, 1, CREAM), ears=('pink', 2, 6), tail=('tuft', 10, DUST, WHITE), size=.5, sway=40)
    hops(MODELS['jerboa'], 4)

    rattlesnake()

    # Upright on its hind legs, the tail behind it.
    def roo(m, at):
        T = at['ll']
        for b in ('leg_fl', 'leg_fr'):
            m.cubes = [c for c in m.cubes if c['bone'] != b]
    kangaroo()
    quad('bighorn', (10, 10, 16), (3, 9), DUST, belly=WHITE, pattern=rump(WHITE, 14), neck=(6, 5, 6, 40), head=(6, 6, 7), snout=(4, 4, 3, CREAM), ears=('side', 2, 3), tail=('stub', 2, UMBER), hoof=DARK, sock=WHITE, extra=curls, sway=30)
    charge(MODELS['bighorn'])


def curls(m, at):
    """Ram's horns that go round beside the head."""
    y, z = at['crown'], at['hz1'] - 3
    for e in (1, -1):
        x = at['hw'] / 2 - .5
        for (dy, dz, h, d) in ((-1, -1, 3, 5), (-5, 3, 6, 3), (-7, -1, 3, 5), (-6, -3, 4, 2)):
            m.box('head', x if e > 0 else -x - 3, y + dy, z + dz, 3, h, d, HORN, 'bark')


def hops(m, high):
    """Both hind legs at once: the whole of it goes up and comes down as it goes along."""
    d = 'q.modified_distance_moved * 80'
    m.anims['walk']['bones'].update(root={'position': [0, f'math.abs(math.sin({d})) * {high} * math.min(1, q.modified_move_speed * 2)', 0], 'rotation': [f'math.cos({d} * 2) * 8 * math.min(1, q.modified_move_speed * 2)', 0, 0]},
                                    **{b: {'rotation': [f'math.cos({d} * 2) * 40 * math.min(1, q.modified_move_speed * 2)', 0, 0]} for b in ('leg_bl', 'leg_br')}, tail={'rotation': [f'math.cos({d} * 2) * -14 * math.min(1, q.modified_move_speed * 2)', 0, 0]})


def kangaroo():
    m = Model('kangaroo')
    R = RED
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 9, 2), 'root', (24, 0, 0))
    m.box('torso', -5, 6, -4, 10, 9, 9, R, 'fur', marks=coat(10, 9, 9, 'fur', lambda x, y, z: CREAM if z < 2 and 1 < x < 8 else None)); m.box('torso', -4, 14, -3, 8, 8, 6, R, 'fur', marks=coat(8, 8, 6, 'fur', lambda x, y, z: CREAM if z < 2 and 1 < x < 6 else None)); m.box('torso', -3, 7, -4.6, 6, 5, 1, CREAM, 'fur')
    m.bone('neck', (0, 21, 0), 'torso', (-24, 0, 0)); m.box('neck', -2, 20, -2.5, 4, 5, 4, R, 'fur')
    m.bone('head', (0, 24, -1), 'neck'); m.box('head', -3, 23, -5, 6, 6, 6, R, 'fur', marks={'front': {(0, 2): INK, (5, 2): INK}, 'left': {(0, 2): INK, (1, 2): (245, 240, 230)}, 'right': {(5, 2): INK, (4, 2): (245, 240, 230)}}); m.box('head', -2, 23, -8, 4, 3, 3, CREAM, 'fur', marks={'front': {(1, 0): INK, (2, 0): INK}}); m.both('head', 'head', 1, 28.5, -1, 2, 5, 1, R, 'fur', marks={'front': {(0, 2): PINK[4], (0, 3): PINK[4], (1, 3): PINK[4], (0, 4): PINK[4], (1, 4): PINK[4]}})
    m.bone('tail', (0, 9, 6), 'torso', (-24, 0, 0)); m.box('tail', -2, 5, 5, 4, 5, 6, R, 'fur', rot=(-18, 0, 0), about=(0, 8, 5)); m.box('tail', -1.5, 2.5, 10, 3, 3, 8, R, 'fur', rot=(-10, 0, 0), about=(0, 4, 10)); m.box('tail', -1, .6, 17, 2, 2, 7, UMBER, 'fur')
    for s, e in (('l', 1), ('r', -1)):
        a = m.bone('leg_f' + s, (e * 4.5, 20, -2), 'torso', (-46, 0, 0)); m.box(a, e * 4.5 - 1, 13, -3, 2, 8, 2, R, 'fur'); m.box(a, e * 4.5 - 1, 11, -3, 2, 2, 2, SOOT, 'fur')
        b = m.bone('leg_b' + s, (e * 5, 9, 3), 'root'); m.box(b, e * 5 - 2, 3, 0, 4, 8, 6, R, 'fur', rot=(-10, 0, 0), about=(e * 5, 9, 3)); m.box(b, e * 5 - 1, 1, 3, 2, 5, 2, R, 'fur'); m.box(b, e * 5 - 1.5, 0, -5, 3, 2, 10, SOOT, 'fur')
    m.anim('idle', 3.4, True, torso={'position': still((.5, 0, -.3, 0))}, head={'rotation': still((.3, 0, 14, 0), (.7, 0, -14, 0))}, leg_fl={'rotation': still((.2, -10, 0, 0), (.3, 0, 0, 0))}, tail={'rotation': still((.5, -2, 4, 0))})
    formula(m, 'walk'); hops(m, 7)
    m.anims['walk']['bones']['torso'] = {'rotation': [16, 0, 0]}
    m.anim('attack', .5, False, root={'rotation': still((.3, -24, 0, 0), (.6, -16, 0, 0)), 'position': still((.4, 0, 3, 0))}, leg_bl={'rotation': still((.5, -74, 0, 0))}, leg_br={'rotation': still((.5, -74, 0, 0))})
    m.anim('box', 1.2, False, leg_fl={'rotation': still((.15, -50, 0, 0), (.3, 0, 0, 0), (.45, -50, 0, 0), (.6, 0, 0, 0), (.75, -50, 0, 0))}, leg_fr={'rotation': still((.15, 0, 0, 0), (.3, -50, 0, 0), (.45, 0, 0, 0), (.6, -50, 0, 0), (.75, 0, 0, 0))})
    common(m, (('leg_bl', 20), ('leg_br', -10)), 24, 10)
    m.anim('graze', 3.6, False, torso={'rotation': still((.15, 56, 0, 0), (.85, 56, 0, 0)), 'position': still((.15, 0, -1, 0), (.85, 0, -1, 0))}, neck={'rotation': still((.15, -20, 0, 0), (.4, -8, 0, 0), (.6, -20, 0, 0), (.85, -20, 0, 0))})
    m.anim('rest', 3.6, True, root={'rotation': held(0, 0, 78), 'position': held(0, 5, 0)}, neck={'rotation': [(0, 0, 0, -36), (.5, 0, 6, -36), (1, 0, 0, -36)]})
    m.anim('call', 1.2, False, head={'rotation': still((.3, -18, 0, 0), (.7, -18, 0, 0))})
    m.size = 1.0


def rattlesnake():
    m = Model('rattlesnk')
    pat = lambda x, y, z: UMBER if (z + abs(x - 1)) % 5 < 2 and y > 0 else None
    m.bone('root', (0, 0, 0)); prev = 'root'
    zs = [-9 + i * 5 for i in range(5)]
    for i, z in enumerate(zs):
        n = 3 if i < 4 else 2
        b = m.bone(f'part{i}', (0, 1.5, z), prev); prev = b
        m.box(b, -n / 2, 0, z - .5, n, n, 6 if i < 4 else 5, DUST, 'stone', marks=coat(n, n, 6 if i < 4 else 5, 'stone', pat))
    m.bone('rattle', (0, 1, 16), prev); m.box('rattle', -1, .3, 15, 2, 2, 3, BONE, 'plate')
    m.bone('torso', (0, 1.5, -9), 'part0'); m.bone('neck', (0, 1.5, -9), 'torso'); m.bone('head', (0, 1.5, -10), 'neck')
    m.box('head', -2.5, .4, -15, 5, 3, 6, DUST, 'stone', marks={'front': {(0, 1): SUN[4], (4, 1): SUN[4]}, 'left': {(1, 1): INK, (0, 1): SUN[4]}, 'right': {(4, 1): INK, (5, 1): SUN[4]}}); m.bone('tongue', (0, 1, -15), 'head'); m.box('tongue', -.5, .8, -16, 1, 1, 4, BERRY)
    s = lambda k, a: {'rotation': [0, f'math.sin(q.modified_distance_moved * 220 - {k * 70}) * {a} * math.min(1, q.modified_move_speed * 3)', 0]}
    formula(m, 'walk', **{f'part{i}': s(i, 26) for i in range(5)}, head=s(-1, -18))
    m.anim('idle', 3.0, True, part1={'rotation': held(0, 34, 0)}, part2={'rotation': held(0, -58, 0)}, part3={'rotation': held(0, 60, 0)}, part4={'rotation': held(0, -40, 0)}, tongue={'position': still((.4, 0, 0, 0), (.44, 0, 0, -3), (.48, 0, 0, 0), (.52, 0, 0, -3), (.56, 0, 0, 0))})
    coil = dict(part0={'rotation': held(-34, 0, 0), 'position': held(0, 3, 4)}, part1={'rotation': held(30, 86, 0)}, part2={'rotation': held(4, 92, 0)}, part3={'rotation': held(0, 88, 0)}, part4={'rotation': held(-24, 70, 0)}, head={'rotation': held(34, 0, 0)})
    m.anim('coil', .5, True, rattle={'rotation': [(k / 8, 0, 34 * (-1) ** k, 0) for k in range(9)]}, **coil)
    m.anim('attack', .4, False, part0={'rotation': still((.3, -40, 0, 0), (.55, -8, 0, 0)), 'position': still((.3, 0, 2, 4), (.55, 0, 2, -8))}, head={'rotation': still((.3, 20, 0, 0), (.5, -24, 0, 0))})
    m.anim('hurt', .3, False, part0={'rotation': still((.3, -12, 14, 0))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (.6, 0, 0, 180), (1, 0, 0, 180)], 'position': [(0, 0, 0, 0), (.3, 0, 4, 0), (1, 0, 3, 0)]})
    for n in ('graze', 'rest', 'call', 'glad'):
        m.anim(n, 2.0, n == 'rest', head={'rotation': still((.5, -14, 0, 0))})
    m.size = .8


# ================================================================ cold land and mountains
def cold():
    def rein(m, at):
        antlers(m, at, HORN, 10, 3); m.box('neck', -3, at['top'] - 6, at['front'] - 2, 6, 8, 4, WHITE, 'fur', rot=(34, 0, 0), about=(0, at['top'] - 3, at['front'] + 1))
    quad('reindeer', (10, 10, 17), (3, 10), MOLE, belly=WHITE, pattern=rump(WHITE, 15), neck=(5, 7, 5, 44), head=(6, 6, 7), snout=(4, 4, 3, CREAM), ears=('side', 2, 3), tail=('stub', 3, WHITE), hoof=DARK, sock=WHITE, extra=rein, sway=30)

    def shag(m, at):
        horns(m, at, HORN, 5, lean=0, out=66, bend=0); m.box('torso', -7.5, at['ll'] - 5, -10, 15, 8, 20, SOOT, 'cloth'); m.box('head', -3, at['crown'] - 1, at['head'][1] - .6, 6, 3, 4, UMBER, 'fur')
    quad('yak', (14, 13, 21), (4, 9), UMBER, neck=(9, 3, 9, 64), head=(8, 8, 8), snout=(5, 5, 3, CREAM), ears=('side', 2, 4), tail=('horse', 11, SOOT), hump=3, extra=shag, sway=24)
    quad('ibex', (9, 9, 15), (3, 9), MOLE, belly=CREAM, neck=(5, 5, 5, 34), head=(5, 6, 7), snout=(3, 4, 2, DUST), ears=('side', 2, 3), tail=('stub', 2, SOOT), hoof=DARK, extra=lambda m, at: (horns(m, at, HORN, 8, lean=-34, out=8, thick=2, bend=-42), m.box('head', -1, at['head'][0] - 4, at['head'][1] + 1, 2, 4, 2, UMBER, 'fur')), sway=32)
    charge(MODELS['ibex'])
    quad('snowlep', (9, 9, 18), (3, 7), GREY, pattern=spots(SOOT, .22, 2, 2), belly=WHITE, neck=(6, 3, 6, 58), head=(7, 6, 6), snout=(4, 3, 2, WHITE), ears=('round', 2, 2), tail=('bushy', 16, GREY, SOOT), hunter=True, white=(150, 200, 210), sway=32)
    m = quad('redpanda', (8, 7, 12), (3, 4), RED, pattern=under(SOOT, 2), neck=(6, 1, 5, 40), head=(8, 6, 6), snout=(3, 3, 2, WHITE), ears=('up', 3, 3, WHITE), tail=('bushy', 12, RED, UMBER, ORANGE), legs=SOOT, size=.72, sway=36, face={'front': {(0, 3): WHITE[5], (1, 3): WHITE[5], (1, 1): WHITE[5], (2, 1): WHITE[5], (5, 1): WHITE[5], (6, 1): WHITE[5], (6, 3): WHITE[5], (7, 3): WHITE[5], (0, 4): WHITE[5], (7, 4): WHITE[5], (1, 2): INK, (6, 2): INK, (0, 2): RED[2], (7, 2): RED[2]}})
    rear(m, 4, 12, 74)
    m = quad('marmot', (9, 8, 13), (3, 3), DUST, belly=FAWN, neck=(6, 1, 5, 50), head=(7, 6, 6), snout=(4, 3, 2, UMBER), ears=('round', 2, 1), tail=('bushy', 5, UMBER, SOOT), size=.65, sway=38)
    rear(m, 3, 13, 78)
    for n, body, hd, r, b, sz in (('seal', (12, 9, 22), (7, 6, 7), SLATE, GREY, .85), ('walrus', (17, 14, 26), (10, 9, 9), MOLE, FAWN, 1.15)):
        flippers(n, body, hd, r, b, sz)


def flippers(name, body, hd, r, b, size):
    """Seals: a body that tapers off, and flippers."""
    m = Model(name)
    (w, h, l), (hw, hh, hl) = body, hd
    f = spots(SOOT, .12, 3) if name == 'seal' else None
    k = l // 3
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 3, 4), 'root', (-8, 0, 0))
    m.box('torso', -w / 2, 0.5, -l / 2, w, h, l * 2 // 3, r, 'cloth' if name == 'walrus' else 'fur', marks=coat(w, h, l * 2 // 3, 'fur', first(f, under(b, 3))))
    z = -l / 2 + l * 2 // 3
    m.box('torso', -w / 2 + 2, .5, z - 1, w - 4, h - 3, k, r, 'fur', marks=coat(w - 4, h - 3, k, 'fur', first(f, under(b, 2))))
    m.bone('tail', (0, 2, z + k - 2), 'torso', (8, 0, 0))
    m.box('tail', -w / 2 + 3, .6, z + k - 2, w - 6, max(3, h - 6), 4, r, 'fur')
    m.both('tail', 'tail', .5, .4, z + k + 1, w // 2 - 1, 1, 6, SOOT, 'cloth')
    m.bone('neck', (0, h - 2, -l / 2 + 2), 'torso', (8, 0, 0)); nw = hw - 1 if hw % 2 else hw
    m.box('neck', -nw / 2, h - 5, -l / 2 - 2, nw, 7, 6, r, 'fur')
    m.bone('head', (0, h + 1, -l / 2), 'neck')
    y, zz = h - 1, -l / 2 - hl + 2
    e = (INK, (60, 50, 50))
    m.box('head', -hw / 2, y, zz, hw, hh, hl, r, 'fur', marks={'front': {(1, 2): INK, (hw - 2, 2): INK, (1, 1): (240, 240, 240), (hw - 2, 1): (240, 240, 240)}})
    s = hw - 3
    m.box('head', -s / 2, y, zz - 3, s, hh // 2 + 1, 3, b, 'fur', marks={'front': {**{(x, 0): INK for x in range(s // 2 - 1 + s % 2 * 0, s // 2 + 1 + s % 2)}, **{p: UMBER[1] for p in ((0, 2), (s - 1, 2))}}})
    if name == 'walrus':
        m.both('head', 'head', 1, y - 8, zz - 3.2, 2, 9, 2, BONE, 'plate')
    for q, e in (('l', 1), ('r', -1)):
        a = m.bone('leg_f' + q, (e * (w / 2 - 1), 3, -l / 2 + 5), 'torso', (0, -e * 30, 0)); m.box(a, w / 2 - 2 if e > 0 else -w / 2 - w // 2 + 2, 0, -l / 2 + 3, w // 2, 1, 5, SOOT, 'cloth')
    d = 'q.modified_distance_moved * 70'
    g = 'math.min(1, q.modified_move_speed * 3)'
    formula(m, 'walk', torso={'position': [0, f'math.abs(math.sin({d})) * 2.5 * {g}', 0], 'rotation': [f'math.cos({d}) * 7 * {g}', 0, 0]}, leg_fl={'rotation': [0, f'math.cos({d}) * 30 * {g}', f'math.sin({d}) * 20 * {g}']}, leg_fr={'rotation': [0, f'math.cos({d}) * -30 * {g}', f'math.sin({d}) * -20 * {g}']}, tail={'rotation': [f'math.sin({d}) * 16 * {g}', 0, 0]})
    m.anim('idle', 4.0, True, neck={'rotation': still((.5, 4, 0, 0))}, head={'rotation': still((.3, 0, 10, 0), (.7, 0, -10, 0))}, tail={'rotation': still((.1, -16, 0, 0), (.2, 0, 0, 0))})
    m.anim('attack', .6, False, neck={'rotation': still((.3, -26, 0, 0), (.6, 24, 0, 0))})
    m.anim('hurt', .3, False, torso={'rotation': still((.3, -6, 0, 4))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (.6, 0, 0, 90), (1, 0, 0, 90)], 'position': [(0, 0, 0, 0), (1, 0, w / 2, 0)]})
    m.anim('clap', 1.4, False, torso={'rotation': still((.15, -26, 0, 0), (.85, -26, 0, 0))}, **{'leg_f' + q: {'rotation': still(*[(t, 0, 0, -e * (10 if i % 2 else 70)) for i, t in enumerate((.2, .32, .44, .56, .68, .8))])} for q, e in (('l', 1), ('r', -1))})
    m.anim('call', 1.2, False, neck={'rotation': still((.2, -26, 0, 0), (.8, -26, 0, 0))}, head={'rotation': still((.2, -20, 0, 0), (.8, -20, 0, 0))})
    m.anim('rest', 4.0, True, root={'rotation': held(0, 0, 66), 'position': held(0, 4, 0)}, neck={'rotation': [(0, 10, 0, 0), (.5, 14, 0, 0), (1, 10, 0, 0)]}, leg_fr={'rotation': still((.4, 0, 0, 30), (.5, 0, 0, -10), (.6, 0, 0, 30))})
    m.anim('graze', 2.0, False, neck={'rotation': still((.2, 24, 0, 0), (.8, 24, 0, 0))}); m.anim('glad', 1.0, False, torso={'rotation': still((.3, -14, 0, 0), (.6, 0, 0, 0), (.8, -14, 0, 0))})
    m.size = size


# ================================================================ birds
def birds():
    YB = ramp('6b3d06', '94590c', 'bd7a16', 'dd9a26', 'f2b942', 'ffdc7c')
    GB = ramp('201c1a', '332e2a', '48423c', '5f5850', '7a7167', '979086')
    bird('robin', (5, 5, 7), (1, 3), MOLE, breast=ORANGE, neck=(3, 0, 3, 0), head=(4, 4, 4), beak=(1, 1, 2), bill=GB, tail=(2, 4), size=.5, flap=1440)
    m = MODELS['robin']; m.cubes[1]['r'] = ORANGE
    bird('bluejay', (5, 5, 7), (1, 3), SKY, breast=WHITE, neck=(3, 0, 3, 0), head=(4, 4, 4), beak=(1, 1, 2), bill=GB, tips=SOOT, tail=(3, 6), size=.55, flap=1320, ring=WHITE[5], extra=lambda m, at: m.box('head', -.5, at['crown'], at['head'][1] + 1, 1, 2, 3, SKY, 'fur', rot=(-20, 0, 0), about=(0, at['crown'], at['head'][1] + 3)))
    bird('crow', (6, 6, 9), (1, 4), SOOT, neck=(4, 1, 4, 20), head=(5, 5, 5), beak=(2, 2, 4), bill=GB, tail=(4, 5), foot=GB, size=.7, eye=(90, 90, 110), flap=960)

    def disc(m, at):
        hy, hz = at['head']
        m.box('head', -4, hy, hz - .6, 8, 7, 1, CREAM, 'flat', marks={'front': {**{(x, y): SUN[4] for x in (1, 2, 5, 6) for y in (2, 3)}, (2, 2): INK, (5, 2): INK, (2, 3): INK, (5, 3): INK, **{(x, 0): UMBER[2] for x in range(8)}, (3, 1): UMBER[2], (4, 1): UMBER[2]}}); m.both('head', 'head', 2, hy + 7, hz + 1, 2, 2, 1, UMBER, 'fur')
    bird('owl', (8, 10, 7), (2, 2), UMBER, breast=CREAM, pattern=lambda x, y, z: UMBER if z < 1 and (x + y * 2) % 4 == 0 else None, neck=(5, 0, 5, 0), head=(8, 7, 6), beak=(1, 2, 2), bill=GB, wing=(9, 6), tail=(4, 4), tilt=0, size=.75, extra=disc, flap=600, span=1.5, cap=UMBER)
    bird('eagle', (7, 7, 11), (2, 4), UMBER, neck=(5, 2, 5, 28), head=(5, 5, 6), cap=WHITE, beak=(2, 2, 2), bill=YB, hook=True, wing=(7, 11), tips=SOOT, tail=(5, 6), tails=WHITE, size=.95, flap=480, span=2.6, eye=(40, 30, 10), ring=SUN[4], extra=lambda m, at: m.box('neck', -3, at['top'] - 1, at['front'] - 1.5, 6, 3, 6, WHITE, 'fur', rot=(28, 0, 0), about=(0, at['top'], at['front'] + 2)))
    bird('vulture', (7, 7, 11), (2, 5), SOOT, neck=(2, 5, 2, 48), head=(4, 4, 5), cap=PINK, beak=(2, 2, 2), bill=CREAM, hook=True, wing=(7, 11), tips=GREY, tail=(5, 4), size=.95, flap=360, span=2.6, extra=lambda m, at: m.box('neck', -3, at['top'] - 2, at['front'] - .5, 6, 3, 4, CREAM, 'fur', rot=(30, 0, 0), about=(0, at['top'], at['front'] + 1)))

    def big_bill(m, at):
        ky, kz = at['beak']
        m.box('head', -1.5, ky - .5, at['head'][1] - 7, 3, 4, 7, SUN, 'flat', marks={'left': {(x, y): ORANGE[3] for x in range(7) for y in (2, 3)} | {(0, 0): SOOT[1], (0, 1): SOOT[1], (1, 0): SOOT[1], (0, 2): SOOT[1], (0, 3): SOOT[1]}, 'right': {(x, y): ORANGE[3] for x in range(7) for y in (2, 3)} | {(6, 0): SOOT[1], (6, 1): SOOT[1], (5, 0): SOOT[1], (6, 2): SOOT[1], (6, 3): SOOT[1]}, 'front': {(x, y): SOOT[1] for x in range(3) for y in range(4)}})
    bird('toucan', (6, 7, 8), (1, 3), SOOT, pattern=lambda x, y, z: WHITE if y >= 4 and z < 2 else None, neck=(4, 0, 4, 0), head=(5, 5, 5), beak=(2, 2, 3), foot=SKY, ring=SKY[4], tail=(3, 6), tails=SOOT, extra=big_bill, size=.65, flap=1080)
    bird('seagull', (6, 6, 10), (1, 4), WHITE, wings=GREY, tips=SOOT, neck=(4, 1, 4, 20), head=(5, 5, 5), beak=(2, 2, 3), bill=YB, tail=(4, 5), tails=WHITE, web=True, size=.65, flap=600, span=2.0, swims=True)

    def drake(m, at):
        m.box('neck', -2.5, at['head'][0] - .5, at['head'][1] + 1, 5, 1, 4, WHITE)
    bird('duck', (8, 6, 11), (1, 3), MOLE, breast=FAWN, wings=GREY, tips=SKY, neck=(4, 3, 4, 16), head=(5, 5, 5), cap=JADE, beak=(3, 1, 3), web=True, tail=(4, 3), tails=SOOT, extra=drake, size=.7, tilt=6, waddle=True, swims=True, flap=1200)
    bird('goose', (9, 8, 13), (2, 5), WHITE, neck=(3, 8, 3, 16), head=(5, 4, 5), beak=(3, 2, 3), web=True, tail=(5, 3), size=.85, tilt=6, waddle=True, swims=True, flap=840, span=2.0)

    def mask(m, at):
        hy, hz = at['head']
        m.box('head', -1.5, hy + 1.5, hz - .5, 3, 2, 1, SOOT)
    bird('swan', (10, 9, 16), (2, 4), WHITE, neck=(3, 13, 3, 10), head=(4, 4, 6), beak=(2, 2, 3), web=True, tail=(5, 4), size=.95, tilt=6, swims=True, flap=600, span=2.1, extra=mask, foot=GB, wing=(7, 14))
    bird('heron', (6, 7, 11), (1, 13), SLATE, neck=(2, 11, 2, 12), head=(4, 3, 5), beak=(1, 1, 7), cap=WHITE, breast=WHITE, tips=SOOT, tail=(3, 4), size=.95, flap=480, span=2.0, extra=lambda m, at: m.box('head', -.5, at['crown'] - 1, at['head'][1] + 4, 1, 1, 5, SOOT, rot=(-14, 0, 0), about=(0, at['crown'], at['head'][1] + 4)))

    def bent(m, at):
        ky, kz = at['beak']
        m.box('head', -1, ky - 3, kz - .5, 2, 3, 2, SOOT)
    bird('flamingo', (7, 7, 10), (1, 14), ROSE, neck=(2, 13, 2, 14), head=(4, 4, 4), beak=(2, 2, 3), bill=CREAM, foot=ROSE, tips=BERRY, tail=(3, 3), size=.95, flap=600, span=2.0, extra=bent, swims=True, eye=(230, 200, 60))
    MODELS['flamingo'].anim('one_leg', 6.0, True, leg_r={'rotation': held(-20, 0, 0), 'position': held(0, 5, 0), 'scale': held(1, .5, 1)}, neck={'rotation': [(0, 0, 0, 0), (.5, 6, 20, 0), (1, 0, 0, 0)]})

    def tux(m, at):
        m.both('head', 'head', 1.2, at['head'][0], at['head'][1] + 1.6, 2, 3, 2, SUN, 'flat')
    bird('penguin', (8, 13, 7), (2, 1), SOOT, breast=None, pattern=lambda x, y, z: (SUN if y > 10 else WHITE) if z == 0 and 0 < x < 7 else None, neck=(5, 0, 5, 0), head=(6, 6, 6), beak=(2, 1, 3), wing=(9, 4), tail=(4, 3), tilt=0, web=True, size=.8, waddle=True, swims=True, extra=tux, flap=600, span=1)
    MODELS['penguin'].anim('slide', 1.0, True, root={'rotation': held(82, 0, 0), 'position': held(0, 4, 8)}, neck={'rotation': held(-70, 0, 0)}, wing_l={'rotation': [(0, 0, 0, -30), (.5, 0, 0, -50), (1, 0, 0, -30)]}, wing_r={'rotation': [(0, 0, 0, 30), (.5, 0, 0, 50), (1, 0, 0, 30)]})

    def fan(m, at):
        m.bone('fan', (0, at['top'] - 2, at['back']), 'torso')
        eye_ = lambda w, l: coat(w, 1, l, 'cloth', lambda x, y, z: (DUSK if (x + z) % 2 else SKY) if z >= l - 3 and 0 < x < w - 1 else SUN if z == l - 4 else None)
        for i in range(-3, 4):
            m.box('fan', -1.5 + i * .4, at['top'] - 3 + .05 * abs(i), at['back'], 3, 1, 18, TEAL, 'cloth', marks=eye_(3, 18), rot=(0, i * 2.5, 0), about=(0, at['top'] - 3, at['back']))
        for i in range(3):
            m.box('head', -1.5 + i, at['crown'], at['head'][1] + 1 + i % 2, 1, 3, 1, TEAL, 'flat')
    bird('peacock', (8, 8, 12), (2, 7), DUSK, pattern=lambda x, y, z: TEAL if z > 6 else None, wings=FAWN, neck=(3, 8, 3, 14), head=(4, 4, 5), beak=(1, 1, 3), bill=GB, tail=None, extra=fan, size=.85, ring=WHITE[5], flap=1080)
    # (Seven feathers on one bone fan out only in the drawing's own way: each has a bone for the show.)
    peacock_show(MODELS['peacock'])
    bird('ostrich', (12, 12, 15), (2, 18), SOOT, neck=(3, 17, 3, 10), head=(5, 4, 6), cap=PINK, breast=None, beak=(3, 2, 3), wing=(8, 12), wings=SOOT, tips=WHITE, tail=(6, 5), tails=WHITE, foot=PINK, size=1.15, tilt=0, flap=600, span=1.3, extra=lambda m, at: [m.cubes[1].update(r=PINK)])

    def strut(m, at):
        m.bone('fan', (0, at['top'] - 3, at['back'] - 1), 'torso', (60, 0, 0))
        for i in range(-3, 4):
            m.box('fan', -1.5, at['top'] - 3 + .04 * abs(i), at['back'] - 1, 3, 1, 10, UMBER, 'cloth', marks=coat(3, 1, 10, 'cloth', lambda x, y, z: CREAM if z == 9 else SOOT if z == 7 else None), rot=(0, i * 22, 0), about=(0, at['top'] - 3, at['back'] - 1))
        m.box('head', -.5, at['head'][0] - 3, at['head'][1] - 1, 1, 4, 1, BERRY)
    bird('turkey', (9, 9, 12), (2, 5), UMBER, neck=(3, 6, 3, 16), head=(4, 4, 4), cap=BERRY, beak=(1, 1, 2), tail=None, extra=strut, size=.85, tips=CREAM, flap=1080, pattern=lambda x, y, z: RED if (x + y + z) % 5 == 0 else None)
    bird('pheasant', (6, 6, 10), (1, 4), RED, pattern=lambda x, y, z: SOOT if (x * 2 + y + z * 2) % 5 == 0 else None, neck=(3, 4, 3, 14), head=(4, 4, 4), cap=JADE, beak=(1, 1, 2), tail=(2, 14), tails=FAWN, tips=UMBER, size=.75, flap=1200, ring=BERRY[3], extra=lambda m, at: m.box('neck', -2, at['top'], at['front'] - 1, 4, 1, 4, WHITE))
    bird('roadrun', (6, 5, 10), (1, 6), DUST, pattern=lambda x, y, z: UMBER if (x + z * 2) % 4 == 0 and y > 1 else None, breast=CREAM, neck=(3, 4, 3, 24), head=(4, 4, 5), beak=(1, 1, 5), bill=GB, tail=(2, 11), tails=UMBER, size=.7, flap=1200, ring=SKY[4], extra=lambda m, at: m.box('head', -.5, at['crown'] - .5, at['head'][1] + 1, 1, 3, 4, UMBER, 'fur', rot=(-24, 0, 0), about=(0, at['crown'], at['head'][1] + 4)))


def peacock_show(m):
    m.cubes = [c for c in m.cubes if c['bone'] != 'fan']
    at = m.at
    for i in range(-3, 4):
        b = m.bone(f'plume{i + 3}', (0, at['top'] - 2.5, at['back']), 'fan')
        m.box(b, -2, at['top'] - 3 + .06 * abs(i), at['back'], 4, 1, 18, TEAL, 'cloth', marks=coat(4, 1, 18, 'cloth', lambda x, y, z: SUN if z in (17, 14) or (z in (15, 16) and x in (0, 3)) else DUSK if z in (15, 16) else JADE if (x + z) % 3 == 0 else None))
    spread = {f'plume{i + 3}': {'rotation': still((.12, 0, i * 24, 0), (.88, 0, i * 24, 0))} for i in range(-3, 4)}
    m.anim('show', 5.0, False, fan={'rotation': still((.12, 76, 0, 0), (.3, 76, 0, 3), (.4, 76, 0, -3), (.5, 76, 0, 3), (.6, 76, 0, -3), (.88, 76, 0, 0))}, neck={'rotation': still((.12, -14, 0, 0), (.88, -14, 0, 0))}, **spread)


# ================================================================ what nobody quite believes in
def myths():
    def horn(r, n):
        return lambda m, at: m.box('head', -.5, at['crown'] - 1, at['head'][1] + 1, 1, n, 1, r, 'glow', rot=(32, 0, 0), about=(0, at['crown'] - 1, at['head'][1] + 2))

    def uni(m, at):
        horn(SUN, 9)(m, at); m.box('head', -1, at['crown'], at['head'][1] + 1, 2, 1, 6, BLOOM, 'fur')
        for k in range(3):
            m.box('neck', 2.6, at['top'] + 5 - k * 4, at['front'] - 1 + k * 2, 1, 6, 4, (BLOOM, VIOLET, SKY)[k], 'cloth')
    quad('unicorn', (10, 10, 20), (3, 12), WHITE, neck=(5, 10, 7, 28), head=(6, 6, 8), snout=(5, 5, 4, CREAM), ears=('up', 2, 3), tail=('horse', 13, BLOOM), mane=VIOLET, hoof=SUN[3], extra=uni, sway=30, eye=(90, 50, 140))

    def lights(m, at):
        antlers(m, at, GLOW, 12, 3)
        for x, y, z in ((-7, 6, -2), (7, 3, 3), (0, 12, 6)):
            m.box('torso', x - .5, at['top'] + y - 4, z, 1, 1, 1, GLOW, 'glow')
    star = lambda x, y, z: GLOW[5] if noise(x, y, z, 11) < .05 else None
    quad('moonstag', (9, 9, 17), (2, 14), DUSK, pattern=star, neck=(4, 10, 5, 28), head=(6, 5, 7), snout=(3, 3, 3, DUSK), ears=('side', 2, 4), tail=('stub', 3, GLOW), sock=GLOW, extra=lights, sway=30, eye=GLOW[5], white=GLOW[3])
    m = quad('jackalope', (8, 8, 11), (3, 3), DUST, belly=WHITE, neck=(5, 1, 5, 20), head=(6, 6, 6), snout=(3, 3, 1, CREAM), ears=('pink', 2, 7), tail=('stub', 3, WHITE), extra=lambda m, at: antlers(m, at, HORN, 6, 2), size=.6, sway=36)
    hops(m, 5)

    def nine(m, at):
        for i in range(-2, 3):
            b = m.bone(f'tail{i + 2}', (0, at['top'] - 2, at['back'] - 1), 'torso', (34 - abs(i) * 8, i * 24, 0))
            m.box(b, -2, at['top'] - 4, at['back'] - 1, 4, 4, 12, WHITE, 'fur', marks=coat(4, 4, 12, 'fur', lambda x, y, z: FLAME if z > 8 else None))
        m.box('head', -1, at['crown'] - .4, at['head'][1] + .4, 2, 1, 3, BERRY, 'glow')
    m = quad('kitsune', (7, 7, 13), (2, 7), WHITE, neck=(4, 3, 4, 44), head=(6, 5, 5), snout=(2, 2, 4, WHITE), ears=('up', 2, 4), tail=None, sock=BERRY, extra=nine, sway=36, eye=(200, 40, 30), face={'front': {(1, 3): BERRY[3], (4, 3): BERRY[3]}, 'left': {(2, 2): BERRY[3], (3, 2): BERRY[3]}, 'right': {(2, 2): BERRY[3], (1, 2): BERRY[3]}})
    more(m, 'idle', **{f'tail{i}': {'rotation': still((.25, 5, 7 * (-1) ** i, 0), (.75, -5, -7 * (-1) ** i, 0))} for i in range(5)})
    join(m, 'walk', **{f'tail{i}': {'rotation': [f'math.sin(q.anim_time * 260 + {i * 70}) * 8', f'math.cos(q.anim_time * 200 + {i * 50}) * 6', 0]} for i in range(5)})

    def eagle_lion(m, at):
        hy, hz = at['head']
        m.box('head', -1.5, hy + 1, hz - 4, 3, 3, 4, SUN, 'flat'); m.box('head', -1.4, hy - 1, hz - 4.1, 3, 2, 1, SUN, 'flat'); m.box('neck', -5, at['top'] - 5, at['front'] - 4, 10, 10, 8, WHITE, 'fur', rot=(34, 0, 0), about=(0, at['top'], at['front'] + 1))
        for s, e in (('l', 1), ('r', -1)):
            w = m.bone('wing_' + s, (e * 5.5, at['top'] - 1, at['front'] + 5), 'torso')
            m.box(w, 5.5 if e > 0 else -6.5, at['top'] - 10, at['front'] + 3, 1, 10, 13, UMBER, 'cloth', marks=coat(1, 10, 13, 'cloth', lambda x, y, z: CREAM if y < 3 else FAWN if y < 6 else None)); m.box(w, 6 if e > 0 else -7, at['top'] - 3, at['front'] + 2.6, 1, 4, 14, UMBER, 'fur')
    m = quad('griffin', (11, 11, 20), (4, 10), TAWNY, neck=(6, 6, 7, 36), head=(7, 7, 7), ears=('up', 2, 4, CREAM), tail=('tuft', 12, TAWNY, UMBER), hunter=True, extra=eagle_lion, sway=26, sock=SUN)
    for c in m.cubes:
        if c['bone'] == 'head' and c['s'] == (7, 7, 7) or c['bone'] == 'neck' and c['r'] is TAWNY:
            c['r'] = WHITE
    flaps(m, 480, 2.6)

    def ember(m, at):
        for i, x in enumerate((-2, 0, 2)):
            m.box('tail', x - 1, at['top'] - 3.4 - i % 2 * .4, at['back'] + 2, 2, 1, 15 - abs(x), FLAME, 'glow', rot=(12, x * 5, 0), about=(0, at['top'] - 3, at['back']))
            m.box('head', x / 2 - .5, at['crown'] - .5, at['head'][1] + 2, 1, 4 - abs(x) // 2, 1, SUN, 'glow', rot=(-24, 0, x * 8), about=(0, at['crown'], at['head'][1] + 2))
    bird('phoenix', (7, 7, 11), (2, 5), BERRY, breast=FLAME, neck=(4, 5, 4, 20), head=(5, 5, 6), cap=FLAME, beak=(2, 2, 3), hook=True, wing=(7, 11), wings=BERRY, tips=SUN, tail=(4, 5), tails=FLAME, extra=ember, size=1.0, flap=480, span=2.6, eye=(255, 250, 200))
    bird('thunderb', (10, 9, 15), (2, 6), DUSK, breast=STORM, neck=(5, 4, 5, 26), head=(6, 6, 7), cap=DUSK, beak=(2, 2, 3), hook=True, wing=(9, 15), wings=DUSK, tips=STORM, tail=(6, 9), tails=STORM, size=1.5, flap=360, span=2.6, eye=(255, 255, 160), ring=SUN[5], extra=lambda m, at: [m.both('head', 'head', 1.5, at['crown'] - 1, at['head'][1] + 3, 1, 5, 1, SUN, 'glow', rot=None), m.box('torso', -1, at['top'] - .5, -4, 2, 1, 9, SUN, 'glow')])

    def garden(m, at):
        T = at['top']
        m.box('torso', -13, T - 1, -14, 26, 7, 29, UMBER, 'plate', marks=coat(26, 7, 29, 'plate', net(MOSS, 7, 5, 1.6))); m.box('torso', -11, T + 6, -12, 22, 4, 25, MOSS, 'fur', marks=coat(22, 4, 25, 'fur', lambda x, y, z: UMBER if y < 1 else None))
        m.box('torso', 2, T + 10, 8, 3, 9, 3, ramp('21150d', '382416', '513622', '6b4a30', '866142', 'a37e59'), 'bark'); m.box('torso', -2, T + 17, 4, 11, 6, 11, LEAF, 'fur'); m.box('torso', 0, T + 23, 6, 7, 3, 7, LEAF, 'fur')
        for x, z, r in ((-7, -7, BLOOM), (-5, 6, SUN), (-9, 0, SKY), (-3, -10, WHITE), (7, -8, BLOOM), (9, 3, SUN)):
            m.box('torso', x, T + 10, z, 1, 2, 1, LEAF); m.box('torso', x - 1, T + 12, z - 1, 3, 2, 3, r, 'plate')
    m = quad('mossback', (24, 9, 30), (7, 8), MOSS, kind='stone', neck=(9, 8, 8, 66), head=(9, 9, 10), snout=(7, 5, 3, MOSS), ears=None, tail=('thick', 10), extra=garden, size=1.5, sway=18, eye=(240, 210, 90), white=INK)

    yeti()

    # The Nether's and the End's.
    def coals(m, at):
        crack = net(FLAME, 4, 2, .9)
        m.box('torso', -7, at['ll'] + 4, -8, 14, 6, 16, ramp('120c0b', '211716', '332524', '483634', '614b48', '7f6662'), 'stone', marks=coat(14, 6, 16, 'stone', crack)); m.box('torso', -4, at['ll'] + 10, -5, 8, 3, 10, ramp('120c0b', '211716', '332524', '483634', '614b48', '7f6662'), 'stone', marks=coat(8, 3, 10, 'stone', lambda x, y, z: FLAME if y == 2 and 1 < x < 6 and 1 < z < 8 else None))
        m.anim('hide', 2.0, True, torso={'position': held(0, -at['ll'] + .5, 0)}, neck={'position': held(0, -1, 6)}, head={'position': held(0, -.5, 5), 'scale': held(.8, .8, .8)}, **{b: {'scale': held(.8, .3, .8), 'position': held(0, 1.5 - at['ll'] * .4, 0)} for b in ('leg_fl', 'leg_fr', 'leg_bl', 'leg_br')})
    quad('cindertort', (14, 5, 16), (4, 4), SOOT, kind='stone', neck=(5, 4, 4, 62), head=(6, 5, 6), ears=None, tail=('stub', 2, SOOT), extra=coals, sway=24, eye=FLAME[4], white=FLAME[2])
    moth()


def yeti():
    m = Model('yeti')
    hip, top, _ = biped(m, (6, 11, 6), (16, 17, 10), (6, 22, 7), (0, 0, 0), SNOW, kinds=('fur',) * 4, gap=2, stoop=12)
    m.box('torso', -9, top - 6, -6, 18, 7, 13, WHITE, 'fur'); m.box('torso', -5, hip + 2, -5.6, 10, 9, 1, CLOUD, 'fur')
    lit = {(x, y): SLATE[3] for x in range(1, 8) for y in range(2, 8)}
    m.box('head', -4.5, top - 1, -8, 9, 9, 8, SNOW, 'fur', marks={'front': {**lit, (2, 3): STORM[4], (6, 3): STORM[4], (1, 2): SLATE[0], (2, 2): SLATE[0], (6, 2): SLATE[0], (7, 2): SLATE[0], (4, 4): SLATE[0]}})
    m.bone('jaw', (0, top + 1, -2), 'head'); m.box('jaw', -3.5, top - 2, -8.6, 7, 3, 6, SLATE, 'fur', marks={'front': {(1, 0): WHITE[5], (5, 0): WHITE[5]}})
    for e in (1, -1):
        m.box('head', e * 4 - 1, top + 6, -5, 2, 5, 2, SLATE, 'bark', rot=(0, 0, e * 42), about=(e * 4, top + 6, -4)); m.box('head', e * 7 - 1, top + 9, -5, 2, 4, 2, SLATE, 'bark')
        for k in (0, 2, 4):
            m.box('fore_l' if e > 0 else 'fore_r', e * 11 - 2.5 + k, top - 24, -3, 1, 3, 2, SLATE, 'crystal')
    moves(m, 26, heavy=1.2, twohand=True)
    for n in ('graze', 'rest', 'glad'):
        m.anim(n, 2.4, n == 'rest', torso={'rotation': still((.5, 8, 0, 0))})
    m.anims['call'] = m.anims['stand'] = m.anims['roar']
    m.size = 1.25


def flaps(m, flap, span, legs=True):
    """Wings for what has four legs."""
    for s, e in (('l', 1), ('r', -1)):
        w = {'rotation': [0, 0, f'q.is_on_ground ? 0 : ({-e * 82} + math.sin(q.anim_time * {flap}) * {-e * 34})'], 'scale': [1, f'q.is_on_ground ? 1 : {span}', 1]}
        join(m, 'idle', **{'wing_' + s: w}); join(m, 'walk', **{'wing_' + s: w})
    m.anims['idle']['animation_length'] = 3.0
    if legs:
        for b in ('leg_fl', 'leg_fr', 'leg_bl', 'leg_br'):
            old = m.anims['walk']['bones'][b]['rotation'][0]
            tuck = -40 if b[4] == 'f' else 50
            m.anims['walk']['bones'][b]['rotation'][0] = f'q.is_on_ground ? ({old}) : {tuck}'
            join(m, 'idle', **{b: {'rotation': [f'q.is_on_ground ? 0 : {tuck * .6}', 0, 0]}})


def moth():
    """Four broad wings of the End's own dust."""
    m = Model('voidmoth')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 6, 0), 'root', (-10, 0, 0))
    m.box('torso', -2, 4, -5, 4, 4, 11, VIOLET, 'fur', marks=coat(4, 4, 11, 'fur', lambda x, y, z: CREAM if z % 4 == 3 else None)); m.box('torso', -3, 4.5, -6, 6, 5, 5, CREAM, 'fur')
    m.bone('neck', (0, 7, -6), 'torso'); m.bone('head', (0, 7, -6), 'neck', (10, 0, 0)); m.box('head', -2.5, 5, -10, 5, 4, 4, VIOLET, 'fur', marks={'front': {(0, 1): GLOW[5], (4, 1): GLOW[5], (0, 2): GLOW[4], (4, 2): GLOW[4]}})
    for e in (1, -1):
        m.box('head', e * 1.5 - .5, 9, -9.5, 1, 5, 1, CREAM, 'flat', rot=(26, 0, e * 26), about=(e * 1.5, 9, -9))
    for s, e in (('l', 1), ('r', -1)):
        ring = lambda x, y, z: GLOW if math.dist((x, z), (7, 5)) < 2 else SOOT if math.dist((x, z), (7, 5)) < 3.2 else CREAM if x >= 11 else None
        ring2 = (lambda x, y, z: ring(13 - x, y, z)) if e < 0 else ring
        a = m.bone('wing_' + s, (e * 2, 8, -3), 'torso'); m.box(a, 2 if e > 0 else -16, 8, -8, 14, 1, 11, VIOLET, 'cloth', marks=coat(14, 1, 11, 'cloth', ring2))
        b = m.bone('hind_' + s, (e * 2, 8, 2), 'torso'); m.box(b, 2 if e > 0 else -12, 7.6, 2, 10, 1, 9, VIOLET, 'cloth', marks=coat(10, 1, 9, 'cloth', lambda x, y, z: CREAM if z >= 7 else None))
    f = {}
    for s, e in (('l', 1), ('r', -1)):
        f['wing_' + s] = {'rotation': [0, 0, f'math.sin(q.anim_time * 720) * {-e * 42} + {-e * 8}']}
        f['hind_' + s] = {'rotation': [0, 0, f'math.sin(q.anim_time * 720 - 40) * {-e * 34} + {-e * 6}']}
    formula(m, 'idle', torso={'position': [0, 'math.sin(q.anim_time * 720) * -1', 0]}, **f); formula(m, 'walk', torso={'position': [0, 'math.sin(q.anim_time * 720) * -1', 0], 'rotation': [12, 0, 0]}, **f)
    common(m, (), 8, 8); m.anim('attack', .4, False, head={'rotation': still((.5, 20, 0, 0))})
    for n in ('graze', 'rest', 'call'):
        m.anim(n, 2.0, n == 'rest', torso={'rotation': still((.5, 14, 0, 0))})
    m.size = 1.0


woods(); plains(); jungle(); desert(); cold(); birds(); myths()


# Who sits on a horse is 23 pixels up, whatever the horse looks like. What is much taller or smaller at
# the back is drawn this much smaller, and made as much bigger again (`size`), rider's seat and all.
SEATS = {'elephant': 23 / 35, 'giraffe': 23 / 34, 'moose': 23 / 33, 'ostrich': 23 / 30, 'reindeer': 23 / 20, 'mossback': 23 / 27}


def fit(m, k):
    """The files of a model drawn k times as large, with the same picture on it."""
    geometry, animations = m.geometry(), m.animations()
    by = lambda v: [round(x * k, 4) for x in v]
    for bone in geometry['minecraft:geometry'][0]['bones']:
        bone['pivot'] = by(bone['pivot'])
        for c in bone.get('cubes', ()):
            (w, h, d), (u, v) = c['size'], c['uv']
            c['uv'] = {n: {'uv': at, 'uv_size': size} for n, at, size in (
                ('north', [u + d, v + d], [w, h]), ('south', [u + 2 * d + w, v + d], [w, h]), ('east', [u, v + d], [d, h]), ('west', [u + d + w, v + d], [d, h]),
                ('up', [u + d, v], [w, d]), ('down', [u + d + w, v + d], [w, -d]))}
            for part in ('origin', 'size', 'pivot'):
                if part in c:
                    c[part] = by(c[part])
            if 'inflate' in c:
                c['inflate'] = round(c['inflate'] * k, 4)
    times = lambda v: round(v * k, 4) if not isinstance(v, str) else f'({v}) * {k:.4f}'
    for a in animations['animations'].values():
        for bone in a['bones'].values():
            at = bone.get('position')
            if isinstance(at, dict):
                bone['position'] = {t: [times(x) for x in v] for t, v in at.items()}
            elif at:
                bone['position'] = [times(x) for x in at]
    return geometry, animations


if __name__ == '__main__':
    if len(sys.argv) < 3:
        os.makedirs(OUT, exist_ok=True)
    pick = [n.split(':')[0] for n in sys.argv[2:]] or list(MODELS)
    for n in dict.fromkeys(pick):
        m = MODELS[n]
        apart(m)
        im = m.pack()
        assert len(m.bones) <= 64 and len(m.cubes) <= 512 and len(n) <= 10 and len(m.anims) <= 64, n
        if len(sys.argv) < 3:
            # The egg wears the two ramps there is most of.
            much = {}
            for c in m.cubes:
                much.setdefault(id(c['r']), [0, c['r']])[0] += c['s'][0] * c['s'][1] + c['s'][1] * c['s'][2]
            r = [r for _, r in sorted(much.values(), key=lambda v: -v[0])] * 2
            egg(r[0], r[1]).save(f'{OUT}/{n}_egg.png')
            im.save(f'{OUT}/{n}.png')
            geometry, animations = fit(m, SEATS[n]) if n in SEATS else (m.geometry(), m.animations())
            json.dump(geometry, open(f'{OUT}/{n}.geo.json', 'w'), separators=(',', ':'))
            json.dump(animations, open(f'{OUT}/{n}.animation.json', 'w'), separators=(',', ':'))
    if len(sys.argv) < 3:
        # How big each is made, how wide and high it is before that, in blocks, and what it can do.
        with open(f'{OUT}/list.txt', 'w') as f:
            for n, m in MODELS.items():
                body = [c for c in m.cubes if c['bone'] in ('torso', 'root')] or m.cubes
                w = max(c['o'][0] + c['s'][0] for c in body) * 2 / 16
                h = max(c['o'][1] + c['s'][1] for c in body) / 16
                k = SEATS.get(n, 1)
                f.write(f"{n} {round(m.size / k, 3)} {w * k:.2f} {h * k:.2f} {' '.join(m.anims)}\n")
    if len(sys.argv) > 1:
        from PIL import Image, ImageDraw
        ims = []
        for n in sys.argv[2:] or MODELS:
            n, *p = n.split(':')
            yaw, pitch = (float(p[2]), float(p[3])) if len(p) > 3 else (32, -14)
            i = preview(MODELS[n], yaw, pitch, 9, *(p[0], float(p[1])) if p and p[0] else ())
            i.thumbnail((370, 340)); ImageDraw.Draw(i).text((4, 2), n, fill=(255, 255, 255)); ims.append(i)
        rows = [ims[k:k + 5] for k in range(0, len(ims), 5)]
        sheet = Image.new('RGB', (1890, sum(max(i.height for i in r) + 6 for r in rows)), (120, 140, 160))
        y = 0
        for r in rows:
            for k, i in enumerate(r):
                sheet.paste(i, (k * 378, y))
            y += max(i.height for i in r) + 6
        sheet.save(sys.argv[1])
    print(len(MODELS), 'animals', {n: (MODELS[n].side, len(MODELS[n].bones), len(MODELS[n].cubes)) for n in pick})
