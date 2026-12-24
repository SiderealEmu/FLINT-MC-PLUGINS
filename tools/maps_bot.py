#!/usr/bin/env python3
"""End-to-end test of the Maps plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode in creative, with maps.wasm in plugins/, ops.json naming
MapsOp at level 4, and `[plugins.web] maps = "127.0.0.1:8123"`:

    python3 tools/maps_bot.py ops > <server folder>/ops.json
    python3 tools/maps_bot.py <flint tools folder> <host> <port> <outdir> [web address]

It reads the minimap the way the game would (the title of a boss bar in the font of the
server's pack) and saves what it saw as <outdir>/minimap-*.png; it reads the web map's files
too.
"""

import json
import os
import struct
import sys
import time
import urllib.error
import urllib.request
import zlib

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:MapsOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "MapsOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from command_bot import nbt  # noqa: E402
from javabot import rvi  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
WEB = "http://" + (sys.argv[5] if len(sys.argv) > 5 else "127.0.0.1:8123")
WIDTHS, HEIGHTS = [32, 16, 8, 4, 2, 1], [8, 4, 2, 1]


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def get(path):
    try:
        with urllib.request.urlopen(f"{WEB}/{path}", timeout=5) as r:
            return r.read()
    except urllib.error.HTTPError:
        return None


def page(path):
    return json.loads(get(path))


