#!/usr/bin/env python3
"""End-to-end test of the Powderkeg plugin on a real Flint server, with Flint's own scripted Java client (tools/javabot.py
and tools/plugin_bot.py in the Flint repository). About a minute.

The server runs in offline mode with allow_flight = true and powderkeg.wasm in plugins/, and with tidewright.wasm and
skywright.wasm for the parts "ship" and "airship":

    python3 tools/powderkeg_bot.py ops > <server folder>/ops.json
    python3 tools/powderkeg_bot.py <flint tools folder> <host> <port> <outdir> [part...]

The part "waves" needs groundswell.wasm too and a world of its own, the sea that tools/groundswell_bot.py describes.

Every part plays with a bot of its own, far from the others, so they all run at the same time.
"""

import json
import math
import multiprocessing
import os
import re
import struct
import sys
import time

PARTS = ["loading", "guns", "famous", "thrown", "cannon", "mortar", "rack", "kegs", "aim", "orders"]
EXTRA = ["ship", "airship", "waves"]


def bot_name(part):
    return "Pk_" + part


if len(sys.argv) > 1 and sys.argv[1] == "ops":
    import hashlib
    import uuid

    ops = []
    for n in map(bot_name, PARTS + EXTRA):
        h = bytearray(hashlib.md5(b"OfflinePlayer:" + n.encode()).digest())
        h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
        ops.append({"uuid": str(uuid.UUID(bytes=bytes(h))), "name": n, "level": 4, "bypassesPlayerLimit": False})
    print(json.dumps(ops))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
import plugin_bot  # noqa: E402
from javabot import rvi, vi  # noqa: E402

FAR = 480  # farther than the server shows things
TOP = 100  # the floors hang in the air


class Play:
    """A bot in survival mode on a stone floor of its own, looking south."""

    def __init__(self, part, host, port, out):
        javabot.setup(host, port, out, {})
        self.part, self.name, self.results = part, bot_name(part), []
        self.op = plugin_bot.join(self.name, out)
        self.x = FAR * ((PARTS + EXTRA).index(part) + 1)
        r = self.op.run
        for rule in ("spawn_mobs false", "advance_time false", "natural_health_regeneration false", "send_command_feedback true"):
            r(f"gamerule {rule}", 0.1)
        r("difficulty normal", 0.1)
        r(f"gamemode creative {self.name}", 0.1)
        r(f"tp {self.name} {self.x}.5 {TOP} 0.5 0 0", 1.5)
        r(f"fill {self.x - 12} {TOP - 1} -8 {self.x + 12} {TOP - 1} 60 bedrock", 0.5)
        r(f"fill {self.x - 12} {TOP} -8 {self.x + 12} {TOP + 3} 60 air", 0.3)
        r(f"clear {self.name}")
        r("kill @e[type=husk,distance=..100]")  # (Of a run before this one.)
        self.home()
        r(f"gamemode survival {self.name}", 0.3)
        r(f"effect give {self.name} saturation infinite 0 true")

    def expect(self, cond, what):
        print(("PASS " if cond else "FAIL ") + f"[{self.part}] {what}", flush=True)
        self.results.append(bool(cond))
        return cond

    def run(self, cmd, secs=0.25):
        self.op.run(cmd, secs)
        return [c for c in self.op.chat if not re.match(r"\[Pk_|Pk_\w+ (left|joined|has made)", c)]

    def home(self, z=0.5):
        self.op.run(f"tp {self.name} {self.x}.5 {TOP} {z} 0 0", 0.3)
        self.op.pos = [self.x + 0.5, TOP, z]
        self.op.look(0, 0)
        self.op.pump(0.1)

    def hold(self, item, n=1):
        self.run(f"item replace entity {self.name} hotbar.0 with {item} {n}", 0.25)

    def give(self, item, n):
        self.run(f"give {self.name} {item} {n}", 0.15)

    def count(self, item):
        """How many the player has."""
        for line in self.run(f"clear {self.name} {item} 0", 0.3):
            if m := re.search(r"Found (\d+) matching", line):
                return int(m[1])
        return 0

    def held(self, slot="hotbar.0"):
        for line in self.run(f"data get entity {self.name} SelectedItem", 0.3):
            if "entity data" in line:
                return line
        return ""

    def foe(self, tag, right, ahead, kind="husk", health=900, more=""):
        nbt = "{NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:[%s],Rotation:[180f,0f],Health:%df,attributes:[{id:\"max_health\",base:%d},{id:\"armor\",base:0},{id:\"knockback_resistance\",base:1}]%s}" % (tag, health, health, more)
        self.op.run(f"summon {kind} {self.x + 0.5 - right} {TOP} {0.5 + ahead} {nbt}", 0.4)

    def number(self, cmd):
        self.op.run(cmd, 0.1)
        for _ in range(30):
            for line in self.op.chat:
                if m := re.search(r"data: (-?[\d.]+)[fdbs]?$", line):
                    return float(m[1])
                if "No entity" in line:
                    return 0.0
            self.op.pump(0.05)
        raise RuntimeError(f"no answer to {cmd}")

    def health(self, tag):
        return self.number(f"data get entity @e[tag={tag},limit=1,distance=..90] Health")

    def block(self, dx, dy, dz, what):
        return any("Test passed" in c for c in self.run(f"execute if block {self.x + dx} {TOP + dy} {dz} {what}", 0.25))

    def put(self, dx, dy, dz, what):
        self.run(f"setblock {self.x + dx} {TOP + dy} {dz} {what}", 0.25)

    def press(self, secs, yaw=0, pitch=0):
        """Holds the use button down for so long."""
        self.op.use_item(yaw, pitch)
        self.op.pump(secs)

    def let_go(self, secs=0.4):
        self.op.send(41, vi(6) + javabot.pos_long(0, 0, 0) + b"\0" + vi(0))
        self.op.pump(secs)

    def on(self, dx, dy, dz, secs=0.3):
        """Uses what is held on a block."""
        self.op.use_on(self.x + dx, TOP + dy, dz)
        self.op.pump(secs)

    def swing(self, secs=0.3):
        self.op.send(46)
        self.op.pump(secs)

    def models(self, reach=60):
        """How many models of ours are near. (Other plugins have some of theirs about.)"""
        said = self.run(f'execute as @e[type=item_display,distance=..{reach}] run data get entity @s item.components."minecraft:item_model"', 0.5)
        return sum('"powderkeg:' in line for line in said)


