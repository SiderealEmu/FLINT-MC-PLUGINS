#!/usr/bin/env python3
"""Generates create/src/data.rs: Create's recipes and the vanilla cooking recipes the
fan needs, as Rust tables.

Create's recipes are read straight from its source (MIT-licensed data), so the port
processes exactly what Create does. Vanilla's cooking recipes and item tags come from
the official Minecraft server jar, so tags like #minecraft:planks expand to the same
items the game uses.

    python3 tools/gen_data.py <create checkout> <vanilla data dir> create/src/data.rs

<create checkout> is a clone of Creators-of-Create/Create (branch mc1.21.1/dev).
<vanilla data dir> holds data/minecraft/{recipe,tags} unpacked from the server jar of
the Minecraft version Flint supports.

A recipe is kept only when the port has every item it needs: Create items this port
does not add yet are left out (their recipes come back as the port grows: add the item
to SUPPORTED). Optional by-products the port lacks are dropped from a kept recipe.
"""

import json
import os
import sys

# Create items this port adds. Keep in step with create/src/content.rs.
SUPPORTED = {
    "andesite_alloy", "andesite_alloy_block", "andesite_casing", "iron_sheet", "golden_sheet",
    "copper_sheet", "wheat_flour", "dough", "propeller", "wrench", "goggles", "shaft",
    "cogwheel", "large_cogwheel", "andesite_encased_shaft", "gearbox", "vertical_gearbox",
    "clutch", "gearshift", "encased_fan", "hand_crank", "water_wheel", "millstone",
    "mechanical_press", "mechanical_drill", "mechanical_saw", "speedometer", "stressometer",
    "creative_motor",
}

# Items Create names that the port gives another id.
RENAMED = {"create:vertical_gearbox": "create:gearbox"}

# NeoForge's common tags ("c:"), as the vanilla item or tag that stands for them in a
# game without other mods.
COMMON = {
    "c:ingots/iron": "minecraft:iron_ingot",
    "c:ingots/gold": "minecraft:gold_ingot",
    "c:ingots/copper": "minecraft:copper_ingot",
    "c:nuggets/iron": "minecraft:iron_nugget",
    "c:nuggets/gold": "minecraft:gold_nugget",
    "c:plates/iron": "create:iron_sheet",
    "c:plates/gold": "create:golden_sheet",
    "c:plates/copper": "create:copper_sheet",
    "c:storage_blocks/iron": "minecraft:iron_block",
    "c:stones": "minecraft:stone",
    "c:glass_blocks": "minecraft:glass",
    "c:strings": "minecraft:string",
    "c:rods/wooden": "minecraft:stick",
    "c:dusts/redstone": "minecraft:redstone",
    "c:raw_materials/iron": "minecraft:raw_iron",
    "c:raw_materials/gold": "minecraft:raw_gold",
    "c:raw_materials/copper": "minecraft:raw_copper",
    "c:obsidians": "minecraft:obsidian",
    "c:crops/wheat": "minecraft:wheat",
    "c:flours/wheat": "create:wheat_flour",
    "c:sands": "#minecraft:sand",
    "c:gravels": "minecraft:gravel",
    "c:netherracks": "minecraft:netherrack",
    "c:cobblestones": "#minecraft:stone_crafting_materials",
    "c:stripped_logs": "#flint:stripped_logs",
    "c:stripped_woods": "#flint:stripped_woods",
}


class Tags:
    def __init__(self, root):
        self.root = os.path.join(root, "data", "minecraft", "tags", "item")
        self.cache = {}

    def items(self, tag):
        """Every item in a vanilla item tag (`minecraft:planks`), nested tags followed."""
        if tag in self.cache:
            return self.cache[tag]
        if tag == "flint:stripped_logs":
            out = [i for i in self.items("minecraft:logs") if "stripped" in i and not i.endswith(("_wood", "_hyphae"))]
            self.cache[tag] = out
            return out
        if tag == "flint:stripped_woods":
            out = [i for i in self.items("minecraft:logs") if "stripped" in i and i.endswith(("_wood", "_hyphae"))]
            self.cache[tag] = out
            return out
        ns, path = tag.split(":", 1)
        if ns != "minecraft":
            raise KeyError(tag)
        with open(os.path.join(self.root, path + ".json")) as f:
            data = json.load(f)
        out = []
        for v in data["values"]:
            v = v["id"] if isinstance(v, dict) else v
            out += self.items(v[1:]) if v.startswith("#") else [v]
        self.cache[tag] = sorted(set(out))
        return self.cache[tag]


