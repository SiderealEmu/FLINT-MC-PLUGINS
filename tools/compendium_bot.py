#!/usr/bin/env python3
"""End-to-end test of the Compendium plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with compendium.wasm and create.wasm in
plugins/ and ops.json naming LookOp at level 4:

    python3 tools/compendium_bot.py ops > <server folder>/ops.json
    python3 tools/compendium_bot.py <flint tools folder> <host> <port> <outdir>

A player crafts the book, leafs through it, searches, follows recipes, and takes things out
of it in creative mode and not in survival. Takes about half a minute.
"""

import json
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:LookOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "LookOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from panel_words import dialog  # noqa: E402
from plugin_bot import item_id, join, press, screen, slot_updates  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    me = join("LookOp", out)
    page = {}
    win = [None]

    def fresh():
        me.chat.clear()
        me.pk.clear()

    def read():
        """Bring the page up to date with what the server sent."""
        w, stacks, _ = screen(me)
        if w is not None and len(stacks) == 90:
            win[0] = w
            page.clear()
            page.update({i: s for i, s in enumerate(stacks[:54]) if s[1]})
        for i, s in slot_updates(me, win[0]):
            if 0 <= i < 54:
                page.pop(i, None)
                if s[1]:
                    page[i] = s

    def do(cmd, secs=0.6):
        fresh()
        r = list(me.run(cmd, secs))
        read()
        return r

    def click(slot, secs=0.5):
        fresh()
        me.click(slot)
        me.pump(secs)
        read()

    def name(i):
        return page.get(i, (0, 0, {}))[2].get("custom_name", "")

    def own(i):
        """The plugin item in a slot."""
        return str(page.get(i, (0, 0, {}))[2].get("item_model", ""))

    def vanilla(i):
        return page.get(i, (None,))[0]

    def things():
        return [i for i in sorted(page) if i < 45]

    def search(words):
        click(52)
        d = dialog(me) or {}
        form = (d.get("actions") or [{}])[0].get("action", {}).get("additions", {}).get("form", -1)
        fresh()
        press(me, {"form": form, "f0": words}, 0.7)
        read()
        return d.get("title")

    def count(item):
        r = me.run(f"clear LookOp {item} 0", 0.3)
        return next((int(w) for line in r for w in line.split() if w.isdigit()), 0)

    me.run("difficulty peaceful")
    me.run("gamemode survival")
    me.run("clear")

    # The book in the hand opens it.
    me.run("give LookOp compendium:compendium", 0.4)
    fresh()
    me.use_item(0, 0)
    me.pump(0.8)
    read()
    names = {name(i): i for i in things()}
    expect({"§eBuilding Blocks", "§eNature", "§eEquipment", "§eItems", "§eCreate", "§eCompendium"} <= set(names), f"the book opens at its categories ({list(names)})")

    # A category has pages.
    create = names.get("§eCreate", 0)
    click(create)
    first = own(0)
    expect(len(things()) == 45 and first.startswith("create:") and "Create" in name(49), f"a plugin's category lists its items ({len(things())}, {first}, {name(49)})")
    click(50)
    expect(own(0).startswith("create:") and own(0) != first and 48 in page, f"it has more pages ({own(0)})")
    click(48)
    expect(own(0) == first and 48 not in page, "and leads back to the first")
    click(45)
    expect("§eCreate" in [name(i) for i in things()] and 45 not in page, "Back leads to the categories")

    # Search, and a recipe with its shape.
    title = search("diamond pick")
    expect(title == "Compendium" and vanilla(4) == item_id("diamond_pickaxe"), f"a search that finds one item opens it ({title}, {page.get(4)})")
    diamond, stick = item_id("diamond"), item_id("stick")
    expect([vanilla(i) for i in (10, 11, 12, 20, 29, 25)] == [diamond, diamond, diamond, stick, stick, item_id("diamond_pickaxe")] and not {19, 21, 28, 30} & set(page),
           f"its recipe lies there as in the crafting grid ({sorted(page)})")
    expect(39 not in page and 41 not in page, "in survival nothing can be taken out")
    click(20)
    expect(vanilla(4) == stick and vanilla(25) == stick and page[25][1] == 4, "a click on an ingredient shows how that is made")
    click(6)
    used = page.get(49, (0, 0, {}))[2].get("lore", [])
    expect("used for" in name(49) and any("Recipe 1 of" in x for x in used), f"the other side shows what it is used for ({name(49)}, {used})")
    click(45)
    expect(vanilla(4) == item_id("diamond_pickaxe"), "Back leads to the item before")
    click(49)
    expect("§eCreate" in [name(i) for i in things()] and 45 not in page, "and the book in the middle to the categories")

    # An ingredient that can be one of many.
    search("oak chest boat")
    search("crafting table")
    click(next((i for i in things() if vanilla(i) == item_id("crafting_table")), 0)) if vanilla(4) != item_id("crafting_table") else None
    lore = page.get(10, (0, 0, {}))[2].get("lore", [])
    click(10)
    expect(any("Any of these" in x for x in lore) and len(things()) > 8, f"an ingredient with a choice leads to the choice ({lore}, {len(things())})")

    # A plugin's recipe, by the plugin's name; words nobody has.
    search("create wrench")
    expect(own(4) == "create:wrench" and own(25) == "create:wrench", f"plugins' items and recipes are in it ({own(4)}, {own(25)})")
    # Create's machines tell how they make things.
    search("create wheat flour")
    expect(own(4) == "create:wheat_flour" and own(23) == "create:millstone" and "Millstone" in name(23) and vanilla(20) == item_id("wheat"),
           f"a plugin's machine recipe shows the machine ({own(4)}, {own(23)}, {name(23)})")
    search("qqzz")
    expect(not things() and any("0 items" in x for x in page[49][2].get("lore", [])), "a search can find nothing")

    # Creative players take things out.
    me.close()
    me.run("gamemode creative", 0.3)
    do("compendium create wrench")
    expect(39 in page, "in creative mode there is a button to take it")
    click(39)
    expect(count("*[custom_data~{'flint:item':'create:wrench'}]") >= 1, f"which gives the item ({me.chat})")
    do("lookup cobblestone")
    click(next((i for i in things() if vanilla(i) == item_id("cobblestone")), 0))
    click(41)
    expect(count("minecraft:cobblestone") == 64, "or a whole stack")
    me.run("gamemode survival", 0.3)
    click(39)
    expect(count("minecraft:cobblestone") == 64, "but no more once they left creative mode")
    fresh()
    click(53)
    expect(bool(me.got(18)), "the last button closes the book")

    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