def loading(p):
    p.hold("powderkeg:musket")
    p.press(3.6)
    p.expect("musket_loaded" not in p.held(), "without a cartridge a musket stays empty")
    p.let_go()
    p.give("powderkeg:paper_cartridge", 3)
    p.press(1.0)
    p.let_go()
    p.expect("musket_loaded" not in p.held() and p.count("powderkeg:paper_cartridge") == 3, "letting go too soon loads nothing and costs nothing")
    p.press(3.6)
    p.expect("musket_loaded" in p.held() and p.count("powderkeg:paper_cartridge") == 2, "holding on loads it, for one cartridge")
    p.press(1.0)
    p.let_go()
    h = p.held()
    p.expect("musket_loaded" not in h and "powderkeg:musket" in h, "letting go fires it")
    p.expect('"minecraft:damage": 1' in h or "damage: 1" in h or "damage\":1" in h, f"and wears it: {h[-160:]}")
    p.hold('powderkeg:musket_loaded[enchantments={"minecraft:power":2}]')
    p.press(1.0)
    p.let_go()
    p.expect("power" in p.held(), "a gun keeps its enchantments")


def guns(p):
    p.foe("near", 0, 6)
    p.hold("powderkeg:musket_loaded")
    p.press(1.2)
    p.let_go()
    lost = 900 - p.health("near")
    p.expect(18.5 <= lost <= 27.5, f"a musket's bullet does about 19 ({lost})")
    p.run("kill @e[tag=near,distance=..90]")
    p.foe("far", 0, 50)
    for name, low, high in (("pistol", 0, 0.1), ("rifle", 24, 35.5)):
        was = p.health("far")
        p.hold(f"powderkeg:{name}_loaded")
        p.press(1.6)
        p.let_go()
        lost = was - p.health("far")
        p.expect(low <= lost <= high, f"{name} at 50 blocks: {lost}")
    p.run("kill @e[tag=far,distance=..90]")
    p.foe("near", 0, 3)
    p.hold("powderkeg:blunderbuss_loaded")
    p.press(1.0)
    p.let_go()
    lost = 900 - p.health("near")
    p.expect(lost > 14, f"a blunderbuss up close: {lost}")
    p.run("kill @e[tag=near,distance=..90]")
    p.foe("a", 0, 4)
    p.foe("b", 0.95, 4)  # (Where its outer barrels point.)
    p.hold("powderkeg:ducksfoot_loaded")
    p.press(1.0)
    p.let_go()
    p.expect(900 - p.health("a") + 900 - p.health("b") > 7, "a duck's foot pistol hits more than what is straight ahead")
    p.run("kill @e[tag=a,distance=..90]")
    p.run("kill @e[tag=b,distance=..90]")
    # A wall stops a bullet, and glass breaks.
    p.foe("near", 0, 8)
    p.run(f"fill {p.x - 2} {TOP} 5 {p.x + 2} {TOP + 3} 5 stone")
    p.hold("powderkeg:musket_loaded")
    p.press(1.2)
    p.let_go()
    p.expect(p.health("near") == 900, "a wall stops a bullet")
    p.run(f"fill {p.x - 2} {TOP} 5 {p.x + 2} {TOP + 3} 5 glass")
    p.hold("powderkeg:musket_loaded")
    p.press(1.2)
    p.let_go()
    p.expect(p.block(0, 1, 5, "air"), "glass breaks")


