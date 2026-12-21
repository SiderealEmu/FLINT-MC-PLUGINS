#!/usr/bin/env python3
"""Draws the Create port's 16x16 textures into create/assets/.

Create's own textures are All Rights Reserved, so the port draws its own: simple pixel
art in the same spirit (andesite casing, wooden cogs, iron sheets). Run it again after
changing a picture:

    python3 tools/gen_textures.py create/assets
"""

import math
import os
import random
import sys

from PIL import Image

OUT = sys.argv[1] if len(sys.argv) > 1 else "create/assets"

# Palettes.
ANDESITE = [(122, 124, 122), (136, 138, 135), (150, 152, 148), (110, 112, 110)]
CASING_EDGE = (92, 70, 48)
CASING_EDGE_LIGHT = (128, 98, 64)
WOOD = [(150, 110, 66), (166, 124, 76), (134, 98, 58)]
WOOD_DARK = (96, 68, 40)
IRON = [(200, 200, 200), (216, 216, 216), (176, 176, 176)]
IRON_DARK = (120, 120, 124)
GOLD = [(240, 200, 60), (252, 220, 90), (210, 168, 40)]
GOLD_DARK = (160, 120, 20)
COPPER = [(214, 120, 80), (232, 146, 104), (180, 96, 64)]
COPPER_DARK = (130, 64, 40)
SHAFT = (90, 92, 94)
SHAFT_LIGHT = (140, 142, 144)
HOLE = (40, 40, 42)
RED = (190, 40, 40)
MAGENTA = (200, 80, 200)
STONE = [(126, 126, 126), (140, 140, 140), (112, 112, 112)]
BLACK = (24, 24, 26)

rng = random.Random(7)


def noise(img, palette, box=(0, 0, 16, 16)):
    x0, y0, x1, y1 = box
    for y in range(y0, y1):
        for x in range(x0, x1):
            img.putpixel((x, y), rng.choice(palette))


def new(palette=None):
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    if palette:
        noise(img, palette)
    return img


def frame(img, color=CASING_EDGE, light=CASING_EDGE_LIGHT, width=2):
    for i in range(16):
        for w in range(width):
            c = light if w == 0 else color
            img.putpixel((i, w), c)
            img.putpixel((w, i), c)
            img.putpixel((i, 15 - w), color)
            img.putpixel((15 - w, i), color)


def disc(img, cx, cy, r, color, ring=None):
    for y in range(16):
        for x in range(16):
            d = math.hypot(x + 0.5 - cx, y + 0.5 - cy)
            if d <= r:
                img.putpixel((x, y), color)
            elif ring and d <= r + 1:
                img.putpixel((x, y), ring)


def rect(img, x0, y0, x1, y1, color):
    for y in range(y0, y1):
        for x in range(x0, x1):
            img.putpixel((x, y), color)


def casing():
    img = new(ANDESITE)
    frame(img)
    return img


def shaft_end(base=None):
    img = base or casing()
    disc(img, 8, 8, 3, HOLE)
    disc(img, 8, 8, 2, SHAFT_LIGHT)
    rect(img, 7, 7, 9, 9, SHAFT)
    return img


def shaft_side(horizontal, base=None):
    img = base or new()
    if horizontal:
        rect(img, 0, 6, 16, 10, SHAFT)
        rect(img, 0, 6, 16, 7, SHAFT_LIGHT)
    else:
        rect(img, 6, 0, 10, 16, SHAFT)
        rect(img, 6, 0, 7, 16, SHAFT_LIGHT)
    return img


def cog_face(large=False):
    img = new()
    r = 7.5 if large else 6
    teeth = 12 if large else 8
    for y in range(16):
        for x in range(16):
            dx, dy = x + 0.5 - 8, y + 0.5 - 8
            d = math.hypot(dx, dy)
            a = math.atan2(dy, dx)
            tooth = math.cos(a * teeth) > 0.2
            if d <= r - 1.5 or (d <= r and tooth):
                img.putpixel((x, y), rng.choice(WOOD))
            if r - 2.5 <= d <= r - 1.5:
                img.putpixel((x, y), WOOD_DARK)
    disc(img, 8, 8, 2, SHAFT_LIGHT, ring=HOLE)
    return img


