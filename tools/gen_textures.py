#!/usr/bin/env python3
"""Draws the Create port's 16x16 textures into plugins/create/assets/.

Create's own textures are All Rights Reserved, so the port draws its own: simple pixel
art in the same spirit (andesite casing, wooden cogs, iron sheets). Run it again after
changing a picture:

    python3 tools/gen_textures.py plugins/create/assets
"""

import math
import os
import random
import sys

from PIL import Image

OUT = sys.argv[1] if len(sys.argv) > 1 else "plugins/create/assets"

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


ITEMS = {"cardboard_helmet", "cardboard_chestplate", "cardboard_leggings", "cardboard_boots", "transmitter", "pulp", "cardboard", "cardboard_package", "package_filter", "vertical_gearbox", "tree_fertilizer", "placard", "andesite_alloy", "iron_sheet", "golden_sheet", "copper_sheet", "wheat_flour", "dough",
         "propeller", "wrench", "goggles", "crushed_raw_iron", "crushed_raw_gold", "crushed_raw_copper",
         "crushed_raw_zinc", "raw_zinc", "zinc_ingot", "zinc_nugget", "copper_nugget", "brass_ingot",
         "brass_nugget", "brass_sheet", "experience_nugget", "cinder_flour", "powdered_obsidian", "whisk",
         "blaze_cake_base", "blaze_cake", "brass_hand", "electron_tube", "rose_quartz",
         "polished_rose_quartz", "sand_paper", "red_sand_paper", "honeyed_apple", "sweet_roll",
         "chocolate_glazed_berries", "bar_of_chocolate", "builders_tea"}
# Blocks are drawn solid (Flint's plugin blocks are full, opaque cubes for now), so the
# bare shafts and cogs stand in front of a dark backing.
BACKING = [(52, 54, 56), (58, 60, 62), (48, 50, 52)]


ZINC = [(184, 204, 196), (200, 220, 212), (160, 182, 174)]
ZINC_DARK = (96, 116, 110)
BRASS = [(228, 186, 92), (244, 206, 118), (200, 156, 64)]
BRASS_DARK = (140, 100, 36)
DEEPSLATE = [(72, 72, 78), (84, 84, 90), (62, 62, 68)]
STONES = {
    "asurine": [(70, 110, 160), (86, 128, 178), (58, 94, 140)],
    "crimsite": [(150, 60, 60), (170, 76, 72), (128, 48, 50)],
    "limestone": [(204, 198, 176), (218, 212, 192), (188, 182, 160)],
    "ochrum": [(196, 160, 90), (212, 178, 108), (176, 140, 74)],
    "scorchia": [(60, 56, 54), (74, 68, 64), (48, 46, 44)],
    "scoria": [(110, 80, 64), (126, 94, 76), (94, 68, 54)],
    "veridium": [(60, 120, 96), (76, 138, 112), (48, 100, 80)],
}


def crushed(palette):
    """A small heap of grit with bright flecks of the metal."""
    img = new()
    for y in range(6, 15):
        for x in range(2, 14):
            if math.hypot(x - 7.5, (y - 12) * 1.6) < 6:
                img.putpixel((x, y), rng.choice(STONE + [palette[0], palette[1]]))
    return img


