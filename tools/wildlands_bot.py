#!/usr/bin/env python3
"""End-to-end test of the Wildlands plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a new, ordinary world (not a flat one) with seed "777",
wildlands.wasm in plugins/ and ops.json naming WildOp at level 4:

    python3 tools/wildlands_bot.py ops > <server folder>/ops.json
    python3 tools/wildlands_bot.py <flint tools folder> <host> <port> <outdir>

It looks for every biome with /locate, then goes to some of them and looks for the blocks they
are made of.
"""

import json
import re
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:WildOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "WildOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

# A biome, and what its land must hold somewhere near.
LOOKS = {
    "maple_forest": ["red_poplar_leaves", "orange_poplar_leaves", "yellow_poplar_leaves"],
    "volcanic_slopes": ["basalt", "blackstone", "smooth_basalt"],
    "salt_flats": ["calcite", "white_concrete_powder", "diorite"],
    "crystal_caves": ["amethyst_block", "calcite", "smooth_basalt"],
    "granite_caves": ["granite"],
}
RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("WildOp", out)

    def run(cmd, until, secs=20):
        """Runs a command and waits for an answer that `until` matches."""
        op.chat.clear()
        op.run(cmd, 0.1)
        for _ in range(int(secs * 10)):
            for line in op.chat:
                if m := re.search(until, re.sub("§.", "", line)):
                    return m
            op.pump(0.1)
        print("  /" + cmd, "answered", op.chat[-3:])
        return None

    m = run("wildlands list", r"(\d+) of (\d+) biomes are in this world: (.*)")
    names = re.findall(r"[a-z_]+", m[3]) if m else []
    expect(m and m[1] == m[2] == str(len(names)) and len(names) >= 90, f"the list names {len(names)} biomes")

    places = {}
    for b in names:
        m = run(f"locate biome wildlands:{b}", rf"nearest wildlands:{b} is at \[(-?\d+), (-?\d+|~), (-?\d+)\]")
        if m:
            places[b] = (int(m[1]), 64 if m[2] == "~" else int(m[2]), int(m[3]))
    missing = [b for b in names if b not in places]
    # /locate looks 6400 blocks far, and no world has every climate that near (vanilla's either).
    expect(names and len(missing) <= 2, f"nearly every biome lies within 6400 blocks; not: {missing}")

    run("gamemode spectator", "pectator")
    for b in LOOKS:
        if b not in places:
            continue
        x, y, z = places[b]
        want = " ".join(w.capitalize() for w in b.split("_"))
        # /locate gives the nearest edge, and the game blurs edges by a few blocks: step around it.
        for dx, dz, dy in [(0, 0, 0), (6, 0, 0), (-6, 0, 0), (0, 6, 0), (0, -6, 0), (0, 0, -6)]:
            op.run(f"tp WildOp {x + dx}.5 {y + dy} {z + dz}.5", 3 if not (dx or dz or dy) else 1)
            m = run("wildlands", r"You are in ([A-Za-z ]+), (.*)\.")
            if m and m[1] == want:
                break
        expect(m and m[1] == want and m[2].startswith("one of"), f"/wildlands at {b} says {m and m[1]}")
        # Counts them by turning them into barriers, in this world nobody keeps.
        found = 0
        for block in LOOKS[b]:
            for low in range(max(-60, y - 40), y + 40, 20):
                m = run(f"fill {x - 19} {low} {z - 19} {x + 19} {low + 19} {z + 19} barrier replace {block}", r"filled (\d+) block|(No blocks) were", 10)
                found += int(m[1] or 0) if m else 0
        expect(found > 100, f"{b} has {found} of its blocks")
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
