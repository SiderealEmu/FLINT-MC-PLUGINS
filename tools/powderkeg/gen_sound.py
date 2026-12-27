#!/usr/bin/env python3
"""Makes the sounds of the Powderkeg plugin out of noise: shots, reloading, fuses. Needs numpy and ffmpeg.

    python3 tools/powderkeg/gen_sound.py
"""
import subprocess
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parents[2] / "plugins/powderkeg/assets/sounds"
RATE = 32000


def band(x, lo=0, hi=1e9, order=2):
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    keep = 1 / (1 + (f / hi) ** (2 * order))
    if lo:
        keep = keep * (1 - 1 / (1 + (f / lo) ** (2 * order)))
    return np.fft.irfft(np.fft.rfft(x) * keep, len(x))


def write(name, x, loud=0.9):
    fade = min(len(x), int(RATE * 0.03))
    x = x.copy()
    x[-fade:] *= np.linspace(1, 0, fade)
    x = (x / np.abs(x).max() * loud * 32767).astype("<i2")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-c:a", "libvorbis", "-q:a", "3",
                    "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", str(OUT / f"{name}.ogg")], input=x.tobytes(), check=True)


def shot(seed, seconds, crack, deep, tail, thump):
    """A blast: `crack` is how high its snap reaches, `deep` where its body sits, `tail` how long it rolls."""
    r = np.random.default_rng(seed)
    n = int(RATE * seconds)
    t = np.arange(n) / RATE
    noise = r.standard_normal(n)
    snap = band(noise, 700, crack) * np.exp(-t / 0.018) * 2.2
    body = band(r.standard_normal(n), 40, deep * 5) * np.exp(-t / (tail * 0.22))
    drop = np.sin(2 * np.pi * np.cumsum(deep * (0.55 + 0.9 * np.exp(-t / 0.05))) / RATE) * np.exp(-t / (tail * 0.25)) * thump
    roll = band(r.standard_normal(n), 30, deep * 3) * np.exp(-t / tail) * (1 - np.exp(-t / 0.08)) * 0.55
    x = snap / np.abs(snap).max() + body / np.abs(body).max() * 1.1 + drop + roll / np.abs(roll).max() * 0.45
    for back, much in ((0.11, 0.22), (0.23, 0.13), (0.41, 0.08)):
        k = int(back * RATE)
        if k < n:
            x[k:] += band(x[: n - k], 0, 1200) * much
    return np.tanh(x * 1.6)


def click(seed, hz, long=0.03):
    r = np.random.default_rng(seed)
    n = int(RATE * 0.12)
    t = np.arange(n) / RATE
    x = band(r.standard_normal(n), 900, 7000) * np.exp(-t / 0.004)
    for k in (1, 1.52, 2.31):
        x += np.sin(2 * np.pi * hz * k * t) * np.exp(-t / long) * 0.5 / k
    return x


def put(x, at, y):
    k = int(at * RATE)
    m = min(len(y), len(x) - k)
    x[k : k + m] += y[:m]


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for i in (1, 2):
        write(f"pistol{i}", shot(10 + i, 0.9, 9000, 150, 0.25, 0.5))
        write(f"musket{i}", shot(20 + i, 1.3, 7500, 105, 0.42, 0.8))
        write(f"blunderbuss{i}", shot(30 + i, 1.4, 5200, 80, 0.5, 1.0))
        write(f"cannon{i}", shot(40 + i, 2.8, 3600, 46, 1.1, 1.5))
    write("mortar", shot(50, 2.0, 1500, 62, 0.6, 2.0))
    write("swivel", shot(51, 1.8, 5000, 70, 0.7, 1.1))

    r = np.random.default_rng(60)
    n = int(RATE * 1.5)
    t = np.arange(n) / RATE
    write("rocket", band(r.standard_normal(n), 300, 3800) * np.minimum(t / 0.05, 1) * np.exp(-t / 0.5) * (1 + 0.3 * np.sin(2 * np.pi * 23 * t)), 0.8)

    n = int(RATE * 1.0)
    t = np.arange(n) / RATE
    hiss = band(r.standard_normal(n), 2600, 11000) * 0.35
    for at in r.uniform(0, 0.95, 40):
        put(hiss, at, band(r.standard_normal(400), 1500, 9000) * np.exp(-np.arange(400) / 60) * r.uniform(0.6, 1.8))
    write("fuse", hiss * np.minimum(t / 0.05, 1), 0.5)

    write("cock", np.concatenate([click(70, 1500), click(71, 1050, 0.05)]), 0.6)
    write("dry", click(72, 1900, 0.02), 0.6)

    # The ramrod: down the barrel, twice, and a knock at the bottom of each.
    n = int(RATE * 0.8)
    x = np.zeros(n)
    for at in (0.0, 0.4):
        m = int(RATE * 0.26)
        u = np.arange(m) / m
        put(x, at, band(r.standard_normal(m), 1400, 5200) * np.sin(np.pi * u) ** 2 * 0.6)
        put(x, at + 0.25, click(73, 520, 0.03))
    write("ram", x, 0.55)

    # Powder and a ball going in; and something heavy going into a cannon.
    n = int(RATE * 0.35)
    t = np.arange(n) / RATE
    x = band(r.standard_normal(n), 2500, 9000) * np.exp(-((t - 0.12) / 0.06) ** 2) * 0.5
    put(x, 0.22, click(74, 900, 0.02))
    write("load", x, 0.5)
    n = int(RATE * 0.6)
    t = np.arange(n) / RATE
    x = band(r.standard_normal(n), 120, 700) * np.exp(-((t - 0.15) / 0.1) ** 2) * 1.2
    put(x, 0.3, click(75, 210, 0.07) * 2)
    write("load_big", x, 0.8)

    # A ball going past, and one that hits.
    n = int(RATE * 0.3)
    t = np.arange(n) / RATE
    write("whizz", band(np.sin(2 * np.pi * np.cumsum(2600 - 5200 * t) / RATE) * 0.4 + r.standard_normal(n), 1200, 4200) * np.exp(-((t - 0.1) / 0.05) ** 2), 0.5)
    n = int(RATE * 0.25)
    t = np.arange(n) / RATE
    write("hit", band(r.standard_normal(n), 250, 3500) * np.exp(-t / 0.025), 0.6)
    n = int(RATE * 0.9)
    t = np.arange(n) / RATE
    write("crash", np.tanh(band(r.standard_normal(n), 60, 1500) * np.exp(-t / 0.16) * 3 + np.sin(2 * np.pi * 70 * t) * np.exp(-t / 0.12)), 0.9)


if __name__ == "__main__":
    main()
