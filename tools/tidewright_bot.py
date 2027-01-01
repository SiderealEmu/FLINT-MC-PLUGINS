#!/usr/bin/env python3
"""End-to-end test of the Tidewright plugin (with Create beside it) on a real Flint server,
with Flint's own scripted Java client (tools/javabot.py and tools/plugin_bot.py in the Flint
repository).

The server runs in offline mode with tidewright.wasm and create.wasm in plugins/, ops.json
naming ShipOp at level 4, allow_flight = true, and a flat world that is a sea of 60 blocks:

    level_type = "flat"
    generator_settings = '{"layers":[{"block":"minecraft:bedrock","height":1},{"block":"minecraft:sand","height":3},{"block":"minecraft:water","height":60}],"biome":"minecraft:deep_ocean"}'

    python3 tools/tidewright_bot.py ops > <server folder>/ops.json
    python3 tools/tidewright_bot.py <flint tools folder> <host> <port> <outdir> [part ...]

The parts are boat, submarine, steam and cargo; all of them when none is named. `waves` needs
groundswell.wasm there too. The scripted client is
not carried by what it stands on, so the bot walks along with the ship it is on.
"""

import json
import math
import os
import re
import struct
import subprocess
import sys
import time

NAME = "ShipOp"

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(f"OfflinePlayer:{NAME}".encode()).digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": NAME, "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
from javabot import vi  # noqa: E402
from panel_words import dialog  # noqa: E402
from plugin_bot import bars, join, press  # noqa: E402
import javabot  # noqa: E402



def with_boxes(op):
    """Has the bot note where interaction entities (type 72) appear."""
    op.boxes = {}
    was = op.on_packet

    def on_packet(pid, data):
        if pid == 1:
            eid, j = javabot.rvi(data, 0)
            kind, j = javabot.rvi(data, j + 16)
            if kind == 72:
                op.boxes[eid] = struct.unpack(">ddd", data[j : j + 24])
        return was(pid, data)

    op.on_packet = on_packet


RESULTS = []
FORWARD, BACK, LEFT, RIGHT, JUMP, SHIFT, SPRINT = 1, 2, 4, 8, 16, 32, 64
SB_INTERACT, SB_INPUT = 26, 43
SURFACE = -0.11


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


class Crew:
    def __init__(self, op):
        self.op = op
        # Where the bot stands on the ship, from the middle of the block she turns round.
        self.on = (0, 0, 0)

    def passed(self, test):
        return any("Test passed" in t for t in self.op.run("execute " + test, 0.2))

    def block(self, x, y, z, what):
        return self.passed(f"if block {x} {y} {z} {what}")

    def ship(self):
        # (A busy machine may answer late.)
        for secs in (0.12, 0.3, 1.0):
            r = " ".join(self.op.run("vessel list", secs))
            m = re.search(r"(\d+) blocks at (-?[\d.]+), (-?[\d.]+), (-?[\d.]+) \(yaw (-?\d+)", r)
            if m or "0 active ships" in r:
                break
        return tuple(float(v) for v in m.groups()) if m else None

    def seated(self):
        return self.passed(f"as {NAME} on vehicle if entity @s[type=text_display]")

    def stand_up(self):
        """Lets go of the wheel."""
        for k in (SHIFT, 0):
            self.op.send(SB_INPUT, bytes([k]))
            self.op.pump(0.3)

    def follow(self):
        s = self.ship()
        if not s:
            return None
        to = self.spot(s, self.on)
        self.op.move(*to)
        return s

    def keys(self, k, secs):
        """Hold keys for a while and walk along with the ship."""
        self.op.pk.clear()
        self.op.send(SB_INPUT, bytes([k]))
        end = time.time() + secs
        while time.time() < end:
            self.follow()
        said = bars(self.op)
        self.op.send(SB_INPUT, b"\0")
        self.op.pump(0.1)
        return said

    def rest(self, secs):
        return self.keys(0, secs)

    def answer(self, button):
        d = dialog(self.op) or {}
        acts = [a.get("action", {}).get("payload", {}) for a in d.get("actions", [])]
        form = next((a["form"] for a in acts if "form" in a), None)
        if form is None:
            return d, []
        return d, press(self.op, {"form": form, "button": button}, 1.0)

    def spot(self, s, at):
        """Where a point of the ship is in the world, with `s` from `ship`."""
        a = math.radians(s[4])
        x, y, z = at
        return (s[1] + x * math.cos(a) - z * math.sin(a), s[2] + y, s[3] + x * math.sin(a) + z * math.cos(a))

    def use(self, at, stand):
        """Uses a block of the ship: goes away, so that its box is gone, and stands beside it.
        False: no box to click on came."""
        was = self.on
        for up in (7, 14):
            self.on = (0, up, 0)
            self.follow()
        self.op.pump(0.4)
        self.op.boxes.clear()
        self.on = (0, 7, 0)
        self.follow()
        self.on = stand
        for _ in range(3):
            s = self.follow()
        self.op.pump(0.2)
        to = self.spot(s, at)
        # What makes her solid has boxes too, one for each part of a block; those to click on
        # come last.
        near = [e for e, p in self.op.boxes.items() if math.dist(p, to) < 1.3 and math.dist(p[::2], to[::2]) < 0.4]
        self.last = max(near, default=None)
        if near:
            self.click(self.last)
        self.on = was
        return bool(near)

    def click(self, entity):
        self.op.send(SB_INTERACT, vi(entity) + vi(0) + b"\0" + b"\0")
        self.op.pump(0.5)


