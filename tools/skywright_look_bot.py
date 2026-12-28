#!/usr/bin/env python3
"""Flies the ship of Skywright's look test (plugins/skywright/testbench/airship.toml) with Flint's own
scripted Java client: she casts off, climbs, drives, docks, and stopping the test takes her away, docked
or in the air. A flat creative server in offline mode with skywright.wasm and testbench.wasm:

    python3 tools/skywright_bot.py ops > <server folder>/ops.json
    python3 tools/skywright_look_bot.py <flint tools folder> <host> <port> <outdir>
"""

import json
import os
import re
import sys

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from panel_words import dialog  # noqa: E402
from plugin_bot import join, press  # noqa: E402

FORWARD, RIGHT, JUMP, SHIFT, SPRINT = 1, 8, 16, 32, 64
RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    os.makedirs(sys.argv[4], exist_ok=True)
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    op = join("ShipOp", sys.argv[4])

    def ship():
        m = re.search(r"(\d+) blocks at (-?\d+) (-?\d+) (-?\d+), heading (\d+)", " ".join(op.run("ship list", 0.3)))
        return tuple(int(v) for v in m.groups()) if m else None

    def keys(k, secs):
        op.send(43, bytes([k]))
        op.pump(secs)
        op.send(43, b"\0")
        op.pump(0.1)

    def cast_off():
        op.run(f"tp ShipOp 12.5 {fy + 1} 0.5", 0.6)
        op.use_on(13, fy + 1, 0, 4)
        op.pump(0.8)
        d = dialog(op) or {}
        form = next((a["action"]["payload"]["form"] for a in d.get("actions", []) if "form" in a.get("action", {}).get("payload", {})), None)
        if form is not None:
            press(op, {"form": form, "button": 0}, 1.0)
        return json.dumps(d)[:400]

    def left():
        """What stands in the place of the test, and what of a ship is still shown."""
        r = " ".join(list(op.run(f"execute if blocks 3 {fy} -5 19 {fy + 12} 5 3 {fy + 100} -5 masked", 0.4)) + op.run("execute if entity @e[tag=skywright]", 0.4))
        return re.findall(r"Count: ?(\d+)", r) + re.findall(r"Test (?:failed|passed)", r)

    op.run("gamerule spawn_mobs false", 0.2)
    op.run("tp ShipOp 0.5 ~ 0.5", 0.6)
    fy = int(round(op.pos[1]))
    said = op.run("tests run skywright:airship", 1.5)
    expect(any("is started" in s for s in said) and "Most lift" in " ".join(said) and "§c" not in " ".join(said), f"the ship is built and ready ({said})")
    said = cast_off()
    at = ship()
    expect(at is not None, f"she casts off ({at}, {said})")
    keys(JUMP, 4.0)
    up = ship()
    expect(up and up[2] >= at[2] + 6, f"jump climbs ({at} -> {up})")
    keys(FORWARD, 4.0)
    on = ship()
    expect(on and on[1] >= up[1] + 8, f"forward drives her the way she was built ({up} -> {on})")
    keys(RIGHT, 1.5)
    turned = ship()
    expect(turned and turned[4] != on[4], f"right turns her ({on} -> {turned})")
    keys(SPRINT, 14.0)
    said = op.run("ship dock", 1.5)
    expect(any("Docked" in s for s in said) and ship() is None, f"she lands and docks ({said})")
    x, y, z = (int(v // 1) for v in op.pos)
    op.run("tests stop", 1.5)
    r = " ".join(op.run(f"execute if blocks {x - 12} {fy} {z - 12} {x + 12} {fy + 12} {z + 12} {x - 12} {fy + 100} {z - 12} masked", 0.4))
    expect("Count: 0" in r and "0" in left()[:1], f"stopping the test takes the docked ship away ({r}, {left()})")
    op.run("tp ShipOp 0.5 ~ 0.5", 0.6)
    op.run(f"tp ShipOp 0.5 {fy} 0.5", 0.6)
    op.run("tests run skywright:airship", 1.5)
    cast_off()
    keys(JUMP, 3.0)
    up = ship()
    said = op.run("tests run skywright:airship", 0.1)
    op.pump(1.5)
    op.run("tests stop", 1.5)
    expect(up and ship() is None and not any(int(n) for n in left() if n.isdigit()), f"and one in the air, also after the test was started twice ({up}, {left()})")
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
