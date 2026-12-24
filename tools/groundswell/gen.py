#!/usr/bin/env python3
"""Draws the waves of Groundswell: the shapes and pictures in `groundswell/assets/`, and
`groundswell/assets/shapes.txt`, from which the plugin knows how high each of them is where.

    python3 tools/groundswell/gen.py

A piece of a wave is 12 blocks wide and up to 12 deep, made of columns of one block, half a block
to a step. It runs toward +x. The game draws models of 3 blocks at most, so these are drawn at a
quarter of their size and shown four times as large. A wave is one piece (`one`), or a `left` and
a `right` end with any number of `mid` between them.
"""
import json
import math
import os
import random

from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'groundswell', 'assets')
WIDE = 12
# For each rank: blocks high, blocks deep.
RANKS = [(.5, 3.5), (1, 5), (2, 7.5), (3, 10), (4, 12)]
PIECES = ('one', 'left', 'mid', 'right')
# From the foot of a wave to its crest.
SEAS = {
    'mild': [(40, 74, 150), (50, 92, 178), (66, 114, 202), (94, 146, 222)],
    'warm': [(30, 106, 142), (38, 130, 164), (54, 156, 186), (86, 174, 198)],
    'cold': [(42, 52, 124), (52, 66, 148), (68, 86, 170), (98, 118, 192)],
}
FOAM = (236, 244, 250)
# Its sides: the game darkens those, and white would turn a dirty grey.
SPILL = (172, 208, 255)


def picture(rng, colour, streaks, light=None):
    """Water of blocks: streaks of lighter and darker pixels, two to a dot as on the game's own."""
    im = Image.new('RGBA', (16, 16))
    for y in range(16):
        for x in range(16):
            v = rng.choice((-5, -2, 0, 0, 2, 5))
            im.putpixel((x, y), tuple(max(0, min(255, c + v)) for c in colour) + (255,))
    for _ in range(streaks):
        x, y, n = rng.randrange(16), rng.randrange(16), rng.randint(2, 6)
        for k in range(n):
            im.putpixel(((x + k) % 16, y), light + (255,))
    return im


def foam(rng, colour, dots):
    im = picture(rng, colour, 0)
    for _ in range(9):
        x, y = rng.randrange(16), rng.randrange(16)
        for dx, dy in ((0, 0), (1, 0), (0, 1), (1, 1)):
            im.putpixel(((x + dx) % 16, (y + dy) % 16), dots + (255,))
    return im


def heights(rng, high, deep, piece):
    """Half blocks for each column, [across][along]."""
    out = []
    lean = [rng.uniform(-.6, .6) for _ in range(3)]
    for v in range(WIDE):
        t = (v + .5) / WIDE
        ends = 1.0
        if piece in ('one', 'left'):
            ends = min(ends, math.sin(min(1, t / .5) * math.pi / 2) ** .8)
        if piece in ('one', 'right'):
            ends = min(ends, math.sin(min(1, (1 - t) / .5) * math.pi / 2) ** .8)
        # The crest winds a little, but meets that of the next piece.
        wind = math.sin(t * math.pi) * lean[0] * 2 + math.sin(t * math.tau) * lean[1]
        row = []
        for u in range(WIDE):
            x = (u + .5 - WIDE / 2 - .1 * deep - wind) / (deep / 2 * (.55 + .45 * ends))
            # Steeper in front than behind.
            x *= 1.7 if x > 0 else .8
            h = high * ends * max(0, math.cos(min(1, abs(x)) * math.pi / 2)) ** 1.2
            row.append(max(0, round(h * 2 + rng.uniform(-.3, .3) * (h > .4))))
        out.append(row)
    return out


