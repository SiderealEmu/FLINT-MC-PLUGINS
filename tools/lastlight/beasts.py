#!/usr/bin/env python3
"""Shapes, pictures and movements of Lastlight's creatures, bosses and champions
(plugins/lastlight/assets/mobs/), built from boxes and colour ramps with Landmarks' tools. Nothing
comes from another mod.

    python3 tools/lastlight/beasts.py [preview.png [name[:movement:share] ...]]
"""
import json, math, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '../landmarks'))
import models
from models import (BONE, CLOTH_BLACK, CLOTH_BLUE, COPPER, GOLD, GREY, NIGHT, PALE, SKIN, SNOW, STEEL, VIOLET, VOID, Model, biped, dots, eyes, moves, preview, ramp, robe)

models.MODELS.clear()
MODELS = models.MODELS
OUT = os.path.join(HERE, '../../plugins/lastlight/assets/mobs')

DUSK = ramp('1a1030', '2b1b4d', '43296f', '614095', '8762bb', 'b592dd')
TEAL = ramp('0a2b33', '12505a', '1f7f86', '3fb3b0', '7fe0d2', 'd8fff3')
GLASS = ramp('4b1766', '7a2ba0', 'ab4bd0', 'd57bee', 'f0b2ff', 'ffe9ff')
MILK = ramp('6f6a86', '9791ae', 'bcb7cf', 'd8d4e6', 'ece9f5', 'ffffff')
STAR = ramp('5a3a10', 'a36a1c', 'e8a93a', 'ffd56b', 'fff0b0', 'ffffff')
BLUESTAR = ramp('123a66', '1f69a8', '46a6e0', '8ed6fa', 'cdf2ff', 'ffffff')
HUSH = ramp('07080c', '0f1117', '191c25', '252934', '363b48', '4c5260')
ENDSTONE = ramp('6b6a45', '94935f', 'b9b87c', 'd8d79b', 'ecebb8', 'fbfad8')


def still(*k):
    return [(0, 0, 0, 0), *k, (1, 0, 0, 0)]


def wave(*xyz):
    """There, to the other side and back."""
    x, y, z = xyz
    return [(0, x, y, z), (.5, -x, -y, -z), (1, x, y, z)]


def flier(m, period, wing=28, **more):
    """What everything with wings does."""
    flap = lambda e, a: {'rotation': [(0, 0, 0, e * a), (.5, 0, 0, -e * a), (1, 0, 0, e * a)]}
    for name, length, a in (('idle', period, wing), ('walk', period * .7, wing * 1.25)):
        m.anim(name, length, True, root={'position': still((.5, 0, 1.6, 0))}, wing_l=flap(1, a), wing_r=flap(-1, a), tip_l=flap(1, a * .8), tip_r=flap(-1, a * .8), **more)
    m.anim('attack', .5, False, root={'rotation': still((.4, 22, 0, 0)), 'position': still((.4, 0, 0, -4))})
    m.anim('hurt', .3, False, root={'rotation': still((.3, -14, 0, 8))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (1, 30, 0, 150)], 'position': [(0, 0, 0, 0), (1, 0, -4, 0)]})


# ================================================================ creatures
def drifter():
    """A broad, slow ray that swims through the void."""
    m = Model('drifter')
    m.bone('root', (0, 6, 0)); m.bone('torso', (0, 6, 0), 'root')
    m.box('torso', -5, 4, -10, 10, 4, 20, DUSK, 'fur', marks={'up': {(x, y): TEAL[4] for x, y in ((4, 3), (5, 3), (4, 7), (5, 7), (3, 11), (6, 11), (4, 15), (5, 15))}})
    m.box('torso', -4, 3.5, -8, 8, 1, 16, MILK, 'flat')
    m.bone('head', (0, 6, -10), 'torso')
    m.box('head', -4, 4, -14, 8, 4, 4, DUSK, 'fur', marks={'front': eyes(8, 1, 4, TEAL[5], (1, 1))})
    m.both('head', 'head', 3, 5, -18, 1, 1, 5, TEAL, 'glow')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('wing_' + s, (e * 5, 6, 0), 'torso'); m.bone('tip_' + s, (e * 14, 6, 0), 'wing_' + s)
    m.both('wing_l', 'wing_r', 5, 5, -8, 9, 2, 15, DUSK, 'fur', marks={'up': {(x, y): TEAL[3] for x in range(9) for y in range(15) if (x * 2 + y) % 9 == 0}})
    m.both('tip_l', 'tip_r', 14, 5.5, -5, 8, 1, 9, DUSK, 'fur', marks={'up': {(x, 8): TEAL[4] for x in range(8)}})
    m.bone('tail', (0, 6, 10), 'torso'); m.box('tail', -1, 5, 10, 2, 2, 12, DUSK, 'fur')
    m.bone('fin', (0, 6, 22), 'tail'); m.box('fin', -.5, 5.5, 22, 1, 1, 10, TEAL, 'glow'); m.box('fin', -2, 5.5, 30, 4, 1, 4, TEAL, 'glow')
    flier(m, 3.0, 22, tail={'rotation': wave(0, 10, 0)}, fin={'rotation': wave(0, 16, 0)})