def rowboat(c):
    """Builds a rowing boat and casts off."""
    op = c.op
    op.run(f"tp {NAME} 0.5 1 2.5", 0.6)
    # Her floor is a layer under water, her sides stand out of it.
    op.run("fill -1 -1 -3 1 -1 3 oak_planks", 0.2)
    op.run("fill -2 0 -4 2 0 4 oak_planks", 0.2)
    op.run("fill -2 -1 -4 2 -1 4 oak_planks", 0.2)
    op.run("fill -1 0 -3 1 0 3 air", 0.2)
    op.run("setblock 0 0 1 tidewright:helm[facing=south]", 0.2)
    op.run("setblock 0 0 4 tidewright:rudder[facing=south]", 0.2)
    for z in (-1, 0, 1, 2):
        op.run(f"setblock -3 0 {z} tidewright:oar[facing=west]", 0.1)
        op.run(f"setblock 3 0 {z} tidewright:oar[facing=east]", 0.1)
    op.run('setblock 1 0 -3 chest[facing=south]{Items:[{Slot:4b,id:"minecraft:diamond",count:7}]}', 0.2)
    c.on = (0, 0.5, 2)
    op.run(f"tp {NAME} 0.5 0 2.5", 0.5)
    op.use_on(0, 0, 1)
    op.pump(1.0)
    d = json.dumps(dialog(op) or {})
    expect("Floats" in d and "8 oars" in d and "sink" not in d, f"the wheel says she floats and is rowed ({d[:600]})")
    op.boxes.clear()
    _, said = c.answer(0)
    s = c.ship()
    expect(s and s[0] == 79, f"she casts off ({s}, {said[-2:]})")
    return s


def waves(c):
    """On the waves of Groundswell (its config.toml has to say `sea_level = -1`)."""
    if not rowboat(c):
        return
    # The sea is looked at anew first, and waves have to come.
    start, seen, late = time.time(), [], []
    while time.time() < start + 50:
        s = c.follow()
        if s:
            (late if time.time() > start + 10 else seen).append(s[2])
    expect(late and max(late) - min(late) > 0.25, f"she rises and falls with the waves ({min(late, default=0):.1f} to {max(late, default=0):.1f})")
    expect(all(-3.5 < y < 6 for y in seen + late), "and stays on the sea")


