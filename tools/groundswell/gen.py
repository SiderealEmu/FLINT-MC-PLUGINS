#!/usr/bin/env python3
"""Draws the water of Groundswell: the pictures and the models in `groundswell/assets/`.

    python3 tools/groundswell/gen.py

The sea is made of flat square tiles that the plugin moves and tilts, so that they join into one
rolling skin (`groundswell/src/swell.rs`). A tile is a model of one block, shown 8 or 16 times as
large. It comes in shades, from the troughs up, and with foam for the crests.
"""
import json
import os
import random

from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'groundswell', 'assets')
# As the game colours its water in these seas.
SEAS = {'mild': (0x3F, 0x76, 0xE4), 'warm': (0x45, 0xBD, 0xF0), 'cold': (0x3D, 0x57, 0xD6)}
CLEAR = 244
# From the troughs up: how light, and which share of it is foam.
SHADES = [(.90, 0), (.93, 0), (.96, 0), (.99, 0), (1.02, 0), (1.05, .10), (1.07, .16), (1.09, .22), (1.11, .28), (1.13, .34)]
# Near the shore, where one sees the ground, the last one: thinner, and without a hem.
SHALLOW = (1, 0)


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


def picture(seed, tint, light, foam):
    """Water as the game draws it, 8 blocks along each side; `foam` is the share that is white."""
    n = 128
    rng = random.Random(seed)
    coarse, fine, froth, specks = noise(rng, n, 18), noise(rng, n, 64), noise(rng, n, 10), noise(rng, n, 64)
    im = Image.new('RGBA', (n, n))
    for y in range(n):
        for x in range(n):
            w = .5 * coarse(x, y) + .5 * fine(x, y)
            # Short lines of light where the patches meet.
            line = abs(w - .5) < .035 and fine((x + 7) % n, (y + 3) % n) > .5
            g = (.66 + .07 * round(w * 5) / 5 + .10 * line) * light
            c, a = [min(255, int(t * g)) for t in tint], CLEAR
            # Drawn out along the crests.
            f = .55 * froth(x * 2 % n, y) + .45 * specks(x, y // 2)
            if foam and f > 1 - foam:
                c, a = [232, 243, 250] if f > 1.05 - foam else [min(255, int(t * .45 + 130)) for t in c], 248
            im.putpixel((x, y), (*c, a))
    return im


def main():
    os.makedirs(f'{ROOT}/water', exist_ok=True)
    for sea, tint in SEAS.items():
        for k, (light, foam) in enumerate(SHADES + [SHALLOW]):
            shallow = k == len(SHADES)
            whole = picture('groundswell', tint, light, foam)
            if shallow:
                whole.putalpha(185)
            # The game takes pictures of up to 64 by 64: one for each quarter of the tile.
            for q in range(4):
                x, y = q % 2 * 64, q // 2 * 64
                whole.crop((x, y, x + 64, y + 64)).save(f'{ROOT}/water/{sea}{k}{"abcd"[q]}.png')
            # The hem, which shows where a neighbour lies a little lower.
            c = tuple(min(255, int(t * .66 * light)) for t in tint)
            Image.new('RGBA', (8, 8), (*c, 0 if shallow else CLEAR)).save(f'{ROOT}/water/{sea}{k}e.png')
    # Its place is the middle of the model, about which it tilts.
    plates = []
    for q, name in enumerate('abcd'):
        x, z = q % 2 * 8, q // 2 * 8
        plates.append({'from': [x, 7.98, z], 'to': [x + 8, 8, z + 8], 'faces': {'up': {'uv': [0, 0, 16, 16], 'texture': '#' + name}}})
    # A hem all round slopes down under the neighbours: a steeper one would be drawn dark.
    up = {'up': {'uv': [0, 0, 16, 16], 'texture': '#e'}}
    for box, axis, angle, at in [
        ([16, 0, 17.9, 16], 'z', -22.5, [16, 8, 8]),
        ([-1.9, 0, 0, 16], 'z', 22.5, [0, 8, 8]),
        ([0, 16, 16, 17.9], 'x', 22.5, [8, 8, 16]),
        ([0, -1.9, 16, 0], 'x', -22.5, [8, 8, 0]),
    ]:
        x, z, x2, z2 = box
        plates.append({'from': [x, 7.98, z], 'to': [x2, 8, z2], 'rotation': {'origin': at, 'axis': axis, 'angle': angle}, 'faces': up})
    json.dump({'elements': plates}, open(f'{ROOT}/tile.json', 'w'))


if __name__ == '__main__':
    main()
