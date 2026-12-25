#!/usr/bin/env python3
"""End-to-end test of the Caldera plugin on a real Flint server, with Flint's own scripted Java client: it raises a volcano,
lets it erupt and waits until its lava is cold. The server runs in offline mode on a flat creative world with
caldera.wasm in plugins/, ops.json naming LavaOp at level 4 (tools/caldera_bot.py ops), allow_flight = true, and a
plugins/caldera/config.toml with `minutes = 1.5` and `spare_spawn = 0`.

    FLINT_LANG=<vanilla dir>/lang_en.json python3 tools/caldera_bot.py <flint tools folder> <host> <port> <outdir>

It takes about seven minutes, most of it waiting for the lava to grow cold.
"""

import json
import sys
import time

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:LavaOp").digest())
    h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "LavaOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

javabot.HOST, javabot.PORT = sys.argv[2], int(sys.argv[3])


class Nowhere:
    def write(self, _):
        pass


# (The client keeps every packet in a file, and there are a great many here.)
javabot.open = lambda *_: Nowhere()
RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def main():
    op = join("LavaOp", sys.argv[4])
    run = lambda line, secs=0.3: " ".join(op.run(line, secs))

    def status():
        for _ in range(10):
            said = run("volcano status")
            if "{" in said:
                return json.JSONDecoder().raw_decode(said, said.index("{"))[0]
        raise RuntimeError("no status")

    def until(what, secs):
        end = time.time() + secs
        while time.time() < end:
            if what(s := status()):
                return s
            op.pump(2)
        return None

    def count(block, x0, y0, z0, x1, y1, z1):
        """How many there are of a block: they are copied high up into the sky."""
        n = 0
        for y in range(y0, y1 + 1, 6):
            top = min(y + 5, y1)
            for x in range(x0, x1 + 1, 32):
                far = min(x + 31, x1)
                said = run(f"clone {x} {y} {z0} {far} {top} {z1} {x} 250 {z0} filtered {block}", 0.2)
                n += next((int(w) for w in said.split() if w.isdigit()), 0) if "cloned" in said.lower() else 0
                run(f"fill {x} 250 {z0} {far} 255 {z1} air", 0.1)
        return n

    for line in ("gamerule spawn_mobs false", "gamerule advance_time false", "time set 3000", "gamemode creative", "tp @s 0.5 -20 0.5 0 0", "fill -2 -21 -2 2 -21 2 glass"):
        run(line)
    expect("caldera" in run("plugins").lower(), "the plugin runs")
    # It rises 110 blocks to the south.
    expect("rises" in run("volcano raise lesser"), "a volcano can be raised")
    m = until(lambda s: s.get("known"), 60)
    if not expect(m is not None, "it is known once it stands"):
        return
    op.pump(3)
    said = run("volcano list", 0.6)
    expect("Mount" in said and "south" in said, f"the list tells where it is: {said[:90]}")
    # A house at its foot that is protected, and one that is not. (The lower side of the crater can be any.)
    run("tp @s 60 -57 60")
    expect("60 blocks" not in run("volcano protect 9") and "9 blocks" in run("volcano protect 9"), "a place can be protected")
    for x in (55, -65):
        run(f"fill {x} -60 55 {x + 10} -56 65 oak_planks")
    run("tp @s 0.5 -20 0.5 0 0")
    run("setblock 60 -55 60 chest")
    kinds = {}
    hear = op.on_packet

    def on_packet(pid, data):
        if op.state == "play":
            kinds[pid] = kinds.get(pid, 0) + 1
        return hear(pid, data)

    op.on_packet = on_packet
    expect("stirs" in run("volcano erupt giant"), "it can be told to erupt")
    s = status()
    expect(s["phase"] == "Stirs" and s["giant"], "the ground trembles first")
    x, y, z = s["x"], s["y"], s["z"]
    expect("one eruption at a time" in run("volcano erupt"), "there is one at a time")
    expect(until(lambda s: s["phase"] == "Erupts", 40) is not None, "then it erupts")
    s = status()
    expect(not s["burst"] and s["force"] < 0.35, f"with little at first: {s['force']:.2f}")
    s = until(lambda s: s["burst"], 60)
    expect(s is not None and s["force"] > 0.6, "it grows until the great blast")
    before = kinds.get(1, 0)
    op.pump(10)
    expect(kinds.get(1, 0) - before > 60, f"smoke, embers and rocks are there to see: {kinds.get(1, 0) - before} in ten seconds")
    s = until(lambda s: s["rock"], 40)
    if expect(s is not None, f"a great rock comes down: {s and s['rock']}"):
        rx, ry, rz = s["rock"]
        n = sum(count(f"minecraft:{b}", rx - 9, ry - 3, rz - 9, rx + 9, ry + 8, rz + 9) for b in ("blackstone", "basalt", "magma_block"))
        expect(n > 60 and max(abs(rx - 60), abs(rz - 60)) > 20, f"and lies there, away from the protected house: {n} blocks")
    s = until(lambda s: s["phase"] == "Wanes", 150)
    if expect(s is not None and s["lava"] > 800, f"lava came down: {s and s['lava']}"):
        n = count("minecraft:lava", x - 100, -60, z - 100, x + 100, y - 20, z - 90 + 60)
        print("lava on the north side:", n)
    expect(count("minecraft:oak_planks", 55, -60, 55, 65, -55, 65) == 11 * 11 * 5, "the protected house stands")
    expect(until(lambda s: s["phase"] is None, 420) is not None, "its lava grows cold")
    op.pump(20)
    left = sum(count(f"minecraft:lava[level=0]", x - 100, y0, z - 90, x + 100, y0 + 11, z + 90) for y0 in (-60, -40))
    # (Inside of the mountain there is none.)
    expect(left == 0, f"no lava is left on the land: {left}")
    expect("No volcano erupts" in run("volcano calm"), "it is over")
    expect("1 protected" in run("execute positioned 60 -57 60 run volcano unprotect") or "protected places taken away" in (run("tp @s 60 -50 60") + run("volcano unprotect")), "protection can be taken away")


main()
print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
sys.exit(0 if all(RESULTS) else 1)
