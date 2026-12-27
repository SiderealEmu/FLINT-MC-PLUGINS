#!/usr/bin/env python3
"""The people of the villages and their guards: shapes, pictures and movements
(plugins/townsfolk/assets/mobs/), and the list of them in src/folk_list.rs. All of it is made here,
from boxes and colour ramps; nothing comes from another mod.

    python3 tools/townsfolk/folk.py [preview.png [part of a name ...]]

A model faces north (-z), its feet at y 0, sixteen units to a block. As few bones as walking
needs: a city has more than a hundred people, and on Java every bone is an entity.
"""
import json, os, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(1, os.path.join(HERE, '../landmarks'))
from models import Model, preview, ramp
from plans import CODE
from styles import ALL

HOME = os.path.join(HERE, '../../plugins/townsfolk')
SKIN = [ramp('6d4530', '8f5f43', 'b07c5a', 'c89672', 'dcae8a', 'efcaa8'), ramp('4b2d1e', '684029', '855638', 'a06c49', 'b98660', 'd1a27c'), ramp('7a5240', 'a06f57', 'c08d72', 'd8a88c', 'ecc3a8', 'fadcc6'),
        ramp('2f1d14', '452b1d', '5c3b29', '744d37', '8c6248', 'a67a5d'), ramp('65482c', '86613c', 'a67d50', 'c09868', 'd6b283', 'eaccA2'.lower())]
HAIR = [ramp('140e0a', '221811', '33241a', '463326', '5a4433', '705742'), ramp('3b1d0c', '5a2e13', '7a421d', '98592c', 'b57440', 'cf9158'), ramp('5b4417', '7f6124', 'a38034', 'c39d4a', 'dcb967', 'f0d58c'), ramp('55555a', '77777d', '98989f', 'b6b6bd', 'd2d2d8', 'ececf0'), ramp('3a100a', '5c1a10', '802818', 'a33a22', 'c25131', 'da6d47')]
WHITE = ramp('8d8a80', 'aeaba0', 'cac7bc', 'dedbd1', 'eeece4', 'fbfaf6')
LEATHER = ramp('2b1a0f', '422917', '5c3b22', '77502f', '92673f', 'ad8053')
STRAW = ramp('6b4d14', '92701f', 'b8922f', 'd6b146', 'ebcb66', 'f9e290')
METAL = ramp('2b2f38', '454c5a', '646d7e', '8790a1', 'abb4c3', 'd3d9e2')
GOLD = ramp('6b4208', '9a660f', 'c98f1c', 'e8b534', 'f9d660', 'fff0a5')
C = dict(
    blue=ramp('121d3d', '1d2f5e', '2c4682', '4163a8', '6385c8', '92ade2'), green=ramp('10260f', '1c3f1a', '2d5d28', '447d3a', '629c52', '8abb75'), red=ramp('340a0a', '561213', '7d1e1d', 'a3302a', 'c44d40', 'de7762'), brown=ramp('24160d', '3b2516', '553722', '704b30', '8b6243', 'a67c5a'),
    orange=ramp('4d1f05', '7a350a', 'ab5012', 'd66e1e', 'f09138', 'fcb566'), yellow=ramp('5a4208', '86650f', 'b38a1b', 'd8ad2e', 'efca52', 'fce287'), pink=ramp('5c2438', '8a3a57', 'b7597a', 'd87f9d', 'eda6be', 'fbcfdd'), white=WHITE, cream=ramp('75674a', '99896a', 'bbab8a', 'd5c7a8', 'e8ddc3', 'f7f0de'),
    purple=ramp('1f0f33', '341b52', '4d2b75', '6a4298', '8b62b8', 'b08bd5'), grey=ramp('26272b', '3c3e44', '55585f', '70747c', '8d919a', 'adb1b9'), teal=ramp('082d30', '10484c', '1b686c', '2c8a8d', '4dabab', '80caca'), black=ramp('0c0c10', '17171d', '24242c', '34343e', '474753', '5e5e6b'),
    cyan=ramp('0b3345', '134f68', '1f6f8e', '3491b3', '5bb1cf', '90cfe4'), rust=ramp('3a170b', '5c2814', '803d22', 'a35634', 'c0734c', 'd9946d'), moss=ramp('1b210c', '2d3715', '445121', '5f6e31', '7c8b46', '9caa64'), sky=ramp('27506b', '3b7192', '5694b8', '79b4d4', 'a1cfe8', 'cbe7f5'), slate=ramp('1a2028', '2a333f', '3e4a59', '566475', '718092', '8f9daf'))
