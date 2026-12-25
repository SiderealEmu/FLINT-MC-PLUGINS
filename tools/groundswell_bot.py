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

With `weather` after the outdir it runs with the real tempest.wasm in plugins/ as well (its config.toml saying
`minutes_between = 1000`, or storms of its own come by), and looks only at how the sea follows its
wind (twelve minutes). Run it whenever one of the two changes what it says or hears.

It takes about three minutes. It needs a Flint that shows a player 65536 blocks at once.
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
BLOCK_UPDATE, LEVEL_CHUNK, SECTION_BLOCKS_UPDATE, SET_ENTITY_MOTION = 9, 47, 87, 104
AIR, WATER, HALF = 0, 89, 93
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


class Shown:
    """The blocks a client was told of since it joined."""

    def __init__(self, op):
        self.chunks, self.told, self.bytes, self.pushes = {}, 0, 0, 0
        was = op.on_packet

        def on_packet(pid, data):
            if op.state == "play":
                self.hear(pid, data)
            return was(pid, data)

        op.on_packet = on_packet

    def hear(self, pid, d):
        if pid == BLOCK_UPDATE:
            v = int.from_bytes(d[:8], "big")
            x, y, z = v >> 38, v & 0xFFF, v >> 12 & 0x3FFFFFF
            self.put(x - (x >> 25 << 26), y - (y >> 11 << 12), z - (z >> 25 << 26), javabot.rvi(d, 8)[0])
            self.bytes += len(d)
        elif pid == SECTION_BLOCKS_UPDATE:
            v = int.from_bytes(d[:8], "big")
            x, z, y = v >> 42, v >> 20 & 0x3FFFFF, v & 0xFFFFF
            x, z, y = x - (x >> 21 << 22), z - (z >> 21 << 22), y - (y >> 19 << 20)
            n, i = javabot.rvi(d, 8)
            for _ in range(n):
                v, i = javabot.rvi(d, i)
                self.put(x * 16 + (v >> 8 & 15), y * 16 + (v & 15), z * 16 + (v >> 4 & 15), v >> 12)
            self.bytes += len(d)
        elif pid == LEVEL_CHUNK:
            # All of it is as it says again.
            x, z = (int.from_bytes(d[i : i + 4], "big", signed=True) for i in (0, 4))
            self.chunks.pop((x, z), None)
        elif pid == SET_ENTITY_MOTION and d[javabot.rvi(d, 0)[1] :] != b"\0":
            # (No speed at all is a single 0.)
            self.pushes += 1

    def put(self, x, y, z, state):
        self.chunks.setdefault((x >> 4, z >> 4), {})[x, y, z] = state
        self.told += 1

    def at(self, x, y, z):
        return self.chunks.get((x >> 4, z >> 4), {}).get((x, y, z), WATER if y <= SEA else AIR)

    def high(self, x, z):
        """How many blocks over the still sea the water stands at a place for this client. (Water of
        level 4 fills half its block.)"""
        for up in range(13, -9, -1):
            state = self.at(x, SEA + up, z)
            if state in (WATER, HALF):
                return up if state == WATER else up - 0.5
        return -9


def heights(op, sea, x, secs=16):
    """The lowest and the highest water round a place in that time, and the foam there."""
    seen = []
    for _ in range(secs):
        op.pump(1)
        seen += [sea.high(x + dx, 400 + dz) for dx in range(-40, 41, 4) for dz in range(-40, 41, 4)]
    foam = sum(1 for of in sea.chunks.values() for p, state in of.items() if state not in (AIR, WATER, HALF) and p[1] > SEA and abs(p[0] - x) < 60 and abs(p[2] - 400) < 60)
    return min(seen), max(seen), foam


