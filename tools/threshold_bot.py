#!/usr/bin/env python3
"""End-to-end test of the Threshold plugin on a real Flint server, with two of Flint's own scripted
Java clients (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a new flat world with threshold.wasm in plugins/, spawn_protection = 0 and
ops.json naming GateOp at level 4:

    python3 tools/threshold_bot.py ops > <server folder>/ops.json
    python3 tools/threshold_bot.py <flint tools folder> <host> <port> <outdir> [part...]

Parts: key, things, nether, and only when named: again (after a restart of the server on which `key` ran before).
"""

import hashlib
import json
import re
import sys
import time
import uuid


def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:GateOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": "GateOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
KEY = "threshold:key"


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
        self.op = join("GateOp", out)
        for line in ("gamerule spawn_mobs false", "gamerule advance_time false", "time set noon", "gamemode creative GateOp"):
            self.op.run(line, 0.1)
        self.p = join("Walker", out)
        self.p.pump(0.5)
        self.y = -60

    def run(self, line, wait=0.2):
        return " ".join(self.op.run(line, wait))

    def ok(self, test):
        return "passed" in self.run(f"execute {test}").lower()

    def put(self, x, y, z, yaw=180, dim="overworld"):
        self.run(f"execute in minecraft:{dim} run tp Walker {x} {y} {z} {yaw} 0", 0.4)
        self.p.pump(0.6)
        self.p.move(*self.p.pos)
        self.p.pump(0.3)

    def at(self):
        dim = re.search(r'"minecraft:(\w+)"', self.run("data get entity Walker Dimension"))
        x, y, z = [float(v) for v in re.search(r"\[(-?[\d.]+)d, (-?[\d.]+)d, (-?[\d.]+)d\]", self.run("data get entity Walker Pos")).groups()]
        return dim and dim.group(1), x, y, z

    def walk(self, dx, dz, steps):
        """Steps of the game's own size, until somebody moves the player."""
        self.p.pk.clear()
        for _ in range(steps):
            x, y, z = self.p.pos
            self.p.move(x + dx, y, z + dz)
            here = list(self.p.pos)
            self.p.pump(0.05)
            if any(abs(a - b) > 1 for a, b in zip(here, self.p.pos)):
                break
        self.p.pump(0.5)

    def links(self):
        m = re.search(r"(\d+) linked", re.sub("§.", "", self.run("threshold list", 0.4)))
        return int(m.group(1)) if m else None

    def frames(self):
        """A doorway along x at z = 0, and one along z at x = 40."""
        y = self.y
        for line in (f"fill -2 {y} -20 60 {y + 8} 20 air", f"fill 0 {y} 0 4 {y + 3} 0 stone", f"fill 1 {y} 0 3 {y + 2} 0 air", f"fill 40 {y} 0 40 {y + 3} 4 stone", f"fill 40 {y} 1 40 {y + 2} 3 air"):
            self.run(line, 0.1)

    def link(self):
        y = self.y
        self.put(2.5, y, 3.5)
        self.p.use_on(0, y + 1, 0, 3)
        self.p.pump(0.4)
        self.put(43.5, y, 2.5, 90)
        self.p.use_on(40, y + 1, 0, 5)
        self.p.pump(0.4)


def key(t):
    y = t.y
    t.frames()
    t.run("gamemode survival Walker")
    t.run("clear Walker")
    t.run("item replace entity Walker hotbar.0 with threshold:key 2")
    t.link()
    expect(t.links() == 1, "a player in survival links two doorways with a key")
    expect(t.ok(f"if items entity Walker hotbar.0 {KEY}[count=1]"), "which takes one key")
    t.put(2.5, y, 2.5)
    t.walk(0, -0.2, 30)
    dim, x, _, z = t.at()
    expect(40 < x < 43 and abs(z - 2.5) < 0.6, f"walking in at the one is out at the other ({x:.2f} {z:.2f})")
    t.put(42.5, y, 2.5, 90)
    t.walk(-0.2, 0, 30)
    dim, x, _, z = t.at()
    expect(0 < z < 3 and abs(x - 2.5) < 0.6, f"and back again ({x:.2f} {z:.2f})")
    # (Not at once to the other side of the same doorway: a step that short counts as walking through.)
    t.put(20.5, y, -10.5)
    t.put(2.5, y, -2.5, 0)
    t.walk(0, 0.2, 30)
    dim, x, _, z = t.at()
    expect(37 < x < 40.6 and abs(z - 2.5) < 0.6, f"from behind it leads behind the other ({x:.2f} {z:.2f})")


