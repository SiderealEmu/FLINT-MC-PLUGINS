#!/usr/bin/env python3
"""Draws Handiwork's 16x16 textures and writes its models into plugins/handiwork/assets/. All of them are
this project's own (their colours go with the game's blocks). Run it again after changing something:

    python3 tools/gen_handiwork.py plugins/handiwork/assets

The boxes here are written in the block's own sixteenths, its front to the north (z = 0) and its
top at y = 16. A part of a front stands in the place before the block, one of a top in the place
above it, so that light reaches it; the files have them moved there.
"""

import json
import math
import os
import random
import sys

from PIL import Image, ImageDraw

OUT = sys.argv[1] if len(sys.argv) > 1 else "plugins/handiwork/assets"
rng = random.Random(4)


def grain(*colours):
    img = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            img.putpixel((x, y), rng.choice(colours) + (255,))
    return img, ImageDraw.Draw(img)


def stones(base, seam, light):
    """Rough stones, each a little lighter at its top edge."""
    img, d = grain(*base)
    for y, xs in ((0, (0, 5, 11)), (4, (2, 8, 13)), (8, (0, 6, 11)), (12, (3, 9, 14))):
        d.line((0, y + 3, 15, y + 3), fill=seam)
        for x in xs:
            d.line((x, y, x, y + 3), fill=seam)
            d.line((x + 1, y, x + 3, y), fill=light)
    return img


def planks(base, seam, light, rows=(3, 7, 11, 15)):
    img, d = grain(*base)
    for i, y in enumerate(rows):
        d.line((0, y, 15, y), fill=seam)
        d.line((0, y - 3, 15, y - 3), fill=light)
        d.line(((i * 7 + 4) % 16, y - 3, (i * 7 + 4) % 16, y), fill=seam)
    return img


def metal(base, edge, light, bolts=None):
    img, d = grain(*base)
    d.rectangle((0, 0, 15, 15), outline=edge)
    d.line((1, 1, 14, 1), fill=light)
    if bolts:
        for x in (2, 13):
            for y in (3, 12):
                d.point((x, y), fill=bolts)
    return img


def bark(base, dark, light):
    img, d = grain(*base)
    for x in range(0, 16, 3):
        d.line((x, 0, x, 15), fill=dark)
        for y in range((x * 5) % 7, 16, 7):
            d.line((x + 1, y, x + 1, min(15, y + 3)), fill=light)
    return img


def soot():
    """The back of a hearth: black, a little lighter below, where ash lies."""
    img, _ = grain((16, 15, 15), (21, 19, 19), (12, 11, 11))
    for y in range(12, 16):
        for x in range(16):
            if rng.random() < 0.18 * (y - 11):
                img.putpixel((x, y), rng.choice([(48, 45, 43), (38, 35, 34)]) + (255,))
    return img


def ash():
    """Behind a fire that is out: light enough to see coal before it."""
    img, d = grain((74, 69, 66), (80, 75, 71), (69, 64, 61))
    for y in (3, 7, 11):
        d.line((0, y, 15, y), fill=(56, 52, 50))
        for x in range((y * 3) % 5, 16, 6):
            d.line((x, y + 1, x, y + 3), fill=(56, 52, 50))
    for x in range(16):
        d.line((x, 15 - rng.randrange(3), x, 15), fill=(104, 99, 95))
    return img


def ember():
    img = Image.new("RGBA", (16, 16))
    heat = [(74, 18, 6), (150, 40, 8), (226, 88, 12), (255, 150, 28), (255, 214, 84)]
    for y in range(16):
        for x in range(16):
            v = (y / 15) * 3.4 + rng.random() * 1.5 - abs(x - 7.5) * 0.12
            img.putpixel((x, y), heat[max(0, min(4, int(v)))] + (255,))
    return img


