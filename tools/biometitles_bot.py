#!/usr/bin/env python3
"""End-to-end test of the Biome Titles plugin on a real Flint server, with Flint's own
scripted Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a new flat world with biometitles.wasm and emberdeep.wasm
in plugins/, allow_flight = true, the settings and ops.json that `prepare` writes:

    python3 tools/biometitles_bot.py prepare <server folder>
    python3 tools/biometitles_bot.py <flint tools folder> <host> <port> <outdir>

A player walks between biomes made with /fillbiome, and what the screen shows is read from
the packets the game would draw. Takes about a minute.
"""

import json
import os
import re
import sys

if sys.argv[1] == "prepare":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:BiomeOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    folder = sys.argv[2]
    with open(f"{folder}/ops.json", "w") as f:
        json.dump([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "BiomeOp", "level": 4, "bypassesPlayerLimit": False}], f)
    os.makedirs(f"{folder}/plugins/biometitles", exist_ok=True)
    with open(f"{folder}/plugins/biometitles/config.toml", "w") as f:
        f.write('settle_seconds = 1.0\nrepeat_seconds = 15\ngap_seconds = 1\nfade_in_seconds = 0.2\nstay_seconds = 0.6\nfade_out_seconds = 0.2\nskip = ["river"]\n[names]\ndesert = "The Dry Sea"\n[colours]\ndesert = "gold"\n')
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join, text  # noqa: E402

SUBTITLE = 115
RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("BiomeOp", out)

    def screen():
        """The titles that came since the last look, as (name, line below)."""
        shown = []
        for pid, data in op.pk:
            if pid == SUBTITLE:
                shown.append(read(plain(text(data, 0)[0])))
        op.pk.clear()
        return shown

    def read(s):
        """Name and line are in alphabets of their own (plugins/biometitles/src/java.rs)."""
        name = "".join(chr(ord(c) - 0xE000 + 32) for c in s if 0xE000 <= ord(c) < 0xE0E0)
        line = "".join(chr(ord(c) - 0xE0E0 + 32) for c in s if 0xE0E0 <= ord(c) < 0xE1C0)
        return name, line

    def plain(s):
        return re.sub("§.", "", s)

    def see(secs):
        op.pk.clear()
        op.chat.clear()
        op.pump(secs)
        return screen()

    def go(x, secs=3.5):
        op.pk.clear()
        op.chat.clear()
        op.sounds.clear()
        op.run(f"tp BiomeOp {x} {y} 8", secs)
        return screen()

    op.run("gamemode creative", 0.3)
    y = round(op.pos[1])
    see(4)  # What joining shows is looked at below, with a second visit.
    for n, biome in enumerate(["plains", "desert", "river", "cherry_grove", "windswept_gravelly_hills"]):
        x = 1000 + n * 64
        op.run(f"tp BiomeOp {x + 8} {y} 8", 1.0)
        op.run(f"fillbiome {x} -64 0 {x + 47} -40 15 minecraft:{biome}", 0.6)
    PLAINS, DESERT, RIVER, CHERRY, HILLS = (1000 + n * 64 + 8 for n in range(5))
    go(PLAINS, 17)  # Long enough for every biome to count as left long ago.

    op.run("biometitles found", 0.5)
    before = plain(" ".join(op.chat))
    expect("Plains" in before, f"it knows where a player has been ({before[:150]})")
    expect("River" not in before, "and says nothing of a biome that is left out")

    s = go(DESERT)
    expect(s == [("The Dry Sea", "New biome")], f"a first visit says so, with the owner's name for it ({s})")
    chimes = [snd for snd in op.sounds if "chime" in snd[0]]
    expect(len(chimes) == 1, f"and a chime ({chimes})")
    op.run("biometitles show windswept_gravelly_hills", 0.6)
    s = screen()
    expect(s == [("Windswept Gravelly Hills", "New biome")], f"a long name goes above the line too ({s})")

    s = go(RIVER)
    expect(s == [], f"a biome that is left out shows nothing ({s})")
    s = go(DESERT)
    expect(s == [], f"nor does one that was left a moment ago ({s})")
    s = go(CHERRY, 0.4) + go(DESERT)
    expect(s == [], f"nor a step over an edge ({s})")

    op.run("biometitles off", 0.4)
    s = go(HILLS)
    expect(s == [], f"nothing shows for who turned it off ({s})")
    op.run("biometitles on", 0.4)
    s = go(CHERRY)
    expect(s == [("Cherry Grove", "New biome")], f"and it shows again when turned on ({s})")

    op.pk.clear()
    op.chat.clear()
    op.run("execute in minecraft:the_nether run tp BiomeOp 8 90 8", 7)
    s = screen()
    expect(len(s) == 1 and s[0][0] == "The Nether" and s[0][1].startswith("New biome: "), f"the Nether says its name and the biome ({s})")
    chat = [plain(c) for c in op.chat]
    expect(not any("title" in c for c in chat), "no operator is told of every title")
    name = s[0][1].removeprefix("New biome: ") if s else "?"
    expect(any(c.startswith(name + ": ") for c in chat), f"Emberdeep's biome has its line in the chat ({chat[-2:]})")
    op.pk.clear()
    op.run(f"execute in minecraft:overworld run tp BiomeOp {CHERRY} {y} 8", 6)
    s = screen()
    expect(s == [("The Overworld", "Cherry Grove")], f"the way back does too ({s})")

    s = go(DESERT)
    expect(s == [("The Dry Sea", "")], f"a biome seen before has only its name ({s})")

    op.pk.clear()
    op.run("biometitles off", 0.2)
    op.run("emberdeep boss cinder_king", 1.0)
    s = screen()
    expect(len(s) == 1 and s[0][0] == "The Cinder King" and s[0][1], f"another plugin's title has the same look, and a player who wants no biomes gets it too ({s})")
    op.run("kill @e[type=!player]", 0.3)
    op.run("biometitles on", 0.2)

    op.chat.clear()
    op.run("biometitles reload", 0.5)
    expect(any("read again" in c for c in op.chat), "the settings can be read again")
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
