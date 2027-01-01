#!/usr/bin/env python3
"""What the plugins do to each other, with all of them in plugins/: the wind of Tempest on sails, armor of one plugin in
the weather of another, weapons and ores in Skills, lamps in Torchlight, big picks at the border of claimed land.

A Java player, on a flat sea (generator_settings of the layers bedrock 1, sand 3, water 60; no structures; about three
minutes). Saga's village must not stand there: `[village] nearest = 4000, farthest = 4400` in its config.toml.

    python3 tools/links_bot.py ops > <server folder>/ops.json
    python3 tools/links_bot.py <flint tools folder> <host> <port> <outdir> [part...]
"""

import json
import math
import os
import re
import sys
import time

NAME = "ShipOp"

if sys.argv[1] == "ops":
    import subprocess

    sys.exit(subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "tidewright_bot.py"), "ops"]).returncode)

sys.path[:0] = [sys.argv[1], os.path.dirname(os.path.abspath(__file__))]
import javabot  # noqa: E402
from panel_words import dialog  # noqa: E402
from plugin_bot import join, press  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def run(op, *commands, wait=0.3):
    said = []
    for c in commands:
        said += op.run(c, 0.25)
    op.pump(wait)
    return " | ".join(str(s) for s in said)


def number(op, what):
    found = re.findall(r"-?\d+(?:\.\d+)?", run(op, what).rsplit(":", 1)[-1])
    return float(found[-1]) if found else None


def is_(op, x, y, z, block):
    return "passed" in run(op, f"execute if block {x} {y} {z} {block}", wait=0.1)


def floor(op, x, z, wide=8):
    """A floor of stone over the sea, and the height one stands at."""
    run(op, f"tp {NAME} {x}.5 20 {z}.5", wait=1.5)
    run(op, f"fill {x - wide} 9 {z - wide} {x + wide} 9 {z + wide} stone", f"fill {x - wide} 10 {z - wide} {x + wide} 16 {z + wide} air", f"tp {NAME} {x}.5 10 {z}.5 0 40", wait=1.0)
    return 10


def dig(op, x, y, z, secs=0.6):
    op.dig_seq += 1
    op.send(41, javabot.vi(0) + javabot.pos_long(x, y, z) + bytes([1]) + javabot.vi(op.dig_seq))
    op.send(46)
    op.pump(secs)
    op.dig_seq += 1
    op.send(41, javabot.vi(3) + javabot.pos_long(x, y, z) + bytes([1]) + javabot.vi(op.dig_seq))
    op.pump(0.5)


def sails(op):
    """The same ship under sail in a light wind and in a strong one, Tempest's both."""
    x = 300
    run(op, "tempest end", "tempest wind 0", f"tp {NAME} {x}.5 3 2.5", wait=2.0)
    run(op, f"fill {x - 1} -1 -3 {x + 1} -1 3 oak_planks", f"fill {x - 2} 0 -4 {x + 2} 0 4 oak_planks", f"fill {x - 2} -1 -4 {x + 2} -1 4 oak_planks", f"fill {x - 1} 0 -3 {x + 1} 0 3 air")
    run(op, f"setblock {x} 0 1 tidewright:helm[facing=south]", f"setblock {x} 0 4 tidewright:rudder[facing=south]", f"fill {x} 0 -1 {x} 6 -1 oak_log", f"fill {x - 2} 2 -2 {x + 2} 6 -2 tidewright:canvas", f"tp {NAME} {x}.5 0 2.5", wait=1.0)
    d = None
    for _ in range(5):
        op.use_on(x, 0, 1)
        op.pump(3.0)
        d = d or dialog(op)
        if d:
            break
    d = d or {}
    ask = next((a["action"]["payload"]["form"] for a in d.get("actions", []) if "form" in a.get("action", {}).get("payload", {})), None)
    if not expect(ask is not None and "25 sail blocks" in json.dumps(d), f"the wheel knows her sails ({json.dumps(d)[:300]})"):
        return
    press(op, {"form": ask, "button": 0}, 1.5)

    def at():
        for secs in (0.2, 0.5, 1.0):
            m = re.search(r"blocks at (-?[\d.]+), (-?[\d.]+), (-?[\d.]+)", " ".join(op.run("vessel list", secs)))
            if m:
                op.move(float(m[1]), 1.0, float(m[3]) + 2)
                return float(m[1]), float(m[3])
        return None

    def sail(wind):
        """How far she comes in some seconds, once she goes as fast as she can."""
        op.send(43, b"\0")
        run(op, f"tempest wind {wind}")
        op.send(43, bytes([1]))
        for _ in range(20):
            op.pump(0.8)
            at()
        a, start = at(), time.time()
        for _ in range(6):
            op.pump(0.8)
            b = at()
        return math.dist(a, b) / (time.time() - start) if a and b else 0.0

    light, hard = sail(0), sail(100)
    expect(0 < light * 1.2 < hard, f"a storm's wind drives her faster than a calm ({light:.1f} and {hard:.1f} blocks a second)")
    op.send(43, b"\0")
    run(op, "vessel dock", "tempest wind auto")