def flames():
    """Tongues of fire, with nothing between them."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for x in range(16):
        high = 6 + 5 * abs(math.sin(x * 1.25 + 0.6)) + 3 * abs(math.sin(x * 0.55))
        for y in range(16):
            up = 15 - y
            if up < high:
                part = up / high
                c = (255, 244, 170) if part < 0.25 else (255, 206, 62) if part < 0.5 else (255, 146, 24) if part < 0.8 else (222, 74, 12)
                img.putpixel((x, y), c + (255,))
    return img


def table_top():
    """A workbench from above: a frame, and three rows of three places to lay things in."""
    img, d = grain((178, 110, 62), (186, 117, 67), (170, 104, 58))
    d.rectangle((0, 0, 15, 15), outline=(112, 58, 34))
    d.rectangle((1, 1, 14, 14), outline=(198, 130, 78))
    for i in range(3):
        for j in range(3):
            x, y = 2 + i * 4, 2 + j * 4
            d.rectangle((x, y, x + 3, y + 3), fill=(140, 80, 44))
            d.line((x, y + 3, x + 3, y + 3), fill=(104, 56, 32))
            d.line((x + 3, y, x + 3, y + 3), fill=(104, 56, 32))
            d.point((x + 3, y + 3), fill=(118, 66, 36))
    return img


def cloth():
    img, d = grain((222, 214, 198), (230, 223, 208), (212, 203, 186))
    for y in range(1, 16, 4):
        d.line((0, y, 15, y), fill=(170, 58, 50))
        d.line((0, y + 1, 15, y + 1), fill=(58, 92, 140))
    return img


def chart():
    img, d = grain((232, 217, 170), (238, 224, 180), (224, 208, 158))
    d.rectangle((0, 0, 15, 15), outline=(190, 168, 118))
    d.polygon([(3, 4), (7, 2), (12, 5), (11, 10), (6, 12), (3, 9)], fill=(116, 158, 88))
    d.line((4, 7, 7, 6), fill=(72, 116, 190))
    d.line((7, 6, 9, 9), fill=(72, 116, 190))
    d.point((10, 6), fill=(206, 50, 40))
    return img


def target():
    img, d = grain((240, 236, 226), (232, 228, 216))
    d.rectangle((1, 1, 14, 14), outline=(180, 42, 36), width=2)
    d.rectangle((5, 5, 10, 10), outline=(180, 42, 36), width=2)
    d.rectangle((7, 7, 8, 8), fill=(120, 20, 20))
    return img


def record(label, light):
    """A disc from above. Its corners are cut off, as the model is a square."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for y in range(16):
        for x in range(16):
            r = math.hypot(x - 7.5, y - 7.5)
            if r > 8.1:
                continue
            groove = (30, 30, 34) if int(r) % 2 else (44, 44, 50)
            if (x - 7.5) * (y - 7.5) > 0 and 4 < r < 7.5 and abs(abs(x - 7.5) - abs(y - 7.5)) < 1.5:
                groove = (84, 84, 94)
            c = groove if r > 3.2 else label if r > 1.6 else light if r > 0.8 else (20, 20, 20)
            img.putpixel((x, y), c + (255,))
    # A mark, so that one sees it turn.
    img.putpixel((8, 5), light + (255,))
    img.putpixel((7, 5), light + (255,))
    return img


