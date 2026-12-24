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

    waves = places(op, WAVE)
    expect(len(waves) >= 20, f"there are waves round a player at sea ({len(waves)})")
    expect(all(w[0] % 1 == 0 and w[2] % 1 == 0 for w in waves), "they stand on the grid of blocks")
    clear = [w for w in waves if max(abs(w[0]), abs(w[2])) < ISLE + 6]
    expect(not clear, f"none lies on the island ({clear})")
    def ranks_of(who):
        """The sizes of the waves that `who` names, and how many pieces have each."""
        found = {}
        for t in op.run(f"execute as {who} run data get entity @s item", 0.8):
            for r in re.findall(r"groundswell:[a-z]+_(\d)_", t)[:1]:
                found[int(r)] = found.get(int(r), 0) + 1
        return found

    ranks = ranks_of(WAVE)
    near = ranks_of(WAVE.replace("]", ",x=0,y=0,z=0,distance=..26]"))
    expect(ranks and max(ranks) >= 2, f"there are high ones and low ones ({ranks})")
    expect(all(r <= 1 for r in near), f"near the island there are only low ones ({near})")

    a = places(op, WAVE, 0.3)
    op.pump(3)
    b = places(op, WAVE, 0.3)
    expect(set(a) != set(b), "they move")

    # The water of the world stays as it is.
    flat = op.run(f"execute if blocks 40 {SEA - 1} 40 70 {SEA} 70 40 {SEA - 3} 40 all", 0.4)
    expect(any("passed" in t for t in flat), "the world's water does not change")

    # An empty boat.
    op.run("tp @s 100 6 100", 1.0)
    op.pump(5)
    for i in range(12):
        op.run(f'summon minecraft:oak_boat {78 + i * 4} {SEA + 1} 100 {{Tags:["empty"]}}', 0.1)
    top, low = -99.0, 99.0
    for _ in range(40):
        for p in places(op, "@e[tag=empty]", 0.3):
            top, low = max(top, p[1]), min(low, p[1])
    expect(top > STILL + 0.5, f"empty boats go up on the waves ({top - STILL:.2f})")
    expect(low > STILL - 1.0, f"and do not sink ({low - STILL:.2f})")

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
    expect(len(pushes) > 5, f"a rowed boat is thrown up by the waves ({len(pushes)} pushes)")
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
    expect("flat for you" in r and sum(gone) >= here * 0.6, f"/waves off takes them from sight ({sum(gone)} of {here})")
    expect("You see waves" in " ".join(op.run("waves", 0.8)), "/waves brings them back")

    # Nobody there: no waves.
    op.run("tp @s 100 250 100", 0.5)
    op.pump(10)
    left = count(op, WAVE)
    expect(left == 0, f"without anybody near there are none ({left})")
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
