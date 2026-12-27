#!/usr/bin/env python3
"""Generates plugins/create/src/data.rs: Create's recipes and the vanilla cooking recipes the
fan needs, as Rust tables.

Create's recipes are read straight from its source (MIT-licensed data), so the port
processes exactly what Create does. Vanilla's cooking recipes and item tags come from
the official Minecraft server jar, so tags like #minecraft:planks expand to the same
items the game uses.

    python3 tools/gen_data.py <create checkout> <vanilla data dir> plugins/create/src/data.rs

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

# Create items this port adds. Keep in step with plugins/create/src/content.rs.
SUPPORTED = {
    "schedule", "crafting_blueprint", "cardboard_sword", "bound_cardboard_block", "rose_quartz_block", "rose_quartz_tiles", "small_rose_quartz_tiles", "minecart_coupling", "minecart_contraption", "cardboard_helmet", "cardboard_chestplate", "cardboard_leggings", "cardboard_boots",
    "andesite_alloy", "andesite_alloy_block", "andesite_casing", "iron_sheet", "golden_sheet",
    "copper_sheet", "wheat_flour", "dough", "propeller", "wrench", "goggles", "shaft",
    "cogwheel", "large_cogwheel", "andesite_encased_shaft", "gearbox", "vertical_gearbox",
    "clutch", "gearshift", "encased_fan", "hand_crank", "water_wheel", "large_water_wheel", "flywheel", "cuckoo_clock", "mysterious_cuckoo_clock", "peculiar_bell", "haunted_bell", "desk_bell", "placard", "item_hatch", "tree_fertilizer", "vertical_gearbox", "transmitter", "pulp", "cardboard", "cardboard_block", "packager", "package_filter", "stock_link", "stock_ticker", "redstone_requester", "chain_conveyor", "package_frogport", "nozzle", "portable_storage_interface", "portable_fluid_interface", "attribute_filter", "mechanical_roller", "pulse_repeater", "pulse_extender", "pulse_timer", "powered_latch", "powered_toggle_latch", "rose_quartz_lamp", "contraption_controls", "repackager", "factory_gauge", "andesite_table_cloth", "brass_table_cloth", "copper_table_cloth", "white_table_cloth", "orange_table_cloth", "magenta_table_cloth", "light_blue_table_cloth", "yellow_table_cloth", "lime_table_cloth", "pink_table_cloth", "gray_table_cloth", "light_gray_table_cloth", "cyan_table_cloth", "purple_table_cloth", "blue_table_cloth", "brown_table_cloth", "green_table_cloth", "red_table_cloth", "black_table_cloth", "white_postbox", "orange_postbox", "magenta_postbox", "light_blue_postbox", "yellow_postbox", "lime_postbox", "pink_postbox", "gray_postbox", "light_gray_postbox", "cyan_postbox", "purple_postbox", "blue_postbox", "brown_postbox", "green_postbox", "red_postbox", "black_postbox", "millstone",
    "mechanical_press", "mechanical_drill", "mechanical_saw", "speedometer", "stressometer",
    "creative_motor",
    # Processing (phase 3).
    "crushing_wheel", "crushed_raw_iron", "crushed_raw_gold", "crushed_raw_copper", "crushed_raw_zinc",
    "raw_zinc", "raw_zinc_block", "zinc_ingot", "zinc_nugget", "zinc_block", "zinc_ore", "deepslate_zinc_ore",
    "copper_nugget", "experience_nugget", "experience_block", "brass_ingot", "brass_nugget", "brass_sheet",
    "brass_block", "cinder_flour", "powdered_obsidian", "asurine", "crimsite", "limestone", "ochrum",
    "scorchia", "scoria", "veridium", "mechanical_mixer", "basin", "blaze_burner", "empty_blaze_burner",
    "blaze_cake_base", "blaze_cake", "creative_blaze_cake", "creative_crate", "creative_fluid_tank", "lectern_controller", "copper_valve_handle", *[f"{c}_valve_handle" for c in ("white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black")], "lit_blaze_burner", "whisk",
    # The deployer and depot.
    "deployer", "depot", "brass_hand", "electron_tube", "rose_quartz", "polished_rose_quartz",
    "sand_paper", "red_sand_paper",
    # Logistics.
    "chute", "smart_chute", "brass_encased_shaft", "andesite_encased_cogwheel", "brass_encased_cogwheel",
    "andesite_encased_large_cogwheel", "brass_encased_large_cogwheel", "encased_chain_drive", "adjustable_chain_gearshift", "andesite_funnel", "brass_funnel", "weighted_ejector", "belt_connector", "item_vault",
    # The mechanical arm.
    "mechanical_arm", "brass_casing", "precision_mechanism",
    # Sequenced assembly.
    "incomplete_precision_mechanism", "unprocessed_obsidian_sheet", "sturdy_sheet",
    # The mechanical crafter.
    "mechanical_crafter", "crafter_slot_cover",
    # Redstone.
    "redstone_link", "analog_lever", "stockpile_switch", "content_observer", "steam_whistle", "nixie_tube",
    # Contraptions.
    "mechanical_piston", "sticky_mechanical_piston", "piston_extension_pole", "linear_chassis",
    "secondary_linear_chassis", "radial_chassis", "super_glue", "mechanical_bearing", "windmill_bearing",
    "sail_frame", "white_sail", "rope_pulley", "gantry_shaft", "gantry_carriage",
    "mechanical_harvester", "mechanical_plough", "clockwork_bearing", "elevator_pulley", "redstone_contact", "elevator_contact", "cart_assembler", "display_link", "display_board", "track_station", "controls", "railway_casing", "andesite_door", "brass_door", "copper_door", "train_door", "framed_glass_door", "framed_glass", "train_trapdoor", "framed_glass_trapdoor", "track_signal", "track_observer", "sticker", "potato_cannon", "wand_of_symmetry", "copper_backtank", "copper_diving_helmet", "copper_diving_boots", "netherite_backtank", "netherite_diving_helmet", "netherite_diving_boots", "linked_controller", "filter", "extendo_grip", "clipboard", "empty_schematic", "schematic_and_quill", "schematic_table", "schematicannon",
    *[f"{c}_seat" for c in ("white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black")],
    *[f"{c}_toolbox" for c in ("white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black")],
    "andesite_tunnel", "brass_tunnel",
    # Fluids.
    "track", "incomplete_track", "metal_girder", "metal_girder_encased_shaft", "industrial_iron_block", "weathered_iron_block", "industrial_iron_window", "weathered_iron_window",
    "fluid_pipe", "mechanical_pump", "fluid_tank", "spout", "item_drain", "copper_casing",
    "fluid_valve", "smart_fluid_pipe", "hose_pulley", "steam_engine",
    "rotation_speed_controller", "sequenced_gearshift", "turntable",
    "honey", "milk", "chocolate", "builders_tea", "honeyed_apple", "sweet_roll", "chocolate_glazed_berries",
    "bar_of_chocolate", "glowstone_dust",
}

# Items Create names that the port gives another id.
RENAMED = {}

# NeoForge's common tags ("c:"), as the vanilla item or tag that stands for them in a
# game without other mods.
COMMON = {
    "c:slimeballs": "minecraft:slime_ball",
    "c:dyes/white": "minecraft:white_dye",
    "c:dyes/orange": "minecraft:orange_dye",
    "c:dyes/magenta": "minecraft:magenta_dye",
    "c:dyes/light_blue": "minecraft:light_blue_dye",
    "c:dyes/yellow": "minecraft:yellow_dye",
    "c:dyes/lime": "minecraft:lime_dye",
    "c:dyes/pink": "minecraft:pink_dye",
    "c:dyes/gray": "minecraft:gray_dye",
    "c:dyes/light_gray": "minecraft:light_gray_dye",
    "c:dyes/cyan": "minecraft:cyan_dye",
    "c:dyes/purple": "minecraft:purple_dye",
    "c:dyes/blue": "minecraft:blue_dye",
    "c:dyes/brown": "minecraft:brown_dye",
    "c:dyes/green": "minecraft:green_dye",
    "c:dyes/red": "minecraft:red_dye",
    "c:dyes/black": "minecraft:black_dye",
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
    "c:barrels/wooden": "minecraft:barrel",
    "c:dusts/redstone": "minecraft:redstone",
    "c:raw_materials/iron": "minecraft:raw_iron",
    "c:raw_materials/gold": "minecraft:raw_gold",
    "c:raw_materials/copper": "minecraft:raw_copper",
    "c:obsidians": "minecraft:obsidian",
    "c:dusts/obsidian": "create:powdered_obsidian",
    "c:player_workstations/crafting_tables": "minecraft:crafting_table",
    "c:sands/colorless": "minecraft:sand",
    "c:crops/wheat": "minecraft:wheat",
    "c:ingots/zinc": "create:zinc_ingot",
    "c:ingots/brass": "create:brass_ingot",
    "c:nuggets/zinc": "create:zinc_nugget",
    "c:nuggets/brass": "create:brass_nugget",
    "c:nuggets/copper": "create:copper_nugget",
    "c:plates/brass": "create:brass_sheet",
    "c:plates/obsidian": "create:sturdy_sheet",
    "c:raw_materials/zinc": "create:raw_zinc",
    "c:storage_blocks/zinc": "create:zinc_block",
    "c:storage_blocks/brass": "create:brass_block",
    "c:storage_blocks/raw_zinc": "create:raw_zinc_block",
    "c:storage_blocks/raw_iron": "minecraft:raw_iron_block",
    "c:storage_blocks/raw_gold": "minecraft:raw_gold_block",
    "c:storage_blocks/raw_copper": "minecraft:raw_copper_block",
    "c:ores/zinc": "create:zinc_ore",
    "c:ores/iron": "#minecraft:iron_ores",
    "c:ores/gold": "#minecraft:gold_ores",
    "c:ores/copper": "#minecraft:copper_ores",
    "c:ores/coal": "#minecraft:coal_ores",
    "c:ores/diamond": "#minecraft:diamond_ores",
    "c:ores/emerald": "#minecraft:emerald_ores",
    "c:ores/lapis": "#minecraft:lapis_ores",
    "c:ores/redstone": "#minecraft:redstone_ores",
    "c:ores/quartz": "minecraft:nether_quartz_ore",
    "c:eggs": "#minecraft:eggs",
    "c:dusts/glowstone": "minecraft:glowstone_dust",
    "c:gems/quartz": "minecraft:quartz",
    "c:gems/diamond": "minecraft:diamond",
    "c:gems/emerald": "minecraft:emerald",
    "c:gems/lapis": "minecraft:lapis_lazuli",
    "c:gems/amethyst": "minecraft:amethyst_shard",
    "c:dyes": "#minecraft:dyes",
    "c:leathers": "minecraft:leather",
    "c:slime_balls": "minecraft:slime_ball",
    "c:bones": "minecraft:bone",
    "c:feathers": "minecraft:feather",
    "c:gunpowders": "minecraft:gunpowder",
    "c:ender_pearls": "minecraft:ender_pearl",
    "c:chests/wooden": "minecraft:chest",
    "c:storage_blocks/copper": "minecraft:copper_block",
    "c:storage_blocks/gold": "minecraft:gold_block",
    "c:flours/wheat": "create:wheat_flour",
    "c:sands": "#minecraft:sand",
    "c:gravels": "minecraft:gravel",
    "c:netherracks": "minecraft:netherrack",
    "c:cobblestones": "#minecraft:stone_crafting_materials",
    "c:stripped_logs": "#flint:stripped_logs",
    "c:stripped_woods": "#flint:stripped_woods",
    # Create's own tag of what pulps (bamboo, sugar cane and saplings): saplings stand for it.
    "create:pulpifiable": "#minecraft:saplings",
    # The slabs train track is laid on (`AllItemTags.SLEEPERS`).
    "create:sleepers": "#flint:sleepers",
    "create:valve_handles": "#flint:valve_handles",
    "c:sands/red": "minecraft:red_sand",
    # Create's stone types, each the stone itself (its palette cuts are not blocks here).
    **{f"create:stone_types/{s}": f"create:{s}" for s in ("asurine", "crimsite", "ochrum", "veridium", "limestone", "scorchia", "scoria")},
    "create:stone_types/diorite": "minecraft:diorite",
    "create:stone_types/tuff": "minecraft:tuff",
}


DYES = ("white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black")


class Tags:
    def __init__(self, root, kind="item"):
        self.root = os.path.join(root, "data", "minecraft", "tags", kind)
        self.cache = {}

    def items(self, tag):
        """Every item in a vanilla item tag (`minecraft:planks`), nested tags followed."""
        if tag in self.cache:
            return self.cache[tag]
        if tag == "flint:stripped_logs":
            out = [i for i in self.items("minecraft:logs") if "stripped" in i and not i.endswith(("_wood", "_hyphae"))]
            self.cache[tag] = out
            return out
        if tag == "flint:valve_handles":
            self.cache[tag] = ["create:copper_valve_handle"] + [f"create:{c}_valve_handle" for c in DYES]
            return self.cache[tag]
        if tag == "flint:sleepers":
            self.cache[tag] = ["minecraft:stone_slab", "minecraft:smooth_stone_slab", "minecraft:andesite_slab"]
            return self.cache[tag]
        if tag == "flint:stripped_woods":
            out = [i for i in self.items("minecraft:logs") if "stripped" in i and i.endswith(("_wood", "_hyphae"))]
            self.cache[tag] = out
            return out
        ns, path = tag.split(":", 1)
        if ns != "minecraft":
            raise KeyError(tag)
        file = os.path.join(self.root, path + ".json")
        if not os.path.exists(file):
            self.cache[tag] = []
            return []
        with open(file) as f:
            data = json.load(f)
        out = []
        for v in data["values"]:
            v = v["id"] if isinstance(v, dict) else v
            out += self.items(v[1:]) if v.startswith("#") else [v]
        self.cache[tag] = sorted(set(out))
        return self.cache[tag]


def needs_mods(r):
    """Whether a recipe only loads with another mod present (`mod_loaded`, not negated)."""
    def holds(c):
        t = c.get("type")
        if t == "neoforge:mod_loaded":
            return False
        if t == "neoforge:not":
            return not holds(c["value"])
        if t == "neoforge:and":
            return all(holds(v) for v in c["values"])
        if t == "neoforge:or":
            return any(holds(v) for v in c["values"])
        return False
    return not all(holds(c) for c in r.get("neoforge:conditions", []))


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
        if needs_mods(r) or len(r["ingredients"]) != 1:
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


FLUID_TAGS = {"c:milk": "create:milk", "c:honey": "create:honey", "c:chocolate": "create:chocolate"}


def basin(create, kind, tags, skipped):
    """Mixing and compacting: several ingredients (items with counts, and fluids in
    millibuckets), a heat need, and item or fluid results."""
    folder = os.path.join(create, "src/generated/resources/data/create/recipe", kind)
    out = []
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        if os.path.isdir(path) or not name.endswith(".json"):
            continue
        with open(path) as f:
            r = json.load(f)
        if needs_mods(r):
            skipped.append(f"{kind}/{name}")
            continue
        items, fluids, ok = [], [], True
        for ing in r["ingredients"]:
            t = ing.get("type", "")
            if t == "neoforge:single":
                fluids.append((ing["fluid"], ing["amount"]))
                continue
            if t == "neoforge:block_tag":
                # The blocks' items: the basin holds the block as an item.
                bt = Tags("/", "block")
                bt.root = os.path.join(os.path.dirname(tags.root), "block")
                blocks = bt.items({"minecraft:convertable_to_mud": "minecraft:convertible_to_mud"}.get(ing["tag"], ing["tag"]))
                if not blocks:
                    ok = False
                    break
                ing = [{"item": b} for b in blocks]
                t = ""
            if t == "neoforge:tag":
                fl = FLUID_TAGS.get(ing["tag"])
                if fl is None:
                    ok = False
                    break
                fluids.append((fl, ing["amount"]))
                continue
            accepted = expand(ing, tags)
            if not accepted:
                ok = False
                break
            # The same ingredient listed again is one more of it.
            for i, (acc, n) in enumerate(items):
                if acc == accepted:
                    items[i] = (acc, n + 1)
                    break
            else:
                items.append((accepted, 1))
        results, fluid_results = [], []
        for res in r["results"] if ok else []:
            item = RENAMED.get(res["id"], res["id"])
            if "amount" in res:
                fluid_results.append((item, res["amount"]))
                continue
            if not known(item):
                ok = False
                break
            results.append((item, res.get("count", 1), res.get("chance", 1.0)))
        if not ok:
            skipped.append(f"{kind}/{name}")
            continue
        out.append((name[:-5], items, fluids, r.get("heat_requirement", "none"), results, fluid_results))
    return out


def create_cooking(create, kind):
    """Create's own furnace and blast furnace recipes (crushed ores into ingots, ...)."""
    folder = os.path.join(create, "src/generated/resources/data/create/recipe", kind)
    out = []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name)) as f:
            r = json.load(f)
        if needs_mods(r):
            continue
        ing = r["ingredient"].get("item")
        res = r["result"]["id"]
        if not ing or not known(ing) or not known(res):
            continue
        out.append((name[:-5], ing, res, r["result"].get("count", 1), r.get("cookingtime", 200), r.get("experience", 0.0)))
    return out


