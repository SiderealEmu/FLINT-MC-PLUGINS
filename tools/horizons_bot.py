#!/usr/bin/env python3
"""End-to-end test of the Horizons plugin on a real Flint server: the bot, made of Flint's own
scripted Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository), says
what the Distant Horizons mod says and reads the land it is sent.

The server runs in offline mode on a new, ordinary world (not a flat one), horizons.wasm in
plugins/ with its settings as they come, and ops.json naming HorizonOp at level 4:

    python3 tools/horizons_bot.py ops > <server folder>/ops.json
    python3 tools/horizons_bot.py <flint tools folder> <host> <port> <outdir> [<seconds> [<server's pid>]]

With <seconds> it also asks for land as fast as it comes for that long, and tells how much that
was; with the server's process number also how much work it was for the server.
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
        self.settings = None

    def say(self, message, data):
        self.bot.send(22, st(CHANNEL) + struct.pack(">HH", 17, message) + data)

    def ask(self, x, z, level=6, known=False):
        self.request += 1
        n = level | (x & 0xFFFFFFF) << 8 | (z & 0xFFFFFFF) << 36
        self.asked[self.request] = (x, z)
        self.say(7, struct.pack(">i", self.request) + text(self.level) + struct.pack(">Q", n) + (b"\1" if known else b"\0"))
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


def load(op, mod, secs, pid):
    """Asks for the land around, the nearest first, up to 100 sections at a time as the mod may."""
    work = lambda: sum(map(int, open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()[11:13])) / os.sysconf("SC_CLK_TCK")
    cx, cz = int(op.pos[0] // 64), int(op.pos[2] // 64)
    todo = sorted(((x, z) for x in range(-31, 32) for z in range(-31, 32)), key=lambda p: p[0] ** 2 + p[1] ** 2)
    mod.land.clear()
    mod.no.clear()
    began, before, waiting = time.time(), work() if pid else 0, set()
    while time.time() - began < secs and (todo or waiting):
        while todo and len(waiting) < 100:
            x, z = todo.pop(0)
            waiting.add(mod.ask(cx + x, cz + z))
        mod.listen(0.1)
        waiting -= mod.land.keys() | mod.no.keys()
    took, n = time.time() - began, len(mod.land)
    size = sum(map(len, mod.land.values()))
    print(f"  {n} sections in {took:.0f} s ({n * 16 / took:.0f} chunks/s), {size / n / 1000:.1f} kB each, {len(mod.no)} refused")
    if pid:
        used = work() - before
        print(f"  the server worked {used:.1f} s for it, {used / n / 16 * 1000:.1f} ms a chunk")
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
    large, small, far = mod.ask(x // 2, z // 2, level=7), mod.ask(x * 2, z * 2, level=5), mod.ask(x + 100, z)
    known, land = mod.ask(x, z, known=True), mod.ask(x, z)
    mod.until(lambda: land in mod.land)
    expect(mod.no.get(large) == 3, "it is told to ask for the parts of a large section")
    expect(mod.no.get(small) == 2 and mod.no.get(far) == 1, "and gets nothing smaller than blocks or too far away")
    expect(known in mod.same, "what it knows is not sent again")
    expect(len(mod.land.get(land, b"")) > 1000, f"land comes from where nobody has been ({len(mod.land.get(land, b''))} bytes)")

    many = [mod.ask(x + i, z + 3) for i in range(6)]
    mod.say(5, struct.pack(">i", many[5]))
    expect(mod.until(lambda: all(m in mod.land for m in many[:5])) and many[5] not in mod.land, "what it no longer wants is not sent")

    op.chat.clear()
    op.run("horizons", 1.0)
    expect(any(re.search(r"HorizonOp: 6 sections sent", line) for line in op.chat), f"/horizons tells what was sent ({op.chat})")

    if len(sys.argv) > 5:
        load(op, mod, int(sys.argv[5]), sys.argv[6] if len(sys.argv) > 6 else None)


main()
print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
sys.exit(0 if all(RESULTS) else 1)
