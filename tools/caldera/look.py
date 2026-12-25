#!/usr/bin/env python3
"""Draws Caldera's particles and computes its sounds (caldera/assets/):

    python3 tools/caldera/look.py

Needs numpy, Pillow and ffmpeg.
"""
import os, subprocess
import numpy as np
from PIL import Image
from gen import Noise

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../caldera/assets')
RATE = 32000


def save(name, a):
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8), 'RGBA').save(os.path.join(OUT, name + '.png'))


def smoke(n=32):
    """A billow in greys, to be coloured when it is shown: a heap of round lumps, lit from above."""
    r = np.random.default_rng(5)
    y, x = np.mgrid[0:n, 0:n] + .5
    lumps = [(n * .5, n * .52, n * .30)]
    for k in range(9):
        a = k / 9 * 2 * np.pi + r.uniform(-.2, .2)
        lumps.append((n * .5 + np.cos(a) * n * .235, n * .52 + np.sin(a) * n * .235, n * r.uniform(.14, .22)))
    light, high = np.zeros((n, n)), np.full((n, n), -1.0)
    for cx, cy, q in lumps:
        d2 = ((x - cx) ** 2 + (y - cy) ** 2) / q ** 2
        h = np.where(d2 < 1, np.sqrt(np.clip(1 - d2, 0, 1)) * q, -1)
        shade = .74 - .34 * (y - cy) / q
        light = np.where(h > high, shade, light)
        high = np.maximum(high, h)
    noise = Noise(9).more(x * .22, y * .22)
    v = np.round((light + .10 * noise) * 9) / 9
    a = np.where(high >= 0, 235, 0)
    a = np.where((high >= 0) & (high < 2.2), 150, a)
    save('smoke', np.dstack([v * 255] * 3 + [a]))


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
