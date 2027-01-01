#!/usr/bin/env python3
"""End-to-end test of the Armsmaster plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with allow_flight = true and armsmaster.wasm in plugins/, and
with landmarks.wasm, emberdeep.wasm and uniquemobs.wasm for the parts "chests" and "bosses":

    python3 tools/armsmaster_bot.py ops > <server folder>/ops.json
    python3 tools/armsmaster_bot.py <flint tools folder> <host> <port> <outdir> [part...]

Every part plays with a bot of its own, far from the others, so they all run at the same time.
"""

import json
import multiprocessing
import os
import re
import struct
import sys
import time

PARTS = ["blows", "rows", "specials", "roll", "bows", "famous", "chests", "bosses", "orders"]
SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../plugins/armsmaster/src")


def bot_name(part):
    return "Am_" + part


if len(sys.argv) > 1 and sys.argv[1] == "ops":
    import hashlib
    import uuid

    out = []
    for n in map(bot_name, PARTS):
        h = bytearray(hashlib.md5(b"OfflinePlayer:" + n.encode()).digest())
        h[6] = (h[6] & 0x0F) | 0x30
        h[8] = (h[8] & 0x3F) | 0x80
        out.append({"uuid": str(uuid.UUID(bytes=bytes(h))), "name": n, "level": 4, "bypassesPlayerLimit": False})
    print(json.dumps(out))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
import plugin_bot  # noqa: E402
from javabot import rvi, vi  # noqa: E402

FAR = 400  # farther than the server shows things
TOP = 200  # the floors hang in the air
FORWARD, BACKWARD, LEFT, RIGHT, SNEAK = 1, 2, 4, 8, 32

ARMS = open(f"{SRC}/arms.rs").read()
KINDS = {}
for m in re.finditer(r'    kind!\("(\w+)", ".*?", ".*?", \w+, ([\d.]+), ([\d.]+), \(.*?\), reach ([\d.]+), arc ([\d.]+), share ([\d.]+), push [\d.]+,\s+Special::(\w+)(?:\(\d\))?, (\d+)', ARMS):
    KINDS[m[1]] = dict(damage=float(m[2]), speed=float(m[3]), reach=float(m[4]), arc=float(m[5]), share=float(m[6]), special=m[7], rest=int(m[8]))