STONE = ((112, 112, 112), (120, 120, 120), (128, 128, 128))
TEXTURES = {
    "stone": lambda: stones(STONE, (84, 84, 84), (148, 148, 148)),
    "slab": lambda: metal(((150, 150, 150), (158, 158, 158), (144, 144, 144)), (110, 110, 110), (190, 190, 190)),
    "soot": soot,
    "ash": ash,
    "ember": ember,
    "flames": flames,
    "iron": lambda: metal(((74, 74, 76), (80, 80, 82), (69, 69, 71)), (48, 48, 50), (112, 112, 116), (150, 150, 154)),
    "steel": lambda: metal(((158, 160, 162), (168, 170, 172), (150, 152, 154)), (98, 100, 102), (214, 216, 218)),
    "bark": lambda: bark(((96, 72, 40), (104, 79, 45), (88, 65, 36)), (62, 45, 24), (128, 99, 58)),
    "oak": lambda: planks(((178, 144, 88), (186, 152, 95), (170, 137, 82)), (122, 94, 54), (200, 168, 110)),
    "beam": lambda: bark(((92, 50, 30), (100, 55, 33), (84, 45, 27)), (62, 32, 20), (124, 72, 44)),
    "table_top": table_top,
    "slate": lambda: metal(((56, 58, 70), (61, 63, 76), (51, 53, 64)), (34, 35, 43), (92, 95, 112)),
    "redwood": lambda: planks(((100, 38, 34), (108, 42, 37), (92, 34, 31)), (62, 22, 21), (130, 56, 48)),
    "umber": lambda: planks(((72, 46, 24), (78, 50, 27), (66, 42, 21)), (44, 27, 13), (98, 66, 38)),
    "yarn": lambda: bark(((226, 220, 214), (216, 209, 203), (234, 229, 224)), (186, 176, 170), (244, 241, 238)),
    "cloth": cloth,
    "chart": chart,
    "paper": lambda: grain((228, 214, 170), (234, 221, 180), (220, 205, 160))[0],
    "straw": lambda: planks(((214, 194, 128), (222, 203, 138), (206, 185, 118)), (168, 146, 86), (234, 218, 160)),
    "target": target,
    "feather": lambda: grain((240, 240, 240), (226, 226, 230), (250, 250, 250))[0],
    "brass": lambda: metal(((198, 154, 74), (206, 163, 82), (189, 145, 67)), (124, 88, 38), (244, 212, 134)),
    "casing": lambda: planks(((130, 80, 56), (138, 86, 60), (122, 75, 52)), (84, 48, 34), (164, 106, 78)),
}
# The records' labels: (name, colour, lighter).
LABELS = {
    "red": ((186, 44, 40), (240, 130, 110)),
    "orange": ((214, 112, 34), (250, 190, 110)),
    "yellow": ((220, 188, 60), (252, 236, 160)),
    "green": ((70, 150, 60), (160, 220, 130)),
    "teal": ((40, 150, 146), (130, 226, 214)),
    "blue": ((52, 88, 180), (140, 176, 240)),
    "purple": ((128, 62, 168), (206, 150, 234)),
    "white": ((206, 206, 206), (250, 250, 250)),
}

SIDES = {"north": (0, 1), "south": (0, 1), "west": (2, 1), "east": (2, 1), "up": (0, 2), "down": (0, 2)}


def box(x0, y0, z0, x1, y1, z1, tex, turn=None, whole=(), skip=(), **other):
    """A box. `whole`: sides that show all of their picture. `other`: another picture for a side."""
    f, t = (x0, y0, z0), (x1, y1, z1)
    faces = {}
    for side, (u, v) in SIDES.items():
        if side in skip:
            continue
        name = other.get(side, tex)
        if side in whole:
            uv = [0, 0, 16, 16]
        else:
            w, h = min(16.0, t[u] - f[u]), min(16.0, t[v] - f[v])
            # Where the box is in the block, so that neighbours do not look alike.
            a = min(f[u] % 16, 16 - w)
            b = min((16 - t[v]) % 16 if v == 1 else f[v] % 16, 16 - h)
            uv = [round(a, 3), round(b, 3), round(a + w, 3), round(b + h, 3)]
        faces[side] = {"uv": uv, "texture": "#" + name}
    e = {"from": list(f), "to": list(t), "faces": faces}
    if turn:
        axis, angle, origin = turn
        e["rotation"] = {"axis": axis, "angle": angle, "origin": list(origin)}
    return e


