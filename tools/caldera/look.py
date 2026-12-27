#!/usr/bin/env python3
"""Draws Caldera's smoke and particles and computes its sounds (plugins/caldera/assets/):

    python3 tools/caldera/look.py

Needs numpy, Pillow and ffmpeg.
"""
import json, os, random, subprocess
import numpy as np
from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/caldera/assets')
RATE = 32000


def save(name, a):
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8), 'RGBA').save(os.path.join(OUT, name + '.png'))


def smoke():
    """What the smoke is built of (`src/smoke.rs`), in the way of the smoke over the Hearth (tools/saga/gen.py): lumps of
    dark blocks, the crumbs they burst into, and the embers in them."""
    r = random.Random('caldera smoke')
    os.makedirs(os.path.join(OUT, 'smoke'), exist_ok=True)
    for name, light in (('soot', 24), ('dark', 42), ('ash', 66), ('pale', 128), ('white', 158)):
        im = Image.new('RGBA', (16, 16))
        for x in range(16):
            for y in range(16):
                v = light + r.choice((-7, -4, -2, 0, 0, 2, 4, 9)) + (6 if r.random() < .06 else 0)
                im.putpixel((x, y), (v + 1, v, v, 255))
        im.save(os.path.join(OUT, 'smoke', name + '.png'))
    for name, colours in (('ember', ((255, 122, 24), (255, 150, 40), (246, 96, 16))), ('spark', ((255, 206, 92), (255, 188, 64), (255, 226, 140)))):
        im = Image.new('RGBA', (16, 16))
        for x in range(0, 16, 4):
            for y in range(0, 16, 4):
                im.paste(r.choice(colours) + (255,), (x, y, x + 4, y + 4))
        im.save(os.path.join(OUT, 'smoke', name + '.png'))
    faces = lambda pick='#side': {f: {'uv': [0, 0, 16, 16], 'texture': pick} for f in ('north', 'south', 'east', 'west', 'up', 'down')}

    def write(name, boxes):
        # (How far from its entity Bedrock is to look for it, before it leaves it out.)
        json.dump({'flint:reach': 512, 'elements': [{'from': lo, 'to': hi, 'faces': faces(pick)} for lo, hi, pick in boxes]}, open(os.path.join(OUT, 'smoke', name + '.json'), 'w'))

    # Blocks with some air between them; no two sides in one place, or they would flicker.
    every = [(x, y, z) for x in range(-1, 2) for y in range(-1, 2) for z in range(-1, 2)]
    for shape, n, wide in (('small', 4, 2), ('lump', 12, 2)):
        for i, k in enumerate('abcd'):
            boxes = []
            for j, c in enumerate(r.sample([c for c in every if sum(map(abs, c)) <= wide], n)):
                w = r.choice((16, 16, 15, 14, 12, 10)) - i * .25 - j * .06
                lo = [max(-16, min(32 - w, v * 16 + (16 - w) * r.random())) for v in c]
                boxes.append(([round(v, 2) for v in lo], [round(v + w, 2) for v in lo], r.choice(('#side', '#side', '#light'))))
            write(f'{shape}_{k}', boxes)
    for k in 'ab':
        boxes = []
        for i in range(10):
            w, m = r.choice((3, 4, 5, 7)), [r.randint(-15, 24) for _ in range(3)]
            boxes.append((m, [v + w for v in m], '#side'))
        write(f'crumbs_{k}', boxes)
    # Embers sit on the outside of a lump, half in it.
    for k in 'abc':
        boxes = []
        for i in range(8):
            w, m = r.choice((5, 6, 7, 9)), [r.randint(-12, 22) for _ in range(3)]
            m[r.randrange(3)] = r.choice((-15, 28 - w // 2))
            boxes.append((m, [min(32, v + w) for v in m], '#light' if i % 3 == 0 else '#side'))
        write(f'embers_{k}', boxes)
    thrown(write)


def thrown(write):
    """What flies out of the crater (`src/flung.rs`): clots of lava, and a great rock with what glows in it."""
    r = random.Random('caldera thrown')
    im = Image.new('RGBA', (16, 16))
    for x in range(16):
        for y in range(16):
            v = 84 + r.choice((-16, -10, -5, 0, 0, 5, 11, 20))
            im.putpixel((x, y), (v + 4, v - 4, v - 8, 255))
    for _ in range(3):
        x, y = r.randrange(16), r.randrange(16)
        for _ in range(9):
            im.putpixel((x % 16, y % 16), (24, 20, 22, 255))
            x, y = x + r.choice((0, 1, 1)), y + r.choice((-1, 0, 1))
    im.save(os.path.join(OUT, 'smoke', 'rock.png'))
    near = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
    for k in 'abc':
        boxes = [([1, 1, 1], [15, 15, 15], '#light')]
        for i, d in enumerate(r.sample(near, 4)):
            w = 12 - 2 * i - .3
            lo = [round(8 - w / 2 + v * (6 + w / 2) + r.uniform(-2, 2), 2) for v in d]
            boxes.append((lo, [round(v + w, 2) for v in lo], '#side'))
        write(f'clot_{k}', boxes)
    # Four blocks each way without the corners, round a core. Each a bit larger or smaller than the next.
    boxes, i = [([-10, -10, -10], [26, 26, 26], '#side')], 0
    for x in range(4):
        for y in range(4):
            for z in range(4):
                ends = sum(v in (0, 3) for v in (x, y, z))
                if ends == 0 or ends == 3 or ends == 2 and r.random() < .35:
                    continue
                i += 1
                off = i % 7 * .16
                lo = [-16 + 12 * v + off for v in (x, y, z)]
                boxes.append(([round(v, 2) for v in lo], [round(v + 12 - 2 * off, 2) for v in lo], r.choice(('#side', '#side', '#side', '#light'))))
    write('great_boulder', boxes)
    boxes = []
    for i in range(26):
        w, m = r.choice((4, 5, 6, 8)), [r.randint(-9, 18) for _ in range(3)]
        m[i % 3] = r.choice((-15.5, 31.5 - w))
        boxes.append((m, [v + w for v in m], '#light' if i % 3 == 0 else '#side'))
    write('great_glow', boxes)


def ember(n=8):
    y, x = np.mgrid[0:n, 0:n] + .5 - n / 2
    d = np.maximum(np.abs(x), np.abs(y)) + .5 * np.minimum(np.abs(x), np.abs(y))
    col = np.where(d[..., None] < 1.6, (255, 244, 170), np.where(d[..., None] < 2.8, (255, 176, 40), (232, 84, 16)))
    save('ember', np.dstack([col, np.where(d < 4.2, 255, 0)]))


def flake(n=8):
    a = np.zeros((n, n, 4))
    for y, x, v in ((3, 3, 150), (3, 4, 130), (4, 3, 120), (4, 4, 105), (2, 4, 140), (5, 3, 95)):
        a[y, x] = (v, v, v, 255)
    save('flake', a)


# ---------------------------------------------------------------- sounds
def low(x, hz, order=2):
    """Takes away what is higher than that."""
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    return np.fft.irfft(np.fft.rfft(x) / (1 + (f / hz) ** (2 * order)), len(x))


def high(x, hz):
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    return np.fft.irfft(np.fft.rfft(x) * (f / hz) ** 2 / (1 + (f / hz) ** 2), len(x))


def write(name, x, loud):
    x = np.tanh(x / np.abs(x).max() * 1.6) * loud
    raw = (x * 32767).astype('<i2').tobytes()
    subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-f', 's16le', '-ar', str(RATE), '-ac', '1', '-i', '-', '-c:a', 'libvorbis', '-q:a', '3', '-map_metadata', '-1', '-fflags', '+bitexact', '-flags:a', '+bitexact',
                    os.path.join(OUT, name + '.ogg')], input=raw, check=True)


