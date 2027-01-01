#!/usr/bin/env python3
"""Draws the furniture of the plugin Joinery: the shapes (plugins/joinery/assets/*.json) and the lamps' own pictures.

    python3 tools/gen_joinery.py

Wood, wool and the like are the game's own pictures, which the plugin names. A shape has its front to the north and is
made of boxes, in sixteenths of a block. Needs Pillow.
"""

import json
import os
import random

from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "joinery", "assets")


def span(a, b):
    """The part of a picture for a side from a to b: what lies there, or for what sticks out of the block, moved back in."""
    size = b - a
    if size > 16:
        raise SystemExit(f"a box from {a} to {b} is longer than a picture: split it")
    a = a % 16
    a = min(a, 16 - size)
    return a, a + size


def box(x0, y0, z0, x1, y1, z1, tex, *, glow=False, leave=(), **sides):
    """One box. `leave` names the sides nobody sees, `sides` gives some another picture."""
    (u0, u1), (w0, w1) = span(x0, x1), span(z0, z1)
    v0, v1 = span(y0, y1)
    v0, v1 = 16 - v1, 16 - v0
    uv = {
        "north": [16 - u1, v0, 16 - u0, v1],
        "south": [u0, v0, u1, v1],
        "west": [w0, v0, w1, v1],
        "east": [16 - w1, v0, 16 - w0, v1],
        "up": [u0, w0, u1, w1],
        "down": [u0, 16 - w1, u1, 16 - w0],
    }
    e = {"from": [x0, y0, z0], "to": [x1, y1, z1], "faces": {s: {"uv": uv[s], "texture": "#" + sides.get(s, tex)} for s in uv if s not in leave}}
    if glow:
        e["light_emission"] = 15
        e["shade"] = False
    return e


