#!/usr/bin/env python3
"""End-to-end test of the Horizons plugin on a real Flint server: the bot, made of Flint's own
scripted Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository), says
what the Distant Horizons mod says and reads the land it is sent.

The server runs in offline mode on a new, ordinary world (not a flat one), horizons.wasm in
plugins/ with its settings as they come, and ops.json naming HorizonOp at level 4:

    python3 tools/horizons_bot.py ops > <server folder>/ops.json
    python3 tools/horizons_bot.py <flint tools folder> <host> <port> <outdir> [<seconds> [<server's pid>]]

With <seconds> it also asks for land as fast as it comes for that long, and tells how much that
was; with the server's process number also how much work it was for the server. (WIDEST=9 in the
environment for a plugin that has no wider sections.)
"""

import json
import os
import re
import struct
import sys
import time

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:HorizonOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "HorizonOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join, rvi, st  # noqa: E402

CHANNEL = "distant_horizons:msg"
RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def text(s):
    return struct.pack(">H", len(s)) + s.encode()


def read_text(d, i):
    n = struct.unpack_from(">H", d, i)[0]
    return d[i + 2 : i + 2 + n].decode(), i + 2 + n


class Mod:
    """The mod in the bot's game."""

    def __init__(self, bot):
        self.bot, self.level, self.request = bot, None, 0
        self.asked, self.pieces, self.land, self.no, self.same = {}, {}, {}, {}, set()
        self.news = []
        self.settings = None

    def say(self, message, data):
        self.bot.send(22, st(CHANNEL) + struct.pack(">HH", 17, message) + data)

    def ask(self, x, z, level=6, known=None):
        """`known`: when the mod got it, in milliseconds."""
        self.request += 1
        n = level | (x & 0xFFFFFFF) << 8 | (z & 0xFFFFFFF) << 36
        self.asked[self.request] = (x, z)
        self.say(7, struct.pack(">i", self.request) + text(self.level) + struct.pack(">Q", n) + (b"\0" if known is None else b"\1" + struct.pack(">q", known)))
        return self.request

    def listen(self, secs):
        self.bot.pump(secs)
        for d in self.bot.got(25):
            n, j = rvi(d, 0)
            if d[j : j + n].decode() != CHANNEL:
                continue
            d = d[j + n :]
            version, message = struct.unpack_from(">HH", d)
            assert version == 17
            if message == 2:
                _, i = read_text(d, 4)
                _, i = read_text(d, i)
                self.level, _ = read_text(d, i)
            elif message == 4:
                self.settings = struct.unpack_from(">xi", d, 4)[0]
            elif message == 6:
                request, why = struct.unpack_from(">ii", d, 4)
                self.no[request] = why
            elif message == 10:
                buffer, n = struct.unpack_from(">ii", d, 4)
                self.pieces.setdefault(buffer, bytearray()).extend(d[12 : 12 + n])
            elif message == 9:
                level, i = read_text(d, 4)
                self.news.append((level, bytes(self.pieces.pop(struct.unpack_from(">i", d, i)[0]))))
            elif message == 8:
                request, changed = struct.unpack_from(">i?", d, 4)
                if changed:
                    self.land[request] = bytes(self.pieces.pop(struct.unpack_from(">i", d, 9)[0]))
                else:
                    self.same.add(request)
        self.bot.pk.clear()

    def until(self, done, secs=30):
        for _ in range(secs * 10):
            if done():
                return True
            self.listen(0.1)
        return False


def place(land):
    """Which section of single blocks the land is of."""
    n = struct.unpack_from(">q", land, 0)[0]
    sign = lambda v: v - (1 << 28) if v >> 27 else v
    return sign(n >> 8 & 0xFFFFFFF), sign(n >> 36 & 0xFFFFFFF)


def goes(op, mod, dimension, x, y, z):
    mod.level = None
    op.run(f"execute in {dimension} run tp HorizonOp {x} {y} {z}", 2.0)
    mod.say(3, text(dimension))
    return mod.until(lambda: mod.level, 10) and mod.level.endswith("@" + dimension)


