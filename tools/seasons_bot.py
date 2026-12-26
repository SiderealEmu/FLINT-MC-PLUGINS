#!/usr/bin/env python3
"""End-to-end test of the Seasons plugin on a real Flint server, with Flint's own scripted Java client:
snow and ice through a winter, crops, land without seasons, the calendar. The server runs in offline
mode on a flat creative world with seasons.wasm in plugins/ and ops.json naming YearOp at level 4
(tools/seasons_bot.py ops).

    python3 tools/seasons_bot.py <flint tools folder> <host> <port> <outdir>

It takes about a minute.
"""

import json
import sys

NAME = "YearOp"

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(f"OfflinePlayer:{NAME}".encode()).digest())
    h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": NAME, "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
Y = -60  # the first air over the flat ground
SPOTS = [(x, z) for x in range(-14, 15, 7) for z in range(-14, 15, 7) if (x, z) != (0, 0)]


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def main():
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    op = join(NAME, sys.argv[4])

    def run(*commands, wait=0.3):
        out = []
        for c in commands:
            out += op.run(c, 0.1)
        op.pump(wait)
        return " ".join(map(str, out))

    def there(x, y, z, block):
        for _ in range(20):
            said = " ".join(map(str, op.run(f"execute if block {x} {y} {z} {block}", 0.06)))
            if "Test passed" in said or "Test failed" in said:
                return "Test passed" in said
        raise SystemExit(f"no answer about {x} {y} {z}")

    def snowy():
        return sum(there(x, Y, z, "minecraft:snow") for x, z in SPOTS)

    def season(words, wait=4.0):
        # (All chunks in reach are done in some 11 s; the nearest at once.)
        return run(f"season {words}".strip(), wait=wait)

    run("gamerule spawn_mobs false", "gamerule advance_time false", "gamerule advance_weather false", "gamerule random_tick_speed 0", "weather clear", "time set 1000", f"tp {NAME} 0.5 {Y + 6} 0.5")
    said = season("", 0.2)
    expect("Spring" in said and "This land has seasons" in said, f"/season tells of spring ({said[:200]})")
    now = [p for p in SPOTS if there(p[0], Y, p[1], "minecraft:snow")]
    expect(not now, f"spring has no snow ({now})")

    # A pond, a roof of glass, a lamp, and a place without seasons.
    run(f"fill 2 {Y - 1} 2 5 {Y - 1} 5 water", f"fill -5 {Y + 3} 2 -2 {Y + 3} 5 glass", f"setblock 10 {Y} 10 torch", f"fillbiome 32 {Y - 4} 0 47 {Y + 20} 15 desert", f"setblock -10 {Y} 3 snow", f"setblock -11 {Y} 3 snow_block")
    season("set autumn 80")
    expect(snowy() == 0, "late autumn has no snow either")

    season("set winter 0")
    few = snowy()
    season("set winter 10")
    more = snowy()
    season("set winter 50", 6.0)
    expect(0 < few < more < snowy() == len(SPOTS), f"snow comes little by little ({few}, {more}, {snowy()} of {len(SPOTS)})")
    expect(there(7, Y - 1, 7, "grass_block[snowy=true]"), "grass under it is white")
    expect(there(3, Y - 1, 3, "ice"), "the pond freezes")
    expect(not there(-3, Y, 3, "snow") and there(-3, Y + 4, 3, "snow"), "it lies on a roof, not below")
    expect(not there(10, Y, 11, "snow") and there(10, Y, 7, "snow") is not None, "none by a torch")
    row = [x for x in range(24, 56, 2) if there(x, Y, 8, "snow")]
    expect(row == [24, 26, 28, 30, 48, 50, 52, 54], f"none in the desert, but beside it ({row})")
    run("weather rain", f"tp {NAME} 40.5 {Y + 6} 8.5", wait=0.5)
    said = season("", 0.2)
    expect("Winter" in said and "same all year" in said, f"the desert is the same all year ({said[-200:]})")
    run("gamerule random_tick_speed 3", "weather clear", f"tp {NAME} 0.5 {Y + 6} 0.5")

    # Crops: a field under the sky and one under glass.
    field = f"fill -5 {Y - 1} -8 5 {Y - 1} -6 farmland[moisture=7]"
    run(f"fill -6 {Y} -9 6 {Y} -5 air", field, f"fill -5 {Y} -8 5 {Y} -6 wheat[age=0]", f"fill -5 {Y + 3} 2 5 {Y + 3} 5 glass", f"fill -5 {Y - 1} 2 5 {Y - 1} 5 farmland[moisture=7]", f"fill -5 {Y} 2 5 {Y} 5 wheat[age=0]", "gamerule random_tick_speed 400", wait=4.0)
    run("gamerule random_tick_speed 0")
    young = lambda z0, z1: sum(there(x, Y, z, "wheat[age=0]") for x in range(-5, 6, 2) for z in (z0, z1))
    expect(young(-8, -6) == 12, f"wheat under the winter sky rests ({young(-8, -6)} of 12 are young)")
    expect(young(2, 5) < 12, f"and grows under glass ({young(2, 5)} of 12 are young)")
    season("set summer")
    run("gamerule random_tick_speed 400", wait=4.0)
    run("gamerule random_tick_speed 0")
    expect(young(-8, -6) < 12, f"in summer it grows outside ({young(-8, -6)} of 12 are young)")
    expect(snowy() == 0, "summer has no snow")

    season("set winter 50", 6.0)
    # By the torch, where none falls: this could be fresh snow, had nobody seen who put it there.
    run(f"tp {NAME} 8.5 {Y + 1} 10.5", f"fill 8 {Y} 9 11 {Y} 11 air", f"setblock 10 {Y} 10 torch", f"clear {NAME}", f"give {NAME} snow", wait=0.5)
    op.use_on(10, Y - 1, 11)
    op.pump(0.5)
    placed = there(10, Y, 11, "snow")
    run(f"tp {NAME} 0.5 {Y + 6} 0.5")
    season("set spring 0")
    some = snowy()
    season("set spring 50", 6.0)
    expect(0 < some < len(SPOTS) and snowy() == 0, f"it melts little by little ({some}, {snowy()})")
    expect(there(7, Y - 1, 7, "grass_block[snowy=false]"), "the grass is green again")
    expect(placed and there(10, Y, 11, "snow"), f"snow that a player put down stays ({placed})")
    expect(there(-10, Y, 3, "snow") and there(-11, Y, 3, "snow_block"), "snow that was there before stays")

    # The calendar.
    season("set autumn 90", 0.2)
    before = season("", 0.2)
    run("time set 0", wait=1.5)
    for _ in range(2):
        run("time set 12000", wait=1.5)
        run("time set 0", wait=1.5)
    after = season("", 0.2)
    expect("Autumn" in before and "Winter" in after, f"days go by and winter comes ({before[:80]} | {after[:80]})")
    season("set spring", 1.0)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
