#!/usr/bin/env python3
"""End-to-end test of the Handiwork plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with handiwork.wasm in plugins/ and ops.json naming
HandOp at level 4:

    python3 tools/handiwork_bot.py ops > <server folder>/ops.json
    python3 tools/handiwork_bot.py <flint tools folder> <host> <port> <outdir>
"""

import hashlib
import json
import re
import sys
import uuid


def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:HandOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": "HandOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("HandOp", out)
    for line in ("gamerule spawn_mobs false", "gamemode creative", "tp HandOp 0.5 ~ 0.5 0 30"):
        op.run(line, 0.3)
    fy = int(round(op.pos[1]))
    op.run(f"fill -8 {fy} -8 14 {fy + 5} 16 air", 0.6)
    op.run("clear")

    def count(what):
        r = " ".join(op.run(f"execute at @s if entity @e[type=item_display,distance=..30,{what}]", 0.25))
        m = re.search(r"Count: (\d+)", r)
        return int(m[1]) if m else 0

    def items(kind=None):
        return count("tag=handiwork" + (f',nbt={{item:{{id:"minecraft:{kind}"}}}}' if kind else ""))

    def models():
        return count("tag=!handiwork")

    def where(kind):
        r = " ".join(op.run(f'data get entity @e[type=item_display,tag=handiwork,limit=1,nbt={{item:{{id:"minecraft:{kind}"}}}}] Pos', 0.25))
        return [float(v) for v in re.findall(r"(-?\d+\.?\d*(?:E-?\d+)?)d", r)]

    def close_to(pos, *want):
        return len(pos) == 3 and all(abs(a - b) < 0.12 for a, b in zip(pos, want))

    # A furnace: what is put in shows, in its mouth, wherever it faces.
    op.run(f"setblock 0 {fy} 4 furnace[facing=north]", 1.0)
    expect(models() == 1 and items() == 0, "a furnace has its front, and nothing in it")
    op.run(f"item replace block 0 {fy} 4 container.1 with coal 1", 1.0)
    at = where("coal")
    expect(items("coal") == 1 and close_to(at, 0.5, fy + 0.18, 3.79), f"coal lies in the fire ({at})")
    op.run(f"item replace block 0 {fy} 4 container.0 with raw_iron 20", 1.2)
    expect(items("raw_iron") == 3, "a pile of ore is three pieces")
    expect(op.run(f"execute if block 0 {fy} 4 furnace[lit=true]", 0.2) and models() == 1, "a burning furnace has one front still")
    op.pump(10)
    expect(items("iron_ingot") >= 1, "what is done lies on the shelf")
    op.run(f"setblock 0 {fy} 4 air", 0.6)
    expect(items() == 0 and models() == 0, "a furnace that is gone leaves nothing behind")
    op.run("kill @e[type=item]")
    op.run(f'setblock 0 {fy} 4 smoker[facing=east]{{Items:[{{Slot:0b,id:"minecraft:beef",count:1}}]}}', 1.0)
    at = where("beef")
    expect(close_to(at, 1.12, fy + 0.7, 4.5), f"facing east, it is in the mouth to the east ({at})")
    op.run(f"setblock 1 {fy} 4 stone", 2.5)
    expect(items() == 0 and models() == 0, "with a block before it, nothing sticks out of that")
    op.run(f"setblock 1 {fy} 4 air", 2.5)
    expect(items() == 1 and models() == 1, "and it is back when the block is gone")
    op.run("kill @e[type=item_display]", 2.5)
    expect(items() == 1 and models() == 1, "what somebody kills comes back")
    op.run(f"setblock 0 {fy} 4 air", 0.5)

    # A crafting table: the recipe lies on it as it is put down.
    def work(block, own, *things):
        """Lay things from the hotbar into the slots of a bench that has `own` slots."""
        op.run(f"setblock 0 {fy} 3 {block}", 0.6)
        op.run("clear", 0.1)
        for i, (what, _) in enumerate(things):
            op.run(f"item replace entity HandOp hotbar.{i} with {what}", 0.1)
        op.pump(0.3)
        op.events.clear()
        op.use_on(0, fy, 3, 2)
        op.pump(0.5)
        is_open = bool(op.opened())
        for i, (_, slot) in enumerate(things):
            op.click(own + 27 + i)
            op.pump(0.1)
            op.click(slot)
            op.pump(0.15)
        op.pump(0.5)
        return is_open

    is_open = work("crafting_table", 10, ("diamond", 2), ("stick", 5), ("stick", 8))
    top = fy + 16.4 / 16
    gem = where("diamond")
    expect(is_open and items() == 4, f"a recipe is on the table, and what it makes over it ({items()})")
    expect(close_to(gem, 0.5, top, 3.75) and items("diamond_shovel") == 1, f"the diamond lies in the far row ({gem})")
    op.close()
    op.pump(0.6)
    expect(items() == 0 and models() == 1, "when they close it, their things are off the table")
    for block, own, things in (
        ("smithing_table", 4, (("netherite_upgrade_smithing_template", 0), ("diamond_sword", 1), ("netherite_ingot", 2))),
        ("cartography_table", 3, (("paper", 1),)),
        ("loom[facing=north]", 4, (("white_banner", 0), ("red_dye", 1))),
        ("anvil[facing=north]", 3, (("iron_sword", 0), ("iron_ingot", 1))),
        ("grindstone[face=floor,facing=north]", 3, (("iron_axe", 0), ("iron_axe", 1))),
        ("stonecutter[facing=north]", 2, (("stone", 0),)),
        ("enchanting_table", 2, (("iron_pickaxe", 0), ("lapis_lazuli", 1))),
    ):
        is_open = work(block, own, *things)
        shown = items()
        op.close()
        op.pump(0.5)
        expect(is_open and shown == len(things) and items() == 0, f"{block.split('[')[0]}: {shown} of {len(things)} things on it, none after")
    op.run(f"setblock 0 {fy} 3 air", 0.4)

    # A jukebox, a crafter and a brewing stand.
    op.run(f"setblock 0 {fy} 3 jukebox", 0.8)
    op.run(f"item replace block 0 {fy} 3 container.0 with music_disc_cat", 1.0)
    expect(models() == 2, "a record is on the jukebox")
    op.run(f"setblock 0 {fy} 3 crafter[orientation=north_up]", 0.6)
    op.run(f"item replace block 0 {fy} 3 container.4 with redstone 5", 1.0)
    expect(items() == 1 and models() == 0, "a crafter shows what is in it, and the record is gone")
    op.run(f"setblock 0 {fy} 3 brewing_stand", 0.6)
    op.run(f"item replace block 0 {fy} 3 container.3 with nether_wart 5", 1.0)
    expect(items("nether_wart") == 1, "a brewing stand shows what is brewed")

    # Out of sight.
    op.run("tp HandOp 0.5 ~ 80.5", 2.0)
    expect(items() == 0 and models() == 0, "far from everybody nothing is shown")
    op.run("tp HandOp 0.5 ~ 0.5", 2.0)
    expect(items() == 1, "and it is there again for who comes back")
    print(" ".join(op.run("handiwork", 0.5)))
    op.run(f"setblock 0 {fy} 3 air", 0.4)
    print(f"{sum(RESULTS)} of {len(RESULTS)} checks passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