def rime(op):
    """Emberdeep's Rime armor says that no cold gets through it: Tempest's blizzards, too."""
    floor(op, 60, 500)
    run(op, f"gamemode survival {NAME}", f"clear {NAME}", "difficulty normal", "gamerule natural_health_regeneration false", "tempest end")
    run(op, "tempest make blizzard 3 120", wait=24.0)
    cold = number(op, f"data get entity {NAME} TicksFrozen")
    for slot, piece in (("head", "helmet"), ("chest", "chestplate"), ("legs", "leggings"), ("feet", "boots")):
        said = run(op, f"item replace entity {NAME} armor.{slot} with emberdeep:rime_{piece}", wait=0.1)
    op.pump(4.0)
    warm = number(op, f"data get entity {NAME} TicksFrozen") or 0
    expect(cold and cold > 60 and warm is not None and warm < cold, f"it keeps a blizzard out ({cold}, {warm}; {said})")
    run(op, "tempest end", f"clear {NAME}")


def skills(op):
    """Skills learns from what other plugins bring."""
    y = floor(op, 60, 600)
    run(op, f"gamemode survival {NAME}", f"clear {NAME}", f"effect give {NAME} haste 600 1 true")

    def xp(skill):
        said = run(op, skill)
        m = re.search(r"Level §?a?(\d+).*?- ([\d,. ]+) (?:of|/)", said)
        if not m:
            print("     ", said[:500])
        return int(m[1]) * 100000 + int(re.sub(r"\D", "", m[2])) if m else None

    for ore in ("create:zinc_ore", "lastlight:star_ore", "fathoms:abyssal_ore"):
        was = xp("mining")
        run(op, f"item replace entity {NAME} hotbar.0 with netherite_pickaxe[enchantments={{efficiency:5}}]", f"setblock 60 {y} 602 {ore}")
        there = is_(op, 60, y, 602, ore)
        dig(op, 60, y, 602, 1.6)
        now = xp("mining")
        expect(there and was is not None and now > was, f"{ore} teaches Mining ({was}, {now})")
    for weapon, skill in (("emberdeep:kingsbrand", "swords"), ("landmarks:stonefist", "axes")):
        was = xp(skill)
        run(op, f"item replace entity {NAME} hotbar.0 with {weapon}", wait=0.1)
        op.born.clear()
        run(op, f"summon husk 60 {y} 602 {{NoAI:1b,Tags:[dummy]}}", wait=1.2)
        for who in op.born[:1] * 3:
            op.send(1, javabot.vi(who))
            op.send(46)
            op.pump(1.5)
        now = xp(skill)
        expect(was is not None and now > was, f"{weapon} teaches {skill} ({was}, {now})")
        run(op, "kill @e[tag=dummy]")