def boat(c):
    """A rowing boat with a sail: no Create in it."""
    op = c.op
    s = rowboat(c)
    expect(c.block(0, -1, 0, "water"), "the sea closes where she lay")
    c.rest(3)
    s = c.follow()
    expect(s and -3.5 < s[2] < 4, f"she floats ({s})")
    expect(c.seated(), "whoever has the wheel sits, so that they neither walk nor get caught on things")
    for z in (-9, -12):
        op.run(f"fill -3 0 {z} 3 0 {z} lily_pad", 0.1)
    op.run("fill -2 0 -15 2 0 -15 kelp", 0.1)
    said = c.keys(FORWARD, 5)
    f = c.follow()
    expect(f and f[3] < -16, f"rowing takes her north ({s} -> {f}, {said[-1:]})")
    pads = " ".join(op.run("fill -1 0 -12 1 0 -9 air replace lily_pad", 0.3))
    expect(c.seated() and "No blocks" in pads, f"through lily pads, which break, and nobody is knocked from the wheel ({pads})")
    c.keys(FORWARD | RIGHT, 4)
    r = c.follow()
    expect(r and r[4] > 20, f"right turns her clockwise ({r})")
    c.rest(5)
    a = c.follow()
    c.rest(1)
    b = c.follow()
    # (On the waves of Groundswell she goes on rising and falling.)
    expect(math.dist((a[1], a[3]), (b[1], b[3])) < 0.7, f"she comes to rest without her oars ({a} {b})")
    c.stand_up()
    said = " ".join(op.run("vessel dock", 0.5))
    expect("must be at the wheel" in said, f"sneaking lets go of the wheel ({said})")
    # The chest, and the wheel again.
    op.events.clear()
    expect(c.use((1, 1, -3), (0.5, 0.5, -1.5)), "her chest can be clicked on")
    opened = op.opened()
    expect(op.opened(), f"her chest opens ({opened[:2]})")
    # The button is still down (a game pad's clicks again before the menu is up).
    op.pk.clear()
    op.events.clear()
    c.click(c.last)
    said = bars(op)
    expect(not said and not op.opened(), f"a click that goes on leaves it as it is ({said})")
    # A game that never showed the menu: its player clicks again later.
    op.pump(1)
    op.pk.clear()
    op.events.clear()
    c.click(c.last)
    said = bars(op)
    expect(op.opened() and not said, f"her chest opens again for whoever does not see it ({said})")
    expect("diamond" in str(op.slot(4)) or op.slot(4), f"and holds the diamonds ({op.slot(4)})")
    op.click(4, 0, 1)
    op.pump(0.3)
    op.close()
    op.pump(0.5)
    n = " ".join(op.run(f"clear {NAME} diamond 0", 0.3))
    expect(" 7 " in n or "7 matching" in n, f"they can be taken out ({n})")
    expect(c.use((0, 1, 1), (0, 0.5, 2)), "her wheel can be clicked on")
    before = c.follow()
    c.keys(BACK, 3)
    after = c.follow()
    expect(math.dist(before[1:4], after[1:4]) > 1.5, f"the wheel can be taken again, and she goes astern ({before} -> {after})")
    # A wall where she just was, whose water she remembers.
    c.rest(2)
    at = c.follow()
    x, z = round(at[1]), round(at[3]) + 8
    wall = f"fill {x - 9} -3 {z} {x + 9} 1 {z}"
    op.run(f"{wall} glass", 1.2)
    c.keys(FORWARD, 4)
    held = c.follow()
    expect(at[3] - 1 < held[3] < z - 3, f"a new wall in water she has been through holds her up ({at} -> {held}, wall at {z})")
    op.run(f"{wall} water", 1.2)
    c.keys(FORWARD, 4)
    free = c.follow()
    expect(free[3] > z, f"and when it is gone she goes on ({free})")
    dock(c, 79)


def dock(c, blocks):
    """Docks from the wheel and finds the wheel in the world again. Returns where it is."""
    s = c.follow()
    said = " ".join(c.op.run("vessel dock", 1.0))
    x, y, z = (math.floor(v) for v in s[1:4])
    left = c.ship()
    r = " ".join(c.op.run(f"fill {x - 9} {y - 6} {z - 9} {x + 9} {y + 6} {z + 9} minecraft:gold_block replace tidewright:helm", 0.5))
    expect(not left and "1 block" in r, f"she docks as blocks ({s}, {said}, {r})")
    return x, y, z


