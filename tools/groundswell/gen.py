#!/usr/bin/env python3
"""Draws the water of Groundswell: the pictures and the models in `groundswell/assets/`.

    python3 tools/groundswell/gen.py

The sea is made of blocks of water that rise and sink one by one (`groundswell/src/swell.rs`). A
block is a model of one block, shown 2, 4 or 8 times as large. It comes in shades, from the
troughs up, and with foam for the crests.
"""
import json
import os
import random

from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'groundswell', 'assets')
# As the game colours its water in these seas.
SEAS = {'mild': (0x3F, 0x76, 0xE4), 'warm': (0x45, 0xBD, 0xF0), 'cold': (0x3D, 0x57, 0xD6)}
# From the troughs up: how light, and which share of it is foam.
SHADES = [(.80, 0), (.88, 0), (.96, 0), (1.04, 0), (1.10, .12), (1.14, .3), (1.16, .5)]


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


def picture(tint, light, foam, side=False):
    """A block of water: patches of light, a pale rim so that one sees each block, and foam."""
    n = 32
    rng = random.Random('groundswell')
    coarse, fine, froth = noise(rng, n, 5), noise(rng, n, 16), noise(rng, n, 8)
    im = Image.new('RGBA', (n, n))
    for y in range(n):
        for x in range(n):
            px, py = x // 2, y // 2
            w = .5 * coarse(px * 2, py * 2) + .5 * fine(px * 2, py * 2)
            g = (.64 + .16 * round(w * 5) / 5) * light * (1.25 if side else 1)
            if px in (0, 15) or py in (0, 15):
                g *= 1.10 if not side or py == 0 else .94
            c = [min(255, int(t * g)) for t in tint]
            f = .6 * froth(px * 2, py * 2) + .4 * fine(py * 2, px * 2)
            # Foam runs down the sides from the top.
            if foam and f > 1.0 - .75 * foam + (.028 * py if side else 0):
                c = ([150, 205, 240] if side else [226, 240, 248]) if f > 1.12 - .75 * foam else [min(255, int(t * .4 + 145)) for t in c]
            im.putpixel((x, y), (*c, 255))
    return im


def main():
    os.makedirs(f'{ROOT}/water', exist_ok=True)
    for sea, tint in SEAS.items():
        for k, (light, foam) in enumerate(SHADES):
            picture(tint, light, foam).save(f'{ROOT}/water/{sea}{k}.png')
            picture(tint, light, foam, True).save(f'{ROOT}/water/{sea}{k}s.png')
        # Near the shore, where one sees the ground: thin.
        thin = picture(tint, 1, 0)
        thin.putalpha(185)
        thin.save(f'{ROOT}/water/{sea}{len(SHADES)}.png')
    # The top is in the middle of the model, where its place is.
    whole = [0, 0, 16, 16]
    sides = {way: {'uv': whole, 'texture': '#side'} for way in ('north', 'south', 'west', 'east')}
    up = {'up': {'uv': whole, 'texture': '#top'}}
    json.dump({'elements': [{'from': [0, -8, 0], 'to': [16, 8, 16], 'faces': up | sides}]}, open(f'{ROOT}/block.json', 'w'))
    json.dump({'elements': [{'from': [0, 7.9, 0], 'to': [16, 8, 16], 'faces': up}]}, open(f'{ROOT}/thin.json', 'w'))


if __name__ == '__main__':
    main()
