#!/usr/bin/env python3
"""Draws the sea of Groundswell: the shapes and pictures in `groundswell/assets/`, and
`groundswell/assets/shapes.txt`, from which the plugin knows how high it is where.

    python3 tools/groundswell/gen.py

The sea is one skin of water that goes on without an end: 3 by 3 tiles that join on every side
make a square, and the squares join as well. All of it runs toward +x. A tile is a model of 3
blocks (the most the game draws), shown 8 times as large, or more in a storm; measures here are
in blocks at 8 times. It is made of strips of 2 blocks across, each of 8 sloping plates. `edge`
tiles have sides as well, for where the next tile lies lower.
"""
import json
import math
import os
import random

from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'groundswell', 'assets')
WIDE = 24
TILES = 3
ROUND = WIDE * TILES
HIGH = 4.0
# Never quite as low as the still sea.
LOW = .12
STRIP = 2
PLATE = 3
# Model units to a block, and the height of the still sea in the model.
UNIT = 2
FOOT = -8
# As the game colours its water in these seas.
SEAS = {'mild': (0x3F, 0x76, 0xE4), 'warm': (0x45, 0xBD, 0xF0), 'cold': (0x3D, 0x57, 0xD6)}
CLEAR = 215
# The swells it is made of: how often each fits along and across, how strong, where it begins.
SWELLS = [(2, 0, 1.0, 0.0), (3, 1, .75, 1.1), (2, -1, .7, 2.6), (3, -2, .45, 4.0), (1, 2, .35, .7), (5, 2, .28, 2.2), (6, -3, .24, 5.1)]


def raw(x, z):
    return sum(a * math.cos(math.tau * (i * x + j * z) / ROUND + p) for i, j, a, p in SWELLS)


GRID = [raw(x / 2, z / 2) for x in range(ROUND * 2) for z in range(ROUND * 2)]
LEAST, MOST = min(GRID), max(GRID)


def height(x, z):
    """Blocks over the still sea."""
    t = max(0, min(1, (raw(x, z) - LEAST) / (MOST - LEAST)))
    # Rather sharp on top and round below, as the sea is.
    return LOW + (HIGH - LOW) * t ** 1.12


def noise(rng, n, cells):
    """Even patches that go on at the other side."""
    g = [[rng.random() for _ in range(cells)] for _ in range(cells)]
    ease = lambda t: t * t * (3 - 2 * t)

    def at(x, y):
        x, y = x * cells / n, y * cells / n
        i, j = int(x), int(y)
        a, b = ease(x - i), ease(y - j)
        p = lambda q, r: g[r % cells][q % cells]
        return (p(i, j) * (1 - a) + p(i + 1, j) * a) * (1 - b) + (p(i, j + 1) * (1 - a) + p(i + 1, j + 1) * a) * b
    return at