def famous(p):
    p.foe("a", 0, 6)
    p.hold("powderkeg:last_word_loaded")
    p.press(0.8)
    p.let_go()
    p.expect("last_word_loaded" in p.held(), "Last Word has a second shot")
    p.op.pump(0.6)
    p.press(0.8)
    p.let_go()
    p.expect("last_word_loaded" not in p.held() and p.health("a") < 880, f"and then is empty ({p.health('a')})")
    p.foe("b", 0, 10)
    p.foe("c", 0, 14)
    was = [p.health(t) for t in "abc"]
    p.hold("powderkeg:kings_reply_loaded")
    p.press(1.2)
    p.let_go()
    now = [p.health(t) for t in "abc"]
    p.expect(all(n < w - 10 for w, n in zip(was, now)), f"The King's Reply goes through a row: {was} {now}")
    p.hold("powderkeg:dragons_breath_loaded")
    p.press(1.0)
    p.let_go()
    p.expect(p.number("data get entity @e[tag=a,limit=1,distance=..90] Fire") > 0, "Dragon's Breath sets alight")


def thrown(p):
    p.foe("a", 0, 9)
    p.hold("powderkeg:grenade", 3)
    p.press(1.4)
    p.let_go(3.4)
    p.expect(p.health("a") < 899 and p.count("powderkeg:grenade") == 2, f"a grenade goes off near where it lies ({p.health('a')})")
    p.hold("powderkeg:fire_pot", 2)
    p.press(0.4)
    p.let_go(1.6)
    p.expect(p.number("data get entity @e[tag=a,limit=1,distance=..90] Fire") > 0, "a fire pot sets alight who is near")
    p.hold("powderkeg:smoke_bomb", 2)
    p.press(1.0)
    p.let_go(4.0)
    n = p.models()
    p.expect(n > 5, f"a smoke bomb smokes ({n} lumps)")
    p.op.pump(16)
    n = p.models()
    p.expect(n == 0, f"and all of it goes away ({n} left)")


def cannon(p):
    p.put(0, 0, 3, "powderkeg:cannon[facing=north]")
    p.run(f"fill {p.x - 3} {TOP} 16 {p.x + 3} {TOP + 3} 16 oak_planks")
    p.hold("powderkeg:round_shot", 4)
    p.on(0, 0, 3)
    p.expect(p.count("powderkeg:round_shot") == 4, "a cannon needs powder")
    p.give("gunpowder", 10)
    p.on(0, 0, 3)
    p.expect(p.count("powderkeg:round_shot") == 3 and p.count("gunpowder") == 8, "it takes a ball and two gunpowder")
    p.on(0, 0, 3)
    p.expect(p.count("powderkeg:round_shot") == 3, "and only one ball")
    p.foe("a", 0, 9)
    p.foe("b", 0, 12)
    p.hold("powderkeg:linstock")
    p.on(0, 0, 3, 1.5)
    p.expect(p.health("a") < 885 and p.health("b") < 885, f"the ball goes through two ({p.health('a')}, {p.health('b')})")
    p.expect(any(p.block(dx, dy, 16, "air") for dx in (-1, 0, 1) for dy in (0, 1)), "and through a wall of planks")
    p.expect(p.block(0, 0, 3, "powderkeg:cannon[bare=false]"), "the cannon is a block again")
    p.expect(p.models() < 30, "no heap of models is left")
    p.run("kill @e[tag=a,distance=..90]")
    p.run("kill @e[tag=b,distance=..90]")
    # Grape shot, by redstone.
    p.op.pump(1.5)
    p.foe("a", 0, 10)
    p.hold("powderkeg:grape_shot", 4)
    p.on(0, 0, 3)
    p.expect(p.count("powderkeg:grape_shot") == 3, "it can be loaded again")
    p.put(1, 0, 3, "redstone_block")
    p.op.pump(0.6)
    p.expect(p.health("a") < 890, f"redstone fires it ({p.health('a')})")