def vanilla_crafting(vanilla, tags):
    """Crafting recipes the basin machines also make (`MechanicalPressBlockEntity.canCompress`
    and the mixer's `allowShapelessInMixer`): shaped ones that fill a 2x2 or 3x3 grid with
    one ingredient (compacting), and shapeless ones of two or more ingredients (mixing)."""
    folder = os.path.join(vanilla, "data", "minecraft", "recipe")
    packing, shapeless = [], []
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name)) as f:
            r = json.load(f)
        t = r.get("type")
        res = r.get("result", {})
        if t == "minecraft:crafting_shaped":
            pat = r["pattern"]
            n = len(pat)
            if n not in (2, 3) or any(len(row) != n for row in pat):
                continue
            cells = set("".join(pat))
            if len(cells) != 1 or " " in cells:
                continue
            ing = r["key"][cells.pop()]
            items = expand(ing if not isinstance(ing, str) else ing, tags)
            if items:
                packing.append((name[:-5], [(items, n * n)], res["id"], res.get("count", 1)))
        elif t == "minecraft:crafting_shapeless":
            ings = r["ingredients"]
            if len(ings) < 2:
                continue
            groups = []
            for ing in ings:
                items = expand(ing, tags)
                if not items:
                    groups = None
                    break
                for i, (acc, c) in enumerate(groups):
                    if acc == items:
                        groups[i] = (acc, c + 1)
                        break
                else:
                    groups.append((items, 1))
            if groups:
                shapeless.append((name[:-5], groups, res["id"], res.get("count", 1)))
    return packing, shapeless