def lanternmoth():
    """A moth as large as a cat that carries its own light."""
    m = Model('lanternmoth')
    m.bone('root', (0, 7, 0)); m.bone('torso', (0, 7, 0), 'root')
    m.box('torso', -2, 5, -4, 4, 4, 5, MILK, 'fur'); m.box('torso', -2.5, 5.5, -5, 5, 4, 3, SNOW, 'fur')
    m.bone('tail', (0, 7, 1), 'torso', (24, 0, 0)); m.box('tail', -2, 5, 1, 4, 4, 7, STAR, 'glow')
    m.bone('head', (0, 7.5, -5), 'torso'); m.box('head', -2, 6, -8, 4, 3, 3, MILK, 'fur', marks={'front': eyes(4, 1, 2, VOID[0], (1, 1)), 'left': dots(VOID[0], (1, 1)), 'right': dots(VOID[0], (1, 1))})
    for e in (-1, 1):
        b = m.bone('feeler_' + ('l' if e > 0 else 'r'), (e, 9, -7), 'head', (-40, 0, e * 18)); m.box(b, e - .5, 9, -7.5, 1, 6, 1, DUSK, 'fur'); m.box(b, e - 1, 14, -8, 2, 2, 2, STAR, 'glow')
    spot = {(x, y): STAR[3] for x in range(8) for y in range(9) if (x - 5) ** 2 + (y - 4) ** 2 in (4, 5, 1, 0)} | {(5, 4): VIOLET[1]}
    for s, e in (('l', 1), ('r', -1)):
        m.bone('wing_' + s, (e * 2, 8.5, -2), 'torso', (0, e * 12, 0)); m.bone('tip_' + s, (e * 2, 8.5, 1), 'torso', (0, -e * 24, 0))
    m.both('wing_l', 'wing_r', 2, 8, -7, 8, 1, 9, GLASS, 'cloth', marks={'up': spot, 'down': spot}); m.both('tip_l', 'tip_r', 2, 7.5, 0, 6, 1, 7, DUSK, 'cloth', marks={'up': dots(STAR[3], (3, 3), (4, 3), (3, 4), (4, 4))})
    m.both('torso', 'torso', 1, 3, -3, 1, 2, 1, DUSK); m.both('torso', 'torso', 1, 3, 0, 1, 2, 1, DUSK)
    flier(m, .5, 42)


def stargrazer():
    """A gentle beast as large as an ox. The herds graze on moonmoss; stars settle in their wool."""
    m = Model('stargrazer')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 14, 0), 'root')
    twinkle = {(x, y): STAR[4] for x in range(24) for y in range(12) if (x * 7 + y * 11) % 29 == 0}
    m.box('torso', -7, 11, -11, 14, 12, 22, MILK, 'fur', marks={'left': twinkle, 'right': twinkle, 'up': twinkle}); m.box('torso', -8, 9, -8, 16, 12, 16, MILK, 'fur', marks={'left': twinkle, 'right': twinkle})
    m.box('torso', -5, 23, -9, 10, 3, 14, SNOW, 'fur', marks={'up': twinkle}); m.box('torso', -4, 25, -7, 3, 5, 3, TEAL, 'glow'); m.box('torso', 1, 25, -1, 3, 4, 3, TEAL, 'glow'); m.box('torso', -3, 25, 3, 2, 3, 2, TEAL, 'glow')
    m.bone('neck', (0, 19, -10), 'torso', (-24, 0, 0)); m.box('neck', -3, 15, -19, 6, 7, 10, MILK, 'fur')
    m.bone('head', (0, 20, -18), 'neck', (24, 0, 0)); m.box('head', -4, 16, -27, 8, 7, 9, DUSK, 'fur', marks={'left': dots(STAR[4], (3, 2), (4, 2)), 'right': dots(STAR[4], (4, 2), (5, 2)), 'front': dots(DUSK[0], (2, 4), (5, 4))}); m.box('head', -3, 15, -30, 6, 5, 4, DUSK, 'fur', marks={'front': dots(DUSK[0], (1, 1), (4, 1))})
    for s, e in (('l', 1), ('r', -1)):  # horns like a lyre
        b = m.bone('horn_' + s, (e * 3, 22, -21), 'head', (0, 0, e * 28)); m.box(b, e * 3 - 1, 22, -22, 2, 8, 2, GOLD, 'plate')
        c = m.bone('horn2_' + s, (e * 3, 30, -21), b, (0, 0, -e * 46)); m.box(c, e * 3 - 1, 29, -22, 2, 7, 2, STAR, 'glow')
        d = m.bone('ear_' + s, (e * 4, 21, -20), 'head', (0, 0, -e * 12)); m.box(d, 4 if e > 0 else -8, 20, -21, 4, 2, 1, DUSK, 'fur')
    for n, x, z in (('leg_l', 4.5, -8), ('leg_r', -4.5, -8), ('hind_l', 4.5, 8), ('hind_r', -4.5, 8)):
        m.bone(n, (x, 12, z), 'root'); m.box(n, x - 2, 0, z - 2, 4, 12, 4, DUSK, 'fur'); m.box(n, x - 2.5, 0, z - 2.5, 5, 2, 5, STAR, 'plate')
    m.bone('tail', (0, 21, 11), 'torso', (20, 0, 0)); m.box('tail', -1, 11, 11, 2, 10, 2, MILK, 'fur'); m.box('tail', -1.5, 8, 10.5, 3, 4, 3, TEAL, 'glow')
    graze = [(0, 0, 0, 0), (.3, 0, 6, 0), (.45, 46, 0, 0), (.7, 50, 0, 0), (.85, 0, -5, 0), (1, 0, 0, 0)]
    m.anim('idle', 8.0, True, neck={'rotation': graze}, tail={'rotation': [(k / 8, 0, 0, 10 * (-1) ** k) for k in range(9)]}, torso={'position': still((.5, 0, -.4, 0))})
    m.anim('walk', 1.3, True, leg_l={'rotation': wave(26, 0, 0)}, leg_r={'rotation': wave(-26, 0, 0)}, hind_l={'rotation': wave(-26, 0, 0)}, hind_r={'rotation': wave(26, 0, 0)}, neck={'rotation': wave(3, 0, 0)}, tail={'rotation': wave(0, 0, 12)}, torso={'rotation': wave(0, 0, 1.5)})
    m.anim('hurt', .3, False, neck={'rotation': still((.3, -18, 0, 0))}, torso={'rotation': still((.3, -4, 0, 0))})
    m.anim('attack', .5, False, neck={'rotation': still((.4, 30, 0, 0))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (1, 0, 0, 88)], 'position': [(0, 0, 0, 0), (1, 0, 5, 0)]})


