#!/usr/bin/env python3
"""Leaves Create's machines while they move, and comes back to them: the server puts their
moving structures away when no player is near, and gives them new numbers when one returns.

The server is set up as tools/create_bot.py says, on a flat world:

    FLINT_RESTART=<command that restarts the server> \\
        python3 tools/create_away_bot.py <flint tools folder> <host> <port> <outdir>

Without FLINT_RESTART the part with the restart is left out.
"""

import os
import re
import subprocess
import sys

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
X, Z = 1000, 0


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("CreateOp", out)

    def run(line, secs=0.15):
        return list(op.run(line, secs))

    def block(x, y, z, what):
        return any("Test passed" in r for r in run(f"execute if block {x} {y} {z} {what}", 0.3))

    def go(x, secs):
        run(f"tp CreateOp {x} {g + 8} {Z - 6}", 0.5)
        op.pump(secs)

    def turns(x, y, z):
        """How the structures round about a place are turned."""
        r = run(f"execute positioned {x} {y} {z} as @e[type=block_display,distance=..3] run data get entity @s flint:structure.turn", 0.4)
        return sorted(re.findall(r"\[[^\]]*d\]", " ".join(r)))

    def turning(x, y, z):
        a = turns(x, y, z)
        op.pump(1.5)
        b = turns(x, y, z)
        return len(a), a != b

    def either(x, y, z, a, b, moves):
        """Turns a shaft from the side that makes the machine move."""
        for (p, f), (q, _) in ((a, b), (b, a)):
            run(f"setblock {q[0]} {q[1]} {q[2]} air")
            run(f"setblock {p[0]} {p[1]} {p[2]} create:creative_motor[facing={f}]", 1.5)
            if moves():
                return True
        return False

    for line in ("gamemode creative", "gamerule spawn_mobs false", "difficulty peaceful", "gamerule advance_time true", f"tp CreateOp {X} ~ {Z - 6}"):
        run(line, 0.5)
    op.pump(3)
    y = int(round(op.pos[1]))
    g = y - 1
    run("gamemode spectator")
    go(X, 1)

    # A bearing, a clock, a piston, a pulley and a cart with a load.
    run(f"setblock {X} {y + 1} {Z} create:mechanical_bearing[facing=up]")
    run(f"setblock {X} {y + 2} {Z} slime_block")
    run(f"setblock {X + 1} {y + 2} {Z} stone")
    run(f"setblock {X} {y} {Z} create:creative_motor[facing=up]", 1)

    cx, cy = X + 8, y + 3
    run(f"setblock {cx} {cy} {Z} create:clockwork_bearing[facing=south]")
    run(f"setblock {cx} {cy} {Z + 1} slime_block")
    run(f"setblock {cx} {cy + 1} {Z + 1} stone")
    run(f"setblock {cx} {cy} {Z + 2} honey_block")
    run(f"setblock {cx} {cy + 1} {Z + 2} stone")
    run(f"setblock {cx} {cy} {Z - 1} create:creative_motor[facing=south]", 1)

    px = X + 16
    run(f"fill {px - 30} {y} {Z + 8} {px - 1} {y} {Z + 8} create:piston_extension_pole[facing=east]")
    run(f"setblock {px} {y} {Z + 8} create:mechanical_piston[facing=east]")
    run(f"setblock {px + 1} {y} {Z + 8} gold_block")
    lx, ly = X + 16, y + 40
    run(f"setblock {lx} {ly} {Z} create:rope_pulley[facing=east]")
    run(f"setblock {lx} {ly - 2} {Z} gold_block")

    rx, rz = X, Z + 16
    run(f"setblock {rx} {g} {rz} create:cart_assembler")
    run(f"setblock {rx + 10} {g} {rz} create:cart_assembler")
    run(f"setblock {rx} {g} {rz + 1} redstone_block")
    run(f"fill {rx - 1} {y} {rz} {rx + 14} {y} {rz} rail[shape=east_west]")
    run(f"setblock {rx + 5} {y} {rz} stone")
    run(f"setblock {rx} {y + 1} {rz} gold_block", 0.5)
    run(f"summon minecart {rx}.5 {y} {rz}.5 {{Motion:[0.4d,0d,0d]}}", 2)

    n = turning(X, y + 2, Z), turning(cx, cy, Z + 1)
    expect(n[0] == (1, True) and n[1] == (2, True), f"the bearing and the clock turn {n}")
    expect(block(rx, y + 1, rz, "air") and len(turns(rx + 4, y + 1, rz)) == 1, "the cart carries its load")
    piston = either(px, y, Z + 8, ((px, y, Z + 7), "south"), ((px, y, Z + 9), "north"), lambda: block(px + 1, y, Z + 8, "air") or not block(px + 1, y, Z + 8, "gold_block"))
    pulley = either(lx, ly, Z, ((lx - 1, ly, Z), "east"), ((lx + 1, ly, Z), "west"), lambda: block(lx, ly - 2, Z, "air") or not block(lx, ly - 2, Z, "gold_block"))
    expect(piston and pulley, f"the piston and the pulley move ({piston}, {pulley})")

    go(X + 5000, 8)
    go(X, 4)
    n = turning(X, y + 2, Z), turning(cx, cy, Z + 1)
    expect(n[0] == (1, True) and n[1] == (2, True), f"back again, the bearing and the clock still turn {n}")
    run(f"setblock {rx + 5} {y} {rz} rail[shape=east_west]", 0.3)
    run(f"data merge entity @e[type=minecart,limit=1,sort=nearest] {{Motion:[0.4d,0d,0d]}}", 0.3)
    down = False
    for _ in range(12):
        op.pump(1)
        down = down or block(rx + 10, y + 1, rz, "gold_block")
    expect(down, "the cart still carries its load, and puts it down at the next assembler")

    there = ()
    for _ in range(50):
        there = block(px + 31, y, Z + 8, "gold_block"), block(lx, y, Z, "gold_block")
        if all(there):
            break
        op.pump(1.5)
    expect(there[0], "the piston gets its block to the end of its way")
    expect(there[1], "the pulley gets its block to the ground")

    restart = os.environ.get("FLINT_RESTART")
    if restart:
        go(X + 5000, 8)
        subprocess.run(restart, shell=True, check=True)
        op = join("CreateOp", out)
        op.pump(8)
        go(X, 6)
        n = turning(X, y + 2, Z), turning(cx, cy, Z + 1)
        expect(n[0] == (1, True) and n[1] == (2, True), f"after a restart with nobody near, the bearing and the clock turn once somebody comes {n}")

    # (Bearing one, clock two.)
    left = run(f"execute positioned {X + 8} {y} {Z + 8} as @e[type=block_display,distance=..60] run data get entity @s flint:structure.turn", 0.5)
    expect(sum("following entity data" in r for r in left) == 3, f"no structure is left hanging about ({len(left)})")
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
