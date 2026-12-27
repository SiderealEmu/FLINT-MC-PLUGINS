#!/usr/bin/env python3
"""What one sees through a diving helmet: the pictures Create and Fathoms give theirs (`ArmourSpec::view`).

    python3 tools/gen_helmet_views.py            writes them into the plugins' assets

The harder a helmet is to come by, the more it shows: copper (Create's and Fathoms' alike) has a
round window, netherite a wide one, abyssal metal is glass nearly all round. Each pixel is drawn or
not, never half, because Bedrock knows nothing in between. The pictures are 16 wide for 9 tall;
their edges go on where a screen is wider, so nothing lies there.
"""
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
W, H = 320, 180
Y, X = np.mgrid[0:H, 0:W] + 0.5
X, Y = X - W / 2, Y - H / 2


def window(wide, high, power):
    """How far from the middle each pixel is: 1 on the window's edge. A higher power is squarer."""
    return (np.abs(X / wide) ** power + np.abs(Y / high) ** power) ** (1 / power)


def draw(wide, high, power, ring, bolts, metal, brass, seams, seed):
    d = window(wide, high, power)
    # Pixels beyond the window's edge, about.
    out = (d - 1) * high
    noise = np.random.default_rng(seed)
    grain = np.kron(noise.normal(0, 1, (H // 2, W // 4)), np.ones((2, 4))) * 0.5 + noise.normal(0, 1, (H, W)) * 0.5
    # The wall: light falls on it through the window and is soon gone.
    light = 0.16 + 0.62 * np.exp(-np.maximum(out - ring, 0) / 26) + grain * 0.022
    angle = np.arctan2(Y / high, X / wide)
    # Plates, riveted together along lines that run away from the window.
    for a in seams:
        off = np.abs((angle - a + np.pi) % (2 * np.pi) - np.pi) * np.hypot(X, Y)
        wall = out > ring + 1
        light = np.where(wall & (off < 1.1), light * 0.45, light)
        light = np.where(wall & (off >= 1.1) & (off < 2.2), light * 1.3, light)
        rivet = wall & (np.abs(off - 6) < 1.6) & ((out - ring) % 12 < 3)
        light = np.where(rivet, light * 1.55, light)
    rgb = np.clip(light, 0, 1)[..., None] * np.array(metal, float)
    # The window's ring: bright inside, dark where it meets the wall, lit from above.
    at = np.clip(out / ring, 0, 1)
    shine = 0.55 + 0.55 * np.sin(np.pi * np.clip(at * 1.15, 0, 1)) - 0.16 * np.sin(angle) + grain * 0.025
    shine = np.where(at < 1.6 / ring, 0.34, shine)
    shine = np.where(at > 1 - 1.6 / ring, 0.22, shine)
    rgb = np.where((out < ring)[..., None], np.clip(shine, 0, 1.15)[..., None] * np.array(brass, float), rgb)
    for k in range(bolts):
        a = 2 * np.pi * (k + 0.5) / bolts
        c, s = np.cos(a), np.sin(a)
        r = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power) * (1 + ring / 2 / high)
        bx, by = X - c * r * wide, Y - s * r * high
        size = ring * 0.27
        far = np.hypot(bx, by)
        rgb = np.where((far < size + 1.2)[..., None], np.array(brass, float) * 0.25, rgb)
        head = np.clip(0.95 - (bx + by) * 0.11, 0.5, 1.25)
        rgb = np.where((far < size)[..., None], head[..., None] * np.array(brass, float), rgb)
    # Few shades, as pictures of the game have.
    rgb = np.clip(np.round(rgb / 9) * 9, 0, 255)
    out_png = np.zeros((H, W, 4), np.uint8)
    out_png[..., :3] = rgb
    out_png[..., 3] = np.where(d >= 1, 255, 0)
    out_png[d < 1] = 0
    return Image.fromarray(out_png)


q = np.pi / 4
VIEWS = {
    "copper": (draw(70, 70, 2.0, 11, 12, (142, 88, 58), (196, 142, 74), [0.62, np.pi - 0.62, -0.62, 0.62 - np.pi], 1), ["create", "fathoms"]),
    "netherite": (draw(122, 74, 3.0, 8, 16, (98, 88, 94), (150, 134, 132), [0, np.pi, q, 3 * q, -q, -3 * q], 2), ["create"]),
    "abyssal": (draw(145, 79, 4.5, 5, 20, (44, 92, 108), (92, 176, 184), [], 3), ["fathoms"]),
}

if __name__ == "__main__":
    for name, (picture, plugins) in VIEWS.items():
        for plugin in plugins:
            picture.save(ROOT / "plugins" / plugin / "assets" / f"view_{name}.png")
        clear = np.asarray(picture)[..., 3] == 0
        print(f"{name}: {clear.mean():.0%} of the screen to see through")