def aim(p):
    p.put(0, 0, 3, "powderkeg:cannon[facing=north]")
    p.hold("powderkeg:shell", 4)
    p.give("gunpowder", 10)
    p.on(0, 0, 3)
    p.hold("air")
    p.home(1.2)
    p.op.look(-35, -8)
    p.expect("shell" in " ".join(p.run(f"data get block {p.x} {TOP} 3", 0.3)), "a shell is in it")
    p.on(0, 0, 3, 0.6)
    p.op.pump(1.5)
    p.expect(p.block(0, 0, 3, "powderkeg:cannon[bare=true]") and p.models() == 2, f"a cannon somebody aims is two models ({p.models()})")
    p.op.look(-35, -8)
    p.op.pump(1.6)
    turned = p.run("execute as @e[type=item_display,limit=2,distance=..9] run data get entity @s transformation.left_rotation", 0.4)
    p.expect(any(re.search(r"0\.[23]\d*f", t) for t in turned), f"which turn to where one looks {turned[:2]}")
    p.swing(1.6)
    p.expect(p.block(0, 0, 3, "powderkeg:cannon"), "the cannon stays")
    p.op.sneak(True)
    p.op.pump(0.3)
    p.op.sneak(False)
    p.op.pump(0.3)
    data = " ".join(p.run(f"data get block {p.x} {TOP} 3", 0.3))
    p.expect("aim" in data and "shell" not in data, f"it has fired and keeps where it points: {data[-200:]}")
    p.expect(p.block(0, 0, 3, "powderkeg:cannon[bare=true]"), "it still points there when nobody has hold of it")
    p.put(0, 0, 3, "air")
    p.op.pump(3.5)
    p.expect(p.models() == 0, f"its models go with the block ({p.models()})")
    # Whoever aims fires by any click, with anything in the hand, and nobody else does.
    floor, sky = lambda: p.on(4, -1, 2, 0.6), lambda: p.press(0.6)
    for aims, click, where in ((True, floor, "on the ground"), (True, sky, "at nothing"), (False, floor, "on the ground")):
        p.put(0, 0, 3, "powderkeg:cannon[facing=north]")
        p.hold("powderkeg:shell")
        p.home(1.2)
        p.on(0, 0, 3)
        p.hold("stick")
        if aims:
            p.on(0, 0, 3, 1.0)
        click()
        data = " ".join(p.run(f"data get block {p.x} {TOP} 3", 0.3))
        p.expect("gun" in data and ("shell" in data) != aims, f"a click {where} {'fires the gun one aims' if aims else 'does nothing to a gun nobody aims'}: {data[-200:]}")
        p.op.sneak(True)
        p.op.pump(0.3)
        p.op.sneak(False)
        p.put(0, 0, 3, "air")
        p.op.pump(0.3)


def mortar(p):
    p.put(0, 0, 3, "powderkeg:mortar[facing=north]")
    p.hold("powderkeg:shell", 4)
    p.give("gunpowder", 10)
    p.on(0, 0, 3)
    p.expect(p.count("powderkeg:shell") == 3, "a mortar takes a shell")
    p.hold("air")
    p.home(1.2)
    p.op.look(0, -32)
    p.on(0, 0, 3, 0.6)
    p.op.pump(1.4)
    p.foe("a", 0, 24)
    p.on(0, 0, 3, 6.5)
    # (It went up steeply: 82 degrees, 21 blocks far.)
    p.expect(0 < p.health("a") < 899.5, f"which comes down behind any wall ({p.health('a')})")


