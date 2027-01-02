#!/usr/bin/env python3
"""Work out the colours the maps are drawn in.

    python3 plugins/maps/tools/block_colors.py <client.jar | plugins>

`plugins` does only the last step again: the blocks of our own plugins that make land, from
their pictures (`<plugin>/assets/blocks`).

Reads the game's own client jar (from the address in Mojang's version manifest) and writes
two small tables of numbers, nothing of the pictures themselves:

- assets/blocks.txt: for each block the average colour of its top and of its side, what
  tints it (g grass, f leaves, d dry leaves, w water, - nothing) on the top and the side,
  and how much of a side its picture covers, in percent;
- assets/biomes.txt: for each biome the colours of grass, leaves, dry leaves and water.
"""
import io
import json
import os
import sys
import zipfile

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "assets")

LANDS = ["lastlight"]

# Blocks whose colour the game's code tints, and by what (a colour: always that one).
TINTS = {
    "grass_block": "g", "short_grass": "g", "tall_grass": "g", "fern": "g", "large_fern": "g", "potted_fern": "g",
    "bush": "g", "sugar_cane": "g", "pink_petals": "g", "wildflowers": "g",
    "oak_leaves": "f", "jungle_leaves": "f", "acacia_leaves": "f", "dark_oak_leaves": "f", "vine": "f", "mangrove_leaves": "f",
    "leaf_litter": "d",
    "water": "w", "bubble_column": "w", "water_cauldron": "w",
    "birch_leaves": (0x80, 0xA7, 0x55), "spruce_leaves": (0x61, 0x99, 0x61), "lily_pad": (0x20, 0x80, 0x30),
    "redstone_wire": (0x9A, 0x10, 0x08), "attached_melon_stem": (0xE0, 0xC7, 0x1C), "attached_pumpkin_stem": (0xE0, 0xC7, 0x1C),
    "melon_stem": (0x60, 0xD0, 0x10), "pumpkin_stem": (0x60, 0xD0, 0x10),
}
# Blocks drawn by code, not by a block model: the picture that comes closest.
LOOKS = {
    "water": "block/water_still", "bubble_column": "block/water_still", "lava": "block/lava_still",
    "chest": "block/oak_planks", "trapped_chest": "block/oak_planks", "ender_chest": "block/obsidian",
    "end_portal": "block/black_concrete", "end_gateway": "block/black_concrete", "decorated_pot": "block/terracotta",
    "conduit": "block/prismarine", "bell": "block/gold_block", "moving_piston": "block/piston_side",
    "sculk_shrieker": "block/sculk_shrieker_side",
}


def of_plugins():
    """The lines of our own plugins' blocks."""
    out = []
    for plugin in LANDS:
        folder = os.path.join(HERE, "../..", plugin, "assets/blocks")
        rust = open(os.path.join(HERE, "../..", plugin, "src/blocks.rs")).read()
        for name in sorted(f[:-4] for f in os.listdir(folder)):
            block = next((n for n in (name, name.removesuffix("_side")) if f'("{n}", ' in rust), None)
            if not block:
                continue  # the top of another
            seen = []
            for part in (f"{block}_top", name):
                file = os.path.join(folder, part + ".png")
                dots = [d for d in Image.open(file if os.path.exists(file) else os.path.join(folder, name + ".png")).convert("RGBA").get_flattened_data() if d[3] > 20]
                seen.append("%02x%02x%02x" % tuple(round(sum(d[k] for d in dots) / len(dots)) for k in range(3)))
            size = Image.open(os.path.join(folder, name + ".png")).size
            out.append(f"{plugin}:{block} {seen[0]} {seen[1]} -- {round(100 * len(dots) / (size[0] * size[1]))}")
    return out