# Each people's cloth, trim, and what they wear on their heads: man, woman, worker, farmer, scholar, elder.
WEAR = {
    'oakstead': ('blue cream red', 'yellow', 'cap scarf band straw glasses crown'), 'timberfall': ('green brown red', 'cream', 'feather braid band straw hood beard'), 'amberfield': ('orange rust brown', 'yellow', 'cap scarf band straw glasses top'), 'petalbrook': ('pink white slate', 'red', 'cone bun band cone bun crown'),
    'longhall': ('brown slate red', 'cream', 'helm braid beard fur hood horns'), 'frosthold': ('sky white blue', 'white', 'fur hood fur fur hood crown'), 'sunmarket': ('white cream teal', 'orange', 'turban veil turban turban fez turban'), 'redgrass': ('orange red yellow', 'yellow', 'band bun band straw beads crown'),
    'claimstake': ('brown grey rust', 'red', 'wide wide miner straw glasses top'), 'canopy': ('green yellow moss', 'red', 'leaves leaves band straw feathers feathers'), 'mirefoot': ('moss brown teal', 'green', 'hood scarf wide straw hood reeds'), 'duskmere': ('purple black grey', 'pink', 'top hood band hood glasses hood'),
    'palewatch': ('grey white orange', 'orange', 'hood hood hood straw hood lamp'), 'capholm': ('red cream pink', 'white', 'shroom shroom2 band shroom2 shroom shroom'), 'saltquay': ('blue white yellow', 'white', 'sailor scarf sailor straw glasses captain'), 'driftmoor': ('cyan cream slate', 'yellow', 'band scarf sailor straw glasses captain'),
    'highcairn': ('grey brown green', 'white', 'fur hood band fur hood horns'), 'deepdelve': ('slate rust black', 'orange', 'miner braid miner miner glasses crown')}
LOOKS = ('man', 'woman', 'worker', 'farmer', 'scholar', 'elder')
P = {}


def face(m, skin, hair, eye, old=False, woman=False, tired=False):
    """Eyes, brows, cheeks; the front of the head is 8 wide and 10 high."""
    f = {}
    brow = hair[1]
    for x in (1, 2, 5, 6):
        f[x, 3] = brow if not woman or x in (1, 2, 5, 6) else skin[3]
    for x, w in ((1, 1), (6, 1)):
        f[x, 4] = (246, 246, 240)
    f[2, 4] = f[5, 4] = eye
    if woman:
        f[1, 3] = f[6, 3] = skin[3]
        f[0, 4] = f[7, 4] = brow
        f[2, 8] = f[3, 8] = f[4, 8] = f[5, 8] = (176, 82, 74)
    else:
        for x in range(2, 6):
            f[x, 8] = skin[1]
    if old:
        f[1, 5] = f[6, 5] = skin[2]
    return f


