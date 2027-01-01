#!/usr/bin/env python3
"""End-to-end test of the Heft plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with heft.wasm in plugins/ and ops.json naming
HeftOp at level 4:

    python3 tools/heft_bot.py ops > <server folder>/ops.json
    python3 tools/heft_bot.py <flint tools folder> <host> <port> <outdir>
"""

import hashlib
import json
import re
import sys
import time
import uuid



def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:HeftOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return bytes(h)


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=op_id())), "name": "HeftOp", "level": 4, "bypassesPlayerLimit": False}]))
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
    op = join("HeftOp", out)
    for line in ("gamerule spawn_mobs false", "gamemode creative", "kill @e[type=item]", "tp HeftOp 0.5 ~ 0.5"):
        op.run(line, 0.3)
    fy = int(round(op.pos[1]))
    op.run(f"fill -8 {fy - 1} 2 14 {fy - 1} 16 stone")
    op.run(f"fill -8 {fy} 2 14 {fy + 8} 16 air", 0.6)

    def drop(what, x, y, z, count=1, more="PickupDelay:900s,Motion:[0.0,0.0,0.0]"):
        op.run(f'summon item {x} {y} {z} {{Item:{{id:"minecraft:{what}",count:{count}}},{more}}}', 0.05)

    def count(kind):
        r = " ".join(op.run(f"execute at @s if entity @e[type={kind},distance=..30]", 0.3))
        m = re.search(r"Count: (\d+)", r)
        return int(m[1]) if m else 0

    def data(kind, what, path, secs=0.3):
        """A list of numbers from the data of the item (or its display) that holds `what`."""
        key = "Item" if kind == "item" else "item"
        r = " ".join(op.run(f'data get entity @e[type={kind},limit=1,nbt={{{key}:{{id:"minecraft:{what}"}}}}] {path}', secs))
        return [float(v) for v in re.findall(r"-?\d+\.?\d*(?:E-?\d+)?(?=[dfbs\],]|$)", r.split("data:")[-1])]

    def clear():
        op.run("kill @e[type=item]", 0.5)

    drop("iron_sword", 0.5, fy + 2, 5.5)
    drop("stone", 2.5, fy + 2, 5.5, 64)
    op.pump(1.5)
    pos, turn = data("item_display", "iron_sword", "Pos"), data("item_display", "iron_sword", "Rotation")
    expect(len(pos) == 3 and abs(pos[1] - fy - 1 / 64) < 0.01 and turn[-1] == 0, f"a sword lies flat on the ground ({pos}, {turn})")
    expect(count("item_display") == 4, "a stack of stone is a pile of three")
    seen = "".join(op.run('data get entity @e[type=item,limit=1] flint:seen_by', 0.3))
    # (Only a made-up player and those on Bedrock see it.)
    me = "[I; " + ", ".join(str(int.from_bytes(op_id()[i : i + 4], "big", signed=True)) for i in range(0, 16, 4)) + "]"
    expect("[I; 1751475828, 16384, -2147483648, 1]" in seen and me not in seen, f"the game's own item is not shown ({seen})")

    drop("stone", 2.7, fy + 0.2, 5.5)
    drop("iron_sword", 4.5, fy + 0.5, 5.5, 1, 'NoGravity:1b,PickupDelay:32767s,Tags:["shop"]')
    op.pump(1.5)
    r = "".join(op.run("data get entity @e[type=item,limit=1,tag=shop]", 0.3))
    expect("seen_by" not in r and "shop" in r, "an item made for show is left alone")
    clear()
    expect(count("item_display") == 0, "when items are gone, so is what was shown of them")

    # Side by side: how far each has come after the same time.
    drop("iron_block", 0.5, fy + 8, 6.5)
    drop("stick", 2.5, fy + 8, 6.5)
    drop("feather", 4.5, fy + 8, 6.5)
    op.pump(0.5)
    heights = [data("item", w, "Pos", 0.05) for w in ("iron_block", "stick", "feather")]
    expect(all(len(h) == 3 for h in heights) and heights[0][1] < heights[1][1] < heights[2][1], f"iron falls fastest, a feather slowest ({heights})")
    clear()

    op.run(f"fill -1 {fy} 7 2 {fy + 3} 10 glass")
    op.run(f"fill 0 {fy} 8 1 {fy + 3} 9 water", 0.6)
    drop("iron_block", 0.6, fy + 4.2, 8.6)
    drop("feather", 1.4, fy + 4.2, 9.4)
    op.pump(6)
    iron, feather = data("item", "iron_block", "Pos"), data("item", "feather", "Pos")
    expect(iron and iron[1] < fy + 0.1 and feather and feather[1] > fy + 3, f"iron sinks, a feather swims ({iron}, {feather})")
    clear()

    # A bubble column goes on lifting what is heavy.
    op.run(f"fill 3 {fy} 7 5 {fy + 4} 9 glass")
    op.run(f"fill 4 {fy + 1} 8 4 {fy + 4} 8 water")
    op.run(f"setblock 4 {fy} 8 soul_sand", 1.5)
    drop("iron_block", 4.5, fy + 1.2, 8.5)
    op.pump(3)
    iron = data("item", "iron_block", "Pos")
    expect(iron and iron[1] > fy + 3.8, f"bubbles lift iron ({iron})")
    clear()

    op.run(f"setblock 8 {fy} 8 hopper", 0.3)
    drop("apple", 8.5, fy + 2, 8.5, 3)
    op.pump(1.5)
    r = "".join(op.run(f"data get block 8 {fy} 8 Items", 0.3))
    expect("apple" in r and "count: 3" in r and count("item_display") == 0, f"a hopper takes items ({r})")

    op.run("gamemode survival", 0.3)
    op.run("clear", 0.3)
    drop("diamond", 0.5, fy + 0.5, 1.2, 5, "PickupDelay:0s")
    op.pump(1)
    r = "".join(op.run("data get entity HeftOp Inventory", 0.3))
    expect("diamond" in r and "count: 5" in r and count("item_display") == 0, "walking over an item picks it up")

    # Under it, the ground goes away.
    op.run("gamemode creative", 0.2)
    op.run(f"setblock 8 {fy} 12 stone")
    drop("stick", 8.5, fy + 1.5, 12.5)
    op.pump(1.2)
    op.run(f"setblock 8 {fy} 12 air", 1.0)
    pos = data("item_display", "stick", "Pos")
    expect(pos and pos[1] < fy + 0.05, f"an item falls when its block is broken ({pos})")

    op.run("tp HeftOp 90 ~ 0", 1.0)
    r = "".join(op.run("data get entity @e[type=item,limit=1]", 0.4))
    expect("stick" not in r or "seen_by" not in r, "far from everybody it is the game's own again")
    op.run("tp HeftOp 0.5 ~ 0.5", 1.5)
    expect(count("item_display") == 1, "and lies there again for who comes back")

    op.run("kill @e[type=item_display]", 1.6)
    expect(count("item_display") == 1, "what is shown of it comes back when something takes it away")

    said = op.run("plugins off heft", 1.5)
    for _ in range(40):  # (With all plugins it takes some seconds.)
        if any("Stopped" in c for c in said):
            break
        said = op.run("plugins", 1.0) + op.chat
    r = "".join(op.run("data get entity @e[type=item,limit=1]", 0.4))
    expect("stick" in r and "seen_by" not in r and count("item_display") == 0, "without the plugin the game shows it as ever")
    op.run("plugins on heft", 1.5)
    clear()

    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


if __name__ == "__main__":
    main()
