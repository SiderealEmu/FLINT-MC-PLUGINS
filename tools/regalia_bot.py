#!/usr/bin/env python3
"""End-to-end test of the Regalia plugin on a real Flint server, with Flint's own scripted Java client
(tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with regalia.wasm in plugins/, `monsters = 1.0` under
[essences] in plugins/regalia/config.toml, and ops.json naming RegaliaOp at level 4:

    python3 tools/regalia_bot.py ops > <server folder>/ops.json
    python3 tools/regalia_bot.py <flint tools folder> <host> <port> <outdir>
"""

import hashlib
import json
import os
import re
import struct
import sys
import time
import uuid

NAME = "RegaliaOp"


def op_id():
    h = bytearray(hashlib.md5(f"OfflinePlayer:{NAME}".encode()).digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": NAME, "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path[:0] = [sys.argv[1], os.path.dirname(os.path.abspath(__file__))]
import javabot  # noqa: E402
import plugin_bot  # noqa: E402
from javabot import rvi, vi  # noqa: E402
from panel_words import Page, bare  # noqa: E402

RESULTS = []
ABILITIES, MOTION, FLY = 66, (2, 104), 40


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = plugin_bot.join(NAME, out)

    def run(cmd, secs=0.25):
        op.run(cmd, secs)
        return " ".join(op.chat)

    def number(cmd):
        """What a data or attribute command answers."""
        op.run(cmd, 0.1)
        for _ in range(30):
            for line in op.chat:
                m = re.search(r"(?:data: |is )(-?[\d.]+)f?d?$", line)
                if m:
                    return float(m[1])
                if "No entity" in line:
                    return None
            op.pump(0.05)
        raise RuntimeError(f"no answer to {cmd}: {op.chat}")

    health = lambda who="@s": number(f"data get entity {who} Health")
    most = lambda: number("attribute @s max_health get")
    has = lambda item: int((re.search(r"[Ff]ound (\d+)", run(f"clear @s {item} 0")) or [0, 0])[1])

    def hold(item):
        run(f"item replace entity @s hotbar.0 with {item}", 0.15)

    def use(secs=0.4):
        op.pk.clear()
        op.use_item(*op.rot)
        op.pump(secs)
        return " ".join(bare(b) for b in plugin_bot.bars(op))

    def sneak(on, secs=0.15):
        op.sneak(on)
        op.pump(secs)

    def wear(kit):
        for slot, piece in (("head", "helmet"), ("chest", "chestplate"), ("legs", "leggings"), ("feet", "boots")):
            run(f"item replace entity @s armor.{slot} with " + (f"regalia:{kit}_{piece}" if kit else "air"), 0.1)
        op.pump(0.3)

    def foe(tag, dx, dz, kind="husk", life=60, more="NoAI:1b,"):
        run(f"summon {kind} {op.pos[0] + dx:.2f} {op.pos[1]:.2f} {op.pos[2] + dz:.2f} {{{more}Silent:1b,PersistenceRequired:1b,Tags:[{tag}],Health:{life}f,"
            f"attributes:[{{id:\"max_health\",base:{life}}},{{id:\"armor\",base:0}}]}}", 0.4)

    def gone():
        run("kill @e[type=!player]", 0.2)
        run("kill @e[type=!player]", 0.2)

    def heal():
        run("effect give @s instant_health 1 5 true", 0.2)

    def restart_pouch(*charms):
        """Wears just these."""
        op.run("regalia talismans", 0.5)
        page = Page(op).look()
        while any("Worn" in w for w in page.words.values()):
            page.click(next(n for n, w in page.words.items() if "Worn" in w))
        op.close()
        run("clear @s", 0.2)
        said = ""
        for c in charms:
            hold(f"regalia:{c}")
            said = use(0.3)
        return said

    op.pump(1.5)
    for line in ("difficulty normal", "gamerule spawn_mobs false", "gamerule natural_health_regeneration false", "gamerule advance_time false", "time set night", f"gamemode survival {NAME}", f"tp {NAME} 0.5 ~ 0.5 0 0",
                 "effect give @s saturation infinite 0 true"):
        run(line, 0.2)
    y = int(round(op.pos[1]))

    # ----- the codex -----
    op.run("regalia", 0.6)
    page = Page(op).look()
    expect(page.title == "First circle" and {"Roamer's Set", "Runestaff", "Gatherer's Knot"} <= set(page.names()), f"/regalia opens the first circle ({page.title}, {page.names()})")
    page.pick("Second circle")
    expect(any("Nether" in n for n in page.names() + [page.body]), f"the second says what opens it ({page.names()})")
    page.pick("First circle")
    page.pick("Runestaff")
    expect("Learn" not in page.names() and "It takes 5 levels" in page.body, f"without levels nothing can be learnt ({page.body[-160:]!r})")

    # ----- a recipe not learnt yet -----
    def craft():
        """Lays the staff's recipe on a crafting table, and takes what comes of it."""
        run("clear @s", 0.1)
        for slot, what in enumerate(("amethyst_shard", "stick 2", "regalia:wild_essence")):
            run(f"item replace entity @s hotbar.{slot} with {what}", 0.1)
        run(f"setblock 0 {y} 2 crafting_table", 0.2)
        op.use_on(0, y, 2)
        op.pump(0.5)
        op.pk.clear()
        #   . . A        slots 1 2 3
        #   . / E              4 5 6
        #   / . .              7 8 9
        for take, puts in ((37, (3,)), (38, (5, 7)), (39, (6,))):
            op.click(take)
            op.pump(0.1)
            for p in puts:
                op.click(p, 1)
                op.pump(0.1)
        op.pump(0.4)
        made = op.slot(0)
        said = " ".join(bare(b) for b in plugin_bot.bars(op))
        op.click(0, 0, 1)
        op.pump(0.3)
        op.close()
        op.pump(0.3)
        run(f"setblock 0 {y} 2 air", 0.1)
        return made[1], said

    made, said = craft()
    expect(made == 0 and "Learn it first" in said and has("regalia:runestaff") == 0, f"nothing is made that is not learnt ({made}, {said})")
    hold("regalia:runestaff")
    expect("learn it" in use(), "and a staff from somebody else does nothing")

    # ----- learning -----
    run("experience set @s 12 levels")
    run("experience set @s 10 points")
    op.run("regalia", 0.5)
    page = Page(op).look()
    page.pick("Runestaff")
    page.pick("Learn", 0.8)
    left = run("experience query @s levels")
    expect("have 7" in left or " 7 " in left, f"learning takes five levels ({left})")
    expect("know this already" in page.body, f"and the page says so ({page.body[-120:]!r})")
    op.close()
    left = run("experience query @s points")
    expect(" 5 " in left or " 6 " in left or " 7 " in left, f"the bar stays as full ({left})")
    made, said = craft()
    expect(made == 1 and has("regalia:runestaff") == 1, f"now it can be made ({made}, {said})")

    # ----- everything -----
    expect("knows it now" in run("regalia teach all", 0.8), "/regalia teach all")
    expect("has it now" in run("regalia give heartwood", 0.3) and has("regalia:heartwood") == 1, "/regalia give")
    op.run("regalia", 0.5)
    page = Page(op).look()
    expect(page.title == "Fourth circle", f"the codex opens at the last open circle ({page.title})")

    # ----- talismans -----
    said = restart_pouch("heartwood")
    heal()
    expect("in your pouch" in said and most() == 26 and has("regalia:heartwood") == 0, f"the Heartwood gives three hearts ({said}, {most()})")
    foe("a", 0, 1.5)
    run("damage @s 1000 generic", 0.6)
    op.send(12, vi(0))
    op.pump(1.0)
    run(f"tp {NAME} 0.5 {y} 0.5 0 0", 0.4)
    expect(most() == 26, f"it stays there on death ({most()})")
    op.sock.close()
    plugin_bot.Bot.online.remove(op)
    time.sleep(1)
    op = plugin_bot.join(NAME, out + "/again")
    op.pump(1)
    expect(most() == 26, f"and when they come back ({most()})")
    run("effect give @s saturation infinite 0 true")
    said = restart_pouch()
    expect(most() == 20, f"taken out, the hearts are gone ({most()})")

    restart_pouch("anchor_stone", "bloodroot", "giants_knuckle", "gatherers_knot")
    expect(number("attribute @s knockback_resistance get") == 1, "the Anchor Stone holds")
    hold("regalia:moon_lens")
    said = use()
    expect("full" in said, f"a fifth finds no place ({said})")
    run("clear @s")
    gone()
    run(f"summon item {op.pos[0]} {y} {op.pos[2] + 5} {{Item:{{id:diamond,count:3}}}}", 1.8)
    expect(has("diamond") == 3, "the knot brings what lies there")
    sneak(True)
    run(f"summon item {op.pos[0]} {y} {op.pos[2] + 5} {{Item:{{id:emerald,count:3}}}}", 1.5)
    expect(has("emerald") == 0, "but not to who sneaks")
    sneak(False)
    op.pump(1.5)

    heal()
    foe("a", 0, 1.5, life=200)
    run("clear @s")
    hold("iron_sword")
    op.pump(1)

    def strike(tag):
        """What a full blow takes."""
        was = health(f"@e[tag={tag},limit=1]")
        op.send(1, vi(IDS[tag]))
        op.send(46)
        op.pump(1.1)
        now = health(f"@e[tag={tag},limit=1]")
        return round(was - (now or 0), 2)

    IDS = {}

    def met(tag, dx, dz, **k):
        """`foe`, and its number."""
        op.pk.clear()
        foe(tag, dx, dz, **k)
        op.pump(0.2)
        for d in op.got(1):  # add_entity: id, uuid, type, position
            eid, at = rvi(d, 0)
            x, _, z = struct.unpack_from(">3d", d, rvi(d, at + 16)[1])
            if abs(x - op.pos[0] - dx) < 0.3 and abs(z - op.pos[2] - dz) < 0.3:
                IDS[tag] = eid
        return IDS[tag]

    gone()
    met("b", 0, 1.8, life=200)
    whole = strike("b")
    run("damage @s 12 generic", 0.3)
    weak = strike("b")
    expect(abs(weak / whole - 1.4) < 0.05, f"the Knuckle hits 40% harder when hurt ({whole}, {weak})")
    gone()
    run("clear @s", 0.3)
    was = health()
    met("c", 0, 1.8, life=1)
    run("clear @s")
    hold("iron_sword")
    strike("c")
    op.pump(1.2)
    expect(abs(health() - was - 2) < 0.1, f"Bloodroot heals a heart for a kill ({was}, {health()})")
    left = has("regalia:gale_essence") + has("regalia:wild_essence") + has("regalia:stone_essence")
    expect(left == 1, f"and the monster left an essence, which the knot brought ({left})")
    met("d", 0, 1.8, life=120)
    run("data merge entity @e[tag=d,limit=1] {Health:1f}")
    strike("d")
    op.pump(1.5)
    all_of = sum(has(f"regalia:{e}_essence") for e in ("wild", "stone", "gale"))
    expect(5 <= all_of <= 7, f"a great one leaves several ({all_of})")

    # Fire, arrows, creepers, the idol and the ash.
    restart_pouch("kindled_coal", "windward_feather", "thunder_idol", "phoenix_ash")
    gone()
    heal()
    met("e", 1.5, 0, life=60)
    struck, missed = 0, 0
    for _ in range(30):
        heal()
        op.pk.clear()
        run("damage @s 2 arrow", 0.1)
        op.pump(0.45)
        lost = 20 - health()
        struck, missed = struck + (lost > 0.5), missed + (lost < 0.5)
    expect(5 <= missed <= 20 and struck > 5, f"some shots go past ({missed} of 30)")
    heal()
    op.pk.clear()
    x0 = number("data get entity @e[tag=e,limit=1] Pos[0]")
    run("data merge entity @e[tag=e,limit=1] {NoAI:0b}", 0.1)
    run("damage @s 1 mob_attack by @e[tag=e,limit=1]", 0.5)
    x1 = number("data get entity @e[tag=e,limit=1] Pos[0]")
    expect(x1 - x0 > 1, f"the idol throws foes back ({x0}, {x1})")
    gone()
    heal()
    op.chat.clear()
    said = run("damage @s 100 generic", 0.5)
    expect(health() == 8 and "phoenix" in said, f"the ash saves a life ({health()}, {said})")
    run("damage @s 100 generic", 0.6)
    expect(health() == 0, "but not twice")
    op.send(12, vi(0))
    op.pump(1.0)
    run(f"tp {NAME} 0.5 {y} 0.5 0 0", 0.4)

    # ----- the sets -----
    restart_pouch()
    plain = number("attribute @s movement_speed get")
    wear("roamer")
    fast = number("attribute @s movement_speed get")
    expect(abs(fast / plain - 1.12) < 0.01, f"the Roamer's Set is fast ({plain}, {fast})")
    run("item replace entity @s armor.feet with air", 0.4)
    expect(number("attribute @s movement_speed get") == plain, "three pieces do nothing")

    wear("briar")
    gone()
    heal()
    met("f", 0, 2, life=60)
    was = health("@e[tag=f,limit=1]")
    run("damage @s 2 mob_attack by @e[tag=f,limit=1]", 0.5)
    expect(was - health("@e[tag=f,limit=1]") == 3, "the Briar Set pricks")

    wear("aegis")
    heal()
    op.pump(2.5)
    expect(most() == 24, "the Aegis Set gives two hearts")
    heal()
    was = health()
    run("damage @s 6 mob_attack by @e[tag=f,limit=1]", 0.7)
    first = health()
    run("damage @s 6 mob_attack by @e[tag=f,limit=1]", 0.5)
    expect(first == was and health() < was, f"and its ward takes one blow, not two ({was}, {first}, {health()})")

    op.pk.clear()
    wear("gale")
    op.move(op.pos[0], op.pos[1], op.pos[2], True)
    op.pump(0.6)
    may = [d[0] for d in op.got(ABILITIES)]
    expect(may and may[-1] & 4, f"the Gale Set lets them jump again ({may})")
    op.pump(0.3)
    op.move(op.pos[0], op.pos[1] + 1, op.pos[2], False)
    op.pump(0.1)
    op.pk.clear()
    op.send(FLY, bytes([2]))
    op.pump(0.4)
    thrown = [d for p, d in op.pk if p in MOTION and rvi(d, 0)[0] == op.id]
    may = [d[0] for d in op.got(ABILITIES)]
    expect(thrown and may and not may[-1] & 6, f"the second jump throws them up, and they do not fly ({len(thrown)}, {may})")
    run(f"tp {NAME} 0.5 {y} 0.5 0 0", 0.2)
    op.move(0.5, y, 0.5, True)
    op.pump(0.6)
    may = [d[0] for d in op.got(ABILITIES)]
    expect(may and may[-1] & 4, f"on the ground they have it again ({may})")

    def fall():
        heal()
        run(f"tp {NAME} 0.5 {y + 12} 0.5 0 0", 0.1)
        for n in range(24):
            op.move(0.5, y + 12 - 0.5 * (n + 1), 0.5, n == 23)
            op.pump(0.03)
        op.pump(0.4)
        return health()

    a = fall()
    wear(None)
    b = fall()
    expect(a == 20 and b < 20, f"falls do not hurt with a jump left ({a}), and do without the set ({b})")
    run(f"tp {NAME} 0.5 {y} 0.5 0 0", 0.3)

    wear("shade")
    gone()
    heal()
    met("g", 0, 3, life=200, more="")
    op.pump(1.5)
    sneak(True, 0.3)
    run("tp @e[tag=g] ~ ~ ~8", 0.2)
    heal()
    was = health()
    op.pump(3)
    expect(health() == was, f"nobody sees who sneaks in the Shade Set ({was}, {health()})")
    gone()
    hold("iron_sword")
    met("h", 0, 2, life=200)
    op.pump(1)
    double = strike("h")
    single = strike("h")
    sneak(False)
    expect(abs(double / single - 2) < 0.1, f"the first blow out of the shade does double ({double}, {single})")
    wear(None)

    # ----- the staff -----
    gone()
    hold("regalia:runestaff")
    run(f"tp {NAME} 0.5 {y} 0.5 0 0", 0.2)
    met("i", 0, 6, life=200)
    op.pump(1)
    said = use()
    expect(health("@e[tag=i,limit=1]") == 194 and "Spark" in said, f"Spark hits for three hearts ({said}, {health('@e[tag=i,limit=1]')})")
    order = []
    for _ in range(6):
        sneak(True, 0.1)
        order.append(use(0.4).split("  ")[0])
        sneak(False, 0.1)
    expect(order == ["Mend", "Bloom", "Lift", "Hush", "Scatter", "Spark"], f"sneaking turns to the next ({order})")

    def turn():
        op.pump(1.6)  # The staff rests after a spell.
        sneak(True, 0.1)
        use(0.3)
        sneak(False, 0.1)

    def rested(n=20):
        op.pump(n)

    heal()
    turn()
    run("damage @s 8 generic", 0.6)
    use()
    expect(health() == 18, f"Mend heals three hearts ({health()})")
    turn()
    run(f"fill 0 {y - 1} 2 0 {y - 1} 2 farmland", 0.1)
    run(f"setblock 0 {y} 2 wheat", 0.2)
    run(f"tp {NAME} 0.5 {y} 0.5 0 45", 0.2)
    op.rot = [0.0, 45.0]
    rested(6)
    said = use()
    grown = run(f"execute unless block 0 {y} 2 wheat[age=0] if block 0 {y} 2 wheat run say grown", 0.3)
    expect("grown" in grown, f"Bloom makes wheat grow ({said})")
    for _ in range(2):
        op.pump(1.2)
        said = use(0.3)
    expect("takes" in said, f"and focus runs out ({said})")
    turn()
    rested(10)
    run(f"tp {NAME} 0.5 {y} 0.5 0 0", 0.2)
    op.rot = [0.0, 0.0]
    gone()
    met("j", 0, 5, life=20)
    run("data merge entity @e[tag=j,limit=1] {NoAI:0b}", 0.1)
    run(f"tp @e[tag=j] 0.5 {y} 5.5", 0.1)
    said = use(1.5)
    high = number("data get entity @e[tag=j,limit=1] Pos[1]")
    expect(high > y + 1.5, f"Lift lifts ({high - y}, {said})")
    gone()
    turn()
    rested(8)
    heal()
    met("k", 0, 6, life=60, more="")
    op.pump(0.5)
    said = use(0.3)
    heal()
    was = health()
    op.pump(5)
    expect(health() == was and "Hush" in said, f"Hush keeps them away ({said}, {was}, {health()})")
    gone()
    turn()
    rested(10)
    for tag, dx, dz in (("l", 2, 2), ("m", -2, 2), ("n", 0, -3)):
        met(tag, dx, dz, life=40)
    said = use(0.6)
    near = run("execute as @e[type=husk,distance=..8] run say near", 0.4)
    expect("near" not in near and "Scatter" in said, f"Scatter sends them off ({said}, {near})")
    gone()

    # ----- somebody's land (with homestead.wasm there too) -----
    if "homestead" in run("plugins", 0.4).lower():
        ann = plugin_bot.join("RegaliaAnn", out)
        run("gamemode survival RegaliaAnn")
        run(f"tp RegaliaAnn 40.5 {y} 40.5", 1.0)
        ann.run("claim 10", 0.8)
        run(f"fill 40 {y - 1} 42 40 {y - 1} 42 farmland", 0.1)
        run(f"setblock 40 {y} 42 wheat", 0.1)
        run(f"tp {NAME} 40.5 {y} 40.5 0 45", 0.5)
        op.rot = [0.0, 45.0]
        hold("regalia:runestaff")
        for _ in range(2 + 5):
            if "Bloom" in (said := (turn(), " ".join(bare(b) for b in plugin_bot.bars(op)))[1]):
                break
        rested(8)
        said = use()
        still = run(f"execute if block 40 {y} 42 wheat[age=0] run say small", 0.3)
        expect("wants to grow" in said and "small" in still, f"Bloom does nothing on somebody else's land ({said}, {still})")
        run(f"tp {NAME} 0.5 {y} 0.5 0 0", 0.4)

    # ----- satchels -----
    hold("regalia:satchel")
    use(0.6)
    expect(op.opened() and op.window, "the satchel opens")
    n = 27
    run("item replace entity @s inventory.0 with diamond 7", 0.3)
    op.click(n, 0, 1)
    op.pump(0.4)
    expect(op.slot(0)[1] == 7, f"it takes things ({op.slot(0)})")
    op.close()
    op.pump(0.3)
    run("clear @s", 0.2)
    hold("regalia:great_satchel")
    use(0.6)
    expect(op.slot(0)[1] == 7, f"and the bottomless one has them too ({op.slot(0)})")
    op.close()
    op.pump(0.2)

    # ----- the command -----
    s = plugin_bot.suggestions(op, "regalia give gale_b")
    expect(s and s[1] == ["gale_boots"], f"names are completed ({s})")
    expect("Read config" in run("regalia reload"), "/regalia reload")
    print("All passed" if all(RESULTS) else f"{RESULTS.count(False)} failed")
    sys.exit(not all(RESULTS))


main()
