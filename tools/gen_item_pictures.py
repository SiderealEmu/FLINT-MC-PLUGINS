#!/usr/bin/env python3
"""Writes the Compendium's list of item pictures for Bedrock (plugins/compendium/assets/pictures.txt), and the
short one of all plugins' screens (shared/panels/assets/things.txt):

    python3 tools/gen_item_pictures.py <Flint repository> <resource_pack of Mojang's bedrock-samples> <plugins' pack.mcpack>

A form can show a picture of the game's own by its path, but not an item. So this looks up which
picture stands for each of Java's items: the item's own, or for a block its front. Pictures of
plugins' items come from the plugins' Bedrock pack, which tools/join_test.sh leaves behind as
bedrock.mcpack. Only paths are written down, no picture is copied.

A line is an item's id and a path under `textures/`, with a `|` behind it when the picture is a strip
of several, one below the other. Ends with an error when an item has none. Run it again for a new
version of the game, and when a plugin has new items: the Compendium shows a tag for those it does
not know, and says so in the server's log.
"""

import glob
import json
import os
import re
import struct
import sys
import zipfile

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "compendium", "assets", "pictures.txt")
SHARED = os.path.join(os.path.dirname(OUT), "..", "..", "..", "shared", "panels", "assets", "things.txt")

COLOURS = "white orange magenta light_blue yellow lime pink gray light_gray cyan purple blue brown green red black".split()
silver = lambda colour: colour.replace("light_gray", "silver")

# What neither name leads to. (Banners and shields have no picture of an item.)
BY_HAND = {
    "grass_block": "blocks/grass_side_carried", "snow_block": "blocks/snow", "shelf_mushroom": "blocks/shelf_mushroom_large", "sugar_cane": "items/reeds",
    "iron_chain": "items/chain", "conduit": "blocks/conduit_closed", "redstone": "items/redstone_dust", "minecart": "items/minecart_normal",
    "chest_minecart": "items/minecart_chest", "furnace_minecart": "items/minecart_furnace", "tnt_minecart": "items/minecart_tnt", "hopper_minecart": "items/minecart_hopper",
    "command_block_minecart": "items/minecart_command_block", "test_block": "blocks/structure_block", "test_instance_block": "blocks/structure_block_data",
    "turtle_scute": "items/turtle_shell_piece", "bow": "items/bow_standby", "crossbow": "items/crossbow_standby", "lapis_lazuli": "items/dye_powder_blue",
    "map": "items/map_empty", "enchanted_golden_apple": "items/apple_golden", "golden_apple": "items/apple_golden", "bucket": "items/bucket_empty", "tropical_fish_bucket": "items/bucket_tropical",
    "book": "items/book_normal", "knowledge_book": "items/book_enchanted", "slime_ball": "items/slimeball", "compass": "items/compass_item", "clock": "items/clock_item",
    "fishing_rod": "items/fishing_rod_uncast", "cod": "items/fish_raw", "cooked_cod": "items/fish_cooked", "tropical_fish": "items/fish_clownfish_raw",
    "ink_sac": "items/dye_powder_black", "glow_ink_sac": "items/dye_powder_glow", "cocoa_beans": "items/dye_powder_brown", "bone_meal": "items/dye_powder_white",
    "melon_slice": "items/melon", "glistering_melon_slice": "items/melon_speckled", "glass_bottle": "items/potion_bottle_empty", "potion": "items/potion_bottle_drinkable",
    "splash_potion": "items/potion_bottle_splash", "lingering_potion": "items/potion_bottle_lingering", "fire_charge": "items/fireball", "firework_rocket": "items/fireworks",
    "firework_star": "items/fireworks_charge", "shield": "items/empty_armor_slot_shield", "totem_of_undying": "items/totem", "filled_map": "items/map_filled",
    "ocean_monument_map": "items/map_monument", "woodland_mansion_map": "items/map_mansion", "buried_trial_chambers_map": "items/map_trial_chambers",
    "jungle_pyramid_map": "items/map_jungle_temple", "buried_treasure_map": "items/map_nautilus", "buried_ancient_city_map": "items/map_ancient_city",
    "buried_mineshaft_map": "items/map_mineshaft", "abandoned_camp_map": "items/map_abandoned_campsite", "tropical_fish_spawn_egg": "items/spawn_eggs/spawn_egg_tropicalfish",
    "oak_sign": "items/sign", "dark_oak_sign": "items/sign_darkoak", "dark_oak_boat": "items/boat_darkoak", "golden_spear": "items/spear/gold_spear",
    "wooden_spear": "items/spear/wood_spear", "golden_nautilus_armor": "items/nautilus_armor/gold_nautilus_armor",
    # The spawn eggs have the mobs' faces.
    **{f"{m}_{part}": f"items/spawn_eggs/spawn_egg_{egg}" for m, part, egg in [
        ("skeleton", "skull", "skeleton"), ("wither_skeleton", "skull", "wither_skeleton"), ("zombie", "head", "zombie"), ("creeper", "head", "creeper"),
        ("dragon", "head", "ender_dragon"), ("piglin", "head", "piglin")]},
    "player_head": "items/spawn_eggs/spawn_egg_villager",
    **{f"{c}_bed": f"items/bed_{silver(c)}" for c in COLOURS},
    **{f"{c}_dye": f"items/dye_powder_{silver(c)}" + ("_new" if c in ("black", "blue", "brown", "white") else "") for c in COLOURS},
    **{f"{c}_banner": f"blocks/wool_colored_{silver(c)}" for c in COLOURS},
}