def gloamling():
    """A forest imp: mostly eyes and claws under a cap of leaves."""
    m = Model('gloamling')
    hip, top, _ = biped(m, (3, 6, 3), (8, 8, 6), (3, 11, 3), (10, 9, 8), DUSK, kinds=('fur',) * 4, gap=1)
    m.box('head', -5.2, top - .2, -4.3, 10, 9, 1, DUSK, 'fur', marks={'front': {**eyes(10, 3, 2, TEAL[5], (3, 3)), **dots(VOID[0], (3, 4), (7, 4), (2, 4), (6, 4)), **dots(MILK[5], *[(x, 7) for x in range(2, 8, 2)]), **dots(VOID[0], *[(x, 7) for x in range(3, 8, 2)])}})
    m.box('head', -6, top + 7, -5, 12, 3, 10, GLASS, 'fur'); m.box('head', -4, top + 10, -3, 8, 2, 6, GLASS, 'fur')
    for s, e in (('l', 1), ('r', -1)):
        b = m.bone('ear_' + s, (e * 5, top + 5, 0), 'head', (0, 0, e * -24)); m.box(b, 5 if e > 0 else -11, top + 4, -1, 6, 3, 2, DUSK, 'fur')
    for k in (0, 1, 2):
        m.both('fore_l', 'fore_r', 4 + k, top - 13, -1 - (k % 2), 1, 3, 1, TEAL, 'crystal')
    b = m.bone('sprig', (0, top + 12, 0), 'head', (-12, 0, 8)); m.box(b, -.5, top + 12, -.5, 1, 5, 1, DUSK, 'bark'); m.box(b, -1.5, top + 16, -1.5, 3, 3, 3, TEAL, 'glow')
    moves(m, 42)


def shardback():
    """A crab of glass."""
    m = Model('shardback')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 7, 0), 'root')
    m.box('torso', -8, 5, -6, 16, 5, 12, GLASS, 'plate'); m.box('torso', -6, 10, -5, 12, 2, 10, GLASS, 'crystal')
    for i, (x, z, h, rx, rz) in enumerate(((-4, 2, 9, -18, 20), (0, 3, 13, -14, 0), (4, 2, 9, -18, -20), (-2, -2, 7, 8, 12), (3, -2, 6, 8, -14))):
        b = m.bone(f'shard{i}', (x, 11, z), 'torso', (rx, 0, -rz)); m.box(b, x - 1, 10, z - 1, 3 if i == 1 else 2, h, 3 if i == 1 else 2, VIOLET if i % 2 else GLASS, 'crystal')
    m.bone('head', (0, 8, -6), 'torso')
    for s, e in (('l', 1), ('r', -1)):
        m.box('head', e * 2.5 - .5, 9, -7, 1, 4, 1, GLASS); m.box('head', e * 2.5 - 1, 12, -7.5, 2, 2, 2, STAR, 'glow', marks={'front': dots(VOID[0], (0, 1), (1, 1))})
        a = m.bone('arm_' + s, (e * 7, 7, -5), 'torso', (0, -e * 8, 0)); m.box(a, e * 7 - 1.5, 5.5, -11, 3, 3, 7, GLASS, 'plate')
        c = m.bone('claw_' + s, (e * 7, 7, -11), a); m.box(c, e * 7 - 3, 5, -17, 6, 4, 6, GLASS, 'crystal'); m.box(c, e * 7 - 3, 5.5, -21, 2, 3, 4, MILK, 'crystal'); m.box(c, e * 7 + 1, 5.5, -21, 2, 3, 4, MILK, 'crystal')
    w = {}
    for i in range(3):
        for s, e in (('l', 1), ('r', -1)):
            z = -3 + i * 3.5
            b = m.bone(f'leg_{s}{i}', (e * 7, 7, z), 'root', (0, -e * (-24 + i * 24), -e * 22)); m.box(b, 7 if e > 0 else -14, 6, z - 1, 7, 2, 2, GLASS, 'plate')
            k = m.bone(f'shin_{s}{i}', (e * 14, 7, z), b, (0, 0, e * 78)); m.box(k, 14 if e > 0 else -23, 6.5, z - .5, 9, 1, 1, VIOLET, 'crystal')
            p = 1 if (i + (e > 0)) % 2 else -1
            w[b] = {'rotation': [(0, 0, p * 18, 0), (.25, 0, 0, -e * 14 * (p > 0)), (.5, 0, -p * 18, 0), (.75, 0, 0, -e * 14 * (p < 0)), (1, 0, p * 18, 0)]}
    snap = lambda e: {'rotation': [(0, 0, 0, 0), (.1, 0, e * 14, 0), (.2, 0, 0, 0), (.3, 0, e * 14, 0), (.4, 0, 0, 0), (1, 0, 0, 0)]}
    m.anim('idle', 3.0, True, torso={'position': still((.5, 0, -.6, 0))}, claw_l=snap(-1), claw_r=snap(1))
    m.anim('walk', .6, True, **w)
    m.anim('attack', .5, False, arm_l={'rotation': still((.3, -40, 20, 0), (.55, 10, -30, 0)), 'position': still((.55, 0, 0, -4))}, arm_r={'rotation': still((.3, -40, -20, 0), (.55, 10, 30, 0)), 'position': still((.55, 0, 0, -4))})
    m.anim('hurt', .3, False, torso={'rotation': still((.3, -8, 0, 4))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (1, 0, 0, 178)], 'position': [(0, 0, 0, 0), (.5, 0, 12, 0), (1, 0, 13, 0)]})


