#!/usr/bin/env python3
"""End-to-end test of Nightfall on a real Flint server, with Flint's own scripted Java client. The server runs in
offline mode on a flat world without structures, with nightfall.wasm in plugins/ and ops.json naming NightOp at level 4:

    python3 tools/nightfall_bot.py ops > <server folder>/ops.json
    python3 tools/nightfall_bot.py <flint tools folder> <host> <port> <outdir>

It takes about a minute.
"""
import hashlib
import json
import os
import re
import sys
import uuid

NAME = "NightOp"
if sys.argv[1] == "ops":
    h = bytearray(hashlib.md5(f"OfflinePlayer:{NAME}".encode()).digest())
    h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": NAME, "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    op = join(NAME, sys.argv[4])

    def run(*lines, wait=0.2):
        said = " | ".join(re.sub("§.", "", str(s)) for c in lines for s in op.run(c, 0.2))
        op.pump(wait)
        return said

    def number(line):
        found = re.findall(r"-?\d+(?:\.\d+)?", run(line).rsplit(":", 1)[-1])
        return float(found[-1]) if found else 0.0

    def anew():
        """Kills all until none is left (big slimes leave small ones as they die), and lets new ones come."""
        run("gamerule spawn_mobs false")
        for _ in range(5):
            run("kill @e[type=!player]", wait=1.3)
        run("gamerule spawn_mobs true", wait=15)

    def many(more=""):
        # (All of them: what kinds come is chance, and on flat land slimes fill the room at first.)
        return number(f"execute if entity @e[type=!player,type=!item,type=!experience_orb,type=!item_display,type=!block_display,type=!text_display,type=!interaction,type=!mannequin,distance=..140{more}]")

    run("difficulty normal", "gamerule advance_time false", "gamerule natural_health_regeneration false", "gamemode creative", "kill @e[type=!player]", "nightfall auto", "time set 1000")
    expect("full" in run("nightfall").lower(), "/nightfall tells of tonight and the moon")
    expect("red moon" in run("nightfall next"), "and when the next red one comes")
    run("nightfall plain", "time set 18000", wait=2)
    anew()
    plain, strong = many(), many(",tag=nightfall.red")
    expect(strong == 0, f"a usual night has usual monsters ({plain:.0f}, {strong:.0f} stronger)")
    run("nightfall red", wait=2)
    anew()
    red, strong = many(), many(",tag=nightfall.red")
    expect(red > plain * 1.25 and strong > red * 0.8, f"a red moon has more of them, and stronger ({red:.0f}, {strong:.0f} stronger)")
    run("tag @e[type=zombie,tag=nightfall.red,limit=1] add one")
    health = number("attribute @e[tag=one,limit=1] minecraft:max_health base get")
    speed = number("attribute @e[tag=one,limit=1] minecraft:movement_speed base get")
    expect(health >= 30 and 0.25 < speed < 0.27, f"half as much health again, a little faster ({health}, {speed})")

    # Blows, on a cleared field.
    run("gamerule spawn_mobs false", "kill @e[type=!player,tag=!one]", "gamemode survival", "effect clear @s", "data merge entity @e[tag=one,limit=1] {NoAI:1b,active_effects:[]}", "summon zombie ~8 ~ ~8 {NoAI:1b,Tags:[two]}")
    lost = []
    for who in ("two", "one"):
        run("effect give @s instant_health 1 5", wait=0.7)
        was = number("data get entity @s Health")
        run(f"damage @s 6 minecraft:mob_attack by @e[tag={who},limit=1]", wait=0.7)
        lost.append(was - number("data get entity @s Health"))
    expect(abs(lost[0] - 6) < 0.1 and abs(lost[1] - 7.98) < 0.1, f"its blows are a third harder ({lost})")

    run("xp set @s 0 levels", "xp set @s 0 points", "tp @e[tag=one] @s", "damage @e[tag=one,limit=1] 500 minecraft:player_attack by @s", wait=3)
    got = number("xp query @s points") + 7 * number("xp query @s levels")
    expect(got >= 9, f"and it leaves twice the experience ({got})")
    run("nightfall auto", "gamerule spawn_mobs true", "gamemode creative", "time set 1000", wait=1.5)
    expect("usual" not in run("nightfall bright") and "bright" in run("nightfall"), "a bright night can be asked for")

    # A bed, on a usual night and on a red one.
    run("gamerule spawn_mobs false", "gamerule players_sleeping_percentage 101", "kill @e[type=!player]", "gamemode survival", "time set 18000", "tp @s 0.5 ~ 0.5", "setblock 1 ~ 0 red_bed[part=foot,facing=east]", "setblock 2 ~ 0 red_bed[part=head,facing=east]")
    y = int(float(re.findall(r"-?[\d.]+", run("data get entity @s Pos[1]").rsplit(":", 1)[-1])[0]))
    slept = []
    for kind in ("plain", "red"):
        run(f"nightfall {kind}", wait=2.5)
        op.use_on(1, y, 0)
        op.pump(1.5)
        slept.append("red_bed" in run("execute if data entity @s sleeping_pos run data get block 1 ~ 0") or "passed" in run("execute if data entity @s sleeping_pos").lower())
        run("tp @s 0.5 ~ 0.5", "damage @s 1", wait=1)
    expect(slept == [True, False], f"nobody sleeps under a red moon ({slept})")
    run("nightfall auto", "gamerule advance_time true")
    print(f"{RESULTS.count(False)} failed" if not all(RESULTS) else "all passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