def slow(r, n, hz):
    """Something that swells and falls."""
    return low(r.normal(size=n), hz, 3) / low(r.normal(size=n), hz, 3).std()


def rumble(seed, seconds):
    r = np.random.default_rng(seed)
    n = int(RATE * seconds)
    t = np.arange(n) / RATE
    deep = high(low(r.normal(size=n), 75), 28)
    grit = high(low(r.normal(size=n), 420), 90)
    x = deep / deep.std() * (1 + .45 * slow(r, n, 1.3)) + .30 * grit / grit.std() * np.clip(slow(r, n, 3.0), 0, None)
    return x * np.clip(np.minimum(t / 1.6, (seconds - t) / 2.4), 0, 1)


def blast(seed, seconds, crack, deep):
    r = np.random.default_rng(seed)
    n = int(RATE * seconds)
    t = np.arange(n) / RATE
    body = high(low(r.normal(size=n), deep), 24)
    snap = low(r.normal(size=n), 2600, 1)
    x = body / body.std() * (np.exp(-t * 1.5) + .35 * np.exp(-t * .55)) + crack * snap / snap.std() * np.exp(-t * 9)
    # It comes back from the hills.
    for back, much in ((.42, .35), (.95, .22), (1.7, .12)):
        k = int(back * RATE)
        x[k:] += much * low(x, 300)[:-k]
    return x * np.clip(t / .004, 0, 1) * np.clip((seconds - t) / .8, 0, 1)


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    smoke(), ember(), flake()
    write('rumble1', rumble(1, 9), .8)
    write('rumble2', rumble(2, 8), .8)
    write('eruption', blast(3, 8, .7, 130), .98)
    write('rock1', blast(4, 3.2, 1.0, 190), .9)
    write('rock2', blast(5, 3.0, .8, 160), .9)
    print({f: os.path.getsize(os.path.join(OUT, f)) for f in sorted(os.listdir(OUT))})