def main():
    jar = zipfile.ZipFile(sys.argv[1])
    names = set(jar.namelist())

    def asset(kind, path, ext):
        path = path.removeprefix("minecraft:")
        f = f"assets/minecraft/{kind}/{path}.{ext}"
        return jar.read(f) if f in names else None

    models, pictures = {}, {}

    def model(path):
        """A model with its parents' textures and shape filled in."""
        if path not in models:
            raw = asset("models", path, "json")
            m = json.loads(raw) if raw else {}
            base = model(m["parent"]) if "parent" in m and not m["parent"].startswith("builtin") else {}
            models[path] = {"textures": {**base.get("textures", {}), **m.get("textures", {})}, "elements": m.get("elements", base.get("elements", []))}
        return models[path]

    def picture(path):
        """Average colour (0-255 each) and the share of pixels that show."""
        if path not in pictures:
            raw = asset("textures", path, "png")
            if raw is None:
                pictures[path] = None
            else:
                img = Image.open(io.BytesIO(raw)).convert("RGBA")
                img = img.crop((0, 0, img.width, min(img.height, img.width)))
                data = img.tobytes()
                px = [data[i : i + 4] for i in range(0, len(data), 4)]
                total = sum(p[3] for p in px)
                color = tuple(sum(p[i] * p[3] for p in px) / total for i in range(3)) if total else (0, 0, 0)
                pictures[path] = (color, sum(p[3] > 25 for p in px) / len(px))
        return pictures[path]

    def texture(m, name):
        for _ in range(12):
            if isinstance(name, dict):
                name = name.get("sprite", "")
            if not name.startswith("#"):
                return name
            name = m["textures"].get(name[1:], "")
        return ""

    def face(m, sides):
        """The picture on the biggest face to one of these sides."""
        best = None
        for e in m["elements"]:
            size = [e["to"][i] - e["from"][i] for i in range(3)]
            for side, f in e.get("faces", {}).items():
                if side not in sides:
                    continue
                area = size[0] * size[2] if side in ("up", "down") else size[0] * size[1] if side in ("north", "south") else size[2] * size[1]
                # The highest of equal tops is the one seen.
                key = (area, e["to"][1])
                if best is None or key > best[0]:
                    best = (key, texture(m, f["texture"]), "tintindex" in f)
        return best and best[1:]

    def first_model(state):
        if "variants" in state:
            keys = list(state["variants"])
            for want in ("age=7", "age=3", "axis=y", "snowy=false", "facing=north", "facing=up"):
                hit = [k for k in keys if want in k.split(",")]
                if hit:
                    keys = hit
                    break
            v = state["variants"][keys[0]]
        else:
            v = state["multipart"][0]["apply"]
        return (v[0] if isinstance(v, list) else v)["model"]

    def dye(color, tint):
        return tuple(c * t / 255 for c, t in zip(color, tint))

    out = []
    for f in sorted(names):
        if not (f.startswith("assets/minecraft/blockstates/") and f.endswith(".json")):
            continue
        name = f.rsplit("/", 1)[1][:-5]
        m = model(first_model(json.loads(jar.read(f))))
        tint = TINTS.get(name)
        if name in LOOKS:
            top = side = (LOOKS[name], True)
        else:
            top = face(m, ("up",)) or face(m, ("north", "south", "east", "west"))
            side = face(m, ("north", "south", "east", "west")) or top
        if top is None:
            particle = texture(m, m["textures"].get("particle", ""))
            if not particle:
                continue
            top = side = (particle, True)
        a, b = picture(top[0].removeprefix("minecraft:")), picture(side[0].removeprefix("minecraft:"))
        if a is None or b is None:
            continue
        colors, tints = [], []
        for (color, _), tinted in ((a, top[1]), (b, side[1])):
            # Grass blocks are green on top; their sides are the picture with earth on it.
            by = tint if tinted and not (name == "grass_block" and (color, _) == b) else None
            if isinstance(by, tuple):
                color, by = dye(color, by), None
            colors.append("%02x%02x%02x" % tuple(round(c) for c in color))
            tints.append(by or "-")
        out.append(f"{name} {colors[0]} {colors[1]} {''.join(tints)} {round(b[1] * 100)}")
    write("blocks.txt", sorted(out + of_plugins()))

    maps = {k: Image.open(io.BytesIO(asset("textures", f"colormap/{k}", "png"))).convert("RGB") for k in ("grass", "foliage", "dry_foliage") if asset("textures", f"colormap/{k}", "png")}

    def from_map(kind, t, r):
        t, r = min(max(t, 0), 1), min(max(r, 0), 1) * min(max(t, 0), 1)
        img = maps.get(kind) or maps["foliage"]
        return img.getpixel((int((1 - t) * 255), int((1 - r) * 255)))

    def number(v, default):
        if isinstance(v, str):
            return tuple(bytes.fromhex(v.lstrip("#")[-6:]))
        return tuple((v >> s) & 255 for s in (16, 8, 0)) if isinstance(v, int) else default

    out = []
    for f in sorted(names):
        if not (f.startswith("data/minecraft/worldgen/biome/") and f.endswith(".json")):
            continue
        b = json.loads(jar.read(f))
        fx = b.get("effects", {})
        t, r = b.get("temperature", 0.5), b.get("downfall", 0.5)
        grass = number(fx.get("grass_color"), from_map("grass", t, r))
        change = fx.get("grass_color_modifier")
        if change == "dark_forest":
            grass = tuple(((g & 0xFE) + h) // 2 for g, h in zip(grass, (0x28, 0x34, 0x0A)))
        elif change == "swamp":
            grass = (0x6A, 0x70, 0x39)
        cols = [grass, number(fx.get("foliage_color"), from_map("foliage", t, r)), number(fx.get("dry_foliage_color"), from_map("dry_foliage", t, r)), number(fx.get("water_color"), (0x3F, 0x76, 0xE4))]
        out.append(" ".join([f.rsplit("/", 1)[1][:-5]] + ["%02x%02x%02x" % c for c in cols]))
    write("biomes.txt", out)


def write(name, lines):
    with open(os.path.join(OUT, name), "w") as f:
        f.write("\n".join(lines) + "\n")
    print(name, len(lines))


if sys.argv[1] == "plugins":
    rest = [l for l in open(os.path.join(OUT, "blocks.txt")).read().splitlines() if ":" not in l]
    write("blocks.txt", sorted(rest + of_plugins()))
else:
    main()
