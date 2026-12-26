#!/usr/bin/env python3
"""End-to-end test of the Gravestones plugin on a real Flint server, with three of Flint's own scripted
Java clients (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with gravestones.wasm in plugins/ and ops.json naming
GraveOp at level 4 (the protected spawn is no hindrance, the part `spawn` even wants one):

    python3 tools/gravestones_bot.py ops > <server folder>/ops.json
    python3 tools/gravestones_bot.py <flint tools folder> <host> <port> <outdir> [part...]

Parts: things, others, places, admin, and only when named: company (with guide.wasm and waystones.wasm too), spawn (with spawn_protection = 16), again (after a
restart of the server on which `leave` ran before).
"""

import hashlib
import json
import re
import sys
import uuid


def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:GraveOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": "GraveOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import vi  # noqa: E402
from plugin_bot import Bot, join  # noqa: E402

RESULTS = []
STONE = "gravestones:gravestone"


class Null:
    def write(self, _):
        pass


# (The bot writes every packet to a file, which nobody reads here.)
real_open = open
javabot.open = lambda path, mode="r", *a: Null() if "w" in mode else real_open(path, mode, *a)


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


class Test:
    def __init__(self, out):
        self.op, self.out = join("GraveOp", out), out
        for line in ("gamerule spawn_mobs false", "gamerule advance_time false", "gamerule respawn_radius 0", "gamerule immediate_respawn false", "difficulty normal", "time set noon", "gamemode creative GraveOp"):
            self.op.run(line, 0.15)
        self.p = join("Digger", out)
        self.p.pump(0.5)
        self.fy = int(round(self.p.pos[1]))

    def run(self, line, wait=0.25):
        return " ".join(self.op.run(line, wait))

    def ok(self, test):
        return "passed" in self.run(f"execute {test}").lower()

    def put(self, p, x, y, z):
        self.run(f"tp {p.name} {x} {y} {z} 0 0", 0.4)
        p.pump(0.3)
        p.move(*p.pos)
        p.pump(0.2)

    def dies(self, p, how="kill {}", wait=0.8):
        p.chat.clear()
        self.run(how.format(p.name), wait)
        p.pump(0.4)

    def back(self, p):
        p.send(12, vi(0))
        p.pump(1.2)

    def has(self, slot, item, who="Digger"):
        return self.ok(f"if items entity {who} {slot} {item}")

    def slots(self, who="Digger"):
        """What somebody has: {slot: (item, count)}."""
        text = self.run(f"data get entity {who} Inventory", 0.4)
        found = re.findall(r'\{[^{}]*Slot: (-?\d+)b[^{}]*\}', text)
        return len(found)

    def on_ground(self):
        return self.ok("if entity @e[type=item]")

    def graves(self):
        """Where the operator is told that Digger's graves are: [(number, x, y, z, open)]."""
        said = re.sub("§.", "", self.run("graves of Digger", 0.4))
        return [(int(n), int(x), int(y), int(z), bool(o)) for n, o, x, y, z in re.findall(r"#(\d+)( \(opened\))?:? (-?\d+) (-?\d+) (-?\d+)", said)]

    def stone(self, g):
        return self.ok(f"in {self.world} if block {g[1]} {g[2]} {g[3]} {STONE}")

    world = "minecraft:overworld"

    def outfit(self, who="Digger"):
        for line in (
            f"gamemode survival {who}", f"clear {who}",
            f"item replace entity {who} hotbar.0 with diamond_sword[enchantments={{sharpness:5}},custom_name=\"Bite\",damage=12]",
            f"item replace entity {who} hotbar.4 with bread 7", f"item replace entity {who} inventory.20 with dirt 64", f"item replace entity {who} inventory.3 with dirt 64",
            f"item replace entity {who} armor.head with golden_helmet", f"item replace entity {who} armor.chest with elytra[damage=5]", f"item replace entity {who} weapon.offhand with shield",
            f"item replace entity {who} inventory.10 with shulker_box[container=[{{slot:3,item:{{id:\"minecraft:diamond\",count:9}}}}]]",
            f"item replace entity {who} inventory.11 with stick[enchantments={{vanishing_curse:1}}]",
            f"experience set {who} 10 levels",
        ):
            self.run(line, 0.08)

    def all_there(self):
        """What is not where it was before the death."""
        want = {
            "hotbar.0": "diamond_sword[enchantments={sharpness:5},damage=12]", "hotbar.4": "bread[count=7]", "inventory.20": "dirt[count=64]", "inventory.3": "dirt[count=64]",
            "armor.head": "golden_helmet", "armor.chest": "elytra[damage=5]", "weapon.offhand": "shield",
            "inventory.10": "shulker_box[container~{items:{contains:[{items:\"diamond\",count:9}]}}]",
        }
        return [f"{s} {i}" for s, i in want.items() if not self.has(s, i)]


