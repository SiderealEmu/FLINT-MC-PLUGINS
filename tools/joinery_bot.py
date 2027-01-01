#!/usr/bin/env python3
"""End-to-end test of the Joinery plugin on a real Flint server, with Flint's own scripted Java client
(tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with joinery.wasm in plugins/, `spawn_protection = 0` and ops.json
naming JoinOp at level 4. It takes half a minute:

    python3 tools/joinery_bot.py ops > <server folder>/ops.json
    python3 tools/joinery_bot.py <flint tools folder> <host> <port> <outdir>
"""

import hashlib
import json
import re
import struct
import sys
import uuid

if sys.argv[1] == "ops":
    h = bytearray(hashlib.md5(b"OfflinePlayer:JoinOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "JoinOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import pos_long, vi  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
ME = "JoinOp"


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join(ME, out)
    op.pump(2)
    for line in ("gamerule spawn_mobs false", "difficulty peaceful", "gamemode survival", "clear", f"tp {ME} 0.5 ~ 0.5 0 0"):
        op.run(line, 0.3)
    fy = int(round(op.pos[1]))
    op.run(f"fill -12 {fy} -10 14 {fy + 6} 16 air", 0.6)

    def ok(test):
        return "passed" in "".join(op.run(f"execute {test}", 0.25)).lower()

    def at(x, y, z, block):
        return ok(f"if block {x} {fy + y} {z} joinery:{block}")

    def put(x, y, z, block):
        op.run(f"setblock {x} {fy + y} {z} {block}", 0.15)

    def stand(x, z):
        op.run(f"tp {ME} {x} {fy} {z} 0 0", 0.3)
        op.move(x, fy, z)
        op.pump(0.1)

    def click(x, y, z, face=1, on=(0.5, 1.0, 0.5), wait=0.4):
        """Look at a point of a block and click it."""
        op.look_at(x + on[0], fy + y + on[1], z + on[2])
        op.pump(0.1)
        op.dig_seq += 1
        op.send(66, vi(0) + pos_long(x, fy + y, z) + vi(face) + struct.pack(">fff", *on) + b"\x00\x00" + vi(op.dig_seq))
        op.pump(wait)

    def hold(item, n=1):
        op.run(f"item replace entity {ME} hotbar.0 with {item} {n}" if item else "clear", 0.25)

    def has(where, item):
        return ok(f"if items {where} {item}")

    def shown(x, y, z, n):
        """Whether so many displays are in this place, or right above it."""
        got = "".join(op.run(f"execute if entity @e[type=item_display,tag=joinery,x={x},y={fy + y},z={z},dx=0,dy=1,dz=0]", 0.25))
        count = re.search(r"(\d+)", got.split("ount")[-1]) if "ount" in got else None
        return (int(count.group(1)) if count else 0) == n

    hand = f"entity {ME} weapon.mainhand"

    # ----- seats -----
    put(0, 0, 3, "joinery:oak_chair[facing=north]")
    put(2, 0, 3, "joinery:white_sofa[facing=north]")
    stand(1.5, 0.5)
    for what, x in (("chair", 0), ("sofa", 2)):
        click(x, 0, 3, 2, (0.5, 0.5, 0.0))
        expect(ok(f"as {ME} on vehicle if entity @s[type=interaction]"), f"a click on a {what} sits one down")
        op.send(43, bytes([0x20])); op.pump(0.4); op.send(43, b"\0"); op.pump(0.5)
        expect(not ok(f"as {ME} on vehicle if entity @s"), "sneaking gets them up")
    expect(ok(f"if entity @a[name={ME},advancements={{joinery:seat=true}}]"), "it is an advancement")

    # ----- tables join -----
    op.run(f"fill 0 {fy} 4 2 {fy} 5 joinery:oak_table", 0.5)
    legs = {(0, 4): ("1", "north"), (1, 4): ("0", "north"), (2, 4): ("1_side", "north"), (0, 5): ("1_side", "south"), (2, 5): ("1", "south")}
    expect(all(at(x, 0, z, f"oak_table[legs={n},facing={f}]") for (x, z), (n, f) in legs.items()), "a table of six has legs at its corners alone")
    put(2, 0, 4, "air")
    op.pump(0.3)
    expect(at(1, 0, 4, "oak_table[legs=1_side,facing=north]") and at(2, 0, 5, "oak_table[legs=2_side,facing=south]"), "one taken away, its neighbours have legs again")
    op.run(f"fill 0 {fy} 4 2 {fy} 5 air", 0.3)

    # ----- things on a table -----
    put(0, 0, 3, "joinery:birch_table")
    put(1, 0, 3, "joinery:oak_table")
    op.pump(0.2)
    expect(at(0, 0, 3, "birch_table[legs=4]"), "tables of two woods do not join")
    stand(0.5, 0.8)
    hold("bread", 3)
    click(0, 0, 3)
    expect(has(f"block 0 {fy} 3 container.0", "bread[count=1]") and has(hand, "bread[count=2]"), "one bread lies on the table, two are left")
    expect(shown(0, 0, 3, 1), "and is seen there")
    expect(ok(f"if entity @a[name={ME},advancements={{joinery:set=true}}]"), "food on a table is an advancement")
    hold("iron_sword[damage=5]")
    click(0, 0, 3)
    expect(has(f"block 0 {fy} 3 container.0", "iron_sword[damage=5]"), "a sword takes its place, as worn as it is")
    expect(has(hand, "bread") and shown(0, 0, 3, 1), "the bread comes to the hand")
    hold(None)
    click(0, 0, 3)
    expect(has(hand, "iron_sword[damage=5]") and shown(0, 0, 3, 0), "an empty hand takes it")
    hold("dirt")
    click(0, 0, 3)
    expect(ok(f"if block 0 {fy + 1} 3 dirt"), "a block is built on the table")
    put(0, 1, 3, "air")
    hold("apple")
    op.send(43, bytes([0x20])); op.pump(0.2)
    click(0, 0, 3)
    op.send(43, b"\0"); op.pump(0.2)
    expect(has(hand, "apple") and shown(0, 0, 3, 0), "sneaking puts nothing down")
    click(0, 0, 3)
    stand(0.5, -2.5)
    op.run(f"setblock 0 {fy} 3 air destroy", 0.4)
    expect(shown(0, 0, 3, 0) and ok('if entity @e[type=item,nbt={Item:{id:"minecraft:apple"}}]'), "a table that goes drops what was on it")
    op.run("kill @e[type=item]", 0.2)

    # ----- a shelf -----
    op.run(f"fill 0 {fy} 3 1 {fy} 3 air", 0.2)
    for facing, face, spot, where in (
        ("north", 2, lambda u, v: (1 - u, v, 0.0), (0.5, 0.8)),
        ("west", 4, lambda u, v: (0.0, v, u), (-2.2, 3.5)),
    ):
        put(0, 0, 3, f"joinery:spruce_display_shelf[facing={facing}]")
        stand(*where)
        # As one sees it: two above, two below.
        for slot, (item, u, v) in enumerate((("clock", 0.25, 0.9), ("book", 0.75, 0.9), ("stone", 0.25, 0.35), ("diamond", 0.75, 0.35))):
            hold(item, 7)
            click(0, 0, 3, face, spot(u, v))
            expect(has(f"block 0 {fy} 3 container.{slot}", f"{item}[count=7]") and not has(hand, "*"), f"{facing}: {item} goes to place {slot}")
        expect(shown(0, 0, 3, 4), "all four are seen")
        click(0, 0, 3, face, spot(0.75, 0.9))
        expect(has(hand, "book[count=7]") and shown(0, 0, 3, 3), "an empty hand takes the book again")
        put(0, 0, 3, "air")
        op.pump(0.3)
        op.run("kill @e[type=item]", 0.2)
    expect(ok(f"if entity @a[name={ME},advancements={{joinery:showcase=true}}]"), "a full shelf is an advancement")

    # ----- sofas -----
    stand(0.5, 0.5)
    op.run(f"fill 0 {fy} 3 2 {fy} 3 joinery:red_sofa[facing=north]", 0.4)
    expect(all(at(x, 0, 3, f"red_sofa[arms={a}]") for x, a in enumerate(("west", "none", "east"))), "three sofas are one, with two arms")
    hold("blue_dye", 2)
    click(1, 0, 3, 2, (0.5, 0.5, 0.0))
    expect(at(1, 0, 3, "blue_sofa[arms=none,facing=north]") and has(hand, "blue_dye[count=1]"), "dye gives one another colour, and it stays joined")
    hold(None)

    # ----- lamps -----
    for lamp, x, y in (("table_lamp", 4, 0), ("floor_lamp", 5, 0), ("hanging_lamp", 6, 1)):
        put(x, y, 3, f"joinery:{lamp}")
    put(7, 1, 4, "stone"); put(7, 1, 3, "joinery:wall_lamp[facing=north]")
    stand(5.5, 0.6)
    for lamp, x, y in (("table_lamp", 4, 0), ("floor_lamp", 5, 0), ("hanging_lamp", 6, 1), ("wall_lamp", 7, 1)):
        was = at(x, y, 3, f"{lamp}[lit=true]")
        click(x, y, 3, 2, (0.5, 0.5, 0.0))
        off = at(x, y, 3, f"{lamp}[lit=false]")
        click(x, y, 3, 2, (0.5, 0.5, 0.0))
        expect(was and off and at(x, y, 3, f"{lamp}[lit=true]"), f"a {lamp} goes off and on")
    put(4, 0, 4, "redstone_block"); op.pump(0.2); put(4, 0, 4, "air"); op.pump(0.3)
    expect(at(4, 0, 3, "table_lamp[lit=false]"), "a lamp goes out with its redstone")
    put(4, 0, 4, "redstone_block"); op.pump(0.3)
    expect(at(4, 0, 3, "table_lamp[lit=true]"), "and on with it")
    expect(ok(f"if block 5 {fy + 1} 3 joinery:floor_lamp"), "a floor lamp is two blocks high")

    hold("joinery:wall_lamp", 3)
    stand(8.3, 1.2)
    put(7, 1, 3, "air"); put(7, 1, 4, "air"); put(7, 1, 3, "stone")
    click(7, 1, 3, 5, (1.0, 0.5, 0.5))
    expect(at(8, 1, 3, "wall_lamp[facing=east]"), "a wall lamp looks away from the wall one clicks")
    click(8, -1, 2, 1)
    expect(ok(f"if block 8 {fy} 2 air") and has(hand, "joinery:wall_lamp[count=2]"), "and does not stand on the ground")
    hold(None)

    # ----- by hand, and a new start -----
    op.run(f"fill 0 {fy} 2 8 {fy + 2} 4 air", 0.3)
    hold("joinery:oak_cabinet")
    stand(0.5, 0.5)
    click(0, -1, 3)
    expect(at(0, 0, 3, "oak_cabinet[facing=north,part=0]") and ok(f"if block 0 {fy + 1} 3 joinery:oak_cabinet"), "a cabinet is put down whole, its front to the player")
    put(3, 0, 3, "joinery:oak_table")
    op.run(f"item replace block 3 {fy} 3 container.0 with bread", 0.4)
    op.run("plugins reload joinery", 2.5)
    expect(shown(3, 0, 3, 1), "after a reload the bread is seen once")
    op.run(f"fill 0 {fy} 3 8 {fy + 2} 4 air", 0.3)
    op.run("kill @e[type=item]", 0.2)
    print(f"{sum(RESULTS)} of {len(RESULTS)}")
    sys.exit(0 if all(RESULTS) else 1)


main()
