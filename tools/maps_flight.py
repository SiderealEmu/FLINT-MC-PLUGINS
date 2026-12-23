#!/usr/bin/env python3
"""How fast the minimap keeps up with a player who flies over land nobody has seen, on a
server set up as for maps_bot.py:

    python3 tools/maps_flight.py <flint tools folder> <host> <port> <outdir> [seconds] [blocks a second] [zoom 0-2]

22 blocks a second is a sprinting flight in creative. For every second it prints how much of
the minimap was still dark, and of how much of it the server had sent the land; then how long
the map took to fill up once the player stood still. Every run flies over new land (a
direction of its own, by the clock).
"""

import math
import os
import struct
import sys
import time

import maps_bot as mb  # noqa: E402  (reads argv[1] as Flint's tools folder)
import javabot  # noqa: E402

SECONDS, SPEED, ZOOM = (float(a) if a else d for a, d in zip(sys.argv[5:8] + [""] * 3, (30, 22, 0)))
CHUNK = 47  # level_chunk_with_light


def dark(seen):
    """The share of the land's pixels that show nothing."""
    x0, y0 = min(x for x, _ in seen), min(y for _, y in seen)
    land = [seen.get((x0 + x, y0 + y)) for x in range(1, 69) for y in range(1, 69)]
    return sum(c is None or max(c >> 16, c >> 8 & 255, c & 255) < 0x20 for c in land) / len(land)


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    os.makedirs(out, exist_ok=True)
    javabot.setup(host, port, out, {})
    op = mb.join("MapsOp", out)
    # Only what is looked at is kept.
    got = {"land": set(), "seen": None, "at": time.time()}
    old = op.on_packet

    def on_packet(pid, data):
        if pid == CHUNK:
            got["land"].add(struct.unpack(">ii", data[:8]))
        old(pid, data)

    op.on_packet = on_packet
    op.run("gamemode spectator")
    op.run("time set noon")
    a = time.time() * 0.618 % (2 * math.pi)
    x, z = op.pos[0] + 3000 * math.cos(a), op.pos[2] + 3000 * math.sin(a)
    op.run(f"tp @s {x:.1f} 200 {z:.1f}")
    span = 34 << int(ZOOM)
    start, darks = time.time(), []

    def look(name):
        pics = [s for s, _ in mb.pictures(op) if s]
        op.pk.clear()
        if pics:
            got["seen"] = pics[-1]
        d = dark(got["seen"]) if got["seen"] else 1.0
        cx, cz = op.pos[0], op.pos[2]
        want = {(i, j) for i in range(math.floor((cx - span) / 16), math.floor((cx + span) / 16) + 1) for j in range(math.floor((cz - span) / 16), math.floor((cz + span) / 16) + 1)}
        have = len(want & got["land"]) / len(want)
        print(f"{time.time() - start:6.1f} s  dark {d:4.0%}  land {have:4.0%}  {name}", flush=True)
        return d, have

    def wait(limit):
        t = time.time()
        land = None
        while time.time() - t < limit:
            op.pump(0.5)
            d, have = look("standing")
            if have == 1 and land is None:
                land = time.time() - t
            # Dark letters and edges remain.
            if d < 0.04:
                break
        return time.time() - t, land

    print("arrived by teleport: map full after %.1f s, land after %s s" % wait(30))
    n, t0 = 0, time.time()
    x, y, z = op.pos
    while time.time() - t0 < SECONDS:
        t = time.time() - t0
        op.move(x + math.cos(a) * SPEED * t, y, z + math.sin(a) * SPEED * t, False)
        op.pump(0.05)
        n += 1
        if n % 20 == 0:
            darks.append(look("flying"))
    if got["seen"]:
        mb.png(f"{out}/flight.png", got["seen"])
    print(f"flying: {sum(d for d, _ in darks) / len(darks):.0%} of the map dark, {1 - sum(h for _, h in darks) / len(darks):.0%} without land from the server; worst {max(d for d, _ in darks):.0%}")
    print("after the flight: map full after %.1f s, land after %s s" % wait(60))
    print("     ", op.run("map status"), op.run("tps"))


if __name__ == "__main__":
    main()
