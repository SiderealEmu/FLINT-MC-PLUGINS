#!/usr/bin/env python3
"""Draws Tidewright's 16x16 textures and writes its models into plugins/tidewright/assets/. All of
them are this project's own. Run it again after changing something:

    python3 tools/gen_tidewright_textures.py plugins/tidewright/assets
"""

import json
import math
import os
import random
import sys

from PIL import Image, ImageDraw

OUT = sys.argv[1] if len(sys.argv) > 1 else "plugins/tidewright/assets"

# Sea-worn oak, navy plates, brass fittings and tarred rope.
OAK = [(150, 112, 70), (158, 119, 75), (142, 105, 65)]
OAK_DARK, OAK_LIGHT = (98, 70, 42), (190, 150, 98)
NAVY = [(52, 74, 98), (56, 79, 104), (48, 69, 92)]
NAVY_DARK, NAVY_LIGHT = (28, 41, 58), (98, 128, 156)
BRASS = [(198, 154, 74), (206, 163, 82), (189, 145, 67)]
BRASS_DARK, BRASS_LIGHT = (124, 88, 38), (244, 212, 134)
SAIL = [(232, 224, 204), (238, 231, 212), (226, 217, 196)]
SAIL_DARK = (184, 170, 144)
GLASS = [(46, 122, 134), (52, 132, 144), (42, 113, 126)]
GLOW, INK = (190, 246, 236), (20, 26, 36)
RED = (188, 62, 48)

rng = random.Random(17)


def new(palette):
    img = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            img.putpixel((x, y), rng.choice(palette) + (255,))
    return img, ImageDraw.Draw(img)


def planks():
    img, d = new(OAK)
    for y in (3, 7, 11, 15):
        d.line((0, y, 15, y), fill=OAK_DARK)
        d.line((0, y - 3, 15, y - 3), fill=OAK_LIGHT)
    for x, y in ((4, 0), (11, 4), (6, 8), (13, 12)):
        d.line((x, y, x, y + 2), fill=OAK_DARK)
    return img, d


def plate():
    img, d = new(NAVY)
    d.rectangle((0, 0, 15, 15), outline=NAVY_DARK)
    d.line((1, 1, 14, 1), fill=NAVY_LIGHT)
    d.line((1, 1, 1, 14), fill=NAVY_LIGHT)
    for x in (3, 12):
        for y in (3, 12):
            d.point((x, y), fill=BRASS_LIGHT)
            d.point((x + 1, y + 1), fill=NAVY_DARK)
    return img, d


def ring(d, cx, cy, r, colour, width=1):
    d.ellipse((cx - r, cy - r, cx + r, cy + r), outline=colour, width=width)


def save(name, img):
    img.save(os.path.join(OUT, name + ".png"))


def pictures():
    save("oak", planks()[0])
    save("plate", plate()[0])

    img, d = plate()  # plating: strapped twice over
    d.line((0, 7, 15, 7), fill=NAVY_DARK)
    d.line((0, 8, 15, 8), fill=NAVY_LIGHT)
    for x in (1, 5, 9, 13):
        d.point((x, 6), fill=BRASS_LIGHT)
        d.point((x, 10), fill=BRASS_LIGHT)
    save("plating", img)

    img, d = new(BRASS)
    d.rectangle((0, 0, 15, 15), outline=BRASS_DARK)
    d.line((1, 1, 14, 1), fill=BRASS_LIGHT)
    save("brass", img)

    img, d = plate()  # where the shaft goes in
    ring(d, 7.5, 7.5, 4.5, BRASS_DARK, 2)
    d.rectangle((6, 6, 9, 9), fill=(120, 120, 124))
    d.rectangle((7, 7, 8, 8), fill=INK)
    save("shaft_hole", img)

    img, d = plate()  # the housing's front, behind the blades
    ring(d, 7.5, 7.5, 6, BRASS[0], 1)
    ring(d, 7.5, 7.5, 3, BRASS_DARK, 1)
    d.rectangle((6, 6, 9, 9), fill=BRASS[1])
    save("screw_front", img)

    img, d = new(BRASS)  # a blade
    d.line((0, 0, 0, 15), fill=BRASS_LIGHT)
    d.line((15, 0, 15, 15), fill=BRASS_DARK)
    for i in range(0, 16, 5):
        d.line((3, i, 12, min(15, i + 2)), fill=BRASS_LIGHT)
    save("blade", img)

    for name, level in (("tank", 0), ("tank_top", None)):
        img, d = plate()
        if level is None:
            ring(d, 7.5, 7.5, 4.5, BRASS[0], 1)
            d.line((4, 7, 11, 7), fill=BRASS_LIGHT)
            d.line((7, 4, 7, 11), fill=BRASS_LIGHT)
        else:
            d.rectangle((5, 3, 10, 12), fill=GLASS[0], outline=BRASS_DARK)
            for y in range(7, 12):
                for x in range(6, 10):
                    d.point((x, y), fill=rng.choice([(72, 164, 190), (82, 176, 200), (62, 150, 180)]))
            d.line((6, 7, 9, 7), fill=GLOW)
        save(name, img)

    img, d = plate()  # the pump: a wheel and a pipe
    d.rectangle((2, 9, 13, 12), fill=BRASS[0], outline=BRASS_DARK)
    ring(d, 7.5, 6, 3.5, RED, 1)
    d.line((4, 6, 11, 6), fill=RED)
    d.line((7, 3, 7, 9), fill=RED)
    save("pump", img)

    img, d = new([GLOW, (206, 250, 240), (176, 238, 226)])  # the lamp
    d.rectangle((0, 0, 15, 15), outline=BRASS_DARK, width=2)
    for i in (5, 10):
        d.line((i, 2, i, 13), fill=BRASS[0])
        d.line((2, i, 13, i), fill=BRASS[0])
    save("lamp", img)

    img, d = plate()  # the sounder's dial
    d.ellipse((2, 2, 13, 13), fill=(16, 44, 42), outline=BRASS_LIGHT)
    for r in (2, 4):
        ring(d, 7.5, 7.5, r, (48, 128, 104))
    d.line((7, 7, 11, 4), fill=GLOW)
    d.point((5, 10), fill=GLOW)
    d.point((10, 9), fill=GLOW)
    save("sounder", img)

    img, d = new(SAIL)
    for x in (0, 8):
        d.line((x, 0, x, 15), fill=SAIL_DARK)
        for y in range(1, 16, 3):
            d.point((x + 1, y), fill=SAIL_DARK)
    save("canvas", img)

    img, d = planks()  # the bollard, with rope round it
    for y in (4, 5, 7, 8, 10, 11):
        for x in range(16):
            d.point((x, y), fill=[(196, 168, 112), (170, 140, 88)][(x + y) % 3 == 0])
    save("bollard", img)
    img, d = planks()
    ring(d, 7.5, 7.5, 5, (196, 168, 112), 2)
    save("bollard_top", img)
    for name, cloth, seam in (("black_canvas", [(40, 38, 44), (45, 43, 50), (36, 34, 40)], (26, 24, 30)), ("red_canvas", [(152, 42, 38), (160, 48, 42), (144, 38, 36)], (116, 28, 28)), ("blue_canvas", [(48, 74, 140), (54, 80, 148), (44, 68, 132)], (34, 54, 108))):
        img, d = new(cloth)
        for x in (0, 8):
            d.line((x, 0, x, 15), fill=seam)
            for y in range(1, 16, 3):
                d.point((x + 1, y), fill=seam)
        save(name, img)