def cog_side(horizontal, large=False):
    img = new()
    # A band of teeth across the middle, with the shaft through it.
    for i in range(16):
        for w in range(4, 12):
            x, y = (i, w) if horizontal else (w, i)
            img.putpixel((x, y), WOOD_DARK if (i % 3 == 0) else rng.choice(WOOD))
    shaft_side(not horizontal, img)
    return img


def sheet(palette, dark):
    img = new()
    rect(img, 2, 3, 14, 13, palette[0])
    noise(img, palette, (3, 4, 13, 12))
    for i in range(2, 14):
        img.putpixel((i, 12), dark)
        img.putpixel((13, i if i < 13 else 12), dark)
    return img


def alloy():
    img = new()
    for y in range(5, 11):
        for x in range(2 + (10 - y) // 2, 14 - (y - 5) // 2):
            img.putpixel((x, y), rng.choice(ANDESITE + [(160, 168, 160)]))
    for x in range(4, 13):
        img.putpixel((x, 10), (90, 92, 90))
    return img


def flour(palette):
    img = new()
    for y in range(4, 14):
        for x in range(3, 13):
            if math.hypot(x - 8, (y - 10) * 1.3) < 5:
                img.putpixel((x, y), rng.choice(palette))
    return img


def propeller():
    img = new()
    for i in range(16):
        for t in range(-1, 2):
            for x, y in [(i, i + t), (15 - i, i + t)]:
                if 0 <= y < 16 and abs(i - 7.5) > 1.5:
                    img.putpixel((x, y), rng.choice(IRON))
    disc(img, 8, 8, 2, SHAFT, ring=IRON_DARK)
    return img


def wrench():
    img = new()
    for i in range(3, 13):
        img.putpixel((i, 15 - i), WOOD_DARK)
        img.putpixel((i + 1, 15 - i), rng.choice(WOOD))
    rect(img, 9, 1, 15, 4, GOLD[0])
    rect(img, 11, 1, 13, 3, (0, 0, 0, 0))
    rect(img, 10, 4, 13, 7, GOLD[2])
    disc(img, 5, 11, 2, SHAFT_LIGHT, ring=WOOD_DARK)
    return img


def goggles():
    img = new()
    rect(img, 1, 7, 15, 9, (60, 40, 30))
    for cx in (5, 11):
        disc(img, cx, 8, 2.6, (120, 200, 230), ring=GOLD_DARK)
        img.putpixel((cx - 1, 7), (220, 250, 255))
    return img


def facing_front(kind):
    img = casing()
    if kind == "drill":
        rect(img, 3, 3, 13, 13, IRON_DARK)
        disc(img, 8, 8, 4, IRON[0], ring=IRON_DARK)
        disc(img, 8, 8, 1.5, (240, 240, 240))
    elif kind == "saw":
        rect(img, 2, 7, 14, 9, IRON[0])
        for x in range(2, 14, 2):
            img.putpixel((x, 6), IRON[1])
            img.putpixel((x + 1, 9), IRON_DARK)
    elif kind == "fan":
        rect(img, 3, 3, 13, 13, BLACK)
        for y in range(3, 13, 2):
            rect(img, 3, y, 13, y + 1, IRON_DARK)
        disc(img, 8, 8, 1.5, SHAFT_LIGHT)
    elif kind == "crank":
        img = new(WOOD)
        frame(img, WOOD_DARK, WOOD[1], 1)
        rect(img, 7, 2, 9, 12, WOOD_DARK)
        rect(img, 5, 11, 11, 14, (100, 100, 100))
    elif kind == "motor":
        img = new([(110, 60, 120), (130, 70, 140), (96, 50, 104)])
        frame(img, (70, 30, 80), MAGENTA, 2)
        shaft_end(img)
    return img


def gauge(kind):
    img = casing()
    disc(img, 8, 8, 5, (230, 230, 220), ring=IRON_DARK)
    color = (40, 160, 60) if kind == "speed" else RED
    for i in range(5):
        img.putpixel((8 + i // 2, 8 - i), color)
    img.putpixel((8, 8), BLACK)
    return img


ITEMS = {"andesite_alloy", "iron_sheet", "golden_sheet", "copper_sheet", "wheat_flour", "dough",
         "propeller", "wrench", "goggles"}
# Blocks are drawn solid (Flint's plugin blocks are full, opaque cubes for now), so the
# bare shafts and cogs stand in front of a dark backing.
BACKING = [(52, 54, 56), (58, 60, 62), (48, 50, 52)]


def save(name, img):
    if name not in ITEMS:
        back = new(BACKING)
        back.alpha_composite(img)
        img = back
    img.save(os.path.join(OUT, name + ".png"))


def main():
    os.makedirs(OUT, exist_ok=True)
    save("andesite_alloy", alloy())
    save("iron_sheet", sheet(IRON, IRON_DARK))
    save("golden_sheet", sheet(GOLD, GOLD_DARK))
    save("copper_sheet", sheet(COPPER, COPPER_DARK))
    save("wheat_flour", flour([(240, 236, 220), (226, 220, 200), (250, 248, 240)]))
    save("dough", flour([(226, 206, 160), (210, 188, 140), (236, 220, 180)]))
    save("propeller", propeller())
    save("wrench", wrench())
    save("goggles", goggles())

    save("andesite_casing", casing())
    block = new(ANDESITE + [(160, 168, 160)])
    frame(block, (100, 104, 100), (170, 176, 170), 1)
    save("andesite_alloy_block", block)

    save("shaft_end", shaft_end(new()))
    save("shaft_side_h", shaft_side(True))
    save("shaft_side_v", shaft_side(False))
    save("cogwheel_face", cog_face())
    save("cogwheel_side_h", cog_side(True))
    save("cogwheel_side_v", cog_side(False))
    save("large_cogwheel_face", cog_face(True))
    save("large_cogwheel_side_h", cog_side(True, True))
    save("large_cogwheel_side_v", cog_side(False, True))

    save("encased_shaft_end", shaft_end())
    save("encased_shaft_side", casing())
    gearbox = shaft_end()
    save("gearbox_side", gearbox)
    plain = casing()
    rect(plain, 5, 5, 11, 11, CASING_EDGE)
    save("gearbox_top", plain)
    for name, mark in [("clutch", RED), ("gearshift", (220, 160, 40))]:
        side = casing()
        rect(side, 2, 7, 14, 9, mark)
        save(name + "_side", side)
        save(name + "_end", shaft_end())

    wheel = new(WOOD)
    for i in range(16):
        wheel.putpixel((i, 7), WOOD_DARK)
        wheel.putpixel((7, i), WOOD_DARK)
        wheel.putpixel((i, i), WOOD_DARK)
        wheel.putpixel((15 - i, i), WOOD_DARK)
    shaft_end(wheel)
    save("water_wheel_face", wheel)
    wside = new(WOOD)
    for x in range(0, 16, 3):
        rect(wside, x, 0, x + 1, 16, WOOD_DARK)
    save("water_wheel_side", wside)

    mill_top = new(STONE)
    disc(mill_top, 8, 8, 6.5, STONE[2], ring=(90, 90, 90))
    disc(mill_top, 8, 8, 2, HOLE)
    save("millstone_top", mill_top)
    mill_side = casing()
    noise(mill_side, STONE, (0, 0, 16, 6))
    save("millstone_side", mill_side)
    save("millstone_bottom", shaft_end())

    press_side = casing()
    rect(press_side, 0, 12, 16, 16, IRON_DARK)
    save("press_side", press_side)
    press_bottom = new(IRON)
    frame(press_bottom, IRON_DARK, IRON[1], 1)
    save("press_bottom", press_bottom)
    save("press_end", shaft_end())

    for kind in ["drill", "saw", "fan", "crank", "motor"]:
        save(kind + "_front", facing_front(kind))
    save("machine_back", shaft_end())
    save("machine_side", casing())
    crank_side = new(WOOD)
    frame(crank_side, WOOD_DARK, WOOD[1], 1)
    save("crank_side", crank_side)
    motor_side = new([(110, 60, 120), (130, 70, 140), (96, 50, 104)])
    frame(motor_side, (70, 30, 80), MAGENTA, 1)
    save("motor_side", motor_side)

    save("speedometer_face", gauge("speed"))
    save("stressometer_face", gauge("stress"))


if __name__ == "__main__":
    main()
