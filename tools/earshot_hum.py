#!/usr/bin/env python3
"""Makes Earshot's own recordings (plugins/earshot/assets/*.ogg): what a cave leaves ringing after a knock, and
the rumble that follows a blast. Both are made of noise alone, by the numbers below.

    tools/earshot_hum.py        needs numpy and ffmpeg

Each comes twice, for the left and for the right, which differ as two sides of a cave do.
"""

import os
import subprocess

import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "earshot", "assets")
RATE = 22050


def noise(rng, seconds, low, high):
    """Noise between two pitches (Hz), softer the higher it is."""
    n = int(RATE * seconds)
    f = np.fft.rfftfreq(n, 1 / RATE)
    shape = 1 / np.sqrt(np.maximum(f, 20)) / np.sqrt(1 + (low / np.maximum(f, 1)) ** 6) / np.sqrt(1 + (f / high) ** 4)
    return np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) * shape, n)


def dying(n, begins, rings):
    """Swells for `begins` seconds and is a thousandth as loud after `rings` more."""
    t = np.arange(n) / RATE
    return np.minimum(t / begins, 1) * 10 ** (-3 * np.maximum(t - begins, 0) / rings)


def hum(rng):
    # High pitches die away first.
    parts = [(150, 500, 2.4), (500, 1400, 1.7), (1400, 3500, 1.0)]
    n = int(RATE * 2.2)
    return sum(noise(rng, 2.2, low, high) * dying(n, 0.03, rings) for low, high, rings in parts)


def rumble(rng):
    n = int(RATE * 3.5)
    slow = 1 + 0.5 * np.interp(np.arange(n) / RATE, np.arange(0, 4, 0.12), rng.uniform(-1, 1, 34))
    return (noise(rng, 3.5, 35, 160) + 0.5 * noise(rng, 3.5, 160, 400) * dying(n, 0.05, 1.8)) * dying(n, 0.08, 4.0) * slow


os.makedirs(OUT, exist_ok=True)
for name, make in [("hum", hum), ("rumble", rumble)]:
    for i, side in enumerate(["left", "right"]):
        wave = make(np.random.default_rng(100 + i))
        end = np.minimum(np.arange(len(wave))[::-1] / (RATE * 0.2), 1)
        wave = wave * end / np.abs(wave).max() * 0.9
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "1", f"{OUT}/{name}_{side}.ogg"], input=(wave * 32767).astype("<i2").tobytes(), check=True)
        print(name, side, os.path.getsize(f"{OUT}/{name}_{side}.ogg"), "bytes")