def pictures(bot):
    """The pictures the bot was sent since its packets were last cleared: {(x, y): 0xrrggbb}
    with x from the middle of the screen, or None where one was taken away; and their bytes."""
    out = []
    for d in bot.got(10):
        if d[:6] != bytes.fromhex("f117b1c7ba25"):
            continue
        op, j = rvi(d, 16)
        if op == 1:
            out.append((None, len(d)))
        if op not in (0, 3):
            continue
        title = nbt(d, j + 1, d[j])[0]
        seen, at = {}, 0
        for part in title["extra"]:
            color = int(part["color"][1:], 16) if "color" in part else None
            for ch in part["text"]:
                n = ord(ch)
                if n < 0x4E00:
                    at += n - 0x100 - 128
                    continue
                n -= 0x4E00
                w = WIDTHS[n % 6]
                for y in range(HEIGHTS[n % 24 // 6]):
                    for x in range(w):
                        seen[(at + x, n // 24 + y)] = color
                at += w + 1
        assert at == 0, "a title without a width stands in the middle"
        out.append((seen, len(d)))
    return out


def png(path, seen, scale=5):
    x0, y0 = min(x for x, _ in seen), min(y for _, y in seen)
    w, h = max(x for x, _ in seen) - x0 + 1, max(y for _, y in seen) - y0 + 1
    rows = b""
    for y in range(h):
        row = b"".join(((seen.get((x0 + x, y0 + y), 0x7090B0)).to_bytes(3, "big")) * scale for x in range(w))
        rows += (b"\0" + row) * scale
    part = lambda kind, b: struct.pack(">I", len(b)) + kind + b + struct.pack(">I", zlib.crc32(kind + b))
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w * scale, h * scale, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b""))
    return w, h


def tile(path):
    """A flat tile: (names, blocks, heights)."""
    b = get("tiles/" + path)
    if b is None:
        return None
    raw = zlib.decompress(b)
    assert raw[:4] == b"FMT1"
    n = struct.unpack("<I", raw[4:8])[0]
    head, p = json.loads(raw[8 : 8 + n]), raw[8 + n :]
    a = 128 * 128
    return head["blocks"], [p[i] | p[a + i] << 8 for i in range(a)], [(p[2 * a + i] | p[3 * a + i] << 8) - 64 for i in range(a)]


def until(bot, what, secs):
    end = time.time() + secs
    while time.time() < end:
        bot.pump(0.5)
        r = what()
        if r:
            return r
    return what()


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    os.makedirs(out, exist_ok=True)
    javabot.setup(host, port, out, {})
    op = join("MapsOp", out)
    op.run("gamemode creative")
    op.run("time set noon")
    x, y, z = (int(v // 1) for v in op.pos)

    # ---- the web map ----
    s = page("settings.json")
    expect([w["id"] for w in s["worlds"]] == ["overworld", "the_nether", "the_end"], "the web map knows the worlds")
    expect(b"<canvas" in get(""), "the page is there")
    key = f"overworld/surface/0/{x // 128}_{z // 128}.fmt"
    # (The file is there once some of its chunks are; the one the player is in may come later.)
    i = (z % 128) * 128 + x % 128
    t = until(op, lambda: (lambda t: t if t and t[1][i] else None)(tile(key)), 40)
    expect(t is not None, "the land around the player gets drawn")
    # A block set by command shows after the delay.
    high = t[2][i] + 3
    op.run(f"setblock {x} {high} {z} minecraft:gold_block")
    seen = lambda: (lambda t: t[0][t[1][i]] == "gold_block" and t[2][i] == high)(tile(key))
    expect(until(op, seen, 25), "a change shows on the flat map")
    expect(until(op, lambda: get(f"tiles/overworld/3d/{x // 32}_{z // 32}.fmt"), 40), "the 3D map has the land")
    live = page("live.json")
    expect([p["name"] for p in live["players"]] == ["MapsOp"], "the player is on the web map")
    # It is written once a second.
    expect(until(op, lambda: key in page("live.json")["news"]["files"], 3), "browsers hear which tiles changed")
    op.run("map hide")
    op.pump(1.5)
    expect(page("live.json")["players"] == [], "/map hide")
    op.run("map show")
    r = op.run("map marker add Town hall yellow house")
    expect(any("Town hall" in c for c in r), "/map marker add")
    op.run("map area start Market blue")
    op.run(f"tp @s {x + 20} {high + 20} {z + 20}")
    op.pump(0.5)
    op.run("map area finish")
    r = op.run("map area point") + op.run("map area finish")
    expect(any("on the map" in c for c in r), "/map area")
    op.pump(1.5)
    m = page("markers.json")
    expect([(a["name"], a["icon"], a["color"]) for a in m["markers"]] == [("Town hall", "house", "#f2c93a")], "the marker is on the web map")
    expect(m["areas"] and len(m["areas"][0]["points"]) == 4, "two corners make a rectangle")
    print("     ", op.run("map status"))

    # ---- the minimap ----
    # Flint turns back a client's move of many blocks at once: teleport there instead.
    op.pk.clear()
    op.run(f"tp @s {x + 0.5} {high + 30} {z + 0.5}")
    op.move(x + 0.5, high + 30, z + 0.5, False)
    op.pump(1.5)
    got = pictures(op)
    if expect(got and got[-1][0], "the minimap is on the screen"):
        seen, size = got[-1]
        w, h = png(f"{out}/minimap-land.png", seen)
        right = max(x for x, _ in seen)
        expect((w, h) == (70, 77) and right <= 208, f"it is {w} by {h} in the corner (to {right})")
        print(f"      {size} bytes, {len(set(seen.values()))} colours")
        # The game shows the icons of effects in that corner: good ones in one row, bad ones below.
        top = min(y for _, y in seen)
        for effect, by in ("speed", 24), ("poison", 50):
            op.pk.clear()
            op.run(f"effect give @s {effect} 60")
            op.pump(1.5)
            tops = [min(y for _, y in s) for s, _ in pictures(op) if s]
            expect(tops and tops[-1] == top + by, f"it stands below the icon of {effect}")
        op.run("effect clear @s")
        op.pump(1.5)
    # New land settles first (leaves fall, water runs): some 2 seconds must be quiet.
    quiet = False
    for _ in range(5):
        op.pk.clear()
        op.pump(2)
        quiet = quiet or len(pictures(op)) == 0
    expect(quiet, "it is not sent again while nothing changes")
    # Walking: how much is sent.
    op.pk.clear()
    for n in range(40):
        op.move(x + 0.5 + n * 0.3, high + 30, z + 0.5, False)
        op.pump(0.05)
    got = pictures(op)
    print(f"      walking 2 s: {len(got)} pictures, {sum(s for _, s in got)} bytes")
    expect(0 < len(got) <= 12, "it moves along, a few times a second")
    op.run("waypoint add Far away pink star")
    op.run("minimap off")
    op.pump(0.5)
    expect(pictures(op)[-1][0] is None, "/minimap off takes it away")
    op.pk.clear()
    op.run("minimap on")
    op.pump(1)
    expect(pictures(op) and pictures(op)[-1][0], "/minimap on")
    land = pictures(op)[-1][0]
    # Under ground.
    op.run(f"fill {x - 6} -20 {z - 3} {x + 6} -17 {z + 3} minecraft:air")
    op.run(f"fill {x - 6} -21 {z - 3} {x + 6} -21 {z + 3} minecraft:oak_planks")
    op.pk.clear()
    op.run(f"tp @s {x} -20 {z}")
    op.pump(3)
    got = [p for p in pictures(op) if p[0]]
    if expect(got and got[-1][0] != land, "under ground the minimap changes"):
        png(f"{out}/minimap-cave.png", got[-1][0])
    # The map to hold.
    op.run(f"tp @s {x} {high + 5} {z}")
    op.pk.clear()
    r = op.run("minimap item")
    expect(any("Here is your minimap" in c for c in r), "/minimap item gives a map")
    op.move(x + 3.5, high + 5, z + 0.5, False)
    op.pump(1.5)
    maps = op.got(53)
    expect(any(len(d) > 200 for d in maps), "the map in the hand is drawn")
    r = op.run("minimap item")
    expect(any("back" in c for c in r), "/minimap item again takes it back")
    op.run("waypoint remove Far away")
    op.run("map marker remove Town hall")
    op.run("map area remove Market")
    op.pump(1.5)
    m = page("markers.json")
    expect(m == {"areas": [], "markers": []}, "markers and areas go away again")

    # A dimension that opens now: none of its first chunks may be missed.
    op.run("execute in minecraft:the_nether run tp @s 0 90 0")

    def whole():
        t = tile("the_nether/surface/0/0_0.fmt")
        return t and all(any(t[1][cz * 2048 + r * 128 + cx * 16 + i] for r in range(16) for i in range(16)) for cz in range(6) for cx in range(6))

    expect(until(op, whole, 60), "the Nether is drawn without gaps")
    op.run(f"execute in minecraft:overworld run tp @s {x} {high + 5} {z}")
    op.pump(1)

    print(f"{sum(RESULTS)} of {len(RESULTS)} checks passed")
    sys.exit(0 if all(RESULTS) else 1)


if __name__ == "__main__":
    main()
