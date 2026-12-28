#!/usr/bin/env python3
"""Runs Create's look tests (plugins/create/testbench) as a player does, with Flint's own scripted
Java client, and checks that each machine works, that the test can be started again while it runs,
and that stopping it leaves nothing behind. The server runs in offline mode on a flat creative world
(allow_flight = true) with create.wasm and testbench.wasm, and ops.json from tools/create_bot.py:

    python3 tools/create_bot.py ops > <server folder>/ops.json
    python3 tools/create_looks_bot.py <flint tools folder> <host> <port> <outdir> [test ...]

The machines stand 60 blocks apart and run at the same time. Name some of the tests to split them over several servers.
"""

import os
import re
import sys
import time
import tomllib

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "create", "testbench")
RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


class Machine:
    """One test, built with the player at (0, fy, z)."""

    def __init__(self, op, name, fy, z):
        self.op, self.name, self.fy, self.z = op, name, fy, z
        with open(os.path.join(FOLDER, name + ".toml"), "rb") as f:
            self.test = tomllib.load(f)
        # The box it is built in is what the end of the test clears.
        clear = next(c for c in self.test["stop"] if c.startswith("create clear "))
        self.box = [int(w[1:] or 0) for w in clear.split()[2:]]

    def at(self, x, y, z):
        return f"{x} {self.fy + y} {self.z + z}"

    def go(self, x=0, y=0, z=0, secs=0.4):
        self.op.run(f"tp CreateOp {x + 0.5} {self.fy + y} {self.z + z + 0.5}", secs)

    def start(self):
        self.go(secs=0.8)
        self.op.chat.clear()
        return self.op.run(f"tests run create:{self.name}", 1.0)

    def info(self, x, y, z):
        return " ".join(self.op.run("create info " + self.at(x, y, z), 0.25))

    def items(self, x, y, z):
        """What a chest holds, as {item: how many}."""
        r = " ".join(self.op.run(f"data get block {self.at(x, y, z)} Items", 0.25))
        out = {}
        for own, n, i in re.findall(r'(?:"flint:item": ?"([^"]+)"\}\}, ?)?count: ?(\d+), ?Slot: ?\d+b, ?id: ?"([^"]+)"', r):
            out[own or i] = out.get(own or i, 0) + int(n)
        return out

    def block(self, x, y, z, block):
        return any("passed" in r for r in self.op.run(f"execute if block {self.at(x, y, z)} {block}", 0.12))

    def lying(self, kind="item"):
        """How many entities there are in and around its box."""
        a, b = self.box[:3], self.box[3:]
        box = f"x={a[0] - 1},y={self.fy + a[1] - 1},z={self.z + a[2] - 1},dx={b[0] - a[0] + 2},dy={b[1] - a[1] + 4},dz={b[2] - a[2] + 2}"
        r = " ".join(self.op.run(f"execute if entity @e[type={kind},{box}]", 0.25))
        m = re.search(r"Count: ?(\d+)", r)
        return int(m[1]) if m else 0

    def places(self):
        """Where the first few displays in its box are: what moves, moves these."""
        a, b = self.box[:3], self.box[3:]
        box = f"x={a[0] - 1},y={self.fy + a[1] - 1},z={self.z + a[2] - 1},dx={b[0] - a[0] + 2},dy={b[1] - a[1] + 4},dz={b[2] - a[2] + 2}"
        return list(self.op.run(f"execute as @e[type=!player,type=!item,{box}] run data get entity @s Pos", 0.3))

    def use(self, x, y, z):
        """A click on the lever there, from beside it."""
        self.go(x - 2, y, z)
        self.op.use_on(x, self.fy + y, self.z + z, 1)
        self.op.pump(0.3)

    def empty(self):
        a, b = self.box[:3], self.box[3:]
        far = f"{a[0]} {self.fy + a[1] + 100} {self.z + a[2]}"
        return any("Count: 0" in r for r in self.op.run(f"execute if blocks {self.at(*a)} {self.at(*b)} {far} masked", 0.4))


def has(t, *words):
    return all(w in t for w in words)