def riftstalker():
    """A hound of void with a rift for a throat: it runs, vanishes and is behind you."""
    m = Model('riftstalker')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 15, 0), 'root', (-6, 0, 0))
    crack = {(x, y): VIOLET[4] for x, y in ((3, 2), (4, 3), (5, 3), (6, 4), (8, 3), (9, 2), (10, 3), (12, 5), (13, 4))}
    m.box('torso', -4, 11, -9, 8, 9, 9, VOID, 'fur', marks={'left': crack, 'right': crack}); m.box('torso', -3, 12, 0, 6, 6, 10, VOID, 'fur', marks={'left': crack, 'right': crack})
    for i in range(5):  # the ridge
        b = m.bone(f'spine{i}', (0, 19, -7 + i * 4), 'torso', (-28, 0, 0)); m.box(b, -.5, 18, -8 + i * 4, 1, 6 - i // 2, 3, VIOLET, 'crystal')
    m.bone('neck', (0, 17, -8), 'torso', (-14, 0, 0)); m.box('neck', -2.5, 14, -13, 5, 6, 6, VOID, 'fur')
    m.bone('head', (0, 18, -13), 'neck', (20, 0, 0)); m.box('head', -3.5, 16, -19, 7, 5, 7, VOID, 'fur', marks={'front': eyes(7, 1, 3, VIOLET[5], (2, 1)), 'left': dots(VIOLET[5], (1, 1), (2, 1)), 'right': dots(VIOLET[5], (4, 1), (5, 1))}); m.box('head', -2, 17, -25, 4, 3, 6, VOID, 'fur')
    m.bone('jaw', (0, 17, -18), 'head', (12, 0, 0)); m.box('jaw', -2, 15, -24, 4, 2, 7, VOID, 'fur', marks={'up': {(x, y): VIOLET[4] for x in (1, 2) for y in range(1, 6)}})
    m.both('head', 'head', 1, 16, -24.6, 1, 2, 1, MILK)
    for s, e in (('l', 1), ('r', -1)):
        b = m.bone('ear_' + s, (e * 2.5, 21, -14), 'head', (-34, 0, e * -14)); m.box(b, e * 2.5 - 1, 20, -15, 2, 7, 1, VOID, 'fur')
    for n, x, z in (('leg_l', 3.5, -6), ('leg_r', -3.5, -6), ('hind_l', 3, 7), ('hind_r', -3, 7)):
        m.bone(n, (x, 14, z), 'root'); m.box(n, x - 1.5, 7, z - 2, 3, 8, 4, VOID, 'fur')
        k = m.bone(n.replace('leg', 'shin').replace('hind', 'hock'), (x, 7, z), n); m.box(k, x - 1, 0, z - 1, 2, 7, 2, VOID, 'fur'); m.box(k, x - 1.5, 0, z - 3, 3, 1, 4, VIOLET, 'crystal')
    m.bone('tail', (0, 17, 10), 'torso', (-24, 0, 0)); m.box('tail', -1, 15, 10, 2, 2, 9, VOID, 'fur'); m.bone('brush', (0, 16, 19), 'tail', (18, 0, 0)); m.box('brush', -1.5, 14.5, 19, 3, 3, 8, VIOLET, 'glow')
    m.anim('idle', 3.0, True, torso={'position': still((.5, 0, -.5, 0))}, neck={'rotation': still((.3, 4, 14, 0), (.7, 4, -14, 0))}, tail={'rotation': wave(0, 14, 0)}, brush={'rotation': wave(0, 18, 0)})
    m.anim('walk', .55, True, leg_l={'rotation': wave(42, 0, 0)}, leg_r={'rotation': wave(30, 0, 0)}, hind_l={'rotation': wave(-42, 0, 0)}, hind_r={'rotation': wave(-30, 0, 0)}, shin_l={'rotation': [(0, 0, 0, 0), (.75, 50, 0, 0), (1, 0, 0, 0)]}, shin_r={'rotation': [(0, 0, 0, 0), (.75, 50, 0, 0), (1, 0, 0, 0)]},
           torso={'rotation': wave(6, 0, 0), 'position': still((.5, 0, 1.6, 0))}, tail={'rotation': wave(12, 8, 0)})
    m.anim('attack', .45, False, neck={'rotation': still((.3, -26, 0, 0), (.55, 22, 0, 0)), 'position': still((.55, 0, -1, -5))}, jaw={'rotation': still((.3, 44, 0, 0), (.6, 0, 0, 0))})
    m.anim('hurt', .3, False, torso={'rotation': still((.3, -8, 0, 5))})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (1, 0, 0, 86)], 'position': [(0, 0, 0, 0), (1, 0, 3, 0)]})


