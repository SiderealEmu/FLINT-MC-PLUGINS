#!/usr/bin/env python3
"""End-to-end test of the Farsight plugin on a real Flint server, with Flint's own scripted Java
client: how near a player's game is told to show things, and what it is told of the spyglass. The
server runs in offline mode on a flat world with farsight.wasm in plugins/, and ops.json naming FarOp at
level 4 (tools/farsight_bot.py ops).

    python3 tools/farsight_bot.py <flint tools folder> <host> <port> <outdir>

It takes about half a minute.
"""

import json
import os
import struct
import sys

NAME = "FarOp"

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(f"OfflinePlayer:{NAME}".encode()).digest())
    h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": NAME, "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
ABILITIES, SYSTEM_CHAT = 66, 125  # (the line above the hotbar is a message that says so)
HOTBAR = (0, 36)


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


class Eyes:
    """What the client's view is made of."""

    def __init__(self, bot):
        self.bot, self.usual, self.said = bot, 0.1, b""
        was = bot.on_packet

        def on_packet(pid, data):
            if bot.state == "play" and pid == ABILITIES:
                self.usual = struct.unpack(">f", data[5:9])[0]
            if bot.state == "play" and pid == SYSTEM_CHAT and data[-1]:
                self.said = data
            return was(pid, data)

        bot.on_packet = on_packet

    def near(self):
        """How many times as near things are, as the game works it out for somebody on foot."""
        return round(1 / max(0.1, min(1.5, (0.1 / self.usual + 1) / 2)), 2)


def main():
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    op = join(NAME, sys.argv[4])
    eyes = Eyes(op)

    def run(*commands, wait=0.5):
        for c in commands:
            op.run(c, 0.1)
        op.pump(wait)

    def sneak(times=1, wait=0.4):
        for _ in range(times):
            op.sneak(True)
            op.pump(0.1)
            op.sneak(False)
            op.pump(0.1)
        op.pump(wait)

    def let_go():
        op.send(41, javabot.vi(6) + javabot.pos_long(0, 0, 0) + bytes([0]) + javabot.vi(0))
        op.pump(0.5)

    def held(item):
        run(f"item replace entity {NAME} weapon.mainhand with {item}")
        return op.slot(HOTBAR[1], 0)[0]

    run("gamerule spawn_mobs false", "kill @e[type=!player]", f"gamemode survival {NAME}", f"clear {NAME}", "zoom off")
    other, spyglass = held("recovery_compass"), held("spyglass")
    expect(spyglass != other and eyes.near() == 1, f"at first a spyglass is one, and the view as ever ({spyglass}, {other}, {eyes.near()})")

    op.use_item(0, 0)
    op.pump(0.5)
    expect(b"10x" in eyes.said and op.slot(36, 0)[0] == spyglass, f"looking through it says how strong it is ({eyes.said})")
    for times in (2, 4, 7):
        sneak()
        expect(eyes.near() == times and op.slot(36, 0)[0] == other and f"{times}x".encode() in eyes.said, f"sneaking sets it to {times}x ({eyes.near()}, {op.slot(36, 0)}, {eyes.said})")
    sneak()
    expect(eyes.near() == 1 and op.slot(36, 0)[0] == spyglass and b"10x" in eyes.said, f"and then it is the game's own again ({eyes.near()}, {op.slot(36, 0)}, {eyes.said})")
    sneak(2)
    let_go()
    expect(eyes.near() == 1, f"without looking through it the view is as ever ({eyes.near()})")
    sneak(2)
    expect(eyes.near() == 1, f"in survival nothing comes nearer by sneaking ({eyes.near()})")
    eyes.said = b""
    run("zoom")
    expect(eyes.near() == 1, f"nor by /zoom ({eyes.near()})")

    op.sock.close()
    op = join(NAME, sys.argv[4])
    eyes = Eyes(op)
    op.pump(0.5)
    op.use_item(0, 0)
    op.pump(0.5)
    expect(eyes.near() == 4 and b"4x" in eyes.said, f"on the next join the spyglass is as strong as it was ({eyes.near()}, {eyes.said})")
    let_go()

    run(f"clear {NAME}", f"gamemode creative {NAME}")
    sneak()
    op.pump(0.8)
    sneak()
    expect(eyes.near() == 1, f"in creative, sneaking slowly does nothing ({eyes.near()})")
    op.pump(0.8)
    sneak(2)
    expect(eyes.near() == 2, f"sneaking twice quickly does ({eyes.near()})")
    for times in (4, 8, 1):
        sneak()
        expect(eyes.near() == times, f"once more: {times} ({eyes.near()})")
    run("zoom 3")
    expect(eyes.near() == 3, f"/zoom 3 ({eyes.near()})")
    run("zoom 40")
    expect(eyes.near() == 3, f"/zoom 40 is none ({eyes.near()})")
    run(f"gamemode survival {NAME}")
    expect(eyes.near() == 1, f"it ends with creative mode ({eyes.near()})")
    run(f"gamemode creative {NAME}", "zoom")
    was = eyes.near()
    run("zoom")
    expect((was, eyes.near()) == (2, 1), f"/zoom turns it on and off ({was}, {eyes.near()})")
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
