#!/usr/bin/env python3
"""End-to-end test of the Earshot plugin on a real Flint server, with Flint's own scripted Java client:
what sounds a player's game is told to play. The server runs in offline mode on a flat creative world
with earshot.wasm in plugins/, ops.json naming EarOp and EarTwo at level 4 (tools/earshot_bot.py ops) and
allow_flight = true.

    python3 tools/earshot_bot.py <flint tools folder> <host> <port> <outdir>

It takes about half a minute.
"""

import json
import math
import os
import sys

NAMES = ["EarOp", "EarTwo"]

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    def offline(name):
        h = bytearray(hashlib.md5(f"OfflinePlayer:{name}".encode()).digest())
        h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
        return str(uuid.UUID(bytes=bytes(h)))

    print(json.dumps([{"uuid": offline(n), "name": n, "level": 4, "bypassesPlayerLimit": False} for n in NAMES]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
Y = -60  # the first air over the flat ground
BLOCKS = 4  # the volume slider


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def main():
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    op, two = (join(n, sys.argv[4]) for n in NAMES)

    def both(secs):
        for _ in range(max(1, round(secs / 0.1))):
            op.pump(0.05)
            two.pump(0.05)

    def run(*commands, wait=0.6):
        for c in commands:
            op.run(c, 0.1)
        both(wait)

    def heard(command, what, wait=0.8):
        """Of that sound, what each of the two is told: how loud at the ear, and from where."""
        op.sounds.clear(), two.sounds.clear()
        run(command, wait=wait)
        return [[(round(v * max(0, 1 - math.dist(at, (b.pos[0], b.pos[1] + 1.62, b.pos[2])) / 16), 3), at) for n, src, at, v, *_ in b.sounds if what in n and src == BLOCKS] for b in (op, two)]

    chest = lambda: heard(f"playsound minecraft:block.chest.open block @a 0.5 {Y + 1} 8.5 1 1", "chest.open")
    run("gamemode creative @a", "gamerule spawn_mobs false", "gamerule advance_time false", "kill @e[type=!player]", "clear @a", f"tp EarOp 0.5 {Y} 0.5", f"tp EarTwo 1.5 {Y} 5.5", wait=2)
    chest()
    both(1)

    a, b = chest()
    expect(len(a) == len(b) == 1 and a[0][1] == (0.5, Y + 1, 8.5) == b[0][1], f"in the open both hear it as ever ({a}, {b})")
    open_ = a[0][0]
    run(f"fill -20 {Y} 3 20 {Y + 9} 4 stone", wait=1.8)
    a, b2 = chest()
    expect(len(a) == 1 and 0 < a[0][0] < open_ * 0.6 and b2 == b, f"behind the wall it is quieter, beside the source as ever ({a}, {b2})")
    wall = a[0][0]
    run(f"fill 4 {Y} 3 5 {Y + 2} 4 air", wait=1.8)
    a, _ = chest()
    expect(len(a) == 1 and a[0][1][0] > 2 and wall < a[0][0] < open_, f"through an opening it comes from there ({a})")
    run(f"fill -20 {Y} 3 20 {Y + 9} 4 stone", wait=1.8)
    # A real sound: somebody else puts a block down.
    a, b = heard(f"execute as EarTwo at @s run summon creeper 0.5 {Y} 8.5 {{ignited:1b,Fuse:1,ExplosionRadius:0}}", "explode")
    rumble = [n for n, *_ in op.sounds if n.startswith("earshot:rumble")]
    expect(len(a) == len(b) == 1 and a[0][0] < b[0][0] and len(rumble) == 2, f"a blast is heard once, quieter behind the wall, and rumbles on ({a}, {b}, {rumble})")
    run("earshot")
    a, _ = chest()
    expect(len(a) == 1 and a[0][1] == (0.5, Y + 1, 8.5) and a[0][0] == open_, f"who switches it off hears the game's own ({a})")
    run("earshot", f"fill -20 {Y} 3 20 {Y + 9} 4 air", f"fill -14 {Y - 1} -14 15 {Y + 12} 15 stone", f"fill -13 {Y} -13 14 {Y + 11} 14 air", wait=3.5)
    a, b = chest()
    expect(len(a) == 4 and all(x[0] > y[0] for x, y in zip(a, a[1:])) and len(b) == 4, f"a hall echoes, softer and softer ({[x[0] for x in a]}, {[x[0] for x in b]})")
    run(f"fill -14 {Y - 1} -14 15 {Y + 12} 15 air", f"fill -14 {Y - 1} -14 15 {Y - 1} 15 grass_block")
    print("ALL PASS" if all(RESULTS) else f"{RESULTS.count(False)} FAILED")
    sys.exit(not all(RESULTS))


main()
