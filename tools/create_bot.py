#!/usr/bin/env python3
"""End-to-end test of the Create plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat creative world, with create.wasm in plugins/
and ops.json naming CreateOp at level 4:

    python3 tools/create_bot.py ops > <server folder>/ops.json
    python3 tools/create_bot.py <flint tools folder> <host> <port> <outdir>

Parts are put in the world with /setblock, which the plugin notices like any block it did
not place itself; then the bot reads speeds and stress with /create info x y z and checks
what the machines did with /execute.
"""

import json
import struct
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:CreateOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "CreateOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def info(op, x, y, z):
    r = op.run(f"create info {x} {y} {z}", 0.4)
    return " ".join(r)


def passed(op, test, secs=0.4):
    r = op.run("execute " + test, secs)
    return any("Test passed" in x for x in r)


def item_with(plugin_item=None, vanilla=None):
    if plugin_item:
        return 'type=item,nbt={Item:{components:{"minecraft:custom_data":{"flint:item":"%s"}}}}' % plugin_item
    return 'type=item,nbt={Item:{id:"%s"}}' % vanilla


def seen_sides(op):
    """Flint (since API 0.9x) turns away a Java player's click on a side of a whole block
    that none of their eyes (feet + 1.62, 1.27, 0.4) is in front of, as the game itself never
    sends one. Such a click is named in the output, to tell a lost click from a fault."""
    use_on = op.use_on

    def hidden(x, y, z, face):
        axis, up = (1, 1, 2, 2, 0, 0)[face % 6], face % 2 == 1
        at = (x, y, z)
        plane = at[axis] + (1 if up else 0)
        for h in (1.62, 1.27, 0.4):
            e = (op.pos[0], op.pos[1] + h, op.pos[2])
            off = plane - e[axis] if up else e[axis] - plane
            inside = all(at[a] - 0.3 <= e[a] <= at[a] + 1.3 for a in range(3))
            if not (off > 0.15 and not inside):
                return False
        return True

    def seen_use_on(x, y, z, face=1):
        if hidden(x, y, z, face):
            print(f"  (side {face} of {x} {y} {z} can't be seen from {op.pos[0]:.1f} {op.pos[1]:.1f} {op.pos[2]:.1f}; a whole block's is refused)")
        use_on(x, y, z, face)

    op.use_on = seen_use_on


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("CreateOp", out)
    seen_sides(op)
    # Monsters (slimes on a flat world) would kill the bot, and a dead bot's clicks are lost.
    op.run("gamerule advance_time false")
    op.run("gamerule spawn_mobs false")
    op.run("difficulty peaceful")
    op.run("kill @e[type=!player]")
    op.run("tp CreateOp 0.5 ~ -10.5", 0.6)
    fy = int(round(op.pos[1]))  # feet level; the ground is fy - 1
    g = fy - 1
    # A clean, loaded strip to build in.
    op.run(f"fill -2 {fy} -2 60 {fy + 8} 40 air", 1.0)
    op.run(f"fill -2 {g} -2 60 {g} 40 stone", 1.0)

    r = op.run("create")
    expect(any("kinetic part" in x or "Look at" in x or "not a kinetic" in x for x in r), f"/create answers ({r})")

    # 1. A creative motor (16 RPM) turns a line of shafts; a speedometer reads it.
    z = 0
    op.run(f"setblock 0 {fy} {z} create:creative_motor[facing=east]")
    for x in range(1, 4):
        op.run(f"setblock {x} {fy} {z} create:shaft[axis=x]")
    op.run(f"setblock 4 {fy} {z} create:speedometer[axis=x]", 0.6)
    t = info(op, 3, fy, z)
    expect("16 RPM" in t, f"a motor turns a line of shafts at 16 RPM ({t})")
    t = info(op, 4, fy, z)
    expect("16 RPM" in t, f"the speedometer turns with them ({t})")

    # 2. Cogwheels: a large cog next to a small one on the same axis gears down.
    z = 4
    op.run(f"setblock 0 {fy} {z} create:creative_motor[facing=up]")
    op.run(f"setblock 0 {fy + 1} {z} create:cogwheel")
    op.run(f"setblock 1 {fy + 1} {z} create:cogwheel")
    op.run(f"setblock 2 {fy + 1} {z + 1} create:large_cogwheel", 0.6)
    t1, t2 = info(op, 1, fy + 1, z), info(op, 2, fy + 1, z + 1)
    expect("16 RPM" in t1 and "8 RPM" in t2, f"cogs mesh, and a large cog turns at half speed ({t1} / {t2})")

    # 3. A clutch powered by a block of redstone stops what is behind it.
    z = 8
    op.run(f"setblock 0 {fy} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 1 {fy} {z} create:clutch[axis=x]")
    op.run(f"setblock 2 {fy} {z} create:shaft[axis=x]", 0.6)
    expect("16 RPM" in info(op, 2, fy, z), "an unpowered clutch passes rotation on")
    op.run(f"setblock 1 {fy + 1} {z} redstone_block", 1.0)
    t = info(op, 2, fy, z)
    expect("0 RPM" in t, f"a powered clutch stops it ({t})")
    op.run(f"setblock 1 {fy + 1} {z} air", 1.0)
    expect("16 RPM" in info(op, 2, fy, z), "it turns again once the power goes")
    # Power through a solid block: a redstone torch under stone beside the clutch.
    op.run(f"setblock 1 {fy} {z - 1} stone")
    op.run(f"setblock 1 {g} {z - 1} redstone_torch", 1.0)
    t = info(op, 2, fy, z)
    expect("0 RPM" in t, f"a torch powering the stone beside it stops it too ({t})")

    # 3b. Encased chain drives in a row turn together; an adjustable chain gearshift at the
    # end turns at half speed with a full redstone signal.
    z = 42
    op.run(f"setblock 0 {fy} {z} create:creative_motor[facing=up]")
    op.run(f"setblock 0 {fy + 1} {z} create:encased_chain_drive")
    op.run(f"setblock 1 {fy + 1} {z} create:encased_chain_drive")
    op.run(f"setblock 2 {fy + 1} {z} create:adjustable_chain_gearshift", 0.6)
    t = info(op, 2, fy + 1, z)
    expect("16 RPM" in t, f"the chain carries the motor's turn along ({t})")
    op.run(f"setblock 2 {fy + 1} {z + 1} redstone_block", 1.0)
    t = info(op, 2, fy + 1, z)
    expect("8 RPM" in t, f"a full signal halves the gearshift's speed ({t})")

    # 4. Two motors turning one shaft opposite ways: a part breaks.
    z = 11
    op.run(f"setblock 0 {fy} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 1 {fy} {z} create:shaft[axis=x]")
    op.run(f"setblock 2 {fy} {z} create:creative_motor[facing=west]", 1.0)
    broken = [passed(op, f"if block {x} {fy} {z} air") for x in range(3)]
    expect(any(broken), f"fighting sources break a part ({broken})")

    # 5. A water wheel in flowing water makes 8 RPM.
    z = 14
    op.run(f"setblock 10 {fy + 1} {z} create:water_wheel[axis=z]")
    op.run(f"setblock 10 {fy + 1} {z + 1} create:shaft[axis=z]")
    op.run(f"setblock 9 {fy + 2} {z} water", 3.0)
    t = info(op, 10, fy + 1, z + 1)
    expect("8 RPM" in t, f"flowing water turns a water wheel at 8 RPM ({t})")

    # 6. The millstone grinds wheat into flour (fed by a cogwheel beside it), and pushes
    # it into a chest below.
    z = 18
    op.run(f"setblock 20 {fy} {z} create:creative_motor[facing=up]")
    op.run(f"setblock 20 {fy + 1} {z} create:cogwheel")
    op.run(f"setblock 21 {fy + 1} {z} create:millstone")
    op.run(f"setblock 21 {fy} {z} chest", 0.6)
    t = info(op, 21, fy + 1, z)
    expect("16 RPM" in t, f"a cogwheel beside it turns the millstone ({t})")
    op.run(f"summon item 21.5 {fy + 2.2} {z}.5 {{Item:{{id:\"minecraft:wheat\",count:2}}}}", 0.5)
    op.pump(14.0)
    r = op.run(f"data get block 21 {fy} {z} Items", 0.5)
    expect("create:wheat_flour" in "".join(r), f"wheat thrown on a millstone comes out as flour in the chest ({r})")

    # 7. The press flattens an iron ingot lying under it into an iron sheet.
    z = 22
    op.run(f"setblock 18 {fy + 1} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 19 {fy + 1} {z} create:shaft[axis=x]")
    op.run(f"setblock 20 {fy + 1} {z} create:mechanical_press[facing=east]", 0.6)
    op.run(f"summon item 20.5 {fy + 0.1} {z}.5 {{Item:{{id:\"minecraft:iron_ingot\",count:1}}}}", 0.3)
    op.pump(16.0)
    expect(passed(op, f"if entity @e[{item_with('create:iron_sheet')}]"), "the press makes an iron sheet")

    # 8. The fan: through fire it smokes beef; through water it washes magma into obsidian.
    for z, catalyst, below, item, result in [
        (26, "fire", "netherrack", "minecraft:beef", "minecraft:cooked_beef"),
        (30, "water", "stone", "minecraft:magma_block", "minecraft:obsidian"),
    ]:
        op.run(f"setblock 30 {fy} {z} create:creative_motor[facing=east]")
        op.run(f"setblock 31 {fy} {z} create:encased_fan[facing=east]")
        op.run(f"setblock 32 {g} {z} {below}")
        op.run(f"setblock 32 {fy} {z} {catalyst}")
        op.run(f"fill 36 {fy} {z - 1} 36 {fy + 2} {z + 1} stone")
        op.run(f"fill 33 {fy} {z - 1} 35 {fy} {z - 1} stone")
        op.run(f"fill 33 {fy} {z + 1} 35 {fy} {z + 1} stone", 0.6)
        op.run(f"summon item 34.5 {fy + 0.2} {z}.5 {{Item:{{id:\"{item}\",count:1}}}}", 0.3)
        # Processing takes 150 ticks once the item is in the air stream; allow for lag.
        op.pump(8.0)
        ok = False
        for _ in range(8):
            ok = passed(op, f"if entity @e[{item_with(vanilla=result)}]")
            if ok:
                break
            op.pump(2.0)
        left = passed(op, f"if entity @e[{item_with(vanilla=item)}]")
        expect(ok, f"the fan through {catalyst} turns {item} into {result} (input still there: {left})")

    # 9. The drill digs the stone in front of it.
    z = 34
    op.run(f"setblock 40 {fy} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 41 {fy} {z} create:mechanical_drill[facing=east]")
    op.run(f"setblock 42 {fy} {z} stone", 5.0)
    expect(passed(op, f"if block 42 {fy} {z} air"), "the drill breaks the stone")
    expect(passed(op, f"if entity @e[{item_with(vanilla='minecraft:cobblestone')}]"), "and it drops cobblestone")

    # 10. The saw fells a whole tree.
    z = 38
    op.run(f"setblock 40 {fy} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 41 {fy} {z} create:mechanical_saw[facing=east]")
    op.run(f"fill 42 {fy} {z} 42 {fy + 4} {z} oak_log")
    op.run(f"fill 41 {fy + 4} {z - 1} 43 {fy + 5} {z + 1} oak_leaves keep", 8.0)
    gone = all(passed(op, f"if block 42 {y} {z} air", 0.3) for y in range(fy, fy + 5))
    expect(gone, "the saw fells the whole tree")

    # 11. Overstress: a water wheel (256 SU) cannot drive five presses (5 x 64 SU).
    z = 14
    for i in range(5):
        op.run(f"setblock 10 {fy + 1} {z + 2 + i} create:mechanical_press[facing=south]")
    op.pump(2.0)
    t = info(op, 10, fy + 1, z + 1)
    expect("overstressed" in t, f"too many presses overstress the wheel ({t})")

    # 12. Crushing wheels turning into each other crush raw iron dropped between them.
    z = 4
    op.run(f"setblock 50 {fy + 1} {z + 1} create:creative_motor[facing=north]")
    op.run(f"setblock 50 {fy + 1} {z} create:crushing_wheel[axis=z]")
    op.run(f"setblock 52 {fy + 1} {z - 1} create:creative_motor[facing=south]")
    op.run(f"setblock 52 {fy + 1} {z} create:crushing_wheel[axis=z]", 0.6)
    op.run(f"summon item 51.5 {fy + 2.5} {z}.5 {{Item:{{id:\"minecraft:raw_iron\",count:1}}}}", 0.3)
    op.pump(8.0)
    expect(passed(op, f"if entity @e[{item_with('create:crushed_raw_iron')}]"), "crushing wheels crush raw iron")

    # 13. A mixer over a basin (geared up past 30 RPM by a large cog) mixes andesite and an
    # iron nugget into andesite alloy, which the basin hands to the chest below it.
    z = 9
    op.run(f"setblock 47 {fy + 1} {z} create:creative_motor[facing=up]")
    op.run(f"setblock 47 {fy + 2} {z} create:large_cogwheel")
    op.run(f"setblock 48 {fy + 2} {z + 1} create:mechanical_mixer")
    op.run(f"setblock 48 {g} {z + 1} chest")
    op.run(f"setblock 48 {fy} {z + 1} create:basin", 0.6)
    t = info(op, 48, fy + 2, z + 1)
    expect("32 RPM" in t, f"a large cog gears the mixer up to 32 RPM ({t})")
    op.run(f"summon item 48.5 {fy + 1.1} {z + 1}.5 {{Item:{{id:\"minecraft:andesite\",count:1}}}}")
    op.run(f"summon item 48.5 {fy + 1.1} {z + 1}.5 {{Item:{{id:\"minecraft:iron_nugget\",count:1}}}}", 0.3)
    op.pump(10.0)
    t = info(op, 48, fy, z + 1)
    op.pump(6.0)
    r = op.run(f"data get block 48 {g} {z + 1} Items", 0.5)
    expect("create:andesite_alloy" in "".join(r), f"the mixer makes andesite alloy ({r}; basin was {t})")

    # 14. A press over a basin packs nine iron nuggets into an ingot.
    z = 14
    op.run(f"setblock 53 {fy + 2} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 54 {fy + 2} {z} create:mechanical_press[facing=east]")
    op.run(f"setblock 54 {g} {z} chest")
    op.run(f"setblock 54 {fy} {z} create:basin", 0.6)
    op.run(f"summon item 54.5 {fy + 1.1} {z}.5 {{Item:{{id:\"minecraft:iron_nugget\",count:9}}}}", 0.3)
    r = []
    for _ in range(10):
        op.pump(2.5)
        r = op.run(f"data get block 54 {g} {z} Items", 0.5)
        if "minecraft:iron_ingot" in "".join(r):
            break
    expect("minecraft:iron_ingot" in "".join(r), f"the press packs nuggets into an ingot ({r})")

    import struct

    def hold_slot0():
        op.send(54, struct.pack('>h', 0))
        op.pump(0.2)

    def near(x, y, z):
        op.run(f"tp CreateOp {x + 0.5} {y} {z + 0.5}", 1.0)
        # Say where we are, as a real client would after a teleport.
        op.move(x + 0.5, y, z + 0.5)
        op.pump(0.3)

    def give_held(item, count=1):
        """Puts an item in the bot's first hotbar slot and selects it."""
        op.run("clear CreateOp", 0.3)
        if item.startswith("create:"):
            op.run('give CreateOp recovery_compass[custom_data={"flint:item":"%s"}] %d' % (item, count), 0.4)
        else:
            op.run(f"give CreateOp {item} {count}", 0.4)
        hold_slot0()
        op.pump(0.4)

    def use_until(x, y, z, face, what):
        """Right-clicks a block until /create info on it shows `what` (clicks can be lost)."""
        for _ in range(3):
            op.use_on(x, y, z, face)
            op.pump(0.6)
            t = info(op, x, y, z)
            if what in t:
                return True
            print("  (click did not take:", t, ")")
        return False

    # 14b. Brass casing used on a cogwheel encases it, and it still meshes.
    z = 42
    op.run(f"setblock 6 {fy} {z} create:creative_motor[facing=up]")
    op.run(f"setblock 6 {fy + 1} {z} create:cogwheel")
    op.run(f"setblock 7 {fy + 1} {z} create:cogwheel", 0.6)
    near(6, fy + 1, z - 2)
    give_held("create:brass_casing")
    use_until(6, fy + 1, z, 2, "Brass Encased Cogwheel")
    op.run("clear CreateOp", 0.3)
    t = info(op, 7, fy + 1, z)
    expect("Brass Encased Cogwheel" in info(op, 6, fy + 1, z) and "16 RPM" in t, f"brass casing encases the cogwheel, which still meshes ({t})")

    # 15. A deployer holding cobblestone places it two blocks ahead.
    z = 20
    op.run(f"setblock 47 {fy} {z - 1} create:creative_motor[facing=south]")
    op.run(f"setblock 47 {fy} {z} create:deployer[facing=east]", 0.6)
    t = info(op, 47, fy, z)
    expect("16 RPM" in t, f"a motor beside it turns the deployer ({t})")
    near(45, fy, z)
    give_held("minecraft:cobblestone", 8)
    use_until(47, fy, z, 4, "cobblestone")
    op.pump(5.0)
    expect(passed(op, f"if block 49 {fy} {z} cobblestone"), f"the deployer places cobblestone ({info(op, 47, fy, z)})")

    # 16. A deployer holding andesite alloy turns a stripped log into andesite casing.
    z = 23
    op.run(f"setblock 47 {fy} {z - 1} create:creative_motor[facing=south]")
    op.run(f"setblock 49 {fy} {z} stripped_oak_log")
    op.run(f"setblock 47 {fy} {z} create:deployer[facing=east]", 0.6)
    near(45, fy, z)
    give_held("create:andesite_alloy", 4)
    use_until(47, fy, z, 4, "andesite_alloy")
    op.pump(5.0)
    expect(passed(op, f"if block 49 {fy} {z} create:andesite_casing"), f"the deployer applies alloy to the log ({info(op, 47, fy, z)})")
    # By hand it does so with items that are not Create's too: a copper ingot makes copper casing.
    op.run(f"setblock 43 {fy} {z} stripped_oak_log", 0.3)
    give_held("minecraft:copper_ingot", 2)
    op.use_on(43, fy, z, 5)
    op.pump(0.5)
    expect(passed(op, f"if block 43 {fy} {z} create:copper_casing"), "a copper ingot turns a stripped log into copper casing")

    # 17. A deployer facing down over a depot polishes rose quartz with sand paper (in reach
    # of where the bot stands for 16).
    z = 25
    op.run(f"setblock 47 {fy} {z} create:depot")
    op.run(f"setblock 46 {fy + 2} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 47 {fy + 2} {z} create:deployer[facing=down]", 0.6)
    give_held("create:sand_paper")
    use_until(47, fy + 2, z, 4, "sand_paper")
    give_held("create:rose_quartz", 2)
    use_until(47, fy, z, 4, "rose_quartz")
    op.pump(6.0)
    t = info(op, 47, fy, z) + " / " + info(op, 47, fy + 2, z)
    expect("create:polished_rose_quartz" in t, f"the deployer polishes rose quartz on the depot ({t})")

    # 18. A press over a depot presses the ingot on it.
    z = 30
    op.run(f"setblock 56 {fy} {z} create:depot")
    op.run(f"setblock 55 {fy + 2} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 56 {fy + 2} {z} create:mechanical_press[facing=east]", 0.6)
    op.run(f"summon item 56.5 {fy + 1.3} {z}.5 {{Item:{{id:\"minecraft:iron_ingot\",count:1}}}}")
    op.pump(8.0)
    t = info(op, 56, fy, z)
    expect("create:iron_sheet" in t, f"the press presses the ingot on the depot ({t})")

    # 19. A chest above two chutes empties down them into a chest below.
    z = 6
    op.run(f"setblock 42 {g} {z} chest")
    op.run(f"setblock 42 {fy} {z} create:chute")
    op.run(f"setblock 42 {fy + 1} {z} create:chute")
    op.run(f'setblock 42 {fy + 2} {z} chest{{Items:[{{Slot:0b,id:"minecraft:iron_ingot",count:20}}]}}', 0.5)
    op.pump(6.0)
    r = op.run(f"data get block 42 {g} {z} Items", 0.5)
    expect("iron_ingot" in "".join(r) and "count: 20" in "".join(r), f"chutes carry the chest's ingots down into the chest below ({r})")

    # 19b. A smart chute filtered to gold takes only the gold out of a chest of iron and
    # gold, and while powered it takes nothing.
    z = 40
    op.run(f"setblock 42 {g} {z} chest")
    op.run(f"setblock 42 {fy} {z} create:smart_chute", 0.5)
    near(43, fy, z)
    give_held("minecraft:gold_ingot")
    use_until(42, fy, z, 5, "minecraft:gold_ingot")
    op.run("clear CreateOp", 0.3)
    op.run(f'setblock 42 {fy + 1} {z} chest{{Items:[{{Slot:0b,id:"minecraft:iron_ingot",count:20}},{{Slot:1b,id:"minecraft:gold_ingot",count:7}}]}}', 0.5)
    for _ in range(8):
        op.pump(1.0)
        r = "".join(op.run(f"data get block 42 {g} {z} Items", 0.5))
        if "gold_ingot" in r and "count: 7" in r:
            break
    expect("gold_ingot" in r and "count: 7" in r and "iron_ingot" not in r, f"the smart chute passes only the gold ({r})")
    op.run(f"setblock 41 {fy} {z} redstone_block", 0.3)
    op.run(f'setblock 42 {fy + 1} {z} chest{{Items:[{{Slot:1b,id:"minecraft:gold_ingot",count:5}}]}}', 0.5)
    op.pump(3.0)
    r = "".join(op.run(f"data get block 42 {fy + 1} {z} Items", 0.5))
    expect("count: 5" in r, f"a powered smart chute takes nothing ({r})")

    # 19c. A chute put beside a column, over nothing, slants down into it: a chest's coal goes
    # down a chute, across through the slanted one, and down the column into a chest.
    z = 40
    op.run(f"setblock 46 {g} {z} chest")
    op.run(f"setblock 46 {fy} {z} create:chute")
    op.run(f"setblock 47 {fy + 1} {z} create:chute", 0.5)
    t = info(op, 47, fy + 1, z)
    expect("slants down to the west" in t, f"the chute over nothing slants into the column ({t})")
    op.run(f"setblock 47 {fy + 2} {z} create:chute")
    op.run(f'setblock 47 {fy + 3} {z} chest{{Items:[{{Slot:0b,id:"minecraft:coal",count:12}}]}}', 0.5)
    for _ in range(8):
        op.pump(1.0)
        r = "".join(op.run(f"data get block 46 {g} {z} Items", 0.5))
        if "count: 12" in r:
            break
    expect("coal" in r and "count: 12" in r, f"the coal comes down through the slanted chute ({r})")

    # 20. A funnel on top of a chest puts items thrown into it into the chest.
    z = 16
    op.run(f"setblock 38 {fy} {z} chest")
    op.run(f"setblock 38 {fy + 1} {z} create:andesite_funnel[facing=up]", 0.5)
    op.run(f"summon item 38.5 {fy + 1.3} {z}.5 {{Item:{{id:\"minecraft:gold_ingot\",count:3}}}}")
    op.pump(3.0)
    r = op.run(f"data get block 38 {fy} {z} Items", 0.5)
    expect("gold_ingot" in "".join(r), f"the funnel puts the gold into the chest ({r})")

    # 21. With a wrench it extracts instead, dropping the chest's items in front of it.
    op.run(f"setblock 38 {fy} {z + 2} chest{{Items:[{{Slot:0b,id:\"minecraft:emerald\",count:5}}]}}")
    op.run(f"setblock 39 {fy} {z + 2} create:andesite_funnel[facing=east]", 0.5)
    near(41, fy, z + 2)
    give_held("create:wrench")
    use_until(39, fy, z + 2, 5, "extracts")
    op.pump(2.0)
    # The bot stands close enough to pick some of them up, so look in both places.
    dropped = passed(op, f"if entity @e[{item_with(vanilla='minecraft:emerald')},distance=..30]")
    held = "minecraft:emerald" in "".join(op.run("data get entity CreateOp Inventory", 0.6))
    r = op.run(f"data get block 38 {fy} {z + 2} Items", 0.5)
    expect((dropped or held) and "emerald" not in "".join(r), f"the extracting funnel empties the chest of emeralds ({r})")

    # 22. A weighted ejector throws the item put on it onto the depot a block ahead.
    z = 8
    op.run(f"setblock 56 {fy} {z - 1} create:creative_motor[facing=south]")
    op.run(f"setblock 57 {fy} {z} create:depot")
    op.run(f"setblock 56 {fy} {z} create:weighted_ejector[facing=east]", 2.0)
    op.run(f"summon item 56.5 {fy + 1.1} {z}.5 {{Item:{{id:\"minecraft:diamond\",count:2}}}}")
    op.pump(5.0)
    t = info(op, 57, fy, z)
    expect("minecraft:diamond x2" in t, f"the ejector throws the diamonds onto the depot ({t} / {info(op, 56, fy, z)})")

    # 23. A belt laid between two shafts with the belt item carries an ingot under a press,
    # which presses it on the way, into the depot at its end.
    z = 36
    op.run(f"setblock 10 {fy} {z - 1} create:creative_motor[facing=south]")
    op.run(f"setblock 10 {fy} {z} create:shaft[axis=z]")
    op.run(f"setblock 16 {fy} {z} create:shaft[axis=z]")
    op.run(f"setblock 9 {fy} {z} create:depot")
    op.run(f"setblock 17 {fy} {z} create:depot")
    op.run(f"setblock 12 {fy + 2} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 13 {fy + 2} {z} create:mechanical_press[facing=east]", 0.6)
    near(13, fy, z + 2)
    give_held("create:belt_connector", 2)
    laid = ""
    for _ in range(3):
        op.use_on(10, fy, z, 1)
        op.pump(0.6)
        op.use_on(16, fy, z, 1)
        op.pump(0.8)
        laid = info(op, 13, fy, z)
        if "Mechanical Belt" in laid:
            break
        print("  (belt not laid:", laid, ")")
    expect("Mechanical Belt" in laid and "16 RPM" in laid, f"the belt item lays a turning belt between the shafts ({laid})")
    # Turning this way, it carries items west (Create flips the sense along x).
    op.run(f"summon item 15.5 {fy + 1.2} {z}.5 {{Item:{{id:\"minecraft:iron_ingot\",count:1}}}}", 0.3)
    t = ""
    for _ in range(12):
        op.pump(2.0)
        t = info(op, 17, fy, z) + " / " + info(op, 9, fy, z)
        if "create:iron_sheet" in t:
            break
    expect("create:iron_sheet" in t, f"the belt carries the ingot under the press into a depot ({t} / {info(op, 12, fy, z)})")

    # 23b. A belt between two upright shafts lies on its side and carries the turn across
    # to a shaft on the far pulley.
    zs = 46  # (tests 24 on go on using the first belt's z)
    op.run(f"setblock 10 {fy} {zs} create:creative_motor[facing=up]")
    op.run(f"setblock 10 {fy + 1} {zs} create:shaft")
    op.run(f"setblock 14 {fy + 1} {zs} create:shaft")
    op.run(f"setblock 14 {fy + 2} {zs} create:shaft", 0.6)
    near(12, fy, zs + 2)
    give_held("create:belt_connector", 2)
    t = ""
    for _ in range(3):
        op.use_on(10, fy + 1, zs, 1)
        op.pump(0.6)
        op.use_on(14, fy + 1, zs, 1)
        op.pump(0.8)
        t = info(op, 12, fy + 1, zs)
        if "Mechanical Belt" in t:
            break
        print("  (belt not laid:", t, ")")
    t2 = info(op, 14, fy + 2, zs)
    expect("Mechanical Belt" in t and "16 RPM" in t2, f"a sideways belt turns the shaft on its far pulley ({t} / {t2})")
    op.run("clear CreateOp", 0.3)
    # Casing on a segment encases it; a wrench takes the casing off again.
    give_held("create:andesite_casing")
    cased = use_until(12, fy + 1, zs, 3, "andesite casing")
    give_held("create:wrench")
    op.use_on(12, fy + 1, zs, 3)
    op.pump(0.6)
    t = info(op, 12, fy + 1, zs)
    expect(cased and "casing" not in t, f"andesite casing encases a belt segment and a wrench takes it off ({t})")
    op.run("clear CreateOp", 0.3)
    near(13, fy, z + 2)

    # 24. A deployer with sand paper over the same belt polishes rose quartz going by.
    op.run(f"setblock 9 {fy} {z} air")
    op.run(f"setblock 9 {fy} {z} create:depot")
    op.run(f"setblock 10 {fy + 2} {z} create:creative_motor[facing=east]")
    op.run(f"setblock 11 {fy + 2} {z} create:deployer[facing=down]", 0.6)
    near(9, fy, z + 2)  # west of the deployer, so its west side can be seen
    give_held("create:sand_paper")
    use_until(11, fy + 2, z, 4, "sand_paper")
    near(13, fy, z + 2)
    op.run(f"summon item 15.5 {fy + 1.2} {z}.5 {{Item:{{id:\"minecraft:recovery_compass\",count:1,components:{{\"minecraft:custom_data\":{{\"flint:item\":\"create:rose_quartz\"}}}}}}}}", 0.3)
    t = ""
    for _ in range(12):
        op.pump(2.0)
        t = info(op, 9, fy, z)
        if "create:polished_rose_quartz" in t:
            break
    expect("create:polished_rose_quartz" in t, f"the deployer polishes the rose quartz on the belt ({t} / {info(op, 11, fy + 2, z)})")

    # 25b. Funnels on the belt: one facing across it takes a passing ingot into the chest
    # behind it; one at the belt's start, facing along it, puts a chest's emeralds on it.
    op.run(f"setblock 9 {fy} {z} air")
    op.run(f"setblock 9 {fy} {z} create:depot")
    op.run(f"setblock 15 {fy + 1} {z + 1} chest")
    op.run(f"setblock 15 {fy + 1} {z} create:andesite_funnel[facing=north]", 0.6)
    op.run(f"summon item 16.5 {fy + 1.2} {z}.5 {{Item:{{id:\"minecraft:gold_ingot\",count:2}}}}", 0.3)
    r = []
    for _ in range(8):
        op.pump(1.5)
        r = op.run(f"data get block 15 {fy + 1} {z + 1} Items", 0.5)
        if "gold_ingot" in "".join(r):
            break
    expect("gold_ingot" in "".join(r), f"a funnel on the belt takes the passing gold into its chest ({r})")
    op.run(f"setblock 15 {fy + 1} {z} air")
    op.run(f'setblock 17 {fy + 1} {z} chest{{Items:[{{Slot:0b,id:"minecraft:emerald",count:5}}]}}')
    op.run(f"setblock 16 {fy + 1} {z} create:andesite_funnel[facing=west]", 0.6)
    t = ""
    for _ in range(10):
        op.pump(1.5)
        t = info(op, 9, fy, z)
        if "emerald" in t:
            break
    expect("emerald" in t, f"a funnel at the belt's start puts the chest's emeralds on it ({t})")
    # A wrench makes a funnel facing along a flat belt reach out over it.
    give_held("create:wrench")
    op.use_on(16, fy + 1, z, 3)
    op.pump(0.6)
    t = info(op, 16, fy + 1, z)
    expect("reaches over the belt" in t, f"the wrench extends the belt funnel ({t})")
    op.run("clear CreateOp", 0.3)

    # 25c. An andesite tunnel on the belt with a depot beside it splits one item off a stack.
    op.run(f"setblock 9 {fy} {z} air")
    op.run(f"setblock 9 {fy} {z} create:depot")
    op.run(f"setblock 14 {fy} {z + 1} create:depot")
    op.run(f"setblock 14 {fy + 1} {z} create:andesite_tunnel", 0.6)
    op.run(f"summon item 16.5 {fy + 1.2} {z}.5 {{Item:{{id:\"minecraft:lapis_lazuli\",count:3}}}}", 0.3)
    t = ""
    for _ in range(8):
        op.pump(1.5)
        t = info(op, 14, fy, z + 1)
        if "lapis" in t:
            break
    t2 = ""
    for _ in range(10):
        op.pump(1.5)
        t2 = info(op, 9, fy, z)
        if "lapis" in t2:
            break
    expect("lapis_lazuli x1" in t and "lapis_lazuli x2" in t2, f"the tunnel hands one lapis to the depot beside it, the rest ride on ({t} / {t2})")

    # 25d. A brass tunnel with depots on both sides splits a stack three ways (Split mode).
    op.run(f"setblock 14 {fy + 1} {z} air")
    op.run(f"setblock 9 {fy} {z} air")
    op.run(f"setblock 9 {fy} {z} create:depot")
    op.run(f"setblock 12 {fy} {z - 1} create:depot")
    op.run(f"setblock 12 {fy} {z + 1} create:depot")
    op.run(f"setblock 12 {fy + 1} {z} create:brass_tunnel", 0.6)
    op.run(f"summon item 16.5 {fy + 1.2} {z}.5 {{Item:{{id:\"minecraft:coal\",count:6}}}}", 0.3)
    t = ""
    for _ in range(12):
        op.pump(1.5)
        t = " / ".join(info(op, 12, fy, z + dz) for dz in (-1, 1)) + " / " + info(op, 9, fy, z)
        if t.count("coal x2") == 3:
            break
    expect(t.count("coal x2") == 3, f"the brass tunnel splits the coal evenly over both sides and on ({t} / {info(op, 12, fy + 1, z)})")

    # 25. Two item vault blocks in a row join into one vault, which a chute fills.
    z = 2
    op.run(f"setblock 24 {fy} {z} create:item_vault[facing=east]")
    op.run(f"setblock 25 {fy} {z} create:item_vault[facing=east]", 0.5)
    op.run(f"setblock 24 {fy + 1} {z} create:chute")
    op.run(f'setblock 24 {fy + 2} {z} chest{{Items:[{{Slot:0b,id:"minecraft:iron_ingot",count:30}}]}}', 0.5)
    t = ""
    for _ in range(6):
        op.pump(1.5)
        t = info(op, 25, fy, z)
        if "iron_ingot x30" in t:
            break
    expect("1x1x2" in t and "iron_ingot x30" in t, f"the vault joins up and takes what the chute brings ({t})")

    # 26. A mechanical arm, told with its item to take from one depot and put on another,
    # carries an ingot across once a cogwheel beside it turns.
    z = 6
    op.run(f"setblock 22 {fy} {z} create:depot")
    op.run(f"setblock 18 {fy} {z + 2} create:depot")
    op.run(f"setblock 20 {fy} {z} stone")
    near(20, fy, z + 3)
    give_held("create:mechanical_arm", 2)
    op.use_on(22, fy, z, 1)
    op.pump(0.6)
    # The first click on a block takes from it; a second click on the other depot puts there.
    op.use_on(18, fy, z + 2, 1)
    op.pump(0.6)
    op.use_on(18, fy, z + 2, 1)
    op.pump(0.6)
    op.use_on(20, fy, z, 1)
    op.pump(1.0)
    t = info(op, 20, fy + 1, z)
    expect("1 in, 1 out" in t, f"the arm item picks points and places the arm ({t})")
    op.run(f"setblock 19 {fy} {z} create:creative_motor[facing=up]")
    op.run(f"setblock 19 {fy + 1} {z} create:cogwheel[axis=y]", 0.6)
    op.run(f"summon item 22.5 {fy + 1.0} {z}.5 {{Item:{{id:\"minecraft:iron_ingot\",count:3}}}}", 0.3)
    t = ""
    for _ in range(10):
        op.pump(1.5)
        t = info(op, 18, fy, z + 2)
        if "iron_ingot" in t:
            break
    expect("iron_ingot" in t, f"the arm carries the ingots from one depot to the other ({t} / {info(op, 20, fy + 1, z)})")

    # 27. Fluids: a bucket of water poured into a tank; a turning pump pushes it along the
    # pipes into a second tank.
    zf = 60
    op.run(f"setblock 30 {fy} {zf} create:fluid_tank")
    op.run(f"setblock 31 {fy} {zf} create:fluid_pipe")
    op.run(f"setblock 32 {fy} {zf} create:mechanical_pump[facing=east]")
    op.run(f"setblock 33 {fy} {zf} create:fluid_pipe")
    op.run(f"setblock 34 {fy} {zf} create:fluid_tank", 0.5)
    near(30, fy, zf - 2)
    give_held("minecraft:water_bucket")
    expect(use_until(30, fy, zf, 1, "minecraft:water 1000"), f"a water bucket pours into the tank ({info(op, 30, fy, zf)})")
    op.run(f"setblock 32 {fy + 1} {zf} create:cogwheel[axis=x]")
    op.run(f"setblock 31 {fy + 1} {zf} create:creative_motor[facing=east]", 0.5)
    t = ""
    for _ in range(8):
        op.pump(1.5)
        t = info(op, 34, fy, zf)
        if "minecraft:water" in t:
            break
    expect("minecraft:water" in t, f"the pump moves water from one tank to the other ({t} / {info(op, 32, fy, zf)})")

    # 27a. A tank block set on top joins it into one taller tank holding the water.
    op.run(f"setblock 30 {fy + 1} {zf} create:fluid_tank", 0.6)
    t = info(op, 30, fy + 1, zf)
    expect("/ 16000 mB" in t and "1x2x1" in t and "minecraft:water" in t, f"two tank blocks join into one tank ({t})")

    # 27b. A spout with lava over a depot fills the bucket on it.
    op.run(f"setblock 38 {fy} {zf} create:depot")
    op.run(f"setblock 38 {fy + 2} {zf} create:spout", 0.5)
    near(38, fy + 2, zf - 2)
    give_held("minecraft:lava_bucket")
    use_until(38, fy + 2, zf, 2, "minecraft:lava 1000")
    op.run(f"summon item 38.5 {fy + 1.0} {zf}.5 {{Item:{{id:\"minecraft:bucket\",count:1}}}}", 0.3)
    t = ""
    for _ in range(6):
        op.pump(1.5)
        t = info(op, 38, fy, zf)
        if "lava_bucket" in t:
            break
    expect("lava_bucket" in t, f"the spout fills the bucket on the depot with lava ({t} / {info(op, 38, fy + 2, zf)})")

    # 27c. An item drain empties a water bucket dropped on it, and an empty bucket used on it
    # takes the water back out.
    op.run(f"setblock 42 {fy} {zf} create:item_drain", 0.5)
    op.run(f"summon item 42.5 {fy + 1.0} {zf}.5 {{Item:{{id:\"minecraft:water_bucket\",count:1}}}}", 0.3)
    t = ""
    for _ in range(6):
        op.pump(1.5)
        t = info(op, 42, fy, zf)
        if "minecraft:water 1000" in t:
            break
    expect("minecraft:water 1000" in t and "minecraft:bucket" in t, f"the drain empties the water bucket ({t})")

    # 27d. A pump whose back pipe ends in a pool draws water from it into a tank.
    op.run(f"fill 46 {fy - 1} {zf - 1} 48 {fy - 1} {zf + 1} water")
    op.run(f"setblock 47 {fy} {zf} create:fluid_pipe")
    op.run(f"setblock 47 {fy + 1} {zf} create:mechanical_pump[facing=up]")
    op.run(f"setblock 47 {fy + 2} {zf} create:fluid_tank")
    op.run(f"setblock 48 {fy + 1} {zf} create:cogwheel[axis=y]")
    op.run(f"setblock 48 {fy} {zf} create:creative_motor[facing=up]", 0.5)
    t = ""
    for _ in range(8):
        op.pump(1.5)
        t = info(op, 47, fy + 2, zf)
        if "minecraft:water" in t:
            break
    expect("minecraft:water" in t, f"the pump draws water from the pool through an open pipe end ({t})")

    # 28. A fluid valve between the pump and a tank keeps the water back until its shaft
    # turns forwards and opens it.
    zv = 64
    op.run(f"setblock 50 {fy} {zv} create:fluid_tank")
    op.run(f"setblock 51 {fy} {zv} create:fluid_pipe")
    op.run(f"setblock 52 {fy} {zv} create:mechanical_pump[facing=east]")
    op.run(f"setblock 53 {fy} {zv} create:fluid_valve[facing=up]")
    op.run(f"setblock 54 {fy} {zv} create:fluid_pipe")
    op.run(f"setblock 55 {fy} {zv} create:fluid_tank", 0.5)
    near(50, fy, zv - 2)
    give_held("minecraft:water_bucket")
    use_until(50, fy, zv, 1, "minecraft:water 1000")
    op.run(f"setblock 52 {fy + 1} {zv} create:cogwheel[axis=x]")
    op.run(f"setblock 51 {fy + 1} {zv} create:creative_motor[facing=east]", 3.0)
    t = info(op, 55, fy, zv)
    expect("empty" in t and "shut" in info(op, 53, fy, zv), f"the shut valve keeps the water back ({t} / {info(op, 53, fy, zv)})")
    op.run(f"setblock 53 {fy - 1} {zv} create:creative_motor[facing=up]", 0.5)
    for _ in range(8):
        op.pump(1.5)
        t = info(op, 55, fy, zv)
        if "minecraft:water" in t:
            break
    expect("minecraft:water" in t, f"the valve opens as its shaft turns and lets the water through ({t} / {info(op, 53, fy, zv)})")

    # 29. A smart pipe set to lava keeps water back; cleared, it lets it through.
    zs2 = 68
    op.run(f"setblock 50 {fy} {zs2} create:fluid_tank")
    op.run(f"setblock 51 {fy} {zs2} create:fluid_pipe")
    op.run(f"setblock 52 {fy} {zs2} create:mechanical_pump[facing=east]")
    op.run(f"setblock 53 {fy} {zs2} create:smart_fluid_pipe[facing=east]")
    op.run(f"setblock 54 {fy} {zs2} create:fluid_pipe")
    op.run(f"setblock 55 {fy} {zs2} create:fluid_tank", 0.5)
    near(53, fy, zs2 - 2)
    give_held("minecraft:lava_bucket")
    expect(use_until(53, fy, zs2, 2, "minecraft:lava"), f"a lava bucket sets the smart pipe's filter ({info(op, 53, fy, zs2)})")
    near(50, fy, zs2 - 2)
    give_held("minecraft:water_bucket")
    use_until(50, fy, zs2, 1, "minecraft:water 1000")
    op.run(f"setblock 52 {fy + 1} {zs2} create:cogwheel[axis=x]")
    op.run(f"setblock 51 {fy + 1} {zs2} create:creative_motor[facing=east]", 3.0)
    t = info(op, 55, fy, zs2)
    expect("empty" in t, f"the smart pipe set to lava keeps the water back ({t})")
    near(53, fy, zs2 - 2)
    op.run("clear CreateOp", 0.3)
    use_until(53, fy, zs2, 2, "any fluid")
    for _ in range(8):
        op.pump(1.5)
        t = info(op, 55, fy, zs2)
        if "minecraft:water" in t:
            break
    expect("minecraft:water" in t, f"cleared, the smart pipe lets the water through ({t})")

    # 30. Copper casing on a pipe encases it, open where it was joined; the wrench opens
    # the face towards the player.
    give_held("create:copper_casing")
    near(54, fy, zs2 - 2)
    use_until(54, fy, zs2, 2, "Encased Fluid Pipe")
    t = info(op, 54, fy, zs2)
    expect("Encased Fluid Pipe" in t and "open west, east" in t, f"copper casing encases the pipe ({t})")
    give_held("create:wrench")
    use_until(54, fy, zs2, 2, "north")
    t = info(op, 54, fy, zs2)
    expect("open north, west, east" in t, f"the wrench opens the encased pipe's face ({t})")

    # 31. A hose pulley lowers its hose into a pool, and a pump draws the pool's water up
    # through it into a tank.
    zh = 74
    op.run(f"fill 60 {fy - 3} {zh - 2} 64 {fy - 1} {zh + 2} water")
    op.run(f"setblock 62 {fy + 1} {zh} create:hose_pulley[facing=south]")
    op.run(f"setblock 63 {fy + 1} {zh} create:fluid_pipe")
    op.run(f"setblock 64 {fy + 1} {zh} create:mechanical_pump[facing=east]")
    op.run(f"setblock 65 {fy + 1} {zh} create:fluid_tank")
    op.run(f"setblock 64 {fy + 2} {zh} create:cogwheel[axis=x]")
    op.run(f"setblock 65 {fy + 2} {zh} create:creative_motor[facing=west]")
    op.run(f"setblock 61 {fy + 1} {zh} create:creative_motor[facing=east]", 0.5)
    t = ""
    for _ in range(14):
        op.pump(1.5)
        t = info(op, 65, fy + 1, zh)
        if "minecraft:water" in t:
            break
    expect("minecraft:water" in t, f"the hose pulley draws the pool's water into the tank ({t} / {info(op, 62, fy + 1, zh)})")

    # 32. A steam engine on a four-block tank over a blaze burner, with water pumped in at
    # 16 mB a tick, makes a passive boiler that turns the shaft two blocks out.
    zb = 80
    op.run(f"fill 63 {fy - 1} {zb - 1} 65 {fy - 1} {zb + 1} water")
    op.run(f"setblock 64 {fy} {zb} create:fluid_pipe")
    op.run(f"setblock 64 {fy + 1} {zb} create:mechanical_pump[facing=up]")
    op.run(f"fill 64 {fy + 2} {zb} 69 {fy + 2} {zb} create:fluid_pipe")
    op.run(f"setblock 70 {fy} {zb} create:blaze_burner")
    op.run(f"fill 70 {fy + 1} {zb} 70 {fy + 4} {zb} create:fluid_tank")
    op.run(f"setblock 71 {fy + 2} {zb} create:steam_engine")
    op.run(f"setblock 73 {fy + 2} {zb} create:shaft[axis=z]")
    op.run(f"setblock 65 {fy + 1} {zb} create:cogwheel")
    op.run(f"setblock 66 {fy + 1} {zb + 1} create:large_cogwheel")
    op.run(f"setblock 66 {fy} {zb + 1} create:creative_motor[facing=up]", 0.5)
    t = ""
    for _ in range(10):
        op.pump(1.5)
        t = info(op, 73, fy + 2, zb)
        if "adds" in t:
            break
    expect("16 RPM" in t and "adds §f2048 SU" in t, f"the steam engine turns the shaft ({t} / {info(op, 70, fy + 1, zb)} / {info(op, 64, fy + 1, zb)})")

    # 33. A rotation speed controller fed at 8 RPM turns the large cogwheel on top at the
    # 16 RPM it is set to.
    zc = 94
    op.run(f"setblock 80 {fy} {zc} create:creative_motor[facing=east]")
    op.run(f"setblock 81 {fy} {zc} create:cogwheel[axis=x]")
    op.run(f"setblock 81 {fy + 1} {zc + 1} create:large_cogwheel[axis=x]")
    op.run(f"setblock 82 {fy + 1} {zc + 1} create:rotation_speed_controller[facing=east]")
    op.run(f"setblock 82 {fy + 2} {zc + 1} create:large_cogwheel[axis=z]", 1.0)
    t = info(op, 82, fy + 2, zc + 1)
    expect("16 RPM" in t and "8 RPM" in info(op, 82, fy + 1, zc + 1), f"the speed controller sets the cogwheel's speed ({t} / {info(op, 82, fy + 1, zc + 1)})")

    # 34. A sequenced gearshift passes nothing on until a redstone signal runs its program
    # (turn 90 degrees, then end), then stops again.
    zq = 98
    op.run(f"setblock 80 {fy} {zq} create:creative_motor[facing=east]")
    op.run(f"setblock 81 {fy} {zq} create:cogwheel[axis=x]")
    op.run(f"setblock 81 {fy + 1} {zq + 1} create:large_cogwheel[axis=x]")
    op.run(f"setblock 82 {fy + 1} {zq + 1} create:sequenced_gearshift[axis=x]")
    op.run(f"setblock 83 {fy + 1} {zq + 1} create:shaft[axis=x]", 1.0)
    before = info(op, 83, fy + 1, zq + 1)
    op.run(f"setblock 82 {fy + 2} {zq + 1} redstone_block", 0.2)
    during = info(op, 83, fy + 1, zq + 1)
    op.pump(3.0)
    after = info(op, 83, fy + 1, zq + 1) + " / " + info(op, 82, fy + 1, zq + 1)
    expect("0 RPM" in before and "8 RPM" in during and "0 RPM" in after and "idle" in after,
           f"the sequenced gearshift turns its output 90 degrees on a signal ({before} / {during} / {after})")

    # 35. A turntable turns a mob standing on it.
    import re
    zt = 102
    op.run(f"setblock 80 {fy} {zt} create:turntable")
    op.run(f"setblock 80 {fy - 1} {zt} create:creative_motor[facing=up]")
    op.run(f"summon minecraft:armor_stand 80.5 {fy + 1} {zt}.5 {{Rotation:[0f,0f],NoGravity:1b,Tags:[\"tt\"]}}", 1.5)
    r = " ".join(op.run("data get entity @e[tag=tt,limit=1] Rotation[0]", 0.5))
    m = re.search(r"(-?[0-9.]+)f", r)
    yaw = float(m.group(1)) if m else 0.0
    expect(abs(yaw) > 5, f"the turntable turns the armor stand on it ({r})")

    # 36. Sequenced assembly: a spout with lava starts powdered obsidian off as an
    # unprocessed obsidian sheet (step 1 of 3); a press over a depot takes one at its last
    # step to a sturdy sheet; a deployer with a cogwheel starts a golden sheet off as an
    # incomplete precision mechanism.
    zs = 108
    op.run(f"setblock 80 {fy} {zs} create:depot")
    op.run(f"setblock 80 {fy + 2} {zs} create:spout", 0.5)
    near(80, fy + 2, zs - 2)
    give_held("minecraft:lava_bucket")
    use_until(80, fy + 2, zs, 2, "minecraft:lava 1000")
    op.run(f"summon item 80.5 {fy + 1.0} {zs}.5 {{Item:{{id:\"minecraft:recovery_compass\",count:1,components:{{\"minecraft:custom_data\":{{\"flint:item\":\"create:powdered_obsidian\"}}}}}}}}", 0.3)
    t = ""
    for _ in range(6):
        op.pump(1.5)
        t = info(op, 80, fy, zs)
        if "unprocessed_obsidian_sheet" in t:
            break
    expect("unprocessed_obsidian_sheet" in t, f"the spout fills powdered obsidian with lava as the first assembly step ({t})")
    op.run(f"setblock 84 {fy} {zs} create:depot")
    op.run(f"setblock 83 {fy + 2} {zs} create:creative_motor[facing=east]")
    op.run(f"setblock 84 {fy + 2} {zs} create:mechanical_press[facing=east]", 0.6)
    op.run(f"summon item 84.5 {fy + 1.3} {zs}.5 {{Item:{{id:\"minecraft:recovery_compass\",count:1,components:{{\"minecraft:custom_data\":{{\"flint:item\":\"create:unprocessed_obsidian_sheet\",create_step:2}}}}}}}}")
    op.pump(8.0)
    t = info(op, 84, fy, zs)
    expect("create:sturdy_sheet" in t, f"the press finishes the obsidian sheet into a sturdy sheet ({t})")
    zd = 112
    op.run(f"setblock 80 {fy} {zd} create:depot")
    op.run(f"setblock 79 {fy + 2} {zd} create:creative_motor[facing=east]")
    op.run(f"setblock 80 {fy + 2} {zd} create:deployer[facing=down]", 0.6)
    near(78, fy, zd - 2)  # west of the deployer, so its west side can be seen
    give_held("create:cogwheel", 4)
    use_until(80, fy + 2, zd, 4, "cogwheel")
    op.run(f"summon item 80.5 {fy + 1.3} {zd}.5 {{Item:{{id:\"minecraft:recovery_compass\",count:1,components:{{\"minecraft:custom_data\":{{\"flint:item\":\"create:golden_sheet\"}}}}}}}}")
    op.pump(6.0)
    t = info(op, 80, fy, zd)
    expect("incomplete_precision_mechanism" in t, f"the deployer starts a golden sheet off as a precision mechanism ({t} / {info(op, 80, fy + 2, zd)})")

    # 37. Four mechanical crafters in a square, driven by a cogwheel beside them, pass four
    # oak planks along their chain and craft a crafting table into the depot above the last.
    zc2 = 116
    op.run(f"setblock 82 {fy} {zc2 - 1} create:creative_motor[facing=south]")
    op.run(f"setblock 82 {fy} {zc2} create:cogwheel[axis=z]")
    for (cx, cy) in ((80, fy), (81, fy), (80, fy + 1), (81, fy + 1)):
        op.run(f"setblock {cx} {cy} {zc2} create:mechanical_crafter[facing=south]", 0.3)
    op.run(f"setblock 80 {fy + 2} {zc2} create:depot", 0.5)
    print("  ", info(op, 81, fy + 1, zc2), "/", info(op, 80, fy + 1, zc2))
    near(80, fy, zc2 + 2)
    for (cx, cy) in ((80, fy), (81, fy), (80, fy + 1), (81, fy + 1)):
        give_held("minecraft:oak_planks", 1)
        op.use_on(cx, cy, zc2, 3)
        op.pump(0.6)
    t = ""
    for _ in range(12):
        op.pump(2.0)
        t = info(op, 80, fy + 2, zc2)
        if "crafting_table" in t:
            break
    expect("crafting_table" in t, f"the crafters craft a crafting table into the depot ({t} / {info(op, 80, fy + 1, zc2)} / {info(op, 81, fy, zc2)})")

    # 38. Redstone: two links tuned to a diamond, one turned into a receiver, pass a
    # redstone block's signal to a lamp; an analog lever raised three times gives
    # strength 3; a smart observer filtering cobblestone sees it in the chest behind it; a
    # threshold switch on a chest turns on once the chest holds 128 items or more.
    zr = 120
    op.run(f"setblock 80 {fy} {zr} create:redstone_link[facing=north]")
    op.run(f"setblock 86 {fy} {zr} create:redstone_link[facing=north]")
    op.run(f"setblock 87 {fy} {zr} minecraft:redstone_lamp", 0.3)
    near(83, fy, zr - 2)
    give_held("minecraft:diamond")
    op.use_on(80, fy, zr, 2)
    op.pump(0.5)
    op.use_on(86, fy, zr, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.sneak(True)
    op.use_on(86, fy, zr, 2)
    op.pump(0.5)
    op.sneak(False)
    op.run(f"setblock 79 {fy} {zr} minecraft:redstone_block", 1.0)
    t = info(op, 86, fy, zr) + " / " + info(op, 80, fy, zr)
    lamp = passed(op, f"if block 87 {fy} {zr} minecraft:redstone_lamp[lit=true]")
    expect(lamp and "gives §f15" in t, f"the receiving link lights the lamp ({lamp}, {t})")
    op.run(f"setblock 82 {fy} {zr + 3} create:analog_lever[facing=north]")
    op.run(f"setblock 83 {fy} {zr + 3} minecraft:redstone_lamp", 0.3)
    near(82, fy, zr + 1)
    op.run("clear CreateOp", 0.3)
    for _ in range(3):
        op.use_on(82, fy, zr + 3, 2)
        op.pump(0.4)
    op.pump(1.2)
    t = info(op, 82, fy, zr + 3)
    lamp = passed(op, f"if block 83 {fy} {zr + 3} minecraft:redstone_lamp[lit=true]")
    expect(lamp and "gives §f3" in t, f"the analog lever gives strength 3 ({lamp}, {t})")
    op.run(f"setblock 80 {fy} {zr + 6} minecraft:chest")
    op.run(f"item replace block 80 {fy} {zr + 6} container.0 with minecraft:cobblestone 5")
    op.run(f"setblock 80 {fy} {zr + 5} create:content_observer[facing=north]", 0.3)
    op.run(f"setblock 84 {fy} {zr + 6} minecraft:chest")
    for slot in range(3):
        op.run(f"item replace block 84 {fy} {zr + 6} container.{slot} with minecraft:cobblestone 64")
    op.run(f"setblock 84 {fy} {zr + 5} create:stockpile_switch[facing=north]", 0.3)
    near(82, fy, zr + 3)
    give_held("minecraft:cobblestone")
    op.use_on(80, fy, zr + 5, 2)
    op.pump(1.0)
    t = info(op, 80, fy, zr + 5)
    expect("cobblestone" in t and "gives §f15" in t, f"the smart observer sees cobblestone in the chest ({t})")
    op.pump(1.0)
    t = info(op, 84, fy, zr + 5)
    expect("192" in t and "gives §f15" in t, f"the threshold switch turns on over a full chest ({t})")

    # 39. A steam whistle on the side of a tank over a lit blaze burner gets two halves of
    # pipe and blows once powered; two nixie tubes show a redstone signal, then a name
    # tag's text spread from left to right.
    zw = 132
    op.run(f"setblock 70 {fy} {zw} create:blaze_burner")
    op.run(f"setblock 70 {fy + 1} {zw} create:fluid_tank")
    op.run(f"setblock 71 {fy + 1} {zw} create:steam_whistle[facing=east]", 0.5)
    near(73, fy + 1, zw)  # eyes above the whistle's top, so Flint takes the click there
    give_held("create:steam_whistle", 4)
    for _ in range(2):
        op.use_on(71, fy + 1, zw, 1)
        op.pump(0.5)
    op.run(f"setblock 72 {fy + 1} {zw} minecraft:redstone_block", 1.5)
    t = info(op, 71, fy + 1, zw)
    pipe = passed(op, f"if block 71 {fy + 2} {zw} create:steam_whistle_extension")
    expect(pipe and "pitch §fE" in t and "§asteam" in t and "§apowered" in t, f"the whistle blows a lower note with its pipe ({pipe}, {t})")
    op.run(f"setblock 71 {fy + 1} {zw} minecraft:air", 0.5)
    pipe = passed(op, f"if block 71 {fy + 2} {zw} minecraft:air")
    expect(pipe, "the whistle's pipe goes when the whistle is broken")
    op.run(f"setblock 90 {fy} {zw} create:nixie_tube[facing=north]")
    op.run(f"setblock 91 {fy} {zw} create:nixie_tube[facing=north]")
    op.run(f"setblock 91 {fy} {zw + 1} minecraft:redstone_block", 1.5)
    t = info(op, 91, fy, zw)
    shown = passed(op, f"if entity @e[type=text_display,tag=create_nixie,x=91,y={fy},z={zw - 1},distance=..2]")
    expect('"15"' in t and shown, f"a nixie tube shows its redstone signal ({shown}, {t})")
    op.run(f"setblock 91 {fy} {zw + 1} minecraft:air", 0.5)
    near(90, fy, zw - 2)
    give_held('minecraft:name_tag[custom_name="HiBob"]')
    op.use_on(90, fy, zw, 2)
    op.pump(1.0)
    t = info(op, 91, fy, zw) + " / " + info(op, 90, fy, zw)
    expect('"Hi"' in t and '"Bo"' in t, f"a name tag spreads its text along the row ({t})")

    # 40. A mechanical piston with three poles behind it pushes a stone, and the stone
    # glued on top of it, three blocks out; turned the other way it pulls its poles back
    # in and leaves the stones there.
    zp = 150
    op.run(f"fill 96 {fy} {zp - 2} 106 {fy + 3} {zp + 2} air")
    op.run(f"fill 97 {fy} {zp} 99 {fy} {zp} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 100 {fy} {zp} create:mechanical_piston[facing=east]")
    op.run(f"setblock 101 {fy} {zp} minecraft:stone")
    op.run(f"setblock 101 {fy + 1} {zp} minecraft:stone", 0.3)
    near(101, fy, zp - 3)
    give_held("create:super_glue")
    op.use_on(101, fy, zp, 2)
    op.pump(0.5)
    op.use_on(101, fy + 1, zp, 2)
    op.pump(0.5)

    def drive(side):
        """Turns the piston's shaft from one side or the other (z - 1 or z + 1)."""
        op.run(f"setblock 100 {fy} {zp - 1} air")
        op.run(f"setblock 100 {fy} {zp + 1} air", 0.3)
        if side < 0:
            op.run(f"setblock 100 {fy} {zp - 1} create:creative_motor[facing=south]")
        else:
            op.run(f"setblock 100 {fy} {zp + 1} create:creative_motor[facing=north]")

    side = -1
    drive(side)
    op.pump(2.0)
    if passed(op, f"if block 101 {fy} {zp} minecraft:stone"):
        side = 1
        drive(side)
    out = False
    for _ in range(8):
        op.pump(1.5)
        out = passed(op, f"if block 104 {fy} {zp} minecraft:stone")
        if out:
            break
    op.pump(0.5)
    t = info(op, 100, fy, zp)
    glued = passed(op, f"if block 104 {fy + 1} {zp} minecraft:stone") and passed(op, f"if block 101 {fy + 1} {zp} minecraft:air")
    arm = passed(op, f"if block 103 {fy} {zp} create:mechanical_piston_head") and passed(op, f"if block 101 {fy} {zp} create:piston_extension_pole") and passed(op, f"if block 98 {fy} {zp} minecraft:air")
    expect(out and glued and arm, f"the piston pushes the glued stones out three blocks ({out}, {glued}, {arm}, {t})")
    drive(-side)
    back = False
    for _ in range(8):
        op.pump(1.5)
        back = passed(op, f"if block 97 {fy} {zp} create:piston_extension_pole")
        if back:
            break
    op.pump(0.5)
    stays = passed(op, f"if block 104 {fy} {zp} minecraft:stone") and passed(op, f"if block 101 {fy} {zp} minecraft:air")
    expect(back and stays, f"turned back, it pulls its poles in and leaves the stones ({back}, {stays}, {info(op, 100, fy, zp)})")

    # 41. A mechanical bearing turns a slime block and the stone stuck to it, and puts
    # them down a quarter-turn on when its shaft stops; a windmill bearing with nine glued
    # wool sails, started by hand, turns the shaft behind it at 1 RPM.
    zb2 = 160
    op.run(f"fill 108 {fy} {zb2 - 2} 113 {fy + 3} {zb2 + 2} air")
    op.run(f"setblock 110 {fy} {zb2} create:mechanical_bearing[facing=up]")
    op.run(f"setblock 110 {fy + 1} {zb2} minecraft:slime_block")
    op.run(f"setblock 111 {fy + 1} {zb2} minecraft:stone", 0.3)
    op.run(f"setblock 110 {fy - 1} {zb2} create:creative_motor[facing=up]", 1.5)
    moving = passed(op, f"if block 111 {fy + 1} {zb2} minecraft:air")
    t = info(op, 110, fy, zb2)
    op.pump(1.0)
    op.run(f"setblock 110 {fy - 1} {zb2} minecraft:stone", 1.5)
    spots = [(111, zb2), (109, zb2), (110, zb2 + 1), (110, zb2 - 1)]
    landed = [p for p in spots if passed(op, f"if block {p[0]} {fy + 1} {p[1]} minecraft:stone")]
    slime = passed(op, f"if block 110 {fy + 1} {zb2} minecraft:slime_block")
    expect(moving and slime and len(landed) == 1, f"the bearing turns its blocks and puts them down ({moving}, {slime}, {landed}, {t})")
    zw2 = 170
    op.run(f"fill 118 {fy} {zw2 - 2} 122 {fy + 4} {zw2 + 3} air")
    op.run(f"setblock 120 {fy + 2} {zw2} create:windmill_bearing[facing=north]")
    op.run(f"setblock 120 {fy + 2} {zw2 + 1} create:shaft[axis=z]")
    op.run(f"fill 119 {fy + 1} {zw2 - 1} 121 {fy + 3} {zw2 - 1} minecraft:white_wool", 0.3)
    near(120, fy, zw2 - 4)
    give_held("create:super_glue")
    op.use_on(119, fy + 1, zw2 - 1, 2)
    op.pump(0.5)
    op.use_on(121, fy + 3, zw2 - 1, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    near(122, fy, zw2 + 1)
    op.use_on(120, fy + 2, zw2, 5)
    op.pump(2.0)
    t = info(op, 120, fy + 2, zw2 + 1) + " / " + info(op, 120, fy + 2, zw2)
    expect("1 RPM" in t and "9 §7sails" in t, f"the windmill turns the shaft behind it ({t})")
    op.use_on(120, fy + 2, zw2, 5)
    op.pump(3.0)
    wool = sum(1 for x in (119, 120, 121) for y in (1, 2, 3) if passed(op, f"if block {x} {fy + y} {zw2 - 1} minecraft:white_wool", 0.2))
    expect(wool == 9, f"stopped, the windmill puts its sails down ({wool} of 9, {info(op, 120, fy + 2, zw2)})")

    # 42. A rope pulley lets its rope down to a stone, picks it up and lowers it to the
    # ground; wound back in, it lifts the stone up under itself.
    zr2 = 180
    py = fy + 6
    near(130, fy, zr2 - 4)
    op.run(f"fill 128 {fy} {zr2 - 1} 132 {py + 1} {zr2 + 1} air")
    op.run(f"setblock 130 {py} {zr2} create:rope_pulley[facing=east]")
    op.run(f"setblock 130 {fy + 3} {zr2} minecraft:stone", 0.3)

    def turn_pulley(side):
        op.run(f"setblock 129 {py} {zr2} air")
        op.run(f"setblock 131 {py} {zr2} air", 0.3)
        if side < 0:
            op.run(f"setblock 129 {py} {zr2} create:creative_motor[facing=east]")
        else:
            op.run(f"setblock 131 {py} {zr2} create:creative_motor[facing=west]")

    pside = -1
    turn_pulley(pside)
    op.pump(1.5)
    if not passed(op, f"if block 130 {py - 1} {zr2} create:rope") and not passed(op, f"if block 130 {py - 1} {zr2} create:pulley_magnet"):
        pside = 1
        turn_pulley(pside)
    down = False
    for _ in range(12):
        op.pump(1.5)
        down = passed(op, f"if block 130 {fy} {zr2} minecraft:stone")
        if down:
            break
    op.pump(1.0)
    rope = passed(op, f"if block 130 {py - 2} {zr2} create:rope") and passed(op, f"if block 130 {fy + 1} {zr2} create:pulley_magnet")
    expect(down and rope, f"the pulley lowers the stone to the ground on its rope ({down}, {rope}, {info(op, 130, py, zr2)})")
    turn_pulley(-pside)
    up = False
    for _ in range(12):
        op.pump(1.5)
        up = passed(op, f"if block 130 {py - 1} {zr2} minecraft:stone")
        if up:
            break
    gone = passed(op, f"if block 130 {fy + 2} {zr2} minecraft:air")
    expect(up and gone, f"wound in, it lifts the stone up under itself ({up}, {gone}, {info(op, 130, py, zr2)})")

    # 43. A gantry carriage on a turning line of gantry shafts runs to the end of the line
    # with the stone on it.
    zg = 190
    near(142, fy, zg - 4)
    op.run(f"fill 138 {fy} {zg - 1} 147 {fy + 3} {zg + 1} air")
    op.run(f"fill 140 {fy} {zg} 145 {fy} {zg} create:gantry_shaft[facing=east]")
    op.run(f"setblock 142 {fy + 1} {zg} create:gantry_carriage[facing=up]")
    op.run(f"setblock 142 {fy + 2} {zg} minecraft:stone", 0.3)
    op.run(f"setblock 139 {fy} {zg} create:creative_motor[facing=east]")
    end = None
    for _ in range(10):
        op.pump(1.5)
        for x in (140, 145):
            if passed(op, f"if block {x} {fy + 2} {zg} minecraft:stone") and passed(op, f"if block {x} {fy + 1} {zg} create:gantry_carriage"):
                end = x
        if end:
            break
    expect(end is not None and passed(op, f"if block 142 {fy + 2} {zg} minecraft:air"), f"the carriage runs to the end of its shafts ({end}, {info(op, 142, fy + 1, zg)})")

    # 44. Actors on a moving structure: a piston pushes a drill through two stones, and
    # pushes a harvester over ripe wheat, which it reaps and plants again.
    def rig(z, front):
        op.run(f"fill 146 {fy} {z - 1} 156 {fy + 2} {z + 1} air")
        op.run(f"fill 147 {fy} {z} 149 {fy} {z} create:piston_extension_pole[facing=east]")
        op.run(f"setblock 150 {fy} {z} create:mechanical_piston[facing=east]")
        op.run(f"setblock 151 {fy} {z} {front}", 0.3)

    def push(z, done):
        """Drives the piston at row z from whichever side extends it, until done()."""
        for side in (-1, 1):
            op.run(f"setblock 150 {fy} {z - 1} air")
            op.run(f"setblock 150 {fy} {z + 1} air", 0.3)
            if side < 0:
                op.run(f"setblock 150 {fy} {z - 1} create:creative_motor[facing=south]")
            else:
                op.run(f"setblock 150 {fy} {z + 1} create:creative_motor[facing=north]")
            for _ in range(6):
                op.pump(1.5)
                if done():
                    return True
            if passed(op, f"if block 151 {fy} {z} create:mechanical_piston_head") or passed(op, f"if block 151 {fy} {z} create:piston_extension_pole"):
                return False
        return False

    zd = 200
    near(152, fy, zd - 4)
    rig(zd, "create:mechanical_drill[facing=east]")
    op.run(f"setblock 153 {fy} {zd} minecraft:stone")
    op.run(f"setblock 154 {fy} {zd} minecraft:stone", 0.3)
    drilled = push(zd, lambda: passed(op, f"if block 154 {fy} {zd} create:mechanical_drill[facing=east]"))
    clear = passed(op, f"if block 153 {fy} {zd} create:piston_extension_pole") or passed(op, f"if block 153 {fy} {zd} create:mechanical_piston_head")
    expect(drilled and clear, f"a pushed drill bores through the stones in its way ({drilled}, {clear}, {info(op, 150, fy, zd)})")

    zh = 206
    near(152, fy, zh - 4)
    op.run("clear CreateOp", 0.3)
    op.run("kill @e[type=item]", 0.3)
    rig(zh, "create:mechanical_harvester[facing=east]")
    op.run(f"fill 152 {fy - 1} {zh} 154 {fy - 1} {zh} minecraft:farmland")
    op.run(f"fill 152 {fy} {zh} 154 {fy} {zh} minecraft:wheat[age=7]", 0.3)
    reaped = push(zh, lambda: passed(op, f"if block 154 {fy} {zh} create:mechanical_harvester[facing=east]"))
    op.pump(1.0)
    dropped = passed(op, 'if entity @e[type=item,nbt={Item:{id:"minecraft:wheat"}}]') or any("Found" in x for x in op.run("clear CreateOp minecraft:wheat 0", 0.5))
    expect(reaped and dropped, f"a pushed harvester reaps the ripe wheat it passes through ({reaped}, {dropped})")
    behind = passed(op, f"if block 155 {fy} {zh} air") and passed(op, f"if block 153 {fy} {zh} create:mechanical_piston_head")
    expect(behind, "and shoves none of it ahead")

    # 45. Seats: a dye recolours one; a pig put on it sits down, and is sent off when a
    # player uses the seat; then the player sits on it.
    zs = 214
    near(152, fy, zs - 3)
    op.run(f"fill 150 {fy} {zs - 1} 154 {fy + 2} {zs + 1} air")
    op.run(f"setblock 152 {fy} {zs} create:white_seat", 0.5)
    give_held("minecraft:red_dye")
    op.use_on(152, fy, zs, 1)
    op.pump(0.6)
    red = passed(op, f"if block 152 {fy} {zs} create:red_seat")
    op.run(f'summon pig 152.5 {fy + 0.6} {zs + 0.5} {{Tags:["seattest"],NoAI:1b}}')
    sat = False
    for _ in range(6):
        op.pump(0.5)
        sat = passed(op, "as @e[type=pig,tag=seattest] on vehicle if entity @s[tag=create_seat]")
        if sat:
            break
    give_held("minecraft:stick")
    op.use_on(152, fy, zs, 1)
    op.pump(0.6)
    off = not passed(op, "as @e[type=pig,tag=seattest] on vehicle if entity @s[tag=create_seat]")
    op.run("kill @e[type=pig,tag=seattest]", 0.5)
    op.use_on(152, fy, zs, 1)
    op.pump(0.8)
    seated = passed(op, "as CreateOp on vehicle if entity @s[tag=create_seat]")
    expect(red and sat and off and seated, f"seats take a dye, seat a mob, send it off and seat a player ({red}, {sat}, {off}, {seated})")
    op.run("ride CreateOp dismount", 0.5)

    # 46. A clockwork bearing turns a glued two-block hour hand and, beyond it, a glued
    # three-block minute hand to the time (half past three in the afternoon), and puts them
    # down there when its shaft stops.
    zc, yc = 220, fy + 3
    op.run(f"fill 157 {fy} {zc - 2} 163 {fy + 6} {zc + 3} air")
    op.run(f"setblock 160 {yc} {zc} create:clockwork_bearing[facing=south]")
    op.run(f"fill 160 {yc} {zc + 1} 160 {yc + 1} {zc + 1} minecraft:stone")
    op.run(f"fill 160 {yc} {zc + 2} 160 {yc + 2} {zc + 2} minecraft:stone", 0.3)
    near(156, fy, zc + 1)
    give_held("create:super_glue")
    for (y, z) in ((yc, zc + 1), (yc + 1, zc + 1), (yc, zc + 2), (yc + 2, zc + 2)):
        op.use_on(160, y, z, 4)
        op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run("time set 9500")
    op.run(f"setblock 160 {yc} {zc - 1} create:creative_motor[facing=south]", 4.0)
    t = info(op, 160, yc, zc)
    op.run(f"setblock 160 {yc} {zc - 1} minecraft:air", 2.0)
    hour = passed(op, f"if block 161 {yc} {zc + 1} minecraft:stone") and passed(op, f"if block 160 {yc + 1} {zc + 1} minecraft:air")
    minute = passed(op, f"if block 160 {yc - 2} {zc + 2} minecraft:stone") and passed(op, f"if block 160 {yc + 2} {zc + 2} minecraft:air")
    expect(hour and minute, f"the clockwork bearing sets its hands to half past three ({hour}, {minute}, {t})")
    op.run("time set 6000")

    # 47. A wrench on the side between two crafters joins their inputs: two planks put
    # into one through a funnel fill both.
    zx = 230
    near(170, fy, zx + 3)
    op.run(f"fill 168 {fy} {zx - 1} 173 {fy + 2} {zx + 1} air")
    op.run(f"setblock 170 {fy} {zx} create:mechanical_crafter[facing=south]")
    op.run(f"setblock 171 {fy} {zx} create:mechanical_crafter[facing=south]", 0.5)
    give_held("create:wrench")
    # The side between them can't be seen: like Create, wrench the top near its east edge.
    op.dig_seq += 1
    op.send(66, javabot.vi(0) + javabot.pos_long(170, fy, zx) + javabot.vi(1) + struct.pack('>fff', 0.9, 1.0, 0.5) + b'\x00\x00' + javabot.vi(op.dig_seq))
    op.pump(0.6)
    joined = "joined with" in info(op, 171, fy, zx)
    op.run("clear CreateOp", 0.3)
    op.run(f"setblock 170 {fy + 1} {zx} create:andesite_funnel[facing=up]", 0.5)
    op.run(f"summon item 170.5 {fy + 1.3} {zx}.5 {{Item:{{id:\"minecraft:oak_planks\",count:2}}}}")
    op.pump(3.0)
    a, b = info(op, 170, fy, zx), info(op, 171, fy, zx)
    expect(joined and "oak_planks" in a and "oak_planks" in b, f"joined crafters share their input ({joined}, {a} / {b})")

    # 48. An elevator pulley picks up its cabin (a slime block with a redstone contact on
    # its side); a redstone signal on the upper floor's elevator contact calls it up there,
    # and the contact pulses when it arrives; used again, the pulley puts the cabin down.
    ze, ye = 240, fy + 1
    op.run(f"fill 176 {fy} {ze - 2} 184 {fy + 10} {ze + 2} air")
    op.run(f"setblock 180 {ye + 8} {ze} create:elevator_pulley[facing=east]")
    op.run(f"setblock 179 {ye + 8} {ze} create:creative_motor[facing=east]")
    op.run(f"setblock 180 {ye} {ze} minecraft:slime_block")
    op.run(f"setblock 181 {ye} {ze} create:redstone_contact[facing=east]")
    op.run(f"setblock 182 {ye} {ze} create:elevator_contact[facing=west]")
    op.run(f"setblock 182 {ye + 4} {ze} create:elevator_contact[facing=west]")
    op.run(f"setblock 178 {ye + 7} {ze} minecraft:stone", 0.5)
    near(178, ye + 8, ze)
    op.run("clear CreateOp", 0.3)
    op.use_on(180, ye + 8, ze, 4)
    op.pump(1.0)
    picked = passed(op, f"if block 180 {ye} {ze} minecraft:air")
    op.run(f"setblock 182 {ye + 5} {ze} minecraft:redstone_block", 0.5)
    up = False
    t = ""
    for _ in range(12):
        op.pump(1.0)
        t = info(op, 180, ye + 8, ze)
        if f"cabin at §f{ye + 4}" in t:
            up = True
            break
    op.use_on(180, ye + 8, ze, 4)
    op.pump(1.0)
    landed = passed(op, f"if block 180 {ye + 4} {ze} minecraft:slime_block") and passed(op, f"if block 181 {ye + 4} {ze} create:redstone_contact")
    expect(picked and up and landed, f"the elevator carries its cabin to the floor called ({picked}, {up}, {landed}, {t}, {passed(op, f'if block 180 {ye + 8} {ze} create:elevator_pulley')}, {info(op, 179, ye + 8, ze)})")

    # 49. A minecart rolls over a powered cart assembler under a rail and takes the stone
    # standing on the rail along; an unpowered assembler further on puts it down there.
    zr = 250
    near(193, fy, zr - 4)
    op.run(f"fill 186 {fy} {zr - 1} 200 {fy + 3} {zr + 1} air")
    op.run(f"setblock 190 {fy - 1} {zr} create:cart_assembler")
    op.run(f"setblock 196 {fy - 1} {zr} create:cart_assembler")
    op.run(f"setblock 190 {fy - 1} {zr + 1} minecraft:redstone_block")
    op.run(f"fill 189 {fy} {zr} 199 {fy} {zr} minecraft:rail[shape=east_west]")
    op.run(f"setblock 190 {fy + 1} {zr} minecraft:stone", 0.5)
    op.run(f"summon minecart 190.5 {fy} {zr}.5 {{Motion:[0.4d,0d,0d]}}")
    rode = False
    for _ in range(4):
        op.pump(0.25)
        rode = rode or passed(op, f"if block 190 {fy + 1} {zr} minecraft:air", 0.2)
    down = False
    for _ in range(10):
        op.pump(1.0)
        if passed(op, f"if block 196 {fy + 1} {zr} minecraft:stone"):
            down = True
            break
    expect(rode and down, f"a minecart carries the stone from one assembler to the next ({rode}, {down}, {info(op, 190, fy - 1, zr)})")
    op.run("kill @e[type=minecart]", 0.3)

    # 50. A display link placed on a creative motor, after being used on a display board,
    # writes the motor's speed on the board.
    zl = 260
    near(212, fy, zl + 3)
    op.run(f"fill 208 {fy} {zl - 1} 216 {fy + 3} {zl + 1} air")
    op.run(f"fill 209 {fy} {zl} 210 {fy + 1} {zl} create:display_board[facing=south]")
    op.run(f"setblock 212 {fy} {zl} create:creative_motor[facing=east]")
    op.run(f"setblock 213 {fy} {zl} create:shaft[axis=x]", 0.5)
    give_held("create:display_link")
    op.use_on(209, fy + 1, zl, 3)
    op.pump(0.6)
    op.use_on(213, fy, zl, 1)
    op.pump(0.8)
    placed = passed(op, f"if block 213 {fy + 1} {zl} create:display_link")
    t = ""
    for _ in range(5):
        op.pump(1.0)
        t = info(op, 209, fy + 1, zl)
        if "16 RPM" in t:
            break
    expect(placed and "16 RPM" in t, f"the display link writes the motor's speed on the board ({placed}, {t}, {info(op, 213, fy + 1, zl)})")
    op.run("clear CreateOp", 0.3)

    # 51. A train (two bogeys, a casing and controls, glued) is put together at station
    # Alpha, runs to station Beta on its schedule, and is taken apart there.
    zt = 270
    near(224, fy, zt - 4)
    op.run(f"fill 218 {fy} {zt - 1} 244 {fy + 3} {zt + 1} air")
    op.run(f"fill 220 {fy} {zt} 242 {fy} {zt} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zt} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zt} create:railway_casing")
    op.run(f"setblock 225 {fy + 1} {zt} create:controls[facing=east]")
    op.run(f"setblock 226 {fy + 1} {zt} create:small_bogey[facing=east]", 0.5)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zt, 2)
    op.pump(0.5)
    op.use_on(226, fy + 1, zt, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} name Alpha", 0.3)
    op.run(f"create station 238 {fy} {zt + 1} name Beta", 0.3)
    r = " ".join(op.run(f"create station 222 {fy} {zt + 1} assemble", 0.6))
    built = "a train is here" in r and passed(op, f"if block 223 {fy + 1} {zt} minecraft:air")
    op.run(f"create station 222 {fy} {zt + 1} schedule 0 Beta", 0.3)
    near(236, fy, zt - 4)
    there = ""
    for _ in range(15):
        op.pump(1.0)
        there = info(op, 238, fy, zt + 1)
        if "a train is here" in there:
            break
    op.pump(1.0)
    r2 = " ".join(op.run(f"create station 238 {fy} {zt + 1} apart", 0.8))
    landed = passed(op, f"if block 238 {fy + 1} {zt} create:small_bogey") and passed(op, f"if block 237 {fy + 1} {zt} create:controls")
    where = [x for x in range(226, 243) if passed(op, f"if block {x} {fy + 1} {zt} create:small_bogey", 0.2)]
    expect(built and "a train is here" in there and landed, f"a train runs from Alpha to Beta on its schedule ({built}, {r}, {there}, {landed}, {r2}, bogeys at {where})")

    # 52. A train signal with a redstone signal shows red and holds a train on its schedule
    # before it; without the signal the train goes on to its station.
    zs2 = 280
    near(224, fy, zs2 - 4)
    op.run(f"fill 218 {fy} {zs2 - 1} 244 {fy + 3} {zs2 + 2} air")
    op.run(f"fill 220 {fy} {zs2} 242 {fy} {zs2} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zs2 + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zs2 + 1} create:track_station")
    op.run(f"setblock 231 {fy} {zs2 + 1} create:track_signal[facing=north]")
    op.run(f"setblock 233 {fy} {zs2 - 1} create:track_observer")
    op.run(f"setblock 231 {fy} {zs2 + 2} minecraft:redstone_block")
    op.run(f"setblock 223 {fy + 1} {zs2} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zs2} create:controls[facing=east]")
    op.run(f"setblock 225 {fy + 1} {zs2} create:small_bogey[facing=east]", 0.5)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zs2, 2)
    op.pump(0.5)
    op.use_on(225, fy + 1, zs2, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zs2 + 1} name Gamma", 0.3)
    op.run(f"create station 238 {fy} {zs2 + 1} name Delta", 0.3)
    op.run(f"create station 222 {fy} {zs2 + 1} assemble", 0.5)
    op.run(f"create station 222 {fy} {zs2 + 1} schedule 0 Delta", 0.3)
    near(232, fy, zs2 - 4)
    op.pump(7.0)
    sig = info(op, 231, fy, zs2 + 1)
    held = "red" in sig and "no train" in info(op, 238, fy, zs2 + 1)
    watched = info(op, 233, fy, zs2 - 1)
    op.run(f"setblock 231 {fy} {zs2 + 2} minecraft:air", 0.3)
    there = ""
    for _ in range(12):
        op.pump(1.0)
        there = info(op, 238, fy, zs2 + 1)
        if "a train is here" in there:
            break
    op.pump(1.0)
    op.run(f"create station 238 {fy} {zs2 + 1} apart", 0.6)
    expect(held and "a train is here" in there, f"a red signal holds the train, then lets it go ({held}, {sig}, {there})")
    passing = ""
    op.run(f"create station 238 {fy} {zs2 + 1} assemble", 0.5)
    op.run(f"create station 238 {fy} {zs2 + 1} schedule 0 Gamma", 0.3)
    for _ in range(14):
        op.pump(0.5)
        passing = info(op, 233, fy, zs2 - 1)
        if "a train is over it" in passing:
            break
    op.pump(8.0)
    op.run(f"create station 222 {fy} {zs2 + 1} apart", 0.6)
    expect("no train" in watched and "a train is over it" in passing, f"a track observer sees a train pass ({watched}, {passing})")

    # 53. A powered sticker sticks out and holds the stone on its face: a piston pushes
    # the sticker and takes the stone along.
    zk = 320
    near(101, fy, zk - 3)
    op.run(f"fill 96 {fy} {zk - 2} 108 {fy + 3} {zk + 2} air")
    op.run(f"fill 97 {fy} {zk} 99 {fy} {zk} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 100 {fy} {zk} create:mechanical_piston[facing=east]")
    op.run(f"setblock 101 {fy} {zk} create:sticker[facing=up]")
    op.run(f"setblock 101 {fy + 1} {zk} minecraft:stone", 0.3)
    op.run(f"setblock 101 {fy} {zk + 1} minecraft:redstone_block", 1.0)
    stuck_out = passed(op, f"if block 101 {fy} {zk} create:sticker[extended=true]")
    op.run(f"setblock 100 {fy} {zk - 1} create:creative_motor[facing=south]")
    moved = False
    for _ in range(8):
        op.pump(1.5)
        moved = passed(op, f"if block 104 {fy + 1} {zk} minecraft:stone") or passed(op, f"if block 104 {fy + 1} {zk} minecraft:stone")
        if moved or passed(op, f"if block 101 {fy} {zk} minecraft:air") and passed(op, f"if block 101 {fy + 1} {zk} minecraft:stone"):
            break
    if not moved and passed(op, f"if block 101 {fy} {zk} create:sticker"):
        op.run(f"setblock 100 {fy} {zk - 1} air")
        op.run(f"setblock 100 {fy} {zk + 1} create:creative_motor[facing=north]")
        for _ in range(8):
            op.pump(1.5)
            moved = passed(op, f"if block 104 {fy + 1} {zk} minecraft:stone")
            if moved:
                break
    expect(stuck_out and moved, f"a powered sticker takes the stone on its face along ({stuck_out}, {moved}, {info(op, 100, fy, zk)})")

    # 54. The potato cannon fires a potato from the inventory; landing on farmland it
    # plants potatoes.
    zc = 340
    near(100, fy, zc)
    op.run(f"fill 96 {fy} {zc - 2} 104 {fy + 4} {zc + 8} air")
    op.run(f"fill 96 {fy - 1} {zc - 2} 104 {fy - 1} {zc + 8} minecraft:stone")
    op.run(f"fill 99 {fy - 1} {zc + 3} 101 {fy - 1} {zc + 6} minecraft:farmland")
    near(100, fy, zc)
    give_held("create:potato_cannon")
    op.run("give CreateOp minecraft:potato 2", 0.5)
    yaw, pitch = op.look_at(100.5, fy - 0.1, zc + 4.5)
    op.use_item(yaw, pitch)
    planted = False
    for _ in range(6):
        op.pump(0.5)
        planted = any(passed(op, f"if block 100 {fy} {zc + dz} minecraft:potatoes") for dz in (3, 4, 5, 6))
        if planted:
            break
    used = not passed(op, "if entity @a[name=CreateOp,nbt={Inventory:[{id:\"minecraft:potato\",count:2}]}]")
    expect(planted, f"the potato cannon plants a potato on farmland ({planted}, {used})")

    # 55. A wand of symmetry: its mirror goes beside the block it is used on, and a block
    # placed near it is placed on the mirror's other side too; broken, both go.
    zw = 360
    near(100, fy, zw - 5)
    op.run(f"fill 96 {fy} {zw - 6} 104 {fy + 4} {zw + 6} air")
    op.run(f"fill 96 {fy - 1} {zw - 6} 104 {fy - 1} {zw + 6} minecraft:stone")
    near(100, fy, zw - 5)
    op.run("gamemode creative CreateOp", 0.3)
    give_held("create:wand_of_symmetry")
    op.use_on(100, fy - 1, zw, 1)
    op.pump(0.6)
    op.run("give CreateOp minecraft:oak_planks 8", 0.4)
    op.send(54, struct.pack('>h', 1))
    op.pump(0.3)
    op.use_on(100, fy - 1, zw - 2, 1)
    op.pump(0.8)
    one = passed(op, f"if block 100 {fy} {zw - 2} minecraft:oak_planks")
    other = passed(op, f"if block 100 {fy} {zw + 2} minecraft:oak_planks")
    op.dig(100, fy, zw - 2)
    op.pump(0.8)
    gone = passed(op, f"if block 100 {fy} {zw + 2} minecraft:air")
    op.run("gamemode survival CreateOp", 0.3)
    expect(one and other and gone, f"the wand of symmetry mirrors placing and breaking ({one}, {other}, {gone})")

    # 56. A backtank set down on a creative motor fills with air while it turns.
    zb = 380
    near(100, fy, zb - 3)
    op.run(f"fill 98 {fy} {zb - 1} 102 {fy + 3} {zb + 1} air")
    op.run(f"setblock 100 {fy} {zb} create:creative_motor[facing=up]", 0.5)
    give_held("create:copper_backtank")
    op.use_on(100, fy, zb, 1)
    op.pump(1.0)
    placed = passed(op, f"if block 100 {fy + 1} {zb} create:copper_backtank_block")
    import re as _re
    air = 0
    for _ in range(8):
        op.pump(1.0)
        m = _re.search(r"air §f(\d+)", info(op, 100, fy + 1, zb))
        air = int(m.group(1)) if m else 0
        if air >= 5:
            break
    expect(placed and air >= 5, f"a turning backtank fills with air ({placed}, {air}, {info(op, 100, fy + 1, zb)})")

    # 57. A linked controller with its sneak button bound to a link's frequency: turned
    # on, sneaking powers the receiving link (and its lamp); letting go turns it off.
    zl = 400
    near(100, fy, zl - 3)
    op.run(f"fill 98 {fy} {zl - 1} 103 {fy + 2} {zl + 1} air")
    op.run(f"setblock 100 {fy} {zl} create:redstone_link[facing=north]")
    op.run(f"setblock 101 {fy} {zl} minecraft:redstone_lamp", 0.3)
    give_held("minecraft:emerald")
    op.use_on(100, fy, zl, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.sneak(True)
    op.use_on(100, fy, zl, 2)
    op.pump(0.5)
    op.sneak(False)
    op.pump(0.3)
    give_held("create:linked_controller")
    op.run(f"create controller bind 5 100 {fy} {zl}", 0.5)
    op.use_item(0, 0)
    op.pump(0.5)
    op.sneak(True)
    op.pump(1.0)
    lit = passed(op, f"if block 101 {fy} {zl} minecraft:redstone_lamp[lit=true]")
    op.sneak(False)
    op.pump(1.0)
    off = passed(op, f"if block 101 {fy} {zl} minecraft:redstone_lamp[lit=false]")
    expect(lit and off, f"the linked controller sends while its button is held ({lit}, {off}, {info(op, 100, fy, zl)})")

    # 58. A list filter set to block coal, put on a smart chute: the chute passes a
    # chest's iron and gold but leaves the coal.
    zf = 420
    near(101, fy, zf)
    op.run(f"fill 99 {fy - 1} {zf - 1} 103 {fy + 2} {zf + 1} air")
    op.run(f"setblock 100 {fy - 1} {zf} chest")
    op.run(f"setblock 100 {fy} {zf} create:smart_chute", 0.5)
    give_held("create:filter")
    op.run("create filter deny minecraft:coal", 0.5)
    op.use_on(100, fy, zf, 5)
    op.pump(0.6)
    op.run("clear CreateOp", 0.3)
    shown = info(op, 100, fy, zf)
    op.run(f'setblock 100 {fy + 1} {zf} chest{{Items:[{{Slot:0b,id:"minecraft:coal",count:6}},{{Slot:1b,id:"minecraft:iron_ingot",count:4}},{{Slot:2b,id:"minecraft:gold_ingot",count:3}}]}}', 0.5)
    r = ""
    for _ in range(10):
        op.pump(1.0)
        r = "".join(op.run(f"data get block 100 {fy - 1} {zf} Items", 0.5))
        if "iron_ingot" in r and "gold_ingot" in r:
            break
    op.pump(1.0)
    r = "".join(op.run(f"data get block 100 {fy - 1} {zf} Items", 0.5))
    expect("iron_ingot" in r and "gold_ingot" in r and "coal" not in r and "anything but coal" in shown, f"a blacklist filter keeps the coal back ({shown}, {r})")

    # 58b. A clipboard copies the filter off that smart chute (sneaking) and pastes it
    # onto another.
    op.run(f"setblock 102 {fy} {zf} create:smart_chute", 0.5)
    near(101, fy, zf - 2)
    give_held("create:clipboard")
    op.sneak(True)
    op.use_on(100, fy, zf, 2)
    op.pump(0.6)
    op.sneak(False)
    op.pump(0.3)
    op.use_on(102, fy, zf, 2)
    op.pump(0.6)
    pasted = info(op, 102, fy, zf)
    op.run("clear CreateOp", 0.3)
    expect("anything but coal" in pasted, f"the clipboard copies and pastes a filter ({pasted})")

    # 59. Holding an extendo grip reaches 3 blocks further; putting it away takes that
    # back.
    give_held("create:extendo_grip")
    op.pump(1.0)
    far = "".join(op.run("attribute CreateOp minecraft:block_interaction_range get", 0.5))
    op.run("clear CreateOp", 0.3)
    op.pump(1.0)
    near_again = "".join(op.run("attribute CreateOp minecraft:block_interaction_range get", 0.5))
    expect("7.5" in far and "4.5" in near_again, f"the extendo grip adds 3 blocks of reach ({far} / {near_again})")

    # 60. A toolbox: sneaking and pressing the swap-hands key near it puts the held item
    # back into it.
    zt = 440
    near(100, fy, zt - 3)
    op.run(f"fill 98 {fy} {zt - 1} 102 {fy + 2} {zt + 1} air")
    op.run(f"setblock 100 {fy} {zt} create:brown_toolbox", 0.5)
    give_held("minecraft:iron_pickaxe")
    op.sneak(True)
    op.pump(0.3)
    op.send(41, javabot.vi(8) + javabot.pos_long(0, 0, 0) + bytes([0]) + javabot.vi(0))
    op.pump(0.8)
    op.sneak(False)
    r = "".join(op.run(f"data get block 100 {fy} {zt} Items", 0.5))
    expect("iron_pickaxe" in r, f"the held tool goes back into the toolbox ({r})")

    # 61. Schematics: the quill saves a stone with planks on it, the table's choice writes
    # it on an empty schematic, set down beside it and loaded into a schematicannon with a
    # chest of stone, planks and gunpowder, the cannon builds it.
    zs = 460
    near(102, fy, zs - 3)
    op.run(f"fill 98 {fy} {zs - 2} 110 {fy + 3} {zs + 4} air")
    op.run(f"setblock 100 {fy} {zs} minecraft:stone")
    op.run(f"setblock 100 {fy + 1} {zs} minecraft:oak_planks", 0.3)
    give_held("create:schematic_and_quill")
    op.use_on(100, fy, zs, 2)
    op.pump(0.5)
    op.use_on(100, fy + 1, zs, 2)
    op.pump(0.5)
    saved = "".join(op.run("create schematic save hut", 0.5))
    give_held("create:empty_schematic")
    written = "".join(op.run("create schematic write hut", 0.5))
    op.pump(0.3)
    op.use_on(106, fy - 1, zs, 1)
    op.pump(0.5)
    op.run(f"setblock 104 {fy} {zs + 2} create:schematicannon")
    op.run(f'setblock 104 {fy} {zs + 3} chest{{Items:[{{Slot:0b,id:"minecraft:stone",count:2}},{{Slot:1b,id:"minecraft:oak_planks",count:2}},{{Slot:2b,id:"minecraft:gunpowder",count:1}}]}}', 0.5)
    op.use_on(104, fy, zs + 2, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.use_on(104, fy, zs + 2, 2)
    built = False
    for _ in range(10):
        op.pump(0.5)
        built = passed(op, f"if block 106 {fy} {zs} minecraft:stone") and passed(op, f"if block 106 {fy + 1} {zs} minecraft:oak_planks")
        if built:
            break
    expect(built, f"the schematicannon builds the saved schematic ({saved}, {written}, {info(op, 104, fy, zs + 2)})")

    # 62. Palette blocks: cut granite bricks and an asurine pillar stand in the
    # world.
    zs = 600
    near(100, fy, zs)
    op.run(f"setblock 100 {fy} {zs + 4} create:cut_granite_bricks")
    op.run(f"setblock 101 {fy} {zs + 4} create:asurine_pillar[axis=x]", 0.3)
    pal = passed(op, f"if block 100 {fy} {zs + 4} create:cut_granite_bricks") and passed(op, f"if block 101 {fy} {zs + 4} create:asurine_pillar[axis=x]")
    expect(pal, f"palette blocks are placed ({pal})")

    # 63. Windows and framed glass stand in the world.
    op.run(f"setblock 102 {fy} {zs + 4} create:oak_window")
    op.run(f"setblock 103 {fy} {zs + 4} create:tiled_glass", 0.3)
    win = passed(op, f"if block 102 {fy} {zs + 4} create:oak_window") and passed(op, f"if block 103 {fy} {zs + 4} create:tiled_glass")
    expect(win, f"windows are placed ({win})")

    # 64. A large water wheel puts its structure down around it, and goes when a piece of
    # the structure is broken.
    zw = 470
    near(100, fy, zw - 4)
    op.run(f"fill 96 {fy} {zw - 2} 104 {fy + 4} {zw + 2} air")
    op.run(f"setblock 100 {fy + 1} {zw} create:large_water_wheel[axis=z]", 1.0)
    ring = passed(op, f"if block 99 {fy} {zw} create:water_wheel_structure") and passed(op, f"if block 101 {fy + 2} {zw} create:water_wheel_structure")
    expect(ring, f"the large water wheel puts down its structure ({ring})")
    op.run("gamemode creative CreateOp", 0.3)
    op.look_at(101.5, fy + 2.5, zw + 0.5)
    op.dig(101, fy + 2, zw)
    op.pump(0.8)
    op.run("gamemode survival CreateOp", 0.3)
    gone = passed(op, f"if block 100 {fy + 1} {zw} minecraft:air") and passed(op, f"if block 99 {fy} {zw} minecraft:air")
    expect(gone, f"breaking its structure breaks the wheel ({gone})")

    # 65. The vertical gearbox's item puts a gearbox down on its side.
    zv = 480
    near(100, fy, zv - 3)
    op.run(f"fill 98 {fy} {zv - 1} 102 {fy + 2} {zv + 1} air")
    op.run(f"setblock 100 {fy - 1} {zv} minecraft:stone", 0.3)
    give_held("create:vertical_gearbox")
    op.look_at(100.5, fy - 0.5, zv + 0.5)
    op.use_on(100, fy - 1, zv, 1)
    op.pump(0.8)
    vg = "".join(op.run(f"create info 100 {fy} {zv}", 0.4))
    expect("Gearbox" in vg and (passed(op, f"if block 100 {fy} {zv} create:gearbox[axis=x]") or passed(op, f"if block 100 {fy} {zv} create:gearbox[axis=z]")), f"the vertical gearbox lies on its side ({vg})")

    # 66. A desk bell rung by hand lights the lamp beside it.
    zb = 490
    near(100, fy, zb - 3)
    op.run(f"fill 98 {fy} {zb - 1} 103 {fy + 2} {zb + 1} air")
    op.run(f"setblock 100 {fy} {zb} create:desk_bell")
    op.run(f"setblock 101 {fy} {zb} minecraft:redstone_lamp", 0.4)
    give_held("minecraft:stick")
    op.run("clear CreateOp", 0.3)
    op.use_on(100, fy, zb, 1)
    op.pump(0.3)
    bell = passed(op, f"if block 101 {fy} {zb} minecraft:redstone_lamp[lit=true]", 0.1)
    expect(bell, f"the desk bell gives a pulse ({bell})")

    # 67. A placard holds an item; the same item used on it lights the lamp, another does
    # not.
    zp = 500
    near(100, fy, zp - 3)
    op.run(f"fill 98 {fy} {zp - 1} 103 {fy + 2} {zp + 1} air")
    op.run(f"setblock 100 {fy} {zp} create:placard")
    op.run(f"setblock 101 {fy} {zp} minecraft:redstone_lamp", 0.4)
    give_held("minecraft:iron_ingot", 3)
    op.use_on(100, fy, zp, 1)
    op.pump(0.6)
    give_held("minecraft:dirt")
    op.use_on(100, fy, zp, 1)
    op.pump(0.4)
    wrong = passed(op, f"if block 101 {fy} {zp} minecraft:redstone_lamp[lit=true]", 0.1)
    give_held("minecraft:iron_ingot")
    op.use_on(100, fy, zp, 1)
    op.pump(0.3)
    right = passed(op, f"if block 101 {fy} {zp} minecraft:redstone_lamp[lit=true]", 0.1)
    expect(right and not wrong, f"the placard answers its own item only (right {right}, wrong {wrong})")

    # 68. An item hatch on a chest puts the held stack into it.
    zh = 510
    near(100, fy, zh - 3)
    op.run(f"fill 98 {fy} {zh - 1} 103 {fy + 2} {zh + 1} air")
    op.run(f"setblock 100 {fy} {zh} minecraft:chest")
    op.run(f"setblock 100 {fy + 1} {zh} create:item_hatch", 0.4)
    give_held("minecraft:cobblestone", 5)
    op.use_on(100, fy + 1, zh, 2)
    op.pump(0.6)
    hatch = "".join(op.run(f"data get block 100 {fy} {zh} Items", 0.5))
    expect("cobblestone" in hatch, f"the item hatch fills the chest ({hatch})")

    # 69. Tree fertilizer grows a sapling into a tree at once.
    zf = 520
    near(100, fy, zf - 5)
    op.run(f"fill 95 {fy} {zf - 4} 105 {fy + 12} {zf + 4} air")
    op.run(f"setblock 100 {fy - 1} {zf} minecraft:grass_block")
    op.run(f"setblock 100 {fy} {zf} minecraft:birch_sapling", 0.4)
    give_held("create:tree_fertilizer")
    op.use_on(100, fy, zf, 1)
    op.pump(1.0)
    tree = passed(op, f"if block 100 {fy} {zf} minecraft:birch_log")
    expect(tree, f"tree fertilizer grows the tree ({tree})")

    # 70. A turning mysterious cuckoo clock's show ends with a bang that takes it away.
    zc = 530
    near(100, fy, zc - 5)
    op.run(f"fill 97 {fy} {zc - 2} 103 {fy + 2} {zc + 2} air")
    op.run(f"setblock 100 {fy} {zc} create:mysterious_cuckoo_clock")
    op.run(f"setblock 100 {fy} {zc + 1} create:creative_motor[facing=north]", 0.8)
    clock = "".join(op.run(f"create info 100 {fy} {zc}", 0.4))
    op.run(f"create clock show 100 {fy} {zc}", 3.5)
    boom = passed(op, f"if block 100 {fy} {zc} minecraft:air")
    expect("RPM" in clock and boom, f"the mysterious clock's surprise goes off ({clock}, gone {boom})")

    # 71. A peculiar bell over soul fire turns haunted.
    zq = 540
    near(100, fy, zq - 3)
    op.run(f"fill 98 {fy} {zq - 1} 102 {fy + 2} {zq + 1} air")
    op.run(f"setblock 100 {fy - 1} {zq} minecraft:soul_soil")
    op.run(f"setblock 100 {fy} {zq} minecraft:soul_fire")
    op.run(f"setblock 100 {fy + 1} {zq} create:peculiar_bell", 0.6)
    haunted = passed(op, f"if block 100 {fy + 1} {zq} create:haunted_bell")
    expect(haunted, f"the peculiar bell over soul fire is haunted ({haunted})")

    # 72. A packager packs the chest behind it into an addressed package on a redstone
    # pulse and puts it in the chest in front; opening the package gives the items back.
    zk = 550
    near(100, fy, zk - 4)
    op.run(f"fill 97 {fy} {zk - 2} 104 {fy + 2} {zk + 2} air")
    op.run(f"setblock 99 {fy} {zk} minecraft:chest")
    op.run(f"setblock 100 {fy} {zk} create:packager[facing=east]")
    op.run(f"setblock 101 {fy} {zk} minecraft:chest", 0.4)
    op.run(f"item replace block 99 {fy} {zk} container.0 with minecraft:diamond 5")
    op.run(f"item replace block 99 {fy} {zk} container.1 with minecraft:emerald 3", 0.3)
    op.run(f"create address 100 {fy} {zk} Storage", 0.3)
    op.run(f"setblock 100 {fy + 1} {zk} minecraft:redstone_block", 1.0)
    boxed = "".join(op.run(f"data get block 101 {fy} {zk} Items", 0.5))
    empty = "".join(op.run(f"data get block 99 {fy} {zk} Items", 0.5))
    pinfo = "".join(op.run(f"create info 100 {fy} {zk}", 0.4))
    expect("cardboard_package" in boxed and "diamond" not in empty and "Storage" in pinfo, f"the packager packs the chest ({boxed} / {empty} / {pinfo})")
    op.run("clear CreateOp", 0.3)
    op.run(f"item replace entity CreateOp hotbar.0 from block 101 {fy} {zk} container.0", 0.4)
    op.send(54, struct.pack('>h', 0)); op.pump(0.3)
    # Used without sneaking, a package is thrown: it lands a few blocks away.
    op.use_item(0, 0)
    op.pump(1.5)
    flew = passed(op, "if entity @e[type=item,distance=2.5..12,nbt={Item:{components:{\"minecraft:item_model\":\"create:cardboard_package\"}}}]")
    held = "cardboard" in "".join(op.run("data get entity CreateOp Inventory", 0.4))
    expect(flew and not held, f"a package used in the air is thrown ({flew}, {held})")
    op.run("kill @e[type=item]", 0.3)
    op.run(f"item replace entity CreateOp hotbar.0 from block 101 {fy} {zk} container.0", 0.4)
    op.sneak(True)
    op.pump(0.3)
    op.use_item(0, 0)
    op.pump(0.8)
    op.sneak(False)
    got = "".join(op.run("clear CreateOp minecraft:diamond 0", 0.4))
    expect("5" in got, f"opening the package gives its items ({got})")

    # 73. A redstone requester on the same network as a stock link orders diamonds: the
    # packager under the link packs three into a package addressed to the requester.
    import re as _re
    zl = 560
    near(100, fy, zl - 4)
    op.run(f"fill 97 {fy} {zl - 2} 106 {fy + 2} {zl + 2} air")
    op.run(f"setblock 99 {fy} {zl} minecraft:chest")
    op.run(f"setblock 100 {fy} {zl} create:packager[facing=east]")
    op.run(f"setblock 101 {fy} {zl} minecraft:chest")
    op.run(f"setblock 100 {fy + 1} {zl} create:stock_link", 0.4)
    op.run(f"item replace block 99 {fy} {zl} container.0 with minecraft:diamond 10", 0.3)
    linfo = "".join(op.run(f"create info 100 {fy + 1} {zl}", 0.4))
    net = (_re.search(r"#(\d+)", linfo) or [None, "0"])[1]
    op.run(f"setblock 104 {fy} {zl} create:redstone_requester", 0.4)
    op.run(f"create network 104 {fy} {zl} {net}")
    op.run(f"create requester 104 {fy} {zl} diamond*3")
    op.run(f"create address 104 {fy} {zl} Home", 0.3)
    op.run(f"setblock 105 {fy} {zl} minecraft:redstone_block", 1.2)
    got = "".join(op.run(f"data get block 101 {fy} {zl} Items", 0.5))
    left = "".join(op.run(f"data get block 99 {fy} {zl} Items", 0.5))
    expect("Home" in got and "diamond x3" in got and "count: 7" in left, f"the requester's order is packed and sent ({linfo} / {got} / {left})")

    # 74. Chains join two chain conveyors (the far one turns too); a packager feeds a
    # package addressed "Dock" into a frogport, which sends it along the chain to the
    # frogport called Dock, and that one puts it in the chest under it.
    zc = 680
    near(112, fy, zc - 4)
    op.run(f"fill 106 {fy} {zc - 2} 118 {fy + 3} {zc + 6} air")
    op.run(f"setblock 110 {fy} {zc} create:creative_motor[facing=up]")
    op.run(f"setblock 110 {fy + 1} {zc} create:chain_conveyor")
    op.run(f"setblock 114 {fy + 1} {zc} create:chain_conveyor", 0.4)
    joined = "".join(op.run(f"create chain 110 {fy + 1} {zc} 114 {fy + 1} {zc}", 0.8))
    far = "".join(op.run(f"create info 114 {fy + 1} {zc}", 0.4))
    expect("Connected" in joined and "RPM" in far and " 0 RPM" not in far, f"chains join the conveyors and the far one turns ({joined} / {far})")
    op.run(f"setblock 110 {fy + 1} {zc + 2} create:package_frogport")
    op.run(f"setblock 114 {fy} {zc + 2} minecraft:chest")
    op.run(f"setblock 114 {fy + 1} {zc + 2} create:package_frogport", 0.4)
    op.run(f"create address 114 {fy + 1} {zc + 2} Dock")
    op.run(f"setblock 110 {fy + 1} {zc + 4} minecraft:chest")
    op.run(f"setblock 110 {fy + 1} {zc + 3} create:packager[facing=north]", 0.4)
    op.run(f"create address 110 {fy + 1} {zc + 3} Dock")
    op.run(f"item replace block 110 {fy + 1} {zc + 4} container.0 with minecraft:emerald 5", 0.3)
    op.run(f"setblock 111 {fy + 1} {zc + 3} minecraft:redstone_block", 12)
    got = "".join(op.run(f"data get block 114 {fy} {zc + 2} Items", 0.5))
    finfo = "".join(op.run(f"create info 110 {fy + 1} {zc + 2}", 0.4))
    expect("Dock" in got and "emerald" in got, f"the package rides the chain to the Dock frogport's chest ({got} / {finfo})")

    # 75. A nozzle on a turning fan blows an armor stand away from it.
    import re as _re
    zn = 720
    near(112, fy, zn - 4)
    op.run(f"fill 108 {fy} {zn - 3} 120 {fy + 3} {zn + 3} air")
    op.run(f"setblock 110 {fy} {zn} create:creative_motor[facing=east]")
    op.run(f"setblock 111 {fy} {zn} create:encased_fan[facing=east]")
    op.run(f"setblock 112 {fy} {zn} create:nozzle[facing=east]", 0.4)
    op.run(f"summon armor_stand 115.5 {fy} {zn}.5 {{Tags:[\"nz\"]}}", 3.5)
    pos = "".join(op.run("data get entity @e[type=armor_stand,tag=nz,limit=1] Pos", 0.4))
    m = _re.search(r"\[([-\d.]+)d", pos)
    px = float(m[1]) if m else 0.0
    op.run("kill @e[type=armor_stand,tag=nz]")
    expect(px > 116.0, f"the nozzle blows the armor stand away ({pos})")

    # 76. Two portable storage interfaces facing each other: what a chute drops into one
    # goes into the chest behind the other.
    zp = 740
    near(112, fy, zp - 4)
    op.run(f"fill 108 {fy} {zp - 2} 116 {fy + 3} {zp + 2} air")
    op.run(f"setblock 111 {fy} {zp} create:portable_storage_interface[facing=east]")
    op.run(f"setblock 112 {fy} {zp} create:portable_storage_interface[facing=west]")
    op.run(f"setblock 113 {fy} {zp} minecraft:chest", 0.4)
    pinfo = "".join(op.run(f"create info 111 {fy} {zp}", 0.4))
    op.run(f"setblock 111 {fy + 1} {zp} create:chute", 0.4)
    op.run(f'setblock 111 {fy + 2} {zp} chest{{Items:[{{Slot:0b,id:"minecraft:iron_ingot",count:8}}]}}', 4)
    got = "".join(op.run(f"data get block 113 {fy} {zp} Items", 0.5))
    expect("engaged" in pinfo and "iron_ingot" in got, f"the interfaces pass the ingots to the far chest ({pinfo} / {got})")

    # 77. An attribute filter set to "can be washed" on a smart chute passes the gravel and
    # sand from a chest but not the iron.
    za = 760
    near(101, fy, za)
    op.run(f"fill 99 {fy - 1} {za - 1} 103 {fy + 2} {za + 1} air")
    op.run(f"setblock 100 {fy - 1} {za} chest")
    op.run(f"setblock 100 {fy} {za} create:smart_chute", 0.5)
    give_held("create:attribute_filter")
    op.run("create attributes any washable", 0.5)
    op.use_on(100, fy, za, 5)
    op.pump(0.6)
    op.run("clear CreateOp", 0.3)
    shown = info(op, 100, fy, za)
    op.run(f'setblock 100 {fy + 1} {za} chest{{Items:[{{Slot:0b,id:"minecraft:gravel",count:3}},{{Slot:1b,id:"minecraft:iron_ingot",count:4}},{{Slot:2b,id:"minecraft:sand",count:2}}]}}', 0.5)
    r = ""
    for _ in range(10):
        op.pump(1.0)
        r = "".join(op.run(f"data get block 100 {fy - 1} {za} Items", 0.5))
        if "gravel" in r and "sand" in r:
            break
    op.pump(1.0)
    r = "".join(op.run(f"data get block 100 {fy - 1} {za} Items", 0.5))
    expect("gravel" in r and "sand" in r and "iron" not in r and "washed" in shown, f"the attribute filter passes only washable items ({shown}, {r})")

    # 78. A piston pushes a mechanical roller: it crushes the stones in the two blocks of
    # its way and rolls on.
    zr = 780
    near(152, fy, zr - 4)
    op.run(f"fill 146 {fy} {zr - 1} 156 {fy + 2} {zr + 1} air")
    op.run(f"fill 146 {fy - 1} {zr - 1} 156 {fy - 1} {zr + 1} minecraft:stone")
    op.run(f"fill 147 {fy} {zr} 149 {fy} {zr} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 150 {fy} {zr} create:mechanical_piston[facing=east]")
    op.run(f"setblock 151 {fy} {zr} create:mechanical_roller[facing=east]", 0.3)
    op.run(f"setblock 153 {fy} {zr} minecraft:cobblestone")
    op.run(f"setblock 153 {fy + 1} {zr} minecraft:cobblestone", 0.3)
    rolled = False
    for side in (-1, 1):
        op.run(f"setblock 150 {fy} {zr - 1} air")
        op.run(f"setblock 150 {fy} {zr + 1} air", 0.3)
        op.run(f"setblock 150 {fy} {zr + side} create:creative_motor[facing={'south' if side < 0 else 'north'}]")
        for _ in range(6):
            op.pump(1.5)
            rolled = passed(op, f"if block 154 {fy} {zr} create:mechanical_roller[facing=east]")
            if rolled:
                break
        if rolled or passed(op, f"if block 151 {fy} {zr} create:mechanical_piston_head") or passed(op, f"if block 151 {fy} {zr} create:piston_extension_pole"):
            break
    crushed = passed(op, f"if block 153 {fy + 1} {zr} minecraft:air")
    expect(rolled and crushed, f"the roller crushes its way through ({rolled}, {crushed})")

    # 79. Postboxes: a packager feeds a package addressed "Depot" into a postbox by
    # station Alpha; a train stopping at Alpha takes it on and leaves it at station Beta's
    # postbox called Depot, which puts it in the chest under it.
    zq = 800
    near(224, fy, zq - 4)
    op.run(f"fill 218 {fy} {zq - 1} 244 {fy + 3} {zq + 5} air")
    op.run(f"fill 220 {fy} {zq} 242 {fy} {zq} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zq + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zq + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zq} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zq} create:railway_casing")
    op.run(f"setblock 225 {fy + 1} {zq} create:controls[facing=east]")
    op.run(f"setblock 226 {fy + 1} {zq} create:small_bogey[facing=east]", 0.5)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zq, 2)
    op.pump(0.5)
    op.use_on(226, fy + 1, zq, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zq + 1} name Gamma2", 0.3)
    op.run(f"create station 238 {fy} {zq + 1} name Delta2", 0.3)
    op.run(f"setblock 222 {fy} {zq + 3} create:white_postbox[facing=north]")
    op.run(f"setblock 222 {fy} {zq + 5} minecraft:chest")
    op.run(f"setblock 222 {fy} {zq + 4} create:packager[facing=north]", 0.4)
    op.run(f"create address 222 {fy} {zq + 4} Depot")
    op.run(f"item replace block 222 {fy} {zq + 5} container.0 with minecraft:lapis_lazuli 6", 0.3)
    op.run(f"setblock 223 {fy} {zq + 4} minecraft:redstone_block", 1.0)
    op.run(f"setblock 238 {fy - 1} {zq + 3} minecraft:chest")
    op.run(f"setblock 238 {fy} {zq + 3} create:red_postbox[facing=north]", 0.4)
    op.run(f"create address 238 {fy} {zq + 3} Depot")
    sent = info(op, 222, fy, zq + 3)
    op.run(f"create station 222 {fy} {zq + 1} assemble", 0.6)
    op.run(f"create station 222 {fy} {zq + 1} schedule 0 Gamma2,Delta2", 0.3)
    near(236, fy, zq - 4)
    got = ""
    for _ in range(20):
        op.pump(1.0)
        got = "".join(op.run(f"data get block 238 {fy - 1} {zq + 3} Items", 0.3))
        if "lapis" in got:
            break
    op.run(f"create station 222 {fy} {zq + 1} schedule 0 Gamma2", 0.3)
    expect("Depot" in got and "lapis" in got, f"a train carries the package between the postboxes ({sent} / {got})")

    # 80. A pulse extender set to 2 seconds keeps the lamp in front lit after its input
    # goes, then lets it go out.
    zd2 = 820
    near(120, fy, zd2 - 4)
    op.run(f"fill 116 {fy} {zd2 - 2} 126 {fy + 2} {zd2 + 8} air")
    op.run(f"setblock 120 {fy} {zd2} create:pulse_extender[facing=east]")
    op.run(f"setblock 121 {fy} {zd2} minecraft:redstone_lamp", 0.4)
    op.run(f"create delay 120 {fy} {zd2} 40", 0.3)
    op.run(f"setblock 119 {fy} {zd2} minecraft:redstone_block", 0.6)
    on = passed(op, f"if block 121 {fy} {zd2} minecraft:redstone_lamp[lit=true]")
    op.run(f"setblock 119 {fy} {zd2} air", 0.8)
    held = passed(op, f"if block 121 {fy} {zd2} minecraft:redstone_lamp[lit=true]")
    op.pump(2.5)
    off = passed(op, f"if block 121 {fy} {zd2} minecraft:redstone_lamp[lit=false]")
    side = passed(op, f"if block 120 {fy} {zd2 + 1} minecraft:air")
    expect(on and held and off, f"the pulse extender holds the signal for its delay ({on}, {held}, {off}, {info(op, 120, fy, zd2)})")

    # 81. A powered latch: a signal at its back turns it on and it stays on; one at its
    # side turns it off. A toggle latch switches at each new signal.
    zl2 = zd2 + 4
    op.run(f"setblock 120 {fy} {zl2} create:powered_latch[facing=east]")
    op.run(f"setblock 121 {fy} {zl2} minecraft:redstone_lamp", 0.4)
    op.run(f"setblock 119 {fy} {zl2} minecraft:redstone_block", 0.5)
    op.run(f"setblock 119 {fy} {zl2} air", 0.6)
    latched = passed(op, f"if block 121 {fy} {zl2} minecraft:redstone_lamp[lit=true]")
    op.run(f"setblock 120 {fy} {zl2 - 1} minecraft:redstone_block", 0.5)
    op.run(f"setblock 120 {fy} {zl2 - 1} air", 0.6)
    reset = passed(op, f"if block 121 {fy} {zl2} minecraft:redstone_lamp[lit=false]")
    zt2 = zd2 + 7
    op.run(f"setblock 120 {fy} {zt2} create:powered_toggle_latch[facing=east]")
    op.run(f"setblock 121 {fy} {zt2} minecraft:redstone_lamp", 0.4)
    op.run(f"setblock 119 {fy} {zt2} minecraft:redstone_block", 0.5)
    op.run(f"setblock 119 {fy} {zt2} air", 0.6)
    t_on = passed(op, f"if block 121 {fy} {zt2} minecraft:redstone_lamp[lit=true]")
    op.run(f"setblock 119 {fy} {zt2} minecraft:redstone_block", 0.5)
    op.run(f"setblock 119 {fy} {zt2} air", 0.6)
    t_off = passed(op, f"if block 121 {fy} {zt2} minecraft:redstone_lamp[lit=false]")
    expect(latched and reset and t_on and t_off, f"latches set, reset and toggle ({latched}, {reset}, {t_on}, {t_off})")

    # 82. Two rose quartz lamps side by side: a signal lights one and the other goes out.
    zq2 = 840
    near(120, fy, zq2 - 4)
    op.run(f"fill 116 {fy} {zq2 - 2} 126 {fy + 2} {zq2 + 2} air")
    op.run(f"setblock 120 {fy} {zq2} create:rose_quartz_lamp")
    op.run(f"setblock 121 {fy} {zq2} create:rose_quartz_lamp", 0.4)
    op.run(f"setblock 119 {fy} {zq2} minecraft:redstone_block", 0.8)
    a_lit = passed(op, f"if block 120 {fy} {zq2} create:rose_quartz_lamp_lit") and passed(op, f"if block 121 {fy} {zq2} create:rose_quartz_lamp")
    op.run(f"setblock 119 {fy} {zq2} air", 0.4)
    op.run(f"setblock 122 {fy} {zq2} minecraft:redstone_block", 0.8)
    b_lit = passed(op, f"if block 121 {fy} {zq2} create:rose_quartz_lamp_lit") and passed(op, f"if block 120 {fy} {zq2} create:rose_quartz_lamp")
    expect(a_lit and b_lit, f"a rose quartz lamp lights and puts out the one joined to it ({a_lit}, {b_lit})")

    # 83. Contraption controls switched off ride in front of a roller: pushed into a
    # cobblestone, the roller leaves it be.
    zc2 = 860
    near(152, fy, zc2 - 4)
    op.run(f"fill 146 {fy} {zc2 - 1} 158 {fy + 2} {zc2 + 1} air")
    op.run(f"fill 146 {fy - 1} {zc2 - 1} 158 {fy - 1} {zc2 + 1} minecraft:stone")
    op.run(f"fill 147 {fy} {zc2} 149 {fy} {zc2} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 150 {fy} {zc2} create:mechanical_piston[facing=east]")
    op.run(f"setblock 151 {fy} {zc2} create:contraption_controls[facing=north]")
    op.run(f"setblock 152 {fy} {zc2} create:mechanical_roller[facing=east]", 0.3)
    op.run(f"setblock 154 {fy} {zc2} minecraft:cobblestone", 0.3)
    give_held("minecraft:stick")
    op.use_on(151, fy, zc2, 2)
    op.pump(0.6)
    off = passed(op, f"if block 151 {fy} {zc2} create:contraption_controls_off")
    op.run(f"setblock 150 {fy} {zc2 - 1} create:creative_motor[facing=south]")
    for _ in range(4):
        op.pump(1.5)
    if passed(op, f"if block 151 {fy} {zc2} create:mechanical_piston_head") or passed(op, f"if block 151 {fy} {zc2} create:piston_extension_pole"):
        pass
    else:
        op.run(f"setblock 150 {fy} {zc2 - 1} air")
        op.run(f"setblock 150 {fy} {zc2 + 1} create:creative_motor[facing=north]")
        for _ in range(4):
            op.pump(1.5)
    kept = passed(op, f"if block 154 {fy} {zc2} minecraft:cobblestone")
    moved = passed(op, f"if block 153 {fy} {zc2} create:mechanical_roller[facing=east]")
    where = [x for x in range(150, 156) if passed(op, f"if block {x} {fy} {zc2} create:mechanical_roller[facing=east]", 0.2)]
    expect(off and kept and moved, f"switched-off controls keep the roller idle ({off}, {kept}, {moved}, roller at {where}, {info(op, 150, fy, zc2)})")

    # 84. An order of ten stacks goes as two pieces; a repackager waits for both, then puts
    # the order back together, addressed anew.
    import re as _re
    zr2 = 880
    near(100, fy, zr2 - 4)
    op.run(f"fill 97 {fy} {zr2 - 2} 110 {fy + 2} {zr2 + 2} air")
    op.run(f"setblock 99 {fy} {zr2} minecraft:chest")
    op.run(f"setblock 100 {fy} {zr2} create:packager[facing=east]")
    op.run(f"setblock 101 {fy} {zr2} minecraft:chest")
    op.run(f"setblock 102 {fy} {zr2} create:repackager[facing=east]")
    op.run(f"setblock 103 {fy} {zr2} minecraft:chest")
    op.run(f"setblock 100 {fy + 1} {zr2} create:stock_link", 0.4)
    for i in range(10):
        op.run(f"item replace block 99 {fy} {zr2} container.{i} with minecraft:cobblestone 64", 0.1)
    linfo = "".join(op.run(f"create info 100 {fy + 1} {zr2}", 0.4))
    net = (_re.search(r"#(\d+)", linfo) or [None, "0"])[1]
    op.run(f"setblock 106 {fy} {zr2} create:redstone_requester", 0.4)
    op.run(f"create network 106 {fy} {zr2} {net}")
    op.run(f"create requester 106 {fy} {zr2} cobblestone*640")
    op.run(f"create address 106 {fy} {zr2} Mid")
    op.run(f"create address 102 {fy} {zr2} Out", 0.3)
    op.run(f"setblock 107 {fy} {zr2} minecraft:redstone_block", 1.5)
    mid = "".join(op.run(f"data get block 101 {fy} {zr2} Items", 0.5))
    op.run(f"setblock 102 {fy + 1} {zr2} minecraft:redstone_block", 1.5)
    out = "".join(op.run(f"data get block 103 {fy} {zr2} Items", 0.5))
    expect(mid.count("Mid") >= 2 and out.count("Out") >= 2 and "Mid" not in out, f"the repackager puts the split order back together ({mid[:300]} / {out[:300]})")

    # 85. A factory gauge on a packager wants ten iron in its chest: it orders them from its
    # network, which packs them addressed to the gauge's factory.
    import re as _re
    zg2 = 900
    near(100, fy, zg2 - 4)
    op.run(f"fill 97 {fy} {zg2 - 2} 110 {fy + 2} {zg2 + 4} air")
    op.run(f"setblock 99 {fy} {zg2} minecraft:chest")
    op.run(f"setblock 100 {fy} {zg2} create:packager[facing=east]")
    op.run(f"setblock 101 {fy} {zg2} minecraft:chest")
    op.run(f"setblock 100 {fy + 1} {zg2} create:stock_link", 0.4)
    op.run(f"item replace block 99 {fy} {zg2} container.0 with minecraft:iron_ingot 30", 0.3)
    linfo = "".join(op.run(f"create info 100 {fy + 1} {zg2}", 0.4))
    net = (_re.search(r"#(\d+)", linfo) or [None, "0"])[1]
    op.run(f"setblock 104 {fy} {zg2 + 3} minecraft:chest")
    op.run(f"setblock 105 {fy} {zg2 + 3} create:packager[facing=east]")
    op.run(f"setblock 105 {fy + 1} {zg2 + 3} create:factory_gauge[facing=up]", 0.4)
    op.run(f"create network 105 {fy + 1} {zg2 + 3} {net}")
    op.run(f"create address 105 {fy + 1} {zg2 + 3} Factory")
    op.run(f"create gauge 105 {fy + 1} {zg2 + 3} iron_ingot*10", 2.5)
    got = "".join(op.run(f"data get block 101 {fy} {zg2} Items", 0.5))
    ginfo = info(op, 105, fy + 1, zg2 + 3)
    expect("Factory" in got and "iron ingot x10" in got, f"the gauge orders what its chest lacks ({got[:300]} / {ginfo})")

    # 86. A shop: a table cloth sells two diamonds for three gold. Bought, the gold goes into
    # the chest by the stock ticker and the diamonds are sent to the ticker's address.
    import re as _re
    zs3 = 920
    near(100, fy, zs3 - 4)
    op.run(f"fill 97 {fy} {zs3 - 2} 110 {fy + 2} {zs3 + 4} air")
    op.run(f"setblock 99 {fy} {zs3} minecraft:chest")
    op.run(f"setblock 100 {fy} {zs3} create:packager[facing=east]")
    op.run(f"setblock 101 {fy} {zs3} minecraft:chest")
    op.run(f"setblock 100 {fy + 1} {zs3} create:stock_link", 0.4)
    op.run(f"item replace block 99 {fy} {zs3} container.0 with minecraft:diamond 10", 0.3)
    linfo = "".join(op.run(f"create info 100 {fy + 1} {zs3}", 0.4))
    net = (_re.search(r"#(\d+)", linfo) or [None, "0"])[1]
    op.run(f"setblock 104 {fy} {zs3 + 2} create:stock_ticker", 0.4)
    op.run(f"setblock 104 {fy} {zs3 + 3} minecraft:chest")
    op.run(f"create network 104 {fy} {zs3 + 2} {net}")
    op.run(f"create address 104 {fy} {zs3 + 2} Counter")
    op.run(f"setblock 102 {fy} {zs3 + 2} create:red_table_cloth", 0.4)
    op.run(f"create shop 102 {fy} {zs3 + 2} diamond*2 gold_ingot*3", 0.3)
    near(102, fy, zs3)
    give_held("minecraft:gold_ingot", 5)
    op.use_on(102, fy, zs3 + 2, 1)
    op.pump(1.5)
    got = "".join(op.run(f"data get block 101 {fy} {zs3} Items", 0.5))
    paid = "".join(op.run(f"data get block 104 {fy} {zs3 + 3} Items", 0.5))
    left = any("Found 2" in x for x in op.run("clear CreateOp minecraft:gold_ingot 0", 0.5))
    expect("Counter" in got and "diamond x2" in got and "count: 3" in paid and left, f"the shop takes the gold and sends the diamonds ({got[:250]} / {paid} / {left} / {info(op, 102, fy, zs3 + 2)})")

    # 91. Shopping lists: an empty hand on the cloth twice puts two lots on a list, and the
    # list used on the stock ticker pays six gold and sends four diamonds.
    op.run("clear CreateOp", 0.3)
    op.send(54, struct.pack(">h", 0)); op.pump(0.3)
    op.use_on(102, fy, zs3 + 2, 1)
    op.pump(0.6)
    op.use_on(102, fy, zs3 + 2, 1)
    op.pump(0.6)
    inv = "".join(op.run("data get entity CreateOp Inventory", 0.5))
    listed = "shopping_list" in inv and "4 diamond" in inv
    op.run("give CreateOp minecraft:gold_ingot 6", 0.4)
    near(104, fy, zs3)
    op.use_on(104, fy, zs3 + 2, 1)
    op.pump(1.5)
    got = "".join(op.run(f"data get block 101 {fy} {zs3} Items", 0.5))
    paid = "".join(op.run(f"data get block 104 {fy} {zs3 + 3} Items", 0.5))
    inv = "".join(op.run("data get entity CreateOp Inventory", 0.5))
    expect(listed and "diamond x4" in got and "count: 9" in paid and "shopping_list" not in inv and "gold" not in inv,
           f"a shopping list checked out at the ticker pays and orders ({listed} / {got[:300]} / {paid} / {inv[:200]})")

    # 87. Copper shingles: an axe scrapes exposed ones back to fresh copper, honeycomb waxes
    # them, and an axe takes the wax off.
    zk = 940
    near(100, fy, zk - 2)
    op.run(f"fill 98 {fy} {zk - 1} 103 {fy + 2} {zk + 1} air")
    op.run(f"setblock 100 {fy} {zk} create:exposed_copper_shingles", 0.4)
    give_held("minecraft:iron_axe")
    op.use_on(100, fy, zk, 2)
    op.pump(0.6)
    scraped = passed(op, f"if block 100 {fy} {zk} create:copper_shingles")
    give_held("minecraft:honeycomb", 2)
    op.use_on(100, fy, zk, 2)
    op.pump(0.6)
    waxed = passed(op, f"if block 100 {fy} {zk} create:waxed_copper_shingles")
    give_held("minecraft:iron_axe")
    op.use_on(100, fy, zk, 2)
    op.pump(0.6)
    unwaxed = passed(op, f"if block 100 {fy} {zk} create:copper_shingles")
    expect(scraped and waxed and unwaxed, f"copper shingles scrape, wax and unwax ({scraped}, {waxed}, {unwaxed})")

    # 88. An item hatch given a filter for iron: sneaking at it puts the iron from the
    # inventory into the chest behind, and keeps the dirt.
    zh2 = 960
    near(100, fy, zh2 - 2)
    op.run(f"fill 98 {fy} {zh2 - 1} 103 {fy + 2} {zh2 + 2} air")
    op.run(f"setblock 100 {fy} {zh2 + 1} minecraft:chest")
    op.run(f"setblock 100 {fy} {zh2} create:item_hatch", 0.4)
    give_held("create:filter")
    op.run("create filter allow minecraft:iron_ingot", 0.5)
    op.use_on(100, fy, zh2, 2)
    op.pump(0.6)
    shown = info(op, 100, fy, zh2)
    op.run("clear CreateOp", 0.3)
    op.run("item replace entity CreateOp inventory.0 with minecraft:iron_ingot 7")
    op.run("item replace entity CreateOp inventory.1 with minecraft:dirt 5", 0.4)
    op.sneak(True)
    op.pump(0.3)
    op.use_on(100, fy, zh2, 2)
    op.pump(0.6)
    op.sneak(False)
    got = "".join(op.run(f"data get block 100 {fy} {zh2 + 1} Items", 0.5))
    kept = any("Found 5" in x for x in op.run("clear CreateOp minecraft:dirt 0", 0.5))
    expect("iron_ingot" in got and "dirt" not in got and kept, f"the hatch lets in only what its filter allows ({got} / {kept})")

    # 89. A wrench on an encased cogwheel's end takes that shaft out: the shaft beyond it
    # stops, and a second turn of the wrench puts it back.
    ze = 980
    near(100, fy, ze - 3)
    op.run(f"fill 98 {fy} {ze - 1} 104 {fy + 2} {ze + 1} air")
    op.run(f"setblock 99 {fy} {ze} create:creative_motor[facing=east]")
    op.run(f"setblock 100 {fy} {ze} create:andesite_encased_cogwheel[axis=x]")
    op.run(f"setblock 101 {fy} {ze} create:shaft[axis=x]", 1.0)
    before = info(op, 101, fy, ze)
    near(103, fy, ze - 2)  # east of the cogwheel, where its east side can be seen
    give_held("create:wrench")
    op.use_on(100, fy, ze, 5)
    op.pump(1.2)
    cut = info(op, 101, fy, ze)
    op.use_on(100, fy, ze, 5)
    op.pump(1.2)
    back = info(op, 101, fy, ze)
    op.run("clear CreateOp", 0.3)
    expect("16 RPM" in before and "16 RPM" not in cut and "16 RPM" in back, f"the wrench takes an encased cogwheel's shaft end out and back ({before} / {cut} / {back})")

    # 90. A chute over a deployer drops a chest's iron into the deployer's hand.
    zd = 1000
    near(100, fy, zd - 3)
    op.run(f"fill 98 {fy} {zd - 1} 102 {fy + 3} {zd + 1} air")
    op.run(f"setblock 100 {fy} {zd} create:deployer[facing=down]")
    op.run(f"setblock 100 {fy + 1} {zd} create:chute")
    op.run(f"setblock 100 {fy + 2} {zd} chest{{Items:[{{Slot:0b,id:\"minecraft:iron_ingot\",count:5}}]}}", 0.5)
    t = ""
    for _ in range(8):
        op.pump(1.5)
        t = info(op, 100, fy, zd)
        if "iron_ingot x5" in t:
            break
    expect("iron_ingot x5" in t, f"a chute feeds a deployer's hand ({t})")

    # 92. Sneak-clicking a chest with an ejector in hand picks it as the target: the ejector
    # placed five blocks west of it faces east and throws five ahead, one up.
    zj = 1020
    near(100, fy, zj - 3)
    op.run(f"fill 98 {fy} {zj - 1} 107 {fy + 3} {zj + 1} air")
    op.run(f"setblock 105 {fy + 1} {zj} minecraft:chest", 0.4)
    give_held("create:weighted_ejector")
    op.sneak(True)
    op.pump(0.3)
    op.use_on(105, fy + 1, zj, 1)
    op.pump(0.5)
    op.sneak(False)
    op.pump(0.3)
    op.use_on(100, fy - 1, zj, 1)
    op.pump(0.8)
    t = info(op, 100, fy, zj)
    faces = passed(op, f"if block 100 {fy} {zj} create:weighted_ejector[facing=east]")
    op.run("clear CreateOp", 0.3)
    expect(faces and "5 ahead, 1 up" in t, f"an ejector placed after picking a target aims at it ({faces}, {t})")

    # 93. Mechanical arms put a disc from a depot into a jukebox, and raw beef from a depot
    # onto a lit campfire.
    def arm_to(za, target, item):
        near(100, fy, za - 3)
        op.run(f"fill 97 {fy} {za - 2} 104 {fy + 3} {za + 2} air")
        op.run(f"setblock 102 {fy} {za} create:depot")
        op.run(f"setblock 98 {fy} {za} {target}")
        op.run(f"setblock 100 {fy} {za} stone")
        give_held("create:mechanical_arm", 1)
        op.use_on(102, fy, za, 1)
        op.pump(0.6)
        op.use_on(98, fy, za, 1)
        op.pump(0.6)
        op.use_on(98, fy, za, 1)
        op.pump(0.6)
        op.use_on(100, fy, za, 1)
        op.pump(1.0)
        op.run("clear CreateOp", 0.3)
        op.run(f"setblock 101 {fy} {za} create:creative_motor[facing=up]")
        op.run(f"setblock 101 {fy + 1} {za} create:cogwheel[axis=y]", 0.6)
        op.run(f"summon item 102.5 {fy + 1.0} {za}.5 {{Item:{{id:\"{item}\",count:1}}}}", 0.3)
        r = ""
        for _ in range(10):
            op.pump(1.5)
            r = "".join(op.run(f"data get block 98 {fy} {za}", 0.5))
            if item in r:
                break
        return r + " ARM " + info(op, 100, fy + 1, za)
    disc = arm_to(1040, "minecraft:jukebox", "minecraft:music_disc_cat")
    beef = arm_to(1050, "minecraft:campfire", "minecraft:beef")
    expect("music_disc_cat" in disc and "minecraft:beef" in beef, f"arms fill a jukebox and a campfire ({disc[:200]} / {beef[:200]})")

    # 94. A spout with water fills a glass bottle on a depot into a water bottle.
    zw2 = 1060
    near(100, fy, zw2 - 3)
    op.run(f"fill 98 {fy} {zw2 - 1} 102 {fy + 3} {zw2 + 1} air")
    op.run(f"setblock 100 {fy} {zw2} create:depot")
    op.run(f"setblock 100 {fy + 2} {zw2} create:spout", 0.5)
    give_held("minecraft:water_bucket")
    op.use_on(100, fy + 2, zw2, 2)
    op.pump(0.6)
    op.run(f"summon item 100.5 {fy + 1.0} {zw2}.5 {{Item:{{id:\"minecraft:glass_bottle\",count:1}}}}", 0.3)
    t = ""
    for _ in range(6):
        op.pump(1.5)
        t = info(op, 100, fy, zw2)
        if "potion" in t:
            break
    op.run("clear CreateOp", 0.3)
    op.use_on(100, fy, zw2, 1)
    op.pump(0.6)
    inv = "".join(op.run("data get entity CreateOp Inventory", 0.5))
    expect("potion" in t and "minecraft:water" in inv and "potion_contents" in inv, f"the spout fills a water bottle ({t} / {inv[:200]})")

    # 95. Create's advancements: the root on joining, Sturdier Rocks for holding andesite
    # alloy, Wind Maker for placing an encased fan.
    def has_adv(a):
        return passed(op, f"if entity @a[name=CreateOp,advancements={{create:{a}=true}}]")
    give_held("create:andesite_alloy")
    op.pump(2.5)
    near(100, fy, 1077)
    op.run(f"fill 98 {fy} 1078 102 {fy + 2} 1082 air")
    give_held("create:encased_fan")
    op.use_on(100, fy - 1, 1080, 1)
    op.pump(1.0)
    op.run(f"setblock 102 {fy} 1080 minecraft:stone")
    op.run(f"setblock 102 {fy + 1} 1080 minecraft:stone", 0.3)
    give_held("create:super_glue")
    op.use_on(102, fy, 1080, 2)
    op.pump(0.5)
    op.use_on(102, fy + 1, 1080, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    got = (has_adv("root"), has_adv("andesite_alloy"), has_adv("encased_fan"), has_adv("super_glue"), has_adv("train_crash"))
    expect(got == (True, True, True, True, False), f"advancements are granted for what was done ({got})")

    # 96. Vanilla hoppers feed Create's inventories: one over a depot drops its ingot onto
    # it, one pointing into a deployer puts cobblestone in its hand.
    near(100, fy, 1090)
    op.run(f"fill 98 {fy} 1088 104 {fy + 2} 1092 air")
    op.run(f"setblock 100 {fy} 1090 create:depot")
    op.run(f"setblock 100 {fy + 1} 1090 hopper[facing=down]{{Items:[{{Slot:0b,id:\"minecraft:iron_ingot\",count:1}}]}}")
    op.run(f"setblock 103 {fy} 1090 create:deployer[facing=east]")
    op.run(f"setblock 102 {fy} 1090 hopper[facing=east]{{Items:[{{Slot:0b,id:\"minecraft:cobblestone\",count:2}}]}}", 0.3)
    op.pump(2.0)
    t, u = info(op, 100, fy, 1090), info(op, 103, fy, 1090)
    expect("iron_ingot" in t and "cobblestone" in u, f"hoppers feed a depot and a deployer ({t} / {u})")

    # 97. A train schedule item, written with the stations to go to and used on the station
    # the train stands at, sends the train on its way.
    zt = 1110
    near(224, fy, zt - 4)
    op.run(f"fill 218 {fy} {zt - 1} 244 {fy + 3} {zt + 1} air")
    op.run(f"fill 220 {fy} {zt} 242 {fy} {zt} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zt} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zt} create:railway_casing")
    op.run(f"setblock 225 {fy + 1} {zt} create:controls[facing=east]")
    op.run(f"setblock 226 {fy + 1} {zt} create:small_bogey[facing=east]", 0.5)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zt, 2)
    op.pump(0.5)
    op.use_on(226, fy + 1, zt, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} name Iota", 0.3)
    op.run(f"create station 238 {fy} {zt + 1} name Kappa", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} assemble", 0.6)
    give_held("create:schedule")
    w = " ".join(op.run("create writeschedule 0 Kappa", 0.3))
    op.use_on(222, fy, zt + 1, 1)
    op.pump(0.5)
    near(236, fy, zt - 4)
    there = ""
    for _ in range(15):
        op.pump(1.0)
        there = info(op, 238, fy, zt + 1)
        if "a train is here" in there:
            break
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 238 {fy} {zt + 1} apart", 0.8)
    expect("updated" in w and "a train is here" in there, f"a schedule item sends the train to Kappa ({w}, {there})")

    # 98. A schedule stop that waits for a redstone signal: the train stays at Lambda until
    # the station is powered, then goes on to Mu.
    zt = 1120
    near(224, fy, zt - 4)
    op.run(f"fill 218 {fy} {zt - 1} 244 {fy + 3} {zt + 2} air")
    op.run(f"fill 220 {fy} {zt} 242 {fy} {zt} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zt} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zt} create:railway_casing")
    op.run(f"setblock 225 {fy + 1} {zt} create:controls[facing=east]")
    op.run(f"setblock 226 {fy + 1} {zt} create:small_bogey[facing=east]", 0.5)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zt, 2)
    op.pump(0.5)
    op.use_on(226, fy + 1, zt, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} name Lambda", 0.3)
    op.run(f"create station 238 {fy} {zt + 1} name Mu", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} assemble", 0.6)
    op.run(f"create station 222 {fy} {zt + 1} schedule 0 Lambda [redstone], Mu", 0.3)
    op.pump(4.0)
    held = "a train is here" in info(op, 222, fy, zt + 1)
    op.run(f"setblock 222 {fy} {zt + 2} redstone_block", 0.3)
    near(236, fy, zt - 4)
    there = ""
    for _ in range(15):
        op.pump(1.0)
        there = info(op, 238, fy, zt + 1)
        if "a train is here" in there:
            break
    op.run(f"create station 238 {fy} {zt + 1} apart", 0.8)
    expect(held and "a train is here" in there, f"the train waits at Lambda for a signal, then goes to Mu ({held}, {there})")

    # 99. The wrench gives a straight pipe a window (a glass pipe), and takes it away again.
    near(100, fy, 1130)
    op.run(f"fill 98 {fy} 1128 104 {fy + 2} 1132 air")
    op.run(f"fill 99 {fy} 1130 101 {fy} 1130 create:fluid_pipe", 0.3)
    give_held("create:wrench")
    op.use_on(100, fy, 1130, 1)
    op.pump(0.5)
    glass = passed(op, f"if block 100 {fy} 1130 create:glass_fluid_pipe[axis=x]")
    op.use_on(100, fy, 1130, 1)
    op.pump(0.5)
    back = passed(op, f"if block 100 {fy} 1130 create:fluid_pipe")
    op.run("clear CreateOp", 0.3)
    expect(glass and back and has_adv("glass_pipe"), f"the wrench turns a straight pipe to glass and back ({glass}, {back})")

    # 100. Pipes draw honey from a full beehive (250 mB, emptying it).
    zf = 1140
    near(100, fy, zf - 3)
    op.run(f"fill 98 {fy - 1} {zf - 2} 104 {fy + 3} {zf + 2} air")
    op.run(f"setblock 100 {fy - 1} {zf} beehive[facing=south,honey_level=5]")
    op.run(f"setblock 100 {fy} {zf} create:fluid_pipe")
    op.run(f"setblock 100 {fy + 1} {zf} create:mechanical_pump[facing=up]")
    op.run(f"setblock 100 {fy + 2} {zf} create:fluid_tank")
    op.run(f"setblock 101 {fy + 1} {zf} create:cogwheel[axis=y]")
    op.run(f"setblock 101 {fy} {zf} create:creative_motor[facing=up]", 0.5)
    t = ""
    for _ in range(8):
        op.pump(1.5)
        t = info(op, 100, fy + 2, zf)
        if "honey" in t:
            break
    emptied = passed(op, f"if block 100 {fy - 1} {zf} beehive[honey_level=0]")
    op.run(f"fill 98 {fy - 1} {zf - 2} 104 {fy + 3} {zf + 2} air")
    op.run(f"setblock 100 {fy - 1} {zf} stone")
    expect("create:honey" in t and emptied and has_adv("honey_drain"), f"pipes draw honey from a full beehive ({t}, {emptied})")

    # 101. Two punching deployers facing each other meet fist to fist, and punch nothing.
    z = 1150
    near(101, fy, z - 3)
    op.run(f"fill 98 {fy} {z - 2} 106 {fy + 2} {z + 2} air")
    op.run(f"setblock 100 {fy} {z} create:deployer[facing=east]")
    op.run(f"setblock 103 {fy} {z} create:deployer[facing=west]")
    op.run(f"setblock 102 {fy + 1} {z} stone", 0.3)
    op.run("clear CreateOp", 0.3)
    op.sneak(True)
    op.use_on(100, fy, z, 1)
    op.pump(0.4)
    op.use_on(103, fy, z, 1)
    op.pump(0.4)
    op.sneak(False)
    op.run(f"setblock 100 {fy} {z - 1} create:creative_motor[facing=south]")
    op.run(f"setblock 103 {fy} {z - 1} create:creative_motor[facing=south]", 0.3)
    op.pump(4.0)
    expect(has_adv("fist_bump"), f"punching deployers bump fists ({info(op, 100, fy, z)} / {info(op, 103, fy, z)})")

    # 102. A plough pushed into an armour stand throws it ahead.
    import re
    zp = 1160
    near(152, fy, zp - 4)
    op.run(f"fill 146 {fy} {zp - 1} 162 {fy + 2} {zp + 1} air")
    op.run(f"fill 147 {fy} {zp} 149 {fy} {zp} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 150 {fy} {zp} create:mechanical_piston[facing=east]")
    op.run(f"setblock 151 {fy} {zp} create:mechanical_plough[facing=east]", 0.3)
    op.run(f"summon armor_stand 153.5 {fy} {zp}.5 {{Tags:[\"pl\"]}}", 0.5)
    op.run(f"setblock 150 {fy} {zp + 1} create:creative_motor[facing=north]", 0.3)
    xs = []
    for _ in range(6):
        op.pump(1.0)
        pos = "".join(op.run("data get entity @e[type=armor_stand,tag=pl,limit=1] Pos", 0.3))
        m = re.search(r"\[(-?[0-9.]+)d", pos)
        if m:
            xs.append(float(m.group(1)))
    op.run(f"setblock 150 {fy} {zp + 1} air", 0.3)
    op.run("kill @e[type=armor_stand,tag=pl]", 0.3)
    expect(xs and max(xs) > 155.0, f"a pushed plough throws the armour stand ahead (x {xs}, {info(op, 150, fy, zp)})")

    # 103. A train of two carriages (a gap between them) runs to its station as one train
    # and is put down with the gap kept.
    zt = 1170
    near(224, fy, zt - 4)
    op.run(f"fill 218 {fy} {zt - 1} 244 {fy + 3} {zt + 1} air")
    op.run(f"fill 220 {fy} {zt} 242 {fy} {zt} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zt} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zt} create:railway_casing")
    op.run(f"setblock 225 {fy + 1} {zt} create:controls[facing=east]")
    op.run(f"setblock 226 {fy + 1} {zt} create:small_bogey[facing=east]")
    op.run(f"setblock 228 {fy + 1} {zt} create:small_bogey[facing=east]")
    op.run(f"setblock 229 {fy + 1} {zt} create:railway_casing", 0.5)
    give_held("create:super_glue")
    for a2, b2 in ((223, 226), (228, 229)):
        near(a2 + 1, fy, zt - 3)
        op.use_on(a2, fy + 1, zt, 2)
        op.pump(0.5)
        op.use_on(b2, fy + 1, zt, 2)
        op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} name Nu", 0.3)
    op.run(f"create station 238 {fy} {zt + 1} name Xi", 0.3)
    r = " ".join(op.run(f"create station 222 {fy} {zt + 1} assemble", 0.6))
    gone = passed(op, f"if block 229 {fy + 1} {zt} minecraft:air") and passed(op, f"if block 223 {fy + 1} {zt} minecraft:air")
    op.run(f"create station 222 {fy} {zt + 1} schedule 0 Xi", 0.3)
    near(236, fy, zt - 4)
    there = ""
    for _ in range(15):
        op.pump(1.0)
        there = info(op, 238, fy, zt + 1)
        if "a train is here" in there:
            break
    op.pump(1.0)
    op.run(f"create station 238 {fy} {zt + 1} apart", 0.8)
    row = "".join("B" if passed(op, f"if block {x} {fy + 1} {zt} create:small_bogey", 0.1) else "C" if passed(op, f"if block {x} {fy + 1} {zt} create:railway_casing", 0.1) else "K" if passed(op, f"if block {x} {fy + 1} {zt} create:controls", 0.1) else "." for x in range(228, 242))
    expect(gone and "a train is here" in there and "BCKB.BC" in row, f"two carriages run as one train and land with their gap ({r}, {gone}, {there}, row from 228: {row})")

    # 104. Railway casing used on a station's track makes a bogey; the wrench makes it large.
    zt = 1180
    near(224, fy, zt - 3)
    op.run(f"fill 218 {fy} {zt - 1} 232 {fy + 3} {zt + 1} air")
    op.run(f"fill 220 {fy} {zt} 230 {fy} {zt} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zt + 1} create:track_station", 0.3)
    give_held("create:railway_casing", 2)
    op.use_on(224, fy, zt, 1)
    op.pump(0.6)
    made = passed(op, f"if block 224 {fy + 1} {zt} create:small_bogey[facing=east]")
    near(224, fy + 1, zt - 3)  # eyes above the bogey's top
    give_held("create:wrench")
    op.use_on(224, fy + 1, zt, 1)
    op.pump(0.6)
    large = passed(op, f"if block 224 {fy + 1} {zt} create:large_bogey")
    op.run("clear CreateOp", 0.3)
    expect(made and large, f"casing on the track makes a bogey, the wrench a large one ({made}, {large})")

    # 105. Sneak-using track on two places lays a run between them, turning at a corner.
    zt = 1190
    near(223, fy, zt - 2)
    op.run(f"fill 218 {fy} {zt - 1} 230 {fy + 3} {zt + 5} air")
    give_held("create:track", 64)
    op.sneak(True)
    op.use_on(220, fy - 1, zt, 1)
    op.pump(0.6)
    near(226, fy, zt + 2)
    op.sneak(True)
    op.use_on(226, fy - 1, zt + 4, 1)
    op.pump(0.6)
    op.sneak(False)
    op.run("clear CreateOp", 0.3)
    op.pump(0.5)
    laid = [x for x in range(220, 227) if passed(op, f"if block {x} {fy} {zt} create:track", 0.3)]
    down = [z for z in range(zt + 1, zt + 5) if passed(op, f"if block 226 {fy} {z} create:track[facing=south]", 0.3)]
    expect(len(laid) == 7 and len(down) == 4, f"a run of track is laid between two places ({laid}, {down})")

    # 106. Contraption controls set to drills and switched off leave a roller working: pushed
    # into a cobblestone, the roller crushes it.
    zc3 = 1200
    near(152, fy, zc3 - 4)
    op.run(f"fill 146 {fy} {zc3 - 1} 158 {fy + 2} {zc3 + 1} air")
    op.run(f"fill 146 {fy - 1} {zc3 - 1} 158 {fy - 1} {zc3 + 1} minecraft:stone")
    op.run(f"fill 147 {fy} {zc3} 149 {fy} {zc3} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 150 {fy} {zc3} create:mechanical_piston[facing=east]")
    op.run(f"setblock 151 {fy} {zc3} create:contraption_controls[facing=north]")
    op.run(f"setblock 152 {fy} {zc3} create:mechanical_roller[facing=east]", 0.3)
    op.run(f"setblock 154 {fy} {zc3} minecraft:cobblestone", 0.3)
    give_held("create:mechanical_drill")
    op.use_on(151, fy, zc3, 2)
    op.pump(0.6)
    give_held("minecraft:stick")
    op.use_on(151, fy, zc3, 2)
    op.pump(0.6)
    off = passed(op, f"if block 151 {fy} {zc3} create:contraption_controls_off")
    op.run(f"setblock 150 {fy} {zc3 - 1} create:creative_motor[facing=south]")
    for _ in range(4):
        op.pump(1.5)
    if not (passed(op, f"if block 151 {fy} {zc3} create:mechanical_piston_head") or passed(op, f"if block 151 {fy} {zc3} create:piston_extension_pole")):
        op.run(f"setblock 150 {fy} {zc3 - 1} air")
        op.run(f"setblock 150 {fy} {zc3 + 1} create:creative_motor[facing=north]")
        for _ in range(4):
            op.pump(1.5)
    crushed = not passed(op, f"if block 154 {fy} {zc3} minecraft:cobblestone")
    op.run("clear CreateOp", 0.3)
    expect(off and crushed, f"controls set to drills leave the roller working ({off}, {crushed}, {info(op, 150, fy, zc3)})")

    # 107. A loaded minecart picked up with a wrench (sneaking) becomes an item, chest
    # contents and all; used on a rail, it is a loaded cart again.
    import re
    zr = 1210
    near(193, fy, zr - 3)
    op.run(f"fill 186 {fy} {zr - 1} 200 {fy + 3} {zr + 1} air")
    op.run(f"setblock 190 {fy - 1} {zr} create:cart_assembler")
    op.run(f"setblock 190 {fy - 1} {zr + 1} minecraft:redstone_block")
    op.run(f"fill 189 {fy} {zr} 199 {fy} {zr} minecraft:rail[shape=east_west]")
    op.run(f'setblock 190 {fy + 1} {zr} minecraft:chest{{Items:[{{Slot:0b,id:"minecraft:diamond",count:3}}]}}', 0.5)
    before = len(op.events)
    op.run(f"summon minecart 190.5 {fy} {zr}.5", 1.0)
    carts = [e[1] for e in op.events[before:] if e[0] == "add_entity"]
    op.pump(1.0)
    rode = passed(op, f"if block 190 {fy + 1} {zr} minecraft:air")
    give_held("create:wrench")
    op.run(f"tp CreateOp 191.5 {fy} {zr - 1}.5", 0.4)
    op.sneak(True)
    for eid in carts:
        op.send(26, javabot.vi(eid) + javabot.vi(0) + b"\x00" + b"\x01")
        op.pump(0.4)
    op.sneak(False)
    op.pump(0.5)
    inv = "".join(op.run("data get entity CreateOp Inventory", 0.6))
    got = "minecart_contraption" in inv
    gone = not passed(op, "if entity @e[type=minecart,distance=..40]")
    back = chest = False
    m = re.search(r'Slot: (\d+)b[^{}]*?(?:\{[^{}]*?\{[^{}]*minecart_contraption)', inv)
    if got:
        slot = None
        for part in re.split(r'\}, \{', inv):
            if "minecart_contraption" in part:
                sm = re.search(r'Slot: (\d+)b', part)
                slot = int(sm.group(1)) if sm else None
        if slot is not None and slot != 0:
            op.run(f"item replace entity CreateOp hotbar.0 from entity CreateOp {'hotbar.' + str(slot) if slot < 9 else 'inventory.' + str(slot - 9)}", 0.3)
        op.run(f"setblock 190 {fy - 1} {zr} stone", 0.3)
        op.run(f"setblock 190 {fy - 1} {zr + 1} stone", 0.3)
        op.use_on(194, fy, zr, 1)
        op.pump(1.0)
        back = passed(op, "if entity @e[type=minecart,distance=..40]") and passed(op, f"if block 194 {fy + 1} {zr} minecraft:air")
        op.run(f"setblock 196 {fy - 1} {zr} create:cart_assembler", 0.3)
        op.run(f"summon armor_stand 194.5 {fy} {zr}.5 {{Invisible:1b,NoGravity:1b}}", 0.2)
        op.run(f"kill @e[type=armor_stand]", 0.2)
        op.run("execute as @e[type=minecart] run data merge entity @s {Motion:[0.4d,0d,0d]}", 0.2)
        for _ in range(10):
            op.pump(1.0)
            if passed(op, f"if block 196 {fy + 1} {zr} minecraft:chest"):
                chest = True
                break
        chest = chest and "diamond" in "".join(op.run(f"data get block 196 {fy + 1} {zr} Items", 0.4))
    expect(rode and got and gone, f"a wrench picks up a loaded cart as an item ({rode}, {got}, {gone}, carts {carts})")
    expect(back and chest, f"the item puts the cart back on a rail, and its chest still holds the diamonds ({back}, {chest})")
    op.run("kill @e[type=minecart]", 0.3)

    # 108. Two carts tied with a minecart coupling: the front one pushed away pulls the
    # back one after it.
    zr = 1220
    near(193, fy, zr - 3)
    op.run(f"fill 186 {fy - 1} {zr - 1} 230 {fy + 3} {zr + 1} air")
    op.run(f"fill 186 {fy - 1} {zr} 230 {fy - 1} {zr} stone")
    op.run(f"fill 186 {fy} {zr} 230 {fy} {zr} minecraft:rail[shape=east_west]", 0.5)
    before = len(op.events)
    op.run(f"summon minecart 190.5 {fy} {zr}.5", 0.6)
    a_ids = [e[1] for e in op.events[before:] if e[0] == "add_entity"]
    before = len(op.events)
    op.run(f"summon minecart 193.5 {fy} {zr}.5", 0.6)
    b_ids = [e[1] for e in op.events[before:] if e[0] == "add_entity"]
    give_held("create:minecart_coupling")
    op.run(f"tp CreateOp 191.5 {fy} {zr - 1}.5", 0.4)
    for eid in a_ids[:1] + b_ids[:1]:
        op.send(26, javabot.vi(eid) + javabot.vi(0) + b"\x00" + b"\x00")
        op.pump(0.4)
    op.run(f"execute as @e[type=minecart,x=193,y={fy},z={zr},distance=..1] run data merge entity @s {{Motion:[0.8d,0d,0d]}}", 0.2)
    op.pump(3.0)
    moved = not passed(op, f"if entity @e[type=minecart,x=190.5,y={fy},z={zr}.5,distance=..1]")
    expect(moved, f"a coupled cart is pulled along by the cart it is tied to (carts {a_ids[:1]} {b_ids[:1]})")
    op.run("kill @e[type=minecart]", 0.3)

    # 109. A train on its schedule runs over a pig standing on the track (hurting it), then
    # crashes into a train standing further on and stops dead short of its station.
    import re
    zr = 1240
    near(226, fy, zr - 4)
    op.run(f"fill 218 {fy} {zr - 1} 264 {fy + 3} {zr + 1} air")
    op.run(f"fill 220 {fy} {zr} 240 {fy} {zr} create:track[facing=east]")
    op.run(f"fill 244 {fy} {zr} 262 {fy} {zr} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zr + 1} create:track_station")
    op.run(f"setblock 248 {fy} {zr + 1} create:track_station")
    op.run(f"setblock 258 {fy} {zr + 1} create:track_station")
    for x0 in (223, 249):
        op.run(f"setblock {x0} {fy + 1} {zr} create:small_bogey[facing=east]")
        op.run(f"setblock {x0 + 1} {fy + 1} {zr} create:railway_casing")
        op.run(f"setblock {x0 + 2} {fy + 1} {zr} create:controls[facing=east]")
        op.run(f"setblock {x0 + 3} {fy + 1} {zr} create:small_bogey[facing=east]", 0.4)
    near(237, fy, zr - 4)
    give_held("create:super_glue")
    for x0 in (223, 249):
        near(x0 + 1, fy, zr - 2)
        op.use_on(x0, fy + 1, zr, 2)
        op.pump(0.5)
        op.use_on(x0 + 3, fy + 1, zr, 2)
        op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    near(237, fy, zr - 4)
    op.run(f"create station 222 {fy} {zr + 1} name Rho", 0.3)
    op.run(f"create station 248 {fy} {zr + 1} name Sigma", 0.3)
    op.run(f"create station 258 {fy} {zr + 1} name Tau", 0.3)
    # The two stretches are joined once each train is put together on its own.
    op.run(f"create station 248 {fy} {zr + 1} assemble", 0.6)
    op.run(f"create station 222 {fy} {zr + 1} assemble", 0.6)
    op.run(f"fill 241 {fy} {zr} 243 {fy} {zr} create:track[facing=east]", 0.4)
    op.run(f"summon pig 238.5 {fy + 1} {zr}.5 {{NoAI:1b,Tags:[\"roadpig\"]}}", 0.4)
    op.run(f"create station 222 {fy} {zr + 1} schedule 0 Tau", 0.3)
    for _ in range(14):
        op.pump(1.0)
    hp = "".join(op.run("data get entity @e[tag=roadpig,limit=1] Health", 0.4))
    m = re.search(r"([\d.]+)f", hp)
    hurt = (m is None) or float(m.group(1)) < 10.0
    there = info(op, 258, fy, zr + 1)
    stopped = "a train is here" not in there
    expect(hurt, f"a running train hurts a pig on the track ({hp})")
    expect(stopped, f"a train crashing into another stops short of its station ({there})")
    op.run(f"create station 248 {fy} {zr + 1} apart", 0.6)
    op.run("kill @e[tag=roadpig]", 0.3)

    # 110. A belt carries a water bucket into a row of two item drains: the first empties
    # it, and the empty bucket goes on across the second and out onto the ground beyond.
    zd = 1260
    near(213, fy, zd + 3)
    op.run(f"fill 206 {fy - 1} {zd - 2} 224 {fy + 3} {zd + 2} air")
    op.run(f"fill 206 {fy - 1} {zd - 2} 224 {fy - 1} {zd + 2} stone")
    op.run(f"setblock 210 {fy} {zd - 1} create:creative_motor[facing=south]")
    op.run(f"setblock 210 {fy} {zd} create:shaft[axis=z]")
    op.run(f"setblock 216 {fy} {zd} create:shaft[axis=z]", 0.6)
    give_held("create:belt_connector", 2)
    for _ in range(3):
        op.use_on(210, fy, zd, 1)
        op.pump(0.6)
        op.use_on(216, fy, zd, 1)
        op.pump(0.8)
        if "Mechanical Belt" in info(op, 213, fy, zd):
            break
    op.run("clear CreateOp", 0.3)
    # It carries west: drains at its west end, in a row.
    op.run(f"setblock 209 {fy} {zd} create:item_drain")
    op.run(f"setblock 208 {fy} {zd} create:item_drain", 0.5)
    op.run(f'summon item 215.5 {fy + 1.2} {zd}.5 {{Item:{{id:"minecraft:water_bucket",count:1}}}}', 0.3)
    out = False
    for _ in range(15):
        op.pump(1.0)
        if passed(op, f"if entity @e[type=item,x=206,y={fy},z={zd},dx=2,dy=2,dz=1,nbt={{Item:{{id:\"minecraft:bucket\"}}}}]"):
            out = True
            break
    first = info(op, 209, fy, zd)
    expect(out and "water 1000" in first, f"a bucket crosses a row of drains, emptied on the way, and comes out beyond ({out}, {first}, {info(op, 208, fy, zd)})")

    # 111. Two pumps push water and lava into one line of pipes from either end: where the
    # flows meet, the pipe breaks and cobblestone is left in its place.
    zx = 1270
    near(204, fy, zx - 3)
    op.run(f"fill 198 {fy - 1} {zx - 1} 210 {fy + 2} {zx + 1} stone")
    op.run(f"fill 198 {fy + 1} {zx} 210 {fy + 2} {zx} air")
    op.run(f"setblock 200 {fy} {zx} minecraft:water")
    op.run(f"setblock 201 {fy} {zx} create:mechanical_pump[facing=east]")
    op.run(f"fill 202 {fy} {zx} 206 {fy} {zx} create:fluid_pipe")
    op.run(f"setblock 207 {fy} {zx} create:mechanical_pump[facing=west]")
    op.run(f"setblock 208 {fy} {zx} minecraft:lava", 0.5)
    op.run(f"setblock 201 {fy + 1} {zx} create:cogwheel[axis=x]")
    op.run(f"setblock 207 {fy + 1} {zx} create:cogwheel[axis=x]")
    op.run(f"setblock 200 {fy + 1} {zx} create:creative_motor[facing=east]")
    op.run(f"setblock 208 {fy + 1} {zx} create:creative_motor[facing=west]", 0.5)
    met = []
    for _ in range(8):
        op.pump(1.0)
        met = [x for x in range(202, 207) if passed(op, f"if block {x} {fy} {zx} minecraft:cobblestone", 0.2)]
        if met:
            break
    expect(len(met) == 1, f"water and lava pumped into one pipe meet and leave cobblestone ({met}, {info(op, 201, fy, zx)}, {info(op, 207, fy, zx)})")
    op.run(f"fill 198 {fy - 1} {zx - 1} 210 {fy + 2} {zx + 1} air", 0.3)

    # 112. A pump pushing water out of an open pipe end onto a lava source turns it to obsidian.
    zo = 1280
    near(202, fy, zo - 3)
    op.run(f"fill 198 {fy - 1} {zo - 1} 207 {fy + 2} {zo + 1} stone")
    op.run(f"fill 198 {fy} {zo} 207 {fy + 2} {zo} air")
    op.run(f"setblock 200 {fy} {zo} create:fluid_tank")
    op.run(f"setblock 201 {fy} {zo} create:fluid_pipe")
    op.run(f"setblock 202 {fy} {zo} create:mechanical_pump[facing=east]")
    op.run(f"setblock 203 {fy} {zo} create:fluid_pipe")
    op.run(f"setblock 204 {fy} {zo} minecraft:lava")
    op.run(f"fill 205 {fy} {zo} 205 {fy + 1} {zo} stone")
    op.run(f"setblock 204 {fy + 1} {zo} stone", 0.5)
    give_held("minecraft:water_bucket")
    use_until(200, fy, zo, 1, "minecraft:water 1000")
    op.run(f"setblock 202 {fy + 1} {zo} create:cogwheel[axis=x]")
    op.run(f"setblock 201 {fy + 1} {zo} create:creative_motor[facing=east]", 0.5)
    obs = False
    for _ in range(8):
        op.pump(1.0)
        if passed(op, f"if block 204 {fy} {zo} minecraft:obsidian", 0.2):
            obs = True
            break
    expect(obs, f"water poured from a pipe onto lava makes obsidian ({info(op, 200, fy, zo)})")
    op.run(f"fill 198 {fy - 1} {zo - 1} 207 {fy + 2} {zo + 1} air", 0.3)

    # 113. A display link on a station writes its timetable on a display board: a train
    # due there, then the train standing there.
    import re
    zt = 1290
    near(230, fy, zt - 4)
    op.run(f"fill 218 {fy} {zt - 1} 244 {fy + 3} {zt + 3} air")
    op.run(f"fill 220 {fy} {zt} 242 {fy} {zt} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zt} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zt} create:railway_casing")
    op.run(f"setblock 225 {fy + 1} {zt} create:controls[facing=east]")
    op.run(f"setblock 226 {fy + 1} {zt} create:small_bogey[facing=east]", 0.5)
    near(225, fy, zt - 2)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zt, 2)
    op.pump(0.5)
    op.use_on(226, fy + 1, zt, 2)
    op.pump(0.5)
    op.run(f"create station 222 {fy} {zt + 1} name Phi", 0.3)
    op.run(f"create station 238 {fy} {zt + 1} name Chi", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} assemble", 0.6)
    op.run(f"fill 236 {fy} {zt + 3} 237 {fy + 1} {zt + 3} create:display_board[facing=south]", 0.4)
    near(237, fy, zt + 5)  # in front of the board, so its face can be seen
    give_held("create:display_link")
    op.use_on(236, fy + 1, zt + 3, 3)
    op.pump(0.6)
    op.use_on(238, fy, zt + 1, 1)
    op.pump(0.8)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} schedule 3 Chi", 0.3)
    due = now = ""
    for _ in range(20):
        op.pump(1.0)
        t = info(op, 236, fy + 1, zt + 3)
        if re.search(r"Train \d+ in", t):
            due = t
        if re.search(r"Train \d+ Now", t):
            now = t
            break
    expect(bool(due) and bool(now), f"a station's timetable on a display board shows the train due, then there ({due} / {now} / {info(op, 238, fy + 1, zt + 1)})")
    op.run(f"create station 238 {fy} {zt + 1} apart", 0.6)

    # 114. A display link on a boiler's tank writes the boiler's status on a display board.
    zb2 = 1300
    near(212, fy, zb2 - 3)
    op.run(f"fill 206 {fy} {zb2 - 1} 218 {fy + 3} {zb2 + 3} air")
    op.run(f"setblock 210 {fy} {zb2} create:fluid_tank")
    op.run(f"setblock 211 {fy} {zb2} create:steam_engine", 0.5)
    op.run(f"fill 213 {fy} {zb2 + 2} 214 {fy + 1} {zb2 + 2} create:display_board[facing=south]", 0.4)
    near(212, fy, zb2 + 4)  # in front of the board
    give_held("create:display_link")
    op.use_on(213, fy + 1, zb2 + 2, 3)
    op.pump(0.6)
    op.use_on(210, fy, zb2, 1)
    op.pump(0.8)
    op.run("clear CreateOp", 0.3)
    t = ""
    for _ in range(5):
        op.pump(1.0)
        t = info(op, 213, fy + 1, zb2 + 2)
        if "Boiler" in t:
            break
    expect("Boiler" in t, f"a display link writes a boiler's status on a board ({t} / {info(op, 210, fy + 1, zb2)} / {info(op, 210, fy, zb2)})")

    # 115. A steam whistle on a train sounds when its driver sprints: doing it while moving
    # is the train_whistle advancement.
    zw = 1310
    near(230, fy, zw - 4)
    op.run(f"fill 218 {fy} {zw - 1} 244 {fy + 3} {zw + 1} air")
    op.run(f"fill 220 {fy} {zw} 242 {fy} {zw} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zw + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zw} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zw} create:railway_casing")
    op.run(f"setblock 225 {fy + 1} {zw} create:controls[facing=east]")
    op.run(f"setblock 226 {fy + 1} {zw} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 2} {zw} create:steam_whistle", 0.5)
    near(225, fy, zw - 2)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zw, 2)
    op.pump(0.5)
    op.use_on(226, fy + 2, zw, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zw + 1} name Omega", 0.3)
    op.run(f"create station 222 {fy} {zw + 1} assemble", 0.6)
    lifted = passed(op, f"if block 224 {fy + 2} {zw} minecraft:air")
    op.run(f"create station 222 {fy} {zw + 1} drive", 1.0)
    for _ in range(12):
        op.send(43, bytes([0x01 | 0x40]))
        op.pump(0.25)
    op.send(43, bytes([0]))
    op.pump(0.5)
    whistled = passed(op, "if entity @a[name=CreateOp,advancements={create:train_whistle=true}]")
    expect(lifted and whistled, f"a driver sprinting sounds the train's whistle ({lifted}, {whistled})")
    op.sneak(True)
    op.pump(0.3)
    op.sneak(False)

    # 116. Two coupled carts share one load: picked up over a powered assembler, it rides
    # between them along the rail and is put down at the next assembler.
    zr = 1320
    near(198, fy, zr - 3)
    op.run(f"fill 186 {fy - 1} {zr - 1} 215 {fy + 3} {zr + 1} air")
    op.run(f"fill 186 {fy - 1} {zr} 215 {fy - 1} {zr} stone")
    op.run(f"setblock 196 {fy - 1} {zr} create:cart_assembler")
    op.run(f"setblock 208 {fy - 1} {zr} create:cart_assembler")
    op.run(f"fill 188 {fy} {zr} 213 {fy} {zr} minecraft:rail[shape=east_west]")
    op.run(f"setblock 196 {fy + 1} {zr} minecraft:oak_planks", 0.5)
    before = len(op.events)
    op.run(f"summon minecart 196.5 {fy} {zr}.5", 0.6)
    a_ids = [e[1] for e in op.events[before:] if e[0] == "add_entity"]
    before = len(op.events)
    op.run(f"summon minecart 193.5 {fy} {zr}.5", 0.6)
    b_ids = [e[1] for e in op.events[before:] if e[0] == "add_entity"]
    give_held("create:minecart_coupling")
    op.run(f"tp CreateOp 195 {fy} {zr - 1}.5", 0.4)
    for eid in a_ids[:1] + b_ids[:1]:
        op.send(26, javabot.vi(eid) + javabot.vi(0) + b"\x00" + b"\x00")
        op.pump(0.4)
    op.run("clear CreateOp", 0.3)
    op.run(f"setblock 196 {fy - 1} {zr + 1} minecraft:redstone_block", 1.0)
    lifted = passed(op, f"if block 196 {fy + 1} {zr} minecraft:air")
    op.run(f"execute as @e[type=minecart,x=195,y={fy},z={zr}.5,distance=..4] run data merge entity @s {{Motion:[0.6d,0d,0d]}}", 0.2)
    down = False
    for _ in range(12):
        op.pump(1.0)
        if passed(op, f"if block 208 {fy + 1} {zr} minecraft:oak_planks", 0.2):
            down = True
            break
    trailed = not passed(op, f"if entity @e[type=minecart,x=193.5,y={fy},z={zr}.5,distance=..1]")
    xs = "".join(op.run(f"execute as @e[type=minecart,distance=..60] run data get entity @s Pos[0]", 0.4))
    expect(lifted and down and trailed, f"two coupled carts carry one load to the next assembler ({lifted}, {down}, {trailed}, {xs})")
    op.run("kill @e[type=minecart]", 0.3)

    # 117. A deployer holding rails, facing down at the front of a minecart's load, lays
    # rail ahead of the cart as it goes (self_deploying).
    zr = 1330
    near(198, fy, zr - 3)
    op.run(f"fill 186 {fy - 1} {zr - 1} 215 {fy + 3} {zr + 1} air")
    op.run(f"fill 186 {fy - 1} {zr} 215 {fy - 1} {zr} stone")
    op.run(f"setblock 196 {fy - 1} {zr} create:cart_assembler")
    op.run(f"fill 190 {fy} {zr} 197 {fy} {zr} minecraft:rail[shape=east_west]")
    op.run(f"setblock 196 {fy + 1} {zr} minecraft:oak_planks")
    op.run(f"setblock 197 {fy + 1} {zr} create:deployer[facing=down]", 0.5)
    give_held("minecraft:rail", 16)
    op.use_on(197, fy + 1, zr, 2)
    op.pump(0.5)
    give_held("create:super_glue")
    op.use_on(196, fy + 1, zr, 2)
    op.pump(0.5)
    op.use_on(197, fy + 1, zr, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"setblock 196 {fy - 1} {zr + 1} minecraft:redstone_block")
    op.run(f"summon minecart 196.5 {fy} {zr}.5", 1.2)
    lifted = passed(op, f"if block 197 {fy + 1} {zr} minecraft:air")
    op.run(f"execute as @e[type=minecart,x=196.5,y={fy},z={zr}.5,distance=..1] run data merge entity @s {{Motion:[0.3d,0d,0d]}}", 0.2)
    for _ in range(6):
        op.pump(1.0)
    laid = [x for x in range(198, 212) if passed(op, f"if block {x} {fy} {zr} minecraft:rail", 0.3)]
    adv = passed(op, "if entity @a[name=CreateOp,advancements={create:self_deploying=true}]")
    expect(lifted and len(laid) >= 3 and adv, f"a cart's deployer lays rail ahead of it ({lifted}, {laid}, {adv})")
    op.run("kill @e[type=minecart]", 0.3)

    # 118. String used on a cardboard block binds it; rose quartz tiles are a block; the
    # cardboard sword hurts nothing but knocks a pig back.
    import re
    zq2 = 1340
    near(203, fy, zq2 - 3)
    op.run(f"fill 196 {fy} {zq2 - 2} 212 {fy + 3} {zq2 + 4} air")
    op.run(f"fill 196 {fy - 1} {zq2 - 2} 212 {fy - 1} {zq2 + 4} stone")
    op.run(f"setblock 200 {fy} {zq2} create:cardboard_block")
    op.run(f"setblock 201 {fy} {zq2} create:small_rose_quartz_tiles", 0.4)
    give_held("minecraft:string")
    op.use_on(200, fy, zq2, 1)
    op.pump(0.6)
    bound = passed(op, f"if block 200 {fy} {zq2} create:bound_cardboard_block")
    tiles = passed(op, f"if block 201 {fy} {zq2} create:small_rose_quartz_tiles")
    before = len(op.events)
    op.run(f"summon pig 204.5 {fy} {zq2}.5 {{Tags:[\"swordpig\"]}}", 0.6)
    pigs = [e[1] for e in op.events[before:] if e[0] == "add_entity"]
    give_held("create:cardboard_sword")
    op.run(f"tp CreateOp 202.5 {fy} {zq2}.5 -90 0", 0.5)
    for eid in pigs[:1]:
        op.send(1, javabot.vi(eid))  # attack (26.4)
        op.send(46)  # and the arm swing
        op.pump(1.0)
    hp = "".join(op.run("data get entity @e[tag=swordpig,limit=1] Health", 0.4))
    m = re.search(r"([\d.]+)f", hp)
    unhurt = m is not None and float(m.group(1)) >= 10.0
    flung = not passed(op, f"if entity @e[tag=swordpig,x=204.5,y={fy},z={zq2}.5,distance=..0.6]")
    expect(bound and tiles and unhurt and flung, f"string binds cardboard; the cardboard sword knocks back without hurting ({bound}, {tiles}, {hp}, {flung}, {pigs})")
    op.run("kill @e[tag=swordpig]", 0.3)

    # 119. A crafting blueprint hung on a wall, written with the stick recipe, crafts sticks
    # from the player's planks when used.
    zbp = 1350
    near(203, fy, zbp - 3)
    op.run(f"fill 198 {fy} {zbp - 3} 208 {fy + 3} {zbp + 1} air")
    op.run(f"fill 198 {fy} {zbp} 208 {fy + 2} {zbp} stone", 0.4)
    give_held("create:crafting_blueprint")
    op.use_on(203, fy + 1, zbp, 2)
    op.pump(0.8)
    r = " ".join(op.run("create blueprint -,oak_planks,-,-,oak_planks,-,-,-,-", 0.6))
    before = len(op.events)
    frames = []
    out = "".join(op.run(f"data get entity @e[type=item_frame,limit=1,sort=nearest] UUID", 0.4))
    op.run("clear CreateOp", 0.3)
    op.run("give CreateOp oak_planks 2", 0.4)
    # The frame's entity id, from when it was added.
    ids = [e[1] for e in op.events if e[0] == "add_entity"]
    for eid in ids[-6:]:
        op.send(26, javabot.vi(eid) + javabot.vi(0) + b"\x00" + b"\x00")
        op.pump(0.3)
    inv = "".join(op.run("data get entity CreateOp Inventory", 0.6))
    expect("Blueprint set to 4 minecraft:stick" in r and "minecraft:stick" in inv and "oak_planks" not in inv, f"a crafting blueprint crafts sticks from planks ({r}, {inv[:200]})")
    op.run("kill @e[type=item_frame]", 0.3)

    # 120. Creative pieces: a creative crate set to cobblestone feeds an extracting funnel
    # without running out; a creative tank set to lava keeps a pump filling a tank; a
    # creative blaze cake steps a burner through its heats and keeps it there.
    zc = 1360
    near(203, fy, zc - 3)
    op.run(f"fill 198 {fy} {zc - 3} 210 {fy + 3} {zc + 8} air")
    op.run(f"setblock 203 {fy} {zc} create:creative_crate")
    op.run(f"setblock 202 {fy} {zc} create:andesite_funnel[facing=west]", 0.5)
    give_held("minecraft:cobblestone")
    use_until(203, fy, zc, 1, "minecraft:cobblestone")
    give_held("create:wrench")
    op.use_on(202, fy, zc, 1)
    op.pump(0.6)
    got = 0
    for _ in range(6):
        op.pump(1.0)
        got = passed(op, f"if entity @e[type=item,x=199,y={fy - 1},z={zc - 2},dx=4,dy=3,dz=4,nbt={{Item:{{id:\"minecraft:cobblestone\"}}}}]")
        if got:
            break
    expect(got and "minecraft:cobblestone" in info(op, 203, fy, zc), f"a creative crate hands cobblestone to a funnel ({info(op, 203, fy, zc)} / {info(op, 202, fy, zc)})")
    op.run("kill @e[type=item]", 0.3)
    import re
    zt = zc + 3
    op.run(f"setblock 203 {fy} {zt} create:creative_fluid_tank")
    op.run(f"setblock 204 {fy} {zt} create:fluid_pipe")
    op.run(f"setblock 205 {fy} {zt} create:mechanical_pump[facing=east]")
    op.run(f"setblock 206 {fy} {zt} create:fluid_pipe")
    op.run(f"setblock 207 {fy} {zt} create:fluid_tank", 0.5)
    near(203, fy, zt - 2)
    give_held("minecraft:lava_bucket")
    use_until(203, fy, zt, 1, "minecraft:lava")
    op.run(f"setblock 205 {fy + 1} {zt} create:cogwheel[axis=x]")
    op.run(f"setblock 204 {fy + 1} {zt} create:creative_motor[facing=east]", 0.5)
    t = ""
    for _ in range(12):
        op.pump(1.5)
        t = info(op, 207, fy, zt)
        m = re.search(r"minecraft:lava (\d+)", t)
        if m and int(m.group(1)) >= 3000:
            break
    m = re.search(r"minecraft:lava (\d+)", t)
    expect(m and int(m.group(1)) >= 3000 and "minecraft:lava" in info(op, 203, fy, zt), f"a creative tank keeps a pump filling a tank with lava ({t})")
    zb = zc + 6
    op.run(f"setblock 203 {fy} {zb} create:blaze_burner", 0.4)
    near(203, fy, zb - 2)
    seen = []
    for _ in range(3):
        give_held("create:creative_blaze_cake")
        op.use_on(203, fy, zb, 1)
        op.pump(0.8)
        seen.append(next((b for b in ("blaze_burner_seething", "blaze_burner_kindled") if passed(op, f"if block 203 {fy} {zb} create:{b}")), "blaze_burner"))
    expect(seen == ["blaze_burner_kindled", "blaze_burner_seething", "blaze_burner"], f"a creative blaze cake steps the burner through its heats ({seen})")

    # 121. A linked controller set down on a lectern: a player using the lectern works its
    # buttons from there (forward lights the lamp on the bound link), and sneak-using it
    # takes the controller back.
    zl = 1380
    near(203, fy, zl - 3)
    op.run(f"fill 198 {fy} {zl - 3} 208 {fy + 2} {zl + 2} air")
    op.run(f"setblock 206 {fy} {zl} create:redstone_link[facing=north]")
    op.run(f"setblock 207 {fy} {zl} minecraft:redstone_lamp", 0.3)
    give_held("minecraft:diamond")
    op.use_on(206, fy, zl, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.sneak(True)
    op.use_on(206, fy, zl, 2)
    op.pump(0.5)
    op.sneak(False)
    op.pump(0.3)
    give_held("create:linked_controller")
    op.run(f"create controller bind 0 206 {fy} {zl}", 0.5)
    op.run(f"setblock 203 {fy} {zl} minecraft:lectern[facing=south]", 0.4)
    op.use_on(203, fy, zl, 1)
    op.pump(0.6)
    placed = passed(op, f"if block 203 {fy} {zl} create:lectern_controller")
    op.run("clear CreateOp", 0.3)
    op.use_on(203, fy, zl, 1)
    op.pump(0.6)
    op.send(43, bytes([0x01]))
    op.pump(1.0)
    lit = passed(op, f"if block 207 {fy} {zl} minecraft:redstone_lamp[lit=true]")
    op.send(43, bytes([0]))
    op.pump(1.0)
    off = passed(op, f"if block 207 {fy} {zl} minecraft:redstone_lamp[lit=false]")
    op.sneak(True)
    op.use_on(203, fy, zl, 1)
    op.pump(0.6)
    op.sneak(False)
    back = passed(op, f"if block 203 {fy} {zl} minecraft:lectern") and "linked_controller" in "".join(op.run("data get entity CreateOp Inventory", 0.5))
    expect(placed and lit and off and back, f"a lectern controller works the link and gives the controller back (placed {placed}, lit {lit}, off {off}, back {back})")

    # 122. A copper valve handle on a shaft, set to 180 degrees with /create valve, turns it
    # at 32 RPM for a moment per use, then stops.
    zv = 1395
    near(203, fy, zv - 3)
    op.run(f"fill 200 {fy} {zv - 1} 206 {fy + 2} {zv + 1} air")
    op.run(f"setblock 203 {fy} {zv} create:shaft[axis=y]")
    op.run(f"setblock 203 {fy + 1} {zv} create:copper_valve_handle[facing=up]", 0.5)
    op.run("clear CreateOp", 0.3)
    r = " ".join(op.run(f"tp CreateOp 203.5 {fy + 3} {zv}.5 0 90", 0.4) + op.run("create valve 180", 0.5))
    shown = info(op, 203, fy + 1, zv)
    near(203, fy + 1, zv - 3)  # eyes above the handle's top
    op.use_on(203, fy + 1, zv, 1)
    op.pump(0.05)
    turning = info(op, 203, fy, zv)
    op.pump(2.0)
    still = info(op, 203, fy, zv)
    expect("32 RPM" in turning and "32 RPM" not in still and "turns §f180" in shown, f"a valve handle turns its shaft briefly and takes an angle ({turning} / {still} / {r} / {shown})")
    # A dye recolours the handle and keeps its angle.
    give_held("minecraft:red_dye")
    op.use_on(203, fy + 1, zv, 1)
    op.pump(0.6)
    red = passed(op, f"if block 203 {fy + 1} {zv} create:red_valve_handle[facing=up]")
    shown = info(op, 203, fy + 1, zv)
    expect(red and "Red Valve Handle" in shown and "turns §f180" in shown, f"red dye turns the valve handle red ({red}, {shown})")

    # 123. Flint and steel lights an empty blaze burner; a fan blowing through the lit burner
    # smokes beef. Soul sand turns its flame blue, and a shovel puts it out.
    zl = 1410
    near(203, fy, zl - 3)
    op.run(f"fill 199 {fy} {zl - 2} 208 {fy + 2} {zl + 2} air")
    op.run(f"setblock 202 {fy} {zl} create:empty_blaze_burner", 0.4)
    give_held("minecraft:flint_and_steel")
    lit = False
    for _ in range(3):
        op.use_on(202, fy, zl, 1)
        op.pump(0.8)
        lit = passed(op, f"if block 202 {fy} {zl} create:lit_blaze_burner")
        if lit:
            break
    op.run(f"setblock 200 {fy} {zl} create:creative_motor[facing=east]")
    op.run(f"setblock 201 {fy} {zl} create:encased_fan[facing=east]")
    op.run(f"fill 206 {fy} {zl - 1} 206 {fy + 2} {zl + 1} stone")
    op.run(f"fill 203 {fy} {zl - 1} 205 {fy} {zl - 1} stone")
    op.run(f"fill 203 {fy} {zl + 1} 205 {fy} {zl + 1} stone", 0.6)
    op.run(f"summon item 204.5 {fy + 0.2} {zl}.5 {{Item:{{id:\"minecraft:beef\",count:1}}}}", 0.3)
    op.pump(8.0)
    smoked = False
    for _ in range(8):
        smoked = passed(op, f"if entity @e[type=item,x=202,y={fy - 1},z={zl - 2},dx=5,dy=3,dz=4,nbt={{Item:{{id:\"minecraft:cooked_beef\"}}}}]")
        if smoked:
            break
        op.pump(2.0)
    op.run(f"setblock 200 {fy} {zl} air", 0.3)
    give_held("minecraft:soul_sand")
    op.use_on(202, fy, zl, 1)
    op.pump(0.6)
    soul = passed(op, f"if block 202 {fy} {zl} create:lit_blaze_burner_soul")
    give_held("minecraft:iron_shovel")
    op.use_on(202, fy, zl, 1)
    op.pump(0.6)
    out = passed(op, f"if block 202 {fy} {zl} create:empty_blaze_burner")
    expect(lit and smoked and soul and out, f"a lit blaze burner smokes beef, takes a soul flame and goes out (lit {lit}, smoked {smoked}, soul {soul}, out {out})")
    op.run("kill @e[type=item]", 0.3)

    # 124. A fan blowing through water weathers an industrial iron block.
    zw = 1420
    near(203, fy, zw - 3)
    op.run(f"fill 199 {fy - 1} {zw - 2} 208 {fy - 1} {zw + 2} stone")
    op.run(f"fill 199 {fy} {zw - 2} 208 {fy + 2} {zw + 2} air")
    op.run(f"setblock 200 {fy} {zw} create:creative_motor[facing=east]")
    op.run(f"setblock 201 {fy} {zw} create:encased_fan[facing=east]")
    op.run(f"setblock 202 {fy - 1} {zw} stone")
    op.run(f"setblock 202 {fy} {zw} water")
    op.run(f"fill 206 {fy} {zw - 1} 206 {fy + 2} {zw + 1} stone")
    op.run(f"fill 203 {fy} {zw - 1} 205 {fy} {zw - 1} stone")
    op.run(f"fill 203 {fy} {zw + 1} 205 {fy} {zw + 1} stone", 0.6)
    op.run(f"summon item 204.5 {fy + 0.2} {zw}.5 {{Item:{{id:\"minecraft:recovery_compass\",count:1,components:{{\"minecraft:custom_data\":{{\"flint:item\":\"create:industrial_iron_block\"}}}}}}}}", 0.3)
    op.pump(8.0)
    washed = False
    for _ in range(8):
        washed = passed(op, 'if entity @e[type=item,nbt={Item:{components:{"minecraft:custom_data":{"flint:item":"create:weathered_iron_block"}}}}]')
        if washed:
            break
        op.pump(2.0)
    expect(washed, "a fan through water weathers an industrial iron block")
    op.run(f"setblock 200 {fy} {zw} air")
    op.run("kill @e[type=item]", 0.3)

    # 125. A metal girder used on a lying shaft encases it; the shaft still carries the turn.
    zg = 1430
    near(203, fy, zg - 3)
    op.run(f"fill 199 {fy} {zg - 1} 208 {fy + 2} {zg + 1} air")
    op.run(f"setblock 201 {fy} {zg} create:creative_motor[facing=east]")
    op.run(f"setblock 202 {fy} {zg} create:shaft[axis=x]")
    op.run(f"setblock 203 {fy} {zg} create:shaft[axis=x]", 0.5)
    give_held("create:metal_girder")
    op.use_on(202, fy, zg, 2)
    op.pump(0.8)
    encased = passed(op, f"if block 202 {fy} {zg} create:metal_girder_encased_shaft")
    t = info(op, 203, fy, zg)
    op.run(f"setblock 201 {fy} {zg} air")
    expect(encased and "16 RPM" in t, f"a girder encases a shaft that still turns ({encased}, {t})")

    # 126. A deployer holding bone meal, facing sideways on a minecart's load, grows the
    # wheat beside the track as the cart passes (moving deployers use items as standing
    # ones do).
    zm = 1440
    near(198, fy, zm - 3)
    op.run(f"fill 186 {fy - 1} {zm - 1} 215 {fy + 3} {zm + 2} air")
    op.run(f"fill 186 {fy} {zm + 1} 215 {fy} {zm + 1} stone")
    op.run(f"fill 186 {fy - 1} {zm} 215 {fy - 1} {zm} stone")
    op.run(f"fill 186 {fy + 1} {zm + 1} 215 {fy + 1} {zm + 1} farmland")
    op.run(f"fill 198 {fy + 2} {zm + 1} 212 {fy + 2} {zm + 1} wheat[age=0]")
    op.run(f"setblock 196 {fy - 1} {zm} create:cart_assembler")
    op.run(f"fill 190 {fy} {zm} 214 {fy} {zm} minecraft:rail[shape=east_west]")
    op.run(f"setblock 196 {fy + 1} {zm} minecraft:oak_planks")
    op.run(f"setblock 196 {fy + 2} {zm} create:deployer[facing=south]", 0.5)
    give_held("minecraft:bone_meal", 32)
    op.use_on(196, fy + 2, zm, 2)
    op.pump(0.5)
    give_held("create:super_glue")
    op.use_on(196, fy + 1, zm, 2)
    op.pump(0.5)
    op.use_on(196, fy + 2, zm, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"setblock 196 {fy - 1} {zm + 1} minecraft:redstone_block")
    op.run(f"summon minecart 196.5 {fy} {zm}.5", 1.2)
    op.run(f"execute as @e[type=minecart,x=196.5,y={fy},z={zm}.5,distance=..1] run data merge entity @s {{Motion:[0.3d,0d,0d]}}", 0.2)
    for _ in range(6):
        op.pump(1.0)
    grown = [x for x in range(198, 213) if not passed(op, f"if block {x} {fy + 2} {zm + 1} minecraft:wheat[age=0]", 0.3)]
    expect(len(grown) >= 3, f"a moving deployer bone-meals the wheat it passes ({grown})")
    op.run("kill @e[type=minecart]", 0.3)

    # 127. A roller set to pave with stone bricks and fill straight down, pushed by a piston
    # with a chest of stone bricks: it lays the ground under its way and fills the pit there.
    zp = 1500
    near(152, fy, zp - 4)
    op.run(f"fill 146 {fy - 3} {zp - 1} 158 {fy + 2} {zp + 1} air")
    op.run(f"fill 146 {fy - 4} {zp - 1} 158 {fy - 4} {zp + 1} minecraft:stone")
    op.run(f"fill 146 {fy - 1} {zp - 1} 158 {fy - 1} {zp + 1} minecraft:stone")
    op.run(f"fill 153 {fy - 3} {zp} 155 {fy - 1} {zp} air")
    op.run(f"fill 147 {fy} {zp} 148 {fy} {zp} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 149 {fy} {zp} create:mechanical_piston[facing=east]")
    op.run(f"setblock 150 {fy} {zp} minecraft:chest[facing=north]")
    op.run(f"item replace block 150 {fy} {zp} container.0 with minecraft:stone_bricks 32")
    op.run(f"setblock 151 {fy} {zp} create:mechanical_roller[facing=east]", 0.4)
    give_held("minecraft:stone_bricks")
    op.use_on(151, fy, zp, 1)
    op.pump(0.6)
    op.run("clear CreateOp", 0.3)
    op.use_on(151, fy, zp, 1)
    op.pump(0.6)
    t = " ".join(op.said[-3:]) if hasattr(op, "said") else ""
    op.run(f"setblock 149 {fy} {zp - 1} create:creative_motor[facing=south]")
    for _ in range(5):
        op.pump(1.5)
    if not passed(op, f"if block 153 {fy - 1} {zp} minecraft:stone_bricks"):
        op.run(f"setblock 149 {fy} {zp - 1} air")
        op.run(f"setblock 149 {fy} {zp + 1} create:creative_motor[facing=north]")
        for _ in range(5):
            op.pump(1.5)
    ground = [x for x in range(152, 156) if passed(op, f"if block {x} {fy - 1} {zp} minecraft:stone_bricks")]
    filled = [y for y in (fy - 2, fy - 3) if passed(op, f"if block 153 {y} {zp} minecraft:stone_bricks")]
    expect(len(ground) >= 2 and filled, f"a roller paves its way and fills the pit under it ({ground}, {filled})")

    # 128. A storage interface riding a cart (slimed onto its chest) stands before a standing one: a hopper over the
    # standing one fills the chest on the cart through the two.
    zi = 1520
    near(193, fy, zi - 3)
    op.run(f"fill 186 {fy - 1} {zi - 2} 200 {fy + 4} {zi + 1} air")
    op.run(f"fill 186 {fy - 2} {zi - 2} 200 {fy - 2} {zi + 1} minecraft:stone")
    op.run(f"setblock 190 {fy - 1} {zi} create:cart_assembler")
    op.run(f"setblock 190 {fy - 1} {zi + 1} minecraft:redstone_block")
    op.run(f"fill 189 {fy} {zi} 199 {fy} {zi} minecraft:rail[shape=east_west]")
    op.run(f"setblock 190 {fy + 1} {zi} minecraft:chest", 0.3)
    op.run(f"setblock 190 {fy + 2} {zi} minecraft:slime_block")
    op.run(f"setblock 190 {fy + 3} {zi} create:portable_storage_interface[facing=north]", 0.3)
    op.run(f"summon minecart 190.5 {fy} {zi}.5", 1.5)
    op.run(f"setblock 190 {fy + 3} {zi - 1} create:portable_storage_interface[facing=south]", 0.5)
    op.run(f'setblock 190 {fy + 4} {zi - 1} minecraft:hopper[facing=down]{{Items:[{{Slot:0b,id:"minecraft:dirt",count:5}}]}}', 0.5)
    t = ""
    moved = False
    for _ in range(8):
        op.pump(1.0)
        t = info(op, 190, fy + 3, zi - 1)
        moved = passed(op, f"if entity @e[type=minecart,distance=..20,nbt={{}}]") and not passed(op, f"if block 190 {fy + 4} {zi - 1} minecraft:hopper{{Items:[{{Slot:0b,id:\"minecraft:dirt\",count:5}}]}}")
        if moved:
            break
    left = "".join(op.run(f"data get block 190 {fy + 4} {zi - 1} Items", 0.4))
    expect("moving structure" in t and moved, f"a storage interface on a cart takes items from a standing one ({t} / {left})")

    # 129. A schedule stop that waits for cargo: the train stays at Nu until its barrel holds
    # more than 2 coal, which a hopper puts in through a storage interface on the train and
    # a standing one, then it goes on to Xi.
    zt = 1540
    near(224, fy, zt - 4)
    op.run(f"fill 218 {fy} {zt - 2} 244 {fy + 3} {zt + 2} air")
    op.run(f"fill 220 {fy} {zt} 242 {fy} {zt} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zt + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zt} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zt} minecraft:barrel[facing=up]")
    op.run(f"setblock 225 {fy + 1} {zt} create:portable_storage_interface[facing=north]")
    op.run(f"setblock 226 {fy + 1} {zt} create:controls[facing=east]")
    op.run(f"setblock 227 {fy + 1} {zt} create:small_bogey[facing=east]", 0.5)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zt, 2)
    op.pump(0.5)
    op.use_on(227, fy + 1, zt, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} name Nu", 0.3)
    op.run(f"create station 238 {fy} {zt + 1} name Xi", 0.3)
    op.run(f"create station 222 {fy} {zt + 1} assemble", 0.6)
    op.run(f"create station 222 {fy} {zt + 1} schedule 0 Nu [items coal > 2], Xi", 0.3)
    op.pump(4.0)
    held = "a train is here" in info(op, 222, fy, zt + 1)
    # The train stops with its pivot bogey on the station's mark, a block back from where it
    # was put together: its interface is then at 224.
    op.run(f"setblock 224 {fy + 1} {zt - 1} create:portable_storage_interface[facing=south]", 0.4)
    op.run(f'setblock 224 {fy + 2} {zt - 1} minecraft:hopper[facing=down]{{Items:[{{Slot:0b,id:"minecraft:coal",count:3}}]}}', 0.4)
    near(236, fy, zt - 4)
    there = ""
    for _ in range(20):
        op.pump(1.0)
        there = info(op, 238, fy, zt + 1)
        if "a train is here" in there:
            break
    op.run(f"create station 238 {fy} {zt + 1} apart", 0.8)
    expect(held and "a train is here" in there, f"the train waits at Nu for its cargo, then goes to Xi ({held}, {there})")

    # 130. A display link on a command block writes the best scores of the objective named in
    # its text on a display board.
    import re
    zs = 1560
    near(212, fy, zs - 3)
    op.run(f"fill 206 {fy} {zs - 1} 218 {fy + 3} {zs + 3} air")
    op.run("scoreboard objectives add laps dummy", 0.2)
    op.run("scoreboard players set Alice laps 7", 0.2)
    op.run("scoreboard players set Bob laps 12", 0.2)
    op.run(f"setblock 210 {fy} {zs} minecraft:command_block", 0.3)
    op.run(f"fill 213 {fy} {zs + 2} 214 {fy + 1} {zs + 2} create:display_board[facing=south]", 0.4)
    near(212, fy, zs + 4)  # in front of the board
    give_held("create:display_link")
    op.use_on(213, fy + 1, zs + 2, 3)
    op.pump(0.6)
    op.use_on(210, fy, zs, 1)
    op.pump(0.8)
    op.run("clear CreateOp", 0.3)
    op.run(f"create link 210 {fy + 1} {zs} laps", 0.3)
    t = ""
    for _ in range(5):
        op.pump(1.0)
        t = info(op, 213, fy + 1, zs + 2)
        if "Bob: 12" in t:
            break
    expect(re.search(r"Bob: 12.*Alice: 7", t) is not None, f"a display link writes a scoreboard on a board ({t} / {info(op, 210, fy + 1, zs)})")

    # 131. An item vault pushed by a piston keeps its items on the way and where it stops.
    zv = 1580
    near(152, fy, zv - 4)
    op.run(f"fill 146 {fy} {zv - 1} 158 {fy + 2} {zv + 1} air")
    op.run(f"fill 146 {fy - 1} {zv - 1} 158 {fy - 1} {zv + 1} minecraft:stone")
    op.run(f"fill 147 {fy} {zv} 148 {fy} {zv} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 149 {fy} {zv} create:mechanical_piston[facing=east]")
    op.run(f"setblock 150 {fy} {zv} create:item_vault[facing=east]", 0.4)
    op.run(f'setblock 150 {fy + 1} {zv} minecraft:hopper[facing=down]{{Items:[{{Slot:0b,id:"minecraft:iron_ingot",count:5}}]}}', 0.4)
    full = ""
    for _ in range(6):
        op.pump(1.0)
        full = info(op, 150, fy, zv)
        if "iron_ingot x5" in full:
            break
    op.run(f"setblock 150 {fy + 1} {zv} air", 0.3)
    op.run(f"setblock 149 {fy} {zv - 1} create:creative_motor[facing=south]")
    for _ in range(5):
        op.pump(1.5)
    if passed(op, f"if block 150 {fy} {zv} create:item_vault"):
        op.run(f"setblock 149 {fy} {zv - 1} air")
        op.run(f"setblock 149 {fy} {zv + 1} create:creative_motor[facing=north]")
        for _ in range(5):
            op.pump(1.5)
    at = next((x for x in range(151, 156) if passed(op, f"if block {x} {fy} {zv} create:item_vault")), None)
    kept = info(op, at, fy, zv) if at else ""
    dropped = passed(op, f"if entity @e[type=item,x=150,y={fy},z={zv},distance=..6]")
    expect("iron_ingot x5" in full and "iron_ingot x5" in kept and not dropped, f"a pushed vault keeps its items ({full} / {at}: {kept} / dropped {dropped})")

    # 132. A fluid tank pushed by a piston keeps its water on the way and where it stops.
    zk = 1600
    near(152, fy, zk - 3)
    op.run(f"fill 146 {fy} {zk - 1} 158 {fy + 2} {zk + 1} air")
    op.run(f"fill 146 {fy - 1} {zk - 1} 158 {fy - 1} {zk + 1} minecraft:stone")
    op.run(f"fill 147 {fy} {zk} 148 {fy} {zk} create:piston_extension_pole[facing=east]")
    op.run(f"setblock 149 {fy} {zk} create:mechanical_piston[facing=east]")
    op.run(f"setblock 150 {fy} {zk} create:fluid_tank", 0.5)
    give_held("minecraft:water_bucket")
    poured = use_until(150, fy, zk, 1, "minecraft:water 1000")
    op.run("clear CreateOp", 0.3)
    op.run(f"setblock 149 {fy} {zk - 1} create:creative_motor[facing=south]")
    for _ in range(5):
        op.pump(1.5)
    if passed(op, f"if block 150 {fy} {zk} create:fluid_tank"):
        op.run(f"setblock 149 {fy} {zk - 1} air")
        op.run(f"setblock 149 {fy} {zk + 1} create:creative_motor[facing=north]")
        for _ in range(5):
            op.pump(1.5)
    at = next((x for x in range(151, 156) if passed(op, f"if block {x} {fy} {zk} create:fluid_tank")), None)
    kept = info(op, at, fy, zk) if at else ""
    expect(poured and "minecraft:water 1000" in kept, f"a pushed tank keeps its water ({poured} / {at}: {kept})")

    # 133. Contraption controls riding a cart can be switched with a click while it moves:
    # the click lands on the box Flint puts where the block is.
    zc4 = 1620
    near(193, fy, zc4 - 3)
    op.run(f"fill 186 {fy - 1} {zc4 - 2} 200 {fy + 4} {zc4 + 1} air")
    op.run(f"fill 186 {fy - 2} {zc4 - 2} 200 {fy - 2} {zc4 + 1} minecraft:stone")
    op.run(f"setblock 190 {fy - 1} {zc4} create:cart_assembler")
    op.run(f"setblock 190 {fy - 1} {zc4 + 1} minecraft:redstone_block")
    op.run(f"fill 189 {fy} {zc4} 199 {fy} {zc4} minecraft:rail[shape=east_west]")
    op.run(f"setblock 190 {fy + 1} {zc4} minecraft:slime_block")
    op.run(f"setblock 190 {fy + 2} {zc4} create:contraption_controls[facing=north]", 0.3)
    op.run(f"tp CreateOp 190.5 {fy} {zc4 - 2}.5 0 0", 0.5)
    before = len(op.events)
    op.run(f"summon minecart 190.5 {fy} {zc4}.5", 2.0)
    boxes = [e[1] for e in op.events[before:] if e[0] == "add_entity" and e[2] == 72]
    said = b""
    for eid in boxes:
        op.pk.clear()
        op.send(26, javabot.vi(eid) + javabot.vi(0) + b"\x00" + b"\x00")
        op.pump(0.8)
        said += b"".join(d for _, d in op.pk)
    expect(boxes and b"actors" in said and "off".encode() in said, f"contraption controls on a cart switch with a click ({boxes}, {said[-120:]!r})")

    # 134. A potion poured into a tank is a potion fluid of its kind, and a glass bottle filled
    # from the tank is that potion again.
    zq2 = 1640
    near(100, fy, zq2 - 2)
    op.run(f"fill 98 {fy} {zq2 - 1} 102 {fy + 2} {zq2 + 1} air")
    op.run(f"setblock 100 {fy} {zq2} create:fluid_tank", 0.5)
    give_held('minecraft:potion[potion_contents={potion:"minecraft:swiftness"}]')
    poured = use_until(100, fy, zq2, 1, "potion#swiftness 250")
    give_held("minecraft:glass_bottle")
    op.use_on(100, fy, zq2, 1)
    op.pump(0.8)
    inv = "".join(op.run("data get entity CreateOp Inventory", 0.5))
    op.run("clear CreateOp", 0.3)
    expect(poured and "minecraft:swiftness" in inv, f"a potion goes into a tank and back into a bottle ({poured} / {info(op, 100, fy, zq2)} / {inv[-160:]})")

    # 135. A train door set down in the world opens with a click, both halves.
    zd = 1660
    near(100, fy, zd - 2)
    op.run(f"fill 98 {fy} {zd - 1} 102 {fy + 2} {zd + 1} air")
    op.run(f"setblock 100 {fy} {zd} create:train_door[facing=north,half=lower,hinge=left,open=false,powered=false]")
    op.run(f"setblock 100 {fy + 1} {zd} create:train_door[facing=north,half=upper,hinge=left,open=false,powered=false]", 0.4)
    op.run("clear CreateOp", 0.3)
    opened = False
    for _ in range(3):
        op.use_on(100, fy, zd, 2)
        op.pump(0.6)
        opened = passed(op, f"if block 100 {fy} {zd} create:train_door[open=true]") and passed(op, f"if block 100 {fy + 1} {zd} create:train_door[open=true]")
        if opened:
            break
    expect(opened, "a train door opens with a click, both halves")

    # 136. A train with a train door aboard opens it at the station it stops at.
    zt2 = 1680
    near(224, fy, zt2 - 4)
    op.run(f"fill 218 {fy} {zt2 - 2} 244 {fy + 4} {zt2 + 2} air")
    op.run(f"fill 220 {fy} {zt2} 242 {fy} {zt2} create:track[facing=east]")
    op.run(f"setblock 222 {fy} {zt2 + 1} create:track_station")
    op.run(f"setblock 238 {fy} {zt2 + 1} create:track_station")
    op.run(f"setblock 223 {fy + 1} {zt2} create:small_bogey[facing=east]")
    op.run(f"setblock 224 {fy + 1} {zt2} create:railway_casing")
    op.run(f"setblock 224 {fy + 2} {zt2} create:train_door[facing=north,half=lower,hinge=left,open=false,powered=false]")
    op.run(f"setblock 224 {fy + 3} {zt2} create:train_door[facing=north,half=upper,hinge=left,open=false,powered=false]")
    op.run(f"setblock 225 {fy + 1} {zt2} create:controls[facing=east]")
    op.run(f"setblock 226 {fy + 1} {zt2} create:small_bogey[facing=east]", 0.5)
    give_held("create:super_glue")
    op.use_on(223, fy + 1, zt2, 2)
    op.pump(0.5)
    op.use_on(226, fy + 1, zt2, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station 222 {fy} {zt2 + 1} name Omicron", 0.3)
    op.run(f"create station 238 {fy} {zt2 + 1} name Pi", 0.3)
    op.run(f"create station 222 {fy} {zt2 + 1} assemble", 0.6)
    op.run(f"create station 222 {fy} {zt2 + 1} schedule 0 Pi", 0.3)
    near(236, fy, zt2 - 4)
    there = ""
    for _ in range(20):
        op.pump(1.0)
        there = info(op, 238, fy, zt2 + 1)
        if "a train is here" in there:
            break
    op.pump(1.0)
    op.run(f"create station 238 {fy} {zt2 + 1} apart", 0.8)
    door_open = [x for x in range(226, 244) if passed(op, f"if block {x} {fy + 2} {zt2} create:train_door[open=true]", 0.2)]
    expect("a train is here" in there and door_open, f"a train's door opens at the station it stops at ({there}, open at {door_open})")

    # 139. With the Maps plugin on the server (its web map at CREATE_MAPS, like
    # http://127.0.0.1:8124), its maps show the stations and the trains going between them.
    maps = __import__("os").environ.get("CREATE_MAPS")
    if maps:
        import urllib.request

        def marks():
            try:
                return [m.get("name", "") for m in __import__("json").loads(urllib.request.urlopen(maps + "/markers.json", timeout=3).read()).get("markers", [])]
            except Exception as e:  # noqa: BLE001
                return [f"error {e}"]

        zt3 = 1720
        near(224, fy, zt3 - 4)
        op.run(f"fill 218 {fy} {zt3 - 2} 244 {fy + 4} {zt3 + 2} air")
        op.run(f"fill 220 {fy} {zt3} 242 {fy} {zt3} create:track[facing=east]")
        op.run(f"setblock 222 {fy} {zt3 + 1} create:track_station")
        op.run(f"setblock 238 {fy} {zt3 + 1} create:track_station")
        op.run(f"setblock 223 {fy + 1} {zt3} create:small_bogey[facing=east]")
        op.run(f"setblock 224 {fy + 1} {zt3} create:railway_casing")
        op.run(f"setblock 225 {fy + 1} {zt3} create:controls[facing=east]")
        op.run(f"setblock 226 {fy + 1} {zt3} create:small_bogey[facing=east]", 0.5)
        give_held("create:super_glue")
        op.use_on(223, fy + 1, zt3, 2)
        op.pump(0.5)
        op.use_on(226, fy + 1, zt3, 2)
        op.pump(0.5)
        op.run("clear CreateOp", 0.3)
        op.run(f"create station 222 {fy} {zt3 + 1} name Rho", 0.3)
        op.run(f"create station 238 {fy} {zt3 + 1} name Sigma", 0.3)
        op.run(f"create station 222 {fy} {zt3 + 1} assemble", 0.6)
        op.run(f"create station 222 {fy} {zt3 + 1} schedule 5 Sigma", 0.3)
        seen = set()
        for _ in range(16):
            op.pump(1.0)
            seen |= set(marks())
            if "Train at Sigma" in seen:
                break
        op.run(f"create station 238 {fy} {zt3 + 1} apart", 0.8)
        op.pump(2.5)
        after = marks()
        expect({"Station Rho", "Station Sigma"} <= seen and {"Train to Sigma", "Train at Sigma"} <= seen and not any(m.startswith("Train ") and m.endswith("Sigma") for m in after),
               f"the maps show the stations and the train between them ({sorted(seen)}, after: {after})")

    # 140. A cart whose storage interface passes a standing one stops there while a hopper
    # over the standing one sends its dirt across, then rolls on (`PortableStorageInterface
    # Movement`'s stall).
    zi2 = 1740
    near(193, fy, zi2 - 3)
    op.run(f"kill @e[type=minecart,x=195,y={fy},z={zi2},distance=..20]", 0.3)
    op.run(f"fill 186 {fy - 1} {zi2 - 2} 204 {fy + 4} {zi2 + 1} air")
    op.run(f"fill 186 {fy - 2} {zi2 - 2} 204 {fy - 1} {zi2 + 1} minecraft:stone")
    op.run(f"setblock 190 {fy - 1} {zi2} create:cart_assembler")
    op.run(f"setblock 190 {fy - 1} {zi2 + 1} minecraft:redstone_block")
    op.run(f"fill 189 {fy} {zi2} 203 {fy} {zi2} minecraft:rail[shape=east_west]")
    op.run(f"fill 191 {fy - 1} {zi2} 193 {fy - 1} {zi2} minecraft:redstone_block")
    op.run(f"fill 191 {fy} {zi2} 193 {fy} {zi2} minecraft:powered_rail[shape=east_west,powered=true]")
    op.run(f"setblock 190 {fy + 1} {zi2} minecraft:chest", 0.3)
    op.run(f"setblock 190 {fy + 2} {zi2} minecraft:slime_block")
    op.run(f"setblock 190 {fy + 3} {zi2} create:portable_storage_interface[facing=north]", 0.3)
    op.run(f"summon minecart 190.5 {fy} {zi2}.5", 1.5)
    op.run(f"setblock 195 {fy + 3} {zi2 - 1} create:portable_storage_interface[facing=south]", 0.3)
    op.run(f'setblock 195 {fy + 4} {zi2 - 1} minecraft:hopper[facing=down]{{Items:[{{Slot:0b,id:"minecraft:dirt",count:3}}]}}', 0.3)
    op.run(f"execute as @e[type=minecart,x=190.5,y={fy},z={zi2}.5,distance=..2] run data merge entity @s {{Motion:[0.7d,0d,0d]}}", 0.1)

    def cart_x():
        r = "".join(op.run(f"execute as @e[type=minecart,x=195,y={fy},z={zi2},distance=..12] run data get entity @s Pos[0]", 0.05))
        m = __import__("re").findall(r"(-?\d+\.\d+)d", r)
        return float(m[0]) if m else None

    xs = []
    for _ in range(40):
        op.pump(0.2)
        xs.append(cart_x())
    at_psi = [x for x in xs if x is not None and abs(x - 195.5) < 0.9]
    left = "".join(op.run(f"data get block 195 {fy + 4} {zi2 - 1} Items", 0.4))
    emptied = "dirt" not in left
    expect(len(at_psi) >= 4 and emptied and xs[-1] is not None and xs[-1] > 196.6,
           f"a passing cart stops at a storage interface while it trades, then rolls on ({[round(x, 1) if x else x for x in xs]}, {left})")

    # 141. A powered gantry shaft line carries no carriage: a motor turning the carriage turns
    # the whole line through its pinion instead (`GantryShaftBlock` POWERED).
    zg2 = 1760
    near(142, fy, zg2 - 5)
    op.run(f"fill 138 {fy} {zg2 - 3} 147 {fy + 3} {zg2 + 1} air")
    op.run(f"fill 140 {fy} {zg2} 145 {fy} {zg2} create:gantry_shaft[facing=east]")
    op.run(f"setblock 140 {fy} {zg2 + 1} minecraft:redstone_block")
    op.run(f"setblock 142 {fy + 1} {zg2} create:gantry_carriage[facing=up]")
    op.run(f"setblock 142 {fy + 2} {zg2} minecraft:stone", 0.3)
    op.run(f"setblock 142 {fy + 1} {zg2 - 1} create:shaft[axis=z]")
    op.run(f"setblock 142 {fy + 1} {zg2 - 2} create:creative_motor[facing=south]", 1.0)
    op.pump(2.0)
    far = info(op, 145, fy, zg2)
    stayed = passed(op, f"if block 142 {fy + 1} {zg2} create:gantry_carriage") and passed(op, f"if block 142 {fy + 2} {zg2} minecraft:stone")
    expect("16 RPM" in far and stayed, f"a carriage on a powered gantry line turns the line instead of running along it ({far}, stayed {stayed})")

    # 142. Turning parts can be seen to turn: a shaft and cogwheels a motor drives stand
    # as models that spin (their blocks show nothing then), and stand still as blocks
    # again when the motor goes.
    zv = 1780
    near(102, fy, zv - 4)
    op.run(f"fill 98 {fy} {zv - 2} 108 {fy + 3} {zv + 2} air")
    op.run(f"setblock 100 {fy} {zv} create:creative_motor[facing=east]")
    op.run(f"setblock 101 {fy} {zv} create:shaft[axis=x]")
    op.run(f"setblock 102 {fy} {zv} create:cogwheel[axis=x]")
    op.run(f"setblock 102 {fy + 1} {zv} create:cogwheel[axis=x]")
    op.run(f"setblock 103 {fy} {zv} create:flywheel[axis=x]", 1.5)
    op.pump(1.0)
    turning = [passed(op, f"if block {x} {y} {zv} {b}[turning=turning]") for x, y, b in ((101, fy, "create:shaft"), (102, fy, "create:cogwheel"), (102, fy + 1, "create:cogwheel"), (103, fy, "create:flywheel"))]
    models = [passed(op, f"if entity @e[type=!player,x={x + 0.5},y={y + 0.5},z={zv + 0.5},distance=..0.3]") for x, y in ((101, fy), (102, fy), (102, fy + 1), (103, fy))]
    op.run(f"setblock 100 {fy} {zv} air", 1.0)
    op.pump(1.0)
    still = [passed(op, f"if block {x} {y} {zv} {b}[turning=still]") for x, y, b in ((101, fy, "create:shaft"), (102, fy, "create:cogwheel"), (102, fy + 1, "create:cogwheel"), (103, fy, "create:flywheel"))]
    gone = not any(passed(op, f"if entity @e[type=!player,x={x + 0.5},y={y + 0.5},z={zv + 0.5},distance=..0.3]") for x, y in ((101, fy), (102, fy), (102, fy + 1), (103, fy)))
    expect(all(turning) and all(models) and all(still) and gone, f"turning parts show as spinning models, and as still blocks once they stop ({turning}, {models}, {still}, {gone})")

    # 143. A hand crank turned by hand spins as its own model (a crank facing north, so
    # its model stands turned on its side), and stands still again when let go.
    zv = 1780
    near(102, fy, zv - 4)
    op.run(f"fill 98 {fy} {zv - 2} 108 {fy + 3} {zv + 2} air")
    op.run(f"setblock 104 {fy} {zv} create:hand_crank[facing=north]")
    op.run(f"setblock 104 {fy} {zv + 1} create:shaft[axis=z]", 0.5)
    op.run("clear CreateOp", 0.3)
    spun = []
    for check in (f"if block 104 {fy} {zv} create:hand_crank[turning=turning]",
                  f"if entity @e[type=!player,x=104.5,y={fy + 0.5},z={zv + 0.5},distance=..0.3]",
                  f"if entity @e[type=!player,x=104.5,y={fy + 0.5},z={zv + 1.5},distance=..0.3]"):
        for _ in range(3):
            op.use_on(104, fy, zv, 2)
            op.pump(0.25)
        spun.append(passed(op, check))
    op.pump(2.0)
    spun.append(passed(op, f"if block 104 {fy} {zv} create:hand_crank[turning=still]"))
    spun.append(not passed(op, f"if entity @e[type=!player,x=104.5,y={fy + 0.5},z={zv + 0.5},distance=..0.3]"))
    expect(all(spun), f"a hand crank turned by hand spins as a model with the shaft it drives, then stops ({spun})")

    # 144. A train burns furnace fuel from the barrels on it (`Train.burnFuel`): one coal
    # from the first barrel is gone when it gets there; a second train burning a lava
    # bucket gets the empty bucket back.
    zt = 1820
    burned = []
    for fuel, left in (("coal", 'count: 2, Slot: 0b, id: "minecraft:coal"'), ("lava_bucket", 'id: "minecraft:bucket"')):
        near(224, fy, zt - 4)
        op.run(f"fill 218 {fy} {zt - 2} 244 {fy + 3} {zt + 2} air")
        op.run(f"fill 220 {fy} {zt} 242 {fy} {zt} create:track[facing=east]")
        op.run(f"setblock 222 {fy} {zt + 1} create:track_station")
        op.run(f"setblock 238 {fy} {zt + 1} create:track_station")
        op.run(f"setblock 223 {fy + 1} {zt} create:small_bogey[facing=east]")
        op.run(f'setblock 224 {fy + 1} {zt} minecraft:barrel[facing=up]{{Items:[{{Slot:0b,id:"minecraft:{fuel}",count:{3 if fuel == "coal" else 1}}}]}}')
        op.run(f"setblock 225 {fy + 1} {zt} minecraft:oak_planks")
        op.run(f"setblock 226 {fy + 1} {zt} create:controls[facing=east]")
        op.run(f"setblock 227 {fy + 1} {zt} create:small_bogey[facing=east]", 0.5)
        give_held("create:super_glue")
        op.use_on(223, fy + 1, zt, 2)
        op.pump(0.5)
        op.use_on(227, fy + 1, zt, 2)
        op.pump(0.5)
        op.run("clear CreateOp", 0.3)
        op.run(f"create station 222 {fy} {zt + 1} name Pi{fuel}", 0.3)
        op.run(f"create station 238 {fy} {zt + 1} name Rho{fuel}", 0.3)
        op.run(f"create station 222 {fy} {zt + 1} assemble", 0.6)
        op.run(f"create station 222 {fy} {zt + 1} schedule 30 Rho{fuel}", 0.3)
        near(236, fy, zt - 4)
        for _ in range(20):
            op.pump(1.0)
            if "a train is here" in info(op, 238, fy, zt + 1):
                break
        op.run(f"create station 238 {fy} {zt + 1} apart", 0.8)
        got = "".join("".join(op.run(f"data get block {x} {fy + 1} {zt} Items", 0.3)) for x in range(230, 242) if passed(op, f"if block {x} {fy + 1} {zt} minecraft:barrel", 0.3))
        burned.append((left in got, got[-120:] or info(op, 238, fy, zt + 1)))
        zt += 10
    expect(all(b for b, _ in burned), f"a train burns fuel from its barrel, giving a lava bucket's bucket back ({burned})")

    # 145. A fan blowing through lava sets a mob alight (`BlastingType.affectEntity`), and
    # through water puts it out again (`SplashingType`).
    zg = 1870
    near(204, fy, zg - 4)
    op.run(f"fill 198 {fy} {zg - 2} 210 {fy + 3} {zg + 2} air")
    op.run(f"fill 198 {g} {zg - 2} 210 {g} {zg + 2} stone")
    op.run(f"setblock 200 {fy} {zg} create:creative_motor[facing=east]")
    op.run(f"setblock 201 {fy} {zg} create:encased_fan[facing=east]")
    op.run(f"setblock 202 {fy} {zg} lava")
    op.run(f"fill 206 {fy} {zg - 1} 206 {fy + 2} {zg + 1} stone")
    op.run(f"fill 203 {fy} {zg - 1} 205 {fy + 2} {zg - 1} glass")
    op.run(f"fill 203 {fy} {zg + 1} 205 {fy + 2} {zg + 1} glass", 0.5)
    op.run(f"summon iron_golem 205.5 {fy} {zg}.5 {{NoAI:1b}}", 0.5)
    def fire():
        out = "".join(op.run(f"data get entity @e[type=iron_golem,limit=1,x=205,y={fy},z={zg},distance=..3] Fire", 0.4))
        m = re.search(r"data: (-?[0-9]+)s", out)
        return int(m.group(1)) if m else None
    import re
    burning = None
    for _ in range(6):
        op.pump(1.0)
        burning = fire()
        if burning and burning > 20:
            break
    # Clear the lava that flowed on first: water meeting it would make stone in the way.
    op.run(f"fill 202 {fy} {zg} 204 {fy} {zg} air", 0.3)
    op.run(f"setblock 202 {fy} {zg} water", 0.4)
    out_again = None
    for _ in range(6):
        op.pump(1.0)
        out_again = fire()
        if out_again is not None and out_again <= 0:
            break
    op.run(f"kill @e[type=iron_golem,x=205,y={fy},z={zg},distance=..3]")
    op.run(f"fill 198 {fy} {zg - 2} 210 {fy + 3} {zg + 2} air", 0.4)
    expect(bool(burning and burning > 20) and out_again is not None and out_again <= 0, f"a fan through lava sets a mob alight, through water puts it out ({burning}, {out_again})")

    # 146. Potato cannon shots of different kinds that meet in the air pop each other and
    # give Veggie Fireworks: a carrot fired straight up, then a potato after it, which
    # meets the carrot as it falls back.
    zc = 1890
    near(150, fy, zc)
    op.run(f"fill 148 {fy} {zc - 2} 152 {fy + 30} {zc + 2} air")
    near(150, fy, zc)
    give_held("create:potato_cannon")
    op.run("give CreateOp minecraft:carrot 1", 0.4)
    op.use_item(0.0, -90.0)
    op.pump(1.0)
    op.run("give CreateOp minecraft:potato 1", 0.3)
    op.use_item(0.0, -90.0)
    got = False
    for _ in range(8):
        op.pump(0.5)
        got = has_adv("potato_cannon_collide")
        if got:
            break
    op.run("clear CreateOp", 0.3)
    expect(got, "a carrot and a potato from the potato cannon meet in the air: Veggie Fireworks")

    # 147. Trains through a nether portal (`PortalTrackProvider`): a player going through
    # the portal links it with the one in the Nether; track laid into it then goes on from
    # the Nether portal, and a train on a schedule to a station in the Nether runs into the
    # portal and comes out there with its cargo, then on to that station.
    zp = 2700
    ow, nx, nz, ny = 1700, 212, 336, 70
    nether = "execute in minecraft:the_nether run "
    op.run("gamemode creative CreateOp", 0.3)
    op.run(f"forceload add {ow - 16} {zp - 4} {ow + 16} {zp + 24}", 0.5)
    op.run(nether + f"forceload add {nx - 12} {nz - 24} {nx + 12} {nz + 8}", 2.0)
    near(ow, fy, zp + 6)
    op.run(f"fill {ow - 3} {fy} {zp - 2} {ow + 4} {fy + 5} {zp + 22} air")
    op.run(f"fill {ow - 3} {g} {zp - 2} {ow + 4} {g} {zp + 22} stone")
    op.run(f"fill {ow - 1} {g} {zp} {ow + 2} {fy + 3} {zp} obsidian")
    op.run(f"fill {ow} {fy} {zp} {ow + 1} {fy + 2} {zp} nether_portal[axis=x]", 0.5)
    # The Nether side: a room with a lit portal where the overworld one leads, and track
    # (all but the first piece) to a station.
    op.run(nether + f"fill {nx - 6} {ny - 1} {nz - 22} {nx + 6} {ny + 5} {nz + 4} air", 1.0)
    op.run(nether + f"fill {nx - 6} {ny - 2} {nz - 22} {nx + 6} {ny - 2} {nz + 4} netherrack")
    op.run(nether + f"fill {nx - 1} {ny - 1} {nz} {nx + 2} {ny + 3} {nz} obsidian")
    op.run(nether + f"fill {nx - 6} {ny - 1} {nz - 22} {nx + 6} {ny - 1} {nz - 1} netherrack")
    op.run(nether + f"fill {nx} {ny} {nz} {nx + 1} {ny + 2} {nz} nether_portal[axis=x]")
    op.run(nether + f"fill {nx} {ny} {nz - 20} {nx} {ny} {nz - 2} create:track[facing=north]")
    op.run(nether + f"setblock {nx + 1} {ny} {nz - 12} create:track_station", 0.5)
    # Through the portal and back: now the two are linked.
    op.run(f"tp CreateOp {ow + 0.5} {fy} {zp + 0.5}", 1.0)
    went = False
    for _ in range(10):
        op.pump(0.5)
        if any("the_nether" in x for x in op.run("execute if dimension minecraft:the_nether", 0.3)) or passed(op, "in minecraft:the_nether if entity @a[name=CreateOp]"):
            went = True
            break
    op.pump(1.0)
    op.run(f"create station {nx + 1} {ny} {nz - 12} name PortB{zp}", 0.3)
    op.run(f"execute in minecraft:overworld run tp CreateOp {ow + 0.5} {fy} {zp + 8.5}", 2.0)
    near(ow, fy, zp + 8)
    # Track into the portal: the piece beside it goes on from the Nether portal.
    op.run(f"fill {ow} {fy} {zp + 1} {ow} {fy} {zp + 18} create:track[facing=north]", 0.6)
    placed = passed(op, f"in minecraft:the_nether if block {nx} {ny} {nz - 1} create:track")
    # A train on it, with coal in a barrel, scheduled to the station in the Nether.
    op.run(f"setblock {ow + 1} {fy} {zp + 12} create:track_station")
    op.run(f"setblock {ow} {fy + 1} {zp + 10} create:small_bogey[facing=north]")
    op.run(f'setblock {ow} {fy + 1} {zp + 11} minecraft:barrel[facing=up]{{Items:[{{Slot:0b,id:"minecraft:coal",count:5}}]}}')
    op.run(f"setblock {ow} {fy + 1} {zp + 12} create:controls[facing=north]")
    op.run(f"setblock {ow} {fy + 1} {zp + 13} create:small_bogey[facing=north]", 0.5)
    give_held("create:super_glue")
    op.use_on(ow, fy + 1, zp + 10, 2)
    op.pump(0.5)
    op.use_on(ow, fy + 1, zp + 13, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station {ow + 1} {fy} {zp + 12} name PortA{zp}", 0.3)
    op.run(f"create station {ow + 1} {fy} {zp + 12} assemble", 0.6)
    op.run(f"create station {ow + 1} {fy} {zp + 12} schedule 30 PortB{zp}", 0.3)
    there = False
    for _ in range(30):
        op.pump(1.0)
        there = passed(op, f"in minecraft:the_nether if entity @e[type=!player,x={nx + 0.5},y={ny + 1},z={nz - 12 + 0.5},distance=..3]")
        if there:
            break
    left = not passed(op, f"if entity @e[type=!player,x={ow + 0.5},y={fy + 1},z={zp + 8},distance=..10]")
    # A second train, driven through: its driver comes out in the Nether still aboard, a
    # Dimensional Commuter.
    near(ow, fy, zp + 8)
    op.run(f"setblock {ow} {fy + 1} {zp + 10} create:small_bogey[facing=north]")
    op.run(f"setblock {ow} {fy + 1} {zp + 11} create:controls[facing=south]")
    op.run(f"setblock {ow} {fy + 1} {zp + 12} create:small_bogey[facing=north]", 0.5)
    give_held("create:super_glue")
    op.use_on(ow, fy + 1, zp + 10, 2)
    op.pump(0.5)
    op.use_on(ow, fy + 1, zp + 12, 2)
    op.pump(0.5)
    op.run("clear CreateOp", 0.3)
    op.run(f"create station {ow + 1} {fy} {zp + 12} assemble", 0.6)
    op.run(f"create station {ow + 1} {fy} {zp + 12} drive", 1.0)
    commuter = False
    for _ in range(24):
        op.send(43, bytes([0x01]))
        op.pump(0.5)
        if has_adv("train_portal"):
            commuter = True
            break
    op.send(43, bytes([0]))
    op.pump(0.5)
    aboard = "Vehicle" in "".join(op.run("data get entity CreateOp RootVehicle", 0.5))
    in_nether = passed(op, "in minecraft:the_nether if entity @a[name=CreateOp]")
    op.send(43, bytes([0x02]))
    op.pump(0.5)
    op.send(43, bytes([0]))
    op.run(f"execute in minecraft:overworld run tp CreateOp {ow + 0.5} {fy} {zp + 8.5}", 1.0)
    op.run("gamemode survival CreateOp", 0.3)
    op.run(f"forceload remove {ow - 16} {zp - 4} {ow + 16} {zp + 24}")
    op.run(nether + f"forceload remove {nx - 12} {nz - 24} {nx + 12} {nz + 8}", 0.3)
    expect(went and placed and there and left and commuter and in_nether, f"trains run through a nether portal: to a station in the Nether, and driven with their driver (went through {went}, track beyond {placed}, arrived {there}, gone here {left}, commuter {commuter}, driver in the Nether {in_nether}, still aboard {aboard})")

    # 148. Cogwheels are placed as Create places them (`CogWheelBlock.isValidCogwheelPosition`,
    # `CogwheelBlockItem`'s placement helpers): a small cog right beside a large one in
    # its plane is refused; used on the large one off its shaft, it goes on the diagonal,
    # where it meshes and turns; a small cog beside that small one is placed and turns too.
    import struct
    zc = 2800
    near(100, fy, zc - 4)
    op.run(f"fill 97 {fy} {zc - 3} 104 {fy + 3} {zc + 2} air")
    op.run(f"setblock 100 {fy} {zc} create:creative_motor[facing=up]")
    op.run(f"setblock 100 {fy + 1} {zc} create:large_cogwheel[axis=y]")
    op.run(f"setblock 101 {fy} {zc} minecraft:stone")
    op.run(f"setblock 102 {fy} {zc - 1} minecraft:stone", 1.0)
    give_held("create:cogwheel")
    op.use_on(101, fy, zc, 1)
    op.pump(0.8)
    refused = passed(op, f"if block 101 {fy + 1} {zc} minecraft:air")
    give_held("create:cogwheel")
    op.dig_seq += 1
    op.send(66, javabot.vi(0) + javabot.pos_long(100, fy + 1, zc) + javabot.vi(1) + struct.pack('>fff', 0.9, 1.0, 0.5) + b'\x00\x00' + javabot.vi(op.dig_seq))
    op.pump(0.8)
    diagonal = passed(op, f"if block 101 {fy + 1} {zc - 1} create:cogwheel[axis=y]")
    give_held("create:cogwheel")
    op.use_on(102, fy, zc - 1, 1)
    op.pump(1.5)
    beside = passed(op, f"if block 102 {fy + 1} {zc - 1} create:cogwheel[axis=y]")
    turning = [passed(op, f"if block {x} {fy + 1} {zc - 1} create:cogwheel[turning=turning]") for x in (101, 102)]
    op.run("clear CreateOp", 0.3)
    expect(refused and diagonal and beside and all(turning), f"cogwheels go where Create lets them: none beside a large one, the diagonal by its helper, and small beside small (refused {refused}, diagonal {diagonal}, beside {beside}, turning {turning})")

    # 149. A large water wheel lying flat turns with water flowing past it and spins as
    # its own model, its structure hidden under it; placed upright on the ground it goes a
    # block up so that it fits (`LargeWaterWheelBlockItem.place`), and with no room either
    # way it is not placed at all.
    zl = 2840
    near(100, fy, zl - 6)
    op.run(f"fill 95 {fy - 1} {zl - 4} 105 {fy - 1} {zl + 9} minecraft:stone")
    op.run(f"fill 95 {fy} {zl - 4} 105 {fy + 4} {zl + 9} air")
    op.run(f"fill 103 {fy} {zl - 4} 103 {fy} {zl + 4} minecraft:stone")
    op.run(f"fill 101 {fy} {zl - 4} 101 {fy} {zl - 2} minecraft:stone")
    op.run(f"fill 101 {fy} {zl + 2} 101 {fy} {zl + 4} minecraft:stone")
    op.run(f"setblock 102 {fy} {zl + 4} minecraft:stone")
    op.run(f"setblock 100 {fy} {zl} create:large_water_wheel[axis=y]", 1.0)
    op.run(f"setblock 102 {fy} {zl - 4} minecraft:water", 4.0)
    flat = []
    flat.append(passed(op, f"if block 100 {fy} {zl} create:large_water_wheel[turning=turning]"))
    flat.append(passed(op, f"if block 99 {fy} {zl - 1} create:water_wheel_structure[turning=turning]"))
    flat.append(passed(op, f"if entity @e[type=!player,x=100.5,y={fy + 0.5},z={zl + 0.5},distance=..0.3]"))
    winfo = "".join(op.run(f"create info 100 {fy} {zl}", 0.4))
    near(100, fy, zl + 4)
    give_held("create:large_water_wheel")
    op.look(0.0, 0.0)
    op.use_on(100, fy - 1, zl + 7, 1)
    op.pump(1.0)
    up = passed(op, f"if block 100 {fy + 1} {zl + 7} create:large_water_wheel") and not passed(op, f"if block 100 {fy + 1} {zl + 7} create:large_water_wheel[axis=y]")
    op.run(f"fill 98 {fy} {zl + 7} 102 {fy + 4} {zl + 7} air", 0.5)
    op.run(f"setblock 100 {fy + 2} {zl + 7} minecraft:stone", 0.3)
    give_held("create:large_water_wheel")
    op.use_on(100, fy - 1, zl + 7, 1)
    op.pump(1.0)
    none = passed(op, f"if block 100 {fy} {zl + 7} minecraft:air") and passed(op, f"if block 100 {fy + 1} {zl + 7} minecraft:air")
    op.run("clear CreateOp", 0.3)
    expect(all(flat) and up and none, f"a flat large water wheel turns as a model; an upright one fits on the ground or is refused (flat {flat}, {winfo[-120:]!r}, up {up}, refused {none})")

    # 137. Sand paper scrapes a stage of weathering off vanilla copper, and wears.
    zp = 1700
    near(100, fy, zp - 2)
    op.run(f"fill 98 {fy} {zp - 1} 102 {fy + 2} {zp + 1} air")
    op.run(f"setblock 100 {fy} {zp} minecraft:oxidized_copper", 0.4)
    give_held("create:sand_paper")
    op.use_on(100, fy, zp, 1)
    op.pump(0.6)
    scraped = passed(op, f"if block 100 {fy} {zp} minecraft:weathered_copper")
    inv = "".join(op.run("data get entity CreateOp SelectedItem", 0.5))
    expect(scraped and "damage" in inv, f"sand paper scrapes oxidized copper and wears ({scraped}, {inv[-160:]})")

    # 138. Sand paper held in use polishes the rose quartz in the other hand.
    give_held("create:sand_paper")
    op.run('item replace entity CreateOp weapon.offhand with recovery_compass[custom_data={"flint:item":"create:rose_quartz"}] 2', 0.4)
    op.use_item(0.0, 0.0)
    op.pump(2.5)
    inv = "".join(op.run("data get entity CreateOp Inventory", 0.5))
    op.run("clear CreateOp", 0.3)
    expect("create:polished_rose_quartz" in inv, f"sand paper held in use polishes rose quartz ({inv[-200:]})")

    # 150. A blast that takes one end of a vault loses no items: what does not fit into the rest drops.
    zb = 1760
    near(148, fy, zb - 4)
    op.run(f"fill 146 {fy} {zb - 2} 158 {fy + 4} {zb + 2} air")
    op.run(f"fill 146 {fy - 1} {zb - 2} 158 {fy - 1} {zb + 2} minecraft:obsidian")
    op.run(f"fill 150 {fy} {zb} 152 {fy} {zb} create:item_vault[facing=east]", 0.5)
    op.run(f'setblock 150 {fy + 1} {zb} minecraft:hopper[facing=down]{{Items:[{{Slot:0b,id:"minecraft:iron_ingot",count:20}}]}}', 0.4)
    full = ""
    for _ in range(14):
        op.pump(1.0)
        full = info(op, 150, fy, zb)
        if "iron_ingot x20" in full:
            break
    op.run(f"setblock 150 {fy + 1} {zb} obsidian", 0.3)
    # (The blast comes from the far end; obsidian keeps it from the near one.)
    op.run(f"summon tnt 153.6 {fy} {zb}.5 {{fuse:1}}", 1.5)
    left = [x for x in (150, 151, 152) if passed(op, f"if block {x} {fy} {zb} create:item_vault")]
    kept = sum(int(n) for n in __import__("re").findall(r"iron_ingot x(\d+)", info(op, left[0], fy, zb))) if left else 0
    lying = 0
    for line in op.run(f"execute as @e[type=item,x=151,y={fy},z={zb},distance=..12,nbt={{Item:{{id:\"minecraft:iron_ingot\"}}}}] run data get entity @s Item.count", 0.5):
        n = __import__("re").search(r"data: (\d+)", line)
        lying += int(n[1]) if n else 0
    expect("iron_ingot x20" in full and len(left) < 3 and kept + lying == 20, f"a blast loses nothing of a vault ({full}; left {left}, kept {kept}, lying {lying})")

    ok = sum(RESULTS)
    print(f"{ok}/{len(RESULTS)} passed")
    sys.exit(0 if ok == len(RESULTS) else 1)


if __name__ == "__main__":
    main()
