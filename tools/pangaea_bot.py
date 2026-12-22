#!/usr/bin/env python3
"""End-to-end test of the Pangaea plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a new, ordinary world (not a flat one) with seed "1",
pangaea.wasm in plugins/ with its settings as they come, and ops.json naming PangOp at level 4:

    python3 tools/pangaea_bot.py ops > <server folder>/ops.json
    python3 tools/pangaea_bot.py <flint tools folder> <host> <port> <outdir>

It goes to places of that seed's world and measures them: a peak, the deep sea, a monument on
its floor, a river under a mountain, an island far out. With wildlands.wasm beside it the land
is the same, so the same places are right.
"""

import json
import re
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:PangOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "PangOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("PangOp", out)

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

    def go(x, z):
        run(f"tp PangOp {x} 310 {z}", "Teleported")
        for _ in range(30):  # until its chunk is there
            if run(f"execute if loaded {x} 0 {z}", "passed|failed")[0] == "passed":
                break
            op.pump(0.5)
        op.pump(1)

    def top(x, z, of="world_surface"):
        """The first free height above the ground (or above the sea's floor)."""
        m = run(f"execute positioned {x} 0 {z} positioned over {of} run tp PangOp ~ ~ ~", r"Teleported PangOp to \S+, (-?[\d.]+),")
        return float(m[1]) if m else None

    def is_block(x, y, z, block):
        m = run(f"execute if block {x} {y} {z} {block}", "passed|failed")
        return bool(m) and m[0] == "passed"

    run("gamemode spectator", "pectator")
    m = run("datapack list enabled", r"plugin/pangaea")
    expect(m, "the plugin's files are a data pack of the world")

    highest = 0
    for x, z in [(2352, -888), (2376, -888), (2352, -912), (2328, -888)]:
        go(x, z)
        highest = max(highest, top(x, z) or 0)
    expect(highest > 240, f"a mountain near the start reaches y {highest}")

    # The tunnel follows the line where the weirdness is 0, under ground above y 120.
    x, z = 2400, -576
    go(x, z)
    above = top(x, z) or 0
    wet = [y for y in range(50, 63) if is_block(x, y, z, "water")]
    air = [y for y in range(63, 72) if is_block(x, y, z, "#air")]
    expect(above > 120 and wet and len(air) >= 3, f"under ground of y {above} runs a river: water at {wet}, air at {air}")

    x, z = 3000, -3696
    go(x, z)
    floor = top(x, z, "ocean_floor")
    expect(floor is not None and floor < 0 and is_block(x, 61, z, "water"), f"the deep sea's floor is at y {floor}")

    m = run("locate structure monument", r"nearest minecraft:monument is at \[(-?\d+), [^,]+, (-?\d+)\]", 40)
    if expect(m, "there is an ocean monument"):
        x, z = int(m[1]), int(m[2])
        # Beside the monument, which is 58 blocks wide (go there first: Flint answers nothing
        # for a column whose chunk is not loaded yet).
        go(x - 40, z)
        beside = top(x - 40, z, "ocean_floor")
        go(x, z)
        foot = next((y for y in range(-60, 60) if any(is_block(x, y, z, b) for b in ("prismarine", "prismarine_bricks"))), None)
        expect(foot is not None and beside is not None and abs(foot - beside) < 16, f"it stands on the floor: its foot at y {foot}, the floor beside it at y {beside}")

    x, z = 15488, 8320
    go(x, z)
    y = top(x, z)
    expect(y and 64 <= y < 110 and not is_block(x, 63, z, "water"), f"an island in the widest ocean, y {y}")
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(not all(RESULTS))


main()
