#!/usr/bin/env python3
"""Whether what Create turns keeps its glue when the server is restarted, and when it is killed;
and whether the clock towers of Landmarks mend that an older Create left standing still.

    python3 tools/create_restart_bot.py <flint binary> <flint tools folder> <folder with create.wasm and landmarks.wasm> [old=<folder with the two before 0.1.26>] [part ...]

Parts: clean, piston, crash, mended, wheels, others; and for pistons, pulleys, elevators and gantries on their way:
stopped, killed, rest, putdown, again, ridden; for loaded carts, trains, couplings and what they hold: rolled,
rollkilled, rollrest, rolldown, shared. mended, wheels and others need the old files. About a minute each;
each has a server of its own.
"""

import glob
import hashlib
import json
import os
import re
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import uuid

flint, tools, new = (os.path.abspath(a) for a in sys.argv[1:4])
old = next((os.path.abspath(a[4:]) for a in sys.argv[4:] if a.startswith("old=")), None)
sys.path.insert(0, tools)
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
G = -60  # the first block above a flat world's ground
T = (200, G, 200)  # the tower
HOUR, MINUTE = 11, 10  # blocks in the hands of its clocks


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def offline(name):
    h = bytearray(hashlib.md5(b"OfflinePlayer:" + name.encode()).digest())
    h[6], h[8] = (h[6] & 0x0F) | 0x30, (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


def free():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Server:
    def __init__(self, wasm):
        self.dir = tempfile.mkdtemp(prefix="create_restart")
        os.mkdir(f"{self.dir}/plugins")
        self.port = free()
        with open(f"{self.dir}/flint.toml", "w") as f:
            f.write('online_mode = false\nlevel_type = "flat"\ndifficulty = "peaceful"\nallow_flight = true\ngenerator_settings = \'{"biome":"minecraft:plains","layers":[{"block":"minecraft:bedrock","height":1},{"block":"minecraft:dirt","height":2},{"block":"minecraft:grass_block","height":1}],"structure_overrides":[]}\'\n'
                    f'[java]\nbind = "127.0.0.1:{self.port}"\n[bedrock]\nbind = "127.0.0.1:{free()}"\n')
        with open(f"{self.dir}/ops.json", "w") as f:
            json.dump([{"uuid": offline("CreateOp"), "name": "CreateOp", "level": 4, "bypassesPlayerLimit": False}], f)
        self.start(wasm)

    def start(self, wasm=None):
        for n in ("create", "landmarks") if wasm else ():
            shutil.copy(f"{wasm}/{n}.wasm", f"{self.dir}/plugins/")
        log = open(f"{self.dir}/log", "w")
        self.proc = subprocess.Popen([flint], cwd=self.dir, stdin=subprocess.PIPE, stdout=log, stderr=subprocess.STDOUT, text=True)
        for _ in range(240):
            if "Bedrock Edition listening" in open(f"{self.dir}/log").read():
                break
            time.sleep(0.25)
        else:
            raise SystemExit("the server did not start: " + self.dir)
        javabot.setup("127.0.0.1", self.port, self.dir, {})
        self.op = join("CreateOp", self.dir)

    def stop(self, kill=False):
        self.op.sock.close()
        if kill:
            self.proc.send_signal(signal.SIGKILL)
        else:
            self.proc.stdin.write("stop\n")
            self.proc.stdin.flush()
        self.proc.wait(60)

    def again(self, kill=False, wasm=None, secs=9):
        self.stop(kill)
        self.start(wasm)
        self.op.pump(secs)

    def run(self, line, secs=0.15):
        return " ".join(self.op.run(line, secs))

    def save(self):
        self.run("save-all", 2.5)

    def block(self, x, y, z, what):
        return "Test passed" in self.run(f"execute if block {x} {y} {z} {what}", 0.25)

    def structures(self, x, y, z, far=2):
        """How many blocks each structure there has, and how it is turned."""
        out = []
        for said in self.op.run(f"execute positioned {x}.5 {y}.5 {z}.5 as @e[type=block_display,distance=..{far}] run data get entity @s flint:structure", 0.4):
            if "turn" in said:
                out.append((len(re.findall(r"\bat: ?\[", said)), re.search(r"turn: ?\[([^\]]*)", said).group(1)))
        return sorted(out)

    def turning(self, x, y, z, secs=2.2):
        """The sizes of the structures there, and whether they turn."""
        a = self.structures(x, y, z)
        self.op.pump(secs)
        b = self.structures(x, y, z)
        return [n for n, _ in b], a != b and len(a) == len(b)


def level(s):
    for line in ("gamemode creative", "gamerule spawn_mobs false", "gamerule advance_time true", "gamerule random_tick_speed 0", "gamemode spectator"):
        s.run(line)


def machines(s):
    """A clock and a bearing with glue and nothing else that holds their blocks, a chassis with
    slime, and a gantry; the motors come later."""
    for line in (f"tp CreateOp 10 {G + 6} -8", ):
        s.run(line, 1.5)
    for line in (
        f"setblock 0 {G + 5} 0 create:clockwork_bearing[facing=south]", f"fill 0 {G + 5} 1 0 {G + 8} 1 stone", f"fill 0 {G + 5} 2 0 {G + 9} 2 gold_block",
        f"create glue 0 {G + 5} 1 0 {G + 8} 1", f"create glue 0 {G + 5} 2 0 {G + 9} 2",
        f"setblock 10 {G + 1} 0 create:mechanical_bearing[facing=up]", f"fill 10 {G + 2} 0 13 {G + 2} 0 stone", f"create glue 10 {G + 2} 0 13 {G + 2} 0",
    ):
        s.run(line)
    s.op.pump(0.5)


CLOCK, BEARING = (0, G + 5, 1), (10, G + 2, 0)


def motors(s, on=True):
    s.run(f"setblock 0 {G + 5} -1 " + ("create:creative_motor[facing=south]" if on else "air"))
    s.run(f"setblock 10 {G} 0 " + ("create:creative_motor[facing=up]" if on else "air"), 2)


def whole(s, what):
    c, b = s.turning(*CLOCK), s.turning(*BEARING)
    expect(c == ([4, 5], True) and b == ([4], True), f"{what}: both hands of the clock and the bearing turn whole {c} {b}")


def anew(s, what):
    """Stops them and sets them going again: that is when the glue is needed."""
    motors(s, False)
    still = s.structures(*CLOCK), s.structures(*BEARING)
    motors(s)
    whole(s, f"{what}, stopped ({still}) and started again")


def clean():
    s = Server(new)
    level(s)
    machines(s)
    motors(s)
    whole(s, "at first")
    s.again()
    whole(s, "after a restart")
    s.again()
    whole(s, "after another one")
    anew(s, "after two restarts")
    motors(s, False)
    s.again()
    motors(s)
    whole(s, "after a restart at rest")
    return s


def piston():
    """A piston on its way when the server stops puts its load down with its glue."""
    s = Server(new)
    level(s)
    for line in (f"tp CreateOp 10 {G + 6} -8", f"fill -24 {G + 1} 20 -1 {G + 1} 20 create:piston_extension_pole[facing=east]", f"setblock 0 {G + 1} 20 create:mechanical_piston[facing=east]",
                 f"fill 1 {G + 1} 20 1 {G + 3} 20 gold_block", f"create glue 1 {G + 1} 20 1 {G + 3} 20"):
        s.run(line, 0.6)
    for a, b, f in ((19, 21, "south"), (21, 19, "north")):
        s.run(f"setblock 0 {G + 1} {b} air")
        s.run(f"setblock 0 {G + 1} {a} create:creative_motor[facing={f}]", 1.2)
        if s.block(1, G + 3, 20, "air"):
            break
    expect(s.block(1, G + 3, 20, "air"), "the piston takes its load along")
    s.again()
    for z in (19, 21):  # (It has gone on.)
        s.run(f"setblock 0 {G + 1} {z} air", 0.5)
    at = [x for x in range(1, 27) if s.block(x, G + 3, 20, "gold_block") and s.block(x, G + 2, 20, "gold_block")]
    s.stop()
    db = sqlite3.connect(glob.glob(f"{s.dir}/plugins/sqlite.databases/**/create*", recursive=True)[0])
    glue = db.execute("SELECT x, data FROM things WHERE kind = 'glue'").fetchall()
    db.close()
    expect(len(at) == 1 and at[0] > 1 and glue == [(at[0], f"{at[0]}|{G + 3}|20")], f"its load is put down where it got to, with its glue ({at}, {glue})")
    s.start()
    return s


def crash():
    s = Server(new)
    level(s)
    machines(s)
    s.save()
    motors(s)
    whole(s, "at first")
    s.stop(kill=True)
    s.start()
    s.op.pump(3)
    c = s.block(0, G + 8, 1, "stone"), s.block(13, G + 2, 0, "stone")
    expect(all(c), f"killed after they were picked up: the world has them at rest again {c}")
    motors(s)
    s.op.pump(6)  # (They look for what they were turning for five seconds.)
    whole(s, "killed after they were picked up")
    s.save()
    s.again(kill=True)
    whole(s, "killed while they turn")
    s.save()
    motors(s, False)
    s.again(kill=True)
    # (The world has them in the air again, and the motors. Create knows of no motors, and puts them down.)
    n = s.structures(*CLOCK), s.structures(*BEARING)
    expect(n == ([], []), f"killed after they were put down: they are put down again {n}")
    anew(s, "after that")
    s.save()
    for on in (False, True):
        motors(s, on)
    s.again(kill=True)
    whole(s, "killed after they were put down and picked up again")
    anew(s, "after that")
    return s


def tower(s):
    x, y, z = T
    s.run(f"tp CreateOp {x + 20} {y + 42} {z}", 3)
    s.run(f"place structure landmarks:clock_tower {x} {y} {z}", 6)
    at = set()
    for _ in range(10):  # (Landmarks looks for its markers only every second, and once the land is there.)
        r = s.run("execute as @e[type=block_display,distance=..60] run data get entity @s Pos", 1.5)
        at = {tuple(int(float(v) // 1) for v in m) for m in re.findall(r"\[(-?[\d.]+)d, (-?[\d.]+)d, (-?[\d.]+)d\]", r)}
        if len(at) == 8:
            break
    return sorted(at)


def dials(s, hours):
    return [s.turning(*h, secs=0.5)[0] for h in hours]


def hour_hands(at):
    """Of the places of the eight hands, those of the hour hands: nearer to the middle."""
    mx, mz = sum(p[0] for p in at) / len(at), sum(p[2] for p in at) / len(at)
    return sorted(at, key=lambda p: abs(p[0] - mx) + abs(p[2] - mz))[:4]


def broken_tower():
    """A tower an old Create has run, over a restart."""
    s = Server(old)
    level(s)
    at = tower(s)
    expect(len(at) == 8, f"four clocks with two hands run in the new tower ({len(at)})")
    hours = hour_hands(at)
    n = dials(s, hours)
    expect(n == [[MINUTE, HOUR]] * 4, f"the old version turns them whole at first {n}")
    s.again()
    n = dials(s, hours)
    expect(all(sum(d) < MINUTE for d in n), f"the old version robs them at a restart {n}")
    return s, hours


def mended():
    s, hours = broken_tower()
    s.again(wasm=new, secs=12)
    n = dials(s, hours)
    expect(n == [[MINUTE, HOUR]] * 4, f"the new version mends them {n}")
    moves = [s.turning(*h, secs=3)[1] for h in hours]
    expect(all(moves), f"and they turn {moves}")
    s.again()
    n = dials(s, hours)
    expect(n == [[MINUTE, HOUR]] * 4, f"they stay whole over the next restart {n}")
    return s


def wheels():
    """The Ferris wheel, the roundabout and the windmill: they turned on without their glue, and came apart
    once they stopped."""
    s = Server(old)
    level(s)
    x, y, z = T
    for place, at in (("fairground", z), ("windmill", z + 70)):
        s.run(f"tp CreateOp {x} {y + 40} {at}", 3)
        s.run(f"place structure landmarks:{place} {x} {y} {at}", 5)
    s.run(f"tp CreateOp {x} {y + 40} {z + 35}", 3)

    def sizes():
        said = s.op.run("execute as @e[type=block_display,distance=..120] run data get entity @s flint:structure", 1.5)
        return sorted(len(re.findall(r"\bat: ?\[", v)) for v in said if "turn" in v)
    first = sizes()
    expect(len(first) == 3 and min(first) > 50, f"three wheels turn {first}")
    s.again()
    s.again(wasm=new, secs=12)
    log = open(f"{s.dir}/log").read()
    back = [tuple(map(int, m)) for m in re.findall(r"glue of a bearing at (-?\d+) (-?\d+) (-?\d+) is back", log)]
    expect(len(set(back)) == 3 and sizes() == first, f"all three have their glue again and turn on {back} {sizes()}")
    # What drives them stops and starts.
    for bx, by, bz in back:
        for dx, dy, dz, axis in ((1, 0, 0, "x"), (-1, 0, 0, "x"), (0, 0, 1, "z"), (0, 0, -1, "z"), (0, -1, 0, "y")):
            p = f"{bx + dx} {by + dy} {bz + dz}"
            if s.block(bx + dx, by + dy, bz + dz, f"create:shaft[axis={axis}]"):
                s.run(f"setblock {p} air", 1.5)
                s.run(f"setblock {p} create:shaft[axis={axis}]", 1)
                break
    s.op.pump(4)
    expect(sizes() == first, f"stopped and started, they turn whole {sizes()}")
    return s


def others():
    """What players changed or built is left as it is."""
    s, hours = broken_tower()
    a, b, c, d = hours
    mid = [(a[i] + b[i] + c[i] + d[i]) // 4 for i in (0, 2)]

    def out(h, n):
        """So many blocks out from an hour hand."""
        dx, dz = h[0] - mid[0], h[2] - mid[1]
        return (n * (dx > 1) - n * (dx < -1), n * (dz > 1) - n * (dz < -1))
    # One has a block of a player's between the hands' blocks, one a hand of other blocks.
    ox, oz = out(a, 0)
    side = (0, 1) if abs(a[0] - mid[0]) > 1 else (1, 0)
    s.run(f"setblock {a[0] + side[0]} {a[1] + 5} {a[2] + side[1]} diamond_block")
    s.run(f"setblock {b[0]} {b[1] + 4} {b[2]} emerald_block")
    # And a player's own clock, robbed as well.
    x, y, z = T[0] + 40, G + 5, T[2]
    for line in (f"tp CreateOp {x - 15} {G + 30} {z}", f"setblock {x} {y} {z} create:clockwork_bearing[facing=south]", f"fill {x} {y} {z + 1} {x} {y + 3} {z + 1} stone",
                 f"create glue {x} {y} {z + 1} {x} {y + 3} {z + 1}", f"setblock {x} {y} {z - 1} create:creative_motor[facing=south]"):
        s.run(line, 0.6)
    s.op.pump(1)
    first = s.structures(x, y, z + 1)
    s.again()
    was = s.structures(x, y, z + 1)
    s.again(wasm=new, secs=14)
    n = dials(s, hours)
    expect(sum(n[0]) < MINUTE and sum(n[1]) < MINUTE, f"two clocks that a player has changed are left alone {n[:2]}")
    expect(n[2:] == [[MINUTE, HOUR]] * 2, f"the other two are mended {n[2:]}")
    expect(s.block(a[0] + side[0], a[1] + 5, a[2] + side[1], "diamond_block") and s.block(b[0], b[1] + 4, b[2], "emerald_block"), "the player's blocks stand where they were")
    now = s.structures(x, y, z + 1)
    expect([v[0] for v in first] == [4] and [v[0] for v in was] == [v[0] for v in now] == [1] and s.block(x, y + 3, z + 1, "stone"), f"a player's own clock is as it was ({first}, {was}, {now})")
    return s


class Movers:
    """A sticky piston, a pulley, an elevator and a gantry, each with blocks of its own on it, and all of them
    with a long way to go."""
    PISTON, PULLEY, LIFT, LINE = (0, G + 1, 0), (10, G + 30, 12), (20, G + 36, 12), (30, G, 30)
    POLES = 24

    def __init__(self, s):
        self.s = s
        (x, y, z), (px, py, pz), (ex, ey, ez), (gx, gy, gz) = self.PISTON, self.PULLEY, self.LIFT, self.LINE
        s.run(f"tp CreateOp 17 {G + 34} 14", 2)
        for line in (
            f"fill {x - self.POLES} {y} {z} {x - 1} {y} {z} create:piston_extension_pole[facing=east]", f"setblock {x} {y} {z} create:sticky_mechanical_piston[facing=east]",
            f"setblock {x + 1} {y} {z} gold_block", f"setblock {x + 1} {y + 1} {z} diamond_block", f"setblock {x + 1} {y + 2} {z} emerald_block", f"create glue {x + 1} {y} {z} {x + 1} {y + 2} {z}",
            f"setblock {px} {py} {pz} create:rope_pulley[facing=east]",
            f"setblock {px} {py - 1} {pz} lapis_block", f"setblock {px} {py - 2} {pz} iron_block", f"setblock {px} {py - 3} {pz} coal_block", f"create glue {px} {py - 3} {pz} {px} {py - 1} {pz}",
            f"setblock {ex} {ey} {ez} create:elevator_pulley[facing=east]", f"setblock {ex - 1} {ey} {ez} create:creative_motor[facing=east]",
            f"setblock {ex} {G + 1} {ez} slime_block", f"setblock {ex} {G + 2} {ez} copper_block", f"setblock {ex + 1} {G + 1} {ez} create:redstone_contact[facing=east]",
            f"setblock {ex + 2} {G + 1} {ez} create:elevator_contact[facing=west]", f"setblock {ex + 2} {G + 31} {ez} create:elevator_contact[facing=west]",
            f"fill {gx} {gy} {gz} {gx + 25} {gy} {gz} create:gantry_shaft[facing=east]", f"setblock {gx + 2} {gy + 1} {gz} create:gantry_carriage[facing=up]", f"setblock {gx + 2} {gy + 2} {gz} bookshelf",
        ):
            s.run(line)
        s.op.pump(1)
        # Which side a motor belongs on so that they go out.
        self.side = {"piston": 0, "pulley": 0, "gantry": 1}

    def motor(self, what, out):
        """A motor that moves one of them out (True) or back (False), or none (None)."""
        (x, y, z), (px, py, pz), (gx, gy, gz) = self.PISTON, self.PULLEY, self.LINE
        ends = {"piston": ((x, y, z - 1, "south"), (x, y, z + 1, "north")), "pulley": ((px - 1, py, pz, "east"), (px + 1, py, pz, "west")),
                "gantry": ((gx - 1, gy, gz, "east"), (gx + 26, gy, gz, "west"))}[what]
        for a, b, c, _ in ends:
            self.s.run(f"setblock {a} {b} {c} air")
        if out is not None:
            a, b, c, f = ends[self.side[what] ^ (not out)]
            self.s.run(f"setblock {a} {b} {c} create:creative_motor[facing={f}]")

    def info(self, at):
        return re.sub("\u00a7.", "", self.s.run("create info {} {} {}".format(*at), 0.4))

    def out(self):
        """How far out the piston, the rope, the cabin and the gantry are."""
        def number(what, at):
            m = re.search(what, self.info(at))
            return int(m.group(1)) if m else None
        gx, gy, gz = self.LINE
        g = None
        for said in self.s.op.run(f"execute positioned {gx + 13} {gy + 1} {gz} as @e[type=block_display,distance=..16] run data get entity @s Pos", 0.4):
            m = re.search(r"\[(-?[\d.]+)d, (-?[\d.]+)d, (-?[\d.]+)d\]", said)
            if m and abs(float(m.group(3)) - gz - 0.5) < 0.1 and abs(float(m.group(2)) - gy - 1.5) < 0.1:
                g = int(float(m.group(1)) // 1) - gx
        if g is None:
            g = next((i for i in range(26) if self.s.block(gx + i, gy + 2, gz, "bookshelf")), None)
        return [number(r"out (\d+)", self.PISTON), number(r"rope (\d+)", self.PULLEY), self.cabin(), g]

    def cabin(self):
        ex, ey, ez = self.LIFT
        for said in self.s.op.run(f"execute as @e[type=block_display,x={ex},dx=0,y={G},dy=40,z={ez},dz=0] run data get entity @s Pos", 0.4):
            m = re.search(r"\[(-?[\d.]+)d, (-?[\d.]+)d, (-?[\d.]+)d\]", said)
            if m:
                return int(float(m.group(2)) // 1) - G - 1
        return None

    def click(self):
        ex, ey, ez = self.LIFT
        s = self.s
        s.run("gamemode creative")
        s.run(f"tp CreateOp {ex - 1}.5 {ey - 1} {ez + 2}.5 180 0", 0.6)
        s.op.use_on(ex, ey, ez, 3)
        s.op.pump(0.8)
        s.run("gamemode spectator")
        s.run(f"tp CreateOp 17 {G + 34} 14", 0.3)

    def call(self, up):
        ex, _, ez = self.LIFT
        for y in (1, 31):
            s = self.s
            s.run(f"setblock {ex + 3} {G + y} {ez} air")
        self.s.run(f"setblock {ex + 3} {G + (31 if up else 1)} {ez} redstone_block")

    def go(self, secs):
        """Sets them all going, out."""
        for what, field in (("piston", 0), ("pulley", 1)):
            self.motor(what, True)
            self.s.op.pump(2)
            if not self.out()[field]:
                self.side[what] ^= 1
                self.motor(what, True)
        self.motor("gantry", True)
        self.click()
        self.call(True)
        self.s.op.pump(secs)

    def there(self, lift=True):
        """What is not where it belongs once all are out."""
        (x, y, z), (px, py, pz), (ex, ey, ez), (gx, gy, gz) = self.PISTON, self.PULLEY, self.LIFT, self.LINE
        n = self.POLES
        want = {"the piston's head": (x + n, y, z, "create:mechanical_piston_head[facing=east]"), "its last pole": (x + 1, y, z, "create:piston_extension_pole"),
                "the gold at its head": (x + n + 1, y, z, "gold_block"), "the diamond": (x + n + 1, y + 1, z, "diamond_block"), "the emerald": (x + n + 1, y + 2, z, "emerald_block"),
                "the rope": (px, py - 1, pz, "create:rope"), "the magnet": (px, G + 3, pz, "create:pulley_magnet"), "the lapis below it": (px, G + 2, pz, "lapis_block"),
                "the iron": (px, G + 1, pz, "iron_block"), "the coal": (px, G, pz, "coal_block"),
                "the carriage": (gx + 25, gy + 1, gz, "create:gantry_carriage"), "its books": (gx + 25, gy + 2, gz, "bookshelf")}
        bad = [k for k, v in want.items() if not self.s.block(*v)]
        if lift and self.cabin() != 31:
            bad.append("the cabin")
        return bad

    def arrive(self, what, lift=True):
        until = time.time() + 75
        while (bad := self.there(lift)) and time.time() < until:
            self.s.op.pump(2)
        expect(not bad, f"{what}: all go on to their ends, whole (not there: {bad}, {self.out()})")

    def count(self, what):
        """Counts the blocks: none lost, none twice."""
        if self.cabin() is not None:
            self.click()
        s = self.s
        left = [v for v in s.op.run("execute as @e[type=block_display,distance=..120] run data get entity @s flint:structure", 0.8) if "turn" in v]
        items = s.op.run("execute as @e[type=item,distance=..120] run data get entity @s Item", 0.5)
        items = [v for v in items if "has the following" in v]
        found = {}
        for box, kinds in (((-26, G, -1, 30, G + 4, 1), ("gold_block", "diamond_block", "emerald_block", "create:piston_extension_pole", "create:mechanical_piston_head")),
                           ((9, G, 11, 11, G + 30, 13), ("lapis_block", "iron_block", "coal_block", "create:pulley_magnet")),
                           ((19, G, 11, 21, G + 36, 13), ("slime_block", "copper_block", "create:redstone_contact")),
                           ((28, G, 29, 60, G + 3, 31), ("create:gantry_carriage", "bookshelf"))):
            for kind in kinds:
                m = re.search(r"cloned (\d+)", s.run("clone {} {} {} {} {} {} {} {} {} filtered {}".format(*box, box[0], G + 60, box[2], kind), 0.3))
                found[kind] = int(m.group(1)) if m else 0
        wrong = {k: n for k, n in found.items() if n != (self.POLES - 1 if k.endswith("extension_pole") else 1)}
        expect(not wrong and not left and not items, f"{what}: no block lost or there twice, nothing left over (wrong: {wrong}, structures: {len(left)}, items: {items})")


def near(was, now, fast=8):
    """Whether they went on from where they were and not from somewhere else."""
    return all(a is not None and b is not None and a - 1 <= b <= a + f for a, b, f in zip(was, now, (fast, fast, 2 * fast, fast)))


def movers(save=False):
    s = Server(new)
    level(s)
    m = Movers(s)
    if save:
        s.save()
    m.go(3)
    was = m.out()
    expect(all(was), f"the piston, the pulley, the elevator and the gantry are on their way {was}")
    return s, m


def stopped():
    s, m = movers()
    for what in ("a restart", "a second one"):
        was = m.out()
        s.again(secs=4)
        now = m.out()
        expect(near(was, now), f"after {what} on their way they go on from where they were {was} {now}")
    m.arrive("after two restarts")
    m.count("after two restarts")
    return s


def killed():
    """The world is from a moment on their way, and Create's own notes are a little newer."""
    s, m = movers()
    s.save()
    was = m.out()
    s.op.pump(4)
    s.again(kill=True, secs=4)
    now = m.out()
    expect(near(was, now, 12), f"killed on their way they go on from where the world has them {was} {now}")
    m.arrive("killed on their way")
    m.count("killed on their way")
    return s


def rest():
    """The world is from before they set out."""
    s, m = movers(save=True)
    s.again(kill=True, secs=12)
    now = m.out()
    expect(now[2] is None and s.block(20, G + 1, 12, "slime_block"), f"killed after they set out, the cabin stands where it was {now}")
    m.motor("gantry", None)
    for what in ("piston", "pulley", "gantry"):
        m.motor(what, True)
    m.click()
    m.call(True)
    m.arrive("killed after they set out")
    m.count("killed after they set out")
    return s


def putdown():
    """The world has them on their way, Create knows that they were put down."""
    s, m = movers()
    s.save()
    was = m.out()
    s.op.pump(2)
    for what in ("piston", "pulley", "gantry"):
        m.motor(what, None)
    m.click()
    s.again(kill=True, secs=8)
    now = m.out()
    left = [v for v in s.op.run("execute as @e[type=block_display,distance=..120] run data get entity @s flint:structure", 0.8) if "turn" in v]
    expect(not left and now[2] is None, f"killed after they were put down: they are put down again ({was}, {now}, {len(left)})")
    for what in ("piston", "pulley", "gantry"):
        m.motor(what, True)
    m.arrive("killed after they were put down", lift=False)
    m.count("killed after they were put down")
    return s


def again():
    """The world has them on their way, and since then they were put down and set out anew."""
    s, m = movers()
    s.save()
    for what in ("piston", "pulley", "gantry"):
        m.motor(what, None)
    s.op.pump(0.5)
    for what in ("piston", "pulley", "gantry"):
        m.motor(what, True)
    m.click()
    m.click()
    m.call(True)
    s.op.pump(2)
    s.again(kill=True, secs=8)
    m.arrive("killed after they were put down and set out again", lift=False)
    m.count("killed after they were put down and set out again")
    return s


def ridden():
    """Back in again, and somebody stands on the gantry when the server stops."""
    s, m = movers()
    for what in ("piston", "pulley"):
        m.motor(what, False)
    s.op.pump(1)
    s.run("gamemode creative")
    for _ in range(3):
        x = m.LINE[0] + (m.out()[3] or 0)
        s.run(f"tp CreateOp {x + 0.5} {G + 3.05} {m.LINE[2] + 0.5}", 0.2)
    was = m.out()
    s.again(secs=6)
    now = m.out()
    expect(now[3] is not None and was[3] - 1 <= now[3], f"the gantry somebody stood on goes on {was} {now}")
    s.run("gamemode spectator")
    s.run(f"tp CreateOp 17 {G + 34} 14", 1)
    (x, y, z), (px, py, pz) = m.PISTON, m.PULLEY
    for _ in range(20):
        back = [s.block(x + 1, y + i, z, b) for i, b in enumerate(("gold_block", "diamond_block", "emerald_block"))] + [s.block(px, py - 1 - i, pz, b) for i, b in enumerate(("lapis_block", "iron_block", "coal_block"))]
        if all(back):
            break
        s.op.pump(2)
    poles = sum(s.block(x - i, y, z, "create:piston_extension_pole") for i in range(1, m.POLES + 1))
    expect(all(back) and poles == m.POLES, f"the piston and the pulley bring their loads home over the restart ({back}, {poles} poles)")
    for what in ("piston", "pulley"):
        m.motor(what, True)
    m.arrive("out once more")
    m.count("out once more")
    return s


class Rollers:
    """A cart with a load that runs to and fro between two stones, a train of two carriages that goes round two
    stations, and two coupled carts. The cart carries a vault, a chest and a deployer, the train a vault and a chest."""
    FAR = 40  # the length of the cart's rails
    DOWN = 20  # where its load is taken down
    TRACK = 70

    def __init__(self, s):
        self.s = s
        s.run("gamemode creative")
        s.run(f"tp CreateOp 14 {G + 8} 6", 2)
        full = '{Items:[{Slot:0b,id:"minecraft:%s",count:%d}]}'
        g, t = G, self.TRACK
        for line in (
            f"fill 0 {g - 1} 0 {self.FAR} {g - 1} 0 redstone_block", f"setblock 3 {g - 1} 0 create:cart_assembler", f"fill 0 {g} 0 {self.FAR} {g} 0 powered_rail[powered=true,shape=east_west]",
            f"setblock -1 {g} 0 stone", f"setblock {self.FAR + 1} {g} 0 stone",
            f"setblock 3 {g + 1} 0 create:item_vault[facing=east]", f"setblock 3 {g + 2} 0 hopper[facing=down]" + full % ("iron_ingot", 5),
            f"fill 0 {g} 6 40 {g} 6 rail[shape=east_west]", f"setblock -1 {g} 6 stone", f"setblock 41 {g} 6 stone",
            f"fill 0 {g} 12 {t} {g} 12 create:track[facing=east]", f"setblock 4 {g} 13 create:track_station", f"setblock {t - 6} {g} 13 create:track_station",
            f"setblock 5 {g + 1} 12 create:small_bogey[facing=east]", f"setblock 6 {g + 1} 12 create:railway_casing", f"setblock 7 {g + 1} 12 create:controls[facing=east]", f"setblock 8 {g + 1} 12 create:small_bogey[facing=east]",
            f"setblock 10 {g + 1} 12 create:small_bogey[facing=east]", f"setblock 11 {g + 1} 12 create:railway_casing",
            f"setblock 11 {g + 2} 12 create:item_vault[facing=east]", f"setblock 11 {g + 3} 12 hopper[facing=down]" + full % ("gold_ingot", 9), f"setblock 6 {g + 2} 12 chest" + full % ("emerald", 11),
            f"create station 4 {g} 13 name Alpha", f"create station {t - 6} {g} 13 name Beta",
        ):
            s.run(line)
        s.op.pump(5)
        for line in (f"setblock 3 {g + 2} 0 chest" + full % ("diamond", 7), f"setblock 3 {g + 3} 0 gold_block", f"setblock 3 {g + 4} 0 create:deployer[facing=up]", f"create glue 3 {g + 1} 0 3 {g + 4} 0",
                     f"setblock 11 {g + 3} 12 air", f"create glue 5 {g + 1} 12 8 {g + 2} 12", f"create glue 10 {g + 1} 12 11 {g + 2} 12"):
            s.run(line)
        # The deployer gets a stick, the pair of carts its coupling.
        self.hold("stick")
        s.run(f"tp CreateOp 3.5 {g + 3} 3.5 180 0", 0.6)
        s.op.use_on(3, g + 4, 0, 3)
        s.op.pump(0.6)
        self.stick = "stick" in self.info(3, g + 4, 0)
        self.at_rest()

    def at_rest(self):
        self.s.run("clear CreateOp")
        self.s.run("gamemode spectator")
        self.s.run(f"tp CreateOp 30 {G + 12} 6", 0.5)

    def hold(self, item):
        self.s.run("clear CreateOp")
        self.s.run(f"give CreateOp {item}", 0.5)

    def info(self, x, y, z):
        return re.sub("\u00a7.", "", self.s.run(f"create info {x} {y} {z}", 0.4))

    def go(self, pair=True):
        s, g = self.s, G
        if pair:
            s.run("gamemode creative")
            ids = []
            for x, tag in ((10, "front"), (7, "back")):
                n = len(s.op.events)
                s.run(f'summon minecart {x}.5 {g} 6.5 {{Tags:["{tag}"]}}', 0.6)
                ids += [e[1] for e in s.op.events[n:] if e[0] == "add_entity"][:1]
            self.hold("create:minecart_coupling")
            s.run(f"tp CreateOp 9 {g} 8 180 30", 0.5)
            for e in ids:
                s.op.send(26, javabot.vi(e) + javabot.vi(0) + b"\0\0")
                s.op.pump(0.4)
            self.at_rest()
        s.run(f"create station 4 {g} 13 assemble", 0.6)
        s.run(f"create station 4 {g} 13 schedule 6 Beta, Alpha", 0.3)
        s.run(f'summon minecart 1.5 {g} 0.5 {{Motion:[0.4d,0d,0d],Tags:["cart"]}}')
        s.op.pump(2)

    def where(self, what):
        m = re.search(r"\[(-?[\d.]+)d, (-?[\d.]+)d, (-?[\d.]+)d\]", self.s.run(f"execute as @e[{what},limit=1] run data get entity @s Pos", 0.3))
        return float(m.group(1)) if m else None

    def loads(self, z):
        """How many blocks each structure on a line has."""
        said = self.s.op.run(f"execute as @e[type=block_display,x=-10,dx=100,y={G - 3},dy=20,z={z - 2},dz=4] run data get entity @s flint:structure", 0.5)
        return sorted(len(re.findall(r"\bat: ?\[", v)) for v in said if "turn" in v)

    def rolling(self, what):
        """Whether all is on its way: whole, the load on its cart, the train going."""
        cart, train = self.loads(0), self.loads(12)
        near = self.s.run("execute as @e[tag=cart] at @s if entity @e[type=block_display,distance=..2] run say HERE", 0.5)
        seen = {round(self.where(f"type=block_display,x=-10,dx=100,y={G - 3},dy=20,z=10,dz=4") or 0, 1)}
        for _ in range(12):
            self.s.op.pump(1)
            seen.add(round(self.where(f"type=block_display,x=-10,dx=100,y={G - 3},dy=20,z=10,dz=4") or 0, 1))
            if len(seen) > 2:
                break
        expect(cart == [4] and "HERE" in near and train == [3, 5] and len(seen) > 2, f"{what}: the load rides its cart and the train goes on (cart {cart} {'HERE' in near}, train {train}, {sorted(seen)})")

    def pair(self, what):
        s = self.s
        a, b = self.where("tag=front"), self.where("tag=back")
        s.run("execute as @e[tag=front] run data merge entity @s {Motion:[%sd,0d,0d]}" % (0.8 if (a or 0) < 20 else -0.8), 2.5)
        a2, b2 = self.where("tag=front"), self.where("tag=back")
        ok = None not in (a, b, a2, b2) and abs(b2 - b) > 0.5 and abs(a2 - b2) < 5
        loose = "HERE" in s.run('execute as @e[type=item] run say HERE', 0.4)
        expect(ok and not loose, f"{what}: the two carts are still coupled ({a}, {b} -> {a2}, {b2}, something lies about: {loose})")

    def down(self):
        """Takes the load down and the train apart."""
        s, g, d = self.s, G, self.DOWN
        s.run(f"setblock {d} {g - 1} 0 create:cart_assembler")
        s.run(f"setblock {d} {g} 0 activator_rail[powered=true,shape=east_west]")
        for _ in range(20):
            s.op.pump(1)
            if s.block(d, g + 3, 0, "gold_block"):
                break
        for _ in range(60):
            if "a train is here" in self.info(self.TRACK - 6, g, 13):
                break
            s.op.pump(0.5)
        s.op.pump(1)
        s.run(f"create station {self.TRACK - 6} {g} 13 apart", 1)

    def count(self, what):
        s, g, d = self.s, G, self.DOWN
        found = {}
        for z, kinds in ((0, {"gold_block": 1, "create:item_vault": 1, "chest": 1, "create:deployer": 1}), (12, {"create:small_bogey": 3, "create:railway_casing": 2, "create:controls": 1, "create:item_vault": 1, "chest": 1})):
            for kind, n in kinds.items():
                m = re.search(r"cloned (\d+)", s.run(f"clone -5 {g} {z} 75 {g + 6} {z} -5 {g + 60} {z} filtered {kind}", 0.3))
                if (int(m.group(1)) if m else 0) != n:
                    found[(z, kind)] = m and m.group(1)
        at = next((x for x in range(0, self.TRACK + 1) if s.block(x, g + 2, 12, "create:item_vault")), None)
        box = next((x for x in range(0, self.TRACK + 1) if s.block(x, g + 2, 12, "chest")), None)
        held = {"iron": "iron_ingot x5" in self.info(d, g + 1, 0), "diamonds": "count: 7" in s.run(f"data get block {d} {g + 2} 0 Items", 0.4), "stick": not self.stick or "stick" in self.info(d, g + 4, 0),
                "gold": at is not None and "gold_ingot x9" in self.info(at, g + 2, 12), "emeralds": box is not None and "count: 11" in s.run(f"data get block {box} {g + 2} 12 Items", 0.4)}
        left = self.loads(0) + self.loads(12)
        loose = s.run("execute as @e[type=item] run data get entity @s Item", 0.5)
        loose = re.findall(r'id: "([^"]*)"', loose)
        expect(not found and all(held.values()) and not left and not loose, f"{what}: every block and every item is there once (wrong: {found}, held: {held}, structures: {left}, items: {loose})")


def rollers(save=False):
    s = Server(new)
    level(s)
    r = Rollers(s)
    expect(r.stick, "the deployer holds its stick")
    if save:
        s.save()
    r.go()
    r.rolling("at first")
    r.pair("at first")
    return s, r


def rolled():
    s, r = rollers()
    for what in ("after a restart", "after a second one"):
        s.again(secs=3)
        r.rolling(what)
        r.pair(what)
    r.down()
    r.count("after two restarts")
    return s


def rollkilled():
    s, r = rollers()
    s.save()
    s.op.pump(5)
    s.again(kill=True, secs=3)
    r.rolling("killed on their way")
    r.pair("killed on their way")
    r.down()
    r.count("killed on their way")
    return s


def rollrest():
    """The world is from before they set out."""
    s, r = rollers(save=True)
    s.again(kill=True, secs=5)
    left = r.loads(0) + r.loads(12)
    expect(not left and s.block(3, G + 3, 0, "gold_block"), f"killed after they set out: all stands where it was {left}")
    r.go(pair=False)
    r.rolling("killed after they set out")
    r.down()
    r.count("killed after they set out")
    return s


def rolldown():
    """The world has them on their way, and since then they were taken down."""
    s, r = rollers()
    s.save()
    r.down()
    r.count("taken down")
    s.again(kill=True, secs=4)
    r.rolling("killed after they were taken down")
    r.pair("killed after they were taken down")
    r.down()
    r.count("killed after they were taken down")
    return s


def shared():
    """Two coupled carts with one load between them, and a train on a bend."""
    s = Server(new)
    level(s)
    r = Rollers.__new__(Rollers)
    r.s = s
    g = G
    s.run("gamemode creative")
    s.run(f"tp CreateOp 18 {g + 6} 16", 2)
    for line in (
        f"fill 0 {g} 0 40 {g} 0 rail[shape=east_west]", f"setblock -1 {g} 0 stone", f"setblock 41 {g} 0 stone", f"setblock 20 {g - 1} 0 create:cart_assembler",
        f"fill 0 {g} 12 30 {g} 12 create:track[facing=east]", f"fill 30 {g} 13 30 {g} 50 create:track[facing=south]",
        f"setblock 4 {g} 11 create:track_station", f"setblock 31 {g} 14 create:track_station", f"setblock 31 {g} 44 create:track_station",
        f"setblock 5 {g + 1} 12 create:small_bogey[facing=east]", f"setblock 6 {g + 1} 12 create:railway_casing", f"setblock 7 {g + 1} 12 create:controls[facing=east]", f"setblock 8 {g + 1} 12 create:small_bogey[facing=east]",
        f"create glue 5 {g + 1} 12 8 {g + 1} 12", f"create station 4 {g} 11 name Alpha", f"create station 31 {g} 14 name Bend", f"create station 31 {g} 44 name Beta",
    ):
        s.run(line)
    ids = []
    for x, tag in ((20, "front"), (17, "back")):
        n = len(s.op.events)
        s.run(f'summon minecart {x}.5 {g} 0.5 {{Tags:["{tag}"]}}', 0.6)
        ids += [e[1] for e in s.op.events[n:] if e[0] == "add_entity"][:1]
    r.hold("create:minecart_coupling")
    s.run(f"tp CreateOp 19 {g} 2 180 30", 0.5)
    for e in ids:
        s.op.send(26, javabot.vi(e) + javabot.vi(0) + b"\0\0")
        s.op.pump(0.4)
    s.run("gamemode spectator")
    s.run(f"tp CreateOp 20 {g + 12} 20", 0.5)
    for line in (f"setblock 20 {g + 1} 0 gold_block", f"setblock 20 {g + 2} 0 diamond_block", f"create glue 20 {g + 1} 0 20 {g + 2} 0"):
        s.run(line)
    s.run(f"setblock 20 {g - 1} 1 redstone_block", 1)
    s.run(f"setblock 20 {g - 1} 0 dirt")
    s.run(f"setblock 20 {g - 1} 1 air")
    s.run(f"create station 4 {g} 11 assemble", 0.6)
    s.run(f"create station 4 {g} 11 schedule 8 Bend, Beta", 0.3)

    def both(what):
        for push in (0.6, -0.6):
            s.run("execute as @e[tag=front] run data merge entity @s {Motion:[%sd,0d,0d]}" % push, 2)
            a, b = r.where("tag=front"), r.where("tag=back")
            m = r.where(f"type=block_display,x=-10,dx=100,y={g - 3},dy=20,z=-2,dz=4")
            expect(None not in (a, b, m) and r.loads(0) == [2] and 2 < abs(a - b) < 4 and abs(m - (a + b) / 2) < 2, f"{what}: two carts carry one load ({a}, {b}, {m}, {r.loads(0)})")
    both("at first")
    for _ in range(30):
        if "a train is here" in r.info(31, g, 14):
            break
        s.op.pump(0.5)
    s.save()
    for _ in range(40):
        if "a train is here" in r.info(31, g, 44):
            break
        s.op.pump(0.5)
    expect("a train is here" in r.info(31, g, 44), "the train gets round the bend")
    s.again(kill=True, secs=1)
    z = re.search(r"([-\d.]+)d\]", s.run(f"execute as @e[type=block_display,x=20,dx=20,y={g - 3},dy=20,z=10,dz=40,limit=1] run data get entity @s Pos", 0.3))
    expect(z and 11 < float(z.group(1)) < 30, f"killed: it is back where the world has it {z and z.group(1)}")
    both("killed on their way")
    for _ in range(40):
        if "a train is here" in r.info(31, g, 44):
            break
        s.op.pump(0.5)
    s.run(f"create station 31 {g} 44 apart", 1)
    n = [k for z in range(36, 51) for k in ("create:small_bogey", "create:railway_casing", "create:controls") if s.block(30, g + 1, z, k)]
    expect(sorted(n) == ["create:controls", "create:railway_casing", "create:small_bogey", "create:small_bogey"], f"it goes on to its station and comes down whole {n}")
    s.again(secs=3)
    both("after a restart")
    return s


if __name__ == "__main__":
    PARTS = {"clean": clean, "piston": piston, "crash": crash, "mended": mended, "wheels": wheels, "others": others,
             "stopped": stopped, "killed": killed, "rest": rest, "putdown": putdown, "again": again, "ridden": ridden,
             "rolled": rolled, "rollkilled": rollkilled, "rollrest": rollrest, "rolldown": rolldown, "shared": shared}
    for name in [a for a in sys.argv[4:] if not a.startswith("old=")] or [p for p in PARTS if old or p not in ("mended", "wheels", "others")]:
        s = PARTS[name]()
        log = open(f"{s.dir}/log").read()
        bad = [line for line in log.splitlines() if re.search(r"WARN|ERROR|panicked", line) and "LAN games" not in line]
        print("\n".join(bad[:8]))
        s.stop()
        if all(RESULTS):
            shutil.rmtree(s.dir)
        else:
            print("kept:", s.dir)
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)
