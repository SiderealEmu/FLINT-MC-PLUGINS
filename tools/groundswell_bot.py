#!/usr/bin/env python3
"""End-to-end test of the Groundswell plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with groundswell.wasm in plugins/ (tidewright.wasm may be there
too), ops.json naming WaveOp at level 4 (tools/groundswell_bot.py ops), allow_flight = true, and a
flat world that is a sea of 60 blocks:

    level_type = "flat"
    generator_settings = '{"layers":[{"block":"minecraft:bedrock","height":1},{"block":"minecraft:sand","height":3},{"block":"minecraft:water","height":60}],"biome":"minecraft:deep_ocean"}'

plugins/groundswell/config.toml has to say `sea_level = -1`.

    python3 tools/groundswell_bot.py <flint tools folder> <host> <port> <outdir>

It takes about a minute. Rowing needs a Flint that lets plugins throw a boat somebody steers.
"""

import json
import os
import re
import sys

NAME = "WaveOp"

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(f"OfflinePlayer:{NAME}".encode()).digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": NAME, "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
SEA = -1
STILL = SEA + 8 / 9
WAVE = "@e[type=minecraft:item_display,tag=groundswell]"
# How the four blocks of each shape stand to each other (tools/groundswell/gen.py), for a piece one block
# wide whose blocks are half as wide: over its place, by whether they are the west and the north ones.
SHAPES = [lambda e, s: 0, lambda e, s: (2 * e - 1) / 16, lambda e, s: (4 * e - 2) / 16, lambda e, s: 2 * (e + s - 1) / 16]
SET_ENTITY_MOTION, REMOVE_ENTITIES = 104, 79
# An island in the sea, x and z from -ISLE to ISLE.
ISLE = 6


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def places(op, who, secs=0.8):
    """Where all entities that `who` names are."""
    lines = op.run(f"execute as {who} run data get entity @s Pos", secs)
    return [tuple(float(v) for v in re.findall(r"(-?[\d.]+(?:E-?\d+)?)d", t)) for t in lines if "entity data" in t]