def crafting(create, skipped):
    root = os.path.join(create, "src/generated/resources/data/create/recipe/crafting")
    out = []
    for dirpath, _, files in os.walk(root):
        for name in sorted(files):
            with open(os.path.join(dirpath, name)) as f:
                r = json.load(f)
            res = r.get("result", {})
            item = RENAMED.get(res.get("id", ""), res.get("id", ""))
            if not item.startswith("create:") or not known(item) or needs_mods(r):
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


def deploying(create, skipped, tags):
    """Deploying recipes, and item application recipes, which deployers also do: name,
    the items it works on, the items held, results, and whether the held item is kept."""
    out = []
    for kind in ["deploying", "item_application"]:
        folder = os.path.join(create, "src/generated/resources/data/create/recipe", kind)
        for name in sorted(os.listdir(folder)):
            path = os.path.join(folder, name)
            if os.path.isdir(path) or not name.endswith(".json"):
                continue
            with open(path) as f:
                r = json.load(f)
            if needs_mods(r):
                skipped.append(f"{kind}/{name}")
                continue
            target = expand(r["ingredients"][0], tags)
            held = expand(r["ingredients"][1], tags)
            results = []
            for res in r["results"]:
                item = RENAMED.get(res["id"], res["id"])
                if not known(item):
                    results = None
                    break
                results.append((item, res.get("count", 1), res.get("chance", 1.0)))
            if not target or not held or not results:
                skipped.append(f"{kind}/{name}")
                continue
            out.append((name[:-5], target, held, results, bool(r.get("keep_held_item", False))))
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