def husher():
    """It raises one finger to where its mouth should be."""
    m = Model('husher')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 14, 0), 'root', (6, 0, 0)); m.bone('head', (0, 28, 0), 'torso', (-6, 0, 0))
    robe(m, HUSH, 8, 16, 5, 5, y0=2)
    for i, x in enumerate((-6, -3, 1, 4)):
        m.box('root', x, 0, -3 + 3 * (i % 2), 2, 3, 1, HUSH, 'cloth')
    m.box('torso', -4, 15, -2.5, 8, 13, 5, HUSH, 'cloth'); m.box('torso', -6, 25, -4, 12, 4, 8, HUSH, 'cloth')
    m.box('head', -4, 28, -4, 8, 9, 7, MILK, 'flat', marks={'front': dots(MILK[1], (2, 3), (5, 3), (2, 4), (5, 4))}); m.box('head', -5, 28, -2, 10, 11, 7, HUSH, 'cloth'); m.box('head', -5, 37, -5, 10, 2, 4, HUSH, 'cloth')
    b = m.bone('hood', (0, 38, 3), 'head', (-46, 0, 0)); m.box(b, -3, 36, 3, 6, 9, 4, HUSH, 'cloth')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * 6, 27, 0), 'torso'); m.bone('fore_' + s, (e * 6, 19, 0), 'arm_' + s)
    m.both('arm_l', 'arm_r', 4.5, 18, -2, 3, 10, 4, HUSH, 'cloth'); m.both('fore_l', 'fore_r', 4, 12, -2.5, 4, 7, 5, HUSH, 'cloth')
    for k in (0, 1, 2):
        m.both('fore_l', 'fore_r', 4.5 + k * 1.2, 7 - (k == 1), -1, 1, 5 + (k == 1), 1, MILK)
    moves(m, float_=True, heavy=1.2)
    m.anims['idle']['bones']['arm_r'] = {'rotation': {'0.0': [-104, -34, 0], '1.8': [-108, -36, 0], '3.84': [-104, -34, 0]}}
    m.anims['idle']['bones']['fore_r'] = {'rotation': {'0.0': [-58, 0, 0]}}


def voidwisp():
    """What is left of a small star."""
    m = Model('voidwisp')
    m.bone('root', (0, 8, 0)); m.bone('head', (0, 8, 0), 'root')
    m.box('head', -3, 5, -3, 6, 6, 6, BLUESTAR, 'glow', marks={'front': dots(VOID[0], (1, 2), (4, 2), (1, 3), (4, 3))}); m.box('head', -2, 11, -2, 4, 2, 4, BLUESTAR, 'glow')
    for n, r, tilt, k0 in (('orbit', 8, 0, 6), ('orbit2', 6, 60, 4)):
        m.bone(n + 'tilt', (0, 8, 0), 'root', (tilt, 0, 18)); m.bone(n, (0, 8, 0), n + 'tilt')
        for k in range(k0):
            a = k / k0 * math.tau
            m.box(n, round(math.cos(a) * r) - 1, 7 + k % 2, round(math.sin(a) * r) - 1, 2, 2, 2, VOID if k % 2 else VIOLET, 'crystal')
    m.bone('tail', (0, 5, 0), 'root'); m.box('tail', -1.5, 1, -1.5, 3, 4, 3, BLUESTAR, 'glow'); m.box('tail', -.5, -3, -.5, 1, 4, 1, BLUESTAR, 'glow')
    spin = lambda e: {'rotation': [(k / 4, 0, e * 90 * k, 0) for k in range(5)]}
    for n, t in (('idle', 3.0), ('walk', 1.6)):
        m.anim(n, t, True, root={'position': still((.5, 0, 1.5, 0))}, orbit=spin(1), orbit2=spin(-1), tail={'rotation': wave(14, 0, 8)})
    m.anim('attack', .5, False, head={'rotation': still((.4, 0, 180, 0))}, root={'position': still((.4, 0, 2, -4))})
    m.anim('hurt', .3, False, root={'rotation': still((.3, -20, 0, 14))})
    m.anim('death', 1.0, False, root={'position': [(0, 0, 0, 0), (1, 0, -7, 0)]}, orbit=spin(2), orbit2=spin(-2))