def hearth(wall, band, trim, lit, bars=False, logs=False):
    """A front with real depth: a mouth above for what cooks, a fire below, and a shelf between."""
    d = -4
    parts = [
        # The back of both openings, and the walls round them.
        box(2.5, 8.5, -0.3, 13.5, 14.5, -0.05, "soot", whole=("north",)),
        box(2.5, 0, -0.3, 13.5, 6.5, -0.05, "ember" if lit else "ash", whole=("north",)),
        box(0.4, 0, d, 3, 15.6, -0.02, wall),
        box(13, 0, d, 15.6, 15.6, -0.02, wall),
        box(3, 14, d, 13, 15.6, -0.02, wall),
        box(3, 6, d, 13, 9, -0.02, wall),
        box(3, 0, d + 0.2, 13, 0.5, -0.02, "ember" if lit else "ash"),
        # Round corners.
        box(3, 13, d + 0.1, 4, 14, -0.1, wall),
        box(12, 13, d + 0.1, 13, 14, -0.1, wall),
        box(3, 5, d + 0.1, 4, 6, -0.1, wall),
        box(12, 5, d + 0.1, 13, 6, -0.1, wall),
        # The shelf, level with the mouth, and what holds it. It is no deeper than what lies on it
        # needs, or it would hide the fire from who stands before it.
        box(1, 8, d - 2.8, 15, 9, d + 0.05, band),
        box(1.6, 6.8, d - 1.4, 2.6, 8, d + 0.05, band),
        box(13.4, 6.8, d - 1.4, 14.4, 8, d + 0.05, band),
        # The fire reaches a little out of its hole, on a slab.
        box(2, 0, d - 1.8, 14, 0.5, d + 0.2, band),
        # A brim along the top.
        box(0, 14.8, d - 0.6, 16, 15.9, -0.02, trim),
    ]
    if bars:
        parts += [box(x, 0.5, d - 1.7, x + 0.6, 3, d - 1.1, "steel") for x in (2.2, 5.9, 9.5, 13.2)] + [box(2, 3, d - 1.8, 14, 3.6, d - 1, "steel")]
        parts += [box(x, 9, d - 0.5, x + 1.2, 14.8, d + 0.1, "steel") for x in (0.9, 13.9)]
    if logs:
        parts += [box(x, 0, d - 0.7, x + 2, 14.8, d + 0.1, "bark") for x in (0.1, 13.9)]
        parts += [box(4, 13.2, -2.4, 12, 13.7, -1.9, "steel")]
    if lit:
        parts += [box(3.2, 0.5, -0.8, 12.8, 5.8, -0.75, "flames", whole=("north", "south"), skip=("up", "down", "west", "east"))]
    return parts


def crafting_table():
    parts = [box(-0.6, 14.6, -0.6, 16.6, 16.4, 16.6, "beam", whole=("up",), up="table_top")]
    # A rim, and strips between the places.
    for a, b in ((-0.6, 0.7), (15.3, 16.6)):
        parts += [box(-0.6, 16.4, a, 16.6, 17, b, "beam"), box(a, 16.4, 0.7, b, 17, 15.3, "beam")]
    # Legs.
    parts += [box(x, 0, z, x + 2.2, 14.6, z + 2.2, "beam") for x in (-0.4, 14.2) for z in (-0.4, 14.2)]
    # A hammer and a saw on the front and the back, a shelf rail on the sides.
    for turned in (False, True):
        tools = [
            box(4.2, 5, -0.7, 5, 11, -0.05, "beam"),
            box(3, 10, -1.3, 6.2, 12, -0.05, "steel"),
            box(10, 9.4, -0.8, 12.4, 12.6, -0.05, "beam"),
            box(10.4, 3.4, -0.45, 12, 9.4, -0.05, "steel"),
        ]
        for e in tools:
            if turned:
                f, t = e["from"], e["to"]
                e["from"], e["to"] = [16 - t[0], f[1], 16 - t[2]], [16 - f[0], t[1], 16 - f[2]]
            parts.append(e)
    parts += [box(-0.3, 4, 1.8, -0.02, 5.4, 14.2, "beam"), box(16.02, 4, 1.8, 16.3, 5.4, 14.2, "beam")]
    return parts


