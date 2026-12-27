#!/usr/bin/env python3
"""Writes plugins/heft/data/shapes.txt: how large each item is as it lies on the ground, and where its
middle is, worked out from the models in the official Java game (only the numbers are kept).

    python3 tools/gen_item_shapes.py <Minecraft's client.jar>

A line is `cx cy cz sx sy sz | item item ...`: the middle and the size in sixteenths of a
block, as an item display draws the item in its `ground` context. Items that are not in the
file are flat pictures.
"""
import collections
import itertools
import json
import math
import os
import sys
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
jar = zipfile.ZipFile(sys.argv[1])
FLAT = "flat"
# Drawn by the game's code, not from a model: the boxes they take, in sixteenths.
SPECIAL = {
    "chest": ((1, 0, 1), (15, 14, 15)),
    "head": ((4, 0, 4), (12, 8, 12)),
    "player_head": ((4, 0, 4), (12, 8, 12)),
    "conduit": ((5, 5, 5), (11, 11, 11)),
    "decorated_pot": ((1, 0, 1), (15, 20, 15)),
    "banner": ((1, 0, 6), (15, 29, 10)),
    "shield": ((-6, -11, -5), (6, 11, 2)),
    "copper_golem_statue": ((3, 0, 4), (13, 15, 12)),
}


def read(path):
    return json.loads(jar.read(f"assets/minecraft/{path}.json"))


def short(name):
    return name.split(":")[-1]


def ground(node):
    """The parts an item is drawn with on the ground: (model, special kind, moved by)."""
    kind = short(node.get("type", ""))
    move = node.get("transformation", {}).get("translation", [0, 0, 0]) if kind == "model" else [0, 0, 0]
    if kind == "model":
        return [(node["model"], None, move)]
    if kind == "special":
        return [(node["base"], short(node["model"]["type"]), move)]
    if kind == "composite":
        return [p for m in node["models"] for p in ground(m)]
    if kind == "condition":
        return ground(node["on_false"])
    if kind == "select":
        if short(node["property"]) == "display_context":
            for case in node["cases"]:
                if "ground" in case["when"]:
                    return ground(case["model"])
        return ground(node.get("fallback") or node["cases"][0]["model"])
    if kind == "range_dispatch":
        return ground(node.get("fallback") or node["entries"][0]["model"])
    return []


def turn(p, axis, degrees, about=(0, 0, 0)):
    s, c = math.sin(math.radians(degrees)), math.cos(math.radians(degrees))
    a, b = [(1, 2), (2, 0), (0, 1)]["xyz".index(axis)]
    q = [p[i] - about[i] for i in range(3)]
    q[a], q[b] = q[a] * c - q[b] * s, q[a] * s + q[b] * c
    return [q[i] + about[i] for i in range(3)]


def corners(lo, hi):
    return [list(p) for p in itertools.product(*zip(lo, hi))]


def model(name):
    """All corners of a model's boxes (FLAT for a picture), and its `ground` transform."""
    boxes, way = None, None
    while name:
        name = short(name)
        if name.startswith("builtin/"):
            return FLAT if boxes is None else boxes, way
        m = read(f"models/{name}")
        way = way or m.get("display", {}).get("ground")
        if boxes is None and "elements" in m:
            boxes = []
            for e in m["elements"]:
                ps = corners(e["from"], e["to"])
                r = e.get("rotation")
                if r and "axis" in r:
                    ps = [turn(p, r["axis"], r["angle"], r["origin"]) for p in ps]
                boxes += ps
        name = m.get("parent")
    return boxes, way


out = collections.defaultdict(list)
for path in sorted(n for n in jar.namelist() if n.startswith("assets/minecraft/items/") and n.endswith(".json")):
    item = os.path.basename(path)[:-5]
    points, way, flat = [], None, False
    for base, special, move in ground(json.loads(jar.read(path))["model"]):
        boxes, its_way = model(base)
        way = way or its_way
        if special:
            boxes = corners(*SPECIAL.get(special, ((0, 0, 0), (16, 16, 16))))
        if boxes == FLAT:
            flat = True
        points += [[p[i] + move[i] * 16 for i in range(3)] for p in (boxes if boxes and boxes != FLAT else [])]
    if flat or not points:
        continue
    way = way or {}
    size, rot, off = way.get("scale", [1, 1, 1]), way.get("rotation", [0, 0, 0]), way.get("translation", [0, 0, 0])
    done = []
    for p in points:
        p = [(p[i] - 8) * size[i] for i in range(3)]
        for axis in (2, 1, 0):
            p = turn(p, "xyz"[axis], rot[axis])
        p = [p[i] + off[i] for i in range(3)]
        done.append([-p[0], p[1], -p[2]])  # the game turns every item display round
    lo, hi = [min(p[i] for p in done) for i in range(3)], [max(p[i] for p in done) for i in range(3)]
    key = [round((lo[i] + hi[i]) / 2, 2) + 0.0 for i in range(3)] + [round(hi[i] - lo[i], 2) for i in range(3)]
    out[" ".join(f"{v:g}" for v in key)].append(item)

with open(os.path.join(ROOT, "plugins/heft/data/shapes.txt"), "w") as f:
    for key, items in sorted(out.items(), key=lambda kv: (-len(kv[1]), kv[0])):
        f.write(f"{key} | {' '.join(items)}\n")
print(sum(map(len, out.values())), "items with depth,", len(out), "shapes")