# ================================================================ bosses
def vesper():
    """The Last Light: it swallowed the stars and wears what would not go down."""
    m = Model('vesper')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 24, 0), 'root'); m.bone('head', (0, 44, 0), 'torso')
    sky = lambda w, h, n=31: {(x, y): (STAR if (x + y) % 2 else BLUESTAR)[4] for x in range(w) for y in range(h) if (x * 13 + y * 17) % n == 0}
    robe(m, VOID, 12, 26, 8, 12, y0=2)
    for c in m.cubes:
        c['marks'] = {'front': sky(30, 10), 'back': sky(30, 10), 'left': sky(24, 10), 'right': sky(24, 10)}
    for i in range(10):  # the hem comes apart
        a = i / 10 * math.tau
        m.box('root', round(math.cos(a) * 11) - 1, -1 - i % 3, round(math.sin(a) * 9) - 1, 2, 5, 2, VOID, 'cloth')
    m.box('torso', -8, 26, -5, 16, 18, 10, VOID, 'plate', marks={'back': sky(16, 18)})
    m.box('torso', -4, 30, -6, 8, 8, 1, STAR, 'glow', marks={'front': {(x, y): VOID[0] for x in range(8) for y in range(8) if (x - 3.5) ** 2 + (y - 3.5) ** 2 < 6}})  # an eclipse for a heart
    m.box('torso', -5, 29, -5.6, 10, 10, 1, GOLD, 'plate'); m.box('torso', -11, 40, -6, 22, 5, 12, VOID, 'plate'); m.both('torso', 'torso', 8, 45, -4, 5, 2, 8, GOLD, 'plate')
    m.box('head', -4, 45, -5, 8, 10, 8, VOID, 'flat', marks={'front': {**eyes(8, 4, 2, STAR[5], (2, 1)), **dots(STAR[3], (1, 5), (6, 5), (1, 6), (6, 6))}}); m.box('head', -5, 46, -2, 10, 10, 6, VOID, 'cloth')
    m.bone('halo', (0, 50, 3), 'head')
    for i in range(12):
        b = m.bone(f'ray{i}', (0, 50, 3), 'halo', (0, 0, i * 30)); m.box(b, -1, 59, 2, 2, (9, 4, 6)[i % 3], 2, STAR if i % 3 == 0 else GOLD, 'glow' if i % 3 == 0 else 'plate')
        m.box(b, -3, 57, 2.4, 6, 2, 1, GOLD, 'plate')
    m.bone('orbit', (0, 34, 0), 'root')
    for i in range(7):  # those it has not eaten yet
        a = i / 7 * math.tau
        s = 4 if i % 3 == 0 else 3
        m.box('orbit', round(math.cos(a) * 22) - 2, 28 + (i * 5) % 13, round(math.sin(a) * 22) - 2, s, s, s, (STAR, BLUESTAR, VIOLET)[i % 3], 'glow')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('wing_' + s, (e * 6, 40, 5), 'torso', (0, -e * 24, 0))
        for k in range(4):
            b = m.bone(f'plume_{s}{k}', (e * 6, 40, 6), 'wing_' + s, (0, 0, e * (28 - k * 30))); n = 26 - k * 3
            m.box(b, 6 if e > 0 else -6 - n, 38, 5 + k * .3, n, 4, 1, VOID, 'cloth', marks={'front': sky(n, 4, 13), 'back': sky(n, 4, 13)}); m.box(b, 6 + n if e > 0 else -10 - n, 38.5, 5 + k * .3, 4, 3, 1, STAR, 'glow')
        m.bone('arm_' + s, (e * 10, 42, 0), 'torso'); m.bone('fore_' + s, (e * 10, 32, 0), 'arm_' + s)
    m.both('arm_l', 'arm_r', 8, 31, -2.5, 5, 12, 5, VOID, 'cloth'); m.both('fore_l', 'fore_r', 7.5, 22, -3, 6, 10, 6, VOID, 'cloth'); m.both('fore_l', 'fore_r', 7, 23, -3.5, 7, 2, 7, GOLD, 'plate')
    for k in range(4):
        m.both('fore_l', 'fore_r', 7.5 + k * 1.5, 16 + (k in (0, 3)) * 2, -1, 1, 6 - (k in (0, 3)) * 2, 1, STAR, 'crystal')
    moves(m, float_=True, heavy=1.3)


def nameless():
    """The Nameless Keeper: a librarian without a face among pages without words."""
    m = Model('nameless')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 20, 0), 'root'); m.bone('head', (0, 40, -1), 'torso')
    robe(m, HUSH, 12, 22, 8, 8, y0=0)
    m.box('torso', -7, 22, -4, 14, 18, 8, HUSH, 'cloth', marks={'front': {(x, y): MILK[2] for x in (6, 7) for y in range(18)}}); m.box('torso', -10, 36, -6, 20, 5, 12, HUSH, 'cloth'); m.box('torso', -3, 22, -5, 6, 16, 1, MILK, 'cloth')
    m.box('head', -5, 40, -6, 10, 13, 8, HUSH, 'cloth'); m.box('head', -4, 41, -7, 8, 11, 1, MILK, 'plate')  # nothing on it
    m.box('head', -6, 52, -7, 12, 3, 11, HUSH, 'cloth')
    for i, (x, h) in enumerate(((-5, 5), (-2, 8), (1, 8), (4, 5))):
        m.box('head', x, 55, -3, 1, h, 1, MILK, 'crystal')
    chain = {(x, y): STEEL[4] for x in range(20) for y in range(2) if (x + y) % 2}
    m.box('torso', -8, 26, -4.6, 16, 2, 9, STEEL, 'plate', marks={'front': chain})
    m.bone('cape', (0, 38, 5), 'torso', (6, 0, 0)); m.box('cape', -9, 4, 5, 18, 35, 1, HUSH, 'cloth')
    for k in range(9):  # pages that hang from it
        b = m.bone(f'page{k}', (-8 + k * 2, 14 + (k * 7) % 18, 6), 'cape', (0, 0, (k * 37) % 30 - 15)); m.box(b, -9.5 + k * 2, 11 + (k * 7) % 18, 6, 3, 4, 1, MILK, 'flat')
    m.bone('orbit', (0, 26, 0), 'root')
    for i in range(5):
        a = i / 5 * math.tau
        x, z = round(math.cos(a) * 18), round(math.sin(a) * 18)
        b = m.bone(f'book{i}', (x, 24 + i * 3, z), 'orbit', (20 - i * 12, i * 72, i * 9)); m.box(b, x - 3, 22 + i * 3, z - 1, 6, 8, 2, (CLOTH_BLUE, DUSK, HUSH)[i % 3], 'plate'); m.box(b, x - 2, 22.5 + i * 3, z - 1.4, 5, 7, 1, MILK, 'flat')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * 9, 38, 0), 'torso'); m.bone('fore_' + s, (e * 9, 27, 0), 'arm_' + s)
    m.both('arm_l', 'arm_r', 7, 26, -2.5, 5, 13, 5, HUSH, 'cloth'); m.both('fore_l', 'fore_r', 6, 17, -3.5, 7, 10, 7, HUSH, 'cloth')
    for k in range(4):
        m.both('fore_l', 'fore_r', 6.5 + k * 1.6, 10, -1, 1, 8, 1, MILK)
    m.box('fore_r', -11, 13, -22, 2, 2, 36, STEEL, 'plate'); m.box('fore_r', -12, 12, -26, 4, 4, 4, MILK, 'crystal'); m.box('fore_r', -11, 13, -32, 2, 2, 6, VOID, 'crystal')  # a quill as long as a spear
    moves(m, float_=True, heavy=1.25)