def rack(p):
    p.put(0, 0, 3, "powderkeg:rocket_rack[facing=north]")
    p.hold("powderkeg:rocket", 12)
    p.on(0, 0, 3)
    p.expect(p.count("powderkeg:rocket") == 3, "a rack takes nine rockets at once")
    p.hold("powderkeg:linstock")
    p.on(0, 0, 3, 0.9)
    n = p.models(120)
    p.expect(n > 5, f"they leave one after the other ({n} models)")
    p.op.pump(8)
    n = p.models(120)
    p.expect(n == 0, f"and all are gone in the end ({n})")


def kegs(p):
    for i in range(6):
        p.put(i * 3 - 8, 0, 20, "powderkeg:powder_keg")
    for z in range(8, 20):
        p.put(-8, 0, z, "powderkeg:powder_trail")
    p.hold("powderkeg:linstock")
    p.home(6.5)
    p.op.pump(0.2)
    p.expect(p.block(-8, 0, 12, "powderkeg:powder_trail"), "a powder trail lies there")
    p.on(-8, 0, 8, 0.6)
    p.op.run(f"tp {p.name} {p.x}.5 {TOP} 0.5", 0.2)
    p.run(f"execute if block {p.x} {TOP} 8 air")
    p.op.pump(0.5)
    if p.block(-8, 0, 8, "powderkeg:powder_trail"):  # (out of reach from there)
        p.op.run(f"tp {p.name} {p.x - 8}.5 {TOP} 6.5", 0.4)
        p.on(-8, 0, 8, 0.4)
        p.op.run(f"tp {p.name} {p.x}.5 {TOP} 0.5", 0.2)
    p.op.pump(6)
    p.expect(p.block(-8, 0, 12, "air"), "it burns along")
    p.expect(not any(p.block(i * 3 - 8, 0, 20, "powderkeg:powder_keg") for i in range(6)), "to the first keg, and all six go off")
    # A bullet, and fire.
    p.put(0, 1, 15, "powderkeg:powder_keg")
    p.hold("powderkeg:musket_loaded")
    p.home()
    p.press(1.2)
    p.let_go(0.8)
    p.expect(p.block(0, 1, 15, "air"), "a bullet sets one off")
    p.put(0, 0, 30, "powderkeg:powder_keg")
    p.put(1, -1, 30, "netherrack")
    p.put(1, 0, 30, "fire")
    p.op.pump(1.6)
    p.expect(not p.block(0, 0, 30, "powderkeg:powder_keg"), "fire beside it sets one off")
    # What of the game's own lights one. (No gun need stand anywhere for it: run this part alone.)
    for light in ("flint_and_steel", "fire_charge"):
        p.home()
        # (A blast leaves fires.)
        p.run(f"fill {p.x - 8} {TOP} -8 {p.x + 8} {TOP + 1} 10 air")
        p.put(1, 0, 3, "powderkeg:powder_keg")
        p.hold(light)
        p.run(f"effect give {p.name} resistance 10 4 true")
        p.expect(p.block(1, 0, 3, "powderkeg:powder_keg"), f"a keg stands there for {light}")
        p.on(1, 0, 3, 1.6)
        p.expect(not p.block(1, 0, 3, "powderkeg:powder_keg"), f"{light} lights one")


def orders(p):
    said = " ".join(p.run("powderkeg", 0.4))
    p.expect("Cannons" in said, "/powderkeg says how guns work")
    p.run("powderkeg give swivel_gun 2", 0.4)
    p.expect(p.count("powderkeg:swivel_gun") == 2, "/powderkeg give")
    p.expect("Read config.toml" in " ".join(p.run("powderkeg reload", 0.4)), "/powderkeg reload")
    for table in ("minecraft:chests/pillager_outpost", "minecraft:chests/shipwreck_supply"):
        found = 0
        for _ in range(12):
            found += "powderkeg" in " ".join(p.run(f"loot give {p.name} loot {table}", 0.12)).lower() or p.count("#minecraft:arrows") < 0
        n = sum(p.count(f"powderkeg:{i}") for i in ("paper_cartridge", "musket", "pistol", "round_shot", "grape_shot", "grenade"))
        p.expect(n > 0, f"{table} holds some ({n})")


def cast_off(p):
    """Uses the helm in front and answers its first button."""
    from panel_words import dialog

    p.op.pump(0.6)
    d = dialog(p.op) or {}
    acts = [a.get("action", {}).get("payload", {}) for a in d.get("actions", [])]
    form = next((a["form"] for a in acts if "form" in a), None)
    if form is not None:
        plugin_bot.press(p.op, {"form": form, "button": 0}, 1.2)
    return json.dumps(d)[:300]