class Play:
    """A bot in survival mode on a stone floor of its own."""

    def __init__(self, part, host, port, out):
        javabot.setup(host, port, out, {})
        self.part, self.name, self.results = part, bot_name(part), []
        self.op = plugin_bot.join(self.name, out)
        self.x = FAR * (PARTS.index(part) + 1)
        r = self.op.run
        r("difficulty normal", 0.1)
        for rule in ("spawn_mobs false", "advance_time false", "natural_health_regeneration false", "send_command_feedback true"):
            r(f"gamerule {rule}", 0.1)
        r(f"gamemode creative {self.name}", 0.1)
        r(f"tp {self.name} {self.x}.5 {TOP} 0.5 0 0", 1.5)
        r(f"fill {self.x - 9} {TOP - 1} -9 {self.x + 9} {TOP - 1} 14 stone", 0.5)
        r(f"clear {self.name}")
        self.home()
        r(f"gamemode survival {self.name}", 0.3)
        r(f"effect give {self.name} saturation infinite 0 true")
        r(f"effect give {self.name} instant_health 1 5 true")

    def expect(self, cond, what):
        print(("PASS " if cond else "FAIL ") + f"[{self.part}] {what}", flush=True)
        self.results.append(bool(cond))
        return cond

    def run(self, cmd, secs=0.25):
        self.op.run(cmd, secs)
        return [c for c in self.op.chat if not re.match(r"\[Am_|Am_\w+ (left|joined|has made)", c)]

    def home(self):
        self.op.run(f"tp {self.name} {self.x}.5 {TOP} 0.5 0 0", 0.3)
        self.op.look(0, 0)

    def clear(self):
        self.run("kill @e[type=!player,distance=..60]", 0.2)
        self.run("kill @e[type=!player,distance=..60]", 0.1)

    def hold(self, item):
        self.run(f"item replace entity {self.name} hotbar.0 with {item}", 0.2)

    def foe(self, tag, right, ahead, kind="husk", health=900, more=""):
        """Somebody who stands still and is hard to kill."""
        nbt = "{NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:[%s],Rotation:[180f,0f],Health:%df,attributes:[{id:\"max_health\",base:%d},{id:\"armor\",base:0},{id:\"knockback_resistance\",base:1}]%s}" % (tag, health, health, more)
        self.op.run(f"summon {kind} {self.x + 0.5 - right} {TOP} {0.5 + ahead} {nbt}", 0.25)
        for _ in range(60):  # (it is only sent once the land round it is)
            for d in self.op.got(1):  # add_entity: id, uuid, type, position
                eid, at = rvi(d, 0)
                x, _, z = struct.unpack_from(">3d", d, rvi(d, at + 16)[1])
                # (Not whoever else came just now: other plugins bring some of their own.)
                if abs(x - self.x - 0.5 + right) < 0.1 and abs(z - 0.5 - ahead) < 0.1:
                    return eid
            self.op.pump(0.05)
        raise RuntimeError(f"no {kind} came")

    def health(self, *tags):
        out = []
        for tag in tags:
            out.append(self.number(f"data get entity @e[tag={tag},limit=1,distance=..40] Health"))
        return out

    def number(self, cmd):
        """What a data command answers; a busy server may take its time."""
        self.op.run(cmd, 0.1)
        for _ in range(30):
            for line in self.op.chat:
                m = re.search(r"data: ([\d.]+)f", line)
                if m:
                    return float(m[1])
                if "No entity" in line:
                    return 0.0
            self.op.pump(0.05)
        raise RuntimeError(f"no answer to {cmd}")

    def own_health(self):
        return self.number("data get entity @s Health")

    def hit(self, eid, secs=0.3):
        """A blow at somebody, as the game tells it."""
        self.op.send(1, vi(eid))
        self.op.send(46)
        self.op.pump(secs)

    def miss(self, secs=0.3):
        self.op.send(46)
        self.op.pump(secs)

    def keys(self, *held):
        self.op.send(43, bytes([sum(held)]))
        self.op.pump(0.06)

    def use(self, secs=0.3):
        self.op.use_item(0, 0)
        self.op.pump(secs)

    def let_go(self, secs=0.3):
        self.op.send(41, vi(6) + javabot.pos_long(0, 0, 0) + b"\0" + vi(0))
        self.op.pump(secs)

    def thrown(self):
        """The speeds this player was given since the last command."""
        return [d for p, d in self.op.pk if p in MOTION and rvi(d, 0)[0] == self.op.id]


MOTION = (2, 104)  # add and set entity motion


def near(a, b, off=0.12):
    return abs(a - b) <= max(0.4, b * off)


def blows(p):
    """One blow of every kind: whom it was aimed at, who stands beside or behind them, and who
    must not be met."""
    for kind, k in KINDS.items():
        p.clear()
        p.home()
        p.hold(f"armsmaster:iron_{kind}")
        front = p.foe("front", 0, 2.0)
        if k["arc"] >= 60:
            p.foe("other", 1.0, min(2.2, k["reach"] - 0.4))
        else:
            p.foe("other", 0, k["reach"] - 0.1)
        p.foe("back", 0, -2.0)
        p.foe("cow", -0.9, 2.0, "cow")
        p.op.pump(20 / k["speed"] / 20 + 0.2)
        before = p.health("front", "other", "back", "cow")
        p.hit(front)
        lost = [a - b for a, b in zip(before, p.health("front", "other", "back", "cow"))]
        want = [k["damage"], k["damage"] * k["share"], 0, 0]
        # (The game's own sweep with a sword does 1 to a cow, too.)
        p.expect(all(near(a, b) for a, b in zip(lost[:3], want)) and lost[3] <= 1, f"{kind}: hurts whom it is aimed at, others in its way, and nobody else ({[round(x, 1) for x in lost]}, wanted {[round(x, 1) for x in want]})")