def lamps(op):
    """Torchlight lights up what other plugins let glow."""
    run(op, "gamerule advance_time false", "time set 18000")  # (By day a lamp is not seen.)
    y = floor(op, 60, 700)
    run(op, f"clear {NAME}", wait=1.0)
    lights = []
    was = op.on_packet

    def on_packet(pid, d):
        if pid == 9 and op.state == "play":
            v = int.from_bytes(d[:8], "big")
            if y <= v & 0xFFF < 320:  # (Not the waves.)
                lights.append(javabot.rvi(d, 8)[0])
        elif pid == 87 and op.state == "play" and (int.from_bytes(d[:8], "big") & 0xFFFFF) == y >> 4:
            n, i = javabot.rvi(d, 8)
            for _ in range(n):
                v, i = javabot.rvi(d, i)
                if (v & 15) >= y & 15:
                    lights.append(v >> 12)
        return was(pid, d)

    op.on_packet = on_packet
    run(op, f"setblock 62 {y + 3} 700 light[level=1]")
    first = lights[-1] - 3 if lights else -99
    run(op, f"setblock 62 {y + 3} 700 air")
    for item, level in (("saga:lantern", 12), ("landmarks:delvers_lamp", 14), ("torch", 14)):
        lights.clear()
        run(op, f"item replace entity {NAME} weapon.mainhand with {item}", wait=1.5)
        seen = {(b - first) // 2 for b in lights if 0 <= b - first < 32}
        expect(level in seen, f"{item} shines in a hand ({seen})")
        run(op, f"item replace entity {NAME} weapon.mainhand with air", wait=1.0)
    op.on_packet = was


def claims(op, out):
    """The picks that dig more than one block leave other people's land alone."""
    y = floor(op, 60, 800, 14)
    ann = join("HomeAnn", out)
    run(op, f"gamemode survival HomeAnn", f"tp HomeAnn 66.5 {y} 800.5", wait=1.0)
    ann.run("claim 5", 1.0)
    expect(any("11 by 11" in s for s in ann.chat), f"Ann has land ({ann.chat[-2:]})")
    # (Hers are x 61 to 71.)
    run(op, f"gamemode survival {NAME}", f"clear {NAME}", f"effect give {NAME} haste 600 4 true")
    bob = join("LinkBob", out)
    run(op, "gamemode survival LinkBob", "effect give LinkBob haste 600 4 true", f"tp LinkBob 60.5 {y} 797.5 0 20", wait=1.0)
    for pick, block in (("landmarks:kings_pick", "stone"), ("lastlight:star_pick", "iron_ore")):
        run(op, f"fill 58 {y} 800 63 {y + 2} 800 {block}", f"item replace entity LinkBob hotbar.0 with {pick}", wait=0.6)
        for x in (60, 59):
            if is_(op, x, y + 1, 800, block):
                dig(bob, x, y + 1, 800, 2.5)
                break
        op.pump(1.0)
        mine = sum(not is_(op, x, h, 800, block) for x in (59, 60) for h in (y, y + 1, y + 2))
        hers = sum(not is_(op, x, h, 800, block) for x in (61, 62) for h in (y, y + 1, y + 2))
        expect(mine > 1 and hers == 0, f"{pick} digs up to the border and no further ({mine}, {hers})")
        run(op, f"fill 58 {y} 800 63 {y + 2} 800 air")


def main():
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    out = sys.argv[4]
    op = join(NAME, out)
    op.born = []
    was = op.on_packet

    def on_packet(pid, data):
        if pid == 1 and op.state == "play":
            op.born.append(javabot.rvi(data, 0)[0])
        return was(pid, data)

    op.on_packet = on_packet
    run(op, "gamerule spawn_mobs false", "gamerule advance_time false", "time set 6000", f"gamemode creative {NAME}", "difficulty normal")
    parts = {"sails": sails, "rime": rime, "skills": skills, "lamps": lamps, "claims": lambda op: claims(op, out)}
    for part in sys.argv[5:] or parts:
        parts[part](op)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