def known(item):
    ns, path = item.split(":", 1)
    return ns == "minecraft" or (ns == "create" and path in SUPPORTED)


def resolve_one(ing):
    """A Create ingredient as an item id or "#tag" (vanilla), or None when unknown."""
    if "item" in ing:
        item = RENAMED.get(ing["item"], ing["item"])
        return item if known(item) else None
    tag = ing.get("tag")
    if tag is None:
        return None
    if tag in COMMON:
        return COMMON[tag]
    if tag.startswith("minecraft:"):
        return "#" + tag
    return None


def expand(ing, tags):
    """A Create ingredient as the list of item ids it accepts."""
    if isinstance(ing, list):
        out = []
        for i in ing:
            out += expand(i, tags) or []
        return out or None
    if isinstance(ing, str):
        ing = {"tag": ing[1:]} if ing.startswith("#") else {"item": ing}
    r = resolve_one(ing)
    if r is None:
        return None
    if r.startswith("#"):
        return tags.items(r[1:])
    return [r]


def rust_str(s):
    return json.dumps(s)


def processing(create, kind, tags, skipped):
    folder = os.path.join(create, "src/generated/resources/data/create/recipe", kind)
    out = []
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        if os.path.isdir(path) or not name.endswith(".json"):
            continue  # compat/ folders are for other mods
        with open(path) as f:
            r = json.load(f)
        if "neoforge:conditions" in r or len(r["ingredients"]) != 1:
            skipped.append(f"{kind}/{name}")
            continue
        inputs = expand(r["ingredients"][0], tags)
        results = []
        for res in r["results"]:
            item = RENAMED.get(res["id"], res["id"])
            chance = res.get("chance", 1.0)
            if not known(item):
                if chance >= 1.0:
                    results = None
                    break
                continue
            results.append((item, res.get("count", 1), chance))
        if not inputs or not results:
            skipped.append(f"{kind}/{name}")
            continue
        out.append((name[:-5], inputs, r.get("processing_time", 0), results))
    return out


def crafting(create, skipped):
    root = os.path.join(create, "src/generated/resources/data/create/recipe/crafting")
    out = []
    for dirpath, _, files in os.walk(root):
        for name in sorted(files):
            with open(os.path.join(dirpath, name)) as f:
                r = json.load(f)
            res = r.get("result", {})
            item = RENAMED.get(res.get("id", ""), res.get("id", ""))
            if not item.startswith("create:") or not known(item) or "neoforge:conditions" in r:
                continue
            count = res.get("count", 1)
            rel = os.path.relpath(os.path.join(dirpath, name), root)[:-5].replace("/", "_")
            if r["type"] == "minecraft:crafting_shaped":
                keys = {}
                for k, ing in r["key"].items():
                    v = resolve_one(ing if isinstance(ing, dict) else ing[0])
                    if v is None:
                        keys = None
                        break
                    keys[k] = v
                if keys is None:
                    skipped.append(f"crafting/{rel}")
                    continue
                out.append(("shaped", rel, r["pattern"], keys, item, count))
            elif r["type"] == "minecraft:crafting_shapeless":
                ings = [resolve_one(i if isinstance(i, dict) else i[0]) for i in r["ingredients"]]
                if ings == [item]:
                    continue  # a conversion between two items the port makes one
                if None in ings:
                    skipped.append(f"crafting/{rel}")
                    continue
                out.append(("shapeless", rel, ings, None, item, count))
    out.sort(key=lambda x: x[1])
    return out


def item_application(create, skipped, tags):
    folder = os.path.join(create, "src/generated/resources/data/create/recipe/item_application")
    out = []
    for name in sorted(os.listdir(folder)):
        with open(os.path.join(folder, name)) as f:
            r = json.load(f)
        target = expand(r["ingredients"][0], tags)
        held = expand(r["ingredients"][1], tags)
        item = r["results"][0]["id"]
        if not target or not held or not known(item):
            skipped.append(f"item_application/{name}")
            continue
        out.append((target, held, item))
    return out


