#!/usr/bin/env python3
"""Makes the pictures and buildings of Saga. All of it is original.

    python3 tools/saga/gen.py            writes plugins/saga/assets/**.png and plugins/saga/data/**

Buildings: `plugins/saga/data/structure/<name>.nbt` and `plugins/saga/data/spots.json`, which says how large each
is, where its middle is, and where people stand and what can be touched in it.
"""
import json, math, os, random, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '../landmarks'))
import kit
from kit import Build, candle, common, fire, lamp, leaves, log, slab, stairs, st, trapdoor
from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/saga')

# ---------------------------------------------------------------- pictures


def shade(c, f):
    return tuple(max(0, min(255, int(round(v * f)))) for v in c[:3])


# A player's skin: each box's corner in the picture, and its width, height and depth.
BOX = {'head': (0, 0, 8, 8, 8), 'hat': (32, 0, 8, 8, 8), 'body': (16, 16, 8, 12, 4), 'jacket': (16, 32, 8, 12, 4), 'rarm': (40, 16, 4, 12, 4), 'larm': (32, 48, 4, 12, 4),
       'rsleeve': (40, 32, 4, 12, 4), 'lsleeve': (48, 48, 4, 12, 4), 'rleg': (0, 16, 4, 12, 4), 'lleg': (16, 48, 4, 12, 4), 'rpant': (0, 32, 4, 12, 4), 'lpant': (0, 48, 4, 12, 4)}
ARMS, LEGS = ('rarm', 'larm'), ('rleg', 'lleg')


class Skin:
    def __init__(self, name):
        self.name, self.r = name, random.Random('saga ' + name)
        self.im = Image.new('RGBA', (64, 64), (0, 0, 0, 0))
        self.p = self.im.load()

    def px(self, x, y, c, grain=.05):
        self.p[x, y] = shade(c, 1 + self.r.uniform(-grain, grain)) + (255,)

    def ring(self, box, y0, y1, c, x0=0, x1=None, grain=.05):
        """Rows round a box; x counts from the right side over the front, left and back."""
        u, v, w, h, d = BOX[box]
        for y in range(y0, y1):
            for x in range(x0, x1 if x1 is not None else 2 * (w + d)):
                self.px(u + x, v + d + y, shade(c, .9) if x < d or d + w <= x < 2 * d + w else c, grain)

    def front(self, box, x, y, w, h, c, grain=.05):
        u, v, _, _, d = BOX[box]
        for i in range(w):
            for j in range(h):
                self.px(u + d + x + i, v + d + y + j, c, grain)

    def back(self, box, x, y, w, h, c, grain=.05):
        u, v, bw, _, d = BOX[box]
        for i in range(w):
            for j in range(h):
                self.px(u + 2 * d + bw + x + i, v + d + y + j, c, grain)

    def ends(self, box, c, bottom=None):
        u, v, w, _, d = BOX[box]
        for x in range(w):
            for z in range(d):
                self.px(u + d + x, v + z, c)
                self.px(u + d + w + x, v + z, bottom or shade(c, .8))

    def all(self, box, c, grain=.05):
        self.ends(box, c)
        self.ring(box, 0, BOX[box][3], c, grain=grain)

    def save(self):
        path = f'{ROOT}/assets/skins/{self.name}.png'
        os.makedirs(os.path.dirname(path), exist_ok=True)
        self.im.save(path)


def person(name, skin, hair, eye, shirt, legs, shoes, *, style='short', beard=None, apron=None, coat=None, belt=None, hat=None, hood=None, scarf=None, gloves=None, sleeves=True, glasses=None,
           brow=None, old=False, trim=None):
    s = Skin(name)
    s.all('head', skin)
    f = lambda x, y, c, w=1, h=1: s.front('head', x, y, w, h, c)
    # The face: brows, eyes, nose, mouth.
    dark = shade(hair or skin, .7)
    for x in (1, 5):
        f(x, 3, brow or dark, 2)
    f(1, 4, (238, 238, 232)), f(2, 4, eye), f(5, 4, eye), f(6, 4, (238, 238, 232))
    f(3, 5, shade(skin, .86), 2)
    f(3, 6, shade(skin, .62), 2)
    if old:
        for x, y in ((0, 5), (7, 5), (2, 6), (5, 6)):
            f(x, y, shade(skin, .85))
    if hair:
        s.ends('head', hair, shade(skin, .75))
        s.front('head', 0, 0, 8, 1, hair, .1)
        low = {'short': 3, 'long': 8, 'bun': 4, 'braid': 6, 'curls': 6, 'thin': 2}[style]
        u, v = 0, 8
        for x in range(8):  # the two sides
            for y in range(max(1, low - (x > 4) - (x > 6))):
                s.px(u + x, v + y, hair, .12)
                s.px(16 + 7 - x, v + y, hair, .12)
        s.back('head', 0, 0, 8, min(8, low + 3), hair, .12)
        if style in ('long', 'curls', 'braid'):
            for x in (0, 7):
                f(x, 1, hair, 1, 6 if style == 'long' else 4)
            f(0, 1, hair, 3), f(6, 1, hair, 2)
        elif style != 'thin':
            f(0, 1, hair, 2), f(5, 1, hair, 3)
            f(0, 2, hair), f(7, 2, hair)
        if style == 'curls':
            s.ends('hat', hair)
            s.ring('hat', 0, 4, hair, 0, 8, .15), s.ring('hat', 0, 4, hair, 16, 32, .15)
        if style == 'bun':
            s.back('hat', 2, 1, 4, 4, shade(hair, .92), .1)
            s.ends('hat', hair)
        if style == 'braid':
            s.back('jacket', 3, 0, 2, 7, hair, .15)
        if style == 'long':
            s.back('jacket', 1, 0, 6, 4, hair, .12)
    if beard:
        f(1, 6, beard, 6, 2), f(0, 5, beard, 1, 3), f(7, 5, beard, 1, 3), f(3, 6, shade(skin, .62), 2), f(2, 5, beard), f(5, 5, beard)
        s.front('jacket', 2, 0, 4, 2 if not old else 3, beard, .12)
    if glasses:
        for x in (0, 1, 2, 3, 4, 5, 6, 7):
            s.front('hat', x, 4, 1, 1, glasses) if x in (0, 3, 4, 7) else None
        s.front('hat', 1, 3, 2, 1, glasses), s.front('hat', 5, 3, 2, 1, glasses), s.front('hat', 1, 5, 2, 1, glasses), s.front('hat', 5, 5, 2, 1, glasses)
    # Clothes.
    s.all('body', shirt)
    s.front('body', 3, 0, 2, 1, skin)
    for a in ARMS:
        s.all(a, shirt if sleeves else skin)
        s.ring(a, 0, 4, shirt)
        s.ring(a, 10, 12, gloves or skin)
        s.ends(a, shirt, gloves or skin)
        if trim:
            s.ring(a, 9, 10, trim)
    for l in LEGS:
        s.all(l, legs)
        s.ring(l, 8, 12, shoes)
        s.ends(l, legs, shade(shoes, .7))
    if belt:
        s.ring('body', 9, 10, belt)
        s.front('body', 3, 9, 2, 1, (214, 178, 84))
    if apron:
        s.front('jacket', 1, 3, 6, 9, apron), s.ring('jacket', 7, 8, shade(apron, .8))
        s.front('jacket', 1, 1, 1, 2, apron), s.front('jacket', 6, 1, 1, 2, apron)
        for l in ('rpant', 'lpant'):
            s.front(l, 0, 0, 4, 5, apron)
        s.front('jacket', 2, 8, 4, 2, shade(apron, .85))
    if coat:
        s.ring('jacket', 0, 12, coat)
        s.ends('jacket', coat)
        for y in range(12):
            for x in (3, 4):
                s.p[16 + 4 + x, 32 + 4 + y] = (0, 0, 0, 0)
        s.front('jacket', 2, 0, 1, 12, shade(coat, .75)), s.front('jacket', 5, 0, 1, 12, shade(coat, .75))
        for l in ('rpant', 'lpant'):
            s.ring(l, 0, 6, coat)
        for x in (3,):
            for y in range(6):
                s.p[4 + 3, 32 + 4 + y] = (0, 0, 0, 0)
                s.p[4, 48 + 4 + y] = (0, 0, 0, 0)
        for a in ('rsleeve', 'lsleeve'):
            s.ring(a, 0, 9, coat), s.ends(a, coat), s.ring(a, 8, 9, trim or shade(coat, .7))
    if scarf:
        s.ring('jacket', 0, 2, scarf), s.front('jacket', 5, 2, 2, 5, scarf)
    if hood:
        s.ends('hat', hood), s.ring('hat', 0, 8, hood, 0, 8), s.ring('hat', 0, 8, hood, 16, 32), s.front('hat', 0, 0, 8, 1, hood), s.front('hat', 0, 1, 1, 7, hood), s.front('hat', 7, 1, 1, 7, hood)
    if hat:
        s.ends('hat', hat), s.ring('hat', 0, 2, hat), s.ring('hat', 2, 3, shade(hat, .6))
    s.save()
    return s


