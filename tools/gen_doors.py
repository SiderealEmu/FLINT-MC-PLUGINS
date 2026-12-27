#!/usr/bin/env python3
"""Draws the Create port's sliding doors and train trapdoors from its own casing pictures.

Create's textures are All Rights Reserved, so these are drawn here from the port's own
casings (plugins/create/assets/*_casing.png, palette/framed_glass.png). Run it again after a
casing changes:

    python3 tools/gen_doors.py plugins/create/assets
"""

import os
import sys

from PIL import Image

OUT = sys.argv[1] if len(sys.argv) > 1 else "plugins/create/assets"

# Door, the picture it is drawn from, and whether its upper half has a window.
DOORS = [
    ("andesite_door", "andesite_casing.png", True),
    ("brass_door", "brass_casing.png", True),
    ("copper_door", "copper_casing.png", True),
    ("train_door", "railway_casing.png", True),
    ("framed_glass_door", "palette/framed_glass.png", False),
]
TRAPDOORS = [
    ("train_trapdoor", "railway_casing.png"),
    ("framed_glass_trapdoor", "palette/framed_glass.png"),
]


def load(name):
    return Image.open(os.path.join(OUT, name)).convert("RGBA")


def shade(c, k):
    return tuple(max(0, min(255, int(v * k))) for v in c[:3]) + (c[3],)


def edge_color(src):
    """The casing's frame colour: the most common colour of its outer ring."""
    count = {}
    for i in range(16):
        for p in [(i, 0), (i, 15), (0, i), (15, i)]:
            c = src.getpixel(p)
            count[c] = count.get(c, 0) + 1
    return max(count, key=count.get)


def mid_color(src):
    """The casing's middle colour, averaged over its inner square."""
    r = g = b = 0
    n = 0
    for y in range(4, 12):
        for x in range(4, 12):
            c = src.getpixel((x, y))
            r, g, b, n = r + c[0], g + c[1], b + c[2], n + 1
    return (r // n, g // n, b // n, 255)


def door_half(src, upper, window, glass):
    """One half of a sliding door: a frame of the casing's edge, a panel of its middle with a
    seam where the leaves meet, a handle on the lower half and a window on the upper."""
    edge = edge_color(src)
    mid = mid_color(src)
    img = src.copy()
    for y in range(16):
        for x in range(16):
            frame = x < 2 or x > 13 or (y < 2 and upper) or (y > 13 and not upper)
            if frame:
                img.putpixel((x, y), edge)
            elif glass:
                img.putpixel((x, y), src.getpixel((x, y)))
            else:
                c = src.getpixel((x, y))
                img.putpixel((x, y), tuple((a + b) // 2 for a, b in zip(c, mid)))
    # The seam between the two leaves.
    for y in range(16):
        if not ((y < 2 and upper) or (y > 13 and not upper)):
            img.putpixel((7, y), shade(edge, 0.8))
            img.putpixel((8, y), shade(mid, 1.2))
    if upper and window:
        for y in range(4, 11):
            for x in range(3, 13):
                if x in (7, 8):
                    continue
                img.putpixel((x, y), (200, 226, 236, 110) if (x + y) % 5 else (236, 248, 252, 150))
    if not upper:
        for y in range(2, 5):
            img.putpixel((5, y), shade(edge, 0.6))
            img.putpixel((10, y), shade(edge, 0.6))
    return img


def trapdoor(src, glass):
    edge = edge_color(src)
    img = src.copy()
    for y in range(16):
        for x in range(16):
            if x < 2 or x > 13 or y < 2 or y > 13 or x in (7, 8) or y in (7, 8):
                img.putpixel((x, y), edge)
            elif not glass:
                img.putpixel((x, y), shade(src.getpixel((x, y)), 0.9))
    return img


def main():
    for name, pic, window in DOORS:
        src = load(pic)
        glass = pic.startswith("palette/")
        door_half(src, False, window, glass).save(os.path.join(OUT, name + "_bottom.png"))
        door_half(src, True, window, glass).save(os.path.join(OUT, name + "_top.png"))
    for name, pic in TRAPDOORS:
        trapdoor(load(pic), pic.startswith("palette/")).save(os.path.join(OUT, name + ".png"))


if __name__ == "__main__":
    main()