def picture(seed, tint, foam, light=1.0):
    """Water as the game draws it, 8 blocks along each side; `foam` is the share that is white."""
    n = 64
    rng = random.Random(seed)
    coarse, fine, froth, specks = noise(rng, n, 9), noise(rng, n, 32), noise(rng, n, 8), noise(rng, n, 32)
    im = Image.new('RGBA', (n, n))
    for y in range(n):
        for x in range(n):
            w = .5 * coarse(x, y) + .5 * fine(x, y)
            # Short lines of light where the patches meet.
            line = abs(w - .5) < .035 and fine(x + 7, y + 3) > .5
            g = (.66 + .07 * round(w * 5) / 5 + .10 * line) * light
            c, a = [min(255, int(t * g)) for t in tint], CLEAR
            # Drawn out along the crests.
            f = .55 * froth(x * 2 % n, y) + .45 * specks(x, y // 2)
            if foam and f > 1 - foam:
                c, a = [232, 243, 250] if f > 1.05 - foam else [min(255, int(t * .45 + 130)) for t in c], 235
            im.putpixel((x, y), (*c, 255 if light > 1.5 else a))
    return im


def model(tx, tz, edge):
    boxes = []
    r3 = lambda x: round(x, 3)
    ox, oz = tx * WIDE, tz * WIDE
    crest = LOW + (HIGH - LOW) * .72

    def key(x, z):
        t = (height(x, z) - LOW) / (HIGH - LOW)
        top = height(x, z) >= max(height(x + d, z) for d in (-3, 3))
        if t > .6 and top or t > .82:
            return '#crest'
        return '#froth' if t > .7 else f'#l{min(4, int(t / .16))}'

    for v in range(0, WIDE, STRIP):
        mid = oz + v + STRIP / 2
        v0 = v % 8 * 2
        for u in range(0, WIDE, PLATE):
            a, b = ox + u, ox + u + PLATE
            ha, hb = height(a, mid), height(b, mid)
            m, h = u + PLATE / 2, (ha + hb) / 2
            lean = math.degrees(math.atan2(hb - ha, PLATE))
            half = math.hypot(PLATE, hb - ha) / 2
            what = key(ox + m, mid)
            # The step down to the next strip is closed by the side of this one.
            drop = {f: max((ha - height(a, mid + d) + hb - height(b, mid + d)) / 2, ha - height(a, mid + d), hb - height(b, mid + d)) for f, d in (('north', -STRIP), ('south', STRIP))}
            thick = max(.02, *drop.values()) + .02
            u0 = u * 2 % 16
            if u0 + PLATE * 2 > 16:
                u0 = 16 - PLATE * 2
            faces = {'up': {'uv': [u0, v0, u0 + PLATE * 2, v0 + STRIP * 2], 'texture': what}}
            for f, d in drop.items():
                if d > .02:
                    faces[f] = {'uv': [u0, v0, u0 + PLATE * 2, r3(v0 + min(STRIP, thick) * 2)], 'texture': '#side' if f == 'south' else '#dark'}
            # The game takes no box larger than its 3 blocks, and a sloping plate is longer than it
            # is wide: near the rim it is turned about another point, which moves it out as well.
            y, long, turn = FOOT + h * UNIT, half * 2 * UNIT, math.radians(lean)
            x0 = max(-16, min(32 - long, (m - half) * UNIT - 16))
            px, py = m * UNIT - 16, y
            shift = px - (x0 + long / 2)
            if abs(turn) > 1e-3:
                # The point that stays: (I - R) p = middle - R (middle before).
                px, py = px - shift / 2, py + shift / 2 / math.tan(turn / 2)
            boxes.append({
                'from': [r3(x0), r3(y - thick * UNIT), v * UNIT - 16],
                'to': [r3(min(32, x0 + long)), r3(y), (v + STRIP) * UNIT - 16],
                'rotation': {'origin': [r3(px), r3(py), 8], 'axis': 'z', 'angle': r3(lean)},
                'faces': faces,
            })
            if edge and v in (0, WIDE - STRIP):
                side, z = ('north', -16) if v == 0 else ('south', 32)
                low = min(ha, hb)
                boxes.append({'from': [u * UNIT - 16, FOOT, min(z, 31.98)], 'to': [(u + PLATE) * UNIT - 16, r3(FOOT + low * UNIT), min(z, 31.98) + .02],
                              'faces': {side: {'uv': [u0, 0, u0 + PLATE * 2, r3(low * 2)], 'texture': '#side' if side == 'south' else '#dark'}}})
        if edge:
            for side, x, u in (('west', -16, 0), ('east', 31.98, WIDE)):
                h = height(ox + u, mid)
                boxes.append({'from': [x, FOOT, v * UNIT - 16], 'to': [x + .02, r3(FOOT + h * UNIT), (v + STRIP) * UNIT - 16],
                              'faces': {side: {'uv': [v0, 0, v0 + STRIP * 2, r3(h * 2)], 'texture': '#end'}}})
    return {'elements': boxes}


def main():
    for d in ('waves', 'water'):
        os.makedirs(f'{ROOT}/{d}', exist_ok=True)
        for f in os.listdir(f'{ROOT}/{d}'):
            os.remove(f'{ROOT}/{d}/{f}')
    for sea, tint in SEAS.items():
        for name, foam, light in (('l0', 0, .82), ('l1', 0, .90), ('l2', 0, .98), ('l3', 0, 1.06), ('l4', 0, 1.14), ('froth', .27, 1.12), ('crest', .38, 1.18)):
            picture('groundswell', tint, foam, light).save(f'{ROOT}/water/{sea}_{name}.png')
        # The game darkens what does not face up, the ends most.
        for name, light in (('side', 1.1), ('dark', 1.42), ('end', 1.72)):
            picture('groundswell', tint, 0, light).save(f'{ROOT}/water/{sea}_{name}.png')
    for tx in range(TILES):
        for tz in range(TILES):
            for edge in (False, True):
                m = model(tx, tz, edge)
                json.dump(m, open(f'{ROOT}/waves/{tx}{tz}{"_edge" if edge else ""}.json', 'w'), separators=(',', ':'))
        print(tx, tz, len(m['elements']), max(abs(e.get('rotation', {}).get('angle', 0)) for e in m['elements']))
    # Hundredths of a block, a row for each block across.
    open(f'{ROOT}/shapes.txt', 'w').write('\n'.join(' '.join(str(round(height(x, z) * 100)) for x in range(ROUND)) for z in range(ROUND)) + '\n')
    hs = sorted(height(x, z) for x in range(ROUND) for z in range(ROUND))
    print('median', hs[len(hs) // 2])


if __name__ == '__main__':
    main()