def sequenced(create, tags, skipped):
    """Sequenced assembly: the item it starts from, the transitional item, the steps (each
    a deploying, pressing, filling or cutting recipe), the loops and the weighted results."""
    folder = os.path.join(create, "src/generated/resources/data/create/recipe/sequenced_assembly")
    out = []
    for name in sorted(os.listdir(folder)):
        with open(os.path.join(folder, name)) as f:
            r = json.load(f)
        inputs = expand(r["ingredient"], tags)
        trans = r["transitional_item"]["id"]
        steps, ok = [], bool(inputs) and known(trans)
        for st in r["sequence"] if ok else []:
            t = st["type"].split(":")[1]
            extra = st["ingredients"][1:]
            if t == "deploying":
                held = expand(extra[0], tags)
                if not held:
                    ok = False
                    break
                steps.append(f"AsmStep::Deploy(&[{', '.join(rust_str(i) for i in held)}])")
            elif t == "pressing":
                steps.append("AsmStep::Press")
            elif t == "cutting":
                steps.append("AsmStep::Cut")
            elif t == "filling":
                fl = extra[0]
                fluid = fl.get("fluid") or FLUID_TAGS.get(fl.get("tag"))
                if fluid is None:
                    ok = False
                    break
                steps.append(f"AsmStep::Fill({rust_str(fluid)}, {fl['amount']})")
            else:
                ok = False
                break
        results = []
        for res in r["results"] if ok else []:
            item = RENAMED.get(res["id"], res["id"])
            if known(item):
                results.append((item, res.get("chance", 1.0)))
            elif not results:
                ok = False
                break
        if not ok or not results:
            skipped.append(f"sequenced_assembly/{name}")
            continue
        out.append((name[:-5], inputs, trans, r.get("loops", 1), steps, results))
    return out


