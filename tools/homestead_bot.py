#!/usr/bin/env python3
"""End-to-end test of the Homestead plugin on a real Flint server, with Flint's own scripted Java client
(tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with homestead.wasm in plugins/, `spawn_protection = 0` and
ops.json naming HomeOp at level 4:

    python3 tools/homestead_bot.py ops > <server folder>/ops.json
    python3 tools/homestead_bot.py <flint tools folder> <host> <port> <outdir>

Whether every item in a stranger's hand is stopped is not tried here: Flint's own tests of the example `claims`
do that (src/game/sim/plugin_claim_tests.rs), also with this plugin's file under that name.
"""

import hashlib
import json
import os
import sys
import uuid


def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:HomeOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": "HomeOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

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
    for line in ("gamerule spawn_mobs false", "gamerule random_tick_speed 0", "difficulty easy", "time set day", "gamemode survival @a", "gamemode creative HomeOp"):
        op.run(line, 0.2)
    y = int(round(op.pos[1]))

    def go(who, x, z):
        op.run(f"tp {who.name} {x}.5 {y} {z}.5 0 60", 0.1)
        who.pump(0.4)

    def give(who, item, n=1):
        op.run(f"item replace entity {who.name} weapon.mainhand with {item} {n}", 0.1)
        who.pump(0.2)

    def heard(who):
        said = " | ".join(who.chat)
        who.chat.clear()
        return said

    def is_(x, h, z, block):
        return any("passed" in line for line in op.run(f"execute if block {x} {h} {z} {block}", 0.3))

    def use(who, x, h, z, face=1, secs=0.5):
        who.chat.clear()
        who.use_on(x, h, z, face)
        who.pump(secs)

    def dig(who, x, h, z):
        """Breaks something that goes at one blow."""
        who.chat.clear()
        who.dig_seq += 1
        who.send(41, javabot.vi(0) + javabot.pos_long(x, h, z) + bytes([1]) + javabot.vi(who.dig_seq))
        who.pump(0.5)

    def choose(who, *names):
        who.run("claim", 0.6)
        page = Page(who).look()
        for n in names:
            page.pick(n, 0.6)
        return page

    # ----- two corners -----
    go(ann, 100, 100)
    give(ann, "golden_shovel")
    use(ann, 100, y - 1, 101)
    expect("one corner" in heard(ann), "a golden shovel marks a corner")
    expect(not is_(100, y - 1, 101, "dirt_path"), "and makes no path")
    go(ann, 110, 110)
    use(ann, 110, y - 1, 111)
    said = heard(ann)
    expect("your land now, 11 by 11" in said, f"a second one makes a claim ({said})")
    use(ann, 108, y - 1, 109)
    said = heard(ann)
    expect("HomeAnn's land" in said and "corners" in said, f"a click inside says whose it is ({said})")

    # ----- strangers -----
    op.run(f"setblock 104 {y} 104 chest", 0.1)
    op.run(f"setblock 105 {y} 104 oak_door[half=lower]", 0.1)
    op.run(f"setblock 105 {y + 1} 104 oak_door[half=upper]", 0.1)
    op.run(f"setblock 106 {y} 104 slime_block", 0.1)
    op.run(f"setblock 107 {y} 104 oak_sign", 0.1)
    go(bob, 105, 103)
    said = heard(bob)
    use(bob, 104, y, 104)
    said = heard(bob)
    expect(not bob.opened() and "HomeAnn's land" in said, f"a stranger does not open the chest ({said})")
    use(bob, 105, y, 104)
    expect(is_(105, y, 104, "oak_door[open=false]"), "nor the door")
    dig(bob, 106, y, 104)
    expect(is_(106, y, 104, "slime_block"), "nor breaks a block")
    give(bob, "stone")
    use(bob, 103, y - 1, 104)
    expect(is_(103, y, 104, "air"), "nor puts one down")
    give(bob, "air")
    go(bob, 110, 99)
    dig(bob, 110, y - 1, 100)
    give(bob, "stone")
    use(bob, 110, y - 1, 100)
    expect(is_(110, y, 100, "stone"), "right outside they may")
    give(bob, "water_bucket")
    use(bob, 109, y - 1, 100)
    bob.look_at(109.5, y, 100.5)
    bob.use_item(*bob.rot)
    bob.pump(2)
    expect(is_(109, y, 101, "air"), "and water from outside stays outside")

    # ----- trust -----
    ann.pk.clear()
    page = choose(ann, "People", "Add somebody")
    expect(any("Add" in n for n in page.names()), f"the screen asks whom to add ({page.title}: {page.names()})")
    ann.run("claim trust HomeBob use", 0.5)
    said = heard(ann)
    expect("HomeBob may do things" in said, f"/claim trust ({said})")
    go(bob, 105, 103)
    give(bob, "air")
    use(bob, 105, y, 104)
    expect(is_(105, y, 104, "oak_door[open=true]"), "a visitor opens the door")
    bob.events.clear()
    use(bob, 104, y, 104)
    expect(not bob.opened(), "but not the chest")
    ann.run("claim trust HomeBob chests", 0.5)
    use(bob, 104, y, 104)
    expect(bool(bob.opened()), "a helper does")
    bob.close()
    bob.pump(0.3)
    dig(bob, 106, y, 104)
    expect(is_(106, y, 104, "slime_block"), "but breaks nothing")
    ann.run("claim trust HomeBob", 0.5)
    give(bob, "stone")
    use(bob, 103, y - 1, 104)
    expect(is_(103, y, 104, "stone"), "a builder builds")
    ann.run("claim untrust homebob", 0.5)
    said = heard(ann)
    use(bob, 102, y - 1, 104)
    expect(is_(102, y, 104, "air") and "any more" in said, f"until they are not trusted any more ({said})")

    # ----- explosions -----
    op.run(f"summon tnt 105 {y} 107 {{fuse:5}}", 1.5)
    expect(is_(105, y - 1, 107, "grass_block") and is_(106, y, 104, "slime_block"), "TNT breaks nothing")
    choose(ann, "Explosions")
    op.run(f"summon tnt 108 {y} 108 {{fuse:5}}", 1.5)
    expect(not is_(108, y - 1, 108, "grass_block"), "until its owner allows it on the screen")
    page = choose(ann)
    expect("On" in page.words.get("Explosions", ""), f"which then says so ({page.words.get('Explosions')})")
    choose(ann, "Explosions")

    # ----- moving a corner -----
    give(ann, "golden_shovel")
    go(ann, 100, 99)
    use(ann, 100, y - 1, 101)
    said = heard(ann)
    expect("this corner" in said, f"a corner of one's own is picked up ({said})")
    go(ann, 97, 98)
    use(ann, 97, y - 1, 98)
    said = heard(ann)
    expect("14 by 14" in said, f"and put somewhere else ({said})")

    # ----- limits -----
    bob.run("claim 5", 0.5)
    said = heard(bob)
    expect("HomeAnn's land already" in said, f"nobody claims what is somebody's ({said})")
    go(bob, 200, 200)
    bob.run("claim 60", 0.5)
    said = heard(bob)
    expect("blocks, and you have 1000 left" in said, f"nor more than they may have ({said})")
    bob.run("claim 1", 0.5)
    expect("5 or more" in heard(bob), "nor a scrap of land")

    # ----- the first chest -----
    give(bob, "chest")
    use(bob, 200, y - 1, 202, secs=1.0)
    said = heard(bob)
    expect("around your chest" in said, f"the first chest brings the land around it ({said})")
    page = choose(bob, "My land")
    expect("919 of 1000" in page.body, f"which counts ({page.body})")

    # ----- operators -----
    go(op, 105, 103)
    op.run(f"setblock 106 {y} 104 slime_block", 0.1)
    op.run("gamemode survival HomeOp", 0.2)
    dig(op, 106, y, 104)
    expect(is_(106, y, 104, "slime_block"), "an operator is a stranger too")
    op.run("claimadmin ignore", 0.4)
    dig(op, 106, y, 104)
    expect(is_(106, y, 104, "air"), "until they say otherwise")
    op.run("claimadmin server", 0.4)
    op.run("claimadmin ignore", 0.4)
    ann.run("claimadmin ignore", 0.4)
    go(ann, 102, 103)
    give(ann, "stone")
    use(ann, 102, y - 1, 104)
    expect(is_(102, y, 104, "air"), "the server's land is no longer Ann's, and she is no admin")

    # ----- after a restart of the plugin -----
    op.run("plugins reload homestead", 3)
    for b in (ann, bob):
        b.catch_up()
    use(ann, 102, y - 1, 104)
    said = heard(ann)
    expect(is_(102, y, 104, "air") and "the server's land" in said, f"all is as it was after a reload ({said})")
    go(bob, 200, 200)
    page = choose(bob, "Give this land up", "Give it up")
    said = heard(bob)
    expect("nobody's land" in said, f"land can be given up ({said})")
    print(f"{RESULTS.count(True)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