def things(t):
    """Dying, and having it all back with one click."""
    p, y = t.p, t.fy
    t.outfit()
    t.put(p, 100.5, y, 100.5)
    t.run("setblock 100 {} 100 short_grass".format(y))
    t.dies(p)
    expect(t.ok(f"if block 100 {y} 100 {STONE}"), "a gravestone stands where they died")
    expect(not t.on_ground() and not t.ok("if entity @e[type=experience_orb]"), "nothing lies on the ground")
    t.back(p)
    said = re.sub("§.", "", " ".join(p.chat))
    expect("A gravestone keeps your things at 100 %d 100" % y in said, f"they are told where ({said[-200:]})")
    expect(t.slots() == 0, "they come back with nothing")
    t.put(p, 102.5, y, 100.5)
    t.run("tp GraveOp 104 {} 104".format(y), 1.4)
    expect(t.ok(f"positioned 100.5 {y + 1.2} 100.5 if entity @e[type=text_display,tag=gravestones,distance=..0.5]"), "words hang over the stone")
    p.dig(100, y, 100)
    p.pump(0.6)
    wrong = t.all_there()
    expect(not wrong, f"one hit gives it all back, each thing in its place ({wrong})")
    expect(not t.has("container.*", "stick"), "but for what the Curse of Vanishing took")
    level = t.run("experience query Digger points")
    total = t.run("experience query Digger levels")
    expect("5 experience levels" in total or "6 experience levels" in total, f"and the experience ({total} {level})")
    expect(t.ok(f"if block 100 {y} 100 short_grass"), "the grass that was there is there again")
    t.op.pump(1.2)
    expect(not t.ok("if entity @e[type=text_display,tag=gravestones]"), "the words are gone")

    # With other things in the slots, and with no room.
    t.put(p, 110.5, y, 100.5)
    t.dies(p)
    t.back(p)
    t.put(p, 110.5, y, 102.5)
    t.run("item replace entity Digger hotbar.0 with stone 3")
    t.run("item replace entity Digger armor.head with iron_helmet")
    p.use_on(110, y, 100, 2)
    p.pump(0.6)
    expect(t.has("hotbar.0", "stone[count=3]") and t.has("armor.head", "iron_helmet"), "what they have by then stays where it is")
    expect(t.has("container.*", "diamond_sword") and t.has("container.*", "golden_helmet"), "and the old things go where there is room")
    t.outfit()
    t.put(p, 120.5, y, 100.5)
    t.dies(p)
    t.back(p)
    t.put(p, 120.5, y, 102.5)
    for s in [f"hotbar.{i}" for i in range(9)] + [f"inventory.{i}" for i in range(26)]:
        t.run(f"item replace entity Digger {s} with stone 64", 0.03)
    p.use_on(120, y, 100, 2)
    p.pump(0.6)
    expect(t.has("armor.head", "golden_helmet") and t.ok(f"if block 120 {y} 100 {STONE}") and not t.on_ground(), "with a full pack the rest stays in the grave")
    t.run("clear Digger stone", 0.3)
    p.use_on(120, y, 100, 2)
    p.pump(0.6)
    wrong = [w for w in ("diamond_sword", "bread", "shulker_box", "dirt") if not t.has("container.*", w)]
    expect(not wrong and not t.ok(f"if block 120 {y} 100 {STONE}"), f"and comes with the next click ({wrong})")

    # Nothing to bury, and the game rule that lets them keep it all.
    t.run("clear Digger")
    t.put(p, 130.5, y, 100.5)
    t.dies(p)
    t.back(p)
    expect(not t.ok(f"if block 130 {y} 100 {STONE}"), "who had nothing gets no stone")
    t.outfit()
    t.run("gamerule keep_inventory true")
    t.put(p, 130.5, y, 100.5)
    t.dies(p)
    t.back(p)
    t.run("gamerule keep_inventory false")
    expect(not t.ok(f"if block 130 {y} 100 {STONE}") and not t.all_there(), "with keep_inventory there is no grave")