def cooking(vanilla, kind, tags):
    folder = os.path.join(vanilla, "data", "minecraft", "recipe")
    out = {}
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name)) as f:
            r = json.load(f)
        if r.get("type") != "minecraft:" + kind:
            continue
        for item in expand(r["ingredient"], tags) or []:
            out.setdefault(item, (r["result"]["id"], r["result"].get("count", 1)))
    return sorted(out.items())


def stonecutting(vanilla, tags):
    folder = os.path.join(vanilla, "data", "minecraft", "recipe")
    out = []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name)) as f:
            r = json.load(f)
        if r.get("type") != "minecraft:stonecutting":
            continue
        for item in expand(r["ingredient"], tags) or []:
            out.append((item, r["result"]["id"], r["result"].get("count", 1)))
    return sorted(set(out))


def main():
    create, vanilla, target = sys.argv[1:4]
    tags = Tags(vanilla)
    skipped = []
    lines = [
        "//! Generated by tools/gen_data.py from Create's recipes and vanilla's cooking",
        "//! recipes. Do not edit by hand: change the script and run it again.",
        "",
        "use crate::recipes::{Craft, Out, Proc};",
        "",
    ]

    for kind, const in [("milling", "MILLING"), ("pressing", "PRESSING"), ("splashing", "SPLASHING"), ("haunting", "HAUNTING"), ("cutting", "CUTTING")]:
        rows = processing(create, kind, tags, skipped)
        lines.append(f"pub static {const}: &[Proc] = &[")
        for name, inputs, time, results in rows:
            ins = ", ".join(rust_str(i) for i in inputs)
            outs = ", ".join(f"Out {{ item: {rust_str(i)}, count: {c}, chance: {float(ch)!r} }}" for i, c, ch in results)
            lines.append(f"    Proc {{ name: {rust_str(name)}, inputs: &[{ins}], time: {time}, results: &[{outs}] }},")
        lines.append("];")
        lines.append("")

    for kind, const in [("smelting", "SMELTING"), ("blasting", "BLASTING"), ("smoking", "SMOKING")]:
        rows = cooking(vanilla, kind, tags)
        lines.append(f"/// Vanilla {kind} recipes: input item, result item, result count.")
        lines.append(f"pub static {const}: &[(&str, &str, u8)] = &[")
        for item, (result, count) in rows:
            lines.append(f"    ({rust_str(item)}, {rust_str(result)}, {count}),")
        lines.append("];")
        lines.append("")

    lines.append("/// Vanilla stonecutter recipes (the saw uses them): input item, result item, count.")
    lines.append("pub static STONECUTTING: &[(&str, &str, u8)] = &[")
    for item, result, count in stonecutting(vanilla, tags):
        lines.append(f"    ({rust_str(item)}, {rust_str(result)}, {count}),")
    lines.append("];")
    lines.append("")

    lines.append("/// Create's crafting-table recipes for the items this port has.")
    lines.append("pub static CRAFTING: &[Craft] = &[")
    for kind, name, a, keys, item, count in crafting(create, skipped):
        if kind == "shaped":
            pat = ", ".join(rust_str(p) for p in a)
            ks = ", ".join(f"({rust_str(k)}, {rust_str(v)})" for k, v in sorted(keys.items()))
            lines.append(f"    Craft::Shaped {{ name: {rust_str(name)}, pattern: &[{pat}], keys: &[{ks}], result: {rust_str(item)}, count: {count} }},")
        else:
            ings = ", ".join(rust_str(i) for i in a)
            lines.append(f"    Craft::Shapeless {{ name: {rust_str(name)}, ingredients: &[{ings}], result: {rust_str(item)}, count: {count} }},")
    lines.append("];")
    lines.append("")

    lines.append("/// Item application (using an item on a block in the world): the blocks it works")
    lines.append("/// on, the items that do it, and the block it becomes.")
    lines.append("pub static ITEM_APPLICATION: &[(&[&str], &[&str], &str)] = &[")
    for blocks, held, item in item_application(create, skipped, tags):
        t = ", ".join(rust_str(i) for i in blocks)
        h = ", ".join(rust_str(i) for i in held)
        lines.append(f"    (&[{t}], &[{h}], {rust_str(item)}),")
    lines.append("];")
    lines.append("")

    with open(target, "w") as f:
        f.write("\n".join(lines))
    print(f"wrote {target}; left out {len(skipped)} recipes that need items the port lacks")
    for s in skipped:
        print("  skipped", s)


if __name__ == "__main__":
    main()