def submarine(c):
    """A copper hull with ballast tanks and a screw on a creative motor."""
    op = c.op
    x, z = 200, 0
    op.run(f"tp {NAME} {x}.5 1 {z}.5", 1.5)
    lo, hi = (x - 2, -6, z - 4), (x + 2, -2, z + 4)
    op.run(f"fill {lo[0]} {lo[1]} {lo[2]} {hi[0]} {hi[1]} {hi[2]} create:copper_casing hollow", 0.4)
    op.run(f"setblock {x} -5 {z - 2} tidewright:helm[facing=south]", 0.1)
    op.run(f"fill {x - 1} -4 {z - 4} {x + 1} -3 {z - 4} glass", 0.1)
    op.run(f"fill {x - 1} -5 {z} {x - 1} -5 {z + 3} tidewright:ballast_tank", 0.1)
    op.run(f"fill {x + 1} -5 {z} {x + 1} -5 {z + 3} tidewright:ballast_tank", 0.1)
    op.run(f"setblock {x} -4 {z + 4} tidewright:screw[facing=south]", 0.1)
    op.run(f"setblock {x} -4 {z + 3} create:shaft[axis=z]", 0.1)
    op.run(f"setblock {x} -4 {z + 2} create:creative_motor[facing=south]", 0.1)
    op.run(f"setblock {x} -2 {z} iron_trapdoor[half=top,open=false]", 0.1)
    op.run(f"setblock {x - 1} -4 {z + 3} tidewright:deep_lamp", 0.1)
    op.run(f"setblock {x + 1} -4 {z + 3} tidewright:sounder", 0.1)
    op.run(f"setblock {x + 1} -4 {z + 2} tidewright:bilge_pump", 0.1)
    op.run(f"tp {NAME} {x}.5 -5 {z - 0.5}", 1.0)
    c.on = (0, -1.5, -1)
    op.use_on(x, -5, z - 2)
    op.pump(1.0)
    d = json.dumps(dialog(op) or {})
    expect("Submarine-capable" in d and "1/1 screws" in d, f"she can dive, and her screw turns ({d[:700]})")
    op.boxes.clear()
    c.answer(0)
    s = c.ship()
    expect(s, f"she casts off ({s})")
    expect(c.block(x, -4, z, "water") and c.block(x, -6, z, "water"), "the sea closes where she lay")
    said = c.keys(SPRINT, 6)
    s = c.follow()
    expect(s and s[2] < -10, f"she dives ({s}, {said[-1:]})")
    c.rest(2)
    s = c.follow()
    said = c.keys(FORWARD, 6)
    f = c.follow()
    expect(f[3] < s[3] - 7, f"her screw drives her under water ({s} -> {f})")
    expect(abs(f[2] - s[2]) < 1, "and she keeps her depth")
    info = " ".join(op.run(f"data get entity {NAME} active_effects", 0.3))
    expect("water_breathing" in info and "night_vision" in info, f"her crew can breathe and see ({info[:200]})")
    wet = c.passed(f"as {NAME} at @s if block ~ ~1 ~ water")
    seen = op.world_block() if hasattr(op, "world_block") else None
    expect(wet, f"the world has water where the crew stands ({seen})")
    # The hatch lets the sea in, and shut again the pump clears it. It is out of reach of the wheel.
    c.stand_up()
    expect(c.use((0, 2, 0), (0, -1.5, 0.5)), "the hatch can be clicked on")
    c.rest(6)
    said = " ".join(op.run("vessel info", 0.4))
    m = re.search(r"Flooding: (\d+)%", said)
    expect(m and int(m.group(1)) > 30, f"an open hatch floods her ({said[-160:]})")
    c.use((0, 2, 0), (0, -1.5, 0.5))
    c.rest(12)
    said = " ".join(op.run("vessel info", 0.4))
    n = re.search(r"Flooding: (\d+)%", said)
    expect(m and (not n or int(n.group(1)) < int(m.group(1)) - 10), f"shut, the pump clears her ({said[-60:]})")
    # Away from the wheel its keys do nothing, so it is taken again.
    c.use((0, -1, -2), (0, -1.5, -1))
    c.keys(JUMP, 14)
    s = c.follow()
    expect(s and s[2] > -6, f"she comes up ({s})")
    x, y, z = dock(c, 0)
    expect(c.passed(f"as {NAME} at @s if block ~ ~1 ~ air"), "docked, she is dry inside")
    r = " ".join(op.run(f"fill {x - 9} {y - 6} {z - 9} {x + 9} {y + 6} {z + 9} minecraft:gold_block replace create:creative_motor", 0.5))
    expect("1 block" in r, f"her motor is back ({r})")


