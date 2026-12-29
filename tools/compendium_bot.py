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
import struct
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
from panel_words import Page, dialog  # noqa: E402
from plugin_bot import join, press  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    me = join("LookOp", out)
    page = Page(me)

    def do(cmd, secs=0.8):
        me.chat.clear()
        me.pk.clear()
        me.run(cmd, secs)
        return page.look().names()

    def search(words):
        page.click("Search for anything")
        title = dialog(me) or {}
        form = (title.get("actions") or [{}])[0].get("action", {}).get("additions", {}).get("form", -1)
        me.chat.clear()
        me.pk.clear()
        press(me, {"form": form, "f0": words}, 0.8)
        page.look()
        return title.get("title")

    def has(*names):
        return all(any(n.startswith(w) for n in page.names()) for w in names)

    def opened(name):
        """Whether the right page of the book shows this item."""
        return any(line.endswith(name) for line in [page.title, *page.body.split("\n")])

    def count(item):
        r = me.run(f"clear LookOp {item} 0", 0.3)
        return next((int(w) for line in r for w in line.split() if w.isdigit()), 0)

    me.run("difficulty peaceful")
    me.run("gamemode survival")
    me.run("clear")

    # The book in the hand opens it.
    me.run("give LookOp compendium:compendium", 0.4)
    me.chat.clear()
    me.pk.clear()
    me.use_item(0, 0)
    me.pump(0.8)
    page.look()
    expect(has("Building Blocks", "Nature", "Equipment", "Items", "Create", "Compendium"), f"the book opens at its categories ({page.title}, {page.names()})")

    # A big category has groups, and they have pages.
    page.pick("Building Blocks")
    groups = page.every()
    expect({"Stairs", "Slabs", "Doors", "The rest"} <= set(groups), f"a big category has groups ({groups})")
    page.click("Previous page")
    page.pick("Stairs")
    first = page.names()
    expect(has("Oak Stairs", "Next page") and not has("Previous page"), f"a group lists its items ({first})")
    page.click("Next page")
    expect(has("Previous page") and not has("Oak Stairs"), f"it has more pages ({page.names()})")
    page.click("Previous page")
    expect(page.names() == first, "and leads back to the first")
    page.click("Back")
    expect(has("Slabs"), "Back leads to the groups")
    page.click("All categories")
    expect(has("Create") and not has("Back"), "and the house to the categories")
    page.pick("Create")
    groups = page.every()
    expect({"Toolboxes", "Seats"} <= set(groups), f"a plugin's category has groups too ({groups})")

    # Search, and a recipe.
    title = search("diamond pick")
    expect(title and has("Diamond Pickaxe", "Crafting Table", "Diamond", "Stick"), f"a search that finds one item opens it with its recipe ({title}, {page.names()})")
    expect(not has("Take"), "in survival nothing can be taken out")
    page.click("Stick")
    expect(opened("Stick"), f"a click on an ingredient shows how that is made ({page.body})")
    page.click("Used in")
    expect(has("Next recipe"), f"the other side shows what it is used for ({page.names()})")
    page.click("Back")
    expect(opened("Diamond Pickaxe"), f"Back leads to the item before ({page.names()})")

    # An ingredient that can be one of many.
    do("compendium crafting table")
    page.pick(next((n for n in page.names() if n.endswith("Planks")), "Oak Planks"))
    expect(len([n for n in page.names() if n.endswith("Planks")]) > 8, f"an ingredient with a choice leads to the choice ({page.names()})")

    # A plugin's recipe, by the plugin's name; words nobody has.
    search("create wrench")
    expect(has("Wrench", "Golden Sheet", "Cogwheel"), f"plugins' items and recipes are in it ({page.names()})")
    # Create's machines tell how they make things.
    search("create wheat flour")
    expect(has("Wheat Flour", "Millstone", "Wheat"), f"a plugin's machine recipe shows the machine ({page.names()})")
    search("qqzz")
    expect(set(page.names()) <= {"Back", "qqzz", "All categories", "Close"}, f"a search can find nothing ({page.names()})")

    # Creative players take things out.
    me.close()
    me.run("gamemode creative", 0.3)
    do("compendium create wrench")
    expect(has("Take 1") and not has("Take 64"), f"in creative mode there is a button to take it ({page.names()})")
    page.click("Take 1")
    expect(count("*[custom_data~{'flint:item':'create:wrench'}]") >= 1, f"which gives the item ({me.chat})")
    do("lookup cobblestone")
    expect(has("Take 1", "Take 64"), f"and what stacks has two ({page.names()})")
    take = page.buttons().get("Take 64")
    press(me, take, 0.5)
    me.pump(0.5)
    expect(count("minecraft:cobblestone") == 64, "or a whole stack")
    me.run("gamemode survival", 0.3)
    press(me, take, 0.5)
    me.pump(0.5)
    expect(count("minecraft:cobblestone") == 64, "but no more once they left creative mode")

    # The book in either hand, on blocks, and other things in the hand: Flint tells of clicks with the book only.
    me.run("clear")
    x, y, z = (int(v // 1) for v in me.pos)
    me.run(f"setblock {x + 1} {y} {z} stone")
    me.run(f"setblock {x + 1} {y} {z + 1} chest")

    def opens(use):
        me.close()
        me.pump(0.6)
        me.pk.clear()
        use()
        me.pump(0.8)
        return page.look().title

    def with_other_hand():
        me.dig_seq += 1
        me.send(67, javabot.vi(1) + javabot.vi(me.dig_seq) + struct.pack(">ff", 0, 0))

    on_stone, on_chest = (lambda: me.use_on(x + 1, y, z)), (lambda: me.use_on(x + 1, y, z + 1))
    in_air = lambda: me.use_item(0, 0)  # noqa: E731
    me.run("item replace entity LookOp weapon.mainhand with stick")
    expect(not opens(in_air) and not opens(on_stone), "a stick opens nothing")
    me.run("item replace entity LookOp weapon.mainhand with compendium:compendium")
    expect(opens(on_stone).startswith("Compendium"), f"the book opens on a block too ({page.title})")
    title = opens(on_chest)
    expect(title and not title.startswith("Compendium"), f"but a chest opens itself ({title})")
    me.run("item replace entity LookOp weapon.mainhand with air")
    expect(not opens(in_air), "an empty hand opens nothing")
    me.run("item replace entity LookOp weapon.offhand with compendium:compendium")
    expect(opens(with_other_hand).startswith("Compendium"), f"the book opens from the other hand ({page.title})")

    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