def hat(m, kind, cloth, trim, hair, look):
    """What sits on the head; the head's box reaches from y 24 to 34, 4 to each side."""
    b = lambda *a, **k: m.box('head', *a, **k)
    top = 34
    if kind in ('cap', 'sailor', 'captain'):
        c = C['white'] if kind != 'cap' else cloth
        b(-5, top - 1, -5, 10, 2, 10, C['slate'] if kind == 'captain' else trim if kind == 'cap' else C['blue'])
        b(-4, top + 1, -4, 8, 2, 8, c, 'cloth')
        if kind != 'sailor':
            b(-3, top - 1, -7, 6, 1, 2, C['black'] if kind == 'captain' else cloth)
        if kind == 'captain':
            b(-1, top, -6, 2, 2, 1, GOLD)
    elif kind in ('straw', 'wide', 'cone'):
        r = STRAW if kind != 'wide' else LEATHER
        if kind == 'cone':
            for k, w in enumerate((14, 10, 6, 2)):
                b(-w / 2, top - 1 + k, -w / 2, w, 1, w, r, 'bark')
        else:
            b(-7, top - 2, -7, 14, 1, 14, r, 'bark')
            b(-4, top - 1, -4, 8, 4, 8, r, 'bark', inflate=.25); b(-4, top - 1, -4, 8, 1, 8, trim, inflate=.5)
    elif kind in ('scarf', 'veil', 'hood'):
        c = {'scarf': trim, 'veil': C['cream'], 'hood': cloth}[kind]
        b(-4, 25 if kind != 'scarf' else 29, 2, 8, 9 if kind != 'scarf' else 5, 2, c, 'cloth', inflate=.6)
        b(-4, top - 3, -4, 8, 3, 8, c, 'cloth', inflate=.6)
        m.box('head', 3, 24, -2, 1, 8, 5, c, 'cloth', inflate=.6); m.box('head', -4, 24, -2, 1, 8, 5, c, 'cloth', inflate=.6)
    elif kind in ('band', 'beads', 'feather', 'feathers', 'leaves', 'reeds', 'crown'):
        crown(m, hair, look)
        c = {'band': trim, 'beads': C['red'], 'feather': cloth, 'feathers': C['red'], 'leaves': C['green'], 'reeds': C['moss'], 'crown': GOLD}[kind]
        b(-4, top - 3, -4, 8, 2 if kind != 'crown' else 1, 8, c, inflate=.7)
        if kind == 'feather':
            b(3, top - 2, 0, 1, 6, 2, C['white'])
        elif kind == 'feathers':
            for x, h, q in ((-3, 5, 'green'), (-1, 7, 'red'), (1, 6, 'yellow'), (3, 5, 'blue')):
                b(x - .5, top - 1, 3, 1, h, 2, C[q])
        elif kind in ('leaves', 'reeds'):
            for x, z in ((-5, -3), (4, -2), (-4, 4), (2, 4), (-2, -5), (2, -5)):
                b(x, top - 3, z, 2, 3, 1, c)
        elif kind == 'crown':
            for x, z in ((-1, -5), (-4, -5), (2, -5)):
                b(x, top - 2, z, 2, 2, 1, GOLD)
    elif kind == 'fur':
        b(-5, top - 3, -5, 10, 4, 10, C['white'] if cloth is not WHITE else LEATHER, 'fur'); b(-4, top + 1, -4, 8, 1, 8, cloth, 'cloth')
        m.both('head', 'head', 4, 27, -1, 1, 4, 3, C['white'] if cloth is not WHITE else LEATHER, 'fur')
    elif kind == 'turban':
        b(-5, top - 3, -5, 10, 3, 10, cloth, 'cloth'); b(-4, top, -4, 8, 2, 8, cloth, 'cloth', inflate=.4); b(-1, top - 2, -6, 2, 2, 1, trim)
    elif kind == 'fez':
        crown(m, hair, look); b(-3, top, -3, 6, 4, 6, C['red'], 'cloth'); b(2, top + 1, 2, 1, 3, 1, GOLD)
    elif kind in ('top', 'miner', 'helm', 'horns'):
        if kind == 'top':
            b(-6, top - 1, -6, 12, 1, 12, C['black']); b(-4, top, -4, 8, 6, 8, C['black']); b(-4, top, -4, 8, 1, 8, trim, inflate=.3)
        else:
            c = {'miner': C['yellow'], 'helm': METAL, 'horns': LEATHER}[kind]
            b(-4, top - 3, -4, 8, 4, 8, c, 'plate' if kind == 'helm' else 'flat', inflate=.7)
            if kind == 'miner':
                b(-5, top - 3, -7, 10, 1, 3, c); b(-1, top - 2, -6, 2, 2, 1, WHITE, 'glow')
            elif kind == 'helm':
                b(-1, top - 6, -5, 2, 4, 1, METAL)
            else:
                m.both('head', 'head', 5, top - 2, -1, 3, 2, 2, WHITE); m.both('head', 'head', 7, top, -1, 1, 3, 2, WHITE)
    elif kind == 'lamp':
        b(-4, 25, 2, 8, 9, 2, cloth, 'cloth', inflate=.6); b(-4, top - 3, -4, 8, 3, 8, cloth, 'cloth', inflate=.6); b(-1, top + 1, -1, 2, 3, 2, C['orange'], 'glow'); b(-2, top, -2, 4, 1, 4, METAL)
    elif kind in ('shroom', 'shroom2'):
        c = C['red'] if kind == 'shroom' else C['brown']
        spots = {'all': {(x, y): (244, 240, 228) for x, y in ((2, 1), (3, 1), (8, 2), (9, 2), (13, 1))}, 'up': {(x, y): (244, 240, 228) for x, y in ((3, 3), (4, 3), (3, 4), (4, 4), (10, 8), (11, 8), (10, 9), (6, 11), (7, 11))}}
        b(-7, top - 2, -7, 14, 3, 14, c, marks=spots if kind == 'shroom' else None); b(-5, top + 1, -5, 10, 2, 10, c)
    elif kind in ('braid', 'bun', 'glasses', 'beard'):
        crown(m, hair, look)
        if kind == 'braid':
            m.both('head', 'head', 3, 20, -1, 2, 10, 2, hair, 'bark')
        elif kind == 'bun':
            b(-2, top, 0, 4, 3, 4, hair, 'fur'); b(-4, top, 1, 8, 1, 1, GOLD)
        elif kind == 'glasses':
            m.box('head', -4, 28, -5, 8, 3, 1, METAL, marks={'front': {(x, y): (216, 236, 246, 255) for x in (1, 2, 5, 6) for y in (1,)} | {(3, 2): (0, 0, 0, 0), (4, 2): (0, 0, 0, 0), (3, 0): (0, 0, 0, 0), (4, 0): (0, 0, 0, 0), (0, 0): (0, 0, 0, 0), (7, 0): (0, 0, 0, 0), (0, 2): (0, 0, 0, 0), (7, 2): (0, 0, 0, 0)}})