def faceless(name, cloth, dark, crown=None, glow=None, shape=1.0):
    """The Hushed: people cut out of the air, with nothing where the face was."""
    s = Skin(name)
    s.all('head', (206, 208, 212), .03)
    s.front('head', 0, 0, 8, 8, (222, 224, 228), .02)
    s.front('head', 2, 3, 1, 2, (200, 202, 208)), s.front('head', 5, 3, 1, 2, (200, 202, 208))
    s.ends('hat', cloth), s.ring('hat', 0, 8, cloth, 0, 8, .1), s.ring('hat', 0, 8, cloth, 16, 32, .1)
    s.front('hat', 0, 0, 8, 1, cloth), s.front('hat', 0, 1, 1, 6, cloth), s.front('hat', 7, 1, 1, 6, cloth)
    s.all('body', cloth, .1)
    s.front('body', 3, 1, 2, 11, dark, .1)
    for a in ARMS:
        s.all(a, cloth, .1), s.ring(a, 9, 12, (206, 208, 212)), s.ends(a, cloth, (206, 208, 212))
    for l in LEGS:
        s.all(l, dark, .12)
        for x in range(16):  # They end in rags.
            for y in range(12 - s.r.randrange(4), 12):
                s.p[BOX[l][0] + x, BOX[l][1] + 4 + y] = (0, 0, 0, 0) if y > 9 else s.p[BOX[l][0] + x, BOX[l][1] + 4 + y]
    if crown:
        s.ring('hat', 0, 1, crown), s.front('hat', 1, 1, 1, 1, crown), s.front('hat', 6, 1, 1, 1, crown), s.front('hat', 3, 1, 2, 1, crown)
        s.ring('jacket', 0, 2, crown)
    if glow:
        s.front('jacket', 3, 3, 2, 6, glow, .15), s.front('head', 2, 3, 1, 2, glow), s.front('head', 5, 3, 1, 2, glow)
    s.save()
    return s


TAN, PALE, BROWN, DEEP, ROSY = (222, 178, 142), (238, 204, 178), (164, 112, 78), (112, 74, 52), (232, 184, 156)
SKINS = {}


def skins():
    P = lambda name, *a, **k: SKINS.__setitem__(name, person(name, *a, **k))
    P('maren', TAN, (196, 192, 188), (92, 116, 84), (96, 74, 62), (74, 66, 72), (62, 46, 38), style='bun', old=True, coat=(122, 62, 58), scarf=(206, 160, 78), trim=(206, 160, 78))
    P('nell', ROSY, (150, 72, 40), (74, 110, 140), (112, 134, 98), (96, 78, 66), (70, 48, 36), style='curls', apron=(232, 224, 206), sleeves=False)
    P('brannoc', BROWN, (52, 46, 46), (70, 52, 40), (92, 88, 90), (64, 60, 66), (44, 38, 36), style='thin', beard=(92, 88, 88), apron=(112, 72, 46), gloves=(74, 54, 42), sleeves=False, belt=(58, 42, 34))
    P('tobin', PALE, (206, 158, 84), (78, 124, 160), (226, 214, 188), (104, 86, 62), (92, 62, 42), style='short', coat=(72, 104, 134), scarf=(176, 74, 58), hat=(128, 92, 58))
    P('wren', DEEP, (40, 32, 34), (116, 84, 48), (86, 104, 66), (76, 66, 52), (58, 44, 34), style='braid', hood=(66, 86, 56), belt=(94, 64, 42), gloves=(84, 60, 44))
    P('aldous', PALE, (212, 208, 200), (96, 110, 124), (92, 78, 66), (92, 78, 66), (60, 48, 40), style='thin', old=True, beard=(216, 212, 204), belt=(206, 190, 150), coat=(98, 82, 68))
    P('orla', ROSY, (196, 96, 44), (84, 140, 96), (214, 200, 172), (92, 84, 74), (78, 56, 42), style='bun', apron=(126, 86, 52), glasses=(208, 160, 72), gloves=(92, 64, 44), belt=(84, 58, 40))
    P('corvin', PALE, (62, 56, 62), (92, 96, 112), (190, 184, 176), (52, 50, 60), (40, 36, 40), style='short', coat=(56, 58, 82), glasses=(96, 92, 100), trim=(126, 116, 88))
    P('ines', BROWN, (44, 34, 38), (72, 60, 46), (236, 228, 212), (66, 62, 76), (74, 48, 36), style='long', coat=(138, 48, 46), hat=(46, 44, 56), belt=(92, 62, 40), trim=(214, 178, 84))
    P('isk', TAN, (236, 196, 172), (214, 140, 52), (122, 62, 42), (84, 52, 44), (214, 172, 70), style='short', coat=(96, 48, 40), trim=(226, 184, 76), scarf=(226, 184, 76), gloves=(226, 184, 76))
    P('petrik', ROSY, (226, 224, 218), (104, 142, 170), (214, 214, 206), (62, 78, 98), (54, 52, 48), style='thin', old=True, beard=(230, 228, 222), coat=(214, 176, 66), hat=(206, 168, 60))
    P('corvin_grey', (196, 190, 190), (104, 100, 108), (210, 214, 224), (120, 118, 124), (60, 60, 70), (44, 42, 48), style='short', coat=(66, 68, 84), glasses=(120, 118, 128))
    # Those who come back at the end, and Ilse.
    P('rook', DEEP, (30, 28, 34), (70, 60, 52), (70, 74, 84), (46, 44, 52), (38, 32, 32), style='short', beard=(34, 32, 36), coat=(140, 50, 48), belt=(92, 62, 40))
    P('osric', ROSY, (178, 148, 104), (88, 110, 90), (214, 206, 186), (98, 82, 64), (62, 48, 38), style='thin', beard=(186, 158, 116), apron=(226, 214, 190), sleeves=False)
    P('agnes', TAN, (214, 208, 202), (90, 84, 76), (92, 112, 128), (72, 74, 82), (58, 46, 40), style='braid', old=True, apron=(118, 84, 56), glasses=(150, 154, 164))
    P('stranger_a', PALE, (120, 84, 52), (84, 96, 110), (124, 132, 92), (86, 74, 58), (110, 60, 50), style='short', belt=(80, 58, 40))
    P('stranger_b', BROWN, (40, 32, 32), (72, 56, 44), (150, 96, 110), (84, 68, 82), (60, 48, 42), style='long', scarf=(224, 208, 170))
    P('ilse', PALE, (226, 190, 112), (92, 140, 170), (178, 62, 54), (92, 86, 96), (74, 54, 44), style='braid', coat=(178, 62, 54), scarf=(240, 226, 190))
    # Those who only are an echo: as pale as breath.
    P('echo_man', (190, 210, 224), (150, 176, 198), (236, 246, 252), (160, 186, 206), (134, 160, 184), (118, 142, 166), style='short', coat=(146, 172, 196))
    P('echo_woman', (196, 214, 228), (156, 180, 202), (236, 246, 252), (168, 192, 212), (140, 166, 190), (118, 142, 166), style='bun', apron=(204, 220, 232))
    P('echo_child', (202, 220, 232), (164, 188, 208), (240, 248, 252), (176, 200, 218), (146, 172, 194), (124, 148, 172), style='short', scarf=(214, 228, 238))
    faceless('hushed', (132, 134, 142), (92, 94, 102))
    faceless('archer', (112, 118, 126), (78, 84, 92))
    faceless('herald', (72, 74, 86), (48, 50, 60), crown=(214, 214, 222))
    faceless('shade', (62, 82, 112), (40, 56, 82), crown=(150, 200, 232), glow=(170, 226, 244))
    faceless('quiet', (28, 28, 36), (12, 12, 18), crown=(236, 236, 242), glow=(252, 252, 255))