def boxes(p):
    """Notes where boxes to click on (interaction entities) appear."""
    p.op.boxes = {}
    was = p.op.on_packet

    def on_packet(pid, data):
        if pid == 1:
            eid, j = rvi(data, 0)
            kind, j = rvi(data, j + 16)
            if kind == 72:
                p.op.boxes[eid] = struct.unpack(">ddd", data[j : j + 24])
        return was(pid, data)

    p.op.on_packet = on_packet


def click(p, at, secs=0.5):
    """Clicks on the box of a ship nearest to there."""
    # (What makes a ship solid has such boxes too; those to click on come last.)
    near = [e for e, b in p.op.boxes.items() if sum((a - b) ** 2 for a, b in zip(b, at)) < 0.9]
    if near:
        p.op.send(26, vi(max(near)) + vi(0) + b"\0" + b"\0")
    p.op.pump(secs)
    return bool(near)


def beside(p, dy, z):
    """Goes away from a ship and back beside a part of her, so that the boxes to click on are told anew."""
    p.op.run(f"tp {p.name} {p.x}.5 {TOP + 16} {z} 180 0", 0.7)
    p.op.boxes.clear()
    p.op.run(f"tp {p.name} {p.x}.5 {TOP + dy} {z} 180 0", 0.7)
    p.op.pos = [p.x + 0.5, TOP + dy, z]
    p.op.look(180, 0)


def ship(p):
    """A boat of Tidewright's with a cannon in her bow, which looks north."""
    r, x = p.op.run, p.x
    r(f"fill {x - 7} {TOP - 3} -14 {x + 7} {TOP - 1} 10 stone", 0.3)
    r(f"fill {x - 6} {TOP - 2} -13 {x + 6} {TOP - 1} 9 water", 0.6)
    r(f"fill {x - 2} {TOP - 1} -4 {x + 2} {TOP} 4 oak_planks", 0.2)
    r(f"fill {x - 1} {TOP} -3 {x + 1} {TOP} 3 air", 0.2)
    r(f"setblock {x} {TOP} 1 tidewright:helm[facing=south]", 0.2)
    r(f"setblock {x} {TOP} 4 tidewright:rudder[facing=south]", 0.2)
    for z in (-1, 1):
        for dx, way in ((-3, "west"), (3, "east")):
            r(f"setblock {x + dx} {TOP} {z} tidewright:oar[facing={way}]", 0.1)
    r(f"setblock {x} {TOP} -2 powderkeg:cannon[facing=south]", 0.2)
    p.hold("powderkeg:round_shot", 4)
    p.give("gunpowder", 10)
    p.op.run(f"tp {p.name} {x}.5 {TOP} -0.5 180 10", 0.4)
    p.op.pos = [x + 0.5, TOP, -0.5]
    p.on(0, 0, -2)
    p.expect(p.count("powderkeg:round_shot") == 3, "loaded in the harbour")
    p.op.run(f"tp {p.name} {x}.5 {TOP} 2.5 180 0", 0.4)
    p.op.pos = [x + 0.5, TOP, 2.5]
    boxes(p)
    p.on(0, 0, 1)
    said = cast_off(p)
    out = " ".join(p.run("vessel list", 0.4))
    p.expect("blocks at" in out, f"she casts off ({out[-120:]}, {said})")
    r(f"fill {x - 3} {TOP + 1} -16 {x + 3} {TOP + 4} -16 oak_planks", 0.2)
    p.foe("a", 0, -12.5)  # (On the edge of the pool.)
    p.op.sneak(True)
    p.op.pump(0.3)
    p.op.sneak(False)
    beside(p, 0.2, -0.4)
    p.hold("powderkeg:linstock")
    p.expect(click(p, (x + 0.5, TOP, -1.5), 1.2), "her cannon can be clicked on")
    p.expect(any(p.block(dx, dy, -16, "air") for dx in (-1, 0, 1) for dy in (1, 2, 3)) or p.health("a") < 899, f"and fires ahead, with what was in it ({p.health('a')})")
    p.op.pump(2.0)
    p.hold("powderkeg:shell", 4)
    p.give("gunpowder", 10)
    click(p, (x + 0.5, TOP, -1.5), 0.5)
    p.expect(p.count("powderkeg:shell") == 3, "it can be loaded at sea")
    p.hold("air")
    beside(p, 0.2, 2.4)
    click(p, (x + 0.5, TOP - 0.1, 1.5), 0.6)  # (Whoever has the wheel docks her.)
    # (She lies a little lower than she was built.)
    said = p.run("vessel dock", 1.0)
    data = " ".join(" ".join(p.run(f"data get block {x} {TOP + dy} {z}", 0.2)) for dy in (0, -1) for z in (-2, -1, -3)) + str(said)
    p.expect("shell" in data, f"and what is in it stays there in harbour ({data[-160:]})")