def crown(m, hair, look):
    """Hair, for those whose hat does not hide it."""
    m.box('head', -4, 32, -4, 8, 2, 8, hair, 'bark', inflate=.4)
    m.box('head', -4, 26 if look != 'woman' else 23, 2, 8, 8 if look != 'woman' else 10, 2, hair, 'bark', inflate=.45)


def person(style, look, i, n):
    k = WEAR[style.id]
    names, trim, hats = k[0].split(), C[k[1]], k[2].split()
    cloth, second, third = (C[c] for c in names)
    m = Model(f'{CODE[style.id]}_{look}')
    skin = {'redgrass': SKIN[3], 'sunmarket': SKIN[1], 'canopy': SKIN[1]}.get(style.id, SKIN[(i + n) % 5]) if (i + n) % 3 else SKIN[(i * 2 + n) % 5]
    hair = HAIR[3] if look == 'elder' else HAIR[(i * 3 + n) % 5 if (i * 3 + n) % 5 != 3 else 0]
    robe = {'man': cloth, 'woman': second, 'worker': third, 'farmer': second if n % 2 else cloth, 'scholar': cloth, 'elder': cloth}[look]
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 12, 0), 'root'); m.bone('head', (0, 24, 0), 'body')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('leg_' + s, (e * 2, 12, 0), 'root')
    m.both('leg_l', 'leg_r', 0, 0, -2, 4, 12, 4, LEATHER if look in ('worker', 'farmer') else C['black'] if look == 'scholar' else C['brown'], 'cloth')
    long = look in ('woman', 'scholar', 'elder')
    h = 21 if long else 17
    marks = {}
    w, D = 8, 6
    y0 = 24 - h
    front = {}
    for y in range(h):  # a seam, a belt, a hem
        front[4 if look != 'woman' else 9, y] = robe[1]
    for x in range(8):
        front[x, 12] = trim[2]
        front[x, h - 1] = trim[3]
    side = {(x, h - 1): trim[3] for x in range(8)} | {(x, 12): trim[2] for x in range(8)}
    m.box('body', -4, y0, -3, 8, h, 6, robe, 'cloth', inflate=.25, marks={'front': front, 'left': side, 'right': side, 'back': side})
    m.box('body', -4, 23, -3, 8, 1, 6, trim, inflate=.45)
    # The arms, folded.
    sleeve = second if look == 'man' else robe
    m.box('body', 4, 15, -5, 4, 8, 4, sleeve, 'cloth'); m.box('body', -8, 15, -5, 4, 8, 4, sleeve, 'cloth'); m.box('body', -4, 15, -5, 8, 4, 4, skin if look in ('worker', 'farmer') else trim)
    if look == 'worker':
        m.box('body', -3, 5, -4, 6, 16, 1, LEATHER, 'cloth'); m.box('body', 2, 9, -5, 1, 4, 1, METAL)
    elif look == 'farmer':
        m.both('body', 'body', 2, 13, -4, 1, 10, 1, LEATHER); m.box('body', -3, 7, -4, 6, 6, 1, STRAW if n % 3 == 0 else LEATHER, 'cloth')
    elif look == 'scholar':
        m.box('body', 3, 8, -4, 3, 5, 1, C['red'] if n % 2 else C['blue']); m.box('body', -4, 8, 3, 8, 14, 1, second, 'cloth')
    elif look == 'elder':
        m.box('body', -5, 5, 3, 10, 19, 1, third, 'cloth'); m.box('body', -5, 21, -4, 10, 3, 8, third, 'cloth', inflate=.2); m.box('body', -1, 17, -6, 2, 2, 1, GOLD)
    elif look == 'woman':
        m.box('body', -4, 3, -4, 8, 9, 1, WHITE if n % 2 else trim, 'cloth')
    else:
        m.box('body', -5, 12, -4, 2, 3, 2, LEATHER)
    eye = [(58, 84, 40), (74, 50, 30), (50, 78, 120), (40, 40, 44)][(i + n) % 4]
    m.box('head', -4, 24, -4, 8, 10, 8, skin, 'flat', marks={'front': face(m, skin, hair, eye, look == 'elder', look == 'woman')})
    m.box('head', -1, 23, -6, 2, 4, 2, skin)
    kind = hats[i]
    hat(m, kind, robe, trim, hair, look)
    if look == 'elder' or kind == 'beard' or style.id in ('longhall', 'deepdelve') and look in ('man', 'worker'):
        m.box('head', -4, 19 if look == 'elder' else 21, -5, 8, 5 if look == 'elder' else 4, 1, hair, 'bark'); m.box('head', -4, 24, -5, 8, 2, 1, hair, 'bark')
    steps(m)
    return m