def art(rows, colours, name, size=16):
    im = Image.new('RGBA', (len(rows[0]), len(rows)), (0, 0, 0, 0))
    for y, r in enumerate(rows):
        for x, c in enumerate(r):
            if c in colours:
                im.putpixel((x, y), colours[c] + (255,))
    if im.size != (size, size):
        im = im.resize((size, size), Image.NEAREST)
    path = f'{ROOT}/assets/{name}.png'
    os.makedirs(os.path.dirname(path), exist_ok=True)
    im.save(path)


def icons():
    c = {'k': (44, 36, 34), 'b': (112, 74, 46), 'd': (82, 54, 38), 'g': (214, 170, 74), 'y': (255, 226, 130), 'w': (255, 250, 222), 'o': (240, 160, 60), 'p': (238, 226, 196), 's': (206, 190, 152),
         'r': (178, 62, 54), 'e': (120, 36, 36), 'i': (188, 194, 204), 'j': (126, 132, 146), 'n': (76, 116, 168), 'm': (52, 82, 128), 'l': (98, 160, 86), 'f': (66, 116, 64), 'v': (120, 92, 150), 'h': (208, 214, 224)}
    art(['......kkkk......', '.....k....k.....', '.....k....k.....', '....gggggggg....', '...gkkkkkkkkg...', '...kyyoooyyyk...', '...kyowwwoyyk...', '...kyowwwoyyk...',
         '...kyowwwoyyk...', '...kyyowoyyyk...', '...kyyyooyyyk...', '...gkkkkkkkkg...', '....gggggggg....', '.....dddddd.....', '................', '................'], c, 'item/lantern')
    art(['................', '................', '..ss............', '.spps...........', '.sppps..........', '..spkps.........', '...sppps........', '....spkps.......', '.....sppps......',
         '......spkps.....', '.......sppps....', '........spkps...', '.........sppps..', '..........sprr..', '...........srer.', '............rr..'], c, 'item/name_ribbon')
    art(['................', '...pppppppps....', '..ppppppppps....', '..pkkpkkkkps....', '..ppppppppps....', '..pkkkpkkkps....', '..ppppppppps....', '..pkkkkkpkps....', '..ppppppppps....',
         '..pppggggpps....', '..pppggggpps....', '..ppppppppps....', '..pkkkkpppps....', '..ppppppppss....', '...ppppppss.....', '................'], c, 'item/page')
    art(['................', '..eeeeeeeeeee...', '.errrrrrrrrrre..', '.ergrrrrrrrgre..', '.errrrrgrrrrre..', '.errrrgggrrrre..', '.errrgywygrrre..', '.errrgwwwgrrre..', '.errrgywygrrre..',
         '.errrrgggrrrre..', '.errrrrgrrrrre..', '.ergrrrrrrrgre..', '.errrrrrrrrrre..', '.eppppppppppps..', '..eeeeeeeeeee...', '................'], c, 'item/reckoning')
    art(['................', '.b....b....b....', 'bbb..bbb..bbb...', 'bdb..bdb..bdb...', 'bdb..bdb..bdb...', 'bdb..bdb..bdb...', 'rrrrrrrrrrrrrr..', 'eeeeeeeeeeeeeer.', 'bdb..bdb..bdb.r.',
         'bdb..bdb..bdb.r.', 'bdb..bdb..bdb.rr', 'bdb..bdb..bdb...', 'bdb..bdb..bdb...', '.d....d....d....', '.d....d....d....', '................'], c, 'item/stakes')
    small = lambda rows, name: art(rows, c, 'icons/' + name)
    small(['................', '..rrrrrrrrrrr...', '.rrrrrrrrrrrre..', '.rgrrrrrrrrgre..', '.rrrrrggrrrrre..', '.rrrrgyygrrrre..', '.rrrgywwygrrre..', '.rrrgywwygrrre..', '.rrrrgyygrrrre..',
           '.rrrrrggrrrrre..', '.rgrrrrrrrrgre..', '.rrrrrrrrrrrre..', '.epppppppppppe..', '..eeeeeeeeeeee..', '................', '................'], 'story')
    small(['................', '.....pppppp.....', '...pppppppppp...', '..pppkppppkppp..', '..pppppppppppp..', '..pppkppppkppp..', '..ppppkkkkpppp..', '...pppppppppp...', '....pppppppp....',
           '.....ppp........', '....pp..........', '...p............', '................', '................', '................', '................'], 'talk')
    small(['................', '......nnnn......', '....nnhhhhnn....', '...nh......hn...', '..nh..nnnn..hn..', '..n..nhhhhn..n..', '.nh.nh.ww.hn.hn.', '.nh.nh.ww.hn.hn.', '..n..nhhhhn..n..',
           '..nh..nnnn..hn..', '...nh......hn...', '....nnhhhhnn....', '......nnnn......', '................', '................', '................'], 'echo')
    small(['................', '..ii........ii..', '..iji......iji..', '...iji....iji...', '....iji..iji....', '.....ijiiji.....', '......ijji......', '......ijji......', '.....ijiiji.....',
           '...giji..ijig...', '...ggi....igg...', '..dggg....gggd..', '.dd.g......g.dd.', '.d............d.', '................', '................'], 'fight')
    small(['................', '................', '....rr....rr....', '....rgr..rgr....', '.....rrggrr.....', '..rrrrrggrrrrr..', '..rrrrrggrrrrr..', '...eeeeggeeee...', '...rrrrggrrrr...',
           '...rrrrggrrrr...', '...rrrrggrrrr...', '...rrrrggrrrr...', '...eeeeggeeee...', '................', '................', '................'], 'gift')
    small(['................', '..ddddddddddd...', '..dpppdpppppd...', '..dpkpdpkkkpd...', '..dpppdpppppd...', '..dpkpdpkkkpd...', '..dpppdpppppd...', '..ddddddddddd...', '..dpppppdpppd...',
           '..dpkkkpdpkpd...', '..dpppppdpppd...', '..ddddddddddd...', '....b.....b.....', '....b.....b.....', '....b.....b.....', '................'], 'board')
    small(['................', '.......y........', '......yyy.......', '......yyy.......', '.yyyyyyyyyyyyy..', '..yyyyywyyyyy...', '...yyywwwyyy....', '....yyywyyy.....', '....yyyyyyy.....',
           '...yyyyoyyyy....', '...yyyo.oyyy....', '..yyoo...ooyy...', '..oo.......oo...', '................', '................', '................'], 'main')
    for name, s in SKINS.items():  # A portrait of everybody one talks to.
        if name.startswith('echo_') or name == 'ilse':
            continue
        face = s.im.crop((8, 8, 16, 16))
        face.alpha_composite(s.im.crop((40, 8, 48, 16)))
        im = Image.new('RGBA', (16, 16), (0, 0, 0, 0))
        im.paste(face.resize((16, 16), Image.NEAREST))
        im.save(f'{ROOT}/assets/icons/{name}.png')