def older(name):
    """The names Bedrock's files have for things that were called otherwise once."""
    yield re.sub("^golden_", "gold_", re.sub("^wooden_", "wood_", name))
    for pattern, new in [
        (r"(\w+)_(boat|sign|bucket|minecart|seeds)", r"\2_\1"), (r"music_disc_(\w+)", r"record_\1"), (r"(\w+)_spawn_egg", r"spawn_eggs/spawn_egg_\1"),
        (r"(\w+)_harness", r"harness/harness_\1"), (r"(\w+)_bundle", r"bundle_\1"), (r"(\w+)_village_map", r"map_\1_village"), (r"(\w+)_map", r"map_\1"),
        (r"cooked_(\w+)", r"\1_cooked"), (r"(\w+)", r"\1_raw"), (r"(writable|written|enchanted)_book", r"book_\1"), (r"(golden|baked|poisonous)_(carrot|potato)", r"\2_\1"),
        (r"popped_(\w+)", r"\1_popped"), (r"fermented_(\w+)", r"\1_fermented"),
    ]:
        if re.fullmatch(pattern, name):
            yield re.sub(pattern, new, name)


def load(text):
    # Comments, but not what looks like one in a string; and commas too many.
    text = re.sub(r'("(?:\\.|[^"\\])*")|//[^\n]*|/\*.*?\*/', lambda m: m[1] or "", text, flags=re.S)
    return json.loads(re.sub(r",(\s*[}\]])", r"\1", text), strict=False)


def registry(raw):
    """Bedrock's items by number: the names in the registry the server sends."""
    out = {}
    for m in re.finditer(rb"(?s)(.)(?=minecraft:)", raw):
        name, at = raw[m.end() : m.end() + m[1][0]], m.end() + m[1][0]
        if re.fullmatch(rb"minecraft:[a-z0-9_.]+", name):
            out.setdefault(struct.unpack("<h", raw[at : at + 2])[0], name[10:].decode())
    return out


def size(raw, name):
    if name.endswith(".png"):
        return struct.unpack(">II", raw[16:24])
    return struct.unpack("<HH", raw[12:16])  # tga