def rows(p):
    """Three blows in a row, blows at nothing, and blows in haste."""
    for kind in ("katana", "claymore", "greathammer"):
        k = KINDS[kind]
        p.clear()
        p.home()
        p.hold(f"armsmaster:iron_{kind}")
        foe = p.foe("front", 0, 2.0)
        pause = 1 / k["speed"] + 0.12
        lost = []
        p.op.pump(pause + 0.3)
        for _ in range(4):
            a = p.health("front")[0]
            t = time.time()
            p.hit(foe, 0.2)
            lost.append(a - p.health("front")[0])
            p.op.pump(max(0.0, pause - (time.time() - t) - 0.12))
        d = k["damage"]
        p.expect(near(lost[0], d) and near(lost[1], d) and near(lost[2], d * 1.35) and near(lost[3], d), f"{kind}: the third blow of a row is the strong one ({[round(x, 1) for x in lost]})")
    # Out of a hand's reach, but not out of a claymore's.
    p.clear()
    p.home()
    p.hold("armsmaster:iron_claymore")
    p.foe("far", 0, 3.7)
    p.foe("farther", 0, 6.0)
    p.op.pump(1.5)
    a = p.health("far", "farther")
    p.miss()
    b = p.health("far", "farther")
    p.expect(near(a[0] - b[0], 10.5) and a[1] == b[1], f"a blow at nothing reaches as far as the weapon ({a[0] - b[0]:.1f}, {a[1] - b[1]:.1f})")
    p.op.pump(1.5)
    a = p.health("far")[0]
    p.miss(0.6)
    p.miss()
    b = p.health("far")[0]
    p.expect(11 < a - b < 17, f"one in haste does little ({a - b - 10.5:.1f} more)")
    # Grass in the way of the hand.
    p.op.pump(1.5)
    p.run(f"setblock {p.x} {TOP} 2 short_grass")
    a = p.health("far")[0]
    p.op.dig_seq += 1
    p.op.send(41, vi(0) + javabot.pos_long(p.x, TOP, 2) + bytes([2]) + vi(p.op.dig_seq))
    p.op.send(46)
    p.op.pump(0.3)
    b = p.health("far")[0]
    p.expect(near(a - b, 10.5), f"grass does not save a monster ({a - b:.1f})")
    # Behind a wall.
    p.op.pump(1.3)
    p.run(f"fill {p.x - 3} {TOP} 2 {p.x + 3} {TOP + 3} 2 stone")
    a = p.health("far")[0]
    p.miss()
    b = p.health("far")[0]
    p.expect(a == b, f"a wall does ({a - b:.1f})")
    p.run(f"fill {p.x - 3} {TOP} 2 {p.x + 3} {TOP + 3} 2 air")
    # A dagger in the back.
    p.clear()
    p.hold("armsmaster:iron_dagger")
    foe = p.foe("front", 0, 2.0)
    p.run("tp @e[tag=front,distance=..9] ~ ~ ~2 0 0")
    p.op.pump(1.0)
    a = p.health("front")[0]
    p.hit(foe)
    b = p.health("front")[0]
    p.expect(near(a - b, 6.4), f"a dagger goes deep from behind ({a - b:.1f})")