def ingot(palette, dark):
    img = new()
    for y in range(5, 12):
        for x in range(1 + (11 - y), 15 - (y - 5) // 2):
            img.putpixel((x, y), palette[1] if y < 7 else rng.choice(palette))
    for x in range(3, 14):
        img.putpixel((x, 11), dark)
    return img


def nugget(palette, dark):
    img = new()
    for (x, y) in [(6, 7), (7, 7), (8, 7), (5, 8), (6, 8), (7, 8), (8, 8), (9, 8), (6, 9), (7, 9), (8, 9)]:
        img.putpixel((x, y), rng.choice(palette))
    for (x, y) in [(5, 9), (9, 9), (6, 10), (7, 10), (8, 10)]:
        img.putpixel((x, y), dark)
    return img


def raw(palette, dark):
    img = new()
    for y in range(4, 13):
        for x in range(3, 13):
            if math.hypot(x - 8, y - 8.5) < 4.6 + rng.random():
                img.putpixel((x, y), rng.choice(palette + [dark]))
    return img


def ore(base, palette):
    img = new(base)
    for _ in range(7):
        x, y = rng.randrange(1, 14), rng.randrange(1, 14)
        for dx, dy in [(0, 0), (1, 0), (0, 1)]:
            img.putpixel((x + dx, y + dy), rng.choice(palette))
    return img


def metal_block(palette, dark):
    img = new(palette)
    frame(img, dark, palette[1], 1)
    for i in range(3, 13):
        img.putpixel((i, 8), dark)
    return img


def slimed(img):
    """A face with slime on it: see-through green over the middle, a brighter rim round it."""
    out = img.copy()
    for y in range(1, 15):
        for x in range(1, 15):
            r, g, b, a = out.getpixel((x, y))
            edge = x in (1, 14) or y in (1, 14)
            shine = (x + y) % 7 == 0
            sr, sg, sb = (150, 230, 120) if edge or shine else (100, 190, 80)
            k = 0.85 if edge else 0.65
            out.putpixel((x, y), (int(r * (1 - k) + sr * k), int(g * (1 - k) + sg * k), int(b * (1 - k) + sb * k), 255))
    return out


def spotted(img):
    """A face with a few spots of slime: some of a radial chassis's sides are sticky."""
    out = img.copy()
    for cx, cy in ((4, 4), (11, 5), (6, 11), (12, 12)):
        for y in range(cy - 1, cy + 2):
            for x in range(cx - 1, cx + 2):
                if abs(x - cx) + abs(y - cy) <= 1:
                    out.putpixel((x, y), (150, 230, 120, 255) if (x, y) == (cx, cy) else (100, 190, 80, 255))
    return out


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
    # The copper valve handle: a copper wheel with four spokes.
    valve_front = new(COPPER)
    disc(valve_front, 8, 8, 6, COPPER[1], COPPER_DARK)
    disc(valve_front, 8, 8, 4, (70, 70, 76))
    rect(valve_front, 7, 2, 9, 14, COPPER_DARK)
    rect(valve_front, 2, 7, 14, 9, COPPER_DARK)
    disc(valve_front, 8, 8, 2, COPPER[0], COPPER_DARK)
    save("valve_handle_front", valve_front)
    # Metal girder: two dark iron flanges along the edges joined by a lattice, open between.
    GIRDER = (70, 72, 78)
    GIRDER_LIGHT = (110, 112, 120)
    g_side = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(g_side, 0, 0, 16, 3, GIRDER)
    rect(g_side, 0, 13, 16, 16, GIRDER)
    rect(g_side, 0, 2, 16, 3, GIRDER_LIGHT)
    for i in range(3, 13):
        g_side.putpixel((i, i), GIRDER_LIGHT)
        g_side.putpixel((15 - i, i), GIRDER_LIGHT)
        g_side.putpixel((min(15, i + 1), i), GIRDER)
        g_side.putpixel((max(0, 14 - i), i), GIRDER)
    save("girder_side", g_side)
    g_end = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(g_end, 2, 2, 14, 5, GIRDER)
    rect(g_end, 2, 11, 14, 14, GIRDER)
    rect(g_end, 6, 5, 10, 11, GIRDER_LIGHT)
    save("girder_end", g_end)
    g_shaft = g_end.copy()
    disc(g_shaft, 8, 8, 3, (150, 150, 156), (90, 90, 96))
    save("girder_shaft_end", g_shaft)
    # The dyed valve handles: the same wheel in each dye colour.
    DYE_RGB = {"white": (240, 240, 240), "orange": (240, 130, 40), "magenta": (200, 80, 200), "light_blue": (110, 170, 230),
               "yellow": (240, 210, 60), "lime": (130, 200, 50), "pink": (240, 150, 180), "gray": (80, 80, 84),
               "light_gray": (160, 160, 160), "cyan": (40, 150, 160), "purple": (130, 60, 180), "blue": (60, 70, 170),
               "brown": (120, 80, 50), "green": (80, 110, 40), "red": (170, 50, 40), "black": (30, 30, 34)}
    for colour, rgb in DYE_RGB.items():
        dark = tuple(max(0, v - 60) for v in rgb)
        dv = new([rgb])
        disc(dv, 8, 8, 6, rgb, dark)
        disc(dv, 8, 8, 4, (70, 70, 76))
        rect(dv, 7, 2, 9, 14, dark)
        rect(dv, 2, 7, 14, 9, dark)
        disc(dv, 8, 8, 2, rgb, dark)
        save(f"{colour}_valve_handle_front", dv)
    valve_side = new(COPPER)
    rect(valve_side, 7, 0, 9, 16, COPPER_DARK)
    save("valve_handle_side", valve_side)
    motor_side = new([(110, 60, 120), (130, 70, 140), (96, 50, 104)])
    frame(motor_side, (70, 30, 80), MAGENTA, 1)
    save("motor_side", motor_side)

    save("speedometer_face", gauge("speed"))
    save("stressometer_face", gauge("stress"))

    # Materials of phase 3.
    save("crushed_raw_iron", crushed(IRON))
    save("crushed_raw_gold", crushed(GOLD))
    save("crushed_raw_copper", crushed(COPPER))
    save("crushed_raw_zinc", crushed(ZINC))
    save("raw_zinc", raw(ZINC, ZINC_DARK))
    save("zinc_ingot", ingot(ZINC, ZINC_DARK))
    save("zinc_nugget", nugget(ZINC, ZINC_DARK))
    save("copper_nugget", nugget(COPPER, COPPER_DARK))
    save("brass_ingot", ingot(BRASS, BRASS_DARK))
    save("brass_nugget", nugget(BRASS, BRASS_DARK))
    save("brass_sheet", sheet(BRASS, BRASS_DARK))
    save("experience_nugget", nugget([(160, 240, 60), (200, 255, 100), (120, 210, 40)], (60, 130, 20)))
    save("cinder_flour", flour([(150, 64, 56), (170, 80, 64), (128, 52, 48)]))
    save("powdered_obsidian", flour([(46, 30, 70), (60, 40, 90), (34, 22, 54)]))
    save("blaze_cake_base", flour([(236, 214, 160), (220, 196, 140), (200, 120, 60)]))
    save("blaze_cake", flour([(250, 170, 40), (255, 210, 80), (220, 110, 30)]))
    save("creative_blaze_cake", flour([(200, 90, 220), (240, 150, 250), (150, 60, 190)]))
    whisk = new()
    for y in range(2, 10):
        whisk.putpixel((8, y), SHAFT)
    for x in range(5, 12):
        for y in range(9, 15):
            if abs(x - 8) + abs(y - 11) in (2, 3):
                whisk.putpixel((x, y), IRON[0])
    save("whisk", whisk)
    save("zinc_ore", ore(STONE, ZINC))
    save("deepslate_zinc_ore", ore(DEEPSLATE, ZINC))
    save("zinc_block", metal_block(ZINC, ZINC_DARK))
    save("brass_block", metal_block(BRASS, BRASS_DARK))
    save("raw_zinc_block", ore(ZINC, [ZINC_DARK]))
    save("experience_block", metal_block([(150, 230, 60), (190, 250, 100), (110, 200, 40)], (60, 130, 20)))
    for name, pal in STONES.items():
        save(name, new(pal))
    # Crushing wheel: a stone wheel with a hub; its rim is rough andesite.
    wheel = new(ANDESITE)
    disc(wheel, 8, 8, 7, STONE[0], STONE[2])
    noise(wheel, STONE + ANDESITE, (3, 3, 13, 13))
    disc(wheel, 8, 8, 2.5, SHAFT, SHAFT_LIGHT)
    save("crushing_wheel_face", wheel)
    rim = new(STONE + ANDESITE)
    for x in range(0, 16, 3):
        rect(rim, x, 0, x + 1, 16, STONE[2])
    save("crushing_wheel_side", rim)
    # Mixer: casing with a shaft on top and the whisk showing below.
    mixer_side = casing()
    rect(mixer_side, 7, 8, 9, 16, SHAFT)
    rect(mixer_side, 5, 12, 11, 14, IRON[0])
    save("mixer_side", mixer_side)
    save("mixer_top", shaft_end())
    mixer_bottom = casing()
    disc(mixer_bottom, 8, 8, 4, IRON[2], IRON[0])
    save("mixer_bottom", mixer_bottom)
    # Basin: an andesite tub.
    basin_side = new(ANDESITE)
    frame(basin_side, (96, 98, 96), (150, 152, 148), 1)
    save("basin_side", basin_side)
    basin_top = new(ANDESITE)
    rect(basin_top, 2, 2, 14, 14, (60, 62, 60))
    save("basin_top", basin_top)
    # Blaze burner: an iron cage, empty or with a blaze inside.
    for state, inside in [("empty", BLACK), ("smouldering", (120, 60, 20)), ("kindled", (250, 160, 30)), ("seething", (90, 170, 250)), ("lit", (230, 110, 20)), ("lit_soul", (50, 190, 210))]:
        side = new([inside])
        if state != "empty":
            noise(side, [inside, (min(inside[0] + 40, 255), min(inside[1] + 40, 255), inside[2])], (4, 4, 12, 12))
        for x in range(0, 16, 4):
            rect(side, x, 0, x + 1, 16, IRON_DARK)
        rect(side, 0, 0, 16, 2, IRON_DARK)
        rect(side, 0, 14, 16, 16, IRON_DARK)
        save(f"blaze_burner_{state}", side)

    # Deployer: casing with a brass hand on its front and a shaft through its sides.
    hand_front = casing()
    rect(hand_front, 5, 4, 11, 12, BRASS[0])
    for x in (5, 7, 9):
        rect(hand_front, x, 2, x + 2, 5, BRASS[2])
    rect(hand_front, 5, 11, 11, 12, BRASS_DARK)
    save("deployer_front", hand_front)
    save("deployer_side", shaft_end())
    dback = casing()
    rect(dback, 4, 4, 12, 12, (60, 62, 60))
    disc(dback, 8, 8, 2, (200, 60, 60))
    save("deployer_back", dback)
    # Depot: an andesite plate on a casing.
    depot_top = new(ANDESITE)
    frame(depot_top, (96, 98, 96), (150, 152, 148), 1)
    rect(depot_top, 3, 3, 13, 13, (100, 102, 100))
    save("depot_top", depot_top)
    depot_side = casing()
    rect(depot_side, 0, 0, 16, 4, ANDESITE[2])
    save("depot_side", depot_side)
    # Brass hand, electron tube, rose quartz, sandpaper.
    bh = new()
    rect(bh, 5, 6, 11, 13, BRASS[0])
    for x in (5, 7, 9):
        rect(bh, x, 2, x + 2, 6, BRASS[1])
    rect(bh, 11, 7, 13, 10, BRASS[2])
    rect(bh, 6, 13, 10, 15, (110, 112, 110))
    save("brass_hand", bh)
    tube = new()
    disc(tube, 8, 6, 3.5, (240, 120, 140), (180, 70, 90))
    rect(tube, 6, 9, 10, 14, IRON[0])
    rect(tube, 6, 13, 10, 14, IRON_DARK)
    save("electron_tube", tube)
    ROSE = [(220, 90, 110), (240, 120, 140), (190, 60, 80)]
    rq = new()
    for y in range(3, 14):
        for x in range(3, 14):
            if abs(x - 8) + abs(y - 8) <= 5:
                rq.putpixel((x, y), rng.choice(ROSE))
    save("rose_quartz", rq)
    prq = new()
    for y in range(3, 14):
        for x in range(3, 14):
            if abs(x - 8) + abs(y - 8) <= 5:
                prq.putpixel((x, y), ROSE[1] if (x + y) % 3 else (255, 190, 200))
    save("polished_rose_quartz", prq)
    # Rose quartz blocks: a speckled block, big tiles and small tiles.
    rqb = new(ROSE[0])
    for y in range(16):
        for x in range(16):
            if rng.random() < 0.35:
                rqb.putpixel((x, y), rng.choice(ROSE))
    save("rose_quartz_block", rqb)
    for name, step in (("rose_quartz_tiles", 8), ("small_rose_quartz_tiles", 4)):
        t = new(ROSE[1])
        for y in range(16):
            for x in range(16):
                if x % step == 0 or y % step == 0:
                    t.putpixel((x, y), ROSE[2])
                elif (x % step == 1 or y % step == 1):
                    t.putpixel((x, y), (255, 170, 185))
        save(name, t)
    # Chute: an iron pipe, open at both ends.
    chute_side = new(IRON)
    for y in (0, 1, 14, 15):
        rect(chute_side, 0, y, 16, y + 1, IRON_DARK)
    rect(chute_side, 3, 2, 4, 14, IRON[2])
    save("chute_side", chute_side)
    chute_top = new(IRON)
    frame(chute_top, IRON_DARK, IRON[1], 2)
    rect(chute_top, 3, 3, 13, 13, (40, 40, 42))
    save("chute_top", chute_top)
    smart = chute_side.copy()
    rect(smart, 0, 0, 16, 3, BRASS[1])
    rect(smart, 0, 13, 16, 16, BRASS[1])
    rect(smart, 6, 6, 10, 10, BRASS[2])
    save("smart_chute_side", smart)
    # Funnels: a casing ring around a dark mouth with flaps.
    for name, pal, dark in [("andesite_funnel", ANDESITE, CASING_EDGE), ("brass_funnel", BRASS, BRASS_DARK)]:
        front = new(pal)
        frame(front, dark, pal[1], 2)
        rect(front, 3, 3, 13, 13, (30, 30, 32))
        for y in range(4, 12, 3):
            rect(front, 4, y, 12, y + 1, (70, 50, 36))
        save(name + "_front", front)
        side = new(pal)
        rect(side, 0, 0, 16, 3, dark)
        rect(side, 0, 13, 16, 16, dark)
        save(name + "_side", side)
    # Weighted ejector: a depot plate on a spring, an arrow on its front.
    ej_top = new(ANDESITE)
    frame(ej_top, CASING_EDGE, CASING_EDGE_LIGHT, 1)
    rect(ej_top, 3, 3, 13, 13, BRASS[0])
    rect(ej_top, 4, 4, 12, 12, BRASS[2])
    save("ejector_top", ej_top)
    ej_front = casing()
    for i in range(5):
        rect(ej_front, 8 - i, 4 + i, 8 + i, 5 + i, BRASS[1])
    rect(ej_front, 7, 9, 9, 13, BRASS[1])
    save("ejector_front", ej_front)
    for name, pal in [("sand_paper", [(220, 206, 160), (232, 220, 176), (204, 190, 144)]), ("red_sand_paper", [(200, 110, 60), (216, 126, 72), (184, 96, 50)])]:
        paper = new()
        noise(paper, pal, (3, 2, 13, 14))
        rect(paper, 3, 2, 13, 3, (240, 240, 236))
        save(name, paper)
    # Mechanical belt: dark rubber with treads across it, and a pulley's hub on its sides.
    RUBBER = [(46, 46, 50), (54, 54, 58), (40, 40, 44)]
    belt_top = new(RUBBER)
    for y in range(1, 16, 4):
        rect(belt_top, 1, y, 15, y + 1, (70, 70, 76))
    rect(belt_top, 0, 0, 1, 16, (30, 30, 32))
    rect(belt_top, 15, 0, 16, 16, (30, 30, 32))
    save("belt_top", belt_top)
    # The same on its way, a pixel further in each picture of the column: to the top (the way the
    # block faces) and back.
    for name, way in (("belt_top_ahead", 1), ("belt_top_back", -1)):
        column = Image.new("RGBA", (16, 256))
        for i in range(16):
            for y in range(16):
                column.paste(belt_top.crop((0, (y + way * i) % 16, 16, (y + way * i) % 16 + 1)), (0, i * 16 + y))
        save(name, column)
    belt_side = new(ANDESITE)
    rect(belt_side, 0, 3, 16, 13, RUBBER[1])
    rect(belt_side, 0, 3, 16, 4, (30, 30, 32))
    rect(belt_side, 0, 12, 16, 13, (30, 30, 32))
    save("belt_side", belt_side)
    pulley = new(ANDESITE)
    rect(pulley, 0, 3, 16, 13, RUBBER[1])
    disc(pulley, 8, 8, 4, SHAFT, SHAFT_LIGHT)
    disc(pulley, 8, 8, 1, HOLE)
    save("belt_pulley_side", pulley)
    connector = new()
    disc(connector, 8, 8, 6, RUBBER[1], (30, 30, 32))
    disc(connector, 8, 8, 3, (30, 30, 32))
    disc(connector, 8, 8, 2, (0, 0, 0, 0))
    save("belt_connector", connector)
    # Item vault: a blue-grey iron box with riveted bands, and a hatch on its ends.
    VAULT = [(78, 90, 112), (88, 100, 122), (70, 82, 102)]
    for name in ("item_vault_side", "item_vault_top", "item_vault_end"):
        img = new(VAULT)
        frame(img, (50, 58, 72), (110, 120, 140), 2)
        if name == "item_vault_side":
            rect(img, 0, 7, 16, 9, (50, 58, 72))
        if name == "item_vault_top":
            rect(img, 7, 0, 9, 16, (50, 58, 72))
        if name == "item_vault_end":
            disc(img, 8, 8, 4, GOLD[2], GOLD_DARK)
            disc(img, 8, 8, 1, HOLE)
        for x, y in ((3, 3), (12, 3), (3, 12), (12, 12)):
            img.putpixel((x, y), (150, 160, 176))
        save(name, img)
    # Brass casing: the andesite casing's frame on a dark wooden face, in brass.
    brass_casing = new(WOOD)
    frame(brass_casing, BRASS_DARK, BRASS[1], 2)
    save("brass_casing", brass_casing)
    # Mechanical arm: a brass casing base with a turntable on top and the arm's joint.
    arm_side = new(WOOD)
    frame(arm_side, BRASS_DARK, BRASS[1], 2)
    rect(arm_side, 0, 0, 16, 5, BRASS[2])
    rect(arm_side, 0, 4, 16, 5, BRASS_DARK)
    rect(arm_side, 6, 0, 10, 4, BRASS[0])
    save("arm_side", arm_side)
    arm_top = new(WOOD)
    frame(arm_top, BRASS_DARK, BRASS[1], 2)
    disc(arm_top, 8, 8, 5, BRASS[0], BRASS_DARK)
    rect(arm_top, 6, 2, 10, 14, BRASS[2])
    disc(arm_top, 8, 8, 2, SHAFT, SHAFT_LIGHT)
    save("arm_top", arm_top)
    # Andesite tunnel: a casing arch with a dark opening on its sides.
    tunnel_side = casing()
    rect(tunnel_side, 3, 6, 13, 16, HOLE)
    rect(tunnel_side, 3, 6, 13, 7, (60, 60, 62))
    save("andesite_tunnel_side", tunnel_side)
    tunnel_top = casing()
    rect(tunnel_top, 6, 2, 10, 14, ANDESITE[3])
    save("andesite_tunnel_top", tunnel_top)
    # Brass tunnel: the same arch in brass casing.
    btunnel_side = new(WOOD)
    frame(btunnel_side, BRASS_DARK, BRASS[1], 2)
    rect(btunnel_side, 3, 6, 13, 16, HOLE)
    rect(btunnel_side, 3, 6, 13, 7, BRASS_DARK)
    save("brass_tunnel_side", btunnel_side)
    btunnel_top = new(WOOD)
    frame(btunnel_top, BRASS_DARK, BRASS[1], 2)
    rect(btunnel_top, 6, 2, 10, 14, BRASS[0])
    save("brass_tunnel_top", btunnel_top)
    # Precision mechanism: a gold plate with cogs and a brass ring.
    pm = new()
    disc(pm, 8, 8, 7, GOLD[2], GOLD_DARK)
    disc(pm, 5, 6, 3, BRASS[0], BRASS_DARK)
    disc(pm, 10, 10, 3, IRON[0], IRON_DARK)
    disc(pm, 5, 6, 1, HOLE)
    disc(pm, 10, 10, 1, HOLE)
    save("precision_mechanism", pm)
    # Incomplete precision mechanism: the plate with only one cog on it yet.
    ipm = new()
    disc(ipm, 8, 8, 7, GOLD[2], GOLD_DARK)
    disc(ipm, 5, 6, 3, BRASS[0], BRASS_DARK)
    disc(ipm, 5, 6, 1, HOLE)
    save("incomplete_precision_mechanism", ipm)
    # Incomplete track: a stone sleeper with one iron rail on it.
    itrack = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(itrack, 1, 7, 15, 11, (150, 150, 150))
    rect(itrack, 1, 10, 15, 11, (110, 110, 110))
    rect(itrack, 4, 5, 6, 8, (190, 190, 196))
    save("incomplete_track", itrack)
    # Obsidian sheets: a dark purple sheet, rough before pressing, with a rim after.
    OBS = [(52, 34, 78), (64, 44, 94), (40, 26, 62)]
    save("unprocessed_obsidian_sheet", sheet(OBS, (28, 18, 44)))
    sturdy = sheet(OBS, (28, 18, 44))
    for i in range(2, 14):
        sturdy.putpixel((i, 3), (110, 90, 140))
        sturdy.putpixel((2, min(i + 1, 12)), (110, 90, 140))
    save("sturdy_sheet", sturdy)
    # Mechanical crafter: brass casing with the slot on its front, a cog's teeth round its
    # sides and a plain back.
    cf = new(WOOD)
    frame(cf, BRASS_DARK, BRASS[1], 2)
    rect(cf, 4, 4, 12, 12, BRASS_DARK)
    rect(cf, 5, 5, 11, 11, HOLE)
    save("crafter_front", cf)
    cs = new(WOOD)
    frame(cs, BRASS_DARK, BRASS[1], 2)
    rect(cs, 0, 6, 16, 10, WOOD_DARK)
    for x in range(1, 16, 3):
        rect(cs, x, 6, x + 2, 10, WOOD[1])
    save("crafter_side", cs)
    cb = new(WOOD)
    frame(cb, BRASS_DARK, BRASS[1], 2)
    disc(cb, 8, 8, 3, BRASS[0], BRASS_DARK)
    save("crafter_back", cb)
    # Crafter slot cover: a small brass plate.
    cover = new()
    rect(cover, 3, 3, 13, 13, BRASS[0])
    noise(cover, BRASS, (4, 4, 12, 12))
    for i in range(3, 13):
        cover.putpixel((i, 12), BRASS_DARK)
        cover.putpixel((12, i), BRASS_DARK)
    save("crafter_slot_cover", cover)
    # Redstone link: a brass plate with two frequency slots and a redstone dot.
    lf = new(WOOD)
    frame(lf, BRASS_DARK, BRASS[1], 2)
    rect(lf, 3, 4, 7, 8, HOLE)
    rect(lf, 9, 4, 13, 8, HOLE)
    disc(lf, 8, 11, 2, RED, (120, 20, 20))
    save("redstone_link_front", lf)
    ls = new(WOOD)
    frame(ls, BRASS_DARK, BRASS[1], 2)
    rect(ls, 2, 7, 14, 9, RED)
    save("redstone_link_side", ls)
    # Analog lever: andesite casing with a lever and a dial.
    al = casing()
    disc(al, 8, 8, 5, ANDESITE[3], SHAFT)
    rect(al, 7, 3, 9, 9, WOOD_DARK)
    disc(al, 8, 3, 1, RED)
    save("analog_lever_front", al)
    # Threshold switch: a gauge with a redstone bar.
    ts = new(WOOD)
    frame(ts, BRASS_DARK, BRASS[1], 2)
    rect(ts, 4, 3, 12, 13, HOLE)
    for i, y in enumerate(range(11, 3, -2)):
        rect(ts, 5, y, 11, y + 1, RED if i < 2 else (70, 30, 30))
    save("threshold_switch_front", ts)
    # Smart observer: an observer's face in brass, with a filter slot.
    so = new(WOOD)
    frame(so, BRASS_DARK, BRASS[1], 2)
    rect(so, 3, 4, 13, 9, HOLE)
    disc(so, 5, 6, 1, RED)
    disc(so, 10, 6, 1, RED)
    rect(so, 6, 11, 10, 14, ANDESITE[0])
    save("smart_observer_front", so)
    # Mechanical piston: andesite casing round a wooden head plate; the shaft through its
    # sides; extension poles are wooden rods with iron bands.
    SLIME = [(110, 190, 90), (128, 210, 104), (96, 170, 78)]
    ps = casing()
    rect(ps, 2, 2, 14, 5, WOOD[0])
    noise(ps, WOOD, (2, 2, 14, 5))
    save("piston_side", ps)
    save("piston_back", shaft_end())
    for name, plate in (("piston_front", WOOD), ("sticky_piston_front", SLIME)):
        pf = casing()
        rect(pf, 3, 3, 13, 13, plate[0])
        noise(pf, plate, (3, 3, 13, 13))
        disc(pf, 8, 8, 2, IRON_DARK)
        save(name, pf)
    pole = new()
    rect(pole, 0, 0, 16, 16, HOLE)
    rect(pole, 5, 0, 11, 16, WOOD[0])
    noise(pole, WOOD, (6, 0, 10, 16))
    for y in (2, 13):
        rect(pole, 5, y, 11, y + 1, IRON_DARK)
    save("pole_side", pole)
    pe = new()
    rect(pe, 0, 0, 16, 16, HOLE)
    disc(pe, 8, 8, 3, WOOD[0], IRON_DARK)
    save("pole_end", pe)
    ph = new(WOOD)
    frame(ph, IRON_DARK, IRON[2], 1)
    disc(ph, 8, 8, 2, IRON_DARK)
    save("piston_head", ph)
    # Chassis: wooden frames, the secondary one with darker boards; the radial one round.
    for name, board in (("linear_chassis_side", WOOD), ("secondary_chassis_side", [(120, 86, 50), (134, 98, 58), (106, 76, 44)])):
        img = new(board)
        frame(img, WOOD_DARK, CASING_EDGE_LIGHT, 2)
        for i in range(2, 14):
            img.putpixel((i, i), WOOD_DARK)
            img.putpixel((15 - i, i), WOOD_DARK)
        save(name, img)
    le = new(WOOD)
    frame(le, WOOD_DARK, CASING_EDGE_LIGHT, 2)
    rect(le, 5, 5, 11, 11, WOOD_DARK)
    save("linear_chassis_end", le)
    rs = new(WOOD)
    frame(rs, WOOD_DARK, CASING_EDGE_LIGHT, 2)
    for y in range(3, 13, 3):
        rect(rs, 2, y, 14, y + 1, WOOD_DARK)
    save("radial_chassis_side", rs)
    re = new(WOOD)
    frame(re, WOOD_DARK, CASING_EDGE_LIGHT, 2)
    disc(re, 8, 8, 4, WOOD[1], WOOD_DARK)
    save("radial_chassis_end", re)
    # A sticky chassis side (slime ball on it): green slime over the face.
    for name, img in (("linear_chassis_end", le), ("radial_chassis_side", rs)):
        save(name + "_sticky", slimed(img))
    save("radial_chassis_side_spotted", spotted(rs))
    # Bearings: a wooden turntable face on andesite casing; the windmill's in brass-edged
    # wood with spokes.
    bf = casing()
    disc(bf, 8, 8, 6, WOOD[0], WOOD_DARK)
    noise(bf, WOOD, (4, 4, 12, 12))
    disc(bf, 8, 8, 2, IRON_DARK)
    save("bearing_front", bf)
    bs = casing()
    rect(bs, 2, 2, 14, 4, WOOD[0])
    save("bearing_side", bs)
    wf = casing()
    disc(wf, 8, 8, 6, WOOD[1], WOOD_DARK)
    for i in range(2, 15):
        wf.putpixel((i, 8), WOOD_DARK)
        wf.putpixel((8, i), WOOD_DARK)
    disc(wf, 8, 8, 1, IRON_DARK)
    save("windmill_front", wf)
    # Clockwork bearing: a brass face with hour marks, on brass casing.
    cf = casing()
    disc(cf, 8, 8, 6, BRASS[0], BRASS_DARK)
    for (x, y) in [(8, 3), (13, 8), (8, 13), (3, 8)]:
        cf.putpixel((x, y), IRON_DARK)
    disc(cf, 8, 8, 1, IRON_DARK)
    save("clockwork_front", cf)
    cs = casing()
    rect(cs, 2, 2, 14, 4, BRASS[0])
    save("clockwork_side", cs)
    # Sails: a wooden frame, with dyed canvas.
    sf = new()
    rect(sf, 0, 0, 16, 16, HOLE)
    frame(sf, WOOD_DARK, WOOD[0], 2)
    for i in range(2, 14, 4):
        rect(sf, i, 2, i + 1, 14, WOOD[2])
    save("sail_frame", sf)
    DYES = {"white": (236, 236, 236), "orange": (240, 118, 20), "magenta": (190, 70, 180), "light_blue": (60, 176, 218),
            "yellow": (248, 198, 40), "lime": (112, 186, 26), "pink": (236, 140, 170), "gray": (64, 68, 72),
            "light_gray": (142, 142, 134), "cyan": (22, 138, 146), "purple": (122, 42, 172), "blue": (52, 56, 160),
            "brown": (114, 72, 40), "green": (84, 110, 28), "red": (160, 40, 34), "black": (24, 24, 28)}
    for color, rgb in DYES.items():
        img = new([rgb, tuple(min(255, v + 14) for v in rgb), tuple(max(0, v - 14) for v in rgb)])
        frame(img, WOOD_DARK, WOOD[0], 1)
        save(f"{color}_sail", img)
        # Seat side: the dyed cushion over a wooden base.
        st = new([rgb, tuple(min(255, v + 14) for v in rgb), tuple(max(0, v - 14) for v in rgb)])
        rect(st, 0, 12, 16, 16, WOOD[0])
        rect(st, 0, 12, 16, 13, WOOD_DARK)
        save(f"{color}_seat", st)
    # Elevator pulley: brass casing with a coiled belt; the belt; contacts.
    save("elevator_pulley_end", shaft_end())
    eside = brass_casing.copy()
    for y in range(3, 13, 2):
        rect(eside, 3, y, 13, y + 1, (60, 60, 66) if y % 4 == 1 else (40, 40, 46))
    save("elevator_pulley_side", eside)
    belt_img = new()
    rect(belt_img, 0, 0, 16, 16, HOLE)
    rect(belt_img, 4, 0, 12, 16, (50, 50, 56))
    save("elevator_belt", belt_img)
    cfront = casing()
    rect(cfront, 4, 4, 12, 12, RED)
    rect(cfront, 6, 6, 10, 10, (240, 80, 70))
    save("contact_front", cfront)
    cside = casing()
    rect(cside, 4, 2, 12, 4, RED)
    save("contact_side", cside)
    efront = brass_casing.copy()
    rect(efront, 4, 4, 12, 12, RED)
    rect(efront, 7, 5, 9, 11, (250, 220, 120))
    save("elevator_contact_front", efront)
    eside2 = brass_casing.copy()
    rect(eside2, 4, 2, 12, 4, RED)
    save("elevator_contact_side", eside2)
    # Cart assembler: andesite casing with iron rails across the top.
    ct = casing()
    for x in (4, 11):
        rect(ct, x, 1, x + 1, 15, IRON[0])
    for y in range(2, 15, 3):
        rect(ct, 3, y, 13, y + 1, WOOD_DARK)
    save("cart_assembler_top", ct)
    csd = casing()
    rect(csd, 1, 2, 15, 4, IRON_DARK)
    rect(csd, 6, 8, 10, 12, RED)
    save("cart_assembler_side", csd)
    # Display link: brass casing with a screen and an antenna; display board: dark flaps.
    dl = brass_casing.copy()
    rect(dl, 3, 5, 13, 13, (30, 34, 40))
    rect(dl, 4, 6, 12, 8, (120, 200, 230))
    rect(dl, 7, 1, 9, 5, IRON_DARK)
    save("display_link_front", dl)
    dls = brass_casing.copy()
    rect(dls, 2, 6, 14, 10, (30, 34, 40))
    save("display_link_side", dls)
    db = new([(24, 24, 28), (32, 32, 36), (18, 18, 22)])
    for x in range(0, 16, 4):
        rect(db, x, 0, x + 1, 16, (60, 60, 66))
    rect(db, 0, 7, 16, 8, (60, 60, 66))
    save("display_board_front", db)
    dbs = casing()
    rect(dbs, 0, 0, 16, 2, IRON_DARK)
    save("display_board_side", dbs)
    # Trains: track (sleepers and rails), train casing, station, bogey, controls.
    tt = new()
    rect(tt, 0, 0, 16, 16, HOLE)
    for y in range(1, 16, 4):
        rect(tt, 1, y, 15, y + 2, WOOD[2])
    for x in (3, 12):
        rect(tt, x, 0, x + 1, 16, IRON[0])
    save("track_top", tt)
    ts = new()
    rect(ts, 0, 0, 16, 16, HOLE)
    rect(ts, 0, 8, 16, 16, WOOD[2])
    rect(ts, 0, 8, 16, 9, IRON[0])
    save("track_side", ts)
    rc = new([(54, 58, 66), (64, 68, 76), (44, 48, 56)])
    frame(rc, (30, 32, 38), (90, 94, 104), 1)
    save("railway_casing", rc)
    st = rc.copy()
    rect(st, 4, 4, 12, 12, (230, 230, 230))
    rect(st, 5, 5, 11, 11, RED)
    save("station_top", st)
    ss = rc.copy()
    rect(ss, 3, 3, 13, 7, (230, 230, 230))
    save("station_side", ss)
    bs = rc.copy()
    disc(bs, 4, 11, 3, IRON_DARK)
    disc(bs, 12, 11, 3, IRON_DARK)
    save("bogey_side", bs)
    lb = rc.copy()
    disc(lb, 8, 9, 6, IRON_DARK)
    disc(lb, 8, 9, 2, (90, 94, 104))
    save("large_bogey_side", lb)
    cf = rc.copy()
    rect(cf, 3, 3, 13, 9, (30, 34, 40))
    rect(cf, 4, 4, 8, 6, (120, 200, 230))
    rect(cf, 10, 10, 12, 15, IRON[0])
    save("controls_front", cf)
    save("controls_side", rc.copy())
    ctp = rc.copy()
    rect(ctp, 7, 3, 9, 13, IRON[0])
    save("controls_top", ctp)
    # Diving gear: copper or netherite backtank (tanks with a gauge), helmet with a round
    # window, heavy boots; and the placed backtank's sides and top.
    def gear(base, dark, kind):
        g = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
        if kind == "tank":
            rect(g, 3, 2, 7, 15, base)
            rect(g, 9, 2, 13, 15, base)
            rect(g, 3, 2, 13, 4, dark)
            disc(g, 8, 8, 2, (230, 230, 230))
        elif kind == "helmet":
            rect(g, 3, 3, 13, 13, base)
            rect(g, 3, 12, 13, 14, dark)
            disc(g, 8, 8, 3, (120, 190, 220))
        else:
            rect(g, 3, 6, 7, 14, base)
            rect(g, 9, 6, 13, 14, base)
            rect(g, 2, 12, 7, 15, dark)
            rect(g, 9, 12, 14, 15, dark)
        return g
    for metal, base, dark in (("copper", (196, 112, 72), (130, 70, 45)), ("netherite", (76, 70, 76), (40, 36, 40))):
        save(f"{metal}_backtank", gear(base, dark, "tank"))
        save(f"{metal}_diving_helmet", gear(base, dark, "helmet"))
        save(f"{metal}_diving_boots", gear(base, dark, "boots"))
        side = Image.new("RGBA", (16, 16), dark + (255,))
        rect(side, 1, 1, 7, 16, base)
        rect(side, 9, 1, 15, 16, base)
        disc(side, 8, 6, 2, (230, 230, 230))
        top = Image.new("RGBA", (16, 16), dark + (255,))
        disc(top, 4, 8, 3, base)
        disc(top, 12, 8, 3, base)
        prefix = "" if metal == "copper" else "netherite_"
        save(f"{prefix}backtank_side", side)
        save(f"{prefix}backtank_top", top)
    # Extendo grip: a long scissor arm with a brass grabber at the end.
    eg = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for i in range(1, 12):
        rect(eg, i, 15 - i - 1, i + 1, 15 - i, (110, 80, 50) if i % 2 else (150, 110, 70))
    rect(eg, 11, 1, 15, 5, (200, 160, 60))
    rect(eg, 12, 2, 14, 4, (90, 70, 30))
    save("extendo_grip", eg)
    # Toolbox: a brass box (the lid takes the dye colour of the sail texture) with a latch.
    tb = Image.new("RGBA", (16, 16), (170, 130, 50, 255))
    rect(tb, 0, 0, 16, 4, (120, 90, 35))
    rect(tb, 0, 12, 16, 16, (120, 90, 35))
    save("toolbox_side", tb)
    tf = tb.copy()
    rect(tf, 6, 3, 10, 8, (210, 200, 180))
    rect(tf, 7, 4, 9, 6, (80, 70, 60))
    save("toolbox_front", tf)
    # Schematics: blue paper (empty, or with a white plan), a quill on it; the table (a
    # sloped desk of planks) and the cannon (a dark barrel on andesite).
    def paper(drawn, quill=False):
        p = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
        rect(p, 2, 3, 14, 14, (60, 110, 190))
        rect(p, 2, 3, 4, 14, (40, 80, 150))
        if drawn:
            rect(p, 6, 6, 12, 7, (230, 240, 255))
            rect(p, 6, 6, 7, 12, (230, 240, 255))
            rect(p, 6, 11, 12, 12, (230, 240, 255))
            rect(p, 11, 6, 12, 12, (230, 240, 255))
        if quill:
            for i in range(6):
                rect(p, 9 + i // 2, 1 + i, 11 + i // 2, 2 + i, (245, 245, 240))
        return p
    save("empty_schematic", paper(False))
    save("schematic", paper(True))
    save("schematic_and_quill", paper(True, True))
    st = Image.new("RGBA", (16, 16), (150, 105, 60, 255))
    rect(st, 0, 0, 16, 3, (110, 75, 40))
    save("schematic_table_side", st)
    stt = Image.new("RGBA", (16, 16), (150, 105, 60, 255))
    rect(stt, 2, 2, 14, 14, (60, 110, 190))
    save("schematic_table_top", stt)
    sc = casing()
    rect(sc, 3, 0, 13, 16, (50, 50, 56))
    save("schematicannon_side", sc)
    sct = casing()
    disc(sct, 8, 8, 5, (50, 50, 56))
    disc(sct, 8, 8, 3, (20, 20, 24))
    save("schematicannon_top", sct)
    # Clipboard: a wooden board with a clip and lines of writing.
    cb = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(cb, 3, 2, 13, 15, (150, 105, 60))
    rect(cb, 4, 4, 12, 14, (235, 230, 215))
    rect(cb, 6, 1, 10, 4, (160, 160, 170))
    for y in (6, 8, 10, 12):
        rect(cb, 5, y, 11, y + 1, (90, 90, 100))
    save("clipboard", cb)
    # Train schedule: a rolled paper timetable with a red track line and stops.
    ts = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(ts, 3, 2, 13, 14, (232, 222, 196))
    rect(ts, 2, 1, 14, 3, (190, 170, 130))
    rect(ts, 2, 13, 14, 15, (190, 170, 130))
    rect(ts, 7, 3, 9, 13, (170, 50, 45))
    for y in (5, 8, 11):
        rect(ts, 5, y, 11, y + 1, (60, 60, 70))
    save("schedule", ts)
    # Minecart contraption: a cart with a crate of andesite casing riding it.
    mc = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(mc, 1, 9, 15, 14, (110, 110, 118))
    rect(mc, 2, 10, 14, 13, (70, 70, 78))
    disc(mc, 4, 14, 1, (40, 40, 44))
    disc(mc, 12, 14, 1, (40, 40, 44))
    rect(mc, 4, 2, 12, 9, (160, 150, 130))
    rect(mc, 5, 3, 11, 8, (120, 110, 95))
    save("minecart_contraption", mc)
    # Minecart coupling: two andesite hooks joined by an iron bar, corner to corner.
    cp = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for i in range(4, 12):
        rect(cp, i, 15 - i - 1, i + 1, 15 - i, (190, 190, 196))
    disc(cp, 3, 12, 2, (150, 146, 128))
    disc(cp, 12, 3, 2, (150, 146, 128))
    disc(cp, 3, 12, 1, (0, 0, 0, 0))
    disc(cp, 12, 3, 1, (0, 0, 0, 0))
    save("minecart_coupling", cp)
    # List filter: a brass frame round a mesh.
    fl = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(fl, 2, 2, 14, 14, (200, 160, 60))
    rect(fl, 4, 4, 12, 12, (60, 60, 70))
    for i in range(4, 12, 2):
        rect(fl, i, 4, i + 1, 12, (150, 150, 160))
        rect(fl, 4, i, 12, i + 1, (150, 150, 160))
    save("filter", fl)
    # Attribute filter: an iron frame round a mesh with a dot in it.
    af = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(af, 2, 2, 14, 14, (170, 170, 178))
    rect(af, 4, 4, 12, 12, (60, 60, 70))
    for i in range(4, 12, 2):
        rect(af, i, 4, i + 1, 12, (110, 110, 120))
    rect(af, 6, 6, 10, 10, (90, 180, 220))
    save("attribute_filter", af)
    rs = casing()
    disc(rs, 8, 10, 5, (100, 100, 106), IRON_DARK)
    save("roller_side", rs)
    rf = casing()
    rect(rf, 1, 6, 15, 15, (100, 100, 106))
    for x in range(2, 14, 3):
        rect(rf, x, 6, x + 1, 15, IRON_DARK)
    save("roller_front", rf)
    pf = new(WOOD)
    frame(pf, WOOD_DARK, WOOD[0], 1)
    rect(pf, 3, 4, 13, 7, BLACK)
    rect(pf, 4, 10, 12, 13, (170, 170, 178))
    save("postbox_front", pf)
    pt = new(WOOD)
    frame(pt, WOOD_DARK, WOOD[0], 1)
    rect(pt, 2, 2, 14, 14, ANDESITE[1])
    save("postbox_top", pt)
    # Brass diodes and latches seen from above: a plate with a torch and an arrow.
    DRED = (200, 40, 36)
    def diode(name, plate, marks):
        img = new(plate)
        frame(img, IRON_DARK, plate[0], 1)
        rect(img, 7, 2, 9, 5, DRED)       # front torch
        rect(img, 6, 11, 10, 14, (90, 90, 96))  # back input
        for (x0, y0, x1, y1, col) in marks:
            rect(img, x0, y0, x1, y1, col)
        save(name, img)
    diode("pulse_repeater_top", BRASS, [(7, 6, 9, 10, DRED)])
    diode("pulse_extender_top", BRASS, [(5, 7, 11, 9, DRED)])
    diode("pulse_timer_top", BRASS, [(5, 6, 11, 10, (40, 40, 44)), (7, 7, 9, 9, DRED)])
    diode("powered_latch_top", ANDESITE, [(2, 7, 5, 9, (90, 90, 96)), (11, 7, 14, 9, (90, 90, 96)), (7, 6, 9, 10, DRED)])
    diode("toggle_latch_top", ANDESITE, [(6, 6, 10, 10, (40, 40, 44)), (7, 7, 9, 9, DRED)])
    lamp = new([(150, 70, 90), (170, 86, 104), (130, 56, 76)])
    frame(lamp, (90, 40, 56), (120, 56, 70), 1)
    save("rose_quartz_lamp", lamp)
    lit = new([(255, 140, 170), (255, 170, 190), (240, 120, 150)])
    frame(lit, (200, 80, 110), (230, 110, 140), 1)
    save("rose_quartz_lamp_lit", lit)
    rp = casing()
    rect(rp, 2, 2, 14, 14, (168, 128, 82))
    rect(rp, 2, 7, 14, 9, (120, 88, 54))
    rect(rp, 7, 2, 9, 14, (120, 88, 54))
    rect(rp, 5, 5, 11, 11, BRASS[0])
    save("repackager_side", rp)
    fg = casing()
    disc(fg, 8, 8, 6, (230, 226, 210), BRASS[2])
    rect(fg, 7, 4, 9, 9, DRED)
    save("factory_gauge_front", fg)
    fs = casing()
    rect(fs, 0, 6, 16, 10, BRASS[1])
    save("factory_gauge_side", fs)
    for name, col in (("controls_on", (60, 190, 70)), ("controls_off", (200, 50, 40))):
        img = casing()
        rect(img, 3, 3, 13, 13, (40, 40, 44))
        rect(img, 5, 6, 11, 10, col)
        save(name, img)
    # Linked controller: a brass pad with a D-pad and two buttons.
    lc = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    rect(lc, 1, 4, 15, 13, (200, 160, 60))
    rect(lc, 1, 11, 15, 13, (150, 110, 40))
    rect(lc, 3, 7, 7, 9, (50, 45, 40))
    rect(lc, 4, 6, 6, 10, (50, 45, 40))
    disc(lc, 11, 7, 1, (200, 40, 40))
    disc(lc, 12, 9, 1, (40, 40, 200))
    save("linked_controller", lc)
    # Wand of symmetry: a dark rod with a glowing blue crystal on top.
    ws = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for i in range(2, 11):
        rect(ws, i, 15 - i - 1, i + 2, 15 - i + 1, (70, 60, 80))
    rect(ws, 10, 2, 14, 6, (90, 200, 240))
    rect(ws, 11, 3, 13, 5, (200, 245, 255))
    save("wand_of_symmetry", ws)
    # Potato cannon: a copper barrel on a brass grip, held diagonally.
    pc = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for i in range(3, 14):
        rect(pc, i - 1, 15 - i - 1, i + 2, 15 - i + 2, (196, 120, 70))
    for i in range(11, 15):
        rect(pc, i - 1, 15 - i - 1, i + 1, 15 - i + 1, (60, 40, 30))
    rect(pc, 2, 11, 6, 15, (200, 160, 60))
    rect(pc, 6, 8, 8, 10, (230, 200, 90))
    save("potato_cannon", pc)
    # Sticker: andesite casing with a slime pad, flat or pushed out.
    sti = casing()
    rect(sti, 4, 4, 12, 12, (70, 120, 60))
    save("sticker_in", sti)
    sto = casing()
    rect(sto, 2, 2, 14, 14, (110, 200, 90))
    rect(sto, 5, 5, 11, 11, (150, 230, 120))
    save("sticker_out", sto)
    # Train signal: a lamp on train casing, green or red.
    for name, lamp in (("signal_green", (60, 220, 90)), ("signal_red", (230, 50, 40))):
        sg = rc.copy()
        rect(sg, 4, 2, 12, 14, (24, 24, 28))
        disc(sg, 8, 8, 3, lamp)
        save(name, sg)
    sgs = rc.copy()
    rect(sgs, 6, 0, 10, 16, (40, 42, 48))
    save("signal_side", sgs)
    # Train observer: casing with a pressure plate and a red eye.
    to = rc.copy()
    rect(to, 2, 2, 14, 14, (150, 150, 156))
    rect(to, 6, 6, 10, 10, RED)
    save("track_observer_top", to)
    tos = rc.copy()
    rect(tos, 0, 0, 16, 3, (150, 150, 156))
    save("track_observer_side", tos)
    # Rope pulley: andesite casing with a coil of rope; rope; the magnet.
    pe = shaft_end()
    save("pulley_end", pe)
    pside = casing()
    for y in range(3, 13, 2):
        rect(pside, 3, y, 13, y + 1, (150, 120, 80) if y % 4 == 1 else (120, 94, 60))
    save("pulley_side", pside)
    rope = new()
    rect(rope, 0, 0, 16, 16, HOLE)
    for y in range(16):
        rect(rope, 6, y, 10, y + 1, (150, 120, 80) if (y // 2) % 2 else (120, 94, 60))
    save("rope", rope)
    ms = new()
    rect(ms, 2, 0, 14, 16, IRON[0])
    rect(ms, 2, 10, 14, 16, RED)
    rect(ms, 6, 0, 10, 4, (150, 120, 80))
    save("pulley_magnet_side", ms)
    mb = new()
    rect(mb, 0, 0, 16, 16, RED)
    frame(mb, IRON_DARK, IRON[0], 2)
    save("pulley_magnet_bottom", mb)
    # Gantry: a shaft with a toothed rack; the carriage is andesite casing with a pinion.
    gs = new()
    rect(gs, 0, 0, 16, 16, HOLE)
    rect(gs, 4, 0, 12, 16, SHAFT)
    rect(gs, 5, 0, 6, 16, SHAFT_LIGHT)
    for y in range(0, 16, 3):
        rect(gs, 10, y, 13, y + 1, IRON_DARK)
    save("gantry_shaft_side", gs)
    ge = new()
    rect(ge, 0, 0, 16, 16, HOLE)
    disc(ge, 8, 8, 4, SHAFT, SHAFT_LIGHT)
    save("gantry_shaft_end", ge)
    gc = casing()
    rect(gc, 4, 4, 12, 12, WOOD[0])
    save("gantry_carriage_front", gc)
    gb = casing()
    disc(gb, 8, 8, 5, IRON_DARK, SHAFT)
    save("gantry_carriage_back", gb)
    gsd = casing()
    rect(gsd, 2, 11, 14, 14, IRON_DARK)
    save("gantry_carriage_side", gsd)
    # Harvester: andesite casing with iron blades; plough: an iron share.
    hf = casing()
    for x in range(3, 14, 3):
        rect(hf, x, 2, x + 1, 14, IRON[0])
    rect(hf, 2, 12, 14, 14, IRON_DARK)
    save("harvester_front", hf)
    hs = casing()
    rect(hs, 2, 10, 14, 12, IRON[2])
    save("harvester_side", hs)
    pf = casing()
    for i in range(10):
        rect(pf, 3 + i // 2, 3 + i, 13 - i // 2, 4 + i, IRON[0] if i % 2 else IRON[2])
    save("plough_front", pf)
    psd = casing()
    rect(psd, 2, 9, 14, 13, IRON_DARK)
    save("plough_side", psd)
    # Super glue: a little tube with a green cap.
    glue = new()
    for i in range(4, 12):
        rect(glue, i, 15 - i - 2, i + 3, 15 - i + 1, IRON[0] if i % 3 else IRON[2])
    rect(glue, 11, 2, 14, 5, SLIME[0])
    save("super_glue", glue)
    # Steam whistle: a brass pipe with a mouth slot; its extension is plain pipe.
    ws = new()
    rect(ws, 4, 0, 12, 16, BRASS[0])
    noise(ws, BRASS, (5, 0, 11, 16))
    rect(ws, 4, 0, 5, 16, BRASS_DARK)
    rect(ws, 11, 0, 12, 16, BRASS_DARK)
    save("whistle_side", ws)
    wf = new()
    rect(wf, 4, 0, 12, 16, BRASS[0])
    noise(wf, BRASS, (5, 0, 11, 16))
    rect(wf, 4, 0, 5, 16, BRASS_DARK)
    rect(wf, 11, 0, 12, 16, BRASS_DARK)
    rect(wf, 5, 9, 11, 11, HOLE)
    save("whistle_front", wf)
    wt = new()
    disc(wt, 8, 8, 4, BRASS[0], BRASS_DARK)
    disc(wt, 8, 8, 2, HOLE)
    save("whistle_top", wt)
    # Nixie tube: a dark glass tube on a brass base, with a filament grid.
    nf = new()
    rect(nf, 2, 1, 14, 13, (40, 34, 30))
    for x in (2, 13):
        rect(nf, x, 1, x + 1, 13, (90, 84, 78))
    for y in range(3, 12, 2):
        rect(nf, 4, y, 12, y + 1, (70, 50, 40))
    rect(nf, 1, 13, 15, 16, BRASS[0])
    rect(nf, 1, 15, 15, 16, BRASS_DARK)
    save("nixie_front", nf)
    ns = new()
    rect(ns, 2, 1, 14, 13, (40, 34, 30))
    for x in (2, 13):
        rect(ns, x, 1, x + 1, 13, (90, 84, 78))
    rect(ns, 1, 13, 15, 16, BRASS[0])
    rect(ns, 1, 15, 15, 16, BRASS_DARK)
    save("nixie_side", ns)
    # Brass encased shaft and cogwheels: the shaft's hub in brass casing; encased cogwheels
    # show their teeth through a slot round the sides.
    def brass():
        img = new(WOOD)
        frame(img, BRASS_DARK, BRASS[1], 2)
        return img
    save("brass_encased_shaft_end", shaft_end(brass()))
    for name, base in (("andesite_encased_cog_side", casing()), ("brass_encased_cog_side", brass())):
        rect(base, 2, 6, 14, 10, HOLE)
        for x in range(2, 14, 2):
            rect(base, x, 7, x + 1, 9, WOOD[1])
        save(name, base)
    # Chain drives: andesite casing with the chain running round; the adjustable gearshift
    # has an electron tube's red glow on it.
    for name in ("chain_drive_side", "chain_gearshift_side"):
        img = casing()
        for y in range(2, 14):
            img.putpixel((4, y), IRON_DARK if y % 2 else IRON[0])
            img.putpixel((11, y), IRON_DARK if y % 2 else IRON[0])
        if name == "chain_gearshift_side":
            disc(img, 8, 8, 2, (200, 60, 50), BRASS_DARK)
        save(name, img)

    # Fluids: copper casing, pipes, the pump, the tank, the spout and the item drain.
    def copper():
        img = new(WOOD)
        frame(img, COPPER_DARK, COPPER[1], 2)
        return img
    save("copper_casing", copper())
    pipe_side = new()
    rect(pipe_side, 4, 0, 12, 16, COPPER[0])
    rect(pipe_side, 4, 0, 5, 16, COPPER_DARK)
    rect(pipe_side, 11, 0, 12, 16, COPPER_DARK)
    rect(pipe_side, 6, 0, 7, 16, COPPER[1])
    for y in (0, 15):
        rect(pipe_side, 3, y, 13, y + 1, COPPER_DARK)
    save("fluid_pipe_side", pipe_side)
    # Glass pipe: copper bands at the ends, a pane of glass between them.
    glass_side = new()
    rect(glass_side, 4, 0, 12, 16, (200, 225, 235))
    rect(glass_side, 4, 0, 5, 16, (150, 185, 200))
    rect(glass_side, 11, 0, 12, 16, (150, 185, 200))
    rect(glass_side, 6, 3, 7, 9, (250, 252, 255))
    for y in (0, 1, 14, 15):
        rect(glass_side, 3, y, 13, y + 1, COPPER_DARK if y in (0, 15) else COPPER[0])
    save("glass_fluid_pipe_side", glass_side)
    pipe_end = new()
    disc(pipe_end, 8, 8, 5, COPPER[0], COPPER_DARK)
    disc(pipe_end, 8, 8, 3, HOLE)
    save("fluid_pipe_end", pipe_end)
    pump_side = copper()
    rect(pump_side, 2, 6, 14, 10, HOLE)
    for x in range(2, 14, 2):
        rect(pump_side, x, 7, x + 1, 9, WOOD[1])
    rect(pump_side, 7, 2, 9, 6, COPPER[1])
    rect(pump_side, 6, 3, 10, 4, COPPER[1])
    save("pump_side", pump_side)
    pump_front = copper()
    disc(pump_front, 8, 8, 5, COPPER[0], COPPER_DARK)
    disc(pump_front, 8, 8, 3, HOLE)
    save("pump_front", pump_front)
    tank_side = new([(120, 150, 170), (130, 160, 180), (112, 140, 160)])
    frame(tank_side, COPPER_DARK, COPPER[1], 2)
    for y in (5, 10):
        rect(tank_side, 2, y, 14, y + 1, (170, 200, 214))
    save("fluid_tank_side", tank_side)
    tank_top = copper()
    rect(tank_top, 3, 3, 13, 13, (60, 80, 96))
    disc(tank_top, 8, 8, 2, COPPER[0], COPPER_DARK)
    save("fluid_tank_top", tank_top)
    # Creative pieces: purple and pink, like Create's creative tier.
    CREATIVE = [(120, 60, 150), (140, 76, 170), (104, 50, 130)]
    ctank_side = new([(150, 110, 190), (164, 124, 204), (138, 100, 176)])
    frame(ctank_side, (70, 30, 90), CREATIVE[1], 2)
    for y in (5, 10):
        rect(ctank_side, 2, y, 14, y + 1, (230, 170, 230))
    save("creative_fluid_tank_side", ctank_side)
    ctank_top = new(CREATIVE)
    rect(ctank_top, 3, 3, 13, 13, (60, 30, 80))
    disc(ctank_top, 8, 8, 2, (230, 170, 230), (70, 30, 90))
    save("creative_fluid_tank_top", ctank_top)
    ccrate_side = new(CREATIVE)
    frame(ccrate_side, (70, 30, 90), (230, 170, 230), 2)
    rect(ccrate_side, 4, 4, 12, 12, (60, 30, 80))
    rect(ccrate_side, 7, 5, 9, 11, (230, 170, 230))
    rect(ccrate_side, 5, 7, 11, 9, (230, 170, 230))
    save("creative_crate_side", ccrate_side)
    ccrate_top = new(CREATIVE)
    frame(ccrate_top, (70, 30, 90), (230, 170, 230), 2)
    save("creative_crate_top", ccrate_top)
    # The lectern controller: an oak lectern with the controller's grey box and buttons on top.
    OAK = [(162, 130, 78), (176, 142, 88), (148, 118, 70)]
    lec_side = new(OAK)
    frame(lec_side, (100, 76, 44), OAK[1], 1)
    rect(lec_side, 6, 3, 10, 14, (120, 92, 54))
    save("lectern_controller_side", lec_side)
    lec_top = new(OAK)
    rect(lec_top, 3, 4, 13, 12, (90, 90, 96))
    for x, y in ((5, 7), (7, 5), (7, 9), (9, 7)):
        rect(lec_top, x, y, x + 2, y + 2, (200, 60, 50))
    rect(lec_top, 11, 6, 12, 10, (60, 200, 220))
    save("lectern_controller_top", lec_top)
    lec_bottom = new(OAK)
    frame(lec_bottom, (100, 76, 44), OAK[1], 1)
    save("lectern_controller_bottom", lec_bottom)
    spout_side = copper()
    rect(spout_side, 4, 10, 12, 16, COPPER[2])
    rect(spout_side, 6, 12, 10, 16, (60, 40, 30))
    save("spout_side", spout_side)
    spout_top = copper()
    disc(spout_top, 8, 8, 4, COPPER[0], COPPER_DARK)
    disc(spout_top, 8, 8, 2, HOLE)
    save("spout_top", spout_top)
    spout_bottom = copper()
    disc(spout_bottom, 8, 8, 2, HOLE)
    save("spout_bottom", spout_bottom)
    drain_side = copper()
    rect(drain_side, 2, 0, 14, 4, IRON[2])
    save("item_drain_side", drain_side)
    drain_top = copper()
    rect(drain_top, 2, 2, 14, 14, HOLE)
    for x in range(3, 14, 3):
        rect(drain_top, x, 2, x + 1, 14, IRON[0])
    save("item_drain_top", drain_top)
    # Valves, smart and encased pipes, the hose pulley.
    save("valve_front", shaft_end(copper()))
    valve_side = new()
    rect(valve_side, 4, 0, 12, 16, COPPER[0])
    rect(valve_side, 4, 0, 5, 16, COPPER_DARK)
    rect(valve_side, 11, 0, 12, 16, COPPER_DARK)
    rect(valve_side, 2, 5, 14, 11, IRON[2])
    rect(valve_side, 7, 1, 9, 5, IRON_DARK)
    rect(valve_side, 4, 1, 12, 2, (190, 50, 40))
    save("valve_side", valve_side)
    encased = copper()
    disc(encased, 8, 8, 3, COPPER[0], COPPER_DARK)
    disc(encased, 8, 8, 1, HOLE)
    save("encased_pipe", encased)
    smart_side = new()
    rect(smart_side, 4, 0, 12, 16, COPPER[0])
    rect(smart_side, 4, 0, 5, 16, COPPER_DARK)
    rect(smart_side, 11, 0, 12, 16, COPPER_DARK)
    rect(smart_side, 3, 5, 13, 11, BRASS[0])
    rect(smart_side, 6, 7, 10, 9, (200, 60, 50))
    save("smart_pipe_side", smart_side)
    smart_end = new()
    disc(smart_end, 8, 8, 5, BRASS[0], BRASS_DARK)
    disc(smart_end, 8, 8, 3, HOLE)
    save("smart_pipe_end", smart_end)
    hose_side = copper()
    disc(hose_side, 8, 8, 5, (60, 60, 64), (40, 40, 44))
    disc(hose_side, 8, 8, 2, SHAFT, SHAFT_LIGHT)
    save("hose_pulley_side", hose_side)
    hose_front = copper()
    rect(hose_front, 5, 5, 11, 11, (60, 60, 64))
    disc(hose_front, 8, 8, 2, HOLE)
    save("hose_pulley_front", hose_front)
    # Steam engine: a copper casing with a piston and a brass flywheel on its face.
    engine_side = copper()
    rect(engine_side, 3, 6, 13, 10, IRON[2])
    rect(engine_side, 3, 6, 13, 7, IRON_DARK)
    save("steam_engine_side", engine_side)
    engine_front = copper()
    disc(engine_front, 8, 8, 6, BRASS[0], BRASS_DARK)
    disc(engine_front, 8, 8, 2, SHAFT, SHAFT_LIGHT)
    save("steam_engine_front", engine_front)
    # Rotation speed controller and sequenced gearshift, in brass casing.
    rsc_side = brass()
    rect(rsc_side, 0, 7, 16, 9, SHAFT)
    rect(rsc_side, 6, 2, 10, 6, (60, 120, 200))
    save("speed_controller_side", rsc_side)
    rsc_top = brass()
    rect(rsc_top, 2, 6, 14, 10, HOLE)
    rect(rsc_top, 6, 2, 10, 14, BRASS[2])
    save("speed_controller_top", rsc_top)
    seq = brass()
    for i, x in enumerate(range(3, 13, 2)):
        rect(seq, x, 4, x + 1, 12, (200, 60, 50) if i % 2 else (230, 200, 90))
    save("sequencer_side", seq)
    # Turntable: a wooden disc on an andesite base.
    tt_top = casing()
    disc(tt_top, 8, 8, 7, WOOD[1], WOOD_DARK)
    disc(tt_top, 8, 8, 2, SHAFT, SHAFT_LIGHT)
    save("turntable_top", tt_top)
    tt_side = casing()
    rect(tt_side, 0, 0, 16, 4, WOOD[1])
    rect(tt_side, 0, 3, 16, 4, WOOD_DARK)
    save("turntable_side", tt_side)
    # Foods made by the spout.
    apple = new()
    disc(apple, 8, 9, 5, (200, 40, 40), (130, 20, 20))
    rect(apple, 7, 2, 9, 5, WOOD_DARK)
    for x, y in ((5, 6), (6, 7), (9, 6), (10, 8), (7, 10), (11, 11)):
        apple.putpixel((x, y), (240, 180, 40))
    save("honeyed_apple", apple)
    roll = new()
    disc(roll, 8, 9, 5, (210, 160, 100), (150, 100, 50))
    rect(roll, 4, 6, 12, 8, (246, 240, 226))
    save("sweet_roll", roll)
    berries = new()
    for cx, cy in ((6, 7), (10, 7), (8, 11)):
        disc(berries, cx, cy, 3, (96, 56, 32), (60, 34, 20))
        berries.putpixel((cx - 1, cy - 1), (200, 40, 60))
    save("chocolate_glazed_berries", berries)
    bar = new()
    rect(bar, 3, 4, 13, 12, (100, 60, 36))
    for x in (6, 9):
        rect(bar, x, 4, x + 1, 12, (70, 40, 24))
    rect(bar, 3, 8, 13, 9, (70, 40, 24))
    save("bar_of_chocolate", bar)
    tea = new()
    rect(tea, 4, 4, 12, 14, (230, 230, 236))
    rect(tea, 5, 6, 11, 13, (150, 96, 50))
    rect(tea, 12, 6, 14, 10, (230, 230, 236))
    save("builders_tea", tea)

    # The large water wheel: dark paddles on spruce, a hub in the middle; its structure
    # blocks show paddles only.
    big = new(WOOD)
    for i in range(16):
        big.putpixel((i, 7), WOOD_DARK)
        big.putpixel((7, i), WOOD_DARK)
    disc(big, 8, 8, 4, WOOD_DARK, None)
    shaft_end(big)
    save("large_water_wheel_face", big)
    bside = new(WOOD)
    for x in range(0, 16, 4):
        rect(bside, x, 0, x + 2, 16, WOOD_DARK)
    save("large_water_wheel_side", bside)
    struct = new(WOOD)
    for x in range(0, 16, 4):
        rect(struct, x, 0, x + 1, 16, WOOD_DARK)
    rect(struct, 0, 0, 16, 1, WOOD_DARK)
    save("water_wheel_structure", struct)
    # The flywheel: a brass rim with spokes.
    fly = new(BACKING)
    disc(fly, 8, 8, 7.5, GOLD[0], GOLD_DARK)
    disc(fly, 8, 8, 5.5, (52, 54, 56), None)
    for i in range(3, 13):
        fly.putpixel((i, 7), GOLD_DARK)
        fly.putpixel((7, i), GOLD_DARK)
    shaft_end(fly)
    save("flywheel_face", fly)
    fside = new(GOLD)
    rect(fside, 0, 0, 16, 2, GOLD_DARK)
    rect(fside, 0, 14, 16, 16, GOLD_DARK)
    save("flywheel_side", fside)

    # The cuckoo clock: a wooden house with a dial; the mysterious one has a creeper's face
    # under the dial.
    cside = new(WOOD)
    rect(cside, 0, 0, 16, 2, WOOD_DARK)
    save("clock_side", cside)
    ctop = new(WOOD)
    for i in range(16):
        ctop.putpixel((i, 8), WOOD_DARK)
    save("clock_top", ctop)
    for name, below in (("clock_front", None), ("mysterious_clock_front", (80, 160, 60))):
        f = new(WOOD)
        disc(f, 8, 6, 4.5, (236, 230, 210), WOOD_DARK)
        rect(f, 8, 3, 9, 7, BLACK)
        rect(f, 8, 6, 11, 7, BLACK)
        rect(f, 6, 12, 10, 15, WOOD_DARK)
        if below:
            rect(f, 6, 12, 10, 15, below)
            f.putpixel((7, 13), BLACK)
            f.putpixel((8, 13), BLACK)
        save(name, f)
    # Bells: brass, the haunted one blue-grey with a soul glow.
    for name, body, dark in (("peculiar_bell", GOLD[0], GOLD_DARK), ("haunted_bell", (90, 110, 120), (40, 60, 70))):
        b = new(BACKING)
        rect(b, 5, 3, 11, 12, body)
        rect(b, 3, 10, 13, 13, body)
        rect(b, 3, 12, 13, 13, dark)
        rect(b, 7, 1, 9, 3, dark)
        if name == "haunted_bell":
            b.putpixel((7, 7), (120, 220, 230))
            b.putpixel((8, 7), (120, 220, 230))
        save(name, b)
    db = casing()
    disc(db, 8, 8, 4, GOLD[0], GOLD_DARK)
    save("desk_bell_top", db)
    save("desk_bell_side", casing())
    # The placard: a brass frame round a see-through middle.
    pl = new()
    rect(pl, 0, 0, 16, 2, GOLD_DARK)
    rect(pl, 0, 14, 16, 16, GOLD_DARK)
    rect(pl, 0, 0, 2, 16, GOLD_DARK)
    rect(pl, 14, 0, 16, 16, GOLD_DARK)
    rect(pl, 1, 1, 15, 2, GOLD[0])
    rect(pl, 1, 1, 2, 15, GOLD[0])
    save("placard", pl)
    hatch = casing()
    rect(hatch, 3, 3, 13, 13, IRON[0])
    for y in (5, 8, 11):
        rect(hatch, 4, y, 12, y + 1, IRON_DARK)
    save("item_hatch", hatch)
    # Items: the vertical gearbox, and the tree fertilizer's bag.
    vg = new()
    rect(vg, 3, 3, 13, 13, ANDESITE[1])
    rect(vg, 3, 3, 13, 4, CASING_EDGE)
    rect(vg, 3, 12, 13, 13, CASING_EDGE)
    disc(vg, 8, 8, 3, WOOD[0], WOOD_DARK)
    save("vertical_gearbox", vg)
    tf = new()
    rect(tf, 4, 5, 12, 14, (210, 200, 170))
    rect(tf, 5, 3, 11, 5, (180, 170, 140))
    disc(tf, 8, 9, 2.5, (80, 170, 70), (50, 120, 40))
    save("tree_fertilizer", tf)

    # Logistics: pulp, cardboard, the cardboard block, packages, the package filter and the
    # packager.
    CARD = [(180, 140, 96), (192, 152, 106), (166, 128, 86)]
    CARD_DARK = (120, 90, 58)
    pulp = new()
    disc(pulp, 8, 9, 5, (200, 190, 160), (150, 140, 110))
    save("pulp", pulp)
    tr = new()
    rect(tr, 7, 1, 9, 7, COPPER[0])
    rect(tr, 3, 7, 13, 10, COPPER[2])
    rect(tr, 5, 10, 11, 13, RED)
    save("transmitter", tr)
    card = new()
    rect(card, 2, 3, 14, 13, CARD[0])
    rect(card, 2, 12, 14, 13, CARD_DARK)
    save("cardboard", card)
    cb = new(CARD)
    for y in (4, 8, 12):
        rect(cb, 0, y, 16, y + 1, CARD_DARK)
    save("cardboard_block", cb)
    bcb = new(CARD)
    for y in (4, 8, 12):
        rect(bcb, 0, y, 16, y + 1, CARD_DARK)
    rect(bcb, 7, 0, 9, 16, (235, 235, 225))
    rect(bcb, 0, 7, 16, 9, (235, 235, 225))
    save("bound_cardboard_block", bcb)
    sw = new()
    for i in range(3, 13):
        rect(sw, i, 15 - i - 2, i + 2, 15 - i, CARD[0])
    for i in range(4, 12):
        sw.putpixel((i + 1, 15 - i - 1), CARD_DARK)
    rect(sw, 2, 11, 5, 14, CARD_DARK)
    rect(sw, 1, 9, 3, 11, CARD[1])
    rect(sw, 5, 13, 7, 15, CARD[1])
    save("cardboard_sword", sw)
    # Crafting blueprint: a blue sheet with a white 3x3 grid.
    bp = new()
    rect(bp, 1, 1, 15, 15, (50, 90, 170))
    for i in (2, 6, 10, 14):
        rect(bp, i, 2, i + 1, 15, (220, 230, 250))
        rect(bp, 2, i, 15, i + 1, (220, 230, 250))
    save("crafting_blueprint", bp)
    pk = new()
    rect(pk, 2, 3, 14, 14, CARD[0])
    rect(pk, 2, 3, 14, 5, CARD[1])
    rect(pk, 7, 3, 9, 14, (210, 190, 130))
    rect(pk, 2, 13, 14, 14, CARD_DARK)
    save("cardboard_package", pk)
    pf = new()
    rect(pf, 2, 6, 14, 10, (220, 220, 220))
    rect(pf, 1, 7, 3, 9, (160, 160, 170))
    rect(pf, 13, 7, 15, 9, (160, 160, 170))
    rect(pf, 5, 7, 11, 9, CARD[0])
    save("package_filter", pf)
    ps = casing()
    rect(ps, 3, 3, 13, 13, CARD[0])
    rect(ps, 7, 3, 9, 13, (210, 190, 130))
    save("packager_side", ps)
    pfr = casing()
    rect(pfr, 3, 3, 13, 13, HOLE)
    for y in (5, 8, 11):
        rect(pfr, 3, y, 13, y + 1, IRON_DARK)
    save("packager_front", pfr)
    link = new(BACKING)
    rect(link, 4, 4, 12, 12, GOLD[0])
    rect(link, 7, 1, 9, 4, IRON_DARK)
    for y in range(16):
        for x in range(16):
            d = math.hypot(x + 0.5 - 8, y + 0.5 - 8)
            if 5.5 < d <= 6.5:
                link.putpixel((x, y), (120, 200, 230))
    save("stock_link", link)
    st = casing()
    rect(st, 3, 3, 13, 9, (40, 60, 50))
    for x in range(4, 12, 2):
        rect(st, x, 8 - (x % 5), x + 1, 8, (100, 220, 120))
    save("stock_ticker_side", st)
    stt = casing()
    rect(stt, 4, 4, 12, 12, GOLD[0])
    save("stock_ticker_top", stt)
    rq = casing()
    rect(rq, 4, 4, 12, 12, CARD[0])
    rect(rq, 7, 4, 9, 12, RED)
    save("requester_side", rq)
    rqt = casing()
    disc(rqt, 8, 8, 3, RED, (120, 20, 20))
    save("requester_top", rqt)
    ccs = casing()
    rect(ccs, 0, 6, 16, 10, IRON_DARK)
    for x in range(0, 14, 3):
        rect(ccs, x, 7, x + 2, 9, (150, 150, 156))
    save("chain_conveyor_side", ccs)
    cct = new(BACKING)
    disc(cct, 8, 8, 7, (150, 150, 156), IRON_DARK)
    disc(cct, 8, 8, 3, ANDESITE[1], None)
    shaft_end(cct)
    save("chain_conveyor_top", cct)
    frs = casing()
    rect(frs, 3, 4, 13, 12, (90, 160, 80))
    rect(frs, 4, 5, 6, 7, BLACK)
    rect(frs, 10, 5, 12, 7, BLACK)
    rect(frs, 5, 9, 11, 10, (200, 80, 90))
    save("frogport_side", frs)
    frt = casing()
    disc(frt, 8, 8, 5, (90, 160, 80), (60, 120, 50))
    save("frogport_top", frt)
    nzs = new(BACKING)
    rect(nzs, 3, 0, 13, 16, ANDESITE[1])
    rect(nzs, 5, 0, 11, 16, ANDESITE[2])
    for y in (2, 7, 12):
        rect(nzs, 3, y, 13, y + 1, IRON_DARK)
    save("nozzle_side", nzs)
    nzf = new(BACKING)
    disc(nzf, 8, 8, 6, ANDESITE[1], IRON_DARK)
    disc(nzf, 8, 8, 3, BLACK, None)
    save("nozzle_front", nzf)
    for name, metal in (("psi", ANDESITE), ("pfi", ((182, 108, 72), (196, 122, 84), (210, 140, 100), (160, 92, 60)))):
        sd = casing()
        rect(sd, 0, 0, 16, 5, metal[1])
        rect(sd, 0, 4, 16, 5, IRON_DARK)
        save(name + "_side", sd)
        fr = casing()
        rect(fr, 3, 3, 13, 13, metal[2])
        rect(fr, 5, 5, 11, 11, BLACK)
        rect(fr, 7, 5, 9, 11, metal[0])
        save(name + "_front", fr)

    cardboard_armour()


CARDBOARD_ARMOUR = {
    "cardboard_helmet": [
        "................",
        "................",
        "................",
        "...##########...",
        "..#oooooooooo#..",
        "..#oxxxxxxxxo#..",
        "..#o#......#o#..",
        "..#o#......#o#..",
        "..###......###..",
    ],
    "cardboard_chestplate": [
        "................",
        "..###......###..",
        "..#o##....##o#..",
        "..#oo######oo#..",
        "..#oooxxxxooo#..",
        "...##oooooo##...",
        ".....#oxxo#.....",
        ".....#oooo#.....",
        ".....#oxxo#.....",
        ".....#oooo#.....",
        ".....######.....",
    ],
    "cardboard_leggings": [
        "................",
        "....########....",
        "....#oxxxxo#....",
        "....#oooooo#....",
        "....#oo##oo#....",
        "....#ox##xo#....",
        "....#oo##oo#....",
        "....#ox##xo#....",
        "....#oo##oo#....",
        "....####.####...",
    ],
    "cardboard_boots": [
        "................",
        "................",
        "................",
        "................",
        "................",
        "...###....###...",
        "...#o#....#o#...",
        "...#x#....#x#...",
        "..##o#....#o##..",
        "..#oo#....#oo#..",
        "..####....####..",
    ],
}


def cardboard_armour():
    """The cardboard armour (Create 6): brown card with darker folds."""
    colours = {"#": (110, 80, 48, 255), "o": (180, 140, 96, 255), "x": (150, 112, 72, 255)}
    for name, rows in CARDBOARD_ARMOUR.items():
        img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
        top = (16 - len(rows)) // 2
        for y, row in enumerate(rows):
            for x, ch in enumerate(row):
                if ch in colours:
                    img.putpixel((x, y + top), colours[ch])
        save(name, img)


if __name__ == "__main__":
    main()