def smithing_table():
    parts = [box(-0.6, 14, -0.6, 16.6, 16.5, 16.6, "slate")]
    parts += [box(x, 16.5, z, x + 1.4, 17.1, z + 1.4, "steel") for x in (-0.3, 14.9) for z in (-0.3, 14.9)]
    # Three hollows for the template, the piece and the metal.
    for x in (1.2, 5.9, 10.6):
        parts += [box(x, 16.5, 5.2, x + 4.2, 16.8, 5.6, "steel"), box(x, 16.5, 10.4, x + 4.2, 16.8, 10.8, "steel")]
    parts += [box(x, 0, z, x + 2.4, 14, z + 2.4, "slate") for x in (-0.4, 14) for z in (-0.4, 14)]
    # A hammer and tongs hang at the front.
    parts += [
        box(4.6, 3, -0.8, 5.4, 9.6, -0.05, "bark"),
        box(3, 9, -1.8, 7, 11.4, -0.05, "steel"),
        box(9.6, 3.4, -0.6, 10.2, 11, -0.05, "steel", turn=("z", 10, (10, 7, 0))),
        box(11.6, 3.4, -0.7, 12.2, 11, -0.05, "steel", turn=("z", -10, (12, 7, 0))),
    ]
    return parts


def cartography_table():
    parts = [box(-0.5, 15, -0.5, 16.5, 16.3, 16.5, "umber")]
    for a, b in ((-0.5, 0.4), (15.6, 16.5)):
        parts += [box(-0.5, 16.3, a, 16.5, 16.9, b, "umber"), box(a, 16.3, 0.4, b, 16.9, 15.6, "umber")]
    # Rolled maps along the back, a compass, and a chart that hangs down the side.
    parts += [
        box(1.5, 16.3, 13, 10.5, 17.7, 14.4, "paper"),
        box(5.4, 16.25, 12.95, 6.2, 17.75, 14.45, "redwood"),
        box(3, 17.7, 13.2, 9.5, 18.7, 14.2, "paper"),
        box(12.2, 16.3, 12.2, 15, 16.9, 15, "brass"),
        box(12.7, 16.9, 12.7, 14.5, 17, 14.5, "feather"),
        box(13.5, 17, 12.9, 13.8, 17.1, 14.3, "redwood"),
        box(3, 5, -0.4, 13, 14.6, -0.05, "paper", whole=("north",), north="chart"),
        box(2.5, 14.2, -0.9, 13.5, 15, -0.05, "umber"),
        box(2.5, 4.4, -0.7, 13.5, 5.2, -0.05, "umber"),
    ]
    return parts


def loom():
    """A frame before the front, with the warp on it and cloth that comes off below."""
    parts = [
        box(0, 0, -3, 1.6, 16, -0.02, "oak"),
        box(14.4, 0, -3, 16, 16, -0.02, "oak"),
        box(0, 14.4, -3.4, 16, 16.2, -0.4, "oak"),
        box(1.6, 7.4, -3, 14.4, 8.8, -0.6, "oak"),
        box(1.6, 1.2, -3.2, 14.4, 3.4, -1, "casing"),
        box(2.4, 3, -2.9, 13.6, 7.6, -2.5, "cloth", whole=("north",)),
    ]
    parts += [box(2.2 + i * 1.32, 8.8, -2.2 + (i % 2) * 0.8, 2.8 + i * 1.32, 14.4, -1.6 + (i % 2) * 0.8, "yarn") for i in range(9)]
    return parts


