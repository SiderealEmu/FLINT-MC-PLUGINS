#!/usr/bin/env python3
"""Draws the looping animations of the Guide's tutorials (plugins/guide/assets/tutorials):

    python3 tools/gen_tutorials.py [--look <folder>] [name ...]

The scenes are in tools/tutorials/. The game's own pictures come from its Java client: unpack
`assets/minecraft/textures` of the client's jar and name that folder in VANILLA_ASSETS.
`--look` writes each as a GIF there instead, to look at.

Of each animation come
- `<name>.png`, its first picture;
- `<name>_b.png` and `<name>_b.json`, for Bedrock: all pictures in lines, and where each is, in
  the form the drawing program Aseprite writes, which the game's own tips use too;
- `<name>_j<n>.png`, for Java: only the parts that change, a strip for each, one under the other
  (every animated picture stays in the graphics card's memory there);
and `list.txt`, which says for each: its name, how long a picture stays (ticks), the order of the
pictures, and where each part is (x, y, width, height).
"""

import importlib
import json
import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
OUT = os.path.join(HERE, "..", "plugins", "guide", "assets", "tutorials")

from tutorials.scene import H, W, Canvas, Scene  # noqa: E402

TILE = 16  # The game wants the sides of an animated picture to be a multiple of this.
COLOURS = 168
ACCENTS = [
    (255, 205, 80), (180, 145, 65), (110, 190, 255), (70, 115, 155), (110, 230, 120), (70, 140, 80), (230, 70, 60), (140, 50, 45), (240, 190, 60),
    (110, 210, 90), (225, 228, 238), (130, 132, 145), (255, 190, 50), (255, 255, 255), (240, 130, 40), (190, 110, 240),
]
ACROSS = 7  # Pictures in a line for Bedrock: 2016 wide.
TICKS = 2


def scenes():
    found = {}
    for file in sorted(os.listdir(os.path.join(HERE, "tutorials"))):
        if file.endswith(".py") and file not in ("scene.py", "common.py"):
            module = importlib.import_module("tutorials." + file[:-3])
            for name, made in module.SCENES.items():
                found[name] = made
    return found