def weather():
    """The sea and the weather plugin, both real: what one tells is what the other hears."""
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    op = join(NAME, sys.argv[4])
    sea = Shown(op)
    for c in ("gamemode creative", "time set 6000", "gamerule advance_time false", "tempest end", "tempest wind 30", "tp @s 400 20 400"):
        op.run(c, 0.4)
    op.pump(110)  # (The sea takes up to two minutes to follow whatever was before.)
    low, top, _ = heights(op, sea, 400)
    usual = top - low
    expect(5 <= usual <= 9, f"a usual wind makes waves ({low} to {top})")
    op.run("tempest wind 0", 1)
    op.pump(130)
    low, top, foam = heights(op, sea, 400)
    expect(top - low <= 1 and foam == 0, f"without wind the sea is flat ({low} to {top}, foam {foam})")
    op.run("tempest make thunderstorm 8 300", 1)
    op.pump(100)
    low, top, foam = heights(op, sea, 400)
    expect(top - low > usual + 2 and foam > 50, f"in a storm it is high, with foam ({low} to {top}, foam {foam})")
    op.run("tp @s 1400 20 400", 1)
    op.pump(25)
    low, top, foam = heights(op, sea, 1400)
    expect(top - low <= 1, f"beside the storm it is as flat as before ({low} to {top}, foam {foam})")
    op.run("tp @s 400 20 400", 1)
    op.run("tempest end", 1)
    op.pump(150)
    low, top, foam = heights(op, sea, 400)
    expect(top - low <= 2 and foam == 0, f"after the storm it lies down ({low} to {top}, foam {foam})")
    op.run("tempest make tornado 6 150", 1)
    op.pump(100)
    low, top, foam = heights(op, sea, 400)
    expect(top - low > usual + 2, f"round a tornado it is high ({low} to {top}, foam {foam}; {' '.join(op.run('tempest', 0.6))})")
    op.run("tempest end", 1)
    op.run("tempest wind auto", 0.5)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join(NAME, out)
    sea = Shown(op)
    op.run("gamemode creative", 0.3)
    op.run("weather clear", 0.2)
    op.run("time set 6000", 0.2)
    op.run(f"fill {-ISLE} {SEA - 2} {-ISLE} {ISLE} {SEA + 1} {ISLE} minecraft:stone", 0.5)
    op.run("tp @s 0 20 0", 1.0)
    op.pump(28)

    isle = [(x, z) for x in range(-ISLE, ISLE + 1) for z in range(-ISLE, ISLE + 1)]
    expect(all(sea.at(x, SEA + up, z) != WATER for x, z in isle for up in range(1, 9)), "no wave comes over the island")

    # Far out.
    op.run("tp @s 400 20 400", 1.0)
    op.pump(18)
    there = [(400 + x, 400 + z) for x in range(-64, 65, 4) for z in range(-64, 65, 4)]
    seen = []
    told, size = sea.told, sea.bytes
    for _ in range(30):
        op.pump(1)
        seen.append([sea.high(x, z) for x, z in there])
    print(f"     {(sea.told - told) / 30:.0f} blocks and {(sea.bytes - size) / 30000:.1f} kB a second before packing")
    low, top = min(map(min, seen)), max(map(max, seen))
    expect(-4 <= low <= -3 and 3 <= top <= 5, f"far out there are crests and troughs ({low} to {top})")
    moves = sum(len(set(w)) > 1 for w in zip(*seen))
    expect(moves > 0.99 * len(there), f"the water goes up and down everywhere ({moves} of {len(there)})")
    steps = [abs(sea.high(x, z) - sea.high(x + 1, z)) for x in range(370, 430) for z in range(370, 430, 3)]
    whole = sum(s > 0.5 for s in steps)
    expect(max(steps) <= 1.5 and whole < len(steps) / 20, f"near a player it rises by half blocks ({max(steps)}, {whole} of {len(steps)} by more)")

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
    expect(low > STILL - 5, f"and do not sink ({low - STILL:.2f})")

    op.run("kill @e[type=minecraft:oak_boat]", 0.3)
    # A boat somebody rows is moved by their own game, which has to be told.
    op.run(f'summon minecraft:oak_boat 100 {SEA + 1} 104 {{Tags:["mine"]}}', 0.3)
    op.run("tp @s 100 1 104", 0.4)
    op.run("ride @s mount @e[tag=mine,limit=1]", 0.4)
    before = sea.pushes
    op.pump(25)
    expect(sea.pushes - before > 50, f"a rowed boat is thrown up by the waves ({sea.pushes - before} pushes)")
    stays = "vehicle" in " ".join(op.run("execute on vehicle run say vehicle", 0.5))
    expect(stays, "and who rows it stays in it")
    op.run("ride @s dismount", 0.3)
    op.run("kill @e[type=minecraft:oak_boat]", 0.3)

    # A storm builds up, with foam on the crests: in the block over their water.
    # (Far out, as the sea stays lower near the island.)
    op.run("tp @s 400 20 400", 0.5)
    op.run("weather thunder", 25)
    tops = [heights(op, sea, 400, 1)[1] for _ in range(12)]
    expect(max(tops) >= 5.5, f"in a storm the waves are higher ({max(tops)})")
    foam = {p for of in sea.chunks.values() for p, state in of.items() if state not in (AIR, WATER, HALF) and p[1] > SEA and max(abs(p[0]), abs(p[2])) > ISLE + 1}
    lies = sum(sea.at(x, y - 1, z) in (WATER, HALF) for x, y, z in foam)
    expect(len(foam) > 50 and lies > 0.98 * len(foam), f"foam lies on the high crests ({lies} of {len(foam)})")
    op.run("weather clear", 0.5)
    op.run("tp @s 100 20 100", 10)

    # The switch.
    def flat():
        return sum(1 for of in sea.chunks.values() for (x, y, z), state in of.items() if abs(x - 100) < 90 and abs(z - 100) < 90 and (state in (AIR, HALF) if y <= SEA else state != AIR and y < SEA + 14 and max(abs(x), abs(z)) > ISLE + 1))

    before = flat()
    r = " ".join(op.run("waves off", 1.5))
    expect("flat for you" in r and before > 3000 and flat() == 0, f"/waves off shows the sea as it is ({before}, then {flat()})")
    expect("You see waves" in " ".join(op.run("waves", 4)) and flat() > 3000, "/waves brings them back")

    # Nobody at sea: no waves.
    op.run("tp @s 100 250 100", 2)
    expect(flat() == 0, f"high over the sea there are none ({flat()})")
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


weather() if sys.argv[5:] == ["weather"] else main()
