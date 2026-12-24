#!/usr/bin/env python3
"""End-to-end test of the Whatsit plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with whatsit.wasm in plugins/ and ops.json
naming LookOp at level 4. With create.wasm there too, a plugin's block is looked at as well:

    python3 tools/whatsit_bot.py ops > <server folder>/ops.json
    python3 tools/whatsit_bot.py <flint tools folder> <host> <port> <outdir>
"""

import json
import struct
import sys
import time

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:LookOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "LookOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import rvi  # noqa: E402
from panel_words import dialog  # noqa: E402
from plugin_bot import Bot, bars, join, press, text  # noqa: E402

RESULTS = []
BOSS_EVENT = 10
# What each player's client shows: {name: {bar: [title, progress]}}.
SHOWN = {}
hear = Bot.on_packet


def on_packet(self, pid, data):
    if self.state == "play" and pid == BOSS_EVENT:
        mine, bar = SHOWN.setdefault(self.name, {}), data[:16]
        op, j = rvi(data, 16)
        if op == 0:
            title, j = text(data, j)
            mine[bar] = [title, struct.unpack(">f", data[j : j + 4])[0]]
        elif op == 1:
            mine.pop(bar, None)
        elif op == 2 and bar in mine:
            mine[bar][1] = struct.unpack(">f", data[j : j + 4])[0]
        elif op == 3 and bar in mine:
            mine[bar][0] = text(data, j)[0]
    return hear(self, pid, data)


Bot.on_packet = on_packet


