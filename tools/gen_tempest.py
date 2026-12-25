#!/usr/bin/env python3
"""Draws Tempest's pictures, writes its models and makes its sounds, all into tempest/assets/. Everything
is this project's own: drawn by the lines below, and the sounds are filtered noise. Run it again after
changing something (it needs numpy, Pillow and ffmpeg):

    python3 tools/gen_tempest.py tempest/assets
"""

import json
import math
import os
import random
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw

OUT = sys.argv[1] if len(sys.argv) > 1 else "tempest/assets"
rng = random.Random(11)
noise = np.random.default_rng(11)


def save(img, name):
    img.save(os.path.join(OUT, name + ".png"))


# ----- particles (white or grey: the plugin colours them) -----


def particle(name, rows):
    """Rows of digits: how opaque each pixel is, 0 to 9; capitals A to J are the same but darker."""
    img = Image.new("RGBA", (len(rows[0]), len(rows)))
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            if c == ".":
                continue
            dark = c.isalpha()
            a = (ord(c) - 65 if dark else int(c)) * 28
            v = 190 if dark else 255
            img.putpixel((x, y), (v, v, v, min(255, a + 3)))
    save(img, name)


def particles():
    particle("grain", ["........", "........", "...22...", "..2992..", "..29F2..", "...22...", "........", "........"])
    particle("streak", ["........", "........", "........", "12345543", ".1234432", "........", "........", "........"])
    particle("flake", ["........", "...5....", ".5.9.5..", "..999...", "59999995", "..999...", ".5.9.5..", "...5...."])
    particle("stone", ["........", "..999...", ".99999..", ".9999J..", ".999JJ..", "..JJJ...", "........", "........"])
    particle("leaf", ["......9.", "....999.", "..9999J.", ".999J9..", ".99J99..", ".9J99...", "9.99....", "9......."])
    particle("bit", ["........", ".999....", ".99999..", "..99JJ..", "..9JJJJ.", "...JJJ..", "........", "........"])
    # A clod of dust with a torn rim. It has no half clear pixels: those would cut holes into the funnel behind it.
    n = 16
    r = random.Random(3)
    img = Image.new("RGBA", (n, n))
    for y in range(n):
        for x in range(n):
            d = math.hypot(x - 7.5, y - 7.5) / 8 + 0.14 * math.sin(x * 1.7 + 1) * math.cos(y * 1.4) + 0.5 * (r.random() - 0.5)
            if d < 0.8:
                v = 250 - int(60 * y / n) - r.randrange(26)
                img.putpixel((x, y), (v, v, v, 255))
    save(img, "clod")
    # A puff, soft at its rim.
    n = 16
    img = Image.new("RGBA", (n, n))
    for y in range(n):
        for x in range(n):
            d = math.hypot(x - 7.5, y - 7.5) / 8 + 0.12 * math.sin(x * 1.9) * math.cos(y * 1.3)
            a = max(0.0, 1 - d) ** 0.8
            v = 255 - int(40 * y / n)
            img.putpixel((x, y), (v, v, v, int(190 * a)))
    save(img, "puff")


# ----- blocks -----


def grain(*colours):
    img = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            img.putpixel((x, y), rng.choice(colours) + (255,))
    return img, ImageDraw.Draw(img)


COPPER = ((193, 108, 80), (186, 101, 74), (200, 116, 86))
WOOD = ((104, 72, 42), (98, 67, 39), (111, 78, 46))


def blocks():
    img, d = grain(*COPPER)
    d.rectangle((0, 0, 15, 15), outline=(140, 72, 54))
    d.line((1, 1, 14, 1), fill=(226, 146, 112))
    save(img, "copper")
    img, d = grain((62, 64, 70), (57, 59, 65), (67, 69, 76))
    d.line((0, 0, 0, 15), fill=(92, 95, 103))
    save(img, "iron")
    img, d = grain((172, 52, 44), (165, 48, 41), (180, 58, 49))
    d.line((0, 0, 15, 0), fill=(208, 84, 72))
    save(img, "red")

    def case():
        img, d = grain(*WOOD)
        d.rectangle((0, 0, 15, 15), outline=(66, 43, 24))
        d.line((1, 1, 14, 1), fill=(140, 100, 62))
        return img, d

    img, d = case()
    for x in (4, 8, 12):
        d.line((x, 1, x, 14), fill=(84, 57, 33))
    save(img, "case")
    # The barometer's face: a dial with a needle that goes round from storm to fair.
    for name, turn, mark in (("fair", 50, (236, 190, 66)), ("change", 0, (210, 214, 220)), ("rain", -50, (88, 132, 210)), ("storm", -95, (178, 60, 52))):
        img, d = case()
        d.ellipse((2, 2, 13, 13), fill=(232, 224, 200), outline=(184, 140, 62))
        for t in (-95, -50, 0, 50, 95):
            a = math.radians(t - 90)
            d.point((round(7.5 + 4.6 * math.cos(a)), round(7.5 + 4.6 * math.sin(a))), fill=(110, 96, 76))
        a = math.radians(turn - 90)
        d.line((7.5, 7.5, 7.5 + 4 * math.cos(a), 7.5 + 4 * math.sin(a)), fill=(40, 34, 30))
        d.point((7, 7), fill=(184, 140, 62))
        d.rectangle((6, 11, 9, 12), fill=mark)
        save(img, "dial_" + name)