def others(t):
    """Nobody else gets at it, nor does anything else."""
    p, y = t.p, t.fy
    q = join("Robber", t.out)
    t.run("gamemode survival Robber")
    t.outfit()
    t.put(p, 200.5, y, 200.5)
    t.dies(p, "damage {} 1000 arrow by Robber")
    t.back(p)
    t.put(q, 200.5, y, 202.5)
    q.chat.clear()
    q.use_on(200, y, 200, 2)
    q.pump(0.5)
    q.dig(200, y, 200)
    q.pump(0.5)
    q.sneak(True)
    q.pump(1.5)
    q.sneak(False)
    expect(t.ok(f"if block 200 {y} 200 {STONE}") and not t.has("container.*", "*", "Robber"), "somebody else gets nothing")
    t.run(f"summon creeper 201.5 {y} 200.5 {{ignited:1b,Fuse:1,ExplosionRadius:6b}}", 1.2)
    t.run(f"setblock 198 {y} 200 piston[facing=east]")
    t.run(f"setblock 199 {y} 200 slime_block")
    t.run(f"setblock 197 {y} 200 redstone_block", 0.8)
    expect(t.ok(f"if block 200 {y} 200 {STONE}"), "neither a creeper nor a piston moves the stone")
    t.run(f"fill 197 {y} 200 199 {y} 200 air")
    t.run(f"setblock 200 {y} 200 air")
    t.put(p, 204.5, y, 200.5)
    p.pump(1.5)
    expect(t.ok(f"if block 200 {y} 200 {STONE}"), "a stone that a command took away comes back with its owner")
    # An operator in creative mode does not break it by mistake.
    t.put(t.op, 200.5, y, 202.5)
    t.op.dig(200, y, 200)
    t.op.pump(0.5)
    expect(t.ok(f"if block 200 {y} 200 {STONE}"), "an operator does not open it by mistake")
    t.put(p, 200.5, y, 202.0)
    p.sneak(True)
    p.pump(1.5)
    p.sneak(False)
    wrong = t.all_there()
    expect(not wrong, f"sneaking beside it opens it too ({wrong})")
    q.sock.close()
    Bot.online.remove(q)


def places(t):
    """Deaths where there is no ground to put a stone on."""
    p, y = t.p, t.fy
    t.outfit()
    t.put(p, 300.5, y + 40, 300.5)
    t.dies(p, wait=0.4)
    t.back(p)
    expect(t.ok(f"if block 300 {y} 300 {STONE}"), "who dies in the air gets it on the ground below")
    t.outfit()
    t.run(f"fill 318 {y} 298 322 {y + 3} 302 oak_planks", 0.4)
    t.run(f"setblock 320 {y + 1} 300 rail")
    t.run(f"fill 319 {y + 1} 299 321 {y + 2} 301 air replace oak_planks", 0.3)
    t.put(p, 320.5, y + 1, 300.5)
    t.dies(p)
    t.back(p)
    g = t.graves()[0]
    expect(t.ok(f"if block 320 {y + 1} 300 rail") and t.stone(g) and g[2] == y + 1, f"on a rail it stands beside it ({g})")
    # Lava: on the shore.
    t.outfit()
    t.run(f"fill 338 {y - 2} 298 342 {y - 1} 302 lava", 0.4)
    t.put(p, 340.5, y - 1, 300.5)
    t.dies(p, wait=0.5)
    t.back(p)
    g = t.graves()[0]
    expect(t.stone(g) and (abs(g[1] - 340) == 3 or abs(g[3] - 300) == 3) and g[2] == y, f"in lava it stands on the shore ({g})")
    t.run(f"fill 338 {y - 2} 298 342 {y - 1} 302 stone")
    # Water, and it is there again.
    t.outfit()
    t.run(f"fill 358 {y - 2} 298 362 {y - 1} 302 water", 0.4)
    t.put(p, 360.5, y - 1, 300.5)
    t.dies(p)
    t.back(p)
    g = t.graves()[0]
    expect(t.stone(g) and g[1:4] == (360, y - 2, 300), f"in water it stands on its floor ({g})")
    t.put(p, 360.5, y, 303.5)
    p.use_on(360, y - 2, 300, 1)
    p.pump(0.6)
    expect(t.ok(f"if block 360 {y - 2} 300 water") and not t.all_there(), "and the water closes over it when it is opened")
    # The void below the End.
    t.outfit()
    t.world = "minecraft:the_end"
    t.run("execute in the_end run forceload add 990 990 1010 1010", 1.5)
    t.run("execute in the_end run fill 998 70 998 1002 70 1002 end_stone", 0.6)
    t.run("execute in the_end run tp Digger 1000.5 71 1000.5", 1.0)
    p.pump(0.5)
    for _ in range(3):
        p.move(1000.5, 71, 1000.5)
        p.pump(0.6)
    t.run("execute in the_end run tp Digger 1010.5 -100 1000.5", 0.3)
    t.dies(p, wait=0.6)
    t.back(p)
    g = t.graves()[0]
    expect(t.stone(g) and g[2] == 71 and abs(g[1] - 1000) <= 2, f"in the void it stands where they last stood ({g})")
    said = re.sub("§.", "", " ".join(p.chat))
    expect("in the End" in said, f"and they are told which world ({said[-160:]})")
    t.world = "minecraft:overworld"


