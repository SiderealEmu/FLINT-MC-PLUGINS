#!/usr/bin/env python3
"""End-to-end test of the Torchlight plugin on a real Flint server, with Flint's own scripted Java
client: what lights each player's game is told of. The server runs in offline mode on a flat creative
world with torchlight.wasm in plugins/ (skywright.wasm too, for the part with a ship), ops.json naming
LampOp and LampTwo at level 4 (tools/torchlight_bot.py ops) and allow_flight = true.

    python3 tools/torchlight_bot.py <flint tools folder> <host> <port> <outdir> [ship]

It takes about a minute.
"""

import json
import os
import sys

NAMES = ["LampOp", "LampTwo"]

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    def offline(name):
        h = bytearray(hashlib.md5(f"OfflinePlayer:{name}".encode()).digest())
        h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
        return str(uuid.UUID(bytes=bytes(h)))

    print(json.dumps([{"uuid": offline(n), "name": n, "level": 4, "bypassesPlayerLimit": False} for n in NAMES]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
BLOCK_UPDATE, LEVEL_CHUNK, SECTION_BLOCKS_UPDATE = 9, 47, 87
Y = -60  # the first air over the flat ground


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


class Seen:
    """The blocks a client was told of since it joined."""

    first = None  # the state of the dimmest light block

    def __init__(self, bot):
        self.blocks, self.told = {}, 0
        was = bot.on_packet

        def on_packet(pid, data):
            if bot.state == "play":
                self.hear(pid, data)
            return was(pid, data)

        bot.on_packet = on_packet

    def hear(self, pid, d):
        if pid == BLOCK_UPDATE:
            v = int.from_bytes(d[:8], "big")
            x, y, z = v >> 38, v & 0xFFF, v >> 12 & 0x3FFFFFF
            self.put(x - (x >> 25 << 26), y - (y >> 11 << 12), z - (z >> 25 << 26), javabot.rvi(d, 8)[0])
        elif pid == SECTION_BLOCKS_UPDATE:
            v = int.from_bytes(d[:8], "big")
            x, z, y = v >> 42, v >> 20 & 0x3FFFFF, v & 0xFFFFF
            x, z, y = x - (x >> 21 << 22), z - (z >> 21 << 22), y - (y >> 19 << 20)
            n, i = javabot.rvi(d, 8)
            for _ in range(n):
                v, i = javabot.rvi(d, i)
                self.put(x * 16 + (v >> 8 & 15), y * 16 + (v & 15), z * 16 + (v >> 4 & 15), v >> 12)
        elif pid == LEVEL_CHUNK:
            x, z = (int.from_bytes(d[i : i + 4], "big", signed=True) for i in (0, 4))
            self.blocks = {p: b for p, b in self.blocks.items() if (p[0] >> 4, p[2] >> 4) != (x, z)}

    def put(self, x, y, z, state):
        self.blocks[x, y, z] = state
        self.told += 1
        self.last = (x, y, z, state)

    def lights(self):
        """Where there is light: how much, and whether it stands in water."""
        out = {}
        for p, b in self.blocks.items():
            i = b - Seen.first
            if 0 <= i < 32:
                out[p] = (i // 2, i % 2 == 0)
        return out


def main():
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    op, two = (join(n, sys.argv[4]) for n in NAMES)
    mine, theirs = Seen(op), Seen(two)

    def run(*commands, wait=0.6):
        for c in commands:
            op.run(c, 0.1)
        both(wait)

    def both(secs):
        for _ in range(max(1, round(secs / 0.1))):
            op.pump(0.05)
            two.pump(0.05)

    run("gamemode creative @a", "gamerule spawn_mobs false", "gamerule advance_time false", "time set 18000", "weather clear", "kill @e[type=!player]", "clear @a", f"fill -20 {Y} -20 20 {Y + 6} 20 air", f"tp LampOp 0.5 {Y} 0.5", f"tp LampTwo 6.5 {Y} 0.5")
    # Which number a light block has.
    run(f"setblock 3 {Y + 4} 3 light[level=1]")
    Seen.first = mine.blocks[3, Y + 4, 3] - 3
    run(f"setblock 3 {Y + 4} 3 air")
    expect(not mine.lights(), f"nothing gives light at first ({Seen.first}, {mine.lights()})")

    head = (0, Y + 1, 0)
    run("item replace entity LampOp weapon.mainhand with torch")
    expect(mine.lights() == {head: (14, False)} == theirs.lights(), f"a torch in a hand lights up the place, for both players ({mine.lights()}, {theirs.lights()})")
    trail = []
    for i in range(1, 11):
        op.move(0.5 + i * 0.25, Y, 0.5)
        both(0.1)
        trail.append(mine.lights())
    both(0.3)
    expect(all(len(t) == 1 for t in trail) and mine.lights() == {(3, Y + 1, 0): (14, False)} == theirs.lights(), f"it goes along, always one ({[sorted(t) for t in trail]})")
    told = mine.told
    both(1.5)
    expect(mine.told == told, f"nothing is told while nothing moves ({mine.told - told}, {mine.last})")

    run(f"setblock 3 {Y + 1} 0 minecraft:stone", wait=1.0)
    # (A player whose head is in a block, for a moment.)
    expect((3, Y + 1, 0) not in mine.lights() and list(mine.lights().values()) == [(14, False)], f"a block that comes there is seen, and the light finds another place ({mine.lights()})")
    run(f"setblock 3 {Y + 1} 0 air", wait=1.4)
    expect(mine.lights() == {(3, Y + 1, 0): (14, False)}, f"when the block is gone it is there again ({mine.lights()})")
    op.move(0.5, Y, 0.5)

    run("item replace entity LampOp weapon.mainhand with stick")
    expect(not mine.lights() and not theirs.lights(), f"a stick gives none ({mine.lights()})")
    run("item replace entity LampOp weapon.offhand with lantern", wait=1.0)
    expect(mine.lights() == {head: (15, False)}, f"the other hand counts, too ({mine.lights()})")
    run("item replace entity LampOp weapon.offhand with air", "item replace entity LampOp armor.head with jack_o_lantern", wait=1.0)
    expect(mine.lights() == {head: (15, False)}, f"and what is on the head ({mine.lights()})")
    run("item replace entity LampOp armor.head with air", "item replace entity LampOp weapon.mainhand with lava_bucket", wait=1.0)
    expect(mine.lights() == {head: (15, False)}, f"a bucket of lava shines ({mine.lights()})")
    run("clear @a", wait=1.0)
    expect(not mine.lights(), f"empty hands do not ({mine.lights()})")

    run(f"summon item 0.5 {Y} 4.5 {{Item:{{id:\"minecraft:glowstone\",count:3}}}}", wait=0.4)
    expect(list(mine.lights().values()) == [(15, False)], f"an item on the ground lights up at once ({mine.lights()})")
    run("kill @e[type=item]", wait=0.8)
    expect(not mine.lights(), f"and is out when it is gone ({mine.lights()})")
    run(f"summon blaze 0.5 {Y} 5.5 {{NoAI:1b}}", f"summon pig -8.5 {Y} 5.5 {{NoAI:1b,Fire:400s}}", f"summon zombie -8.5 {Y} -8.5 {{NoAI:1b,equipment:{{mainhand:{{id:\"minecraft:soul_torch\",count:1}}}}}}", f"summon cow 9.5 {Y} -8.5 {{NoAI:1b}}", wait=1.0)
    levels = {(p[0], p[2]): v[0] for p, v in mine.lights().items()}
    expect(levels == {(0, 5): 12, (-9, 5): 15, (-9, -9): 10}, f"a blaze, a burning pig and a zombie with a soul torch glow, a cow does not ({levels})")
    run("time set 6000", wait=1.6)
    expect(not mine.lights(), f"by day none of them shows ({mine.lights()})")
    run("time set 18000", "kill @e[type=!player]", wait=1.6)

    run(f"fill -3 {Y} -3 3 {Y + 3} 3 water", "item replace entity LampOp weapon.mainhand with torch", wait=1.4)
    op.move(0.5, Y, 0.5)
    both(0.6)
    expect(not mine.lights(), f"a torch is out under water ({mine.lights()})")
    run("item replace entity LampOp weapon.mainhand with sea_lantern", wait=0.8)
    expect(list(mine.lights().values()) == [(15, True)], f"a sea lantern is not, and the water stays ({mine.lights()})")
    run(f"fill -3 {Y} -3 3 {Y + 3} 3 air", wait=1.4)

    run("lights off", wait=0.6)
    expect(not mine.lights() and len(theirs.lights()) == 1, f"/lights off is for one player alone ({mine.lights()}, {theirs.lights()})")
    op.sock.close()
    two.pump(1.0)
    expect(not theirs.lights(), f"who leaves takes the light along ({theirs.lights()})")
    op = join(NAMES[0], sys.argv[4])
    mine = Seen(op)
    both(1.0)
    expect(not mine.lights() and len(theirs.lights()) == 1, f"it is still off on the next join ({mine.lights()}, {theirs.lights()})")
    run("lights on", wait=0.6)
    expect(len(mine.lights()) == 1, f"/lights on ({mine.lights()})")
    run("clear @a", wait=0.8)
    if "ship" in sys.argv[5:]:
        ship(op, mine, run, both)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


def ship(op, mine, run, both):
    """An airship of Skywright with a lantern at the bow, as tools/perf.py builds and flies it."""
    import panel_words
    import perf
    import plugin_bot

    perf.panel_words, perf.plugin_bot = panel_words, plugin_bot

    x, y, z = 60, Y, 60
    at = lambda dx, dy, dz: f"{x + dx} {y + dy} {z + dz}"
    run(f"tp LampOp {x + .5} {y + 1} {z + 1.5} 180 30", wait=2.0)
    run(f"fill {at(-2, 0, -3)} {at(2, 0, 2)} oak_planks", *(f"setblock {at(*p)} {b}" for p, b in {(0, 1, 0): "skywright:helm[facing=south]", (1, 1, 0): "skywright:bench", (0, 1, -2): "skywright:ember_box", (-2, 1, 1): "skywright:clatter_engine[facing=south]", (-1, 0, 3): "skywright:airscrew[facing=south]", (1, 0, 3): "skywright:airscrew[facing=south]"}.items()))
    run(*(f"fill {at(dx, 1, dz)} {at(dx, 4, dz)} oak_fence keep" for dx, dz in ((-2, -3), (2, 2))), f"fill {at(-3, 5, -4)} {at(3, 10, 2)} skywright:sailcloth", f"fill {at(-2, 5, -3)} {at(2, 9, 1)} air", f"setblock {at(2, 1, -3)} lantern")
    run("gamemode survival LampOp", "give LampOp coal 64", f"tp LampOp {x + .5} {y + 1} {z + 1.5}", wait=0.6)
    for p in ((0, 1, -2), (-2, 1, 1), (0, 1, 0)):
        perf.click(op, x + p[0], y + p[1], z + p[2])
        both(0.8)
    perf.aboard(op)
    both(1.5)
    before = mine.lights()
    expect((x + 2, y + 1, z - 3) in before, f"a lantern on a ship gives light where it is ({before})")
    perf.cast_off(op, "ship list", x)
    for _ in range(12):
        op.send(43, bytes([16 | 1]))
        both(0.5)
    after = mine.lights()
    expect(after and max(p[1] for p in after) > y + 2, f"and rises with her ({after})")


main()