def things(t):
    y = t.y
    if not t.links():
        t.frames()
        t.run("gamemode creative Walker")
        t.run("item replace entity Walker hotbar.0 with threshold:key 2")
        t.link()
    t.put(2.5, y, 6.5)
    t.run('summon item 2.5 %s 1.5 {Item:{id:"minecraft:emerald",count:3},Motion:[0d,0.1d,-0.7d],PickupDelay:200s}' % (y + 0.5), 0.8)
    expect(t.ok(f"positioned 41 {y} 2.5 if entity @e[type=item,distance=..9]"), "an item thrown in comes out at the other")
    expect(t.ok('if entity @e[type=item,limit=1,nbt={Item:{id:"minecraft:emerald",count:3}}]'), "all of it")
    t.run(f"summon arrow 2.5 {y + 1}.5 2.5 {{Motion:[0d,0d,-1.2d]}}", 0.8)
    expect(t.ok(f"positioned 41 {y} 2.5 if entity @e[type=arrow,distance=..30]"), "and an arrow")
    t.run(f"summon pig 2.5 {y} 1.6 {{Motion:[0d,0d,-0.9d],Tags:[p]}}", 0.8)
    expect(t.ok(f"positioned 41 {y} 2.5 if entity @e[type=pig,tag=p,distance=..5]"), "a pig pushed in too")
    # What is seen of a thing with something in it must never be a second one.
    t.run(f"summon chest_minecart 45.5 {y} 2.5 {{Items:[{{Slot:0b,id:\"minecraft:diamond\",count:5}}]}}")
    t.run(f"summon item 44.5 {y} 1.5 {{Item:{{id:\"minecraft:diamond\",count:1}},PickupDelay:32767s}}")
    t.put(2.5, y, 3.5)
    t.p.pump(1.0)
    expect(t.ok("if entity @e[tag=threshold,type=minecart]"), "a cart with a chest is seen as a cart")
    expect(not t.ok("if entity @e[tag=threshold,type=chest_minecart]") and not t.ok("if entity @e[tag=threshold,type=item]"), "in which nothing is, and an item as a picture of it")
    # A player is seen with what they wear and hold.
    t.run("item replace entity GateOp armor.chest with diamond_chestplate")
    t.run("item replace entity GateOp weapon.offhand with torch")
    t.run(f"tp GateOp 44.5 {y} 2.5", 1.5)
    t.p.pump(1.0)
    worn = t.run("execute as @e[type=mannequin] run data get entity @s equipment", 0.4)
    expect("diamond_chestplate" in worn and "torch" in worn, f"a player is seen with armor and what they hold ({worn[-160:]})")
    t.run("clear GateOp")
    t.run(f"tp GateOp 2.5 {y} 70.5", 0.5)
    # What really stands behind the frame is not on the other side.
    hidden = lambda tag: t.ok(f'if data entity @e[tag={tag},limit=1] "flint:seen_by"')
    t.run(f"summon cow 2.5 {y} -6.5 {{NoAI:1b,Tags:[behind]}}")
    t.run(f"summon cow 12.5 {y} -2.5 {{NoAI:1b,Tags:[beside]}}")
    t.p.pump(0.6)
    expect(hidden("behind") and not hidden("beside"), "a cow behind the frame is hidden, one beside it is not")
    t.put(8.5, y, -4.5)
    expect(not hidden("behind"), "and is there again for who walks round the frame")
    t.put(2.5, y, 3.5)
    expect(hidden("behind"), "(hidden once more)")
    # A player there neither. (The game is told of bodies that come and go. Beside it first: where one joins is chance.)
    t.run(f"tp GateOp 12.5 {y} -2.5", 0.8)
    t.p.pump(1.0)
    t.p.events.clear()
    t.run(f"tp GateOp 2.5 {y} -5.5", 0.8)
    t.p.pump(1.0)
    gone = [i for e in t.p.events if e[0] == "remove" for i in e[1]]
    expect(gone, "a player behind the frame is not seen either")
    t.p.events.clear()
    t.run(f"tp GateOp 12.5 {y} -2.5", 0.8)
    t.p.pump(1.0)
    expect(any(e[0] == "add_entity" and e[1] in gone for e in t.p.events), "and is there again beside it")
    t.run(f"tp GateOp 2.5 {y} 70.5")
    t.put(2.5, y, 70.5)
    t.p.pump(1.0)
    expect(not t.ok("if entity @e[tag=threshold]"), "nobody near: no likeness is left")
    expect(not hidden("behind"), "and nothing hidden")
    t.run("kill @e[type=!player]")


def nether(t):
    y = t.y
    # Somebody has stood there for a while when the portal comes, and nobody has been through it.
    t.run("gamemode creative Walker")
    t.put(-38, y + 1, 44.5)
    t.p.pump(7.0)
    t.run(f"fill -40 {y} 40 -37 {y + 4} 40 obsidian")
    t.run(f"fill -39 {y + 1} 40 -38 {y + 3} 40 nether_portal[axis=x]")
    start = time.time()
    shown = lambda: re.search(r'"shown": ?[1-9]', str(t.run("execute as Walker run threshold status", 0.4)))
    while not (seen := shown()) and time.time() < start + 25:
        t.p.pump(0.5)
    expect(seen, f"a portal nobody has been through shows the Nether ({time.time() - start:.1f} s after it was put there)")
    t.p.pump(3.0)
    expect(not t.ok("if entity @e[type=item,tag=threshold]") and not t.ok("in the_nether if entity @e[type=item,tag=threshold]"), "and what was sent ahead for it is gone")
    t.run(f"fill -40 {y} 41 -37 {y} 46 stone")
    t.put(-38, y + 1, 41.8)
    t.walk(0, -0.2, 20)
    dim, *_ = t.at()
    expect(dim == "the_nether", f"walking through a Nether portal is being in the Nether at once ({dim})")
    t.p.pump(1.5)
    expect(t.at()[0] == "the_nether", "and staying there")


def again(t):
    expect(t.links() == 1, "after a restart the doorways are linked still")
    expect(not t.ok("if entity @e[tag=threshold]"), "and no likeness has been left in the world")
    t.put(2.5, t.y, 2.5)
    t.walk(0, -0.2, 30)
    expect(t.at()[1] > 38, "and one walks through as before")


PARTS = {"key": key, "things": things, "nether": nether, "again": again}
wanted = sys.argv[5:] or ["key", "things", "nether"]
javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
test = Test(sys.argv[4])
for part in wanted:
    print("--", part, flush=True)
    PARTS[part](test)
print("PASS: all of it" if all(RESULTS) else f"FAILED: {RESULTS.count(False)}")
sys.exit(0 if all(RESULTS) else 1)
