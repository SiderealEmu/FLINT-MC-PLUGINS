#!/usr/bin/env python3
"""Draws the looks of Mobwright's example mobs (plugins/mobwright/assets): the Frost King's skin, and the
shape, picture and movements of the Slag Hulk.

    python3 tools/gen_mobwright.py
"""

import json
import os

import numpy as np
from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "mobwright", "assets")
R = np.random.RandomState(5)


def rgb(c):
    return tuple(int(c[i : i + 2], 16) for i in (0, 2, 4))


def fill(im, x, y, w, h, c, rough=7, light=1.0):
    for j in range(h):
        for i in range(w):
            n = R.randint(-rough, rough + 1)
            im.putpixel((x + i, y + j), tuple(max(0, min(255, int(v * light) + n)) for v in rgb(c)) + (255,))


def dots(im, x, y, rows, colours):
    for j, row in enumerate(rows):
        for i, k in enumerate(row):
            if k != ".":
                im.putpixel((x + i, y + j), rgb(colours[k]) + (255,))


def box(im, u, v, w, h, d, c, rough=7):
    """All six sides of a box, lit from above."""
    fill(im, u + d, v, w, d, c, rough, 1.12), fill(im, u + d + w, v, w, d, c, rough, 0.6)
    fill(im, u, v + d, d, h, c, rough, 0.85), fill(im, u + d, v + d, w, h, c, rough)
    fill(im, u + d + w, v + d, d, h, c, rough, 0.85), fill(im, u + 2 * d + w, v + d, w, h, c, rough, 0.8)


def frostking():
    im = Image.new("RGBA", (64, 64))
    ice, robe, fur, gold, dark = "9fd3ea", "23406e", "e9eef2", "e3bf52", "16294a"
    box(im, 0, 0, 8, 8, 8, ice)  # head
    colours = {"w": "ffffff", "b": "39e0ff", "k": "1b3550", "s": "6fb0d0", "f": "f3f7fa", "g": gold, "G": "a9822c", "r": "7be8ff"}
    dots(im, 8, 8, ["ssssssss", "s......s", "kkk..kkk", "kbw..wbk", "...ss...", "ffffffff", "ffkkkkff", "ffffffff"], colours)
    for x in (0, 16, 24):  # hair and beard go round
        fill(im, x, 8, 8, 3, fur, 5, 0.93)
    fill(im, 24, 8, 8, 8, fur, 6, 0.9)
    fill(im, 4, 8, 4, 8, fur, 6, 0.95), fill(im, 16, 8, 4, 8, fur, 6, 0.95)
    # The crown is the layer over the head: points of ice in gold.
    points = ["r..r..r.", "g..g..g.", "gGggGggG", "gggggggg"]
    for x in (32, 40, 48, 56):
        dots(im, x, 7, points, colours)
    box(im, 16, 16, 8, 12, 4, robe)  # body
    fill(im, 20, 20, 8, 3, fur), fill(im, 32, 20, 8, 3, fur), fill(im, 16, 20, 4, 3, fur), fill(im, 28, 20, 4, 3, fur)
    fill(im, 23, 23, 2, 9, fur), fill(im, 16, 28, 24, 1, gold, 10)
    dots(im, 23, 23, ["rr", "rr"], colours)
    for u, v in ((40, 16), (32, 48)):  # arms
        box(im, u, v, 4, 12, 4, robe)
        fill(im, u, v + 11, 16, 2, fur), fill(im, u, v + 13, 16, 3, ice), fill(im, u, v + 4, 16, 1, gold, 10)
    for u, v in ((0, 16), (16, 48)):  # legs
        box(im, u, v, 4, 12, 4, dark)
        fill(im, u, v + 11, 16, 1, gold, 10), fill(im, u, v + 12, 16, 4, "41566e")
    # Over the body: the hem of a cloak in the back, and shards on the shoulders.
    fill(im, 32, 36, 8, 12, "34588f", 8)
    fill(im, 32, 46, 8, 2, fur)
    for u, v in ((40, 32), (48, 48)):
        for x in range(16):
            for y in range(R.randint(1, 4)):
                im.putpixel((u + x, v + 4 + y), rgb("c9f1ff") + (255,))
    im.save(f"{OUT}/frostking.png")


# name: (corner u, v, width, height, depth, where it is: x, y, z, what it turns round, its parent)
HULK = {
    "body": (0, 0, 16, 14, 10, (-8, 10, -5), (0, 12, 0), None),
    "head": (56, 0, 8, 7, 8, (-4, 20, -11), (0, 22, -4), "body"),
    "rightArm": (0, 26, 6, 18, 6, (-14, 5, -3), (-9, 21, 0), "body"),
    "leftArm": (26, 26, 6, 18, 6, (8, 5, -3), (9, 21, 0), "body"),
    "rightLeg": (56, 26, 6, 10, 6, (-7, 0, -3), (-4, 10, 0), None),
    "leftLeg": (82, 26, 6, 10, 6, (1, 0, -3), (4, 10, 0), None),
}