def specials(p):
    for kind, k in KINDS.items():
        p.clear()
        p.home()
        p.hold(f"armsmaster:iron_{kind}")
        p.foe("front", 0, 2.2 if k["special"] != "Yank" else 6.0, more="" if k["special"] != "Yank" else ",Silent:1b")
        p.foe("back", 0, -2.2)
        a = p.health("front", "back")
        p.op.pk.clear()
        p.use(1.7)
        rest = [rvi(d, vi_len(d))[0] for q, d in p.op.pk if q == 23]
        thrown = len(p.thrown())
        b = p.health("front", "back")
        lost = [x - y for x, y in zip(a, b)]
        round_ = k["special"] in ("Whirl", "Slam", "Reap")
        hurts = lost[0] == 0 if k["special"] == "Twirl" else lost[0] >= k["damage"] * 0.7
        p.expect(hurts and (lost[1] > 0) == round_, f"{kind}: {k['special']} strikes {'nobody' if k['special'] == 'Twirl' else 'all around' if round_ else 'in front'} ({[round(x, 1) for x in lost]}, {thrown} pushes)")
        p.expect(k["rest"] in rest, f"{kind}: and rests for {k['rest']} ticks ({rest})")
        a = p.health("front")
        p.use(0.8)
        p.expect(p.health("front") == a, f"{kind}: until then it does nothing")
    # Behind the turning staff.
    p.clear()
    p.home()
    p.hold("armsmaster:iron_battlestaff")
    p.foe("front", 0, 5.0)
    p.op.pump(9.2)
    p.run("effect give @s instant_health 1 5 true")
    p.use(0.1)
    a = p.own_health()
    p.run("damage @s 10 mob_attack by @e[tag=front,limit=1,distance=..9]", 0.15)
    b = p.own_health()
    p.expect(near(a - b, 2.0, 0.3), f"little gets through a turning staff ({a - b:.1f} of 10)")


def vi_len(d):
    """Past a string."""
    n, j = rvi(d, 0)
    return j + n


def roll(p):
    p.clear()
    p.home()
    p.foe("front", 0, 5.0)
    ouch = "damage @s 4 mob_attack by @e[tag=front,limit=1,distance=..30]"

    def rolls(*way):
        p.run("effect give @s instant_health 1 5 true", 0.1)
        p.op.pk.clear()
        p.keys(*way)
        for held in ((SNEAK,), (), (SNEAK,), ()):
            p.keys(*way, *held)
        thrown = len(p.thrown())
        a = p.own_health()
        p.run(ouch, 0.1)
        return thrown, a - p.own_health()

    for name, way in (("ahead", FORWARD), ("back", BACKWARD), ("to the left", LEFT), ("to the right", RIGHT)):
        thrown, lost = rolls(way)
        p.expect(thrown == 1 and lost == 0, f"sneaking twice rolls {name}, and a blow goes past ({thrown}, {lost})")
        p.keys()
        p.op.pump(2.0)
    a = p.own_health()
    p.run(ouch, 0.2)
    p.expect(a - p.own_health() == 4, "after it a blow hurts again")
    p.op.pump(0.6)
    thrown, lost = rolls()
    p.expect(thrown == 0 and lost == 4, f"without a direction nobody rolls ({thrown}, {lost})")
    p.op.pump(0.8)
    rolls(FORWARD)
    p.op.pump(0.3)
    thrown, _ = rolls(FORWARD)
    p.expect(thrown == 0, f"nor twice at once ({thrown})")
    p.keys()


def bows(p):
    for bow, draw, shots, least in (("longbow", 1.9, 1, 9), ("shortbow", 0.8, 1, 4), ("repeater", 1.9, 3, 9)):
        p.clear()
        p.home()
        p.run("clear")
        p.hold(f"armsmaster:{bow}")
        p.run("give @s arrow 16")
        p.foe("front", 0, 7.0)
        a = p.health("front")[0]
        p.use(draw)
        p.let_go(1.6)
        lost = a - p.health("front")[0]
        m = re.search(r"Found (\d+)", " ".join(p.run("clear @s arrow 0")))
        left = int(m[1]) if m else 0
        p.expect(lost >= least and left == 16 - shots, f"{bow}: hits for {lost:.1f} with {16 - left} arrow(s)")
    p.run("clear")
    p.hold("armsmaster:longbow")
    a = p.health("front")[0]
    p.use(1.5)
    p.let_go(0.8)
    p.expect(p.health("front")[0] == a, "without arrows nothing flies")


