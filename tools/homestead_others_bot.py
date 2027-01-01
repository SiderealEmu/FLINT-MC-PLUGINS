#!/usr/bin/env python3
"""Whether the other plugins that change blocks themselves leave claimed land alone (the crate `claims`): Create's
machines, Skills' Tree Feller, Powderkeg's kegs, the ships of Tidewright and Skywright. As homestead_bot.py, with
homestead, create, skills, powderkeg, tidewright and skywright in plugins/ (about half a minute):

    python3 tools/homestead_bot.py ops > <server folder>/ops.json
    python3 tools/homestead_others_bot.py <flint tools folder> <host> <port> <outdir>
"""

import os
import sys

sys.path[:0] = [sys.argv[1], os.path.dirname(os.path.abspath(__file__))]
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402
from panel_words import Page  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op, ann, bob = (join(n, out) for n in ("HomeOp", "HomeAnn", "HomeBob"))
    for line in ("gamerule spawn_mobs false", "gamerule random_tick_speed 0", "difficulty peaceful", "gamemode survival @a", "gamemode creative HomeOp"):
        op.run(line, 0.1)
    y = int(round(op.pos[1]))

    def go(who, x, z):
        op.run(f"tp {who.name} {x}.5 {y} {z}.5 0 60", 0.1)
        who.pump(0.4)

    def put(x, h, z, block, wait=0.05):
        op.run(f"setblock {x} {y + h} {z} {block}", wait)

    def is_(x, h, z, block):
        return any("passed" in line for line in op.run(f"execute if block {x} {y + h} {z} {block}", 0.2))

    def use(who, x, h, z):
        who.chat.clear()
        who.use_on(x, y + h, z, 1)
        who.pump(0.8)
        return " | ".join(who.chat)

    # Ann has 95 to 105 each way.
    go(ann, 100, 100)
    ann.run("claim 5", 0.5)
    expect(any("11 by 11" in s for s in ann.chat), f"Ann has land ({ann.chat[-2:]})")
    go(op, 112, 100)
    go(bob, 112, 102)

    # All of these stand once at the border (x 106 is outside), and once where nobody has land (x 126).
    def drill(x, z):
        put(x, 0, z, "stone")
        put(x + 1, 0, z, "create:mechanical_drill[facing=west]")
        put(x + 2, 0, z, "create:creative_motor[facing=west]")

    def piston(x, z):
        """It pushes a block from two blocks outside towards x; which way round it has to turn is tried by the other motor."""
        op.run(f"fill {x + 4} {y} {z} {x + 6} {y} {z} create:piston_extension_pole[facing=west]", 0.05)
        put(x + 3, 0, z, "create:mechanical_piston[facing=west]")
        put(x + 2, 0, z, "gold_block")

    drill(105, 98)
    drill(125, 98)
    piston(105, 102)
    piston(125, 102)
    for side, way in ((-1, "south"), (1, "north")):
        for x in (108, 128):
            put(x, 0, 102 - side, "air")
            put(x, 0, 102 + side, f"create:creative_motor[facing={way}]")
        op.pump(5)
        if not is_(127, 0, 102, "gold_block"):
            break
    expect(is_(125, 0, 98, "air"), "a drill breaks the stone before it")
    expect(is_(105, 0, 98, "stone"), "but not on Ann's land")
    pushed = [x for x in range(120, 128) if is_(x, 0, 102, "gold_block")]
    kept = [x for x in range(100, 108) if is_(x, 0, 102, "gold_block")]
    expect(pushed and pushed[0] <= 125, f"a mechanical piston pushes a block along ({pushed})")
    expect(kept == [106], f"and only up to Ann's border ({kept})")

    # A keg.
    op.run("item replace entity HomeOp weapon.mainhand with powderkeg:linstock", 0.3)
    for x in (105, 125):
        op.run(f"fill {x} {y} 93 {x} {y + 1} 95 glass", 0.05)
        put(x + 3, 0, 94, "powderkeg:powder_keg")
        go(op, x + 5, 97)
        use(op, x + 3, 0, 94)
        go(op, x + 5, 110)
    op.pump(3)
    expect(is_(125, 0, 94, "air") and is_(128, 0, 94, "air"), "a keg goes off and breaks what is near")
    expect(is_(108, 0, 94, "air") and is_(105, 0, 95, "glass"), "but nothing on Ann's land")

    # A tree across the border.
    op.run("setlevel HomeBob woodcutting 100", 0.2)
    op.run("effect give HomeBob haste 600 1 true", 0.1)
    for x in (106, 126):
        op.run(f"fill {x - 1} {y + 3} 99 {x + 1} {y + 4} 101 oak_leaves", 0.05)
        op.run(f"fill {x} {y} 100 {x} {y + 3} 100 oak_log", 0.05)
        put(x - 1, 2, 100, "oak_log")
    op.run("item replace entity HomeBob hotbar.0 with netherite_axe[enchantments={efficiency:5}]", 0.3)
    go(bob, 108, 100)
    bob.use_item(0, 0)
    bob.pump(0.3)
    bob.dig_seq += 1
    for act in (0, 3):
        bob.send(41, javabot.vi(act) + javabot.pos_long(106, y, 100) + bytes([5]) + javabot.vi(bob.dig_seq))
        bob.pump(0.8)
    bob.pump(1)
    expect(is_(106, 0, 100, "air") and is_(106, 2, 100, "air"), f"Tree Feller fells the trunk ({bob.chat[-2:]})")
    expect(is_(105, 2, 100, "oak_log") and is_(105, 4, 99, "oak_leaves"), "but not the branch over Ann's land")
    op.run("item replace entity HomeBob hotbar.0 with air", 0.2)

    # Ships that reach over the border.
    for z, helm in ((104, "tidewright:helm"), (96, "skywright:helm")):
        op.run(f"fill 104 {y} {z} 106 {y} {z} oak_planks", 0.05)
        put(107, 0, z, f"{helm}[facing=east]")
        for who in (bob, ann):
            go(who, 109, z)
            said = use(who, 107, 0, z)
            page = Page(who).look() if "someone else" not in said else None
            if page and helm.startswith("sky") and who is bob:
                page.pick("Launch", 0.8)
                said = " | ".join(who.chat)
            name = helm.split(":")[0]
            if who is bob:
                expect("someone else's claimed land" in said and is_(105, 0, z, "oak_planks"), f"{name}: Bob does not take planks off Ann's land ({said})")
            else:
                expect(page and ("Launch" if name == "skywright" else "Cast Off") in page.names(), f"{name}: Ann may ({said})")
    print(f"{RESULTS.count(True)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