def faces(texture, a, b, only=None):
    """All six sides of a box, each with as much of the picture as it is large."""
    w, h, t = (min(16, b[i] - a[i]) for i in range(3))
    sizes = {"north": (w, h), "south": (w, h), "east": (t, h), "west": (t, h), "up": (w, t), "down": (w, t)}
    return {k: {"uv": [0, 0, u, v], "texture": f"#{texture}"} for k, (u, v) in sizes.items() if only is None or k in only}


def box(texture, a, b, turn=None, **other):
    e = {"from": a, "to": b, "faces": faces(texture, a, b)}
    for side, t in other.items():
        e["faces"][side] = {"uv": [0, 0, 16, 16], "texture": f"#{t}"}
    if turn:
        axis, angle, origin = turn
        e["rotation"] = {"origin": origin, "axis": axis, "angle": angle}
    return e


def write(name, credit, elements):
    with open(os.path.join(OUT, name + ".json"), "w") as f:
        json.dump({"credit": credit, "elements": elements}, f, separators=(",", ": "))
        f.write("\n")


def blades(z):
    """Four blades and a boss, turning round z at `z`."""
    return [
        box("blade", [5.5, 10, z - 0.5], [10.5, 17, z + 0.5], ("y", 22.5, [8, 13, z])),
        box("blade", [5.5, -1, z - 0.5], [10.5, 6, z + 0.5], ("y", -22.5, [8, 3, z])),
        box("blade", [10, 5.5, z - 0.5], [17, 10.5, z + 0.5], ("x", 22.5, [13, 8, z])),
        box("blade", [-1, 5.5, z - 0.5], [6, 10.5, z + 0.5], ("x", -22.5, [3, 8, z])),
        box("brass", [6, 6, z - 2], [10, 10, z + 1.5]),
    ]


def models():
    housing = box("plate", [2, 2, 4], [14, 14, 16], north="front", south="hole")
    write("screw", "The screw as it stands: blades before a housing.", [housing] + blades(1.5))
    write("screw_blades", "The blades alone, turning at sea.", blades(8))
    write("rudder", "A rudder: a broad board on a post.", [
        box("brass", [7, 0, 12], [9, 16, 16]),
        box("oak", [7.25, 0, 0], [8.75, 13, 12]),
        box("brass", [6.5, 3, 11], [9.5, 5, 16]),
        box("brass", [6.5, 9, 11], [9.5, 11, 16]),
    ])
    # The oar's north is the water's side.
    write("oar", "An oar in its rowlock.", [
        box("brass", [6, 0, 9], [10, 3, 13]),
        box("oak", [7.25, 3, -6], [8.75, 4.5, 16], ("x", -22.5, [8, 4, 11])),
        box("oak", [6, 3.25, -14], [10, 4.25, -6], ("x", -22.5, [8, 4, 11])),
    ])
    wheel = []
    for a, b in (([3, 14, 8], [13, 15, 9]), ([3, 5, 8], [13, 6, 9]), ([3, 6, 8], [4, 14, 9]), ([12, 6, 8], [13, 14, 9]),
                 ([1, 9.5, 8.1], [15, 10.5, 8.9]), ([7.5, 3, 8.1], [8.5, 17, 8.9])):
        wheel.append(box("oak", a, b))
    write("helm", "A ship's wheel on its stand; its north looks at who steers.", wheel + [
        box("brass", [7, 9, 7], [9, 11, 12]),
        box("oak", [6, 0, 9], [10, 12, 13]),
        box("brass", [4, 0, 7], [12, 1, 15]),
    ])


os.makedirs(OUT, exist_ok=True)
pictures()
models()