def tall(x0, y0, z0, x1, y1, z1, tex, **k):
    """A box that is higher than a block, in pieces."""
    out = []
    while y0 < y1:
        top = min(y1, (y0 // 16 + 1) * 16)
        out.append(box(x0, y0, z0, x1, top, z1, tex, **k))
        y0 = top
    return out


VIEW = {
    "gui": {"rotation": [30, 225, 0], "translation": [0, 0, 0], "scale": [0.625, 0.625, 0.625]},
    "ground": {"translation": [0, 3, 0], "scale": [0.25, 0.25, 0.25]},
    "fixed": {"rotation": [0, 180, 0], "scale": [0.5, 0.5, 0.5]},
    "thirdperson_righthand": {"rotation": [75, 45, 0], "translation": [0, 2.5, 0], "scale": [0.375, 0.375, 0.375]},
    "firstperson_righthand": {"rotation": [0, 45, 0], "scale": [0.4, 0.4, 0.4]},
    "firstperson_lefthand": {"rotation": [0, 225, 0], "scale": [0.4, 0.4, 0.4]},
}


def view(scale=0.625, up=0.0, turn=45):
    """How it looks in a slot: from the front and above, for the game shows the north side from behind."""
    v = json.loads(json.dumps(VIEW))
    v["gui"] = {"rotation": [30, turn, 0], "translation": [0, up, 0], "scale": [scale] * 3}
    return v


def write(name, elements, display=None):
    with open(os.path.join(OUT, name + ".json"), "w") as f:
        rows = ",\n  ".join(json.dumps(e, separators=(",", ":")) for e in elements)
        f.write('{\n "display": %s,\n "elements": [\n  %s\n ]\n}\n' % (json.dumps(display or view(), separators=(",", ":")), rows))


def chair():
    seat = [box(2.5, 8, 2.5, 13.5, 10, 13.5, "planks", north="log", south="log", west="log", east="log")]
    legs = [box(x, 0, 3, x + 2, 8, 5, "log", leave=("up",)) for x in (3, 11)]
    legs += [b for x in (3, 11) for b in tall(x, 0, 11.5, x + 2, 21, 13.5, "log")]
    rungs = [box(3.5, 3, 5, 4.5, 4, 11.5, "log", leave=("north", "south")), box(11.5, 3, 5, 12.5, 4, 11.5, "log", leave=("north", "south"))]
    back = [box(5, 17, 12, 11, 20, 13, "planks", leave=("west", "east")), box(5, 12.5, 12, 11, 14.5, 13, "planks", leave=("west", "east"))]
    write("chair", seat + legs + rungs + back, view(0.56, -1.5))


def stool():
    top = [box(3, 8, 3, 13, 10, 13, "planks", north="log", south="log", west="log", east="log")]
    legs = [box(x, 0, z, x + 2, 8, z + 2, "log", leave=("up",)) for x in (4, 10) for z in (4, 10)]
    rungs = [box(6, 3, 4.5, 10, 4, 5.5, "log", leave=("west", "east")), box(6, 3, 10.5, 10, 4, 11.5, "log", leave=("west", "east"))]
    write("stool", top + legs + rungs, view(0.7, 1))


def tables():
    """Joined tables lose the legs between them. The grain runs from the west to the east in all of them, so a table is turned
    half round at most, and the legs in the west and the one in the north-east need shapes of their own (`side`)."""
    top = box(0, 13, 0, 16, 16, 16, "planks", north="log", south="log", west="log", east="log")
    leg = lambda x, z: box(x, 0, z, x + 3, 13, z + 3, "log", leave=("up",))
    write("table_4", [top, leg(1, 1), leg(12, 1), leg(1, 12), leg(12, 12)])
    write("table_2", [top, leg(1, 1), leg(12, 1)])
    write("table_2_side", [top, leg(1, 1), leg(1, 12)])
    write("table_1", [top, leg(1, 1)])
    write("table_1_side", [top, leg(12, 1)])
    write("table_0", [top])


def shelf():
    sides = [box(0, 0, 5, 1, 16, 16, "log"), box(15, 0, 5, 16, 16, 16, "log")]
    back = [box(1, 1, 15, 15, 15, 16, "planks", leave=("west", "east", "up", "down"))]
    boards = [box(1, y, 5, 15, y + 1, 16 if y in (0, 15) else 15, "planks", leave=("west", "east")) for y in (0, 7.5, 15)]
    write("shelf", sides + back + boards, view(0.625))


def cabinet():
    out = [box(1, 0, 3, 15, 2, 15, "log", leave=("up",))]
    for y0, y1 in ((2, 16), (16, 30)):
        out.append(box(0.5, y0, 3, 15.5, y1, 16, "planks", leave=("up", "down")))
        for x in (1, 8.25):
            # A door is a frame with a panel set back in it.
            out.append(box(x, y0 + (1 if y0 == 2 else 0), 2, x + 6.75, y1 - (1 if y1 == 30 else 0), 3, "log", leave=("south",)))
            out.append(box(x + 1.5, y0 + (2.5 if y0 == 2 else 1), 1.75, x + 5.25, y1 - (2.5 if y1 == 30 else 1), 2, "planks", leave=("south",)))
    out.append(box(0, 30, 1, 16, 32, 16, "log"))
    out += [box(x, 14, 1, x + 0.75, 18, 1.75, "brass", leave=("south",)) for x in (6.9, 8.35)]
    write("cabinet", out, view(0.4, -3))


def sofas():
    """`east` and `west` say which arm is left when others stand beside it."""
    base = [box(0, 2, 2, 16, 6, 15, "wood"), box(0.25, 6, 1.5, 15.75, 9.5, 11, "wool"), box(0, 6, 11, 16, 18, 15, "wool")]
    base += [box(1, 10.5, 10, 15, 16.5, 11, "wool", leave=("south",))]
    foot = lambda x, z: box(x, 0, z, x + 2, 2, z + 2, "wood", leave=("up",))
    east = [box(13, 6, 1.5, 16, 12.5, 11, "wool", leave=("south", "down")), foot(13, 3), foot(13, 12)]
    west = [box(0, 6, 1.5, 3, 12.5, 11, "wool", leave=("south", "down")), foot(1, 3), foot(1, 12)]
    write("sofa_both", base + east + west, view(0.6, -0.5))
    write("sofa_east", base + east)
    write("sofa_west", base + west)
    write("sofa_none", base)


def lamps():
    # The foot and the stem are brass; the shade is paper, wider below.
    def shade(x, y, z, lit):
        t = "lit" if lit else "paper"
        steps = [box(x - w, y + 2 * i, z - w, x + w, y + 2 * i + 2, z + w, t, glow=lit, leave=("down",) if i else ()) for i, w in enumerate((5, 4.4, 3.8, 3.2))]
        return steps + [box(x - 5.2, y, z - 5.2, x + 5.2, y + 0.5, z + 5.2, "brass", leave=("up", "down"))]

    for lit in (False, True):
        end = "_lit" if lit else ""
        foot = [box(5, 0, 5, 11, 1, 11, "brass", leave=("down",)), box(7, 1, 7, 9, 7, 9, "brass"), box(6, 2, 6, 10, 5, 10, "brass")]
        write("table_lamp" + end, foot + shade(8, 7, 8, lit), view(0.8, 0))
        foot = [box(4, 0, 4, 12, 1, 12, "brass", leave=("down",))] + tall(7.25, 1, 7.25, 8.75, 22, 8.75, "brass", leave=("down",))
        write("floor_lamp" + end, foot + shade(8, 21, 8, lit), view(0.42, -3))
        cord = [box(6, 15, 6, 10, 16, 10, "brass"), box(7.5, 11, 7.5, 8.5, 15, 8.5, "brass")]
        write("hanging_lamp" + end, cord + shade(8, 3, 8, lit), view(0.8, -1))
        arm = [box(5.5, 4, 15, 10.5, 12, 16, "brass"), box(7.25, 5, 10, 8.75, 6.5, 15, "brass", leave=("south",)), box(7.25, 5, 9, 8.75, 8, 10.5, "brass")]
        t = "lit" if lit else "paper"
        cup = [box(8 - w, 7 + 2 * i, 9.75 - w, 8 + w, 9 + 2 * i, 9.75 + w, t, glow=lit, leave=("down",) if i else ()) for i, w in enumerate((3.5, 3, 2.5, 2))]
        write("wall_lamp" + end, arm + cup, view(0.9, -1))


def pictures():
    rng = random.Random(4)

    def draw(name, color):
        img = Image.new("RGB", (16, 16))
        for y in range(16):
            for x in range(16):
                img.putpixel((x, y), tuple(max(0, min(255, int(c))) for c in color(x, y)))
        img.save(os.path.join(OUT, name + ".png"), optimize=True)

    def paper(top, low, grain):
        # Folds run up and down; a little of the light falls off towards the top.
        def color(x, y):
            fold = (-grain if x % 4 == 0 else grain * 0.5 if x % 4 == 1 else 0) + rng.uniform(-2, 2)
            return [a + (b - a) * y / 15 + fold for a, b in zip(top, low)]
        return color

    draw("paper", paper((214, 202, 176), (226, 215, 190), 12))
    draw("paper_lit", paper((255, 214, 140), (255, 240, 196), 9))

    def brass(x, y):
        shine = 26 if (x + y) % 8 == 2 else 12 if (x + y) % 8 == 3 else -10 if (x + y) % 8 == 6 else 0
        edge = -18 if x in (0, 15) or y in (0, 15) else 0
        n = rng.uniform(-4, 4) + shine + edge
        return 184 + n, 138 + n, 66 + n * 0.7

    draw("brass", brass)


if __name__ == "__main__":
    for make in (chair, stool, tables, shelf, cabinet, sofas, lamps, pictures):
        make()
