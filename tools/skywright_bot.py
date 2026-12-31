#!/usr/bin/env python3
"""End-to-end test of the Skywright plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat creative world, with skywright.wasm in plugins/
and ops.json naming ShipOp at level 4:

    python3 tools/skywright_bot.py ops > <server folder>/ops.json
    python3 tools/skywright_bot.py <flint tools folder> <host> <port> <outdir>

The bot builds a small airship with /fill, casts off from the helm, climbs, drives, turns,
runs into a wall, docks, and checks that every block and the chest's contents came back.
"""

import json
import re
import sys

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
from plugin_bot import join, press  # noqa: E402
import javabot  # noqa: E402

RESULTS = []
FORWARD, BACK, LEFT, RIGHT, JUMP, SHIFT, SPRINT = 1, 2, 4, 8, 16, 32, 64
SB_INTERACT, SB_INPUT = 26, 43


# The game's number for a kind of entity.
SHULKER = 117


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join(NAME, out)

    def passed(test):
        return any("Test passed" in t for t in op.run("execute " + test, 0.3))

    def click(x, y, z):
        """Clicks a block on a side the bot can see, as the game does: Flint refuses others."""
        ex, ey, ez = op.pos[0], op.pos[1] + 1.62, op.pos[2]
        beyond = {1: ey - y - 1, 0: y - ey, 3: ez - z - 1, 2: z - ez, 5: ex - x - 1, 4: x - ex}
        op.use_on(x, y, z, max(beyond, key=beyond.get))

    def count(selector):
        r = " ".join(op.run(f"execute if entity {selector}", 0.4))
        m = re.search(r"[Cc]ount: (\d+)", r)
        return int(m.group(1)) if m else 0

    def ship():
        """Where the ship is and how it heads, from /ship list."""
        r = " ".join(op.run("ship list", 0.3))
        m = re.search(r"(\d+) blocks at (-?\d+) (-?\d+) (-?\d+), heading (\d+)", r)
        return tuple(int(v) for v in m.groups()) if m else None

    def keys(k, secs):
        """Hold keys for a while, ticking as the client does."""
        op.send(SB_INPUT, bytes([k]))
        op.pump(secs)
        op.send(SB_INPUT, b"\0")
        op.pump(0.1)

    def answer(button):
        d = dialog(op) or {}
        acts = [a.get("action", {}).get("payload", {}) for a in d.get("actions", [])]
        form = next((a["form"] for a in acts if "form" in a), None)
        if form is None:
            return d, []
        return d, press(op, {"form": form, "button": button}, 1.0)

    for rule in ("doDaylightCycle", "doMobSpawning"):
        op.run(f"gamerule {rule} false", 0.1)
    op.run("kill @e[type=!player]")
    # Survival, so that falls and walls would hurt if the plugin let them.
    op.run("difficulty peaceful")  # flat worlds have slimes
    op.run(f"gamemode survival {NAME}")
    op.run(f"effect give {NAME} instant_health 1 10")

    def health():
        m = re.search(r"([\d.]+)f", " ".join(op.run(f"data get entity {NAME} Health", 0.3)))
        return float(m.group(1)) if m else None

    op.run(f"tp {NAME} 0.5 ~ 5.5", 0.6)
    fy = int(round(op.pos[1]))
    g = fy - 1
    op.run(f"fill -12 {fy} -40 12 {fy + 25} 12 air", 0.3)
    op.run(f"fill -12 {fy} -12 12 {fy + 25} 12 air", 0.8)

    # The ship: a plank deck, an envelope 5 wide inside, helm, fire, engine and screws. The
    # helm's face looks south at the bot, so ahead is north.
    d, h = fy, fy + 1
    e_ = h + 8  # the highest layer inside the envelope
    op.run(f"fill -2 {d} -3 2 {d} 2 oak_planks")
    op.run(f"setblock 0 {h} 0 skywright:helm[facing=south]")
    op.run(f"setblock 1 {h} 0 skywright:bench")
    op.run(f"setblock 0 {h} -2 skywright:ember_box")
    op.run(f"setblock -2 {h} 1 skywright:clatter_engine[facing=south]")
    op.run(f"setblock -1 {d} 3 skywright:airscrew[facing=south]")
    op.run(f"setblock 1 {d} 3 skywright:airscrew[facing=south]")
    op.run(f'setblock 2 {h} -3 chest[facing=east]{{Items:[{{Slot:4b,id:"minecraft:diamond",count:7}}]}}')
    op.run(f"setblock -2 {h} 2 oak_fence")
    op.run(f"setblock -2 {h + 1} 2 torch")
    op.run(f"setblock 2 {h} 0 oak_door[half=lower,facing=east]")
    op.run(f"setblock 2 {h + 1} 0 oak_door[half=upper,facing=east]")
    op.run(f"setblock 1 {h} -3 red_bed[part=head,facing=east]")
    op.run(f"setblock 0 {h} -3 red_bed[part=foot,facing=east]")
    for x, z in ((-2, -3), (2, 2)):
        op.run(f"fill {x} {h} {z} {x} {h + 3} {z} oak_fence keep")
    e = h + 4
    op.run(f"fill -3 {e} -4 3 {e + 5} 2 skywright:sailcloth")
    op.run(f"fill -2 {e} -3 2 {e + 4} 1 air", 0.8)
    op.run(f"setblock -1 {e_} 0 iron_chain[axis=y]")
    op.run(f"setblock -1 {e_ - 1} 0 lantern[hanging=true]")

    # 1. Fuel, and the helm's report.
    op.run(f"give {NAME} coal 64", 0.4)
    op.run(f"tp {NAME} 0.5 {h} 1.5", 0.4)
    click(0, h, -2)
    op.pump(0.4)
    click(0, h, 0)
    op.pump(0.8)
    shown = dialog(op) or {}
    expect("Max lift" in json.dumps(shown) and "Too heavy" not in json.dumps(shown), f"the helm says the ship can fly ({json.dumps(shown)[:420]})")
    expect("cold" not in json.dumps(shown), "coal lit the ember box")
    expect("No propulsion" in json.dumps(shown), "it says the engine has no fuel")
    _, said = answer(1)
    expect(passed(f"if block 0 {h} 0 skywright:helm") and not ship(), "'Not yet' leaves her where she stands")
    click(-2, h, 1)
    op.pump(0.4)

    # 2. Casting off.
    before = {}
    for name, (x, y, z) in {"chest": (2, h, -3), "helm": (0, h, 0), "cloth": (3, e, 0), "torch": (-2, h + 1, 2)}.items():
        before[name] = passed(f"unless block {x} {y} {z} air")
    op.run("kill @e[type=item]")
    click(0, h, 0)
    op.pump(0.8)
    shown, said = answer(0)
    at = ship()
    expect(all(before.values()) and at is not None, f"she casts off ({at}, {said})")
    expect(passed(f"if block 0 {h} 0 air") and passed(f"if block 3 {e} 0 air") and passed(f"if block -2 {h + 1} 2 air"), "her blocks left the world")
    items = count("@e[type=item]")
    what = " ".join(op.run("data get entity @e[type=item,limit=1] Item", 0.3)) if items else ""
    expect(items == 0, f"nothing dropped ({items} items {what})")
    bodies, seats = count("@e[type=block_display,tag=!skywright]"), count("@e[type=block_display,tag=skywright]")
    expect(1 <= bodies <= 3 and 1 <= seats <= 10, f"her blocks are in {bodies} structures, and {seats} with a seat by themselves")
    models = "@e[type=item_display,tag=skywright]"
    expect(count(models) == 4, f"each airscrew is a housing and its blades ({count(models)} models)")
    rides = " ".join(op.run(f"data get entity {NAME} RootVehicle.Entity.id", 0.3))
    print("     vehicle:", rides[:160])

    def screws():
        """The models of the airscrews: how each is turned and where it is."""
        out = []
        for k in range(4):
            at = f"execute as {models[:-1]},sort=nearest,limit={k + 1}] run data get entity @s "
            turn = re.findall(r"\[([^\]]*)\]", " ".join(op.run(at + "transformation.left_rotation", 0.2)))
            pos = re.findall(r"\[([^\]]*)\]", " ".join(op.run(at + "Pos", 0.2)))
            out = list(zip(turn, [[float(v.strip(" d")) for v in p.split(",")] for p in pos]))
        return out

    # The engine has fuel, so the blades idle; the housings stand still. They were placed
    # facing south, with the blades in front.
    a, b = screws(), screws()
    body = [p[2] for (t, p), (u, _) in zip(a, b) if t == u]
    turning = [p[2] for (t, p), (u, _) in zip(a, b) if t != u]
    expect(len(body) == 2 and len(turning) == 2, f"the blades of both airscrews turn ({a} -> {b})")
    expect(body and turning and all(abs(t - body[0] - 10.5 / 16) < 0.01 for t in turning), f"in front of their housings ({body}, {turning})")

    # 3. Climbing, holding height, driving, turning.
    start = at
    keys(JUMP, 3.0)
    up = ship()
    expect(up and up[2] >= start[2] + 6, f"jump climbs ({start} -> {up})")
    op.pump(3.0)
    held = ship()
    expect(held and abs(held[2] - up[2]) <= 2, f"she holds her height ({up} -> {held})")
    expect(passed(f"if entity @a[name={NAME},y={held[2]},dy=3]"), "her pilot is up there with her")
    keys(FORWARD, 4.0)
    on = ship()
    expect(on and on[3] <= held[3] - 8 and abs(on[1] - held[1]) <= 1, f"forward drives her north ({held} -> {on})")
    op.pump(1.0)
    keys(RIGHT, 1.5)
    round_ = ship()
    expect(round_ and 10 <= round_[4] <= 200, f"right turns her clockwise ({on} -> {round_})")
    for _ in range(40):
        now = ship()
        off = (now[4] - 90 + 180) % 360 - 180
        if abs(off) < 12:
            break
        keys(LEFT if off > 0 else RIGHT, 0.2)
    op.pump(1.0)
    now = ship()
    expect(now and abs(now[4] - 90) < 40, f"she comes about to the east ({now})")

    # 4. A wall ahead stops her.
    n, x, y, z, head = now
    op.run(f"fill {x + 14} {y - 6} {z - 14} {x + 14} {y + 14} {z + 14} stone", 0.8)
    keys(FORWARD, 9.0)
    stopped = ship()
    expect(stopped and x + 2 <= stopped[1] < x + 14, f"a wall stops her ({now} -> {stopped})")
    op.run(f"fill {x + 14} {y - 6} {z - 14} {x + 14} {y + 14} {z + 14} air", 1.5)
    # What she found in her way before, or did not, is as it is now.
    keys(FORWARD, 6.0)
    op.pump(1.0)
    past = ship()
    expect(past and past[1] >= x + 18, f"she goes on once it is gone ({stopped} -> {past})")
    behind = past[1] - 12
    op.run(f"fill {behind} {y - 6} {z - 20} {behind} {y + 14} {z + 20} stone", 1.5)
    keys(BACK, 9.0)
    back = ship()
    expect(back and behind < back[1] <= past[1] - 2, f"a wall where she has just flown stops her too ({past} -> {back}, wall at {behind})")
    op.run(f"fill {behind} {y - 6} {z - 20} {behind} {y + 14} {z + 20} air", 0.8)

    # 5. Sinking to the ground and docking there, a quarter turn round.
    keys(SPRINT, 12.0)
    low = ship()
    expect(low and fy <= low[2] <= fy + 2, f"sprint sinks her to the ground ({low})")
    said = op.run("ship dock", 1.5)
    expect(any("Docked" in t for t in said) and not ship(), f"she docks ({said})")
    hp = health()
    expect(hp == 20.0, f"flying and docking did her pilot no harm ({hp})")
    left = count("@e[tag=skywright]") + count("@e[type=block_display]")
    expect(left == 0, f"no display is left behind ({left})")
    expect(count(models) == 0, "nor any airscrew's models")
    hx, hy, hz = low[1], None, low[3]
    spot = None
    for yy in range(fy - 1, fy + 4):
        for xx in range(hx - 2, hx + 3):
            for zz in range(hz - 2, hz + 3):
                if spot is None and passed(f"if block {xx} {yy} {zz} skywright:helm"):
                    spot = (xx, yy, zz)
    if expect(spot is not None, f"her helm is a block again ({spot})"):
        xx, yy, zz = spot
        q = round(low[4] / 90) % 4
        turn = lambda dx, dz: [(dx, dz), (-dz, dx), (-dx, -dz), (dz, -dx)][q]
        way = lambda f: ["north", "east", "south", "west"][(["north", "east", "south", "west"].index(f) + q) % 4]
        cx, cz = turn(2, -3)
        items = " ".join(op.run(f"data get block {xx + cx} {yy} {zz + cz} Items", 0.4))
        expect("diamond" in items and "7" in items, f"the chest kept its diamonds ({items})")
        expect(passed(f"if block {xx} {yy} {zz} skywright:helm[facing={way('south')}]"), "the helm turned with her")
        expect(passed(f"if block {xx + cx} {yy} {zz + cz} chest[facing={way('east')}]"), "so did the chest")
        tx, tz = turn(-2, 2)
        expect(passed(f"if block {xx + tx} {yy + 1} {zz + tz} torch"), "the torch stands on its fence")
        (ux, uz), (bx, bz), (lx, lz) = turn(2, 0), turn(1, -3), turn(-1, 0)
        expect(passed(f"if block {xx + ux} {yy} {zz + uz} oak_door[half=lower]") and passed(f"if block {xx + ux} {yy + 1} {zz + uz} oak_door[half=upper]"), "the door has both halves")
        expect(passed(f"if block {xx + bx} {yy} {zz + bz} red_bed[part=head,facing={way('east')}]"), "the bed is made")
        expect(passed(f"if block {xx + lx} {yy + 7} {zz + lz} lantern[hanging=true]"), "the lantern hangs from its chain")
        blocks = start[0]
        op.run(f"tp {NAME} {xx + .5} {yy + 1} {zz + .5}", 0.4)
        click(xx, yy, zz)
        op.pump(0.8)
        d = json.dumps(dialog(op) or {})
        expect(f"Blocks: {blocks}" in d, f"all {blocks} blocks are back ({d[:260]} {op.chat[-3:]} at {op.pos})")
        # 6. Off again; letting go of the helm leaves her hanging, and the helm can be taken again.
        op.events.clear()
        answer(0)
        keys(JUMP, 3.0)
        op.run(f"gamemode creative {NAME}")
        keys(SHIFT, 0.4)
        op.pump(2.0)
        a = ship()
        expect(a and a[2] > fy + 4, f"with nobody at the helm she keeps her height ({a})")
        # Whoever is on foot aboard stands on what Flint puts under them, in their game alone:
        # an unseen shulker for each solid block around them.
        shells = sum(e[0] == "add_entity" and e[2] == SHULKER for e in op.events)
        expect(shells > 8, f"the deck is solid around who walks on it ({shells})")
        op.run(f"tp {NAME} 60.5 {fy} 60.5", 0.8)
        op.pump(3.0)
        op.events.clear()
        op.pump(1.0)
        expect(not any(e[0] == "add_entity" and e[2] == SHULKER for e in op.events), "and only there")
    # 7. A ferry with nobody aboard: a bell casts her off, a weatherglass and a telegraph fly
    # her, and the lookout of the next harbour rings the bell there.
    op.run("kill @e[tag=skywright]")
    op.run(f"gamemode creative {NAME}")
    op.run(f"tp {NAME} 100.5 {fy} 103.5 180 0", 2.0)
    op.run(f"fill 98 {fy} 99 102 {fy} 101 oak_planks")
    op.run(f"setblock 100 {h} 100 skywright:helm[facing=south]")
    op.run(f"setblock 101 {h} 100 skywright:clatter_engine[facing=south]")
    op.run(f"setblock 99 {h} 100 skywright:telegraph")
    op.run(f"setblock 98 {h} 100 skywright:weatherglass")
    op.run(f"fill 98 {fy} 98 102 {fy} 98 skywright:buoystone")
    op.run(f"setblock 100 {fy} 102 skywright:airscrew[facing=south]")
    op.run(f"setblock 104 {fy} 103 skywright:harbour_bell")
    # The next harbour, 75 blocks north.
    op.run(f"setblock 100 {fy} 25 skywright:harbour_lookout")
    op.run(f"setblock 101 {fy} 25 skywright:harbour_bell")
    op.run(f"setblock 99 {fy} 25 redstone_lamp", 0.5)
    op.run(f"give {NAME} coal 64", 0.4)
    click(101, h, 100)
    op.pump(0.4)

    # Redstone sets a telegraph, and so does a hand.
    op.run(f"setblock 99 {h} 99 redstone_wire[power=9]", 0.1)
    op.run(f"setblock 99 {h} 99 air", 0.3)
    for n in range(8):
        if passed(f"if block 99 {h} 100 skywright:telegraph[order=full]"):
            break
        click(99, h, 100)
        op.pump(0.4)
    expect(n > 0 and passed(f"if block 99 {h} 100 skywright:telegraph[order=full]"), f"the telegraph goes round to full ahead by hand ({n} turns)")
    op.run(f"setblock 99 {h + 1} 100 redstone_block", 0.5)
    expect(passed(f"if block 99 {h} 100 skywright:telegraph[order=stop]"), "a full redstone signal stops engines")
    op.run(f"setblock 99 {h + 1} 100 air", 0.3)
    for _ in range(3):
        click(99, h, 100)
        op.pump(0.4)
    goal = fy + 12
    click(98, h, 100)
    op.pump(0.6)
    d_ = dialog(op) or {}
    expect("Weatherglass" in json.dumps(d_) and "Height" in json.dumps(d_), f"the weatherglass asks for a height ({json.dumps(d_)[:300]})")

    def choose(label):
        """Presses what says this in the open menu."""
        acts = (dialog(op) or {}).get("actions", [])
        hit = next((a["action"]["payload"] for a in acts if re.match(re.escape(label) + r"(?!\d)", str(a.get("label", "")))), None)
        expect(hit, f"the menu has {label} ({[a.get('label') for a in acts]})") if not hit else press(op, hit, 0.4)

    # (The slider's lowest is -60, where the ground of this world ends.)
    up = goal + 60
    for label in ["Hold a height", "Height", "Min"] + ["+10"] * (up // 10) + ["+1"] * (up % 10) + ["Back", "Set it"]:
        choose(label)

    def ferry():
        r = " ".join(op.run("ship list", 0.3))
        m = [tuple(int(v) for v in t) for t in re.findall(r"(\d+) blocks at (-?\d+) (-?\d+) (-?\d+), heading (\d+)", r)]
        return next((t for t in m if 80 < t[1] < 120), None)

    op.run(f"tp {NAME} 104.5 {fy} 105.5", 0.6)
    op.chat.clear()
    click(104, fy, 103)
    op.pump(1.0)
    said = list(op.chat)
    left = ferry()
    expect(left and any("casts off" in t for t in said), f"a harbour bell casts her off with nobody aboard ({left} {said})")
    expect(passed(f"if block 99 {fy} 25 redstone_lamp[lit=false]"), "the next harbour's lookout sees nothing yet")
    op.run(f"tp {NAME} 110.5 {fy} 60.5", 0.6)
    top = left[2] if left else 0
    for _ in range(60):
        at = ferry()
        if at is None:
            break
        top = max(top, at[2])
        op.pump(0.7)
    expect(abs(top - goal) <= 2, f"she climbs to her height and holds it ({top}, wanted {goal})")
    expect(ferry() is None and passed(f"if block 101 {fy} 25 skywright:harbour_bell"), f"she comes to the next harbour, whose lookout rings the bell that docks her ({at})")
    op.pump(0.8)
    expect(passed(f"if block 99 {fy} 25 redstone_lamp[lit=false]"), "and the lookout falls silent once she is docked")
    op.run(f"tp {NAME} 101.5 {fy} 27.5", 0.6)
    op.chat.clear()
    click(101, fy, 25)
    op.pump(1.0)
    said = list(op.chat)
    again = ferry()
    expect(again and any("casts off" in t for t in said), f"rung again she casts off from there ({again} {said})")
    op.pump(1.5)
    expect(ferry() is not None, "and the harbour she leaves does not call her back at once")

    # 8. A cart too heavy to fly drives on wheels: up steps, down again, not through a wall.
    op.run("kill @e[tag=skywright]")
    op.run(f"gamemode creative {NAME}")
    op.run(f"tp {NAME} 200.5 {fy} 203.5 180 0", 2.0)
    op.run(f"fill 190 {fy} 150 210 {fy + 6} 204 air")
    op.run(f"fill 199 {h} 198 201 {h} 202 oak_planks")
    for z in (198, 202):
        op.run(f"setblock 199 {fy} {z} skywright:road_wheel[facing=west]")
        op.run(f"setblock 201 {fy} {z} skywright:road_wheel[facing=east]")
    op.run(f"setblock 200 {h + 1} 200 skywright:helm[facing=south]")
    op.run(f"setblock 201 {h + 1} 200 skywright:clatter_engine[facing=south]")
    # Two steps up at z 190 and 186, down again at 180, and a wall at 160.
    op.run(f"fill 190 {fy} 180 210 {fy} 190 stone")
    op.run(f"fill 190 {h} 180 210 {h} 186 stone")
    op.run(f"fill 190 {fy} 160 210 {fy + 4} 160 stone_bricks", 0.5)
    op.run(f"give {NAME} coal 64", 0.4)
    click(201, h + 1, 200)
    op.pump(0.4)
    click(200, h + 1, 200)
    op.pump(1.0)
    d_, _ = answer(0)
    t = json.dumps(d_).replace("\\n", " ")  # wherever the lines break
    expect("Wheels: 4" in t and "will drive on Road Wheels" in t, f"the helm says what her wheels carry ({t[:300]})")
    op.pump(0.5)

    def cart():
        r = " ".join(op.run("ship list", 0.2))
        m = [tuple(int(v) for v in t) for t in re.findall(r"(\d+) blocks at (-?\d+) (-?\d+) (-?\d+), heading (\d+)", r)]
        return next((t for t in m if 180 < t[1] < 220), None)

    was = cart()
    expect(was and was[2] == h + 1 and was[3] == 200, f"she stands on her wheels ({was})")
    op.send(SB_INPUT, bytes([FORWARD]))
    path = []
    for _ in range(24):
        path.append(cart())
        op.pump(0.15)
    op.send(SB_INPUT, b"\0")
    op.pump(1.5)
    end = cart()
    top = max(p[2] for p in path if p)
    expect(top == h + 3, f"she climbs both steps ({path})")
    expect(end and end[2] == h + 1 and end[3] == 163, f"comes down again and stops at the wall ({end})")
    op.send(SB_INPUT, bytes([BACK]))
    op.pump(1.5)
    op.send(SB_INPUT, bytes([FORWARD | RIGHT]))
    op.pump(1.5)
    op.send(SB_INPUT, b"\0")
    op.pump(1.0)
    now = cart()
    expect(now and now[4] not in (0, 360) and now[2] == h + 1, f"she backs off and turns ({now})")
    said = op.run("ship dock", 1.0)
    expect(cart() is None and count("@e[tag=skywright]") == 0, f"and docks ({said})")
    wheels = sum(passed(f"if block {x} {fy} {z} skywright:road_wheel") for x in range(now[1] - 3, now[1] + 4) for z in range(now[3] - 3, now[3] + 4))
    expect(wheels == 4, f"her wheels stand on the ground ({wheels})")

    # 9. With the Create plugin loaded too, a shaft winds a mainspring.
    if "create" in " ".join(op.run("plugins", 0.4)).lower():
        op.run(f"tp {NAME} 40.5 {fy} 40.5", 1.0)
        op.run(f"setblock 42 {fy} 40 create:creative_motor[facing=east]")
        op.run(f"setblock 43 {fy} 40 create:shaft[axis=x]")
        op.run(f"setblock 44 {fy} 40 skywright:mainspring", 5.0)
        op.chat.clear()
        click(44, fy, 40)
        op.pump(0.5)
        r = " ".join(op.chat)
        m = re.search(r"wound §f(\d+)%", r)
        expect(m and int(m.group(1)) >= 0 and "wound" in r, f"the mainspring says how far it is wound ({r})")
        op.pump(12.0)
        op.chat.clear()
        click(44, fy, 40)
        op.pump(0.5)
        n = re.search(r"wound §f(\d+)%", " ".join(op.chat))
        expect(m and n and int(n.group(1)) > int(m.group(1)), f"Create's shaft winds it ({r} -> {' '.join(op.chat)})")
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