def trim(pattern):
    """`ShapedRecipePattern.shrink`: the pattern without empty rows and columns round it."""
    rows = [r for r in pattern]
    while rows and not rows[0].strip():
        rows.pop(0)
    while rows and not rows[-1].strip():
        rows.pop()
    if not rows:
        return rows
    w = max(len(r) for r in rows)
    rows = [r.ljust(w) for r in rows]
    left = min(len(r) - len(r.lstrip()) for r in rows if r.strip())
    right = max(len(r.rstrip()) for r in rows)
    return [r[left:right] for r in rows]


def grid_recipes(create, vanilla, tags, skipped):
    """Every crafting recipe the mechanical crafter makes: vanilla's and Create's crafting
    table recipes (`allowRegularCraftingInCrafter`), then Create's mechanical crafting.
    Each is ("shaped", name, rows of ingredient lists or None, mirrored ok, result, count)
    or ("shapeless", name, ingredient lists, result, count)."""
    sources = []
    folder = os.path.join(vanilla, "data", "minecraft", "recipe")
    for name in sorted(os.listdir(folder)):
        if name.endswith(".json"):
            sources.append((name[:-5], os.path.join(folder, name)))
    root = os.path.join(create, "src/generated/resources/data/create/recipe/crafting")
    for dirpath, _, files in sorted(os.walk(root)):
        for name in sorted(files):
            rel = os.path.relpath(os.path.join(dirpath, name), root)[:-5].replace("/", "_")
            sources.append(("create_" + rel, os.path.join(dirpath, name)))
    mech = os.path.join(create, "src/generated/resources/data/create/recipe/mechanical_crafting")
    for name in sorted(os.listdir(mech)):
        sources.append(("mechanical_" + name[:-5], os.path.join(mech, name)))
    out = []
    for name, path in sources:
        with open(path) as f:
            r = json.load(f)
        t = r.get("type")
        if needs_mods(r) or t not in ("minecraft:crafting_shaped", "minecraft:crafting_shapeless", "create:mechanical_crafting"):
            continue
        res = r.get("result", {})
        item = RENAMED.get(res.get("id", ""), res.get("id", ""))
        if not item or not known(item):
            continue
        count = res.get("count", 1)
        if t == "minecraft:crafting_shapeless":
            ings = [expand(i, tags) for i in r["ingredients"]]
            if not ings or any(not i for i in ings):
                skipped.append(f"grid/{name}")
                continue
            out.append(("shapeless", name, ings, item, count))
            continue
        keys, ok = {}, True
        for k, ing in r["key"].items():
            keys[k] = expand(ing, tags)
            if not keys[k]:
                ok = False
        if not ok:
            skipped.append(f"grid/{name}")
            continue
        rows = [[keys[ch] if ch != " " else None for ch in row] for row in trim(r["pattern"])]
        mirrored = r.get("accept_mirrored", True) if t == "create:mechanical_crafting" else True
        out.append(("shaped", name, rows, mirrored, item, count))
    return out


