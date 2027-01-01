#!/usr/bin/env python3
"""End-to-end test of the Tidy plugin on a real Flint server, with Flint's own scripted Java client
(tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with tidy.wasm in plugins/ and ops.json naming
TidyOp at level 4:

    python3 tools/tidy_bot.py ops > <server folder>/ops.json
    python3 tools/tidy_bot.py <flint tools folder> <host> <port> <outdir>
"""

import hashlib
import json
import os
import re
import sys
import uuid


def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:TidyOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": "TidyOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path[:0] = [sys.argv[1], os.path.dirname(os.path.abspath(__file__))]
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402
from panel_words import Page  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("TidyOp", out)
    op.pump(2)
    for line in ("gamerule spawn_mobs false", "difficulty peaceful", "gamemode survival", "tp TidyOp 0.5 ~ 0.5 0 0"):
        op.run(line, 0.3)
    y = int(round(op.pos[1]))

    def read(text):
        """[(slot, count, id)] out of what /data says."""
        found = []
        for part in re.findall(r"\{[^{}]*(?:\{[^{}]*\}[^{}]*)*\}", text):
            at, n, what = (re.search(p, part) for p in (r"Slot: ?(-?\d+)b", r"count: ?(\d+)", r'id: ?"minecraft:(\w+)"'))
            if what:
                found.append((int(at[1]), int(n[1]) if n else 1, what[1]))
        return sorted(found)

    def mine():
        return read(" ".join(op.run("data get entity TidyOp Inventory", 0.4)))

    def box(x, z):
        return read(" ".join(op.run(f"data get block {x} {y} {z} Items", 0.4)))

    def fill(where, things):
        op.run(f"clear TidyOp" if where == "TidyOp" else "say filling", 0.2)
        for slot, count, what in things:
            to = f"entity TidyOp {'hotbar.%d' % slot if slot < 9 else 'inventory.%d' % (slot - 9)}" if where == "TidyOp" else f"block {where} container.{slot}"
            op.run(f"item replace {to} with minecraft:{what} {count}", 0.05)
        op.pump(0.4)

    def choose(name):
        op.run("sort menu", 0.6)
        page = Page(op).look()
        page.pick(name)
        op.close()
        op.pump(0.3)

    def lift(slot, wait=0.4):
        op.click(slot)
        op.pump(wait)

    messy = [(0, 5, "stick"), (3, 1, "stone"), (11, 3, "stick"), (14, 40, "stone"), (20, 1, "iron_sword"), (25, 30, "stone"), (35, 2, "stick")]
    tidy = [(0, 5, "stick"), (3, 1, "stone"), (9, 64, "stone"), (10, 6, "stone"), (11, 1, "iron_sword"), (12, 5, "stick")]

    # ----- the command -----
    fill("TidyOp", messy)
    op.run("sort", 0.6)
    expect(mine() == tidy, f"/sort sorts all but the hotbar ({mine()})")
    op.run("sort", 0.4)
    expect(mine() == tidy, "and again changes nothing")
    op.run("clear TidyOp", 0.2)
    op.run('item replace entity TidyOp inventory.8 with minecraft:stone[custom_name="Rosetta"] 7', 0.2)
    op.run("item replace entity TidyOp inventory.9 with minecraft:stone 7", 0.2)
    op.run("item replace entity TidyOp inventory.10 with minecraft:shulker_box[container=[{slot:0,item:{id:diamond,count:9}}]]", 0.2)
    op.run("item replace entity TidyOp inventory.11 with minecraft:iron_sword[enchantments={sharpness:3},damage=9]", 0.2)
    op.run("sort", 0.6)
    all_of_it = " ".join(op.run("data get entity TidyOp Inventory", 0.5))
    expect(all(w in all_of_it for w in ("Rosetta", "diamond", "sharpness", "damage")) and all_of_it.count("count: 7") == 2, f"names, contents, enchantments and wear stay, and a named stack is its own ({all_of_it[-600:]})")

    # ----- a stack picked up and put straight back -----
    fill("TidyOp", messy)
    lift(14)
    lift(14)
    expect(mine() == tidy, f"a stack picked up and put back sorts the inventory ({mine()})")
    expect(op.slot(9, 0)[1] == 64 and op.slot(14, 0)[1] == 0, "and the player's game is told")
    fill("TidyOp", messy)
    lift(14, 2.0)
    lift(14)
    expect(mine() == messy, "not after two seconds")
    lift(14)
    lift(15)
    expect(mine() != tidy and (15, 40, "stone") in mine(), "nor when it goes to another slot")

    # ----- chests -----
    chaos = [(2, 3, "stick"), (5, 40, "stone"), (26, 40, "stone")]
    order = [(0, 64, "stone"), (1, 16, "stone"), (2, 3, "stick")]
    op.run("clear TidyOp", 0.2)
    op.run(f"fill -3 {y} 2 3 {y + 2} 5 air", 0.3)

    def use(x, z, secs=0.7):
        op.use_on(x, y, z)
        op.pump(secs)

    def shut():
        op.close()
        op.pump(0.6)

    for block in ("chest", "barrel", "blue_shulker_box"):
        op.run(f"setblock 0 {y} 3 {block}", 0.2)
        fill(f"0 {y} 3", chaos)
        use(0, 3)
        lift(5)
        lift(5)
        expect(op.slot(0)[1] == 64 and op.slot(26)[1] == 0, f"a stack picked up and put back sorts a {block}, on the screen too")
        shut()
        expect(box(0, 3) == order, f"and what is in it ({box(0, 3)})")
        op.run(f"setblock 0 {y} 3 air", 0.2)

    # The first half of a double chest that looks north is the eastern one.
    op.run(f"setblock 0 {y} 3 chest[facing=north,type=left]", 0.1)
    op.run(f"setblock 1 {y} 3 chest[facing=north,type=right]", 0.2)
    for at in (0, 1):
        fill(f"{at} {y} 3", [(n, 1, "iron_sword") for n in range(3, 23)] + [(26, 9 + at, "stone")])
    use(0, 3)
    lift(53)
    shown = sum(op.slot(n)[1] for n in range(54))
    lift(53)
    now = [op.slot(n)[1] for n in range(54)]
    expect(now == [19] + [1] * 40 + [0] * 13, f"a double chest is sorted as one ({shown}, {now})")
    shut()
    first, second = box(1, 3), box(0, 3)
    expect(first[0] == (0, 19, "stone") and len(first) == 27 and len(second) == 14, f"across its halves ({len(first)}, {len(second)})")
    op.run(f"fill 0 {y} 3 1 {y} 3 air", 0.2)

    op.run(f"setblock 0 {y} 3 ender_chest", 0.2)
    for slot, count, what in chaos:
        op.run(f"item replace entity TidyOp enderchest.{slot} with minecraft:{what} {count}", 0.05)
    use(0, 3)
    shut()
    op.run("sort chest", 0.6)
    ender = read(" ".join(op.run("data get entity TidyOp EnderItems", 0.4)))
    expect(ender == order, f"/sort chest sorts the ender chest that was open last ({ender})")

    op.run(f"setblock 0 {y} 3 dispenser", 0.2)
    fill(f"0 {y} 3", [(2, 3, "stick"), (5, 4, "stone")])
    use(0, 3)
    lift(5)
    lift(5)
    shut()
    op.run("sort chest", 0.6)
    expect(box(0, 3) == [(2, 3, "stick"), (5, 4, "stone")], "a dispenser is left alone")

    # ----- by itself -----
    op.run(f"setblock 0 {y} 3 chest", 0.2)
    fill(f"0 {y} 3", chaos)
    use(0, 3)
    shut()
    expect(box(0, 3) == chaos, "a chest that is closed stays as it is")
    choose("Auto-Sort Containers")
    use(0, 3)
    shut()
    expect(box(0, 3) == order, f"unless the player wants it sorted ({box(0, 3)})")
    choose("Auto-Sort Inventory")
    op.pump(5.5)
    fill("TidyOp", [(9, 4, "stick"), (12, 10, "stone")])
    expect(mine() == [(9, 10, "stone"), (10, 4, "stick")], f"an inventory sorts itself as things come in ({mine()})")
    lift(9, 0.2)
    lift(20, 0.2)
    expect((20, 10, "stone") in mine(), "but not what the player just moved")
    choose("Quick Sort")
    choose("Auto-Sort Inventory")
    op.run("plugins reload tidy", 3)
    fill("TidyOp", messy)
    lift(14)
    lift(14)
    expect(mine() == messy, "what is switched off stays off, after a reload too")
    choose("Sort Inventory")
    expect(mine() == tidy, "the screen's first line sorts")
    op.run("kill TidyOp", 0.1)
    print(f"{RESULTS.count(True)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