# ----- models -----


def element(a, b, faces, rotation=None):
    e = {"from": a, "to": b, "faces": faces}
    if rotation:
        e["rotation"] = {"origin": [8, 8, 8], "axis": "y", "angle": rotation}
    return e


def model(name, elements):
    with open(os.path.join(OUT, name + ".json"), "w") as f:
        f.write('{"elements": [\n' + ",\n".join(json.dumps(e) for e in elements) + "\n]}\n")


def face(uv, texture):
    return {"uv": uv, "texture": "#" + texture}


def models():
    # One ring of the funnel: sixteen sides, three blocks across and one high, the picture four times around.
    side = 24 * math.tan(math.pi / 16) + 0.02
    lo, hi = round(8 - side, 3), round(8 + side, 3)
    ring = []
    for step, turned in enumerate((None, 22.5, 45, -22.5)):
        for quarter, (out, back) in enumerate((("north", "south"), ("west", "east"), ("south", "north"), ("east", "west"))):
            # Counted the way one sees them from the left to the right.
            u = (quarter * 4 + (-1 if step == 3 else step)) % 4 * 4
            faces = {out: face([u, 0, u + 4, 16], "swirl"), back: face([u + 4, 0, u, 16], "swirl")}
            at = -16 if quarter < 2 else 32
            if quarter % 2 == 0:
                ring.append(element([lo, 0, at], [hi, 16, at], faces, turned))
            else:
                ring.append(element([at, 0, lo], [at, 16, hi], faces, turned))
    model("ring", ring)
    # The dark cloud it hangs from: two sheets.
    lid = []
    for y, a in ((6, None), (10, 45)):
        lid.append(element([-16, y, -16], [32, y, 32], {"up": face([0, 0, 16, 16], "lid"), "down": face([0, 0, 16, 16], "lid")}, a))
    model("lid", lid)
    # A tuft of leaves that sticks out of its block on all sides.
    tuft = []
    for a in (45, -45, 0):
        f = {"north": face([0, 0, 16, 16], "leaves"), "south": face([0, 0, 16, 16], "leaves")}
        tuft.append(element([-8, -6, 8], [24, 24, 8], f, a))
    f = {"up": face([0, 0, 16, 16], "leaves"), "down": face([0, 0, 16, 16], "leaves")}
    tuft.append(element([-8, 9, -8], [24, 9, 24], f, 22.5))
    model("tuft", tuft)

    def box(a, b, texture):
        return element(a, b, {s: face([0, 0, min(16, max(1, w)), min(16, max(1, h))], texture) for s, w, h in (
            ("north", b[0] - a[0], b[1] - a[1]), ("south", b[0] - a[0], b[1] - a[1]), ("east", b[2] - a[2], b[1] - a[1]),
            ("west", b[2] - a[2], b[1] - a[1]), ("up", b[0] - a[0], b[2] - a[2]), ("down", b[0] - a[0], b[2] - a[2]))})

    # The weather vane's foot, with the four directions, and its arrow, which points north here.
    model("vane_foot", [box([5, 0, 5], [11, 1, 11], "copper"), box([7.25, 1, 7.25], [8.75, 11, 8.75], "iron"),
                        box([3, 6, 7.6], [13, 6.8, 8.4], "iron"), box([7.6, 6, 3], [8.4, 6.8, 13], "iron"), box([7, 5.4, 1.6], [9, 7.4, 3], "red")])
    model("vane_arrow", [box([7.5, 11, 0], [8.5, 12, 16], "copper"), box([6.5, 10.6, 0.5], [9.5, 12.4, 2.5], "copper"),
                         box([7.7, 9.5, 11], [8.3, 14, 16], "copper"), box([7, 10.5, 7], [9, 13, 9], "copper")])


def swirl():
    """Torn bands of dust that go round without a seam."""
    n = 64
    x = np.arange(n) / n * 2 * np.pi
    y = np.arange(n)[:, None] / n
    v = np.zeros((n, n))
    for k in range(1, 9):
        v += np.sin(k * (x[None, :] + 5.2 * y) + noise.random() * 7 + 3 * np.sin(2 * np.pi * y * (k % 3 + 1))) / k**0.7
    v = (v - v.min()) / (v.max() - v.min())
    grit = noise.random((n, n))
    a = np.clip((v - 0.1) * 2.6 + (grit - 0.5) * 0.35, 0.25, 1.0)
    shade = 26 + 66 * v + 16 * (grit - 0.5)
    img = np.zeros((n, n, 4), np.uint8)
    img[..., 0], img[..., 1], img[..., 2] = shade * 1.03, shade, shade * 0.96
    img[..., 3] = (a * 245).astype(np.uint8)
    save(Image.fromarray(img), "swirl")