def steam(c):
    """A barge with a boiler, a steam engine and a coal fire: her screw runs on fuel at sea."""
    op = c.op
    x, z = 400, 0
    op.run(f"tp {NAME} {x + 7}.5 2 {z}.5", 1.5)
    op.run(f"fill {x} -1 {z - 3} {x + 14} 0 {z + 3} oak_planks", 0.3)
    op.run(f"fill {x + 1} 0 {z - 2} {x + 13} 0 {z + 2} air", 0.3)
    # Water comes in through the floor and is pumped into the boiler.
    op.run(f"fill {x + 3} -1 {z} {x + 3} 0 {z} create:fluid_pipe", 0.1)
    op.run(f"setblock {x + 3} 1 {z} create:mechanical_pump[facing=up]", 0.1)
    op.run(f"fill {x + 3} 2 {z} {x + 8} 2 {z} create:fluid_pipe", 0.1)
    op.run(f"setblock {x + 9} 0 {z} create:blaze_burner", 0.1)
    op.run(f"fill {x + 9} 1 {z} {x + 9} 4 {z} create:fluid_tank", 0.1)
    op.run(f"setblock {x + 10} 2 {z} create:steam_engine", 0.1)
    op.run(f"setblock {x + 12} 2 {z} create:shaft[axis=z]", 0.1)
    op.run(f"setblock {x + 4} 1 {z} create:cogwheel", 0.1)
    op.run(f"setblock {x + 5} 1 {z + 1} create:large_cogwheel", 0.1)
    op.run(f"setblock {x + 5} 0 {z + 1} create:creative_motor[facing=up]", 0.1)
    # Down to the screw, which has to be in the water.
    op.run(f"fill {x + 12} -1 {z + 1} {x + 12} 2 {z + 1} create:encased_chain_drive[axis=z]", 0.1)
    op.run(f"fill {x + 12} -1 {z + 2} {x + 12} -1 {z + 3} create:shaft[axis=z]", 0.1)
    op.run(f"setblock {x + 12} -1 {z + 4} tidewright:screw[facing=south]", 0.1)
    op.run(f"setblock {x + 7} 0 {z + 1} tidewright:helm[facing=south]", 0.1)
    op.run(f"setblock {x + 7} 0 {z + 3} barrel{{Items:[{{Slot:0b,id:\"minecraft:coal\",count:9}}]}}", 0.1)
    op.run(f"item replace entity {NAME} weapon.mainhand with coal 8", 0.2)
    op.run(f"tp {NAME} {x + 8}.5 0 {z + 1}.5", 0.8)
    for _ in range(2):
        op.use_on(x + 9, 0, z)
        op.pump(0.5)
    told = ""
    for _ in range(12):
        op.pump(1.5)
        told = " ".join(op.run(f"create info {x + 12} -1 {z + 3}", 0.3))
        if "16 RPM" in told or "32 RPM" in told or "64 RPM" in told:
            break
    expect("RPM" in told and " 0 RPM" not in told, f"steam turns the shaft ({told} / {' '.join(op.run(f'create info {x + 9} 1 {z}', 0.3))})")
    op.use_on(x + 7, 0, z + 1)
    op.pump(1.0)
    d = json.dumps(dialog(op) or {})
    expect("1/1 screws" in d and "Burner fuel" in d, f"the wheel knows about her engine and her fire ({d[:700]})")
    c.on = (0, 0, 1.5)
    c.answer(0)
    s = c.follow()
    expect(s, f"she casts off ({s})")
    if not s:
        return
    before = " ".join(op.run("vessel info", 0.4))
    c.keys(FORWARD, 8)
    f = c.follow()
    expect(f[3] < s[3] - 5, f"steam drives her ({s} -> {f})")
    expect("Burner fuel: " in before, f"her fire has fuel ({before[-140:]})")
    c.keys(BACK, 5)
    x, y, z = dock(c, 0)
    lit = [b for b in ("blaze_burner", "blaze_burner_kindled") if "1 block" in " ".join(op.run(f"fill {x - 9} {y - 6} {z - 9} {x + 9} {y + 6} {z + 9} minecraft:gold_block replace create:{b}", 0.5))]
    expect(lit == ["blaze_burner_kindled"], f"her burner is back and still burns ({lit})")