# ---------------------------------------------------------------- buildings

SPOTS = {}
STONE = {'cobblestone': 5, 'mossy_cobblestone': 2, 'stone_bricks': 3}


def finish(name, b, **spots):
    """`spots`: where people stand and what can be touched, from the building's middle. (The plugin
    fills in what is below a building where the ground falls away.)"""
    b.finish()
    lo, hi = b.size()
    c = common.Canvas()
    for p, s in b.b.items():
        q = tuple(p[k] - lo[k] for k in range(3))
        c.b[q] = s
        if p in b.nbt:
            c.nbt[q] = b.nbt[p]
    c.entities = [(tuple(q[k] - lo[k] for k in range(3)), n) for q, n in b.entities]
    size = [hi[k] - lo[k] + 1 for k in range(3)]
    path = f'{ROOT}/data/structure/{name}.nbt'
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, 'wb').write(kit.tile_nbt(c, size))
    SPOTS[name] = {'size': size, 'middle': [-lo[k] for k in range(3)], 'spots': {k: list(v) for k, v in spots.items()}}


def fence(b, y, cells, wood='spruce', walls=()):
    """A fence on these x, z, each joined to its neighbours and to the solid blocks at `walls`."""
    cells = set(cells) - set(walls)
    for x, z in cells:
        joined = {'east': (x + 1, z), 'north': (x, z - 1), 'south': (x, z + 1), 'west': (x - 1, z)}
        sides = {k: str(q in cells or q in walls).lower() for k, q in joined.items()}
        b.set(x, y, z, f"{wood}_fence[east={sides['east']},north={sides['north']},south={sides['south']},waterlogged=false,west={sides['west']}]")


def rim(r):
    """The cells along the edge of a square floor that reaches r blocks from the middle."""
    return [(x, z) for x in range(-r, r + 1) for z in range(-r, r + 1) if max(abs(x), abs(z)) == r]


def under_eaves(b, w, d, y, wall, along='z'):
    """The last course of the long walls, up to the roof whose lowest stairs are at y, w and d
    being half the building's sides."""
    for x in range(-w, w + 1):
        for z in range(-d, d + 1):
            if (abs(x) == w if along == 'z' else abs(z) == d) and b.b.get((x, y, z), 'air') == 'air':
                b.set(x, y, z, b.pick(wall))


def house(seed, wood, w, d, h, floor=None, wall=None, roof=None, stone=STONE, along='z', chimney=True):
    """A timbered house, its door to the south, 0 0 0 in its middle. w and d are half its sides."""
    b = Build(seed)
    b.box(-w, 0, -d, w, 0, d, stone)
    b.box(-w + 1, 0, -d + 1, w - 1, 0, d - 1, floor or wood + '_planks')
    b.box(-w, 1, -d, w, h, d, 'air')
    b.walls(-w, 1, -d, w, h, d, wall or wood + '_planks')
    b.walls(-w, 1, -d, w, 1, d, stone)
    for x in (-w, w):
        for z in (-d, d):
            b.box(x, 1, z, x, h, z, log(wood + '_log'))
    b.walls(-w, h, -d, w, h, d, log(wood + '_log', 'x'))
    for x in (-w, w):
        b.box(x, h, -d + 1, x, h, d - 1, log(wood + '_log', 'z'))
    b.gable(-w, -d, w, d, h + 1, roof or 'dark_oak', wall or wood + '_planks', along)
    under_eaves(b, w, d, h + 1, wall or wood + '_planks', along)
    for x in (-w + 2, w - 2):
        for z in (-d, d):
            b.box(x, 2, z, x, 3, z, 'glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]')
    for x in (-w, w):
        b.box(x, 2, 0, x, 3, 0, 'glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]')
    b.gate(0, 1, d, 'north', wood)
    b.set(0, 0, d + 1, stairs('cobblestone', 'north'))
    for x in (-1, 1):
        b.set(x, 2, d + 1, 'wall_torch[facing=south]')
    for z in (-d + 2, d - 2):
        b.set(0, h, z, log(wood + '_log', 'x'))
        for x in range(-w + 1, w):
            b.set(x, h, z, log(wood + '_log', 'x'))
        b.set(0, h - 1, z, lamp(hang=True))
    if chimney:
        b.box(w - 1, 1, -d, w - 1, h + w + 1, -d, 'bricks')
        b.set(w - 1, h + w + 2, -d, 'campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]')
    return b


def plaza():
    b = Build(1)
    for x in range(-8, 9):
        for z in range(-8, 9):
            d = math.hypot(x, z)
            if d <= 8.3:
                b.set(x, 0, z, b.pick({'cobblestone': 3, 'gravel': 2, 'stone_bricks': 2, 'mossy_cobblestone': 1, 'andesite': 2} if d > 2.3 else {'stone_bricks': 1}))
                for y in range(1, 6):
                    b.set(x, y, z, 'air')
    b.set(0, 1, 0, 'campfire[facing=north,lit=true,signal_fire=true,waterlogged=false]')
    b.set(0, 0, 0, 'hay_block[axis=y]')
    for x, z, f in ((-3, 0, 'west'), (-3, 1, 'west'), (-3, -1, 'west'), (3, 0, 'east'), (3, 1, 'east'), (3, -1, 'east'), (-1, 3, 'south'), (0, 3, 'south'), (1, 3, 'south')):
        b.set(x, 1, z, stairs('spruce', f))
    # The notice board, on two posts, with a little roof.
    for x in (5, 7):
        b.set(x, 1, -4, 'spruce_fence[east=false,north=false,south=false,waterlogged=false,west=false]')
    b.box(5, 2, -4, 7, 3, -4, 'spruce_planks')
    b.box(5, 4, -5, 7, 4, -3, slab('spruce'))
    b.set(6, 2, -3, 'spruce_wall_sign[facing=south,waterlogged=false]', {'id': 'minecraft:sign', 'is_waxed': common.Byte(1), 'front_text': {'messages': ['', 'WORK', 'ask Tobin', '']}})
    for x, z in ((-6, -5), (-6, 5), (6, 5), (6, -1)):
        b.set(x, 1, z, 'cobblestone_wall[east=none,north=none,south=none,up=true,waterlogged=false,west=none]')
        b.box(x, 2, z, x, 3, z, 'spruce_fence[east=false,north=false,south=false,waterlogged=false,west=false]')
        b.set(x, 4, z, lamp())
    b.box(-5, 0, -3, -4, 0, -2, 'chiseled_stone_bricks')
    b.set(-5, 1, -3, 'chiseled_stone_bricks')
    finish('plaza', b, fire=(0, 1, -3, 0), board=(6, 1, -2, 0), stone=(-5, 2, -3, 0), guest=(0, 1, 6, 180))


