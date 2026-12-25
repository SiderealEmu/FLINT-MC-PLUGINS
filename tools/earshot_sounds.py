#!/usr/bin/env python3
"""Makes the recordings of Earshot's listening tests: for each sound the plain one, two muffled ones
(through a thin and a thick wall) and what a small room and a cave give back of it.

    python3 tools/earshot_sounds.py [out folder, default earshot/recordings]

They are made from the game's own sounds, which it fetches from Mojang, so they stay out of the
repository (see .gitignore) and out of releases. Needs numpy and ffmpeg.
"""

import hashlib
import json
import os
import subprocess
import sys
import urllib.request

import numpy as np

RATE = 44100
# Name here, and the recording at Mojang.
SOUNDS = {"anvil": "random/anvil_land", "groan": "mob/zombie/say1", "door": "random/door_open", "step": "step/stone1"}
# How loud the game plays each (Bedrock's sound_definitions.json); steps are raised to be heard at all.
LOUD = {"anvil": 0.6, "groan": 1.0, "door": 0.6, "step": 0.6}
# Cut-off in Hz: a door or planks, and stone.
MUFFLED = {"dull": 1100, "deep": 380}
# Seconds until it is 60 dB quieter, when the first echo comes, and how loud it is as a whole.
ROOMS = {"room": (0.55, 0.008, 0.5), "cave": (2.6, 0.045, 0.75)}


def fetch(url):
    return urllib.request.urlopen(url, timeout=60).read()


def assets():
    m = json.loads(fetch("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"))
    v = json.loads(fetch(next(x["url"] for x in m["versions"] if x["id"] == m["latest"]["release"])))
    return json.loads(fetch(v["assetIndex"]["url"]))["objects"]


def decode(ogg):
    p = subprocess.run(["ffmpeg", "-v", "error", "-i", "-", "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"], input=ogg, capture_output=True, check=True)
    return np.frombuffer(p.stdout, np.float32).astype(np.float64)


def encode(path, sound):
    data = np.clip(sound, -1, 1).astype(np.float32).tobytes()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-i", "-", "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "3", path], input=data, check=True)


def low(sound, hz, order=2):
    """Takes away what is above `hz`, without moving the rest in time."""
    n = len(sound) + RATE // 10
    f = np.fft.rfftfreq(n, 1 / RATE)
    return np.fft.irfft(np.fft.rfft(sound, n) / np.sqrt(1 + (f / hz) ** (2 * order)), n)[: len(sound)]


def given_back(seconds, first, seed):
    """What a room answers a clap with: noise that dies away, its high parts sooner."""
    rng = np.random.default_rng(seed)
    n = int(RATE * seconds * 1.1)
    t = np.arange(n) / RATE
    out = np.zeros(n)
    for hz, lasts in [(500, 1.0), (2000, 0.7), (6000, 0.35)]:
        out += low(rng.standard_normal(n), hz) * 10 ** (-3 * t / (seconds * lasts)) / np.sqrt(hz)
    # It swells for a moment, and a few echoes stand out of it.
    out *= np.minimum(1, t / (first * 2))
    loudest = np.abs(out).max()
    for i in range(6):
        out[int(RATE * first * (1 + i * 0.8 + rng.random() * 0.5))] += loudest * 2.5 * 0.7**i * rng.choice([-1, 1])
    return np.concatenate([np.zeros(int(RATE * first)), out])


def convolve(a, b):
    n = len(a) + len(b)
    return np.fft.irfft(np.fft.rfft(a, n) * np.fft.rfft(b, n), n)


def loudness(s):
    """That of its loudest 50 ms."""
    w = RATE // 20
    return np.sqrt(np.convolve(s**2, np.ones(w) / w).max())


def fade_out(s):
    """Ends where it can't be heard any more, softly."""
    level = np.abs(s)
    end = min(len(s), int(np.nonzero(level > level.max() * 0.002)[0].max()) + RATE // 50)
    s, k = s[:end].copy(), min(RATE // 50, end)
    s[-k:] *= np.linspace(1, 0, k)
    return s


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../earshot/recordings")
    os.makedirs(out, exist_ok=True)
    index = assets()
    for name, path in SOUNDS.items():
        sha = index[f"minecraft/sounds/{path}.ogg"]["hash"]
        ogg = fetch(f"https://resources.download.minecraft.net/{sha[:2]}/{sha}")
        assert hashlib.sha1(ogg).hexdigest() == sha, path
        plain = decode(ogg)
        plain *= LOUD[name] * 0.9 / np.abs(plain).max()
        made = {"plain": plain}
        for kind, hz in MUFFLED.items():
            made[kind] = low(plain, hz)
        for kind, (seconds, first, level) in ROOMS.items():
            # One for each ear, unlike each other, so that it is heard all around.
            for side, seed in [("left", 1), ("right", 2)]:
                back = convolve(plain, given_back(seconds, first, seed))
                made[f"{kind}_{side}"] = back * level * loudness(plain) / loudness(back)
        for kind, s in made.items():
            peak = np.abs(s).max()
            if peak > 0.98:
                s = s * 0.98 / peak
            file = os.path.join(out, f"{name}_{kind}.ogg")
            s = fade_out(s)
            encode(file, s)
            print(f"{name}_{kind}: {len(s) / RATE:.2f} s, {os.path.getsize(file)} bytes, {20 * np.log10(loudness(s)):.1f} dB")


if __name__ == "__main__":
    main()