def worlds(op, mod, secs, pid):
    """The Nether and the End."""
    for dimension, x, z in (("minecraft:the_nether", 100, 100), ("minecraft:the_end", 1400, 200)):
        old = mod.level
        expect(goes(op, mod, dimension, x, 90, z), f"in {dimension} the mod is told so ({mod.level})")
        mod.land.clear()
        lost = mod.ask(x // 64 + 12, z // 64)
        mod.until(lambda: lost in mod.land or lost in mod.no, 60)
        size = len(mod.land.get(lost, b""))
        expect(size > 1000 if "nether" in dimension else size > 100, f"and gets land from where nobody has been ({size} bytes)")
        here, mod.level = mod.level, old
        lost = mod.ask(x // 64 + 13, z // 64)
        expect(mod.until(lambda: mod.no.get(lost) == 2, 10), "but none of the world it left")
        mod.level = here
        if secs:
            load(op, mod, secs, pid)


def built(op, mod):
    """Somebody builds where the mod has land of already."""
    expect(goes(op, mod, "minecraft:overworld", 0, 150, 0), "back in the overworld")
    got = mod.ask(1, 1)
    mod.until(lambda: got in mod.land)
    mod.news.clear()
    since = int(time.time() * 1000)
    op.run("fill 90 200 90 100 205 100 minecraft:gold_block", 1.0)
    # (The land there is just made, and that is told of first.)
    gold = lambda: next((n for n in mod.news if b"" != n[1] and place(n[1]) == (1, 1) and n[1] != mod.land[got]), None)
    began = time.time()
    expect(mod.until(gold, 90) and gold()[0] == mod.level, f"what somebody builds is sent to who has the land ({time.time() - began:.0f} s)")
    mod.listen(1)
    mod.news.clear()
    mod.ask(0, 0, level=9, known=int(time.time() * 1000) + 1000)
    mod.listen(3)
    expect(not any(place(n[1]) == (1, 1) for n in mod.news), "and not again to who has it")
    # Somebody who was away comes back: a new connection knows of nothing it was sent.
    again = join("HorizonBob", sys.argv[4])
    bob = Mod(again)
    bob.level = mod.level
    bob.ask(0, 0, level=9, known=since)
    expect(bob.until(lambda: any(place(n[1]) == (1, 1) for n in bob.news), 60), "who was away gets it on coming back")


def load(op, mod, secs, pid):
    """Asks for the land around, the nearest first and coarser farther away, up to 40 sections at a
    time as the mod may."""
    work = lambda: sum(map(int, open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()[11:13])) / os.sysconf("SC_CLK_TCK")
    todo, reach = [], mod.settings * 16

    def off(at, n, wide):
        return max(n * wide - at, at - (n + 1) * wide, 0)

    def cover(level, x, z):
        wide = 1 << level
        away = max(off(op.pos[0], x, wide), off(op.pos[2], z, wide))
        if away > reach:
            return
        if level > 6 and away < 384 << (level - 6):
            for i in range(4):
                cover(level - 1, x * 2 + i % 2, z * 2 + i // 2)
        else:
            todo.append((away, level, x, z))

    top = int(os.environ.get("WIDEST", 10))
    around = reach // (1 << top) + 1
    for x in range(-around, around + 1):
        for z in range(-around, around + 1):
            cover(top, int(op.pos[0] // (1 << top)) + x, int(op.pos[2] // (1 << top)) + z)
    todo.sort()
    print(f"  all the land around is {len(todo)} sections")
    levels = {}
    mod.land.clear()
    mod.no.clear()
    began, before, waiting = time.time(), work() if pid else 0, set()
    while time.time() - began < secs and (todo or waiting):
        while todo and len(waiting) < 40:
            _, level, x, z = todo.pop(0)
            request = mod.ask(x, z, level=level)
            levels[request] = level
            waiting.add(request)
        mod.listen(0.1)
        waiting -= mod.land.keys() | mod.no.keys()
    took, n = time.time() - began, len(mod.land)
    size = sum(map(len, mod.land.values()))
    chunks = sum(16 << 2 * (levels[r] - 6) for r in mod.land if r in levels)
    print(f"  {n} sections in {took:.0f} s ({chunks / took:.0f} chunks/s), {size / n / 1000:.1f} kB each, {len(mod.no)} refused")
    expect(not mod.no, "none of it is refused")
    if pid:
        used = work() - before
        print(f"  the server worked {used:.1f} s for it, {used / chunks * 1000:.1f} ms a chunk")
    op.chat.clear()
    op.run("tick query", 1.0)
    print("  " + " | ".join(re.sub("§.", "", line) for line in op.chat))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("HorizonOp", out)
    op.run("gamemode spectator", 0.5)
    mod = Mod(op)

    mod.say(3, text("minecraft:overworld"))
    expect(mod.until(lambda: mod.level, 10) and mod.level.endswith("@minecraft:overworld"), f"the mod is told which map this is ({mod.level})")
    mod.say(4, b"")
    expect(mod.until(lambda: mod.settings, 10) and mod.settings == 128, f"and how far it may see ({mod.settings} chunks)")

    x, z = int(op.pos[0] // 64) + 12, int(op.pos[2] // 64)
    large, small, far = mod.ask((x - 12) // 2, z // 2, level=7), mod.ask(x * 2, z * 2, level=5), mod.ask(x + 200, z)
    coarse = mod.ask((x + 16) // 4, z // 4, level=8)
    known, land = mod.ask(x, z, known=int(time.time() * 1000)), mod.ask(x, z)
    mod.until(lambda: land in mod.land and coarse in mod.land)
    expect(mod.no.get(large) == 3, "it is told to ask for the parts of a large section near by")
    expect(mod.no.get(small) == 2 and mod.no.get(far) == 1, "and gets nothing smaller than blocks or too far away")
    expect(known in mod.same, "what it knows is not sent again")
    expect(len(mod.land.get(land, b"")) > 1000, f"land comes from where nobody has been ({len(mod.land.get(land, b''))} bytes)")

    expect(len(mod.land.get(coarse, b"")) > 1000, f"and four times as wide from farther away ({len(mod.land.get(coarse, b''))} bytes)")

    many = [mod.ask(x + i, z + 3) for i in range(6)]
    mod.say(5, struct.pack(">i", many[5]))
    expect(mod.until(lambda: all(m in mod.land for m in many[:5])) and many[5] not in mod.land, "what it no longer wants is not sent")

    op.chat.clear()
    op.run("horizons", 1.0)
    expect(any(re.search(r"HorizonOp: 7 sections sent", line) for line in op.chat), f"/horizons tells what was sent ({op.chat})")

    if len(sys.argv) > 5:
        load(op, mod, int(sys.argv[5]), sys.argv[6] if len(sys.argv) > 6 else None)
    worlds(op, mod, *(int(sys.argv[5]), sys.argv[6] if len(sys.argv) > 6 else None) if len(sys.argv) > 5 else (0, None))
    built(op, mod)


main()
print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
sys.exit(0 if all(RESULTS) else 1)
