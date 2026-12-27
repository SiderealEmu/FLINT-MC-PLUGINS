#!/usr/bin/env python3
"""Draws Skywright's 16x16 textures into plugins/skywright/assets/. All of them are this
project's own. Run it again after changing a picture:

    python3 tools/gen_skywright_textures.py plugins/skywright/assets
"""

import math
import os
import random
import sys

from PIL import Image, ImageDraw

OUT = sys.argv[1] if len(sys.argv) > 1 else "plugins/skywright/assets"

# Plum-dark wood, verdigris metal and saffron cloth.
WOOD = [(92, 58, 66), (102, 65, 72), (84, 52, 60)]
WOOD_DARK = (58, 35, 44)
WOOD_LIGHT = (134, 90, 94)
TEAL = [(62, 112, 108), (70, 122, 116), (56, 102, 100)]
TEAL_DARK = (32, 64, 66)
TEAL_LIGHT = (116, 168, 156)
CLOTH = [(226, 172, 74), (232, 180, 84), (220, 164, 66)]
CLOTH_DARK = (178, 122, 44)
CREAM = (244, 226, 184)
EMBER = [(255, 196, 82), (250, 140, 48), (214, 78, 36)]
INK = (30, 24, 34)
STONE = [(116, 128, 168), (128, 142, 182), (104, 114, 154)]
GLOW = (196, 236, 240)

rng = random.Random(41)


def new(palette):
    img = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            img.putpixel((x, y), rng.choice(palette) + (255,))
    return img, ImageDraw.Draw(img)


def planks():
    img, d = new(WOOD)
    for y in (3, 7, 11, 15):
        d.line((0, y, 15, y), fill=WOOD_DARK)
    for x, y in ((4, 0), (11, 4), (6, 8), (13, 12)):
        d.line((x, y, x, y + 2), fill=WOOD_DARK)
    return img, d


def metal():
    img, d = new(TEAL)
    d.rectangle((0, 0, 15, 15), outline=TEAL_DARK)
    d.line((1, 1, 14, 1), fill=TEAL_LIGHT)
    for x, y in ((2, 3), (13, 3), (2, 13), (13, 13)):
        d.point((x, y), fill=TEAL_LIGHT)
    return img, d


def save(name, img):
    img.save(os.path.join(OUT, name + ".png"))