def waves(p):
    """A cannon on a boat in a storm, on the open sea of Groundswell's: she goes up and down, and it with her."""
    r, x = p.op.run, p.x
    r("weather clear", 0.1)
    r(f"tp {p.name} {x}.5 1 2.5 180 0", 1.5)
    r(f"fill {x - 2} -1 -4 {x + 2} 0 4 oak_planks", 0.2)
    r(f"fill {x - 1} 0 -3 {x + 1} 0 3 air", 0.2)
    r(f"setblock {x} 0 1 tidewright:helm[facing=south]", 0.2)
    r(f"setblock {x} 0 4 tidewright:rudder[facing=south]", 0.2)
    r(f"setblock {x} 0 -2 powderkeg:cannon[facing=south]", 0.2)
    r(f"tp {p.name} {x}.5 0 2.5 180 0", 0.4)
    p.op.pos = [x + 0.5, 0, 2.5]
    boxes(p)
    p.op.look(180, 30)
    p.op.pump(0.2)
    p.op.use_on(x, 0, 1)
    said = cast_off(p)

    def where():
        for secs in (0.12, 0.4, 1.0):
            for line in p.run("vessel list", secs):
                if m := re.search(r"blocks at (-?[\d.]+) (-?[\d.]+) (-?[\d.]+), turned (-?\d+)", line):
                    return [float(v) for v in m.groups()]
        return None

    first = where()
    p.expect(first, f"she casts off ({said[:200]})")
    # (With Tempest the sea follows its wind, and takes up to two minutes to do so.)
    r("weather thunder", 0.2)
    r("tempest wind 40", 0.2)
    high = []
    end = time.time() + 130
    while time.time() < end and (len(high) < 40 or max(high[-40:]) - min(high[-40:]) < 2.5):
        high.append(where()[1])
    rides = max(high[-40:]) - min(high[-40:])
    p.expect(rides > 1.5, f"the waves lift her ({rides:.1f} blocks up and down)")
    p.op.sneak(True)
    p.op.pump(0.3)
    p.op.sneak(False)
    # The middle of her helm is what "vessel list" tells of, or some other block: from where she was built one knows.
    gun = [x + 0.5 - first[0], 0.0 - first[1], -1.5 - first[2]]

    def at_gun(item, n):
        p.hold(item, n)
        w = where()
        a = math.radians(w[3])
        to = [w[0] + gun[0] * math.cos(a) - gun[2] * math.sin(a), w[1] + gun[1], w[2] + gun[0] * math.sin(a) + gun[2] * math.cos(a)]
        for up in (40, 1.4):
            p.op.boxes.clear()
            r(f"tp {p.name} {to[0]} {to[1] + up} {to[2]} {180 + w[3]} 0", 0.6)
        p.op.pos = [to[0], to[1] + 1.4, to[2]]
        p.op.look(180 + w[3], 0)
        # (Which of the boxes there takes the clicks nobody can tell from outside: the others do nothing.)
        for e in [e for e, b in p.op.boxes.items() if math.dist(b[::2], to[::2]) < 0.8 and abs(b[1] - to[1]) < 4]:
            p.op.send(26, vi(e) + vi(0) + b"\0" + b"\0")
        p.op.pump(0.15)
        return w

    hits, loads = 0, 0
    for shot in range(4):
        p.run("clear @s")
        p.give("gunpowder", 10)
        r(f"item replace entity {p.name} hotbar.1 with gunpowder 10", 0.1)
        at_gun("powderkeg:round_shot", 4)
        p.op.pump(0.3)
        loads += p.count("powderkeg:round_shot") == 3
        w = where()
        z = round(w[2]) - 20
        wall = f"{round(w[0]) - 14} -6 {z} {round(w[0]) + 14} 16 {z}"
        r(f"fill {wall} oak_planks", 0.2)
        at_gun("powderkeg:linstock", 1)
        p.op.pump(1.0)
        whole = 29 * 23
        left = next((int(m[1]) for l in p.run(f"fill {wall} birch_planks replace oak_planks", 0.4) if (m := re.search(r"filled (\d+) block", l))), 0)
        hits += 0 < left < whole
        r(f"fill {wall} air", 0.2)
        r(f"fill {round(w[0]) - 14} -6 {z} {round(w[0]) + 14} -1 {z} water", 0.2)
        print(f"     shot {shot}: she is at {w}, {whole - left} blocks of the wall gone", flush=True)
        p.op.pump(1.2)
    p.expect(loads == 4, f"it can be loaded in the waves ({loads} of 4)")
    p.expect(hits == 4, f"and its balls go where it points ({hits} of 4)")
    r("weather clear", 0.1)