class Vanilla:
    def __init__(self, pack):
        read = lambda p: load(open(os.path.join(pack, p), encoding="utf-8-sig").read())
        self.pack = pack
        self.items = read("textures/item_texture.json")["texture_data"]
        self.terrain = read("textures/terrain_texture.json")["texture_data"]
        self.blocks = read("blocks.json")

    def file(self, path):
        for end in (".png", ".tga"):
            full = os.path.join(self.pack, path + end)
            if os.path.exists(full):
                return full
        return None

    def shape(self, path):
        """What is written behind the path; None when there is no such picture."""
        full = self.file(path)
        if not full:
            return None
        w, h = size(open(full, "rb").read(32), full)
        return "" if w == h else "|" if h % w == 0 and w == 16 else None

    def paths(self, entry):
        found = entry["textures"]
        found = found if isinstance(found, list) else [found]
        return [f["path"] if isinstance(f, dict) else f for f in found]

    def of_block(self, name):
        block = self.blocks.get(name) or {}
        for kind in ("carried_textures", "textures"):
            faces = block.get(kind)
            faces = {"side": faces} if isinstance(faces, str) else faces or {}
            for face in ("south", "side", "north", "up", "west", "east", "down"):
                if face in faces and faces[face] in self.terrain:
                    yield from self.paths(self.terrain[faces[face]])[:1]

    def of(self, java, bedrock, is_block):
        if java in BY_HAND:
            yield "textures/" + BY_HAND[java]
            return
        for name in (java, bedrock):
            yield f"textures/items/{name}"
            if name in self.items and len(self.paths(self.items[name])) == 1:
                yield self.paths(self.items[name])[0]
        if is_block:
            yield from self.of_block(bedrock)
        for name in (java, bedrock):
            yield f"textures/blocks/{name}"
        for name in older(java):
            yield f"textures/items/{name}"


def plugins(pack):
    """The pictures of plugins' items by the pack's own files."""
    z = zipfile.ZipFile(pack)
    names = set(z.namelist())
    out = {}
    for n in sorted(names):
        m = re.fullmatch(r"textures/(items|blocks)/([a-z0-9_]+)/([a-z0-9_]+)\.png", n)
        if not m:
            continue
        kind, plugin, name = m.groups()
        if plugin in ("flint", "flint_looks"):
            continue  # What Flint itself draws: leaves in a storm, and the looks of many blocks at once.
        # (Not `_top`: that can be the upper block of two, as of a waystone.)
        base = re.sub("_(bottom|front|back|side)$", "", name)
        if kind == "blocks" and base != name and f"textures/blocks/{plugin}/{base}.png" in names:
            continue  # A face of a block.
        front = f"textures/blocks/{plugin}/{name}_front.png"
        path = front if kind == "blocks" and front in names else n
        w, h = size(z.read(path)[:32], path)
        if kind == "items" or f"{plugin}:{name}" not in out:
            out[f"{plugin}:{name}"] = path[9:-4] + ("" if w == h else "|")
    return out


def shared(lines):
    """The same for all plugins' screens (shared/panels), but only what their names do not say: the
    first line has the plugins that are known, and an item without a line is `items/<its name>`."""
    pairs = [l.split(" ") for l in lines]
    known = sorted({k.split(":")[0] for k, _ in pairs} - {"minecraft"})
    told = lambda k: "items/" + k.removeprefix("minecraft:").replace(":", "/")
    with open(SHARED, "w") as f:
        f.write("\n".join([" ".join(known), *(f"{k.removeprefix('minecraft:')} {p}" for k, p in pairs if p != told(k))]) + "\n")


def main():
    flint, vanilla, pack = sys.argv[1:4]
    v = Vanilla(vanilla)
    names = registry(open(os.path.join(flint, "assets/bedrock_item_registry.bin"), "rb").read())
    lines, bad = [], []
    for row in re.finditer(r'ItemInfo \{ name: "([^"]+)", class: "[^"]*".*? block: (\w+),.*', open(os.path.join(flint, "src/data/items_gen.rs")).read()):
        java, block = row[1], row[2] != "NONE"
        if java == "air":
            continue
        number = int(re.search(r"bedrock_id: (-?\d+)", row[0])[1])
        tried = list(v.of(java, names.get(number, java), block))
        good = next((p + v.shape(p) for p in tried if v.shape(p) is not None), None)
        if good:
            lines.append(f"minecraft:{java} {good[9:]}")
        else:
            bad.append(f"{java} ({names.get(number)}): {[p for p in tried if v.file(p)]}")
    lines += [f"{k} {p}" for k, p in plugins(pack).items()]
    for b in bad:
        print("no picture:", b)
    print(len(lines), "pictures; the longest path has", max(len(l.split()[1]) for l in lines), "letters")
    assert not any(c.isupper() for l in lines for c in l), "capitals fill up a path (tools/gen_panel_screen.py)"
    if not bad:
        with open(OUT, "w") as f:
            f.write("\n".join(lines) + "\n")
        shared(lines)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