def lid():
    n = 64
    yy, xx = np.mgrid[0:n, 0:n]
    dx, dy = (xx - 31.5) / 32, (yy - 31.5) / 32
    r, t = np.hypot(dx, dy), np.arctan2(dy, dx)
    v = 0.5 + 0.25 * np.sin(2 * t + 9 * r) + 0.15 * np.sin(5 * t + 14 * r + 1) + 0.12 * (noise.random((n, n)) - 0.5)
    a = np.clip((1.0 - r) * 2.4 + (v - 0.5) * 1.2, 0, 1) * (r < 0.98)
    shade = 30 + 44 * v
    img = np.zeros((n, n, 4), np.uint8)
    img[..., 0], img[..., 1], img[..., 2] = shade * 0.95, shade, shade * 1.02
    img[..., 3] = (a * 240).astype(np.uint8)
    save(Image.fromarray(img), "lid")


LEAVES = {"green": (74, 146, 44), "deep": (66, 104, 60), "pale": (100, 134, 64), "lush": (52, 160, 34), "dry": (138, 134, 50), "gold": (208, 142, 40), "rust": (186, 82, 36), "pink": (236, 170, 204), "olive": (88, 93, 47)}


def tufts():
    """Sprays of leaves, dense in the middle and ragged at the edge, as dark as leaves on a tree are."""
    for name, colour in LEAVES.items():
        r = random.Random(5)
        img = Image.new("RGBA", (32, 32))
        px = img.load()
        for _ in range(260):
            a, far = r.random() * 2 * math.pi, 15.5 * r.random() ** 0.62
            x, y = int(16 + far * math.cos(a)), int(16 + far * math.sin(a))
            k = r.choice((0.42, 0.52, 0.62, 0.72, 0.84)) + 0.1 * (far / 16)
            c = tuple(int(v * k) for v in colour) + (255,)
            for ox, oy in ((0, 0), (1, 0), (0, 1), (1, 1)) if r.random() < 0.6 else ((0, 0), (1, 1), (1, 0)):
                if 0 <= x + ox < 32 and 0 <= y + oy < 32:
                    px[x + ox, y + oy] = c
        save(img, "leaves_" + name)


# ----- sounds -----

RATE = 22050


def band(seconds, low, high, slope=1.0):
    """Noise between two pitches, which joins up with itself."""
    n = int(seconds * RATE)
    f = np.fft.rfftfreq(n, 1 / RATE)
    s = noise.normal(size=f.size) + 1j * noise.normal(size=f.size)
    shape = 1 / np.maximum(f, 20) ** slope
    shape *= 1 / (1 + (low / np.maximum(f, 1)) ** 4) * 1 / (1 + (f / high) ** 4)
    v = np.fft.irfft(s * shape, n)
    return v / np.abs(v).max()


def swell(n, depth, times):
    t = np.arange(n) / n * 2 * np.pi
    return 1 - depth * (0.5 + 0.5 * np.sin(times * t + 2 * np.sin(t)))


def sound(name, v, fade=1.2):
    n, k = len(v), int(fade * RATE)
    v = v.copy()
    v[:k] *= np.sin(np.linspace(0, np.pi / 2, k))
    v[-k:] *= np.cos(np.linspace(0, np.pi / 2, k))
    v = (v / np.abs(v).max() * 0.85 * 32767).astype(np.int16)
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-map_metadata", "-1",
                    "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "2", os.path.join(OUT, name + ".ogg")], input=v.tobytes(), check=True)


def sounds():
    long = 7.0
    n = int(long * RATE)
    sound("wind", band(long, 120, 700) * swell(n, 0.7, 3))
    howl = sum(band(long, p * 0.97, p * 1.03, 0.0) * swell(n, 0.95, k) for p, k in ((310, 2), (440, 3), (590, 5)))
    sound("gale", band(long, 80, 1400) * swell(n, 0.5, 5) + 0.28 * howl)
    sound("sand", band(long, 1500, 7000, 0.3) * swell(n, 0.5, 6) + 0.5 * band(long, 100, 600))
    rumble = band(long, 28, 130, 0.6) * swell(n, 0.35, 9)
    sound("roar", rumble + 0.45 * band(long, 150, 1100) * swell(n, 0.5, 14) + 0.12 * howl)
    # Hail: single knocks.
    v = np.zeros(int(4 * RATE))
    for _ in range(170):
        at, length = int(noise.random() * (len(v) - 1500)), int(noise.integers(200, 900))
        t = np.arange(length) / RATE
        v[at : at + length] += noise.random() ** 2 * np.exp(-t * 160) * (np.sin(2 * np.pi * noise.integers(900, 2600) * t) + 0.6 * noise.normal(size=length))
    sound("hail", v, 0.6)
    # A gust that comes and goes.
    n = int(2.6 * RATE)
    sound("gust", band(2.6, 150, 1600) * np.sin(np.linspace(0, np.pi, n)) ** 2, 0.1)
    # Leaves that rustle.
    n = int(2.2 * RATE)
    crackle = band(2.2, 2200, 8000, 0.0) * (0.25 + noise.random(n) ** 14)
    sound("rustle", crackle * np.sin(np.linspace(0, np.pi, n)), 0.2)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    particles()
    blocks()
    models()
    swirl()
    lid()
    tufts()
    sounds()