def fletching_table():
    parts = [box(-0.5, 14.8, -0.5, 16.5, 16.3, 16.5, "straw")]
    for a, b in ((-0.5, 0.4), (15.6, 16.5)):
        parts += [box(-0.5, 16.3, a, 16.5, 16.8, b, "bark"), box(a, 16.3, 0.4, b, 16.8, 15.6, "bark")]
    # Two arrows, a feather and a flint.
    for z, turn in ((4, 12), (7.5, -8)):
        about = ("y", turn, (8, 16, z))
        parts += [
            box(3, 16.4, z - 0.3, 13, 17, z + 0.3, "bark", turn=about),
            box(2.6, 16.35, z - 0.9, 5, 16.9, z + 0.9, "feather", turn=about),
            box(12.6, 16.35, z - 0.7, 14, 17.05, z + 0.7, "steel", turn=about),
        ]
    parts += [box(3, 16.3, 11, 9, 16.6, 12.6, "feather", turn=("y", 20, (6, 16, 12))), box(11, 16.3, 11.4, 13, 17.1, 13, "slate")]
    for z0, z1 in ((-1, -0.05), (16.05, 17)):
        front = "north" if z0 < 0 else "south"
        parts.append(box(4, 4, z0, 12, 12, z1, "straw", whole=(front,), **{front: "target"}))
    return parts


def jukebox():
    parts = []
    for a, b in ((-0.4, 1), (15, 16.4)):
        parts += [box(-0.4, 14.8, a, 16.4, 16.9, b, "casing"), box(a, 14.8, 1, b, 16.9, 15, "casing")]
    parts += [box(1, 16, 1, 15, 16.2, 15, "umber"), box(7.4, 16.2, 7.4, 8.6, 17.4, 8.6, "brass")]
    # The arm with the needle, over the edge of the record.
    parts += [
        box(13, 16.2, 12.4, 14.6, 17.8, 14, "brass"),
        box(13.4, 17.4, 6, 14.1, 17.9, 13, "steel", turn=("y", 22.5, (13.8, 17, 13.2))),
    ]
    # A horn of slats at the front.
    parts += [box(2.4, y, -0.8, 13.6, y + 0.9, -0.05, "casing") for y in (3, 5.4, 7.8, 10.2)]
    parts += [box(1.4, 2, -1, 2.4, 12.2, -0.05, "brass"), box(13.6, 2, -1, 14.6, 12.2, -0.05, "brass")]
    return parts


def disc():
    # (In a place of its own: it turns round its middle.)
    return [box(1.6, 7.75, 1.6, 14.4, 8.25, 14.4, "record", whole=("up", "down"), skip=("north", "south", "west", "east"))]


FRONT, TOP, HERE = (0, 0, 16), (0, -16, 0), (0, 0, 0)
MODELS = {
    "furnace": (FRONT, hearth("stone", "slab", "slab", False)),
    "furnace_lit": (FRONT, hearth("stone", "slab", "slab", True)),
    "blast_furnace": (FRONT, hearth("iron", "steel", "iron", False, bars=True)),
    "blast_furnace_lit": (FRONT, hearth("iron", "steel", "iron", True, bars=True)),
    "smoker": (FRONT, hearth("stone", "bark", "bark", False, logs=True)),
    "smoker_lit": (FRONT, hearth("stone", "bark", "bark", True, logs=True)),
    "loom": (FRONT, loom()),
    "crafting_table": (TOP, crafting_table()),
    "smithing_table": (TOP, smithing_table()),
    "cartography_table": (TOP, cartography_table()),
    "fletching_table": (TOP, fletching_table()),
    "jukebox": (TOP, jukebox()),
    "disc": (HERE, disc()),
}


def main():
    os.makedirs(OUT, exist_ok=True)
    for name, draw in TEXTURES.items():
        draw().save(os.path.join(OUT, name + ".png"))
    for name, (label, light) in LABELS.items():
        record(label, light).save(os.path.join(OUT, f"record_{name}.png"))
    for name, (by, parts) in MODELS.items():
        for e in parts:
            for k in ("from", "to"):
                e[k] = [round(v + b, 3) for v, b in zip(e[k], by)]
            if "rotation" in e:
                e["rotation"]["origin"] = [round(v + b, 3) for v, b in zip(e["rotation"]["origin"], by)]
        with open(os.path.join(OUT, name + ".json"), "w") as out:
            out.write('{"elements": [\n' + ",\n".join(json.dumps(e) for e in parts) + "\n]}\n")


main()
