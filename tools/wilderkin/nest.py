#!/usr/bin/env python3
"""The nest that birds and squirrels live in (plugins/wilderkin/assets/blocks/): empty, with eggs and with
young ones. All of it is drawn here.

    python3 tools/wilderkin/nest.py
"""
import json, os, random
from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/wilderkin/assets/blocks')


def twigs():
    """Twigs that lie across each other, lighter on top."""
    rng, im = random.Random(4), Image.new('RGBA', (16, 16), (58, 40, 26, 255))
    tones = [(74, 52, 33), (96, 69, 43), (118, 87, 55), (140, 106, 68), (163, 128, 85)]
    for k in range(46):
        c = tones[min(4, k // 10)]
        x, y, n, d = rng.randrange(16), rng.randrange(16), rng.randrange(4, 9), rng.choice(((1, 0), (1, 0), (1, 1), (1, -1)))
        for i in range(n):
            im.putpixel(((x + i * d[0]) % 16, (y + (i // 2) * d[1]) % 16), c + (255,))
    for k in range(5):
        im.putpixel((rng.randrange(16), rng.randrange(16)), (104, 128, 62, 255))
    return im


def flat(rows, colors):
    im = Image.new('RGBA', (16, 16), (0, 0, 0, 0))
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            im.putpixel((x, y), colors[c] + (255,))
    return im


def egg():
    rng = random.Random(2)
    im = Image.new('RGBA', (16, 16), (214, 226, 222, 255))
    for _ in range(38):
        im.putpixel((rng.randrange(16), rng.randrange(16)), rng.choice(((150, 138, 120), (188, 206, 206), (236, 242, 238))) + (255,))
    return im


def chick():
    """Down on the left half, and an eye and a beak to take from on the right."""
    rng = random.Random(3)
    im = Image.new('RGBA', (16, 16), (150, 128, 104, 255))
    for _ in range(90):
        im.putpixel((rng.randrange(16), rng.randrange(16)), rng.choice(((128, 106, 84), (172, 150, 124), (188, 168, 142))) + (255,))
    for x in range(8, 16):
        for y in range(8, 16):
            im.putpixel((x, y), ((232, 160, 44) if y < 12 else (196, 66, 52)) + (255,))
    for x in range(8, 16):
        for y in range(4):
            im.putpixel((x, y), (24, 20, 18, 255))
    return im


def box(a, b, tex, uv=None):
    (x0, y0, z0), (x1, y1, z1) = a, b
    at = lambda u, v, w, h: uv or [u % 8, v % 8, min(16, u % 8 + w), min(16, v % 8 + h)]
    w, h, d = x1 - x0, y1 - y0, z1 - z0
    return {'from': list(a), 'to': list(b), 'faces': {
        'north': {'uv': at(x0, y0, w, h), 'texture': tex}, 'south': {'uv': at(x0 + 3, y0, w, h), 'texture': tex},
        'west': {'uv': at(z0, y0 + 5, d, h), 'texture': tex}, 'east': {'uv': at(z0 + 2, y0 + 3, d, h), 'texture': tex},
        'up': {'uv': at(x0, z0, w, d), 'texture': tex}, 'down': {'uv': at(x0, z0, w, d), 'texture': tex}}}


def model(what):
    T = '#twigs'
    e = [box((3, 0, 3), (13, 2, 13), T)]
    # The rim is an octagon, a little ragged at the top.
    for a, b in (((4, 0, 1), (12, 5, 3)), ((4, 0, 13), (12, 6, 15)), ((1, 0, 4), (3, 6, 12)), ((13, 0, 4), (15, 5, 12)),
                 ((2, 0, 2), (4, 5.5, 4)), ((12, 0, 2), (14, 6, 4)), ((2, 0, 12), (4, 5, 14)), ((12, 0, 12), (14, 5.5, 14))):
        e.append(box(a, b, T))
    for a, b in (((5, 4.6, .4), (11, 5.6, 1.4)), ((.4, 4.4, 6), (1.4, 5.4, 13)), ((14.5, 3.4, 3), (15.6, 4.4, 10)), ((3, 3.6, 14.6), (9, 4.6, 15.6))):
        e.append(box(a, b, T))
    if what == 'eggs':
        for x, z in ((5, 6), (8.5, 5), (7.5, 9)):
            e.append(box((x, 2, z), (x + 2.4, 5, z + 2.4), '#egg', [2, 2, 5, 5]))
    if what == 'chicks':
        for x, z, h in ((4, 4.5, 6), (8.8, 4, 6.8), (6.6, 8.6, 6.4)):
            e.append(box((x, 2, z), (x + 3.2, h, z + 3.2), '#chick', [1, 1, 5, 6]))
            # A beak that is wide open, and two eyes.
            e.append(box((x + .9, h - .2, z + .7), (x + 2.3, h + 1.2, z + 1.2), '#chick', [9, 9, 11, 11]))
            e.append(box((x + .9, h - .2, z + 2), (x + 2.3, h + 1.2, z + 2.5), '#chick', [9, 9, 11, 11]))
            e.append(box((x + 1, h - .3, z + 1.1), (x + 2.2, h + .2, z + 2.1), '#chick', [9, 13, 11, 15]))
            for s in (-.1, 3.0):
                e.append(box((x + s, h - 1.3, z + 1.2), (x + s + .3, h - .5, z + 2), '#chick', [9, 1, 10, 2]))
    return {'textures': {'particle': T}, 'elements': e}


os.makedirs(OUT, exist_ok=True)
for n, im in (('twigs', twigs()), ('egg', egg()), ('chick', chick())):
    im.save(f'{OUT}/{n}.png')
icon = Image.new('RGBA', (16, 16))
t = twigs()
for y, (a, b) in enumerate(((1, 15), (0, 16), (1, 15), (1, 15), (2, 14), (4, 12)), 8):
    for x in range(a, b):
        r, g, bl, _ = t.getpixel((x, y))
        k = 1.1 if y < 10 else .9 - (y - 10) * .08
        icon.putpixel((x, y), (min(255, int(r * k)), min(255, int(g * k)), min(255, int(bl * k)), 255))
for x, y in ((3, 5), (7, 4), (10, 5)):
    for dx in range(3):
        for dy in range(4):
            if (dx, dy) not in ((0, 0), (2, 0)) and y + dy < 9:
                icon.putpixel((x + dx, y + dy), ((226, 236, 232) if dx < 2 else (180, 198, 196)) + (255,))
icon.save(f'{OUT}/../items/nest.png')
for what in ('bare', 'eggs', 'chicks'):
    json.dump(model(what), open(f'{OUT}/nest_{what}.json', 'w'), separators=(',', ':'))