def inn():
    b = house(2, 'spruce', 6, 5, 5, roof='dark_oak', wall={'white_terracotta': 6, 'calcite': 1})
    b.box(-5, 1, -3, -1, 1, -3, 'spruce_planks'), b.set(0, 1, -3, stairs('spruce', 'west'))
    for x in (-5, -3):
        b.set(x, 2, -3, candle(2))
    for x in range(-5, 0):
        b.set(x, 1, -4, 'air')
    b.set(-5, 1, -4, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'})
    b.furnace(4, 1, -4, 'south', 'smoker', True), b.furnace(3, 1, -4, 'south', 'furnace')
    b.set(2, 1, -4, 'water_cauldron[level=3]')
    for x, z in ((-4, 2), (4, 1)):
        b.set(x, 1, z, 'spruce_fence[east=false,north=false,south=false,waterlogged=false,west=false]'), b.set(x, 2, z, 'spruce_pressure_plate[powered=false]')
        b.set(x - 1, 1, z, stairs('spruce', 'west')), b.set(x + 1, 1, z, stairs('spruce', 'east')) if x < 0 else None
    b.set(5, 1, 4, 'potted_poppy')
    # Beds under the roof.
    b.box(-5, 5, -4, 5, 5, 4, 'spruce_planks')
    b.box(-5, 5, 3, -4, 5, 4, 'air')
    for k in range(5):
        b.set(-5, 1 + k, 4, 'ladder[facing=east,waterlogged=false]')
    b.box(-5, 5, 4, -5, 5, 4, 'ladder[facing=east,waterlogged=false]')
    for x in (-2, 0, 2):
        b.bed(x, 6, -2, 'north', 'red')
    b.set(3, 6, 1, 'lantern[hanging=false,waterlogged=false]')
    b.set(-6, 3, 6, 'air')
    b.set(2, 3, 6, 'spruce_wall_sign[facing=south,waterlogged=false]', {'id': 'minecraft:sign', 'is_waxed': common.Byte(1), 'front_text': {'messages': ['The', 'Last', 'Candle', ''], 'color': 'yellow'}})
    finish('inn', b, inn=(-3, 1, -4, 0), guest=(0, 1, 1, 180))


def forge():
    b = Build(3)
    b.box(-6, 0, -5, 6, 0, 5, {'cobblestone': 4, 'stone_bricks': 3, 'andesite': 2})
    b.box(-6, 1, -5, 6, 5, 5, 'air')
    b.box(-6, 1, -5, 6, 4, -5, STONE), b.box(-6, 1, -4, -6, 4, 0, STONE), b.box(6, 1, -4, 6, 4, 0, STONE)
    for x in (-6, 6):
        for z in (0, 5):
            b.box(x, 1, z, x, 4, z, log('dark_oak_log'))
    b.gable(-6, -5, 6, 5, 5, 'cobbled_deepslate', STONE, 'x')
    under_eaves(b, 6, 5, 5, STONE, 'x')
    b.box(-1, 1, -4, 1, 1, -4, 'bricks'), b.set(0, 1, -4, 'magma_block'), b.box(-1, 2, -4, -1, 5, -4, 'bricks'), b.box(1, 2, -4, 1, 5, -4, 'bricks'), b.box(-1, 5, -4, 1, 12, -4, 'bricks')
    b.set(0, 2, -4, 'campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]')
    b.furnace(-3, 1, -4, 'south', 'blast_furnace', True), b.furnace(-4, 1, -4, 'south')
    b.set(2, 1, -1, 'anvil[facing=north]'), b.set(-2, 1, -1, 'smithing_table'), b.set(4, 1, -4, 'grindstone[face=floor,facing=north]')
    b.set(5, 1, -4, 'water_cauldron[level=3]'), b.set(-5, 1, -2, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'})
    b.set(-5, 1, -3, 'coal_block'), b.set(-5, 2, -3, 'coal_block'), b.set(-5, 1, -1, 'coal_block')
    for x in (-3, 3):
        b.box(x, 5, -5, x, 5, 5, log('dark_oak_log', 'z')), b.set(x, 4, 2, lamp(hang=True))
    b.box(-5, 4, 5, 5, 4, 5, log('dark_oak_log', 'x'))
    finish('forge', b, forge=(0, 1, -2, 0), guest=(0, 1, 3, 180))


def lodge():
    b = house(4, 'oak', 5, 4, 4, roof='spruce', wall=log('spruce_log', 'x'))
    for p, block in list(b.b.items()):  # The logs of the long walls lie along them.
        if abs(p[0]) == 5 and (p[1] < 5 or abs(p[2]) < 4) and block == log('spruce_log', 'x'):
            b.set(*p, log('spruce_log', 'z'))
    b.set(-4, 1, -3, 'fletching_table'), b.set(4, 1, -3, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'}), b.set(3, 1, -3, 'composter[level=4]')
    b.bed(-4, 1, 2, 'north', 'green')
    for x, p in ((-2, 'fern'), (0, 'poppy'), (2, 'azure_bluet')):
        b.set(x, 1, -3, 'potted_' + p)
    b.set(4, 1, 2, 'cartography_table')
    finish('lodge', b, lodge=(0, 1, -2, 0), guest=(0, 1, 2, 180))


def chapel():
    b = Build(5)
    w, d, h = 4, 6, 6
    b.box(-w, 0, -d, w, 0, d, STONE), b.box(-w, 1, -d, w, h, d, 'air')
    b.walls(-w, 1, -d, w, h, d, {'stone_bricks': 7, 'mossy_stone_bricks': 2, 'cracked_stone_bricks': 1})
    b.gable(-w, -d, w, d, h + 1, 'dark_oak', 'stone_bricks', 'z')
    under_eaves(b, w, d, h + 1, 'stone_bricks')
    for z in (-3, 0, 3):
        for x in (-w, w):
            b.box(x, 2, z, x, 4, z, 'yellow_stained_glass_pane[east=false,north=true,south=true,waterlogged=false,west=false]')
    b.box(-1, 3, -d, 1, 5, -d, 'orange_stained_glass'), b.set(0, 6, -d, 'orange_stained_glass')
    b.gate(0, 1, d, 'north', 'dark_oak'), b.set(0, 0, d + 1, stairs('stone_brick', 'north'))
    b.box(-1, 1, -5, 1, 1, -5, 'smooth_stone')
    for x in (-1, 0, 1):
        b.set(x, 2, -5, candle(3 + (x == 0)))
    for z in (0, 2, 4):
        for x in (-3, -2, 2, 3):
            b.set(x, 1, z, stairs('dark_oak', 'south'))
    b.set(2, 1, -4, 'air'), b.lectern(-2, 1, -4, 'south')
    # A small tower with the big bell in it.
    b.box(-1, h + 5, 3, 1, h + 9, 5, 'stone_bricks')
    b.box(0, h + 6, 3, 0, h + 8, 5, 'air'), b.box(-1, h + 6, 4, 1, h + 8, 4, 'air')
    b.set(0, h + 8, 4, 'bell[attachment=ceiling,facing=north,powered=false]', {'id': 'minecraft:bell'})
    b.cone(0, h + 10, 4, 2, 3, 'dark_oak_planks')
    for x in (-3, 3):
        b.set(x, 1, -5, lamp())
    finish('chapel', b, chapel=(0, 1, -3, 0), guest=(0, 1, 4, 180))


def workshop():
    b = house(6, 'birch', 6, 5, 5, roof='mangrove', wall={'bricks': 5, 'mud_bricks': 1}, floor='smooth_stone')
    b.box(-3, 1, 5, 3, 4, 5, 'air'), b.box(-3, 0, 6, 3, 0, 6, slab('cobblestone', 'top'))
    b.set(-1, 2, 6, 'air'), b.set(1, 2, 6, 'air'), b.set(0, 0, 6, slab('cobblestone', 'top'))
    b.set(-4, 1, -4, 'crafting_table'), b.set(-5, 1, -4, 'crafting_table'), b.set(-3, 1, -4, 'smithing_table')
    b.set(4, 1, -4, 'blast_furnace[facing=south,lit=true]', {'id': 'minecraft:blast_furnace'}), b.set(3, 1, -4, 'copper_block'), b.set(3, 2, -4, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    b.set(5, 1, -2, 'iron_block'), b.set(5, 1, -1, 'cut_copper'), b.set(5, 2, -1, 'copper_bulb[lit=true,powered=false]')
    b.set(-5, 1, 0, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'}), b.set(-5, 1, 1, 'redstone_lamp[lit=true]'), b.set(-5, 2, 1, 'stone_button[face=floor,facing=north,powered=false]')
    # A great wheel beside the wall, clear of the eaves, on an axle that goes through to the inside.
    for a in range(0, 360, 12):
        b.set(8, 4 + round(3 * math.sin(math.radians(a))), round(3 * math.cos(math.radians(a))), 'stripped_spruce_wood[axis=y]')
    for k in range(-3, 4):
        b.set(8, 4, k, log('spruce_log', 'z')), b.set(8, 4 + k, 0, log('spruce_log', 'y'))
    b.box(6, 4, 0, 7, 4, 0, log('stripped_spruce_log', 'x')), b.set(8, 4, 0, 'copper_block')
    finish('workshop', b, workshop=(0, 1, -2, 0), guest=(0, 1, 3, 180))


def archive():
    b = house(7, 'dark_oak', 5, 5, 6, roof='deepslate_tile', wall={'stone_bricks': 6, 'cracked_stone_bricks': 1}, floor='polished_andesite')
    for x in (-4, 4):
        for z in (-4, -3, -1, 1, 3, 4) if x < 0 else (-4, -3, -1, 1, 3):
            b.box(x, 1, z, x, 4, z, 'bookshelf')
    b.box(-3, 1, -4, 3, 1, -4, 'bookshelf'), b.box(-2, 2, -4, 2, 4, -4, 'bookshelf'), b.box(0, 1, -4, 0, 4, -4, 'chiseled_bookshelf[facing=south,slot_0_occupied=true,slot_1_occupied=true,slot_2_occupied=false,slot_3_occupied=true,slot_4_occupied=true,slot_5_occupied=true]', )
    b.box(-1, 1, -1, 1, 1, -1, 'dark_oak_planks'), b.set(-1, 2, -1, candle(3)), b.lectern(2, 1, 1, 'north'), b.set(3, 1, 2, stairs('dark_oak', 'east'))
    finish('archive', b, archive=(0, 1, -2, 0), guest=(0, 1, 2, 180))


def dock():
    b = Build(8)
    for x, z in ((-4, -4), (4, -4), (-4, 4), (4, 4)):
        b.box(x, 0, z, x, 14, z, log('spruce_log'))
        b.box(x, -1, z, x, 0, z, 'cobblestone')
    b.box(-4, 0, -4, 4, 0, 4, {'cobblestone': 2, 'spruce_planks': 5}), b.box(-3, 1, -4, 3, 7, 4, 'air'), b.box(-4, 1, -3, 4, 7, 3, 'air')
    for y in (8, 14):
        b.box(-5, y, -5, 5, y, 5, 'spruce_planks')
    b.box(-4, 9, -4, 4, 13, 4, 'air')
    for x, z in ((-4, -4), (4, -4), (-4, 4), (4, 4)):
        b.box(x, 9, z, x, 13, z, log('spruce_log'))
    for k in range(1, 15):
        b.set(-3, k, -4, 'ladder[facing=south,waterlogged=false]'), b.set(-3, k, -5, 'spruce_planks')
    b.box(-3, -1, -5, -3, 0, -5, 'cobblestone')
    b.set(-3, 8, -4, 'ladder[facing=south,waterlogged=false]'), b.set(-3, 14, -4, 'ladder[facing=south,waterlogged=false]')
    # The gangplank, on two beams, with rails and with gates at its end for whoever comes by air.
    b.box(-2, 14, 6, 2, 14, 11, 'spruce_planks')
    for x in (-2, 2):
        b.box(x, 13, -5, x, 13, 10, log('spruce_log', 'z'))
    fence(b, 9, rim(5), walls=[(-3, -5)])  # The ladder's back stands there.
    fence(b, 15, [q for q in rim(5) if q[1] != 5 or abs(q[0]) > 1] + [(x, z) for x in (-2, 2) for z in range(6, 12)], walls=[(-1, 11), (1, 11)])
    b.box(-1, 15, 11, 1, 15, 11, 'spruce_fence_gate[facing=south,in_wall=false,open=false,powered=false]')
    for x in (-2, 2):
        b.set(x, 16, 11, lamp())
    for x, z in ((-5, -5), (5, -5), (-5, 5), (5, 5)):
        b.set(x, 16, z, lamp())
    b.set(3, 1, -3, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'}), b.set(3, 2, -3, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'}), b.set(2, 1, -3, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'})
    for x in (-3, 3):
        b.set(x, 7, 3, lamp(hang=True))
    finish('dock', b, dock=(0, 1, -2, 0), guest=(0, 1, 2, 180))


def ember():
    b = Build(9)
    b.box(-4, 0, -4, 4, 0, 4, {'blackstone': 4, 'polished_blackstone_bricks': 3, 'cracked_polished_blackstone_bricks': 1})
    b.box(-4, 1, -4, 4, 5, 4, 'air'), b.walls(-4, 1, -4, 4, 4, 4, {'polished_blackstone_bricks': 6, 'cracked_polished_blackstone_bricks': 1, 'gilded_blackstone': 1})
    b.box(-4, 5, -4, 4, 5, 4, 'crimson_planks')
    for x in (-4, 4):
        for z in (-4, 4):
            b.box(x, 1, z, x, 6, z, log('crimson_stem')), b.set(x, 7, z, lamp())
    for k in range(-3, 4):
        b.set(k, 6, -4, slab('polished_blackstone_brick')), b.set(k, 6, 4, slab('polished_blackstone_brick')), b.set(-4, 6, k, slab('polished_blackstone_brick')), b.set(4, 6, k, slab('polished_blackstone_brick'))
    b.gate(0, 1, 4, 'north', 'crimson'), b.set(0, 0, 5, stairs('polished_blackstone_brick', 'north'))
    for x in (-4, 4):
        b.set(x, 2, 0, 'iron_bars[east=false,north=true,south=true,waterlogged=false,west=false]')
    b.box(-3, 1, -3, -1, 1, -3, 'crimson_planks'), b.set(-2, 2, -3, 'gold_block'), b.set(-1, 2, -3, candle(2))
    b.set(3, 1, -3, 'gilded_blackstone'), b.set(3, 2, -3, 'lantern[hanging=false,waterlogged=false]'), b.set(3, 1, 2, 'shroomlight')
    b.set(0, 4, 0, 'lantern[hanging=true,waterlogged=false]')
    finish('ember', b, ember=(0, 1, -1, 0), guest=(0, 1, 2, 180))


def pond():
    b = Build(10)
    for x in range(-6, 7):
        for z in range(-5, 6):
            d = math.hypot(x / 6.2, z / 5.2)
            if d <= 1.05:
                for y in range(1, 5):
                    b.set(x, y, z, 'air')
                if d < .82:
                    deep = 3 if d < .5 else 2
                    for y in range(-deep, 1):
                        b.set(x, y, z, 'water[level=0]')
                    b.set(x, -deep - 1, z, b.pick({'clay': 1, 'sand': 2, 'gravel': 1})), b.set(x, -deep - 2, z, 'dirt')
                else:
                    b.set(x, 0, z, b.pick({'grass_block[snowy=false]': 4, 'sand': 1, 'coarse_dirt': 1})), b.set(x, -1, z, 'dirt'), b.set(x, -2, z, 'dirt'), b.set(x, -3, z, 'dirt')
    b.box(-1, 0, -5, 1, 0, 1, slab('spruce', 'top').replace('waterlogged=false', 'waterlogged=true'))
    for x in (-1, 0, 1):  # On the shore the pier is solid, so that no water gets out.
        for z in (-5, -4):
            if math.hypot(x / 6.2, z / 5.2) >= .82 or z == -5:
                b.set(x, 0, z, 'spruce_planks')
    b.set(1, 1, 0, lamp()), b.set(-1, 1, -5, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'})
    b.set(2, 1, -4, 'air')
    for x, z in ((3, 1), (-3, 2), (2, 3)):
        b.set(x, 1, z, 'lily_pad')
    finish('pond', b, pond=(0, 1, 0, 0), guest=(0, 1, -4, 0))


def bell():
    b = Build(11)
    b.box(-3, 0, -3, 3, 0, 3, {'stone_bricks': 3, 'mossy_stone_bricks': 3, 'cobblestone': 2}), b.box(-3, 1, -3, 3, 8, 3, 'air')
    b.box(-2, 1, -2, 2, 1, 2, {'stone_bricks': 3, 'mossy_stone_bricks': 2})
    for z in (-2, 2):
        b.set(0, 1, z, stairs('stone_brick', 'south' if z < 0 else 'north'))
    b.box(-2, 2, 0, -2, 7, 0, log('dark_oak_log')), b.box(2, 2, 0, 2, 7, 0, log('dark_oak_log')), b.box(-3, 7, 0, 3, 7, 0, log('dark_oak_log', 'x'))
    b.box(-3, 8, -1, 3, 8, -1, stairs('dark_oak', 'south')), b.box(-3, 8, 1, 3, 8, 1, stairs('dark_oak', 'north')), b.box(-3, 8, 0, 3, 8, 0, 'dark_oak_planks')
    b.box(0, 4, 0, 0, 6, 0, 'iron_chain[axis=y,waterlogged=false]')
    b.set(0, 3, 0, 'bell[attachment=ceiling,facing=north,powered=false]', {'id': 'minecraft:bell'})
    for x in (-3, 3):
        b.set(x, 1, 3, lamp())
    finish('bell', b, touch=(0, 3, 0, 0), guest=(0, 1, 3, 180))


def camp():
    b = Build(12)
    b.clear(8, 5), b.patch(8, {'coarse_dirt': 3, 'gravel': 1, 'podzol[snowy=false]': 1})
    b.set(0, 1, 0, 'campfire[facing=north,lit=false,signal_fire=false,waterlogged=false]')
    for cx, cz, col, f in ((-5, -2, 'gray', 'east'), (5, -2, 'light_gray', 'west'), (0, -5, 'brown', 'south')):
        for k in range(-2, 3):
            for h in range(3):
                x, z = (cx + (k if f == 'south' else 0), cz + (k if f != 'south' else 0))
                if abs(k) in (2 - h, 3 - h) and abs(k) < 3:
                    for q in range(-1, 2):
                        b.set(x + (q if f != 'south' else 0), 1 + h, z + (q if f == 'south' else 0), col + '_wool')
        b.set(cx, 1, cz, col + '_carpet')
    b.set(3, 1, 3, 'water_cauldron[level=3]'), b.set(-3, 1, 3, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel', 'LootTable': 'minecraft:chests/village/village_toolsmith'})
    b.set(2, 1, -1, log('spruce_log', 'z')), b.set(-2, 1, 1, log('spruce_log', 'x')), b.skull(4, 1, 4, 3)
    finish('camp', b, guest=(0, 1, 5, 180), camp=(-2, 1, -1, 0))


def ring():
    b = Build(13)
    b.clear(14, 7), b.patch(14, {'grass_block[snowy=false]': 5, 'moss_block': 2, 'stone_bricks': 1, 'gravel': 1}, rough=.15)
    b.disc(0, 0, 0, 5.4, {'polished_andesite': 3, 'stone_bricks': 2, 'mossy_stone_bricks': 2})
    for k in range(9):
        a = math.tau * k / 9
        x, z = round(math.cos(a) * 11), round(math.sin(a) * 11)
        h = b.r.randint(4, 6)
        b.box(x, 0, z, x, h, z, {'stone': 2, 'andesite': 2, 'mossy_cobblestone': 1}), b.set(x, h, z, 'chiseled_stone_bricks'), b.set(x, 2, z, 'chiseled_stone_bricks')
        b.set(x, h + 1, z, candle(3))
    b.set(0, 0, 0, 'reinforced_deepslate'), b.set(0, 1, 0, 'lodestone')
    for x, z in ((-1, -1), (1, 1), (-1, 1), (1, -1)):
        b.set(x, 1, z, candle(3))
    finish('ring', b, touch=(0, 1, 0, 0), guest=(0, 1, 5, 180), corvin=(0, 1, 3, 0))


def mast():
    b = Build(14)
    b.box(-4, 0, -4, 4, 0, 4, STONE), b.box(-4, 1, -4, 4, 4, 4, 'air')
    for k in range(4):
        b.box(-2 + k // 2, 1 + k * 7, -2 + k // 2, 2 - k // 2, 7 + k * 7, 2 - k // 2, 'air')
        for x in (-2 + k // 2, 2 - k // 2):
            for z in (-2 + k // 2, 2 - k // 2):
                b.box(x, 1 + k * 7, z, x, 7 + k * 7, z, log('spruce_log'))
        b.box(-3 + k // 2, 7 + k * 7, -3 + k // 2, 3 - k // 2, 7 + k * 7, 3 - k // 2, 'spruce_planks')
    for k in range(4):
        fence(b, 8 + k * 7, rim(3 - k // 2))
    b.box(0, 1, -1, 0, 28, -1, 'spruce_planks')
    b.box(0, 1, 0, 0, 28, 0, 'ladder[facing=south,waterlogged=false]')
    b.box(0, 29, -1, 0, 36, -1, log('spruce_log')), b.set(0, 37, -1, lamp())
    for y in (32, 33, 34):
        b.box(0, y, 0, 0, y, 5 - (y - 32), 'red_wool')
    b.lectern(0, 1, 3, 'south'), b.set(3, 1, -3, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'})
    for x in (-3, 3):
        b.set(x, 1, 3, lamp())
    finish('mast', b, touch=(0, 1, 3, 0), guest=(2, 1, 3, 180), mast=(-1, 1, 1, 0))


def study():
    b = house(15, 'dark_oak', 6, 4, 4, roof='deepslate_tile', wall={'white_terracotta': 5, 'calcite': 1})
    for x in (-2, 2):  # Timber posts from the ground into the gables.
        for z in (-4, 4):
            b.box(x, 2, z, x, 9, z, 'stripped_dark_oak_wood[axis=y]'), b.set(x, 4, z, log('dark_oak_log', 'x'))
    b.box(1, 1, -3, 1, 4, 3, 'dark_oak_planks'), b.box(1, 1, 1, 1, 2, 1, 'air')
    # One room is bare. In the other nothing was touched.
    b.bed(4, 1, 1, 'north', 'yellow'), b.set(5, 1, -3, 'bookshelf'), b.set(3, 1, -3, 'potted_dandelion'), b.set(4, 1, -3, 'chest[facing=south,type=single,waterlogged=false]', {'id': 'minecraft:chest'}), b.set(3, 1, 3, 'yellow_carpet')
    b.set(3, 1, 2, 'yellow_carpet'), b.set(2, 1, 2, 'yellow_carpet')
    b.lectern(-3, 1, -2, 'south'), b.set(-2, 1, -3, 'bookshelf'), b.set(-3, 1, -3, 'bookshelf'), b.set(-4, 1, -3, 'bookshelf'), b.set(-4, 2, -3, candle(1))
    finish('study', b, touch=(-3, 1, -2, 0), guest=(0, 1, 2, 180))


def cairn():
    b = Build(16)
    b.clear(5, 6), b.patch(5, {'grass_block[snowy=false]': 4, 'moss_block': 2, 'cobblestone': 1})
    b.box(-1, 1, -1, 1, 1, 1, {'stone': 2, 'mossy_cobblestone': 1}), b.box(-1, 2, -1, 1, 2, 0, {'stone': 2, 'mossy_cobblestone': 1}), b.set(0, 2, 0, 'chiseled_stone_bricks'), b.box(0, 3, 0, 0, 4, 0, 'stone')
    b.set(0, 1, 1, 'lodestone')
    for x, z, f in ((-3, 2, 'oxeye_daisy'), (2, 3, 'poppy'), (3, -1, 'cornflower'), (-2, -3, 'azure_bluet'), (-1, 3, 'oxeye_daisy')):
        b.set(x, 0, z, 'grass_block[snowy=false]'), b.set(x, 1, z, f)
    b.set(-2, 1, 1, candle(3)), b.set(2, 1, 1, candle(2))
    finish('cairn', b, touch=(0, 1, 1, 0), guest=(0, 1, 3, 180))


def unwritten():
    """Where the last fight is: a white island in nothing, nine pillars round it, a shelf of blank books."""
    b = Build(17)
    for x in range(-27, 28):
        for z in range(-27, 28):
            d = math.hypot(x, z)
            r = 25.5 + math.sin(math.atan2(z, x) * 7) * 1.2
            if d <= r:
                b.set(x, 0, z, b.pick({'smooth_quartz': 6, 'calcite': 3, 'white_concrete': 2} if d > 6.5 or d < 5.5 else {'light_gray_concrete': 1}))
                for y in range(-1, -int(3 + (r - d) * .55 + b.r.random() * 2), -1):
                    b.set(x, y, z, b.pick({'calcite': 4, 'diorite': 2}))
    for k in range(9):
        a = math.tau * k / 9 - math.pi / 2
        x, z = round(math.cos(a) * 18), round(math.sin(a) * 18)
        b.box(x - 1, 1, z - 1, x + 1, 1, z + 1, 'smooth_quartz'), b.box(x, 2, z, x, 5, z, 'quartz_pillar[axis=y]'), b.set(x, 6, z, 'chiseled_quartz_block')
        b.set(x, 3, z, 'lodestone')
        SPOTS.setdefault('_pillars', []).append([x, 3, z])
    b.set(0, 1, -21, 'air')
    for k in range(-5, 6):
        for h in range(1, 7 - abs(k) // 2):
            b.set(k, h, -23, 'chiseled_bookshelf[facing=south,slot_0_occupied=false,slot_1_occupied=false,slot_2_occupied=false,slot_3_occupied=false,slot_4_occupied=false,slot_5_occupied=false]')
    pillars = SPOTS.pop('_pillars')
    finish('unwritten', b, guest=(0, 1, 21, 180), corvin=(0, 1, -8, 0), quiet=(0, 1, 0, 0), **{f'word{i + 1}': (*p, 0) for i, p in enumerate(pillars)})


def smoke():
    """The smoke over the Hearth (`src/smoke.rs`): lumps of dark blocks, as somebody would build
    smoke, and the crumbs that are left for a moment where one of them has just been."""
    r = random.Random('saga smoke')
    os.makedirs(f'{ROOT}/assets/smoke', exist_ok=True)
    for name, light in (('soot', 22), ('dark', 40), ('ash', 66), ('pale', 96)):
        im = Image.new('RGBA', (16, 16))
        for x in range(16):
            for y in range(16):
                v = light + r.choice((-7, -4, -2, 0, 0, 2, 4, 9)) + (6 if r.random() < .06 else 0)
                im.putpixel((x, y), (v, v, min(255, v + 3), 255))
        im.save(f'{ROOT}/assets/smoke/{name}.png')
    faces = lambda pick='#side': {f: {'uv': [0, 0, 16, 16], 'texture': pick} for f in ('north', 'south', 'east', 'west', 'up', 'down')}
    # Single blocks with air between them, most of them whole; no two sides in one place, or
    # they would flicker.
    for size, (n, wide) in {'small': (2, 1), 'middle': (5, 2), 'large': (8, 3)}.items():
        for i, k in enumerate('abcd'):
            cells = [c for c in ((x, y, z) for x in range(-1, 2) for y in range(-1, 2) for z in range(-1, 2)) if sum(map(abs, c)) <= wide]
            boxes = []
            for j, c in enumerate(r.sample(cells, n)):
                w = r.choice((16, 16, 14, 12, 10, 8)) - i * .25 - j * .06
                lo = [max(-16, min(32 - w, v * 16 + (16 - w) * r.random())) for v in c]
                boxes.append({'from': [round(v, 2) for v in lo], 'to': [round(v + w, 2) for v in lo], 'faces': faces(r.choice(('#side', '#side', '#light')))})
            json.dump({'elements': boxes}, open(f'{ROOT}/assets/smoke/{size}_{k}.json', 'w'))
    for k in 'ab':
        boxes = []
        for i in range(9):
            w = r.choice((3, 4, 5, 7))
            m = [r.uniform(-14, 30 - w) for _ in range(3)]
            m = [round(v) for v in m]
            boxes.append({'from': m, 'to': [v + w for v in m], 'faces': faces()})
        json.dump({'elements': boxes}, open(f'{ROOT}/assets/smoke/crumbs_{k}.json', 'w'))
    # What glows in it at night. (Drawn last: what is above stays as it was.)
    for name, colours in (('ember', ((255, 122, 24), (255, 150, 40), (246, 96, 16))), ('spark', ((255, 206, 92), (255, 188, 64), (255, 226, 140)))):
        im = Image.new('RGBA', (16, 16))
        for x in range(0, 16, 4):
            for y in range(0, 16, 4):
                im.paste(r.choice(colours) + (255,), (x, y, x + 4, y + 4))
        im.save(f'{ROOT}/assets/smoke/{name}.png')
    for k in 'abc':
        boxes = []
        for i in range(6):
            w = r.choice((3, 4, 5, 6))
            m = [round(r.uniform(-15, 31 - w)) for _ in range(3)]
            boxes.append({'from': m, 'to': [v + w for v in m], 'faces': faces('#light' if i % 3 == 0 else '#side')})
        json.dump({'elements': boxes}, open(f'{ROOT}/assets/smoke/embers_{k}.json', 'w'))


def marks():
    """Flat things that `[[show]]` puts on a wall or on the ground (`model:saga:...`)."""
    c = {'h': (222, 212, 192), 'i': (150, 156, 168), 'j': (104, 110, 124), 'b': (66, 56, 48)}
    art(['................', '................', '......h.........', '....h.h.h.......', '....h.h.h.h.....', '....h.h.h.h.....', '....h.h.h.h.....', '....hhhhhhh.....', '..h.hhhhhhh.....', '..hhhhhhhhh.....', '...hhhhhhhh.....',
         '....hhhhhh......', '.....hhhhh......', '................', '................', '................'], c, 'marks/hand')
    art(['................', '................', '....iiiiiiii....', '...ijjjjjjjji...', '..ijji....ijji..', '..iji......iji..', '..ibi......ibi..', '..iji......iji..', '..iji......iji..', '..ibi......ibi..', '..ijji....ijji..',
         '...iji....iji...', '...ibi....ibi...', '...iii....iii...', '................', '................'], c, 'marks/horseshoe')
    art(['................', '...........bb...', '..........bbbb..', '..........bbbb..', '..........bbbb..', '..........bbb...', '................', '..........bbb...', '...bb.....bbb...', '..bbbb..........', '..bbbb..........', '..bbbb..........',
         '...bbb..........', '................', '...bbb..........', '...bbb..........'], c, 'marks/boots')
    full = {'uv': [0, 0, 16, 16], 'texture': '#side'}
    json.dump({'elements': [{'from': [0, 0, 7.75], 'to': [16, 16, 8.25], 'faces': {f: full for f in ('north', 'south')}}]}, open(f'{ROOT}/assets/marks/upright.json', 'w'))
    json.dump({'elements': [{'from': [0, 0, 0], 'to': [16, .5, 16], 'faces': {'up': full}}]}, open(f'{ROOT}/assets/marks/lying.json', 'w'))


def main():
    skins(), icons(), smoke(), marks()
    for f in (plaza, inn, forge, lodge, chapel, workshop, archive, dock, ember, pond, bell, camp, ring, mast, study, cairn, unwritten):
        f()
    json.dump(SPOTS, open(f'{ROOT}/data/spots.json', 'w'), indent=1)
    for k, v in SPOTS.items():
        print(k, v['size'], v['middle'])


if __name__ == '__main__':
    main()