def steps(m, arms=False):
    s = 28
    m.anim('idle', 3.6, True, head={'rotation': [(0, 0, 0, 0), (.3, 1, 5, 0), (.7, 0, -5, 0), (1, 0, 0, 0)]})
    m.anim('walk', .9, True, root={'position': [(0, 0, 0, 0), (.25, 0, .5, 0), (.5, 0, 0, 0), (.75, 0, .5, 0), (1, 0, 0, 0)]}, body={'rotation': [(0, 2, 2, 0), (.5, 2, -2, 0), (1, 2, 2, 0)]},
           leg_l={'rotation': [(0, s, 0, 0), (.5, -s, 0, 0), (1, s, 0, 0)]}, leg_r={'rotation': [(0, -s, 0, 0), (.5, s, 0, 0), (1, -s, 0, 0)]},
           arm_l={'rotation': [(0, -s, 0, 0), (.5, s, 0, 0), (1, -s, 0, 0)]}, arm_r={'rotation': [(0, s * .6, 0, 0), (.5, -s * .6, 0, 0), (1, s * .6, 0, 0)]})
    m.anim('attack', .5, False, body={'rotation': [(0, 0, 0, 0), (.4, 0, 18, 0), (.6, 8, -18, 0), (1, 0, 0, 0)]}, arm_r={'rotation': [(0, 0, 0, 0), (.35, -140, 0, 0), (.6, -40, 0, 0), (1, 0, 0, 0)]}, arm_l={'rotation': [(0, 0, 0, 0), (.4, -30, 0, 0), (1, 0, 0, 0)]})
    m.anim('hurt', .3, False, body={'rotation': [(0, 0, 0, 0), (.3, -8, 0, 2), (1, 0, 0, 0)]})
    m.anim('death', 1.0, False, root={'rotation': [(0, 0, 0, 0), (1, 0, 0, 88)], 'position': [(0, 0, 0, 0), (1, 0, 2, 0)]})


GUARDS = {'plain': ('blue', 'yellow', METAL, 'band'), 'north': ('red', 'white', METAL, 'fur'), 'desert': ('orange', 'teal', GOLD, 'turban'), 'wild': ('green', 'red', LEATHER, 'feathers'), 'deep': ('black', 'orange', C['rust'], 'miner')}