def shardqueen():
    """A queen of glass on eight legs."""
    m = Model('shardqueen')
    m.bone('root', (0, 0, 0)); m.bone('torso', (0, 16, 0), 'root')
    m.box('torso', -7, 12, -8, 14, 8, 14, GLASS, 'plate'); m.bone('belly', (0, 17, 6), 'torso', (-16, 0, 0)); m.box('belly', -9, 10, 6, 18, 14, 18, GLASS, 'crystal'); m.box('belly', -7, 24, 8, 14, 2, 14, VIOLET, 'crystal')
    for i, (x, z, h, rx, rz) in enumerate(((-6, 12, 12, -20, 26), (0, 14, 18, -24, 0), (6, 12, 12, -20, -26), (-4, 20, 10, -46, 16), (4, 20, 10, -46, -16), (0, 8, 11, -6, 0))):
        b = m.bone(f'shard{i}', (x, 24, z), 'belly', (rx, 0, -rz)); m.box(b, x - 1.5, 23, z - 1.5, 3, h, 3, VIOLET if i % 2 else GLASS, 'crystal')
    m.bone('waist', (0, 19, -5), 'torso'); m.box('waist', -4, 19, -8, 8, 12, 6, VIOLET, 'plate', marks={'front': {(x, y): GLASS[5] for x, y in ((3, 3), (4, 3), (2, 2), (5, 2), (3, 6), (4, 6), (3, 9), (4, 9))}}); m.box('waist', -6, 28, -9, 12, 4, 8, GLASS, 'crystal')
    m.bone('head', (0, 32, -5), 'waist'); m.box('head', -4, 32, -9, 8, 8, 8, MILK, 'plate', marks={'front': {**eyes(8, 3, 2, VIOLET[3], (2, 1)), **eyes(8, 5, 4, VIOLET[4], (1, 1)), (3, 6): VIOLET[0], (4, 6): VIOLET[0]}}); m.box('head', -4.5, 31, -4, 9, 10, 5, VIOLET, 'crystal')
    for i, (x, h) in enumerate(((-5, 5), (-3, 8), (-1, 12), (1, 8), (3, 5))):
        m.box('head', x, 40, -8, 2, h, 2, GLASS, 'crystal')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('arm_' + s, (e * 6, 30, -5), 'waist'); m.bone('fore_' + s, (e * 6, 23, -5), 'arm_' + s)
    m.both('arm_l', 'arm_r', 4, 22, -7, 4, 9, 4, VIOLET, 'crystal'); m.both('fore_l', 'fore_r', 4.5, 14, -6.5, 3, 9, 3, GLASS, 'crystal'); m.both('fore_l', 'fore_r', 5, 4, -6, 2, 10, 2, MILK, 'crystal')
    w = {}
    for i in range(4):
        for s, e in (('l', 1), ('r', -1)):
            z = -5 + i * 3.5
            b = m.bone(f'leg_{s}{i}', (e * 6, 16, z), 'root', (0, -e * (-40, -14, 14, 38)[i], -e * 34)); m.box(b, 6 if e > 0 else -20, 14.5, z - 1.5, 14, 3, 3, GLASS, 'plate')
            k = m.bone(f'shin_{s}{i}', (e * 20, 16, z), b, (0, 0, e * 92)); m.box(k, 20 if e > 0 else -44, 15, z - 1, 24, 2, 2, VIOLET if i % 2 else GLASS, 'crystal')
            p = 1 if (i + (e > 0)) % 2 else -1
            w[b] = {'rotation': [(0, 0, p * 14, 0), (.25, 0, 0, -e * 12 * (p > 0)), (.5, 0, -p * 14, 0), (.75, 0, 0, -e * 12 * (p < 0)), (1, 0, p * 14, 0)]}
    moves(m, float_=True)
    m.anims['walk'] = None
    m.anim('walk', .9, True, waist={'rotation': wave(3, 4, 0)}, **w)
    m.anim('death', 1.2, False, root={'position': [(0, 0, 0, 0), (1, 0, -11, 0)]}, waist={'rotation': [(0, 0, 0, 0), (.4, -30, 0, 0), (1, 62, 0, 0)]}, **{b: {'rotation': [(0, 0, 0, 0), (1, 0, 0, (-1 if '_l' in b else 1) * -26)]} for b in w})
    for n in ('slam', 'cast', 'roar', 'sweep', 'attack', 'hurt', 'idle'):  # above the waist she moves like a woman
        a = m.anims[n]['bones']
        if 'torso' in a:
            a['waist'] = a.pop('torso')
        a.pop('root', None)