def admin(t):
    """The commands."""
    p, y = t.p, t.fy
    t.run("graves remove 999")
    t.outfit()
    t.put(p, 400.5, y, 400.5)
    t.dies(p)
    t.back(p)
    p.chat.clear()
    p.say("/graves") if False else p.run("graves", 0.6)
    said = re.sub("§.", "", " ".join(p.chat))
    expect(f"400 {y} 400" in said, f"/graves tells players of their own ({said[-200:]})")
    said = " ".join(p.run("graves of Digger", 0.5) + p.run("graves restore 1", 0.5))
    expect("#" not in said and "stands" not in said, "but not the rest")
    n = t.graves()[0]
    expect(n[1:4] == (400, y, 400) and not n[4], f"/graves of <player> ({n})")
    t.run(f"graves remove {n[0]}", 0.5)
    expect(not t.ok(f"if block 400 {y} 400 {STONE}") and next(g for g in t.graves() if g[0] == n[0])[4], "/graves remove takes one away")
    t.run(f"graves restore {n[0]}", 0.6)
    expect(t.ok(f"if block 400 {y} 400 {STONE}"), "/graves restore brings it back")
    t.put(p, 402.5, y, 400.5)
    p.dig(400, y, 400)
    p.pump(0.6)
    wrong = t.all_there()
    expect(not wrong, f"with everything in it ({wrong})")


def spawn(t):
    """In the protected land around the spawn, where a click of a player is not heard."""
    p, y = t.p, t.fy
    t.outfit()
    t.put(p, 3.5, y, 3.5)
    t.dies(p)
    t.back(p)
    g = t.graves()[0]
    t.put(p, g[1] + 0.5, y, g[3] + 2.0)
    p.use_on(g[1], g[2], g[3], 2)
    p.pump(0.5)
    print("NOTE a click opens it there:", not t.stone(g))
    p.sneak(True)
    p.pump(1.5)
    p.sneak(False)
    wrong = t.all_there()
    expect(not wrong and not t.stone(g), f"sneaking beside it opens it ({wrong})")


def company(t):
    """Beside Guide, Waystones, Saga and Maps, whose own things have their own ways when somebody dies."""
    p, y = t.p, t.fy
    t.put(p, 200.5, y, 200.5)
    t.outfit()
    p.pump(1.0)
    for slot, item in (("hotbar.8", "guide:menu"), ("inventory.5", "waystones:memorial_charm"), ("hotbar.2", "compass")):
        t.run(f"item replace entity Digger {slot} with {item}", 0.15)
    t.dies(p)
    p.chat.clear()
    t.back(p)
    p.pump(1.5)
    said = " ".join(p.chat)
    expect("Your charm marks where you died" in said, f"the memorial charm of Waystones works ({said[:200]})")
    count = re.findall(r"(\d+) match", t.run("clear Digger guide:menu 0"))
    expect(count[:1] == ["1"], f"they have the menu once ({count})")
    t.put(p, 202.5, y, 200.5)
    p.pump(0.5)
    p.dig(200, y, 200)
    p.pump(0.8)
    wrong = t.all_there()
    expect(not wrong and t.has("hotbar.2", "compass"), f"one hit gives the rest back ({wrong})")
    count = re.findall(r"(\d+) match", t.run("clear Digger guide:menu 0"))
    expect(count[:1] == ["1"], f"and they still have the menu once ({count})")


def leave(t):
    t.outfit()
    t.put(t.p, 500.5, t.fy, 500.5)
    t.dies(t.p)
    t.back(t.p)
    expect(t.ok(f"if block 500 {t.fy} 500 {STONE}"), "a grave to come back to")
    t.run("save-all", 1.0)


def again(t):
    p, y = t.p, t.fy
    t.run("clear Digger")
    t.put(p, 502.5, y, 500.5)
    p.pump(1.5)
    expect(t.ok("if entity @e[type=text_display,tag=gravestones]"), "after a restart its words are there")
    p.dig(500, y, 500)
    p.pump(0.6)
    wrong = t.all_there()
    expect(not wrong, f"and everything in it ({wrong})")


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    t = Test(out)
    for part in sys.argv[5:] or ["things", "others", "places", "admin"]:
        print("==", part, flush=True)
        globals()[part](t)
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(not all(RESULTS))


main()
