#!/usr/bin/env python3
"""End-to-end test of the Pastimes plugin on a real Flint server, with two of Flint's own scripted
Java clients (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with pastimes.wasm in plugins/ and ops.json naming
SitOp at level 4:

    python3 tools/pastimes_bot.py ops > <server folder>/ops.json
    python3 tools/pastimes_bot.py <flint tools folder> <host> <port> <outdir>
"""

import hashlib
import json
import re
import struct
import sys
import uuid


def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:SitOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": "SitOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import rvi, vi  # noqa: E402
from plugin_bot import Bot, join  # noqa: E402

RESULTS = []
SEAT = "@e[type=text_display,tag=pastimes_seat]"
# What each bot was shown: {bot: {UUID: number}}.
ADDED = {}
ADD_ENTITY = 1


def watch(kind):
    """Have the bots remember which entities they are shown, from the moment they join."""
    before = kind.on_packet

    def on_packet(bot, pid, data):
        if pid == ADD_ENTITY and bot.state == "play" and len(data) > 40:
            eid, j = rvi(data, 0)
            ADDED.setdefault(bot, {})[bytes(data[j : j + 16])] = eid
        return before(bot, pid, data)

    kind.on_packet = on_packet


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    watch(Bot)
    op = join("SitOp", out)
    op.pump(2)  # (Other plugins hand out things of theirs first.)
    for line in ("gamerule spawn_mobs false", "difficulty peaceful", "gamemode survival", "clear", "tp SitOp 0.5 ~ 0.5 0 0"):
        op.run(line, 0.3)
    fy = int(round(op.pos[1]))
    op.run(f"fill -10 {fy} -10 14 {fy + 6} 16 air", 0.6)

    def ok(test):
        return "passed" in "".join(op.run(f"execute {test}", 0.3)).lower()

    def number(path, who="SitOp"):
        r = " ".join(op.run(f"data get entity {who} {path}", 0.3))
        return [float(v) for v in re.findall(r"-?\d+\.?\d*(?:E-?\d+)?(?=[dfbs\],]|$)", r.split("data:")[-1])]

    def put(x, y, z, block):
        op.run(f"setblock {x} {fy + y} {z} {block}", 0.1)

    def stand(x, z, yaw=0, pitch=0):
        op.run(f"tp SitOp {x} {fy} {z} {yaw} {pitch}", 0.4)
        op.rot = [yaw, pitch]
        op.look(yaw, pitch)
        op.move(x, fy, z)
        op.pump(0.2)

    def click(x, y, z, face=1, wait=0.5):
        op.use_on(x, fy + y, z, face)
        op.pump(wait)

    def sits(who="SitOp"):
        return ok(f"as {who} on vehicle if entity @s[tag=pastimes_seat]")

    def keys(bits, secs=0.4):
        op.send(43, bytes([bits]))
        op.pump(secs)
        op.send(43, b"\0")
        op.pump(0.5)

    # ----- a chair -----
    put(0, 0, 4, "oak_stairs[facing=south]")
    stand(0.5, 2.5)
    click(0, 0, 4)
    expect(sits(), "a click on a chair sits one down")
    pos, turn = number("Pos"), number("Rotation")
    expect(pos and abs(pos[1] - (fy + 0.5 - 0.6)) < 0.05 and abs(pos[2] - 4.3) < 0.05, f"on its seat ({pos}, ground at {fy})")
    expect(turn and abs(abs(turn[0]) - 180) < 1, f"looking away from its back ({turn})")
    click(0, 0, 4)
    expect(sits() and ok(f"if entity {SEAT}"), "another click changes nothing")
    keys(0x20)
    pos = number("Pos")
    expect(not sits() and pos and abs(pos[2] - 2.5) < 0.1 and abs(pos[1] - fy) < 0.1, f"sneaking gets them up, where they stood ({pos})")
    expect(not ok(f"if entity {SEAT}"), "and no seat is left behind")
    click(0, 0, 4)
    op.pump(0.5)
    keys(0x10)
    pos = number("Pos")
    expect(not sits() and pos and abs(pos[2] - 2.5) < 0.1, f"jumping does too ({pos})")

    # ----- what is none -----
    put(0, 1, 5, "oak_stairs[facing=south]"); put(0, 0, 5, "stone")
    click(0, 0, 4)
    expect(not sits(), "a staircase is no chair")
    put(0, 1, 5, "air"); put(0, 0, 5, "air")
    op.run("item replace entity SitOp hotbar.0 with dirt", 0.4)
    click(0, 0, 4, 2)
    expect(not sits() and ok(f"if block 0 {fy} 3 dirt"), "with a block in hand it is placed")
    op.run("clear", 0.3)
    put(0, 0, 3, "air")
    op.run("sit off", 0.4)
    click(0, 0, 4)
    expect(not sits(), "/sit off stops clicks")
    op.run("sit on", 0.4)

    op.run("item replace entity SitOp hotbar.0 with iron_sword", 0.4)
    click(0, 0, 4)
    expect(sits(), "a sword in hand is no hindrance")
    op.run("clear", 0.3)
    keys(0x20)

    # ----- when the chair goes, and when somebody is taken away -----
    click(0, 0, 4)
    put(0, 0, 4, "air")
    op.pump(1.5)
    expect(not sits() and not ok(f"if entity {SEAT}"), "without the chair they stand")
    put(0, 0, 4, "oak_stairs[facing=south]")
    stand(0.5, 2.5)
    click(0, 0, 4)
    op.run(f"tp SitOp -8.5 {fy} -8.5", 1.0)
    pos = number("Pos")
    expect(not sits() and pos and abs(pos[0] + 8.5) < 0.2 and not ok(f"if entity {SEAT}"), f"a teleport takes them out of it ({pos})")

    # ----- a log at a fire -----
    put(6, 0, 6, "campfire[lit=true]")
    put(8, 0, 6, "stripped_spruce_log[axis=z]")
    stand(9.8, 6.5, 90)
    op.run("gamerule natural_health_regeneration false", 0.3)
    op.run("effect give SitOp instant_damage 1 0", 0.6)
    hurt = number("Health")
    click(8, 0, 6)
    pos, turn = number("Pos"), number("Rotation")
    expect(sits() and pos and abs(pos[1] - fy - 0.4) < 0.05 and turn and abs(turn[0] - 90) < 1, f"on a log they look at the fire, not at where they stood ({pos}, {turn})")
    op.pump(9)
    warm = number("Health")
    expect(hurt and warm and hurt[0] + 1 <= warm[0] <= hurt[0] + 4, f"the fire heals slowly ({hurt} to {warm})")
    put(6, 0, 6, "campfire[lit=false]")
    op.pump(1.2)
    before = number("Health")
    op.pump(5)
    expect(before == number("Health"), "one that is out does not")
    keys(0x20)
    put(6, 0, 6, "campfire[lit=true]")
    stand(6.5, 4.2)
    op.run("item replace entity SitOp hotbar.0 with stick", 0.4)
    op.sounds.clear()
    click(6, 0, 6)
    expect(any("campfire" in n for n, *_ in op.sounds), f"a stick stirs it ({[n for n, *_ in op.sounds]})")
    op.run("clear", 0.3)

    # ----- the ground -----
    stand(-3.5, 2.5, 40, 80)
    op.sneak(True)
    op.pump(0.3)
    click(-4, -1, 2)
    expect(not sits(), "sneaking and clicking the ground at one's feet waits")
    op.sneak(False)
    op.pump(0.6)
    pos = number("Pos")
    expect(sits() and pos and abs(pos[1] - fy + 0.6) < 0.05, f"until sneak is let go ({pos})")
    op.run("sit", 0.8)
    pos = number("Pos")
    expect(not sits() and pos and abs(pos[1] - fy) < 0.05, f"/sit gets up again ({pos})")

    # Again, after clicks on blocks of no use: the server leaves those out while nobody sneaks.
    stand(-3.5, 2.5, 40, 80)
    click(-4, -1, 2)
    click(-4, -1, 2)
    expect(not sits(), "without sneaking a click on the ground does nothing")
    op.sneak(True)
    op.pump(0.3)
    click(-4, -1, 2)
    op.sneak(False)
    op.pump(0.6)
    expect(sits(), "a second time on the ground")
    op.run("sit", 0.8)

    # ----- doors -----
    for x, hinge in ((2, "right"), (3, "left")):
        for y, half in ((0, "lower"), (1, "upper")):
            put(x, y, 10, f"oak_door[facing=south,half={half},hinge={hinge}]")
    both = lambda is_open: all(ok(f"if block {x} {fy + y} 10 oak_door[open={is_open}]") for x in (2, 3) for y in (0, 1))
    stand(3, 8.5)
    expect(both("false"), "a double door is shut")
    click(2, 0, 10, 2, 0.8)
    expect(both("true"), "both halves open with one click")
    click(3, 1, 10, 2, 0.8)
    expect(both("false"), "and shut with one on the other")
    op.sounds.clear()
    op.dig_seq += 1
    op.send(41, vi(0) + javabot.pos_long(2, fy, 10) + bytes([2]) + vi(op.dig_seq))
    op.pump(0.8)
    knocks = [n for n, *_ in op.sounds if n == "minecraft:block.wood.hit"]
    expect(len(knocks) == 3, f"hitting it knocks three times ({[n for n, *_ in op.sounds]})")
    op.send(41, vi(1) + javabot.pos_long(2, fy, 10) + bytes([2]) + vi(op.dig_seq))

    # ----- crops and books -----
    op.run(f"fill 6 {fy - 1} 11 6 {fy - 1} 12 farmland[moisture=7]", 0.2)
    put(6, 0, 12, "wheat[age=7]"); put(6, 0, 11, "wheat[age=3]")
    stand(6.5, 9.5)
    click(6, 0, 12, 1, 1.0)
    expect(ok(f"if block 6 {fy} 12 wheat[age=0]"), "ripe wheat is harvested and planted again")
    got = "".join(op.run('data get entity @e[type=item,limit=1,nbt={Item:{id:"minecraft:wheat"}}]', 0.3)) + "".join(op.run("data get entity SitOp Inventory", 0.3))
    expect("minecraft:wheat" in got, "and lies there")
    click(6, 0, 11)
    expect(ok(f"if block 6 {fy} 11 wheat[age=3]"), "what is not ripe is left alone")
    # The game sends the same click for the other hand as well, when the crop is already gone.
    put(6, 0, 12, "wheat[age=7]")
    op.run("clear", 0.3)
    op.run("item replace entity SitOp weapon.offhand with dirt", 0.4)
    op.use_on(6, fy, 12, 1)
    op.dig_seq += 1
    op.send(66, vi(1) + javabot.pos_long(6, fy, 12) + vi(1) + struct.pack(">fff", 0.5, 1.0, 0.5) + b"\0\0" + vi(op.dig_seq))
    op.pump(1.0)
    expect(ok(f"if block 6 {fy} 12 wheat[age=0]") and ok(f"if block 6 {fy + 1} 12 air"), "the other hand puts nothing down with the same click")
    op.run("clear", 0.3)
    put(9, 0, 11, "bookshelf")
    op.run("clear", 0.3)
    stand(9.5, 9.5)
    op.sounds.clear()
    click(9, 0, 11, 2)
    expect(any("page_turn" in n for n, *_ in op.sounds), "a page of a book is turned")

    # ----- an animal -----
    op.run("kill @e[type=item]", 0.2)
    op.run(f"summon wolf 9.5 {fy} 8 {{NoAI:1b,Owner:{owner()}}}", 0.5)
    eid = shown(op, op, "@e[type=wolf,limit=1]")
    op.sneak(True)
    op.pump(0.2)
    op.sounds.clear()
    if eid:
        op.send(26, vi(eid) + vi(0) + b"\0" + b"\1")
    op.pump(0.6)
    sat = "".join(op.run("data get entity @e[type=wolf,limit=1] Sitting", 0.3))
    expect(any("wolf" in n for n, *_ in op.sounds) and "1b" not in sat, f"a wolf is petted, and not told to sit ({[n for n, *_ in op.sounds]}, {sat})")
    op.sneak(False)
    op.run("kill @e[type=wolf]", 0.2)

    # ----- two players -----
    pal = join("SitPal", out)
    op.run(f"tp SitPal 9.5 {fy} 7.5", 0.5)
    stand(9.5, 9.5, 180)
    pal.pump(1)
    op.run("clear @a", 0.3)
    pal.pump(0.5)
    ids = [shown(op, op, "SitPal"), shown(pal, op, "SitOp")]
    pal.sounds.clear()
    for who, eid in zip((op, pal), ids):
        who.send(26, vi(eid or 0) + vi(0) + b"\0" + b"\0")
        who.pump(0.4)
    pal.pump(0.4)
    expect(any("attack.strong" in n for n, *_ in pal.sounds), f"two clicks are a high five ({ids}, {[n for n, *_ in pal.sounds]})")
    stand(0.5, 2.5)
    click(0, 0, 4)
    op.run(f"tp SitPal 0.5 {fy} 2.5", 0.4)
    pal.use_on(0, fy, 4)
    pal.pump(0.5)
    expect(sits() and not sits("SitPal"), "nobody sits on somebody's lap")

    # ----- leaving -----
    keys(0x20)
    pal.use_on(0, fy, 4)
    pal.pump(0.5)
    expect(sits("SitPal"), f"then the chair is free ({number('Pos', 'SitPal')}, {''.join(op.run('data get entity SitPal Inventory', 0.3))})")
    pal.sock.close()
    type(pal).online.remove(pal)
    op.pump(1.5)
    expect(not ok(f"if entity {SEAT}"), "who leaves takes the seat along")
    pal = join("SitPal", out)
    pal.pump(1)
    pos = number("Pos", "SitPal")
    expect(pos and abs(pos[1] - fy) < 0.1 and abs(pos[2] - 2.5) < 0.2, f"and comes back standing where they stood ({pos})")
    click(0, 0, 4)
    said = op.run("plugins off pastimes", 1.5)
    for _ in range(40):  # (With all plugins it takes some seconds.)
        if any("Stopped" in c for c in said):
            break
        said = op.run("plugins", 1.0) + op.chat
    pos = number("Pos")
    expect(not ok(f"if entity {SEAT}") and pos and abs(pos[1] - fy) < 0.1, f"without the plugin nobody is left sitting ({pos})")
    op.run("plugins on pastimes", 1.0)

    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


def owner():
    b = uuid.UUID(op_id()).bytes
    return "[I;" + ",".join(str(int.from_bytes(b[i : i + 4], "big", signed=True)) for i in range(0, 16, 4)) + "]"


def shown(bot, op, who):
    """The number of an entity among those a bot is shown, by its UUID."""
    r = " ".join(op.run(f"data get entity {who} UUID", 0.3))
    ints = [int(v) for v in re.findall(r"-?\d+", r.split("I;")[-1])][:4]
    return ADDED[bot].get(b"".join(v.to_bytes(4, "big", signed=True) for v in ints))


if __name__ == "__main__":
    main()