def airship(p):
    """The same on a deck of Skywright's (which need not fly for this)."""
    r, x = p.op.run, p.x
    r(f"fill {x - 1} {TOP} -4 {x + 1} {TOP} 2 oak_planks", 0.2)
    r(f"setblock {x} {TOP + 1} 0 skywright:helm[facing=south]", 0.2)
    r(f"setblock {x} {TOP + 1} -2 powderkeg:cannon[facing=south]", 0.2)
    r(f"setblock {x + 1} {TOP + 1} 0 powderkeg:swivel_gun[facing=south]", 0.2)
    p.hold("powderkeg:round_shot", 4)
    p.give("gunpowder", 10)
    p.op.run(f"tp {p.name} {x}.5 {TOP + 1} 1.5 180 0", 0.4)
    p.op.pos = [x + 0.5, TOP + 1, 1.5]
    p.on(0, 1, -2)
    p.expect(p.count("powderkeg:round_shot") == 3, "loaded on the ground")
    boxes(p)
    p.hold("air")
    p.on(0, 1, 0)
    said = cast_off(p)
    out = " ".join(p.run("ship list", 0.4))
    p.expect("blocks at" in out, f"she casts off ({out[-120:]}, {said})")
    r(f"fill {x - 3} {TOP} -16 {x + 3} {TOP + 4} -16 oak_planks", 0.2)
    p.op.look(180, 0)
    p.hold("powderkeg:linstock")
    p.expect(click(p, (x + 0.5, TOP + 1, -1.5), 1.2), "her cannon can be clicked on")
    p.expect(any(p.block(dx, dy, -16, "air") for dx in (-1, 0, 1) for dy in (0, 1, 2, 3)), "and fires ahead, with what was in it")
    p.op.pump(2.0)
    p.hold("powderkeg:shell", 4)
    p.give("gunpowder", 10)
    click(p, (x + 0.5, TOP + 1, -1.5), 0.5)
    p.expect(p.count("powderkeg:shell") == 3, "it can be loaded in the air")
    p.hold("powderkeg:grape_shot", 4)
    p.give("gunpowder", 10)
    click(p, (x + 1.5, TOP + 1, 0.5), 0.5)
    p.expect(p.count("powderkeg:grape_shot") == 3, "and a swivel gun beside the helm")
    p.run("ship dock", 1.2)
    data = " ".join(p.run(f"data get block {x} {TOP + 1} -2", 0.4))
    p.expect("shell" in data, f"and what is in it stays there on the ground ({data[-160:]})")


def play(part, host, port, out):
    p = None
    try:
        p = Play(part, host, port, out)
        globals()[part](p)
        ok = bool(p.results) and all(p.results)
    except Exception as e:  # noqa: BLE001
        import traceback

        traceback.print_exc()
        print(f"FAIL [{part}] broke off: {e!r} ({p and p.op.kicked})", flush=True)
        ok = False
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    _, _, host, port, out, *only = sys.argv
    os.makedirs(out, exist_ok=True)
    jobs = [multiprocessing.Process(target=play, args=(s, host, int(port), out)) for s in only or PARTS]
    for j in jobs:
        j.start()
        time.sleep(0.3)
    for j in jobs:
        j.join()
    bad = [s for s, j in zip(only or PARTS, jobs) if j.exitcode]
    print("all passed" if not bad else f"FAILED: {', '.join(bad)}")
    sys.exit(bool(bad))
