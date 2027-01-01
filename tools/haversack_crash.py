#!/usr/bin/env python3
"""Whether a backpack doubles or loses something when the server is killed. Each time: everything is saved, one player
moves something, another one leaves (Flint then writes the stashes), and the server is killed (SIGKILL). What the files
hold then is what there is after a restart. About 10 seconds for each way of moving things:

    python3 tools/haversack_crash.py <flint binary> <haversack.wasm> <flint tools folder> [way...]
"""

import gzip
import hashlib
import json
import os
import re
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
import uuid
import zlib

flint, wasm, tools = (os.path.abspath(a) for a in sys.argv[1:4])
sys.path.insert(0, tools)
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

failed = 0


def offline(name):
    h = bytearray(hashlib.md5(b"OfflinePlayer:" + name.encode()).digest())
    h[6], h[8] = (h[6] & 0x0F) | 0x30, (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


def nbt(data):
    """A .dat file as dicts and lists."""
    at = 0

    def take(f):
        nonlocal at
        v = struct.unpack_from(">" + f, data, at)
        at += struct.calcsize(">" + f)
        return v[0]

    def text():
        nonlocal at
        n = take("H")
        at += n
        return data[at - n:at].decode("utf-8", "replace")

    def value(kind):
        if kind in (1, 2, 3, 4, 5, 6):
            return take(" bhiqfd"[kind])
        if kind == 8:
            return text()
        if kind in (7, 11, 12):
            return [take({7: "b", 11: "i", 12: "q"}[kind]) for _ in range(take("i"))]
        if kind == 9:
            of = take("b")
            return [value(of) for _ in range(take("i"))]
        made = {}
        while (k := take("b")):
            name = text()
            made[name] = value(k)
        return made

    kind = take("b")
    text()
    return value(kind)


def count(tree, what):
    """How many of an item there are anywhere in it."""
    if isinstance(tree, list):
        return sum(count(t, what) for t in tree)
    if not isinstance(tree, dict):
        return 0
    if isinstance(tree.get("id"), str) and "count" in tree:
        own = tree.get("components", {}).get("minecraft:custom_data", {}).get("flint:item", tree["id"])
        return tree["count"] if own == what else 0
    return sum(count(t, what) for t in tree.values())


class Server:
    def __init__(self):
        self.dir = tempfile.mkdtemp(prefix="haversack_crash")
        self.port, other = (self.free() for _ in range(2))
        os.mkdir(f"{self.dir}/plugins")
        shutil.copy(wasm, f"{self.dir}/plugins/")
        with open(f"{self.dir}/flint.toml", "w") as f:
            f.write(f'online_mode = false\nlevel_type = "flat"\ndifficulty = "peaceful"\n[java]\nbind = "127.0.0.1:{self.port}"\n[bedrock]\nbind = "127.0.0.1:{other}"\n')
        with open(f"{self.dir}/ops.json", "w") as f:
            json.dump([{"uuid": offline("Packer"), "name": "Packer", "level": 4, "bypassesPlayerLimit": False}], f)
        self.log = open(f"{self.dir}/log", "w+")
        self.run = subprocess.Popen([flint], cwd=self.dir, stdin=subprocess.PIPE, stdout=self.log, stderr=subprocess.STDOUT, text=True)
        for _ in range(240):
            if "Bedrock Edition listening" in open(f"{self.dir}/log").read():
                return
            time.sleep(0.25)
        raise SystemExit("the server did not start")

    @staticmethod
    def free():
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            return s.getsockname()[1]

    def say(self, *lines):
        for line in lines:
            self.run.stdin.write(line + "\n")
        self.run.stdin.flush()

    def kill(self):
        self.run.send_signal(signal.SIGKILL)
        self.run.wait()

    def files(self, what):
        """How many there are in the player's file, in stashes, and on the ground."""
        def ground(path):
            raw, n = open(path, "rb").read(), 0
            for i in range(0, min(len(raw), 4096), 4):
                at = int.from_bytes(raw[i:i + 3], "big") * 4096
                if at:
                    size, kind = struct.unpack_from(">IB", raw, at)
                    body = raw[at + 5:at + 4 + size]
                    n += count(nbt({1: gzip.decompress, 2: zlib.decompress, 3: bytes}[kind](body)), what)
            return n

        def read(path):
            raw = open(path, "rb").read()
            return count(nbt(gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else zlib.decompress(raw) if raw[:1] == b"\x78" else raw), what)
        theirs = stashes = lies = 0
        for folder, _, names in os.walk(self.dir):
            for n in names:
                path = os.path.join(folder, n)
                if n == offline("Packer") + ".dat" and "/players/data" in folder:
                    theirs += read(path)
                elif n.endswith(".dat") and "/stashes/" in path:
                    stashes += read(path)
                elif n.endswith(".mca") and folder.endswith("/entities"):
                    lies += ground(path)
        return theirs, stashes, lies


def way(name, before, move, item, many, used=0):
    """before(server, bot): what was there at the last save. move: what happens after it. used: how many of it that uses up."""
    global failed
    s = Server()
    out = f"{s.dir}/bots"
    os.mkdir(out)
    try:
        javabot.setup("127.0.0.1", s.port, out, {})
        a, b = join("Packer", out), join("Leaver", out)
        a.pump(0.5)
        s.say("gamemode survival Packer", "gamerule keep_inventory true")
        before(s, a)
        s.say("save-all")
        a.pump(2)
        at_first = s.files(item)
        move(s, a)
        a.pump(0.6)
        b.pump(0.1)
        b.sock.close()
        a.pump(2)
        s.kill()
        now = s.files(item)
        ok = sum(at_first) == many == sum(now) + used and now != at_first
        failed += not ok
        says = "" if ok else ", nothing was moved" if now == at_first else ", DOUBLED" if sum(now) + used > many else ", LOST"
        print(f"{'PASS' if ok else 'FAIL'} {name}: (carried, in stashes, on the ground) was {at_first}, is {now} after the crash{says}", flush=True)
    finally:
        if s.run.poll() is None:
            s.kill()
        shutil.rmtree(s.dir)


def worn(s, a, *more):
    s.say("give Packer haversack:iron_backpack")
    a.pump(0.5)
    s.say("execute as Packer run backpack on")
    a.pump(0.5)
    for line in more:
        s.say(line)
        a.pump(0.4)


INSIDE, HOTBAR = 0, 36 + 27  # (An iron pack has three rows and one of buttons.)


def shift(s, a, slot):
    """Open the pack, shift-click a slot, and close it."""
    s.say("execute as Packer run backpack")
    a.pump(0.8)
    a.click(slot, 0, 1)
    a.pump(0.5)
    a.close()
    a.pump(0.4)


def filled(s, a, *more):
    worn(s, a, "give Packer minecraft:dirt 10")
    shift(s, a, HOTBAR)
    for line in more:
        s.say(line)
        a.pump(0.4)


def place(s, a):
    """Their last one is placed, and the strap hands them more."""
    x, y, z = (int(v // 1) for v in a.pos)
    a.use_on(x + 2, y - 1, z)
    a.pump(0.6)


def strapped(s, a):
    filled(s, a, "execute as Packer run backpack fit strap", "item replace entity Packer hotbar.0 with minecraft:dirt 1")


def near(s, a):
    """Something lies out of reach, and they come closer: the magnet puts it into the pack."""
    filled(s, a, "execute as Packer run backpack fit magnet", "execute as Packer run backpack fit collector",
           'execute at Packer run summon minecraft:item ~14 ~ ~ {Item:{id:"minecraft:dirt",count:7}}')


PACK, DIRT = "haversack:iron_backpack", "minecraft:dirt"
WAYS = {
    "put in by hand": (lambda s, a: worn(s, a, "give Packer minecraft:dirt 10"), lambda s, a: shift(s, a, HOTBAR), DIRT, 10),
    "taken out by hand": (filled, lambda s, a: shift(s, a, INSIDE), DIRT, 10),
    "put on": (lambda s, a: (s.say("give Packer haversack:iron_backpack"), a.pump(0.5)), lambda s, a: s.say("execute as Packer run backpack on"), PACK, 1),
    "taken off": (worn, lambda s, a: s.say("execute as Packer run backpack off"), PACK, 1),
    "handed over by the strap": (strapped, place, DIRT, 11, 1),
    "pulled in by the magnet": (near, lambda s, a: (s.say("execute at Packer run tp Packer ~12 ~ ~"), a.pump(2)), DIRT, 17),
    "dropped at death": (lambda s, a: worn(s, a, "gamerule keep_inventory false"), lambda s, a: s.say("kill Packer"), PACK, 1),
}

if __name__ == "__main__":
    for name in sys.argv[4:] or WAYS:
        way(name, *WAYS[name])
    print(f"{failed} FAILED" if failed else "all passed")
    sys.exit(bool(failed))
