#!/usr/bin/env python3
"""End-to-end test of the Tempest plugin on a real Flint server, with Flint's own scripted Java client:
what a storm does to a player and to the land. The server runs in offline mode on a flat world with
tempest.wasm in plugins/, ops.json naming StormOp at level 4 (tools/tempest_bot.py ops) and
allow_flight = true.

    python3 tools/tempest_bot.py <flint tools folder> <host> <port> <outdir>

It takes about six minutes.
"""

import json
import os
import re
import sys

NAME = "StormOp"

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(f"OfflinePlayer:{NAME}".encode()).digest())
    h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": NAME, "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
Y = -60  # the first air over the flat ground
FAR = 300  # away from the spawn, which the tornado spares


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def main():
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    op = join(NAME, sys.argv[4])

    def run(*commands, wait=0.4):
        said = []
        for c in commands:
            said += op.run(c, 0.25)
        op.pump(wait)
        return " | ".join(str(s) for s in said)

    def number(what):
        found = re.findall(r"-?\d+(?:\.\d+)?", run(what).rsplit(":", 1)[-1])
        return float(found[-1]) if found else None

    def count(kind, blocks, height=12):
        """How many of a kind of block there are around the place."""
        n = number(f"fill {FAR - blocks} {Y} {FAR - blocks} {FAR + blocks} {Y + height} {FAR + blocks} structure_void replace {kind}")
        run(f"fill {FAR - blocks} {Y} {FAR - blocks} {FAR + blocks} {Y + height} {FAR + blocks} {kind} replace structure_void")
        return int(n or 0)

    run("gamerule spawn_mobs false", "gamerule advance_time false", "time set 6000", "tempest end", "difficulty normal", "gamerule natural_health_regeneration false", f"gamemode survival {NAME}", f"clear {NAME}", "kill @e[type=!player]")
    run(f"tp {NAME} {FAR}.5 {Y} {FAR}.5", wait=2.0)
    op.pos = [FAR + 0.5, Y, FAR + 0.5]

    said = run("tempest")
    expect("Clear-weather wind" in said, f"/tempest tells of the wind ({said})")

    # Rain is where the storm is and nowhere else.
    run("tempest make rain 5 60", wait=32.0)  # (The sky darkens first.)
    raining = 'execute if predicate {type:"minecraft:weather_check",raining:true}'
    expect("passed" in run(raining).lower(), "it rains")
    run(f"setblock {FAR + 2} {Y} {FAR} cauldron", f"setblock {FAR + 4} {Y - 1} {FAR} farmland", "setblock 0 -61 0 farmland")
    run("tempest end", wait=1.0)

    # A blizzard freezes, and leather helps.
    run("tempest make blizzard 3 120", wait=26.0)
    cold = number(f"data get entity {NAME} TicksFrozen")
    expect(cold and cold > 60, f"a blizzard freezes whoever stands in the open ({cold})")
    run(f"item replace entity {NAME} armor.feet with leather_boots", wait=1.5)
    warm = number(f"data get entity {NAME} TicksFrozen")
    expect(warm is not None and warm < cold, f"leather boots help ({cold}, {warm})")
    run("tempest end", f"clear {NAME}", f"effect give {NAME} instant_health 1 5", wait=1.0)

    # Hail hurts, a helmet helps.
    run("tempest make hail 3 120", wait=16.0)
    before = number(f"data get entity {NAME} Health")
    op.pump(12.0)
    after = number(f"data get entity {NAME} Health")
    expect(after < before, f"hail hurts ({before}, {after})")
    run(f"item replace entity {NAME} armor.head with iron_helmet", wait=1.5)
    before = number(f"data get entity {NAME} Health")
    op.pump(12.0)
    after = number(f"data get entity {NAME} Health")
    expect(after == before, f"not through a helmet ({before}, {after})")
    run("tempest end", wait=1.0)

    # The vane shows the wind as redstone.
    run(f"setblock {FAR + 3} {Y} {FAR + 3} tempest:weather_vane", f"setblock {FAR + 4} {Y} {FAR + 3} redstone_wire", "tempest wind 100", wait=14.0)
    power = [n for n in range(16) if "passed" in run(f"execute if block {FAR + 4} {Y} {FAR + 3} redstone_wire[power={n}]", wait=0).lower()]
    expect(power and power[0] >= 13, f"a weather vane gives power by the wind ({power})")
    arrow = run(f"execute as @e[type=item_display,x={FAR + 3},y={Y},z={FAR + 3},distance=..2] run data get entity @s Rotation")
    expect("Rotation" in arrow or "entity data" in arrow, f"its arrow is there ({arrow[:90]})")
    run(f"advancement revoke {NAME} only tempest:vane", wait=0.5)
    op.use_on(FAR + 4, Y - 1, FAR + 4)
    op.pump(0.7)
    told = "passed" in run(f"execute if entity @a[name={NAME},advancements={{tempest:vane=true}}]").lower()
    op.use_on(FAR + 3, Y, FAR + 3)
    op.pump(1.0)
    expect(not told and "passed" in run(f"execute if entity @a[name={NAME},advancements={{tempest:vane=true}}]").lower(), "a click on it is answered, one beside it is not")
    run(f"setblock {FAR + 3} {Y} {FAR + 3} air", wait=1.0)
    left = run(f"execute if entity @e[type=item_display,x={FAR + 3},y={Y},z={FAR + 3},distance=..2]")
    expect("passed" not in left.lower(), f"and gone with it ({left[:90]})")
    run(f"setblock {FAR + 3} {Y} {FAR + 3} tempest:barometer", "tempest make thunderstorm 3 200", wait=16.0)
    expect("passed" in run(f"execute if block {FAR + 3} {Y} {FAR + 3} tempest:barometer[says=storm]").lower(), "a barometer knows a storm")
    run("tempest end", "tempest wind 0", f"setblock {FAR + 3} {Y} {FAR + 3} air", wait=2.0)

    # A tornado takes a wooden house, and leaves stone and chests.
    run(f"gamemode creative {NAME}", f"fill {FAR - 40} {Y} {FAR + 14} {FAR + 13} {Y} {FAR + 40} oak_planks", f"fill {FAR - 40} {Y} {FAR - 40} {FAR + 40} {Y} {FAR + 13} oak_planks", f"setblock {FAR} {Y + 1} {FAR} chest", f"fill {FAR + 14} {Y} {FAR + 14} {FAR + 30} {Y} {FAR + 30} iron_block")
    planks, iron = count("oak_planks", 40, 1), count("iron_block", 40, 1)
    # It goes where it likes, so pigs stand all around.
    pigs = [f"summon pig {FAR + x} {Y + 1} {FAR + z} {{Tags:[flier]}}" for x in (-16, 0, 8, 16) for z in (-16, 4, 16)]
    run(*pigs, "tempest make tornado 3 90")
    high, rings = Y, 0
    for _ in range(75):
        op.pump(1.0)
        y = re.findall(r"(-?\d+\.\d+)d", run(f"execute positioned {FAR} {Y + 200} {FAR} run data get entity @e[tag=flier,limit=1,sort=nearest] Pos", wait=0))
        if len(y) > 1:
            high = max(high, float(y[1]))
        rings = max(rings, int(number(f"execute positioned {FAR} {Y} {FAR} if entity @e[type=item_display,distance=..150]") or 0))
    left, iron_left = count("oak_planks", 40, 1), count("iron_block", 40, 1)
    expect(rings >= 14, f"a tornado's funnel stands there ({rings})")
    expect(left < planks - 100, f"it tears up planks ({planks}, {left})")
    expect(iron_left == iron, f"and not iron ({iron}, {iron_left})")
    expect("passed" in run(f"execute if block {FAR} {Y + 1} {FAR} chest").lower(), "nor a chest")
    expect(high > Y + 5, f"it lifts a pig ({high - Y})")
    run("tempest end", wait=26.0)
    run("kill @e[type=item]", wait=1.0)  # (Heft shows them as displays.)
    gone = run(f"execute positioned {FAR} {Y} {FAR} if entity @e[type=item_display,distance=..150]")
    expect("passed" not in gone.lower(), f"it is gone at the end ({gone[:80]})")

    # Round the world's spawn all stays as it is, animals too.
    run(f"tp {NAME} 0.5 {Y} 0.5", "kill @e[tag=flier]", wait=2.0)
    op.pos = [0.5, Y, 0.5]
    run(f"fill -20 {Y} -20 20 {Y} 20 oak_planks", *(f"summon pig {x} {Y + 1} {x} {{Tags:[homely]}}" for x in (-8, 0, 8)), "tempest make tornado 3 90")
    high, rings = Y, 0
    for _ in range(60):
        op.pump(1.0)
        y = re.findall(r"(-?\d+\.\d+)d", run(f"execute positioned 0 {Y + 200} 0 run data get entity @e[tag=homely,limit=1,sort=nearest] Pos", wait=0))
        if len(y) > 1:
            high = max(high, float(y[1]))
        rings = max(rings, int(number(f"execute positioned 0 {Y} 0 if entity @e[type=item_display,distance=..150]") or 0))
    whole = number(f"fill -20 {Y} -20 20 {Y} 20 structure_void replace oak_planks")
    expect(rings >= 14 and whole == 41 * 41 and high < Y + 4, f"a place that is spared stays whole ({rings}, {whole}, {high - Y})")
    run("tempest end", f"fill -20 {Y} -20 20 {Y} 20 air", wait=1.0)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


if __name__ == "__main__":
    main()
