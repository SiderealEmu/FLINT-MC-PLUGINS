#!/usr/bin/env python3
"""The crews of Broadside's ships: shapes, pictures and movements (plugins/broadside/assets/mobs/). Built from boxes and colour
ramps with Landmarks' tools; nothing comes from another mod or from the game.

    python3 tools/broadside/crew.py [preview.png]

Besides what plays by itself they have `stride`, `aim`, `fire`, `load`, `steer`, `light` and `cheer`. The game's `walk` looks
like `idle`: it goes by how far somebody moves in the world, and who stands on a ship that sails would walk on the spot.
The plugin plays `stride` when they walk on the deck.
"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '../landmarks'))
import models
from models import BONE, GOLD, STEEL, Model, dots, preview, ramp

models.MODELS.clear()
OUT = os.path.join(HERE, '../../plugins/broadside/assets/mobs')

SKIN = [ramp('6d4530', '8f5f43', 'b07c5a', 'c89672', 'dcae8a', 'efcaa8'), ramp('4b2d1e', '684029', '855638', 'a06c49', 'b98660', 'd1a27c'), ramp('2f1d14', '452b1d', '5c3b29', '744d37', '8c6248', 'a67a5d')]
HAIR = [ramp('140e0a', '221811', '33241a', '463326', '5a4433', '705742'), ramp('5a2e13', '7a421d', '98592c', 'b57440', 'cf9158', 'e5b07c'), ramp('55555a', '77777d', '98989f', 'b6b6bd', 'd2d2d8', 'ececf0')]
WHITE = ramp('8d8a80', 'aeaba0', 'cac7bc', 'dedbd1', 'eeece4', 'fbfaf6')
NAVY = ramp('0d1530', '16234a', '213468', '2f4a8c', '4766ac', '6d8bc8')
RED = ramp('340a0a', '561213', '7d1e1d', 'a3302a', 'c44d40', 'de7762')
BROWN = ramp('24160d', '3b2516', '553722', '704b30', '8b6243', 'a67c5a')
BLACK = ramp('0c0c10', '17171d', '24242c', '34343e', '474753', '5e5e6b')
TAN = ramp('4e3c22', '6d5633', '8e7347', 'ab8f5f', 'c5ab7b', 'dcc79c')
GREEN = ramp('10260f', '1c3f1a', '2d5d28', '447d3a', '629c52', '8abb75')
ROT = ramp('1a1c18', '2a2e27', '3d4339', '535b4e', '6b7566', '86907f')
PLUM = ramp('1a0b1e', '2c1433', '43204d', '5d2f69', '7a4487', '9a63a7')
GLOW = ramp('0d4a52', '14808a', '22b9b8', '58e6d4', 'a4ffe9', 'f0fffa')


def body(m, bones):
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 12, 0), 'root'); m.bone('head', (0, 24, 0), 'body')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('leg_' + s, (e * 2, 12, 0), 'root'); m.bone('arm_' + s, (e * 5, 22, 0), 'body')
    m.bone('rightItem', (-6, 15, 1), 'arm_r'); m.bone('leftItem', (6, 15, 1), 'arm_l')


def human(m, skin, hair, shirt, trousers, boots, eye=(58, 84, 120), stripes=None, beard=False, belt=BROWN):
    body(m, False)
    m.both('leg_l', 'leg_r', 0, 0, -2, 4, 12, 4, trousers, 'cloth'); m.both('leg_l', 'leg_r', 0, 0, -2, 4, 5, 4, boots, 'flat', inflate=.25)
    lines = {(x, y): stripes[3] for x in range(24) for y in range(12) if y % 3 == 1} if stripes else {}
    m.box('body', -4, 12, -2, 8, 12, 4, shirt, 'cloth', marks={'all': lines})
    m.box('body', -4, 12, -2, 8, 2, 4, belt, 'flat', inflate=.3, marks={'front': dots(GOLD[4], (3, 0), (4, 0), (3, 1), (4, 1))})
    m.both('arm_l', 'arm_r', 4, 14, -2, 4, 10, 4, shirt, 'cloth', marks={'all': lines}); m.both('arm_l', 'arm_r', 4, 12, -2, 4, 2, 4, skin)
    f = {(1, 4): (246, 246, 240), (6, 4): (246, 246, 240), (2, 4): eye, (5, 4): eye, (1, 3): hair[1], (2, 3): hair[1], (5, 3): hair[1], (6, 3): hair[1], (3, 6): skin[1], (4, 6): skin[1]}
    m.box('head', -4, 24, -4, 8, 8, 8, skin, 'flat', marks={'front': f}); m.box('head', -1, 26, -5, 2, 2, 1, skin)
    m.box('head', -4, 30, -4, 8, 2, 8, hair, 'bark', inflate=.3); m.box('head', -4, 25, 2, 8, 6, 2, hair, 'bark', inflate=.35)
    if beard:
        m.box('head', -4, 23, -5, 8, 3, 1, hair, 'bark'); m.both('head', 'head', 3, 24, -4, 1, 4, 3, hair, 'bark', inflate=.2)


def skeleton(m, eye=GLOW):
    body(m, True)
    m.both('leg_l', 'leg_r', 1, 0, -1, 2, 12, 2, BONE, 'bark')
    ribs = {(x, y): BONE[0] for x in range(8) for y in range(12) if (y % 2 == 1 and 0 < x < 7 and y < 8) or (y >= 8 and (x < 3 or x > 4))}
    m.box('body', -4, 12, -2, 8, 12, 4, BONE, 'bark', marks={'front': ribs, 'back': ribs})
    m.both('arm_l', 'arm_r', 4, 12, -1, 2, 12, 2, BONE, 'bark')
    dark = BONE[0]
    f = {**dots(dark, (1, 3), (2, 3), (5, 3), (6, 3), (1, 4), (6, 4), (3, 5), (4, 5)), **dots(eye[4], (2, 4), (5, 4)), **dots(dark, *[(x, 7) for x in range(1, 7)]), **dots(BONE[5], (2, 7), (4, 7), (6, 7))}
    m.box('head', -4, 24, -4, 8, 8, 8, BONE, 'flat', marks={'front': f})


def bandana(m, r):
    m.box('head', -4, 29, -4, 8, 3, 8, r, 'cloth', inflate=.4); m.box('head', 2, 26, 4, 2, 4, 1, r, 'cloth'); m.box('head', 1, 28, 4, 2, 2, 1, r)


def cap(m, r, brim=None):
    m.box('head', -4, 31, -4, 8, 2, 8, r, 'cloth', inflate=.6)
    if brim:
        m.box('head', -5, 31, -5, 10, 1, 10, brim)


def tricorne(m, r, trim, plume=None):
    m.box('head', -6, 32, -6, 12, 1, 12, r, 'flat'); m.box('head', -4, 32, -4, 8, 4, 8, r, 'cloth', inflate=.2)
    for a in ((-6, 33, -6, 12, 2, 1), (-6, 33, 5, 12, 2, 1), (-6, 33, -5, 1, 2, 10), (5, 33, -5, 1, 2, 10)):
        m.box('head', *a, r, 'flat', marks={f: {(x, 0): trim[4] for x in range(12)} for f in ('front', 'back', 'left', 'right')})
    if plume:
        m.box('head', 3, 34, -3, 2, 5, 5, plume, 'fur')


def coat(m, r, trim, tails=True, epaulettes=True, thin=False):
    front = {(x, y): r[0] for x in (3, 4) for y in range(12)} | {(2, y): trim[4] for y in range(1, 11, 2)} | {(5, y): trim[4] for y in range(1, 11, 2)}
    m.box('body', -4, 13, -2, 8, 11, 4, r, 'cloth', inflate=.45, marks={'front': front})
    if tails:
        m.box('body', -4, 5, 1, 8, 8, 2, r, 'cloth', inflate=.4, marks={'back': {(x, 7): trim[4] for x in range(8)}})
        m.both('body', 'body', 3, 6, -2, 1, 7, 3, r, 'cloth', inflate=.4)
    w = 2 if thin else 4
    m.both('arm_l', 'arm_r', 4, 14, -w // 2, w, 10, w, r, 'cloth', inflate=.4, marks={'all': {(x, 9): trim[4] for x in range(4 * w)}})
    if epaulettes:
        m.both('arm_l', 'arm_r', 4, 23, -2, w + 1, 2, 4, trim, 'plate')


def moves(m):
    still = lambda *k: [(0, 0, 0, 0), *k, (1, 0, 0, 0)]
    rest = dict(root={'position': [(0, 0, 0, 0), (1, 0, 0, 0)]}, body={'rotation': still((.5, 1.5, 0, 0))}, head={'rotation': still((.3, 1, 7, 0), (.7, 0, -7, 0))}, arm_l={'rotation': [(0, 0, 0, -3), (.5, -3, 0, -6), (1, 0, 0, -3)]}, arm_r={'rotation': [(0, 0, 0, 3), (.5, -3, 0, 6), (1, 0, 0, 3)]})
    m.anim('idle', 4.0, True, **rest); m.anim('walk', 4.0, True, **rest)
    s = 32
    m.anim('stride', .8, True, root={'position': still((.25, 0, .6, 0), (.5, 0, 0, 0), (.75, 0, .6, 0))}, body={'rotation': [(0, 4, 3, 0), (.5, 4, -3, 0), (1, 4, 3, 0)]},
           leg_l={'rotation': [(0, s, 0, 0), (.5, -s, 0, 0), (1, s, 0, 0)]}, leg_r={'rotation': [(0, -s, 0, 0), (.5, s, 0, 0), (1, -s, 0, 0)]},
           arm_l={'rotation': [(0, -s, 0, -3), (.5, s, 0, -3), (1, -s, 0, -3)]}, arm_r={'rotation': [(0, s * .7, 0, 3), (.5, -s * .7, 0, 3), (1, s * .7, 0, 3)]})
    held = lambda *xyz: {'rotation': [(0, *xyz), (1, *xyz)]}
    up = dict(arm_r=(-88, 16, 0), arm_l=(-86, -40, 0))
    m.anim('aim', 1.0, True, body=held(0, 0, 0), **{k: held(*v) for k, v in up.items()})
    kick = lambda v, x: {'rotation': [(0, *v), (.15, v[0] - x, v[1], v[2]), (.5, *v), (1, 0, 0, 0)]}
    m.anim('fire', .7, False, body={'rotation': still((.15, -9, 0, 0))}, arm_r=kick(up['arm_r'], 22), arm_l=kick(up['arm_l'], 16))
    m.anim('load', 1.6, True, arm_r=held(-42, 24, 0), arm_l={'rotation': [(0, -96, -30, 0), (.25, -52, -34, 0), (.5, -96, -30, 0), (.75, -52, -34, 0), (1, -96, -30, 0)]}, head=held(16, 0, 0))
    m.anim('steer', 3.0, True, arm_r={'rotation': [(0, -62, 14, 0), (.5, -84, 14, 0), (1, -62, 14, 0)]}, arm_l={'rotation': [(0, -84, -14, 0), (.5, -62, -14, 0), (1, -84, -14, 0)]}, head={'rotation': still((.3, 0, 12, 0), (.7, 0, -12, 0))})
    m.anim('light', .8, False, body={'rotation': still((.3, 16, 0, 0), (.6, 16, 0, 0))}, arm_r={'rotation': still((.3, -74, 0, 0), (.6, -70, 0, 0))}, arm_l={'rotation': still((.4, -120, -50, 0), (.7, -120, -50, 0))})
    m.anim('cheer', 1.0, True, arm_r={'rotation': [(0, -160, 0, 14), (.5, -176, 0, 24), (1, -160, 0, 14)]}, arm_l={'rotation': [(0, -176, 0, -24), (.5, -160, 0, -14), (1, -176, 0, -24)]}, root={'position': still((.5, 0, 1.6, 0))})
    m.anim('attack', .5, False, body={'rotation': still((.35, 0, 16, 0), (.6, 8, -20, 0))}, arm_r={'rotation': still((.35, -150, 0, 10), (.6, -36, 0, -10))}, arm_l={'rotation': still((.4, -30, 0, 0))})
    m.anim('hurt', .3, False, body={'rotation': still((.3, -10, 0, 3))}, head={'rotation': still((.3, -10, 0, 0))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (.5, -30, 0, 0), (1, -88, 0, 0)], 'position': [(0, 0, 0, 0), (1, 0, 2, 0)]}, arm_l={'rotation': [(0, 0, 0, 0), (1, -20, 0, -60)]}, arm_r={'rotation': [(0, 0, 0, 0), (1, -20, 0, 60)]})


def make():
    m = Model('tar1'); human(m, SKIN[0], HAIR[1], WHITE, NAVY, BROWN, stripes=NAVY); bandana(m, RED)
    m = Model('tar2'); human(m, SKIN[1], HAIR[0], WHITE, BROWN, BLACK, (60, 40, 26), stripes=RED, beard=True); cap(m, NAVY)
    m = Model('tar3'); human(m, SKIN[2], HAIR[0], TAN, NAVY, BROWN, (44, 30, 20)); m.box('head', -7, 31, -7, 14, 1, 14, TAN, 'bark'); m.box('head', -4, 32, -4, 8, 3, 8, TAN, 'bark'); m.box('body', -4, 13, -2, 8, 11, 4, GREEN, 'cloth', inflate=.35, marks={'front': {(x, y): (0, 0, 0, 0) for x in (3, 4) for y in range(11)}})
    m = Model('marine'); human(m, SKIN[0], HAIR[0], WHITE, WHITE, BLACK); coat(m, NAVY, WHITE, epaulettes=False)
    m.box('body', -1, 13, -3, 2, 11, 1, WHITE, 'flat', rot=(0, 0, 35), about=(0, 18, -3)); m.box('head', -4, 31, -4, 8, 6, 8, BLACK, 'cloth', inflate=.3, marks={'front': dots(GOLD[4], (3, 3), (4, 3), (3, 4), (4, 4), (3, 2), (4, 2))}); m.box('head', -4, 31, -6, 8, 1, 2, BLACK)
    m = Model('captain'); human(m, SKIN[1], HAIR[2], WHITE, WHITE, BLACK, beard=True); coat(m, NAVY, GOLD); tricorne(m, NAVY, GOLD, WHITE)
    m = Model('merchant'); human(m, SKIN[0], HAIR[1], WHITE, BROWN, BROWN, (70, 100, 60), beard=True); coat(m, RED, GOLD, epaulettes=False); m.box('head', -6, 32, -6, 12, 1, 12, BROWN); m.box('head', -4, 32, -4, 8, 4, 8, BROWN, 'cloth'); m.box('head', 3, 33, -2, 2, 5, 4, GREEN, 'fur')
    m = Model('bones1'); skeleton(m); bandana(m, RED); m.box('body', -4, 11, -2, 8, 4, 4, BROWN, 'cloth', inflate=.4); m.both('leg_l', 'leg_r', 0, 7, -2, 3, 5, 4, BROWN, 'cloth')
    m = Model('bones2'); skeleton(m); m.box('head', -4, 30, -4, 8, 3, 8, ROT, 'cloth', inflate=.5)
    m.box('body', -4, 13, -2, 8, 11, 4, ROT, 'cloth', inflate=.4, marks={'front': {(x, y): (0, 0, 0, 0) for x in range(2, 6) for y in range(11)}}); m.both('leg_l', 'leg_r', 0, 6, -2, 3, 6, 4, ROT, 'cloth')
    m = Model('bonecapt'); skeleton(m); coat(m, PLUM, GOLD, thin=True); tricorne(m, BLACK, GOLD, RED); m.box('head', 0, 27, -5, 3, 3, 1, BLACK)
    m = Model('admiral'); skeleton(m, ramp('3a0408', '7a0a12', 'c0161c', 'f03a2c', 'ff7a52', 'ffd2a0')); coat(m, BLACK, GOLD, thin=True); tricorne(m, BLACK, GOLD, WHITE)
    m.box('head', -4, 21, -5, 8, 4, 1, WHITE, 'bark'); m.box('head', -3, 18, -5, 6, 3, 1, WHITE, 'bark'); m.box('body', -5, 4, 3, 10, 20, 1, RED, 'cloth'); m.both('leg_l', 'leg_r', 0, 0, -2, 3, 9, 4, BLACK, 'flat')
    m.box('body', -1, 15, -3, 2, 2, 1, GOLD, 'glow')
    for m in models.MODELS.values():
        moves(m)


if __name__ == '__main__':
    make()
    os.makedirs(OUT, exist_ok=True)
    first = None
    for m in models.MODELS.values():
        m.pack().save(os.path.join(OUT, m.name + '.png'))
        json.dump(m.geometry(), open(os.path.join(OUT, m.name + '.geo.json'), 'w'), separators=(',', ':'))
        first = first or m
    json.dump(first.animations(), open(os.path.join(OUT, 'crew.animation.json'), 'w'), separators=(',', ':'))
    print(len(models.MODELS), 'shapes')
    if len(sys.argv) > 1:
        from PIL import Image
        ims = [preview(m, 30, 12, 7, p, .3) for m in models.MODELS.values() for p in (None,)] + [preview(models.MODELS[n], 50, 12, 7, p, .4) for n, p in (('marine', 'aim'), ('tar1', 'load'), ('tar2', 'steer'), ('bones1', 'stride'), ('bonecapt', 'attack'), ('tar3', 'light'))]
        w, h = max(i.width for i in ims), max(i.height for i in ims)
        out = Image.new('RGB', (w * 8, h * 2), (120, 140, 160))
        for k, i in enumerate(ims):
            out.paste(i, (k % 8 * w, k // 8 * h + h - i.height))
        out.save(sys.argv[1])