def watchman(kind, i):
    cloth, trim, plate, top = GUARDS[kind]
    cloth, trim = C[cloth], C[trim]
    m = Model(f'grd_{kind}')
    skin = SKIN[(i * 2 + 1) % 5]
    hair = HAIR[i % 5]
    m.bone('root', (0, 0, 0)); m.bone('body', (0, 12, 0), 'root'); m.bone('head', (0, 24, 0), 'body')
    for s, e in (('l', 1), ('r', -1)):
        m.bone('leg_' + s, (e * 2, 12, 0), 'root'); m.bone('arm_' + s, (e * 6, 22, 0), 'body')
    m.both('leg_l', 'leg_r', 0, 0, -2, 4, 12, 4, C['brown'], 'cloth'); m.both('leg_l', 'leg_r', 0, 0, -2, 4, 5, 4, LEATHER if kind != 'plain' else plate, 'flat', inflate=.4)
    front = {(x, y): trim[3] for x in range(3, 5) for y in range(2, 8)} | {(x, y): trim[3] for x in range(2, 6) for y in (4,)}
    m.box('body', -4, 8, -3, 8, 16, 6, cloth, 'cloth', marks={'front': front}); m.box('body', -5, 17, -4, 10, 6, 8, plate, 'plate', marks={'front': {(x, y): trim[3] for x, y in ((4, 1), (5, 1), (4, 2), (5, 2), (3, 2), (6, 2), (4, 3), (5, 3))}})
    m.box('body', -4, 11, -3, 8, 2, 6, LEATHER, inflate=.4); m.box('body', -5, 6, 4, 10, 17, 1, trim if kind != 'desert' else cloth, 'cloth')
    m.both('arm_l', 'arm_r', 4, 12, -2, 4, 11, 4, cloth, 'cloth'); m.both('arm_l', 'arm_r', 4, 19, -3, 5, 4, 6, plate, 'plate'); m.both('arm_l', 'arm_r', 4, 11, -2, 4, 2, 4, skin)
    # A spear in the right hand, a shield on the left arm.
    m.box('arm_r', -7, 11, -16, 1, 1, 26, LEATHER, 'bark'); m.box('arm_r', -8, 10, -20, 3, 3, 4, METAL); m.box('arm_r', -7, 11, -22, 1, 1, 2, METAL)
    m.box('arm_l', 8, 9, -5, 1, 12, 9, cloth, 'plate', marks={'left': {(x, y): trim[3] for x in range(9) for y in range(12) if x == 4 or y == 5}, 'right': {}})
    m.box('head', -4, 24, -4, 8, 10, 8, skin, 'flat', marks={'front': face(m, skin, hair, (50, 60, 90))}); m.box('head', -1, 23, -6, 2, 4, 2, skin)
    if top == 'band':
        hat(m, 'helm', cloth, trim, hair, 'man'); m.box('head', -1, 35, -3, 2, 3, 7, trim, 'fur')
    else:
        hat(m, top, cloth, trim, hair, 'man')
    steps(m, True)
    return m


def make():
    out = []
    for n, s in enumerate(ALL.values()):
        for i, look in enumerate(LOOKS):
            out.append((person(s, look, i, n), s.id, look))
    for i, k in enumerate(GUARDS):
        out.append((watchman(k, i), None, k))
    return out


def write(all_):
    d = os.path.join(HOME, 'assets/mobs')
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    os.makedirs(os.path.join(HOME, 'src'), exist_ok=True)
    moves = None
    for m, *_ in all_:
        m.pack().save(os.path.join(d, m.name + '.png'))
        json.dump(m.geometry(), open(os.path.join(d, m.name + '.geo.json'), 'w'), separators=(',', ':'))
    for name, m in (('folk', all_[0][0]), ('guard', all_[-1][0])):
        json.dump(m.animations(), open(os.path.join(d, name + '.animation.json'), 'w'), separators=(',', ':'))
    with open(os.path.join(HOME, 'src/folk_list.rs'), 'w') as f:
        f.write('//! Everybody who lives in the villages. Written by tools/townsfolk/folk.py.\n\nuse crate::folk::Body;\n\n#[rustfmt::skip]\npub static BODIES: &[Body] = &[\n')
        for m, style, look in all_:
            f.write(f'    Body {{ id: "{m.name}", style: "{style or ""}", look: "{look}", shape: include_str!("../assets/mobs/{m.name}.geo.json"), picture: include_bytes!("../assets/mobs/{m.name}.png") }},\n')
        f.write('];\n')


if __name__ == '__main__':
    all_ = make()
    if len(sys.argv) > 1:
        from PIL import Image
        ims = [preview(m, 25, 12, 3) for m, *_ in all_ if len(sys.argv) < 3 or any(w in m.name for w in sys.argv[2:])]
        n = 18 if len(ims) > 30 else 6
        w, h = max(i.width for i in ims), max(i.height for i in ims)
        s = Image.new('RGB', (w * n, h * (-(-len(ims) // n))), (120, 140, 160))
        for k, i in enumerate(ims):
            s.paste(i, (k % n * w, k // n * h + h - i.height))
        s.save(sys.argv[1])
    write(all_)
    print(len(all_), 'shapes')