def famous(p):
    """What some of the famous ones do besides."""
    text = " ".join(p.run("armsmaster give nonsense"))
    p.expect("no such weapon" in text, f"a weapon nobody knows ({text})")
    for perk, effect in (("Fire", "Fire"), ("Venom", "poison"), ("Frost", "slowness")):
        m = re.search(r'"(\w+)" "(%s)" "[^"]+", Perk::%s\b' % ("|".join(KINDS), perk), ARMS)
        p.clear()
        p.home()
        p.hold(f"armsmaster:{m[1]}")
        foe = p.foe("front", 0, 2.0, "vindicator")
        p.op.pump(1.7)
        p.hit(foe, 0.4)
        told = " ".join(p.run("data get entity @e[tag=front,limit=1,distance=..9] " + ("Fire" if effect == "Fire" else "active_effects")))
        ok = int((re.search(r"data: (-?\d+)s", told) or [0, 0])[1]) > 0 if effect == "Fire" else effect in told
        p.expect(ok, f"{m[1]} ({m[2]}): {perk} ({told[-120:]})")
    # One that heals by what it does.
    m = re.search(r'"(\w+)" "(%s)" "[^"]+", Perk::Leech' % "|".join(KINDS), ARMS)
    p.clear()
    p.home()
    p.hold(f"armsmaster:{m[1]}")
    foe = p.foe("front", 0, 2.0)
    p.run("damage @s 10 generic")
    p.op.pump(1.7)
    a = p.own_health()
    p.hit(foe)
    p.expect(p.own_health() > a, f"{m[1]} heals ({a} to {p.own_health()})")


def held(p, table):
    """The Armsmaster weapons in a chest filled from this table (none if there is no such one)."""
    x, z = p.x + 3, 5
    said = " ".join(p.run(f"loot replace block {x} {TOP} {z} container.0 27 loot {table}", 0.08))
    if "Unknown" in said or "find" in said:
        return None
    return re.findall(r'"armsmaster:(\w+)"', " ".join(p.run(f"data get block {x} {TOP} {z} Items", 0.08)))


def chests(p):
    """Every table named in loot.rs exists where its plugin runs, and holds what it should."""
    text = open(f"{SRC}/loot.rs").read()
    plugins = " ".join(p.run("plugins", 0.4))
    p.run(f"setblock {p.x + 3} {TOP} 5 chest")
    plain = [(t, None) for t in re.findall(r'\("([\w:/]+)", [\d.]+, "(?:iron|diamond)"\)', text)]
    fine = [(t, re.findall(r"\w+", w)) for t, w in re.findall(r'\("(\w+:chests/[\w/]+)", [\d.]+, &\[(.*?)\]\)', text)]
    for name, tables, often in (("plain", plain, 14), ("famous", fine, 12)):
        empty, wrong, rolls, finds = [], [], 0, 0
        for table, which in tables:
            whose = table.split(":")[0]
            if whose != "minecraft" and whose not in plugins.lower():
                continue
            for _ in range(often):
                got = held(p, table)
                if got is None:
                    empty.append(table)
                    break
                rolls += 1
                finds += bool(got)
                wrong += [(table, g) for g in got if which is not None and g not in which]
        p.expect(not empty and not wrong and finds > rolls * 0.06, f"{name} weapons lie in {len(tables)} kinds of chests: {finds} in {rolls} looks (missing tables {empty}, wrong {wrong[:4]})")


