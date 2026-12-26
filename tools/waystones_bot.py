#!/usr/bin/env python3
"""End-to-end test of the Waystones plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with waystones.wasm in plugins/ and
ops.json naming WayOp at level 4:

    python3 tools/waystones_bot.py ops > <server folder>/ops.json
    python3 tools/waystones_bot.py <flint tools folder> <host> <port> <outdir> [part...]

The parts are trips, people, owners and plates; each can run by itself on a fresh world
(and so all at once, on four servers). Set spawn_protection = 0: the test builds near 0, 0.

Two players build, find and use every kind of stone and item, and what happens is checked
in the world with /execute, in the menus they are shown and in what they pay.
"""

import json
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:WayOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "WayOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import pos_long, vi  # noqa: E402
from panel_words import Page, dialog  # noqa: E402
from plugin_bot import join, press  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("WayOp", out)
    me = join("Wayfarer", out)
    who = "Wayfarer"
    parts = sys.argv[5:]

    def want(*names):
        return not parts or any(n in parts for n in names)

    def both(secs):
        for _ in range(max(1, round(secs / 0.1))):
            op.pump(0.05)
            me.pump(0.05)

    def run(cmd, secs=0.4):
        r = list(op.run(cmd, secs / 2))
        me.pump(secs / 2)
        op.pump(0.02)
        return r or list(op.chat)

    def passed(test, secs=0.3):
        return any("Test passed" in x for x in run("execute " + test, secs))

    def tp(x, z, name=who, y=None, yaw=180):
        run(f"tp {name} {x + 0.5} {fy if y is None else y} {z + 0.5} {yaw} 0", 0.6)

    def near(x, z, far=4.0, y=None):
        p = me.pos
        return abs(p[0] - x - 0.5) <= far and abs(p[2] - z - 0.5) <= far and (y is None or abs(p[1] - y) < 2.5)

    def walk(dx, dz, until=lambda: False):
        """Goes there as fast as a player walks: the server takes back longer steps."""
        n = max(1, round(max(abs(dx), abs(dz)) / 0.2))
        for _ in range(n):
            if until():
                break
            me.move(me.pos[0] + dx / n, me.pos[1], me.pos[2] + dz / n)
            both(0.1)

    def hold(item, count=1):
        run(f"clear {who}", 0.3)
        return run(f"waystones give {item} {who} {count}" if ":" not in item else f"give {who} {item} {count}", 0.4)

    def fresh():
        me.chat.clear()
        me.pk.clear()
        me.sounds.clear()

    def click(x, y, z, face=1, secs=0.8):
        """On its top, or the side `face`. The server refuses sides that the player cannot see."""
        fresh()
        me.use_on(x, y, z, face)
        both(secs)

    def use(secs=0.8):
        fresh()
        me.use_item(180, 0)
        both(secs)

    def menu():
        """What can be clicked on the page on the screen, on all of its list."""
        return Page(me).look().every()

    def pick(what, secs=0.8, button=0):
        page = Page(me).look()
        while not any(what in n for n in page.names()) and "Next page" in page.names():
            page.click("Next page", 0.3)
        name = next((n for n in page.names() if what in n), None)
        if name is None:
            print("  no", what, "in", page.names())
            return False
        me.sounds.clear()
        page.click(name, 0.2, button)
        both(secs)
        return True

    def name_it(name):
        d = dialog(me) or {}
        form = (d.get("actions") or [{}])[0].get("action", {}).get("additions", {}).get("form", -1)
        fresh()
        press(me, {"form": form, "f0": name}, 0.3)
        both(0.3)
        return d.get("title")

    def xp():
        r = run(f"xp query {who} points") + run(f"xp query {who} levels")
        return [int(w) for line in r for w in line.split() if w.isdigit()]

    def count(item):
        r = run(f"clear {who} {item} 0")
        return next((int(w) for line in r for w in line.split() if w.isdigit()), 0)

    run("gamerule advance_time false")
    run("gamerule spawn_mobs false")
    run("difficulty peaceful")  # flat worlds have slimes
    run("gamerule keep_inventory false")
    run("kill @e[type=!player]")
    run(f"gamemode survival {who}")
    run("tp WayOp 0.5 ~ 0.5", 0.6)
    fy = int(round(op.pos[1]))
    g = fy - 1
    tp(0, 4)
    run(f"effect give {who} minecraft:resistance infinite 4 true")

    if want("trips", "owners", "people"):
        # 1. Build a waystone and name it.
        hold("waystone")
        click(0, g, 1)
        title = name_it("Home")
        expect(title == "Waystone" and any("Home" in c for c in me.chat), f"a waystone asks for its name when it is built ({title}, {me.chat})")
        expect(passed(f"if block 0 {fy} 1 waystones:waystone") and passed(f"if block 0 {fy + 1} 1 waystones:waystone_top"), "it stands two blocks tall")
        expect(passed(f"positioned 0.5 {fy + 2.5} 1.5 if entity @e[type=item_display,distance=..0.4]"), "a crystal floats over it")
        click(0, fy, 1)
        expect(menu() and not any("Home" in n for n in menu()), f"it does not list itself ({menu()})")
        me.close()

        # 2. The operator's waystone far off; finding it, then travelling costs experience.
        run("tp WayOp 1200.5 ~ 0.5", 1.0)
        run("clear WayOp")
        run("waystones give deepslate_waystone")
        op.pk.clear()
        op.use_on(1200, g, -2)
        both(0.8)
        d = dialog(op) or {}
        press(op, {"form": (d.get("actions") or [{}])[0].get("action", {}).get("additions", {}).get("form", -1), "f0": "Faraway"}, 0.3)
        tp(0, 4)
        click(0, fy, 1)
        expect(not any("Faraway" in n for n in menu()), "a waystone nobody showed you is not on your list")
        me.close()
        tp(1200, 1)
        click(1200, fy, -2)
        expect(any("found the waystone" in c and "Faraway" in c for c in me.chat), f"touching a waystone finds it ({me.chat})")
        run(f"xp set {who} 0 levels")
        run(f"xp set {who} 0 points")
        click(1200, fy + 1, -2, 3)
        page = menu()
        pick("Home")
        expect(near(1200, 1) and any("costs 12 XP" in c for c in me.chat), f"a trip one cannot pay for is refused ({page}, {me.chat}, {me.pos})")
        run(f"xp add {who} 20 points")
        click(1200, fy + 1, -2, 3)
        pick("Home", 1.2)
        left = xp()
        expect(near(0, 1, 1.2) and me.pos[2] > 1.9, f"the trip lands before the front of the stone ({me.pos})")
        expect(left[1:] == [1], f"and costs 12 points of 20 ({left})")

    if want("trips"):
        # 3. A warp scroll: it takes a moment, moving stops it, and it is used up.
        hold("warp_scroll", 2)
        use()
        page = menu()
        pick("Faraway", 0.3)
        was = me.pos[0]
        walk(1.5, 0)
        both(2.6)
        expect(near(0, 1, 3) and me.pos[0] > was + 1 and count("waystones:warp_scroll") == 2, f"moving stops a scroll, which is not used up ({page}, {me.pos}, {me.chat})")
        use()
        pick("Faraway", 2.6)
        expect(near(1200, -2) and count("waystones:warp_scroll") == 1 and xp() == left, f"a warp scroll takes you there for free and is used up ({me.pos})")

        # 4. A blank scroll is bound to a stone; the return scroll goes to the nearest.
        hold("blank_scroll")
        click(1200, fy, -2)
        n = count("waystones:bound_scroll")
        tp(300, 4)
        use(2.8)
        expect(n == 1 and near(1200, -2) and count("waystones:bound_scroll") == 0, f"a bound scroll leads back to its stone ({n}, {me.pos}, {me.chat})")
        tp(300, 4)
        hold("return_scroll")
        use(2.8)
        expect(near(0, 1), f"a return scroll goes to the nearest waystone ({me.pos}, {me.chat})")

        # 5. The warp stone wears.
        hold("warp_stone")
        run(f"xp set {who} 5 levels")
        use()
        pick("Faraway", 2.8)
        r = "".join(run(f"data get entity {who} Inventory"))
        expect(near(1200, -2) and "ws_uses:127" in r.replace(" ", ""), f"a warp stone takes you there and wears by one ({me.pos}, {r[:300]})")

        # 8. A portal scroll.
        tp(80, 4)
        hold("portal_scroll")
        use()
        pick("Home", 2.8)
        expect(any("is open" in c for c in me.chat) and passed(f"positioned 80.5 {fy + 1} 4.5 if entity @e[type=item_display,distance=..3.5]"), f"a portal scroll opens a portal ({me.chat})")
        walk(0, -3, lambda: not near(80, 4, 5))
        both(0.8)
        expect(near(0, 1), f"walking into it leads to its stone ({me.pos}, {me.chat})")

        # 9. A mob on a lead comes along; items in the stone give effects to arrivals.
        run(f"clear {who}")
        run(f"effect clear {who} minecraft:slow_falling")
        run(f"give {who} feather 1")
        me.sneak(True)
        both(0.2)
        click(0, fy, 1)
        me.sneak(False)
        both(0.3)
        expect(any("Slow Falling" in c for c in me.chat), f"a feather goes into a stone ({me.chat})")
        tp(1200, 1)
        run(f"summon minecraft:cow 1201.5 {fy} 1.5 {{Tags:[\"led\"]}}")
        run(f"data modify entity @e[type=cow,tag=led,limit=1] leash.UUID set from entity {who} UUID")
        both(0.5)
        click(1200, fy, -2)
        pick("Home", 1.2)
        expect(near(0, 1) and passed(f"positioned 0.5 {fy} 1.5 if entity @e[type=cow,tag=led,distance=..8]"), f"a cow on a lead comes along ({me.pos})")
        r = run(f"data get entity {who} active_effects")
        expect("slow_falling" in "".join(r), f"and the feather makes arrivals fall slowly ({r})")
        run("kill @e[type=cow]")

    if want("people"):
        # 16. A private stone, its guests, and one for everybody.
        def op_menu():
            return Page(op).look().names()

        def op_pick(what):
            page = Page(op).look()
            name = next((n for n in page.names() if what in n), None)
            if name is None:
                return print("  no", what, "in", page.names())
            page.click(name, 0.1)
            both(0.6)

        def op_settings():
            op.sneak(True)
            both(0.2)
            op.pk.clear()
            op.use_on(1200, fy, -2)
            both(0.6)
            op.sneak(False)
            both(0.1)

        run("clear WayOp")
        run(f"tp WayOp 1200.5 {fy} 0.5")
        op_settings()
        op_pick("Who may come here")
        page = op_menu()
        op.close()
        tp(0, 4)
        click(0, fy, 1)
        expect(any("Invited players" in n for n in page) and not any("Faraway" in n for n in menu()), f"a private stone leaves other players' lists ({page}, {menu()})")
        me.close()
        tp(1200, 1)
        click(1200, fy, -2)
        expect(any("is private" in c for c in me.chat), f"and does not answer them ({me.chat})")
        op_settings()
        op_pick("Invited players")
        fresh()
        op_pick(who)
        op.close()
        expect(any("lets you use" in c for c in me.chat), f"its owner invites a player ({me.chat})")
        tp(0, 4)
        click(0, fy, 1)
        expect(any("Faraway" in n for n in menu()), "who finds it in their list again")
        me.close()
        op_settings()
        op_pick("Who may come here")
        op.close()
        run(f"xp set {who} 0 levels")
        run(f"xp set {who} 0 points")
        click(0, fy, 1)
        pick("Faraway", 1.0)
        expect(near(1200, -2), f"a global stone costs nothing ({me.pos}, {me.chat})")

        # 17. A tie between two players.
        run(f"clear {who}")  # what the cow dropped would be in the hand instead
        run("waystones give tether_feather WayOp")
        run(f"tp WayOp 1200.5 {fy} 2.5")
        tp(1200, 4)
        run(f"xp set {who} 5 levels")
        fresh()
        op.pk.clear()
        op.send(26, vi(me.id) + vi(0) + b"\x00\x00")
        both(0.6)
        d = dialog(me) or {}
        form = ((d.get("no") or d.get("yes") or {}).get("action", {}).get("payload") or {}).get("form", -1)
        press(me, {"form": form, "confirmed": True}, 0.3)
        both(0.4)
        expect(count("waystones:tether_feather") == 1, f"a feather ties two players ({d}, {me.chat}, {op.chat[-3:]})")
        tp(300, 4)
        use(2.6)
        expect(near(1200, 2), f"and leads from one to the other ({me.pos}, {me.chat})")
        use(0.5)
        expect(any("more seconds" in c for c in me.chat), f"with a rest between ({me.chat})")

        # 18. What /waystones tells, and that it is not everybody's.
        fresh()
        me.run("waystones list", 0.5)
        both(0.6)
        expect(any("Faraway" in c for c in me.chat), f"a player lists the waystones they know ({me.chat})")
        fresh()
        me.run("waystones give warp_stone", 0.5)
        both(0.6)
        expect(count("waystones:warp_stone") == 0, f"but gives themselves nothing ({me.chat})")

    if want("owners"):
        # 10. Whose stone it is.
        tp(1200, 1)
        run(f"clear {who}")
        run(f"give {who} diamond_pickaxe 1")
        fresh()
        def dig(x, y, z, secs):
            me.send(41, vi(0) + pos_long(x, y, z) + bytes([1]) + vi(me.dig_seq))
            both(secs)
            me.dig_seq += 1
            me.send(41, vi(2) + pos_long(x, y, z) + bytes([1]) + vi(me.dig_seq))
            both(0.6)

        dig(1200, fy, -2, 3.0)
        expect(passed(f"if block 1200 {fy} -2 waystones:deepslate_waystone"), f"nobody breaks someone else's stone ({me.chat})")
        tp(0, 4)
        dig(0, fy + 1, 1, 4.0)
        gone = passed(f"if block 0 {fy} 1 air") and passed(f"if block 0 {fy + 1} 1 air")
        crystal = passed(f"positioned 0.5 {fy + 2.5} 1.5 if entity @e[type=item_display,distance=..0.4]")
        expect(gone and not crystal, f"its owner takes down both halves and the crystal ({gone}, {crystal})")
        tp(0, 1)
        both(1.0)
        r = "".join(run(f"data get entity {who} Inventory"))
        expect("ws_point" in r, f"the stone drops with its number on ({r[:400]})")
        run(f"clear {who} diamond_pickaxe")
        tp(0, 12)
        # It lies in one of the first slots, with what fell with it.
        for slot in range(4):
            me.send(54, bytes([0, slot]))
            both(0.2)
            click(0, g, 9)
            if passed(f"if block 0 {fy} 9 waystones:waystone"):
                break
        expect(any("Home" in c and "stands again" in c for c in me.chat), f"and stands again somewhere else under its name ({me.chat})")
        me.send(54, b"\x00\x00")

        # 11. The Nether, with nobody there: a stone is built, everyone leaves, and it is
        # reached again.
        run(f"execute in the_nether run fill -4 80 -4 4 80 4 netherrack", 1.5)
        run(f"execute in the_nether run tp {who} 0.5 90 0.5", 2.0)
        run(f"execute in the_nether run fill -4 80 -4 4 80 4 netherrack", 1.0)
        run(f"execute in the_nether run fill -4 81 -4 4 86 4 air", 1.0)
        run(f"execute in the_nether run tp {who} 0.5 81 3.5 180 0", 1.0)
        hold("nether_waystone")
        click(0, 80, 0)
        name_it("Below")
        tp_home = run(f"execute in overworld run tp {who} 0.5 {fy} 12.5 180 0", 2.0)
        both(3.0)
        run(f"clear {who}")
        run(f"xp set {who} 10 levels")
        click(0, fy, 9)
        page = menu()
        pick("Below", 3.0)
        expect(passed(f"in the_nether positioned 0.5 81 0.5 if entity @a[name={who},distance=..4]"), f"a waystone reaches another dimension ({page}, {me.pos}, {me.chat}, {tp_home})")
        run(f"execute in overworld run tp {who} 0.5 {fy} 12.5 180 0", 2.0)

        # 12. A memorial charm marks where one died, once.
        run(f"effect clear {who}")
        run(f"clear {who}")
        run(f"waystones give memorial_charm {who}")
        tp(400, 4)
        run(f"kill {who}", 1.0)
        me.send(12, vi(0))
        both(1.5)
        told = any("marks where you died" in c for c in me.chat)
        model = passed(f"positioned 400.5 {fy + 0.5} 4.5 if entity @e[type=item_display,distance=..1]")
        tp(0, 12)
        click(0, fy, 9)
        went = pick("Where you died", 1.2)
        expect(told and went and near(400, 4), f"a memorial charm leads back to where one died ({told}, {model}, {me.pos}, {me.chat})")
        click(400, g, 4)
        tp(0, 12)
        click(0, fy, 9)
        expect(not any("Where you died" in n for n in menu()), "once only")
        me.close()

        # 13. A piston does not move a stone, and a stone needs its room.
        run(f"setblock 2 {fy} 9 minecraft:piston[facing=west]")
        run(f"setblock 1 {fy} 9 minecraft:stone")
        run(f"setblock 3 {fy} 9 minecraft:redstone_block", 0.8)
        expect(passed(f"if block 0 {fy} 9 waystones:waystone"), "a piston does not move a waystone")
        run(f"fill 1 {fy} 9 3 {fy} 9 air")

        # 14. After a reload everything is still known.
        run("plugins reload", 2.0)
        r = run("waystones all", 0.8)
        expect(sum(n in line for n in ("Home", "Faraway", "Below") for line in r) >= 3, f"stones outlive a reload ({r})")
        click(0, fy, 9)
        page = menu()
        expect(any("Faraway" in n for n in page) and any("Below" in n for n in page), f"and so does what players know ({page})")
        pick("Edit list")
        pick("Faraway")
        pick("favourite")
        page = menu()
        expect(any("No longer a favourite" in n for n in page), f"a place can be a favourite ({page})")

    if want("plates"):
        # 6. Warp plates.
        tp(20, 4)
        hold("warp_plate", 2)
        click(20, g, 1)
        click(26, g, 1)
        me.pump(0.1)
        tp(26, 4)
        click(26, g, 1)
        expect(passed(f"if block 20 {fy} 1 waystones:warp_plate") and passed(f"if block 26 {fy} 1 waystones:warp_plate"), "two plates are put down")
        hold("dormant_shard")
        click(26, fy, 1)
        n = count("waystones:attuned_shard")
        tp(20, 4)
        click(20, fy, 1)
        expect(n == 1 and any("now leads to" in c for c in me.chat) and count("waystones:attuned_shard") == 0, f"a shard is tied to one plate and put into the other ({n}, {me.chat})")
        run(f"clear {who}")
        fresh()
        tp(20, 1, y=fy + 1)
        both(1.8)
        expect(near(26, 1, 0.8), f"the plate sends whoever stands on it to the other ({me.pos}, {me.chat})")
        both(1.0)
        expect(near(26, 1, 0.8), "and the other plate, with no shard, keeps them")
        run(f"summon minecraft:pig 20.5 {fy + 1} 1.5 {{NoAI:1b,Tags:[\"plated\"]}}")
        run(f"summon minecraft:item 20.5 {fy + 1.1} 1.5 {{Item:{{id:\"minecraft:emerald\",count:3}},PickupDelay:32767}}")
        both(2.5)
        expect(passed(f"positioned 26.5 {fy + 1} 1.5 if entity @e[type=pig,tag=plated,distance=..1.5]"), "a pig goes by plate")
        expect(passed(f"positioned 26.5 {fy + 1} 1.5 if entity @e[type=item,distance=..1.5]"), "and so does an item")
        run("kill @e[type=pig]")
        run("kill @e[type=item]")

        # 15. Several shards in a plate, in turn or as its traveller picks, and redstone.
        run(f"clear {who}")
        for x in (20, 26, 32):
            tp(x, 4)
            if x == 32:
                hold("warp_plate")
                click(x, g, 1)
                hold("dormant_shard")
                click(x, fy, 1)
                tp(20, 4)
                click(20, fy, 1)
        run(f"clear {who}")

        def step_on():
            tp(20, 4)
            both(0.3)
            tp(20, 1, y=fy + 1)
            fresh()
            both(1.4)

        tp(20, 4)
        click(20, fy, 1)
        pick("With several shards")
        me.close()
        step_on()
        one = me.pos[0]
        step_on()
        two = me.pos[0]
        expect(sorted([round(one - 0.5), round(two - 0.5)]) == [26, 32], f"a plate with two shards sends by turns ({one}, {two})")
        tp(20, 4)
        click(20, fy, 1)
        pick("With several shards")
        me.close()
        click(20, fy, 1)
        page = menu()
        me.close()
        click(20, fy, 1)
        pick("With several shards")
        me.close()
        step_on()
        asked = menu()
        here = near(20, 1, 0.8)
        pick([n for n in asked if "Close" not in n][-1] if len(asked) > 1 else "nothing", 1.0)
        expect(here and len(asked) == 3 and near(32, 1, 0.8), f"or lets them pick ({page}, {asked}, {me.pos})")
        tp(20, 4)
        click(20, fy, 1)
        pick("Redstone")
        pick("Redstone")
        me.close()
        step_on()
        off = near(20, 1, 0.8)
        run(f"setblock 19 {fy} 1 minecraft:redstone_block")
        step_on()
        expect(off and len(menu()) == 3, f"a plate that needs power works only with it ({off}, {menu()}, {me.pos})")
        me.close()

        # 7. Sharestones and portstones of a colour.
        run(f"xp set {who} 5 levels")
        for x in (40, 700):
            tp(x, 4)
            hold("red_sharestone")
            click(x, g, 1)
            name_it(f"Red {x}")
        click(700, fy, 1)
        page = menu()
        pick("Red 40", 1.0)
        expect(near(40, 1) and not any("Home" in n for n in page), f"red sharestones lead to each other, and only there ({page}, {me.pos}, {me.chat})")
        tp(60, 4)
        hold("red_portstone")
        click(60, g, 1)
        run(f"clear {who}")
        click(60, fy, 1)
        pick("Red 700", 1.0)
        expect(near(700, 1), f"a red portstone leads to red sharestones ({me.pos}, {me.chat})")
        tp(60, 4)
        click(60, fy, 1)
        page = menu()
        me.close()
        expect(any("Red 700" in n for n in page), f"and does so again after its land was left ({page})")
        run(f"setblock 60 {fy} 1 minecraft:stone")
        click(60, fy, 1)
        expect(not dialog(me) and not Page(me).look().names(), "a stone in its place opens nothing")

        # A plate whose land was out of play: it is only looked at again once that is back.
        run(f"clear {who}")
        tp(1500, 4)
        hold("warp_plate")
        click(1500, g, 1)
        tp(26, 4)
        hold("dormant_shard")
        click(26, fy, 1)
        tp(1500, 4)
        click(1500, fy, 1)
        run(f"clear {who}")
        tp(60, 4)
        for _ in range(60):
            if not passed(f"if loaded 1500 {fy} 1"):
                break
            both(0.5)
        expect(not passed(f"if loaded 1500 {fy} 1"), "land with a plate goes out of play")
        fresh()
        tp(1500, 1, y=fy + 1)
        both(1.8)
        expect(near(26, 1, 0.8), f"and the plate works as soon as its land is back ({me.pos}, {me.chat})")
        tp(1500, 4)
        run(f"summon minecraft:pig 1500.5 {fy + 1} 1.5 {{NoAI:1b,Tags:[\"far\"]}}")
        both(2.5)
        expect(passed(f"positioned 26.5 {fy + 1} 1.5 if entity @e[type=pig,tag=far,distance=..1.5]"), "for a pig too")
        run("kill @e[type=pig]")

        # 8. Blocks that a command put there.
        run(f"setblock 64 {fy} 1 waystones:red_portstone")
        tp(64, 4)
        click(64, fy, 1)
        page = menu()
        me.close()
        expect(any("Red 700" in n for n in page), f"a portstone put there by a command works ({page})")
        run(f"setblock 68 {fy} 1 waystones:waystone")
        run(f"setblock 68 {fy + 1} 1 waystones:waystone_top")
        tp(68, 4)
        click(68, fy + 1, 1, 3)
        expect(any("found the waystone" in c for c in me.chat), f"and a waystone put there by a command is found ({me.chat})")

    ok = sum(RESULTS)
    print(f"{ok}/{len(RESULTS)} passed")
    sys.exit(0 if ok == len(RESULTS) else 1)


if __name__ == "__main__":
    main()