def check(m):
    """What each machine has done after a while: whether it is right, and what was seen."""
    n = m.name
    if n == "gears":
        t = [m.info(*p) for p in ((5, 1, 0), (6, 2, 2), (9, 1, 2), (8, 2, 4), (9, 1, 3))]
        return all(re.search(r"§f-?[1-9]\d* RPM", x) for x in t), t
    if n == "harvester":
        t, lie = m.info(10, 3, 0), m.lying()
        cut = [m.block(x, 0, z, "wheat") and not m.block(x, 0, z, "wheat[age=7]") for x in range(4, 17, 3) for z in (-5, -2, 2, 5)]
        return has(t, "turning") and any(cut) and lie == 0, f"{t}, {sum(cut)} of {len(cut)} plants cut, {lie} lie about"
    if n == "treefarm":
        lie, seen = m.lying(), 4
        for _ in range(30):
            seen = min(seen, sum(m.block(x, 4, z, "oak_log") for x in (7, 13) for z in (-3, 3)))
            if seen < 2:
                break
            m.op.pump(0.5)
        return seen < 2 and lie == 0, f"{seen} trees left standing, {lie} lie about"
    if n == "windmill":
        t, flour = m.info(14, 11, 0), m.items(18, 0, 1)
        return has(t, "turning") and flour.get("create:wheat_flour", 0) > 0, f"{t}, {flour}"
    if n == "drill":
        for _ in range(20):
            if "extended" in m.info(6, 1, -2):
                break
            m.op.pump(0.5)
        through = m.block(6, 2, 10, "create:mechanical_drill") and m.block(6, 1, 5, "create:piston_extension_pole") and m.block(6, 2, 5, "air")
        m.use(5, 2, -2)
        m.op.pump(9.0)
        got = m.items(6, 2, -1)
        return through and got.get("minecraft:cobblestone", 0) > 30 and "minecraft:raw_iron" in got, f"through: {through}, {got}"
    if n == "crane":
        down = m.info(10, 9, 0)
        m.use(7, 1, 0)
        m.op.pump(9.0)
        up, raised = m.info(10, 9, 0), m.block(10, 5, 0, "spruce_planks")
        m.use(7, 1, 0)
        m.op.pump(9.0)
        again = m.block(10, 0, 0, "spruce_planks")
        return has(down, "rope §f5") and has(up, "rope §f0") and raised and again, f"{down} / {up} / raised: {raised}, down again: {again}"
    if n == "elevator":
        seen = set()
        for _ in range(13):
            seen.update(re.findall(r"at §f(-?\d+)", m.info(8, 13, 0)))
            m.op.pump(1.5)
        floors = {str(m.fy + y) for y in (1, 5, 9)}
        return floors <= seen, f"the cabin was at {sorted(seen)}, the floors are {sorted(floors)}"
    if n == "clock":
        t = m.info(8, 6, 0)
        return has(t, "showing the time", "2 hands"), t
    if n == "ironline":
        got = m.items(6, 2, 6)
        return got == {"create:iron_sheet": 24}, got
    if n == "oreworks":
        got = m.items(6, 0, 6)
        return got.get("minecraft:iron_nugget", 0) >= 144 and "minecraft:raw_iron" not in got and m.lying("item") < 12, got
    if n == "brass":
        t = m.info(6, 0, 6)
        return "create:brass_ingot" in t, t
    if n == "steam":
        t = [m.info(6, 3, 1), m.info(11, 3, 2)]
        m.use(6, 4, -2)
        w = m.info(8, 4, -2)
        return all(has(x, "§f64 RPM") for x in t) and has(w, "§asteam", "powered"), f"{t}, {w}"
    if n == "arm":
        seen = set()
        for _ in range(24):
            seen.update((z, "gold" in m.info(8, 0, z)) for z in (-3, 3))
        return {(-3, True), (3, True), (-3, False), (3, False)} <= seen, f"the depots were {sorted(seen)}"
    if n == "train":
        seen = set()
        for _ in range(40):
            for x, name in ((7, "Near"), (23, "Far")):
                t = " ".join(m.op.run(f"create station {m.at(x, 0, 0)} name {name}", 0.25))
                if "a train is here" in t:
                    seen.add(name)
            if len(seen) == 2:
                break
        return len(seen) == 2, f"it was at {sorted(seen)}"
    if n == "cart":
        cut = {x: sum(m.block(x, 0, z, "wheat") and not m.block(x, 0, z, "wheat[age=7]") for z in range(-3, 9, 3)) for x in (5, 9)}
        lie, a = m.lying(), m.places()
        m.op.pump(1.0)
        b = m.places()
        return all(cut.values()) and lie == 0 and a != b, f"cut on each side: {cut}, {lie} lie about, {a} then {b}"
    raise KeyError(n)


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    os.makedirs(out, exist_ok=True)
    javabot.setup(host, port, out, {})
    op = join("CreateOp", out)
    for line in ("gamerule spawn_mobs false", "gamerule advance_time false", "difficulty peaceful"):
        op.run(line, 0.2)
    op.run("tp CreateOp 0.5 ~ 0.5", 0.6)
    fy = int(round(op.pos[1]))
    names = sys.argv[5:] or sorted(f[:-5] for f in os.listdir(FOLDER) if f.endswith(".toml"))
    # (Those that need the longest first.)
    slow = ["oreworks", "ironline", "windmill", "brass"]
    names.sort(key=lambda n: slow.index(n) if n in slow else len(slow))
    machines = [Machine(op, n, fy, i * 60) for i, n in enumerate(names)]
    began = time.time()
    for m in machines:
        said = m.start()
        wrong = [s for s in said if "§c" in s and "§6Create" not in s]
        expect(any("is started" in s for s in said) and not wrong, f"{m.name} starts ({wrong or 'nothing wrong'})")
    for m in [m for m in machines if m.name not in slow] + [m for m in machines if m.name in slow]:
        if m.name in slow:
            op.pump(max(0.0, 55.0 - (time.time() - began)))
        m.go()
        ok, seen = check(m)
        expect(ok, f"{m.name} works ({seen})")
    # Again while it runs: the old one goes, a whole new one comes.
    again = [m for m in machines if m.name in ("harvester", "train", "elevator")]
    for m in again:
        said = m.start()
        wrong = [s for s in said if "§c" in s]
        expect(any("is started" in s for s in said) and not wrong and len(m.places()) > 0, f"{m.name} starts again while it runs ({wrong or 'nothing wrong'})")
    # From far away, as the item allows.
    op.run(f"tp CreateOp 2000.5 {fy + 20} 0.5", 1.0)
    op.run("tests stop", 3.0)
    for m in machines:
        m.go(secs=0.8)
        left = [m.lying(k) for k in ("item", "block_display", "item_display", "minecart", "experience_orb", "interaction")]
        expect(m.empty() and not any(left), f"{m.name} leaves nothing behind (entities: {left})")
    r = " ".join(op.run("forceload query", 0.4))
    expect("no force" in r.lower(), f"no land is kept loaded ({r})")
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