def bosses(p):
    plugins = " ".join(p.run("plugins", 0.4)).lower()

    left = "@e[type=!player,type=!item,type=!experience_orb,distance=..20]"
    p.clear()

    def falls(kind, nbt, times):
        for _ in range(times):
            p.op.run(f"summon {kind} {p.x}.5 {TOP} 6.5 {nbt}", 0.05)
        # Landmarks lets no single blow take more than a little from its bosses.
        for _ in range(60):
            p.op.run(f"execute as {left} run damage @s 100000 player_attack by {p.name}", 0.3)
            if plugin_bot.passed(p.op, f"unless entity {left}"):
                break
        p.op.pump(0.5)
        said = " ".join(p.run("execute as @e[type=item,distance=..30] run data get entity @s Item.components.\"minecraft:item_model\"", 0.6))
        got = re.findall(r'"armsmaster:(\w+)"', said)
        p.clear()
        return got

    p.hold("armsmaster:iron_claymore")
    star = '{NoAI:1b,CustomName:"\\u00a7aSomebody \\u00a76%s"}'
    got = falls("zombie", star % "★★★", 24)
    p.expect(8 <= len(got) <= 22, f"24 mini-bosses with three stars leave {len(got)} weapons ({got})")
    got = falls("zombie", "{NoAI:1b}", 24)
    p.expect(not got, f"24 common zombies leave none ({got})")
    got = falls("wither_skeleton", '{NoAI:1b,CustomName:"\\u00a76The Cinder King"}', 20)
    p.expect(got and set(got) <= {"cinderbrand", "hearthsplitter"}, f"a boss known by its name leaves its own ({got})")
    if "landmarks" in plugins:
        got = falls("landmarks:baron", "{NoAI:1b}", 24)
        p.expect(1 <= len(got) <= 12 and set(got) <= {"kingsgrave", "gatewarden"}, f"the baron leaves his own ({got})")


def orders(p):
    p.run("clear")
    p.expect(any("Gave " in s and "to Am_orders" in s for s in p.run("armsmaster give stormtongue")), "/armsmaster give gives")
    told = " ".join(p.run("data get entity @s Inventory", 0.4))
    p.expect("armsmaster:stormtongue" in told and "lore" in told, "with words that say what it does")
    p.run("clear")
    p.run("give @s armsmaster:iron_rapier")
    p.op.pump(2.3)
    told = " ".join(p.run("data get entity @s Inventory", 0.4))
    p.expect("lore" in told, "one from elsewhere soon has them too")
    p.op.events.clear()
    p.run("armsmaster", 0.6)
    p.expect(plugin_bot.dialog(p.op), "/armsmaster opens the armoury")
    p.op.close()
    p.expect(any("Reloaded config" in s for s in p.run("armsmaster reload")), "/armsmaster reload")
    tab = plugin_bot.suggestions(p.op, "armsmaster give iron_c", 9)
    p.expect(tab and "iron_claymore" in str(tab), f"names are completed ({str(tab)[:80]})")
    p.run("recipe take @s armsmaster:iron_claymore")
    got = [r for r in p.run("recipe give @s armsmaster:iron_claymore")]
    p.expect(any("nlocked" in r for r in got), f"there is a recipe for it ({got})")
    guest = plugin_bot.join("Am_guest", OUT)
    p.expect(any("have permission" in c for c in guest.run("armsmaster give stormtongue")), "others may only look")


def play(part, host, port, out):
    global OUT
    p, OUT = None, out
    try:
        p = Play(part, host, port, out)
        globals()[part](p)
        ok = bool(p.results) and all(p.results)
    except Exception as e:  # noqa: BLE001
        import traceback

        traceback.print_exc()
        print(f"FAIL [{part}] broke off: {e!r} ({p and p.op.kicked})", flush=True)
        ok = False
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    _, _, host, port, out, *only = sys.argv
    os.makedirs(out, exist_ok=True)
    jobs = [multiprocessing.Process(target=play, args=(s, host, int(port), out)) for s in only or PARTS]
    for j in jobs:
        j.start()
        time.sleep(0.4)
    for j in jobs:
        j.join()
    bad = [s for s, j in zip(only or PARTS, jobs) if j.exitcode]
    print("all passed" if not bad else f"FAILED: {', '.join(bad)}")
    sys.exit(bool(bad))