def slaghulk():
    im = Image.new("RGBA", (128, 64))
    for name, (u, v, w, h, d, *_rest) in HULK.items():
        box(im, u, v, w, h, d, "38322f", 9)
        for _ in range((w + d) * h // 26):  # cracks with fire in them, on the four sides
            x, y = R.randint(u, u + 2 * (w + d)), R.randint(v + d, v + d + h)
            for _ in range(R.randint(3, 8)):
                if u <= x < u + 2 * (w + d) and v + d <= y < v + d + h:
                    im.putpixel((x, y), rgb(["ff7a1a", "ffb52e", "d9440f"][R.randint(3)]) + (255,))
                x, y = x + R.randint(-1, 2), y + R.randint(0, 2)
    u, v = 56 + 8, 0 + 8
    dots(im, u, v, ["........", "yy....yy", "wy....yw", "........", ".yoyoyo.", ".oyoyoy.", "........"], {"y": "ffd45a", "w": "fff6c8", "o": "ff6a12"})
    im.save(f"{OUT}/slaghulk.png")
    bones = []
    for name, (u, v, w, h, d, at, pivot, parent) in HULK.items():
        b = {"name": name, "pivot": list(pivot), "cubes": [{"origin": list(at), "size": [w, h, d], "uv": [u, v]}]}
        if parent:
            b["parent"] = parent
        bones.append(b)
    geo = {"format_version": "1.12.0", "minecraft:geometry": [{"description": {"identifier": "geometry.slaghulk", "texture_width": 128, "texture_height": 64, "visible_bounds_width": 4, "visible_bounds_height": 3, "visible_bounds_offset": [0, 1, 0]}, "bones": bones}]}
    step = "math.cos(query.modified_distance_moved * 32) * %d * query.modified_move_speed"
    turn = lambda *keys: {"rotation": {str(t): v for t, v in keys}}
    moves = {
        "idle": {"loop": True, "bones": {"body": {"rotation": ["math.sin(query.anim_time * 90) * 1.5", 0, 0]}, "rightArm": {"rotation": [0, 0, "3 + math.sin(query.anim_time * 90) * 2"]}, "leftArm": {"rotation": [0, 0, "-3 - math.sin(query.anim_time * 90) * 2"]}}},
        "walk": {"loop": True, "bones": {"rightLeg": {"rotation": [step % 45, 0, 0]}, "leftLeg": {"rotation": [step % -45, 0, 0]}, "rightArm": {"rotation": [step % -30, 0, 0]}, "leftArm": {"rotation": [step % 30, 0, 0]}, "body": {"rotation": [6, 0, step % 4]}}},
        "attack": {"animation_length": 0.5, "bones": {"rightArm": turn((0.0, [0, 0, 0]), (0.15, [-130, 0, 10]), (0.3, [-30, 0, 0]), (0.5, [0, 0, 0])), "body": turn((0.0, [0, 0, 0]), (0.15, [-8, 12, 0]), (0.3, [14, -10, 0]), (0.5, [0, 0, 0]))}},
        "slam": {"animation_length": 1.6, "bones": {"rightArm": turn((0.0, [0, 0, 0]), (0.5, [-170, 0, 12]), (1.15, [-175, 0, 12]), (1.3, [-40, 0, 0]), (1.6, [0, 0, 0])), "leftArm": turn((0.0, [0, 0, 0]), (0.5, [-170, 0, -12]), (1.15, [-175, 0, -12]), (1.3, [-40, 0, 0]), (1.6, [0, 0, 0])), "body": turn((0.0, [0, 0, 0]), (0.5, [-12, 0, 0]), (1.15, [-14, 0, 0]), (1.3, [28, 0, 0]), (1.6, [0, 0, 0]))}},
        "hurt": {"animation_length": 0.3, "bones": {"body": turn((0.0, [0, 0, 0]), (0.1, [-8, 0, 5]), (0.3, [0, 0, 0]))}},
        "death": {"animation_length": 1.0, "bones": {"body": {"rotation": {"0.0": [0, 0, 0], "0.8": [75, 0, 0]}, "position": {"0.0": [0, 0, 0], "0.8": [0, -7, 0]}}}},
    }
    json.dump(geo, open(f"{OUT}/slaghulk.geo.json", "w"), indent=1)
    json.dump({"format_version": "1.8.0", "animations": {f"animation.slaghulk.{k}": v for k, v in moves.items()}}, open(f"{OUT}/slaghulk.animation.json", "w"), indent=1)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    frostking()
    slaghulk()