# ================================================================ champions
def shepherd():
    m = Model('shepherd')
    hip, top, _ = biped(m, (4, 12, 4), (10, 13, 6), (4, 14, 4), (0, 0, 0), BONE, CLOTH_BLACK, CLOTH_BLACK, CLOTH_BLACK, ('cloth', 'cloth', 'flat', 'cloth'), stoop=8)
    robe(m, CLOTH_BLACK, 9, hip + 2, 5, 4, y0=0)
    m.box('torso', -8, top - 4, -5, 16, 5, 10, MILK, 'fur'); m.box('torso', -7, top - 8, 2, 14, 6, 3, MILK, 'fur')
    m.box('head', -4, top, -5, 8, 7, 8, BONE, 'plate', marks={'front': {**dots(VOID[0], (1, 2), (2, 2), (5, 2), (6, 2), (1, 3), (2, 3), (5, 3), (6, 3)), **dots(TEAL[4], (2, 3), (5, 3))}}); m.box('head', -2.5, top - 1, -13, 5, 5, 8, BONE, 'plate', marks={'front': dots(VOID[0], (1, 1), (3, 1)), 'left': {(x, 4): VOID[0] for x in range(0, 8, 2)}, 'right': {(x, 4): VOID[0] for x in range(0, 8, 2)}})  # a young dragon's skull
    for s, e in (('l', 1), ('r', -1)):
        b = m.bone('horn_' + s, (e * 3, top + 6, 0), 'head', (-58, 0, e * 16)); m.box(b, e * 3 - 1, top + 6, -1, 2, 11, 2, BONE, 'crystal')
    m.box('fore_r', -8, top - 14, -12, 2, 2, 30, BONE, 'bark'); m.box('fore_r', -8, top - 12, -14, 2, 7, 2, BONE, 'bark'); m.box('fore_r', -8, top - 6, -20, 2, 2, 7, BONE, 'bark'); m.box('fore_r', -8.5, top - 12, -21, 3, 6, 3, TEAL, 'glow')
    for i, x in enumerate((-4, -1, 2)):
        m.box('torso', x, hip + 1, -3.6, 1, 4 + i % 2, 1, BONE)
    moves(m, 22)


def astronomer():
    m = Model('astronomer')
    hip, top, _ = biped(m, (4, 12, 4), (8, 12, 5), (4, 13, 4), (8, 8, 8), SKIN, CLOTH_BLUE, CLOTH_BLUE, CLOTH_BLUE, ('cloth', 'cloth', 'flat', 'cloth'))
    stars = {(x, y): GOLD[4] for x in range(16) for y in range(12) if (x * 5 + y * 7) % 17 == 0}
    robe(m, NIGHT, 8, hip + 2, 5, 5, y0=0)
    m.box('torso', -4.5, hip, -3, 9, 12, 6, NIGHT, 'cloth', marks={'front': stars, 'back': stars}); m.box('torso', -6, top - 3, -4, 12, 3, 8, GOLD, 'plate')
    m.box('head', -4.5, top + 2, -4.6, 9, 3, 9, CLOTH_BLACK, 'cloth')  # blindfold, and a glass for an eye
    m.box('head', .5, top + 2, -9, 3, 3, 5, COPPER, 'plate'); m.box('head', 0, top + 1.5, -13, 4, 4, 4, COPPER, 'plate', marks={'front': {(x, y): BLUESTAR[4] for x in (1, 2) for y in (1, 2)}})
    m.box('head', -3, top - 6, -5, 6, 7, 2, GREY, 'cloth'); m.box('head', -4.5, top + 7, -4.5, 9, 3, 9, NIGHT, 'cloth', marks={'all': stars}); m.box('head', -2, top + 10, -2, 4, 2, 4, GOLD, 'plate')
    m.both('fore_l', 'fore_r', 3.5, top - 11, -3, 5, 5, 6, NIGHT, 'cloth')
    m.box('fore_r', -7, top - 13, -12, 2, 2, 22, COPPER, 'plate'); m.box('fore_r', -7.5, top - 13.5, -16, 3, 3, 4, BLUESTAR, 'glow')
    m.bone('orbit', (0, top + 4, 0), 'root')  # an orrery round the head
    for i, (r, c, s) in enumerate(((9, STAR, 3), (12, BLUESTAR, 2), (15, VIOLET, 3), (12, COPPER, 2))):
        a = i * 1.9
        m.box('orbit', round(math.cos(a) * r) - 1, top + 2 + i, round(math.sin(a) * r) - 1, s, s, s, c, 'glow')
    moves(m, 12)


ALL = [drifter, lanternmoth, stargrazer, gloamling, shardback, riftstalker, husher, voidwisp, vesper, nameless, shardqueen, shepherd, astronomer]
for f in ALL:
    f()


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


EGGS = {'drifter': (DUSK, TEAL), 'lanternmoth': (MILK, STAR), 'stargrazer': (MILK, DUSK), 'gloamling': (DUSK, GLASS), 'shardback': (GLASS, MILK), 'riftstalker': (VOID, VIOLET), 'husher': (HUSH, MILK), 'voidwisp': (BLUESTAR, VOID)}

if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n, m in MODELS.items():
        m.pack().save(f'{OUT}/{n}.png')
        assert len(m.bones) <= 64 and len(m.cubes) <= 512 and len(n) <= 11, n
        json.dump(m.geometry(), open(f'{OUT}/{n}.geo.json', 'w'), separators=(',', ':'))
        json.dump(m.animations(), open(f'{OUT}/{n}.animation.json', 'w'), separators=(',', ':'))
    for n, two in EGGS.items():
        egg(*two).save(f'{OUT}/{n}_egg.png')
    if len(sys.argv) > 1:
        from PIL import Image
        ims = []
        for n in sys.argv[2:] or MODELS:
            n, *p = n.split(':')
            i = preview(MODELS[n], 30, -14, 6, *(p[0], float(p[1])) if p else ())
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