def main():
    create, vanilla, target = sys.argv[1:4]
    tags = Tags(vanilla)
    skipped = []
    lines = [
        "//! Generated by tools/gen_data.py from Create's recipes and vanilla's cooking",
        "//! recipes. Do not edit by hand: change the script and run it again.",
        "",
        "use crate::recipes::{AsmStep, Assembly, Basin, Craft, Grid, Heat, Out, Proc};",
        "",
    ]

    for kind, const in [("milling", "MILLING"), ("crushing", "CRUSHING"), ("pressing", "PRESSING"), ("splashing", "SPLASHING"), ("haunting", "HAUNTING"), ("cutting", "CUTTING"), ("sandpaper_polishing", "POLISHING")]:
        rows = processing(create, kind, tags, skipped)
        lines.append(f"pub static {const}: &[Proc] = &[")
        for name, inputs, time, results in rows:
            ins = ", ".join(rust_str(i) for i in inputs)
            outs = ", ".join(f"Out {{ item: {rust_str(i)}, count: {c}, chance: {float(ch)!r} }}" for i, c, ch in results)
            lines.append(f"    Proc {{ name: {rust_str(name)}, inputs: &[{ins}], time: {time}, results: &[{outs}] }},")
        lines.append("];")
        lines.append("")

    for kind, const in [("mixing", "MIXING"), ("compacting", "COMPACTING"), ("filling", "FILLING"), ("emptying", "EMPTYING")]:
        lines.append(f"pub static {const}: &[Basin] = &[")
        for name, items, fluids, heat, results, fluid_results in basin(create, kind, tags, skipped):
            its = ", ".join(f"(&[{', '.join(rust_str(i) for i in acc)}], {n})" for acc, n in items)
            fls = ", ".join(f"({rust_str(f)}, {a})" for f, a in fluids)
            outs = ", ".join(f"Out {{ item: {rust_str(i)}, count: {c}, chance: {float(ch)!r} }}" for i, c, ch in results)
            fouts = ", ".join(f"({rust_str(f)}, {a})" for f, a in fluid_results)
            h = {"none": "Heat::None", "heated": "Heat::Heated", "superheated": "Heat::Superheated"}[heat]
            lines.append(f"    Basin {{ name: {rust_str(name)}, items: &[{its}], fluids: &[{fls}], heat: {h}, results: &[{outs}], fluid_results: &[{fouts}] }},")
        lines.append("];")
        lines.append("")

    lines.append("/// Sequenced assembly recipes.")
    lines.append("pub static SEQUENCED: &[Assembly] = &[")
    for name, inputs, trans, loops, steps, results in sequenced(create, tags, skipped):
        ins = ", ".join(rust_str(i) for i in inputs)
        res = ", ".join(f"({rust_str(i)}, {float(ch)!r})" for i, ch in results)
        lines.append(f"    Assembly {{ name: {rust_str(name)}, inputs: &[{ins}], transitional: {rust_str(trans)}, loops: {loops}, steps: &[{', '.join(steps)}], results: &[{res}] }},")
    lines.append("];")
    lines.append("")

    ings, index = [], {}
    def ing(items):
        key = tuple(items)
        if key not in index:
            index[key] = len(ings) + 1
            ings.append(items)
        return index[key]
    grid_rows = []
    for g in grid_recipes(create, vanilla, tags, skipped):
        if g[0] == "shaped":
            _, name, rows, mirrored, item, count = g
            cells = ", ".join(str(ing(c) if c else 0) for row in rows for c in row)
            grid_rows.append(f"    Grid::Shaped {{ name: {rust_str(name)}, width: {len(rows[0])}, height: {len(rows)}, cells: &[{cells}], mirrored: {'true' if mirrored else 'false'}, result: {rust_str(item)}, count: {count} }},")
        else:
            _, name, lists, item, count = g
            grid_rows.append(f"    Grid::Shapeless {{ name: {rust_str(name)}, ingredients: &[{', '.join(str(ing(l)) for l in lists)}], result: {rust_str(item)}, count: {count} }},")
    lines.append("/// Ingredients of the crafter's recipes: the items each accepts (GRID cells count from 1).")
    lines.append("pub static GRID_INGREDIENTS: &[&[&str]] = &[")
    for items in ings:
        lines.append(f"    &[{', '.join(rust_str(i) for i in items)}],")
    lines.append("];")
    lines.append("")
    lines.append("/// The mechanical crafter's recipes: vanilla and Create crafting, then mechanical crafting.")
    lines.append("pub static GRID: &[Grid] = &[")
    lines += grid_rows
    lines.append("];")
    lines.append("")

    packing, shapeless = vanilla_crafting(vanilla, tags)
    for const, rows, doc in [("PACKING", packing, "Vanilla crafting recipes a press packs in a basin (a full 2x2 or 3x3 grid of one item)."),
                             ("SHAPELESS", shapeless, "Vanilla shapeless crafting recipes a mixer makes in a basin (two or more ingredients).")]:
        lines.append(f"/// {doc}")
        lines.append(f"pub static {const}: &[Basin] = &[")
        for name, items, result, count in rows:
            its = ", ".join(f"(&[{', '.join(rust_str(i) for i in acc)}], {n})" for acc, n in items)
            lines.append(f"    Basin {{ name: {rust_str(name)}, items: &[{its}], fluids: &[], heat: Heat::None, results: &[Out {{ item: {rust_str(result)}, count: {count}, chance: 1.0 }}], fluid_results: &[] }},")
        lines.append("];")
        lines.append("")

    lines.append("/// Create's own furnace (smelting) and blast furnace (blasting) recipes: name, input,")
    lines.append("/// result, count, cooking ticks, experience.")
    for kind, const in [("smelting", "CREATE_SMELTING"), ("blasting", "CREATE_BLASTING")]:
        lines.append(f"pub static {const}: &[(&str, &str, &str, u8, u32, f32)] = &[")
        for name, ing, res, count, time, xp in create_cooking(create, kind):
            lines.append(f"    ({rust_str(name)}, {rust_str(ing)}, {rust_str(res)}, {count}, {time}, {float(xp)!r}),")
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
            # A crafting table takes only real tags: a tag of the port's own becomes one
            # recipe for each item in it.
            own = [i for i in a if i.startswith("#flint:")]
            if own:
                t = own[0]
                for n, member in enumerate(m for m in tags.items(t[1:]) if m != item):
                    alt = [member if i == t else i for i in a]
                    ings = ", ".join(rust_str(i) for i in alt)
                    lines.append(f"    Craft::Shapeless {{ name: {rust_str(f'{name}_{n}')}, ingredients: &[{ings}], result: {rust_str(item)}, count: {count} }},")
                continue
            ings = ", ".join(rust_str(i) for i in a)
            lines.append(f"    Craft::Shapeless {{ name: {rust_str(name)}, ingredients: &[{ings}], result: {rust_str(item)}, count: {count} }},")
    lines.append("];")
    lines.append("")

    lines.append("/// Deployer recipes (deploying and item application): name, items it works on, items")
    lines.append("/// held, results, and whether the held item is kept.")
    lines.append("pub static DEPLOYING: &[(&str, &[&str], &[&str], &[Out], bool)] = &[")
    for name, on, held, results, keep in deploying(create, skipped, tags):
        t = ", ".join(rust_str(i) for i in on)
        h = ", ".join(rust_str(i) for i in held)
        outs = ", ".join(f"Out {{ item: {rust_str(i)}, count: {c}, chance: {float(ch)!r} }}" for i, c, ch in results)
        lines.append(f"    ({rust_str(name)}, &[{t}], &[{h}], &[{outs}], {'true' if keep else 'false'}),")
    lines.append("];")
    lines.append("")

    btags = Tags(vanilla, "block")
    lines.append("/// Vanilla block tags a deployer's punch needs to mine like a player: which tool")
    lines.append("/// digs a block fast, and which tier it needs. Sorted, for binary search.")
    for tag, const in [("mineable/pickaxe", "MINEABLE_PICKAXE"), ("mineable/axe", "MINEABLE_AXE"), ("mineable/shovel", "MINEABLE_SHOVEL"), ("mineable/hoe", "MINEABLE_HOE"),
                       ("needs_stone_tool", "NEEDS_STONE"), ("needs_iron_tool", "NEEDS_IRON"), ("needs_diamond_tool", "NEEDS_DIAMOND")]:
        items = sorted(btags.items("minecraft:" + tag))
        lines.append(f"pub static {const}: &[&str] = &[{', '.join(rust_str(i) for i in items)}];")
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