def expect(cond, what, got=None):
    print(("PASS " if cond else "FAIL ") + what + ("" if cond else f"  (got {got!r})"), flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("LookOp", out)

    def plain(s):
        parts = s.split("§")
        return parts[0] + "".join(p[1:] for p in parts[1:])

    def line():
        titles = [plain(t) for t, _ in SHOWN.get("LookOp", {}).values() if t.startswith("§f")]
        return titles[-1] if titles else None

    def full():
        return next((round(p, 2) for t, p in SHOWN.get("LookOp", {}).values() if t.startswith("§f")), None)

    def until(test, secs=3.0):
        end = time.time() + secs
        while time.time() < end and not test():
            op.pump(0.05)
        return test()

    def reads(want, what, part=None):
        until(lambda: line() == want and (part is None or full() == part))
        expect(line() == want and (part is None or full() == part), what, (line(), full()))

    def settings(tools, mobs):
        """Fill in the form: on, at the top, and the rest."""
        op.run("whatsit", 0.6)
        d = dialog(op) or {}
        form = (d.get("actions") or [{}])[0].get("action", {}).get("additions", {}).get("form", -1)
        press(op, {"form": form, "f0": True, "f1": "0", "f2": mobs, "f3": tools, "f4": True, "f5": True}, 0.6)

    settings(tools=True, mobs=True)
    op.run("gamerule spawn_mobs false")
    op.run("gamerule advance_time false")
    op.run("time set day")
    op.run("kill @e[type=!player]")
    op.run("gamemode survival")
    op.run("tp @s 0.5 ~ 0.5 0 0", 0.6)
    y = int(round(op.pos[1]))
    at = f"0 {y + 1} 3"

    def put(block, rest=""):
        op.run(f"setblock 0 {y} 3 stone", 0.05)
        op.run(f"setblock {at} air", 0.05)
        op.run(f"setblock {at} {block}{rest}", 0.05)
        op.look_at(0.5, y + 1.4, 3.5)

    def hold(item):
        op.run("item replace entity @s weapon.mainhand with " + item, 0.2)

    # ----- blocks and tools -----
    put("stone")
    reads("Stone | Pickaxe ✘", "stone, with an empty hand")
    hold("wooden_pickaxe")
    reads("Stone | Pickaxe ✔", "stone, with a pickaxe")
    put("iron_ore")
    reads("Iron Ore | Stone Pickaxe ✘", "iron ore needs a better one")
    hold("iron_pickaxe")
    reads("Iron Ore | Stone Pickaxe ✔", "and an iron one does")
    put("oak_log")
    reads("Oak Log | Axe", "a log comes off without an axe")
    put("bedrock")
    reads("Bedrock | Unbreakable", "bedrock")
    put("infested_stone")
    until(lambda: (line() or "").startswith("Stone"))
    expect((line() or "").startswith("Stone"), "silverfish stay hidden", line())

    # ----- the aim goes from one block straight to the next -----
    op.run(f"setblock 1 {y + 1} 3 oak_log", 0.05)
    for x, name in ((1.5, "Oak Log"), (0.5, "Stone"), (1.5, "Oak Log")):
        op.look_at(x, y + 1.4, 3.5)
        until(lambda: (line() or "").startswith(name))
        expect((line() or "").startswith(name), f"straight at the next block: {name}", line())
    op.run(f"setblock 1 {y + 1} 3 air", 0.05)

    # ----- what blocks do -----
    op.run("item replace entity @s weapon.mainhand with air")
    op.run(f"setblock 0 {y} 3 farmland")
    op.run(f"setblock {at} air", 0.05)
    op.run(f"setblock {at} wheat[age=0]")
    op.look_at(0.5, y + 1.05, 3.5)
    reads("Wheat Crops | 0% grown", "wheat just sown", 0.0)
    op.run(f"setblock {at} wheat[age=7]")
    reads("Wheat Crops | Fully grown", "ripe wheat", 1.0)
    put("furnace", '{Items:[{Slot:0b,id:"minecraft:beef",count:8},{Slot:1b,id:"minecraft:coal",count:1}]}')
    until(lambda: "smelted" in (line() or ""))
    first = full()
    expect("smelted" in (line() or ""), "a furnace at work", line())
    until(lambda: (full() or 0) > (first or 0))
    expect((full() or 0) > (first or 0), "and how far it is", (first, full()))

    # ----- mobs -----
    op.run(f"setblock {at} air")
    op.run(f"setblock 0 {y} 3 air")
    op.run(f'summon cow 0.5 {y} 3.5 {{NoAI:1b,Tags:["look"]}}')
    op.look_at(0.5, y + 0.8, 3.5)
    reads("Cow | 10/10 ❤", "a cow", 1.0)
    op.run("damage @e[tag=look,limit=1] 5")
    reads("Cow | 5/10 ❤", "a hurt cow", 0.5)
    op.run('data merge entity @e[tag=look,limit=1] {CustomName:"Bella"}')
    reads("Bella (Cow) | 5/10 ❤", "a cow with a name")
    op.run("effect give @e[tag=look] invisibility 100 0 true")
    until(lambda: line() is None)
    expect(line() is None, "an unseen cow is not given away", line())
    op.run("kill @e[tag=look]")

    # ----- water -----
    pool = f"-2 {y} 2 2 {y + 3} 5"
    op.run(f"fill {pool} glass")
    op.run(f"fill -1 {y} 3 1 {y + 2} 4 water")
    op.run(f"fill -2 {y + 3} 2 2 {y + 3} 5 air")
    op.run(f"tp @s 0.5 {y + 3} 2.5")
    op.look_at(0.5, y + 2.5, 3.6)
    reads("Water", "the top of water")
    op.run(f"setblock 0 {y + 2} 3 oak_slab[waterlogged=true]")
    op.look_at(0.5, y + 2.4, 3.5)
    until(lambda: (line() or "").startswith("Oak Slab"))
    expect((line() or "").startswith("Oak Slab"), "a slab in the water", line())
    op.run(f"setblock 0 {y + 2} 3 water")
    op.run(f"setblock 0 {y + 1} 3 stone")
    op.look_at(0.5, y + 1.95, 3.5)
    until(lambda: (line() or "").startswith("Stone"))
    expect((line() or "").startswith("Stone"), "a stone under the water", line())
    op.run(f'summon cow 0.5 {y + 1.6} 4.2 {{NoAI:1b,Tags:["look"]}}')
    op.look_at(0.5, y + 2.6, 4.2)
    reads("Cow | 10/10 ❤", "a cow in the water")
    op.run("kill @e[tag=look]")
    op.run(f"fill -30 {y} -30 30 {y + 4} 0 water")
    op.run(f"tp @s 0.5 {y} -15.5", 0.4)
    op.look(0, 0)
    until(lambda: line() is None)
    op.pump(1.0)
    expect(line() is None, "nothing, for one under water", line())
    op.run(f"fill -30 {y} -30 30 {y + 4} 0 air")
    op.run(f"fill {pool} air")
    op.run(f"tp @s 0.5 {y} 0.5 0 0", 0.6)

    # ----- a plugin's block -----
    if any("create" in c for c in op.run("plugins", 0.6)):
        put("create:track_station")
        until(lambda: (line() or "").startswith("Train Station"))
        expect((line() or "").startswith("Train Station") and line().endswith("| Create"), "a block of Create", line())

    # ----- looking away, and settings -----
    put("glass")
    reads("Glass", "glass")
    op.look(0, -90)
    until(lambda: line() is None)
    expect(line() is None, "nothing in the sky", line())
    op.look_at(0.5, y + 1.4, 3.5)
    reads("Glass", "and back")
    op.run("whatsit off")
    until(lambda: line() is None)
    expect(line() is None, "off", line())
    op.pk.clear()
    op.run("whatsit hotbar")
    until(lambda: any("Glass" in b for b in bars(op)))
    op.pump(2.5)
    said = [b for b in bars(op) if "Glass" in b]
    expect(line() is None and 2 <= len(said) <= 5, "above the hotbar, said again before it fades", (line(), said))
    settings(tools=False, mobs=False)
    put("stone")
    reads("Stone", "the form: at the top again, without tools")
    op.sock.close()
    time.sleep(1)
    SHOWN.clear()
    op = join("LookOp", out + "/again")
    op.look_at(0.5, y + 1.4, 3.5)
    end = time.time() + 4
    while time.time() < end and line() is None:
        op.pump(0.05)
    expect(line() == "Stone", "settings are kept", line())

    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