def main():
    os.makedirs(OUT, exist_ok=True)
    save("brasswood", planks()[0])
    save("rivets", metal()[0])

    # Helm: a six-spoked wheel on dark wood; on top a dial with a needle.
    img, d = planks()
    d.ellipse((2, 2, 13, 13), outline=CREAM)
    for k in range(3):
        a = k * math.pi / 3 + math.pi / 6
        x, y = 7 * math.cos(a), 7 * math.sin(a)
        d.line((7.5 - x, 7.5 - y, 7.5 + x, 7.5 + y), fill=WOOD_LIGHT)
    d.rectangle((6, 6, 9, 9), fill=CLOTH_DARK)
    d.rectangle((7, 7, 8, 8), fill=CREAM)
    save("helm_front", img)
    img, d = planks()
    d.rectangle((0, 0, 15, 2), fill=CLOTH_DARK)
    save("helm_side", img)
    img, d = planks()
    d.ellipse((3, 3, 12, 12), fill=CREAM, outline=TEAL_DARK)
    d.line((7, 5, 7, 9), fill=EMBER[2])
    d.line((8, 7, 8, 10), fill=INK)
    save("helm_top", img)

    # Bench: a buttoned cushion.
    img, d = planks()
    d.rectangle((0, 0, 15, 5), fill=TEAL[0])
    d.line((0, 0, 15, 0), fill=TEAL_LIGHT)
    d.line((0, 5, 15, 5), fill=TEAL_DARK)
    save("bench_side", img)
    img, d = new(TEAL)
    d.rectangle((0, 0, 15, 15), outline=TEAL_DARK)
    for x, y in ((4, 4), (11, 4), (4, 11), (11, 11)):
        d.rectangle((x, y, x + 1, y + 1), fill=CREAM)
        d.point((x + 1, y + 1), fill=TEAL_DARK)
    save("bench_top", img)

    # Ember box: a slotted grate with fire behind it.
    img, d = metal()
    for x in (3, 6, 9, 12):
        for y in range(5, 13):
            d.point((x, y), fill=EMBER[min(2, (y - 5) // 3)] if rng.random() > 0.15 else EMBER[2])
            d.point((x - 1, y), fill=INK)
    save("ember_box_side", img)
    img, d = metal()
    d.ellipse((2, 2, 13, 13), fill=INK)
    for r, c in ((4, EMBER[2]), (3, EMBER[1]), (1, EMBER[0])):
        d.ellipse((7 - r, 7 - r, 8 + r, 8 + r), fill=c)
    save("ember_box_top", img)

    # Sailcloth: saffron panels, stitched.
    img, d = new(CLOTH)
    d.line((0, 0, 15, 0), fill=CLOTH_DARK)
    d.line((0, 0, 0, 15), fill=CLOTH_DARK)
    for k in range(2, 16, 3):
        d.point((k, 2), fill=CREAM)
        d.point((2, k), fill=CREAM)
    save("sailcloth", img)

    # Airscrew: three broad blades round a hub.
    img, d = new([INK, (36, 30, 40)])
    d.rectangle((0, 0, 15, 15), outline=WOOD_LIGHT)
    for y in range(1, 15):
        for x in range(1, 15):
            dx, dy = x - 7.5, y - 7.5
            r = math.hypot(dx, dy)
            a = (math.degrees(math.atan2(dy, dx)) + r * 9) % 120
            if r < 7 and a < 48:
                img.putpixel((x, y), (CREAM if a < 10 else rng.choice(CLOTH)) + (255,))
    d.ellipse((6, 6, 9, 9), fill=TEAL_LIGHT, outline=TEAL_DARK)
    save("airscrew_front", img)
    img, d = planks()
    d.rectangle((0, 0, 15, 15), outline=WOOD_LIGHT)
    d.rectangle((6, 1, 9, 14), fill=TEAL[0], outline=TEAL_DARK)
    save("airscrew_side", img)

    # Clatter engine: a dial and pistons.
    img, d = metal()
    d.ellipse((4, 3, 11, 10), fill=CREAM, outline=INK)
    d.line((7, 7, 10, 5), fill=EMBER[2])
    for x in (4, 7, 10):
        d.line((x, 12, x + 1, 12), fill=EMBER[1])
    save("engine_front", img)
    img, d = metal()
    for x in (3, 7, 11):
        d.rectangle((x, 4, x + 1, 12), fill=TEAL_DARK)
        d.line((x, 4 + x % 4, x + 1, 4 + x % 4), fill=CREAM)
    save("engine_side", img)
    img, d = metal()
    for x in (4, 10):
        d.ellipse((x - 1, 6, x + 2, 9), fill=INK, outline=CLOTH_DARK)
    save("engine_top", img)

    # Mainspring: a coil in its case.
    img, d = metal()
    d.ellipse((2, 2, 13, 13), fill=INK)
    for k in range(260):
        a = k / 260 * math.pi * 5
        r = 0.6 + k / 260 * 4.8
        img.putpixel((int(7.5 + r * math.cos(a) + 0.5), int(7.5 + r * math.sin(a) + 0.5)), CLOTH[k % 3] + (255,))
    save("mainspring", img)

    # Buoystone: pale veins rising through blue stone.
    img, d = new(STONE)
    for start in (2, 7, 12):
        x = start
        for y in range(15, -1, -1):
            img.putpixel((x % 16, y), GLOW + (255,))
            x += rng.choice((-1, 0, 0, 1))
    save("buoystone", img)

    # Fin: cloth over ribs.
    img, d = new(CLOTH)
    for x in (1, 6, 11):
        d.line((x, 0, x + 3, 15), fill=WOOD_DARK)
    d.line((0, 0, 15, 0), fill=WOOD_LIGHT)
    save("fin", img)

    # Chock: hazard stripes on wood.
    img, d = planks()
    for y in range(5, 11):
        for x in range(16):
            img.putpixel((x, y), (CLOTH[0] if (x + y) % 6 < 3 else INK) + (255,))
    save("chock", img)

    # A blade, and the boss that holds four of them.
    img, d = new(CLOTH)
    d.rectangle((0, 0, 15, 15), outline=CLOTH_DARK)
    d.line((2, 0, 2, 15), fill=CREAM)
    save("airscrew_blade", img)
    img, d = metal()
    save("airscrew_boss", img)

    # Order telegraph: a dial with a pointer, which each order turns another way.
    img, d = planks()
    d.rectangle((0, 0, 15, 15), outline=WOOD_LIGHT)
    d.rectangle((5, 2, 10, 15), fill=TEAL[0], outline=TEAL_DARK)
    d.line((7, 4, 7, 13), fill=TEAL_LIGHT)
    save("telegraph_side", img)
    for name, turn, colour in (("stop", 90, INK), ("slow", 50, EMBER[0]), ("half", 15, EMBER[1]), ("full", -25, EMBER[2]), ("astern", 160, STONE[2])):
        img, d = metal()
        d.ellipse((1, 1, 14, 14), fill=CREAM, outline=INK)
        for mark in (90, 50, 15, -25, 160):
            a = math.radians(mark)
            d.point((round(7.5 + 5 * math.cos(a)), round(7.5 - 5 * math.sin(a))), fill=TEAL_DARK)
        a = math.radians(turn)
        d.line((7.5, 7.5, 7.5 + 5 * math.cos(a), 7.5 - 5 * math.sin(a)), fill=colour, width=2)
        d.rectangle((7, 7, 8, 8), fill=INK)
        save("telegraph_" + name, img)

    # Weatherglass: a tube of blue liquid on a scale.
    img, d = planks()
    d.rectangle((4, 1, 11, 14), fill=CREAM, outline=WOOD_DARK)
    d.rectangle((7, 2, 8, 12), fill=GLOW)
    d.rectangle((7, 6, 8, 12), fill=STONE[1])
    d.ellipse((6, 10, 9, 13), fill=STONE[2])
    for y in (3, 5, 7, 9):
        d.line((9, y, 10, y), fill=INK)
    save("weatherglass", img)

    # Harbour lookout: a lens that watches the sky.
    img, d = metal()
    d.ellipse((3, 3, 12, 12), fill=INK, outline=CLOTH_DARK)
    d.ellipse((5, 5, 10, 10), fill=STONE[1])
    d.rectangle((6, 6, 7, 7), fill=GLOW)
    save("lookout", img)

    # Harbour bell.
    img, d = metal()
    d.rectangle((3, 3, 12, 13), fill=INK)
    d.polygon(((6, 4), (9, 4), (10, 9), (12, 11), (3, 11), (5, 9)), fill=CLOTH[1], outline=CLOTH_DARK)
    d.rectangle((7, 11, 8, 12), fill=CREAM)
    save("bell", img)

    # Road wheel: its rim, its spokes, and all of it for where the model does not show.
    img, d = new([INK, (38, 32, 42), (44, 36, 46)])
    for x in range(0, 16, 4):
        d.line((x, 0, x, 15), fill=TEAL_DARK)
    d.line((0, 0, 15, 0), fill=TEAL[0])
    save("wheel_tire", img)
    img, d = planks()
    save("wheel_spoke", img)
    img, d = new(WOOD)
    d.rectangle((0, 0, 15, 15), fill=WOOD_DARK)
    d.ellipse((0, 0, 15, 15), fill=INK, outline=TEAL[0])
    d.ellipse((3, 3, 12, 12), fill=WOOD_DARK)
    for a, b in (((7, 3), (8, 12)), ((3, 7), (12, 8))):
        d.rectangle((*a, *b), fill=WOOD_LIGHT)
    d.ellipse((5, 5, 10, 10), fill=TEAL_LIGHT, outline=TEAL_DARK)
    save("wheel_front", img)


main()