def pictures(name):
    """All pictures of a scene, in as few colours as will do."""
    made = scenes()[name]
    base = Canvas(made["zoom"], made["look"])
    if "still" in made:
        made["still"](Scene(base, True))
    frames = []
    for n in range(made.get("frames", 24)):
        c = base.copy()
        c.glass = list(base.glass)
        made["draw"](Scene(c, False), n / made.get("frames", 24))
        frames.append(np.asarray(c.finish()))
    tall = Image.fromarray(np.concatenate(frames[:: max(1, len(frames) // 8)]))
    palette = tall.quantize(COLOURS, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    # Small bright things (arrows, the mouse) are too few dots to get a colour of their own.
    listed = (palette.getpalette() + [0] * 768)[: 3 * COLOURS] + [v for c in ACCENTS for v in c]
    whole = np.concatenate(frames)
    index = np.asarray(Image.fromarray(whole).quantize(palette=palette, dither=Image.Dither.NONE)).copy()
    for n, c in enumerate(ACCENTS):
        index[np.abs(whole.astype(np.int16) - c).max(2) < 14] = COLOURS + n
    index = index.reshape(len(frames), H, W)
    colours = np.array(listed, np.uint8)
    return index, colours


def parts(changed):
    """Boxes of whole tiles round what changes: as few and small as cutting at empty lines makes them."""
    tiles = changed.reshape(H // TILE, TILE, W // TILE, TILE).any((1, 3))

    def cut(x0, y0, x1, y1):
        t = tiles[y0:y1, x0:x1]
        if not t.any():
            return []
        rows, cols = np.flatnonzero(t.any(1)), np.flatnonzero(t.any(0))
        x0, x1, y0, y1 = x0 + cols[0], x0 + cols[-1] + 1, y0 + rows[0], y0 + rows[-1] + 1
        t = tiles[y0:y1, x0:x1]
        best = None
        for axis, (lo, hi) in ((0, (y0, y1)), (1, (x0, x1))):
            for k in range(lo + 1, hi):
                two = [(x0, y0, x1, k), (x0, k, x1, y1)] if axis == 0 else [(x0, y0, k, y1), (k, y0, x1, y1)]
                area = 0
                for a, b, c, d in two:
                    s = tiles[b:d, a:c]
                    r, q = np.flatnonzero(s.any(1)), np.flatnonzero(s.any(0))
                    area += (r[-1] - r[0] + 1) * (q[-1] - q[0] + 1) if len(r) else 0
                if best is None or area < best[0]:
                    best = (area, two)
        if best and best[0] < 0.8 * t.size:
            return cut(*best[1][0]) + cut(*best[1][1])
        return [(x0, y0, x1, y1)]

    return [tuple(int(v) * TILE for v in p) for p in cut(0, 0, W // TILE, H // TILE)]


def save(index, colours, path, clear=False):
    img = Image.fromarray(index.astype(np.uint8), "P")
    img.putpalette(colours.tobytes())
    img.save(path, optimize=True, **({"transparency": 255} if clear else {}))


def make(job):
    name, look = job
    index, colours = pictures(name)
    if look:
        frames = [Image.fromarray(colours.reshape(-1, 3)[i]) for i in index]
        frames = [f.resize((W * 2, H * 2), Image.NEAREST) for f in frames]
        frames[0].save(os.path.join(look, name + ".gif"), save_all=True, append_images=frames[1:], duration=TICKS * 50, loop=0)
        frames[0].save(os.path.join(look, name + ".png"))
        return ""
    # The same picture twice is kept once.
    different, order = [], []
    for i in index:
        n = next((n for n, d in enumerate(different) if (d == i).all()), len(different))
        if n == len(different):
            different.append(i)
        order.append(n)
    all_of = np.stack(different)
    save(all_of[0], colours, os.path.join(OUT, name + ".png"))
    lines = -(-len(all_of) // ACROSS)
    sheet = np.zeros((lines * H, ACROSS * W), np.uint8)
    at = [(n % ACROSS * W, n // ACROSS * H) for n in range(len(all_of))]
    for (x, y), i in zip(at, all_of):
        sheet[y : y + H, x : x + W] = i
    save(sheet, colours, os.path.join(OUT, name + "_b.png"))
    size = {"w": W, "h": H}
    frames = [
        {"filename": f"{name} {k}", "frame": {"x": at[n][0], "y": at[n][1], **size}, "rotated": False, "trimmed": False,
         "spriteSourceSize": {"x": 0, "y": 0, **size}, "sourceSize": size, "duration": TICKS * 50}
        for k, n in enumerate(order)
    ]
    meta = {"image": name + "_b.png", "format": "I8", "size": {"w": sheet.shape[1], "h": sheet.shape[0]}, "scale": "1"}
    with open(os.path.join(OUT, name + "_b.json"), "w") as f:
        json.dump({"frames": frames, "meta": meta}, f, separators=(",", ":"))
    found = parts((all_of != all_of[0]).any(0))
    for n in range(len(found), 100):  # Left from the last time.
        if not os.path.exists(old := os.path.join(OUT, f"{name}_j{n}.png")):
            break
        os.remove(old)
    for n, (x0, y0, x1, y1) in enumerate(found):
        strip = all_of[:, y0:y1, x0:x1]
        save(strip.reshape(-1, x1 - x0), colours, os.path.join(OUT, f"{name}_j{n}.png"))
    where = " ".join(f"{x0},{y0},{x1 - x0},{y1 - y0}" for x0, y0, x1, y1 in found)
    return f"{name}|{TICKS}|{','.join(map(str, order))}|{where}"


if __name__ == "__main__":
    args = sys.argv[1:]
    look = None
    if args[:1] == ["--look"]:
        look, args = args[1], args[2:]
        os.makedirs(look, exist_ok=True)
    os.makedirs(OUT, exist_ok=True)
    names = args or list(scenes())
    with ProcessPoolExecutor() as pool:
        lines = list(pool.map(make, [(n, look) for n in names]))
    if not look:
        path = os.path.join(OUT, "list.txt")
        old = dict(l.split("|", 1) for l in open(path).read().split("\n") if l) if os.path.exists(path) and args else {}
        old.update(l.split("|", 1) for l in lines)
        with open(path, "w") as f:
            f.writelines(f"{n}|{old[n]}\n" for n in sorted(old))