def model(rng, rows, high, rank):
    """The columns that are there, with only the sides that show."""
    boxes = []
    most = max(max(r) for r in rows)
    at = lambda v, u: rows[v][u] if 0 <= v < WIDE and 0 <= u < WIDE else 0
    for v in range(WIDE):
        crest = max(range(WIDE), key=lambda u: (rows[v][u], u))
        # Here and there it runs down the front.
        streak = rng.random() < .13
        # The foam of a high one hangs over in front.
        h = rows[v][crest]
        if rank >= 2 and h >= most - 1 and crest + 1 < WIDE and at(v, crest + 1) < h - 1 and rng.random() < .6:
            x, z, top = (crest + 1) * 4 - 16, v * 4 - 16, -16 + 2 * h + 2
            over = {f: {'uv': [0, 0, 16, 16], 'texture': '#foam' if f == 'up' else '#spill'} for f in ('up', 'down', 'east', 'north', 'south')}
            boxes.append({'from': [x, top - 2, z], 'to': [x + 4, top, z + 4], 'faces': over})
        for u in range(WIDE):
            h = rows[v][u]
            if not h:
                continue
            tall = h / 2
            front = u >= crest
            white = h == max(rows[v]) and h >= most - 1 and rng.random() < (.85 if rank >= 2 else .4) or front and rank >= 2 and h >= most - 2 and streak or front and at(v, u + 1) == 0 and rng.random() < .18
            shade = min(3, int(tall / max(high, 1) * 3.99)) if high > 1 else 2 + (tall >= high)
            key = '#foam' if white else f'#s{shade}'
            side = f'#s{max(0, shade - 1)}'
            x, z, top = u * 4 - 16, v * 4 - 16, -16 + 2 * h + 2
            faces = {'up': {'uv': [0, 0, 16, 16], 'texture': key}}
            for face, (dv, du) in {'east': (0, 1), 'west': (0, -1), 'south': (1, 0), 'north': (-1, 0)}.items():
                n = at(v + dv, u + du)
                edge = not (0 <= v + dv < WIDE)
                if n < h or edge:
                    spill = white and face == 'east' and streak
                    faces[face] = {'uv': [0, 0, 16, 16], 'texture': '#spill' if spill else side}
            boxes.append({'from': [x, -16, z], 'to': [x + 4, top, z + 4], 'faces': faces})
    return {'elements': boxes}


def spray(rng):
    boxes = []
    for i in range(16):
        w = rng.choice((1, 1, 2, 2, 3))
        x, y, z = rng.uniform(-6, 10), rng.uniform(-14, 6), rng.uniform(-15, 28)
        full = {f: {'uv': [0, 0, 16, 16], 'texture': '#foam' if f == 'up' else '#spill'} for f in ('north', 'south', 'east', 'west', 'up', 'down')}
        lo = [round(c * 2) / 2 for c in (x, y, z)]
        boxes.append({'from': lo, 'to': [c + w for c in lo], 'faces': full})
    return {'elements': boxes}


def main():
    for d in ('waves', 'water'):
        os.makedirs(f'{ROOT}/{d}', exist_ok=True)
    rng = random.Random('groundswell')
    foam(rng, FOAM, (198, 220, 240)).save(f'{ROOT}/water/foam.png')
    foam(rng, SPILL, (136, 180, 240)).save(f'{ROOT}/water/spill.png')
    for sea, colours in SEAS.items():
        for i, c in enumerate(colours):
            light = tuple(min(255, k + 26) for k in c)
            picture(rng, c, 7 + i * 2, light).save(f'{ROOT}/water/{sea}{i}.png')
    lines = []
    for rank, (high, deep) in enumerate(RANKS):
        for piece in PIECES:
            rows = heights(rng, high, deep, piece)
            json.dump(model(rng, rows, high, rank), open(f'{ROOT}/waves/{rank}_{piece}.json', 'w'), separators=(',', ':'))
            lines.append(f'{rank} {piece} ' + ' '.join(''.join(map(str, r)) for r in rows))
    for k in 'ab':
        json.dump(spray(rng), open(f'{ROOT}/waves/spray_{k}.json', 'w'), separators=(',', ':'))
    open(f'{ROOT}/shapes.txt', 'w').write('\n'.join(lines) + '\n')
    print('\n'.join(lines))


if __name__ == '__main__':
    main()