def cargo(c):
    """A raft with a belt, a depot and a basin: Create's machines come back with what they hold.
    With FLINT_RESTART (a command that starts the server again with the same world) she is also
    left at sea over a restart, with the bot aboard."""
    op = c.op
    x, z = 600, 0
    op.run(f"tp {NAME} {x}.5 2 {z}.5", 1.5)
    op.run(f"fill {x - 4} -1 {z - 4} {x + 4} -1 {z + 4} oak_planks", 0.2)
    op.run(f"setblock {x} 0 {z + 1} tidewright:helm[facing=south]", 0.1)
    op.run(f"setblock {x - 4} 0 {z - 2} create:creative_motor[facing=east]", 0.1)
    # Something at both ends, so that what lies on the belt stays on it.
    op.run(f"setblock {x - 3} 0 {z - 3} oak_planks", 0.1)
    op.run(f"setblock {x - 3} 0 {z + 3} oak_planks", 0.1)
    op.run(f"setblock {x + 2} 0 {z - 3} create:depot", 0.1)
    op.run(f"setblock {x + 3} 0 {z} barrel", 0.1)
    for i in (0, 4):
        op.run(f"setblock {x - 3} 0 {z - 2 + i} create:shaft[axis=x]", 0.1)
    op.run(f"clear {NAME}", 0.1)
    op.run(f"give {NAME} create:belt_connector", 0.3)
    op.run(f"tp {NAME} {x - 1}.5 0 {z}.5", 0.6)
    op.use_on(x - 3, 0, z - 2)
    op.pump(0.3)
    op.use_on(x - 3, 0, z + 2)
    op.pump(0.8)
    held = [k for k in ("belt", "belt_pulley") if c.passed(f"if block {x - 3} 0 {z} create:{k}")]
    expect(held, f"a belt lies on her deck ({held})")
    op.run(f"clear {NAME}", 0.1)
    op.run(f"give {NAME} diamond 5", 0.3)
    op.use_on(x + 2, 0, z - 3)
    op.pump(0.4)
    on = " ".join(op.run(f"create info {x + 2} 0 {z - 3}", 0.3))
    op.run(f'summon item {x - 3}.5 1.2 {z}.5 {{Item:{{id:"minecraft:diamond",count:3}}}}', 5.0)
    belt = " ".join(op.run(f"create info {x - 3} 0 {z}", 0.3))
    op.run(f"tp {NAME} {x}.5 0 {z + 2}.5", 0.5)
    op.use_on(x, 0, z + 1)
    op.pump(1.0)
    c.on = (0, 0.5, 2)
    c.answer(0)
    s = c.follow()
    expect(s, f"she casts off ({s}, depot: {on})")
    if os.environ.get("FLINT_RESTART"):
        op.pump(1.0)
        subprocess.run(os.environ["FLINT_RESTART"], shell=True, check=True)
        c.op = op = join(NAME, sys.argv[4])
        with_boxes(op)
        op.pump(3.0)
        s = c.ship()
        expect(s and s[0] > 80, f"she is still at sea after a restart ({s})")
        expect(s and math.dist(op.pos, s[1:4]) < 4, f"and who left aboard is aboard ({op.pos})")
    c.use((0, 1, 1), (0, 0.5, 2))
    x, y, z = dock(c, 0)
    now = " ".join(op.run(f"create info {x + 2} {y + 1} {z - 3}", 0.3))
    expect("iamond" in on and on == now, f"the depot still holds the diamonds ({now})")
    now = " ".join(op.run(f"create info {x - 3} {y + 1} {z}", 0.3))
    lies = " ".join(op.run("data get entity @e[type=item,tag=create_belt,limit=1]", 0.4))
    expect("16 RPM" in belt and belt == now and "count: 3" in lies, f"the belt runs again with what lay on it ({now}, {lies})")
    r = " ".join(op.run(f"kill @e[type=item,x={x - 9},y=-6,z={z - 9},dx=18,dy=12,dz=18]", 0.4))
    expect("2 entities" in r, f"nothing was dropped: only the two shown items are there ({r})")


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    parts = sys.argv[5:] or ["boat", "submarine", "steam", "cargo"]
    javabot.setup(host, port, out, {})
    op = join(NAME, out)
    with_boxes(op)
    for rule in ("advance_time", "spawn_mobs"):
        op.run(f"gamerule {rule} false", 0.1)
    op.run("difficulty peaceful")
    op.run(f"gamemode survival {NAME}", 0.3)
    c = Crew(op)
    for p in parts:
        print(f"== {p}", flush=True)
        globals()[p](c)
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