def count(op, who):
    m = re.search(r"Count: (\d+)", " ".join(op.run(f"execute if entity {who}", 0.3)))
    return int(m.group(1)) if m else 0


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join(NAME, out)
    op.run("gamemode creative", 0.3)
    op.run("weather clear", 0.2)
    op.run("time set 6000", 0.2)
    op.run(f"fill {-ISLE} {SEA - 2} {-ISLE} {ISLE} {SEA + 1} {ISLE} minecraft:stone", 0.5)
    op.run("tp @s 0 20 0", 1.0)
    op.pump(28)

    def tiles():
        """Each block of water that is shown: x and z of its corner, how wide it is, and how high it is going to be."""
        what = {}
        # A thousand answers take the bot a while to read. They are all there once the next command is answered.
        told = list(op.run(f"execute as {WAVE} run data get entity @s", 0.5)) + list(op.run("execute if entity @s", 0.3))
        for _ in range(40):
            if any("Test passed" in t for t in told[-3:]):
                break
            op.pump(0.3)
            told += op.chat
            op.chat.clear()
        for t in told:
            at = re.search(r"Pos: \[(-?[\d.E-]+)d, (-?[\d.E-]+)d, (-?[\d.E-]+)d\]", t)
            of = re.search(r"groundswell:(?:mild|warm|cold)(\d+)", t)
            turn = re.search(r"Rotation: \[(-?[\d.E-]+)f", t)
            up = re.search(r"translation: \[-?[\d.E-]+f, (-?[\d.E-]+)f", t)
            size = re.search(r"scale: \[(-?[\d.E-]+)f", t)
            if not (at and of and turn and up and size):
                continue
            x, y, z = (float(v) for v in at.groups())
            wide, shape, quarters = float(size[1]), int(of[1]) % 4, round(float(turn[1]) / 90) % 4
            for e in (0, 1):
                for so in (0, 1):
                    # A quarter turn takes the east to the south.
                    a, b = 2 * e - 1, 2 * so - 1
                    for _ in range(quarters):
                        a, b = -b, a
                    corner = (x + (a - 1) * wide / 4, z + (b - 1) * wide / 4)
                    what[corner] = (wide / 2, y + float(up[1]) - STILL + SHAPES[shape](e, so) * wide)
        return what

    def over(sea, x, z):
        """How high the shown sea stands at a place, None where none is shown."""
        for wide in (1, 2, 4):
            found = sea.get((x // wide * wide, z // wide * wide))
            if found and found[0] == wide:
                return found[1]
        return None

    sea = tiles()
    expect(len(sea) >= 2000, f"the sea round a player is made of blocks ({len(sea)})")
    expect({w for w, _ in sea.values()} == {1, 2, 4}, "those near the player are one block wide")
    isle = [(x, z) for x in range(-ISLE, ISLE + 1, 2) for z in range(-ISLE, ISLE + 1, 2)]
    flood, seen = -9.0, []
    for _ in range(6):
        op.pump(2)
        now = tiles()
        flood = max([flood] + [h for h in (over(now, x, z) for x, z in isle) if h is not None])
        seen.append(now)
    expect(flood <= 0.0, f"it does not come over the island ({flood:.2f})")

    # Far out.
    op.run("tp @s 400 20 400", 1.0)
    op.pump(18)
    sea = tiles()
    there = [over(sea, 400 + x, 400 + z) for x in range(-72, 73, 6) for z in range(-72, 73, 6) if x * x + z * z < 72**2]
    expect(all(h is not None for h in there), f"it has no holes ({sum(h is None for h in there)} of {len(there)})")
    shown = [h or 0 for h in there]
    expect(min(shown) > 0 and max(shown) > 3, f"far out none of it lies flat ({min(shown):.2f} to {max(shown):.2f})")

    seen = []
    for _ in range(9):
        op.pump(0.5)
        seen.append(tiles())
    ways = [[h for h in (over(now, 400 + x, 400 + z) for now in seen) if h is not None] for x in range(-60, 61, 12) for z in range(-60, 61, 12)]
    least = min(max(w) - min(w) for w in ways)
    expect(least > 0.3, f"every block goes up and down ({least:.2f} at least)")

    # The water of the world stays as it is.
    flat = op.run(f"execute if blocks 380 {SEA - 1} 380 410 {SEA} 410 380 {SEA - 3} 380 all", 1.0)
    expect(any("passed" in t for t in flat), f"the world's water does not change ({' '.join(flat)[-80:]})")

    # An empty boat.
    op.run("tp @s 100 6 100", 1.0)
    op.pump(12)
    for i in range(12):
        op.run(f'summon minecraft:oak_boat {78 + i * 4} {SEA + 1} 100 {{Tags:["empty"]}}', 0.1)
    top, low = -99.0, 99.0
    for _ in range(40):
        for p in places(op, "@e[tag=empty]", 0.3):
            top, low = max(top, p[1]), min(low, p[1])
    expect(top > STILL + 1.5, f"empty boats go up on the waves ({top - STILL:.2f})")
    expect(low > STILL - 0.6, f"and do not sink ({low - STILL:.2f})")

    op.run("kill @e[type=minecraft:oak_boat]", 0.3)
    # A boat somebody rows is moved by their own game, which has to be told.
    pushes = []
    was = op.on_packet

    def on_packet(pid, data):
        if pid == SET_ENTITY_MOTION:
            # (No speed at all is a single 0.)
            if data[javabot.rvi(data, 0)[1] :] != b"\0":
                pushes.append(pid)
        return was(pid, data)

    op.on_packet = on_packet
    op.run(f'summon minecraft:oak_boat 100 {SEA + 1} 104 {{Tags:["mine"]}}', 0.3)
    op.run("tp @s 100 1 104", 0.4)
    op.run("ride @s mount @e[tag=mine,limit=1]", 0.4)
    pushes.clear()
    op.pump(25)
    expect(len(pushes) > 50, f"a rowed boat is thrown up by the waves ({len(pushes)} pushes)")
    op.run("ride @s dismount", 0.3)
    op.run("kill @e[type=minecraft:oak_boat]", 0.3)

    # The switch.
    op.run("tp @s 100 20 100", 0.5)
    gone = []

    def on_removed(pid, data):
        if pid == REMOVE_ENTITIES:
            gone.append(javabot.rvi(data, 0)[0])
        return on_packet(pid, data)

    op.on_packet = on_removed
    here = count(op, WAVE)
    r = " ".join(op.run("waves off", 1.5))
    expect("flat for you" in r and sum(gone) >= here * 0.8, f"/waves off takes them from sight ({sum(gone)} of {here})")
    expect("You see waves" in " ".join(op.run("waves", 0.8)), "/waves brings them back")

    # Nobody there: no waves.
    op.run("tp @s 100 250 100", 0.5)
    op.pump(10)
    left = count(op, WAVE)
    expect(left == 0, f"without anybody near there are none ({left})")
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
