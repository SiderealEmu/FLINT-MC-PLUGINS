#!/usr/bin/env python3
"""Whether what Create turns keeps its glue when the server is restarted, and when it is killed;
and whether the clock towers of Landmarks mend that an older Create left standing still.

    python3 tools/create_restart_bot.py <flint binary> <flint tools folder> <folder with create.wasm and landmarks.wasm> [old=<folder with the two before 0.1.26>] [part ...]

Parts: clean, piston, crash, mended, wheels, others. The last three need the old files. About a minute each; each
has a server of its own.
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


if __name__ == "__main__":
    PARTS = {"clean": clean, "piston": piston, "crash": crash, "mended": mended, "wheels": wheels, "others": others}
    for name in [a for a in sys.argv[4:] if not a.startswith("old=")] or [p for p in PARTS if old or p in ("clean", "piston", "crash")]:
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
