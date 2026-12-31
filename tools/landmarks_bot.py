#!/usr/bin/env python3
"""End-to-end test of the Landmarks plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with landmarks.wasm in plugins/, a fresh normal world,
allow_flight = true, and ops.json naming MarkOp at level 4:

    python3 tools/landmarks_bot.py ops > <server>/ops.json
    FLINT_LANG=<vanilla dir>/lang_en.json \\
    python3 tools/landmarks_bot.py <flint tools folder> <host> <port> <outdir> [part ...]

Parts: seals, bosses, walls, champions, attacks, gear, loot, places, halls. All of them when none is named.
`places` takes ids after it (`places:windmill,old_castle`), and `places:2/3` is the second
third of all: it goes to one of each in the world as it was made, and finds it.
"""

import json
import re
import sys
import time

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:MarkOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "MarkOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

import os  # noqa: E402

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import boss as boss_bars, join  # noqa: E402

# (This folder's own modules, too.)
sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from panel_words import Page  # noqa: E402

RESULTS = []
X, Y, Z = 8, 200, 8  # the arena in the air
SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../plugins/landmarks/src")
PLACES = re.findall(r'Place \{ id: "(\w+)", name: "([^"]+)", about: ".*?", group: (\w+), size: (\w+), weight: \d+, boss: (?:Some\("(\w+)"\)|None)', open(f"{SRC}/list.rs").read())
FOES = []
for part in open(f"{SRC}/foes.rs").read().split("    Foe {\n")[1:]:
    one = lambda what: re.search(what, part).group(1)  # noqa: E731
    FOES.append(dict(id=one(r'id: "(\w+)"'), name=one(r'name: "([^"]+)"'), boss="mark: Some" in part, health=float(one(r"health: ([\d.]+)")), trophy=one(r'trophy: "(\w+)"'),
                     prize=one(r'prizes: &\[\("(\w+)"'), attacks=re.findall(r"\((\w+), \d+\)", one(r"attacks: &\[(.*?)\],"))))


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def data(op, who, path=""):
    return " ".join(op.run(f"data get entity {who} {path}".strip(), 0.25))


def number(text):
    m = re.search(r"data: ([\d.]+)f", text)
    return float(m.group(1)) if m else None


def clear(op):
    op.run("landmarks clear", 0.15)
    op.run("kill @e[type=!player]", 0.25)
    op.run("kill @e[type=!player]", 0.15)


def arena(op, dx=0.5, dz=0.5, water=False):
    """Back to the middle of the arena, healthy, everything else gone."""
    clear(op)
    op.run(f"fill {X - 15} {Y} {Z - 15} {X + 15} {Y + 6} {Z + 15} minecraft:air", 0.1)
    op.run("effect clear @s", 0.1)
    op.run(f"tp @s {X + dx} {Y} {Z + dz} 0 0", 0.3)


def hold(op, item):
    op.run(f"item replace entity @s weapon.mainhand with {item}", 0.25)


def raw(op, words):
    """Whether any packet since the last clear carries these words."""
    return any(words.encode() in d for _, d in op.seen)


def bars(op):
    op.pk = list(op.seen)
    return boss_bars(op)


def health_of(op, mob):
    return number(data(op, f"@e[type={mob},limit=1,sort=nearest]", "Health"))


def there(op, mob):
    return any("passed" in x for x in op.run(f"execute if entity @e[type={mob}]", 0.2))


def seal(op, name):
    r = " ".join(op.run(f"landmarks seal {name}", 0.3))
    m = re.search(r"(?:stands|seal) at (-?\d+) (-?\d+) (-?\d+)", r)
    return tuple(map(int, m.groups())) if m else print(r)


def tough(op, on=True):
    op.run(f"attribute @s minecraft:max_health base set {1000 if on else 20}", 0.1)
    op.run("effect give @s minecraft:instant_health 1 20 true", 0.1)


def fell(op, f, blow=100):
    """Beat a foe with blows of the player's. True when it is gone."""
    who = f"@e[type=landmarks:{f['id']},limit=1]"
    for _ in range(60):
        if not there(op, "landmarks:" + f["id"]):
            return True
        op.run(f"damage {who} {blow} minecraft:player_attack by @s", 0.45)
    return False


def seals(op):
    # The server refuses sides that the player cannot see: the top is above their eyes.
    NORTH = 2
    arena(op)
    op.run("advancement revoke @s everything", 0.2)
    f = FOES[1]
    at = seal(op, f["id"])
    hold(op, "minecraft:air")
    op.run("deop MarkOp", 0.3) if False else None
    op.use_on(*at, NORTH)
    op.pump(3.8)
    expect(there(op, "landmarks:" + f["id"]) and raw(op, "You are seen"), "a touched seal wakes its boss, which says its line")
    op.seen.clear()
    op.use_on(*at, NORTH)
    op.pump(0.4)
    expect(raw(op, "already active here"), "one at a time")
    op.run("gamemode spectator @s", 0.1)
    op.pump(23)
    expect(not there(op, "landmarks:" + f["id"]), "a boss nobody fights goes back to sleep")
    op.run("gamemode survival @s", 0.2)
    tough(op)
    op.seen.clear()
    op.use_on(*at, NORTH)
    op.pump(3.8)
    expect(there(op, "landmarks:" + f["id"]), "and can be woken again at once")
    op.run("gamemode creative @s", 0.1)
    expect(fell(op, f), "it falls")
    op.seen.clear()
    op.use_on(*at, NORTH)
    op.pump(0.4)
    expect(raw(op, "will be back in 5 days"), "after a win the seal sleeps for five days")
    # Flint tells the plugin where lodestones are: what it hears has to follow them as they come and go.
    x, y, z = at
    op.run("gamemode survival @s", 0.2)
    hold(op, "minecraft:diamond_pickaxe")
    op.seen.clear()
    dig(op, x, y, z, 2.5)
    stays = any("passed" in q for q in op.run(f"execute if block {x} {y} {z} minecraft:lodestone", 0.2))
    expect(stays and raw(op, "The seal does not move"), "nobody digs a seal out")
    op.run(f"setblock {x} {y} {z} minecraft:air", 0.5)
    op.run(f"setblock {x} {y} {z} minecraft:lodestone", 0.3)
    hold(op, "minecraft:air")
    op.seen.clear()
    op.use_on(*at, NORTH)
    op.pump(0.4)
    expect(raw(op, "will be back in 5 days"), "a seal that was gone and is back hears a touch again")
    op.run("gamemode creative @s", 0.1)
    op.run("difficulty peaceful", 0.4)
    arena(op)
    op.run(f"tp @s {X + 200} {Y} {Z}", 1.0)
    op.run(f"fill {X + 197} {Y - 1} {Z - 3} {X + 203} {Y - 1} {Z + 5} minecraft:stone", 0.2)
    op.run(f"tp @s {X + 200} {Y} {Z} 0 0", 0.3)
    at = seal(op, "undefeated")
    op.seen.clear()
    op.use_on(*at, NORTH)
    op.pump(0.4)
    expect(raw(op, "on Peaceful difficulty"), "nothing answers on peaceful")
    op.run("difficulty normal", 0.2)
    tough(op, False)


def bosses(op):
    for f in (f for f in FOES if f["boss"]):
        arena(op)
        op.run(f"advancement revoke @s only landmarks:beaten/{f['id']}", 0.1)
        op.run("clear @s", 0.1)
        op.seen.clear()
        op.run(f"landmarks boss {f['id']}", 1.0)
        mob = "landmarks:" + f["id"]
        who = f"@e[type={mob},limit=1]"
        full = health_of(op, mob)
        titles = [b[1] for b in bars(op) if b[0] in (0, 3)]
        expect(full == f["health"] and any(f["name"] in t for t in titles), f"{f['name']} stands there with {full} health and a boss bar")
        op.run(f"damage {who} 30 minecraft:lava", 0.6)
        lava = health_of(op, mob)
        op.run(f"damage {who} 20 minecraft:player_attack by @s", 0.3)
        blow = health_of(op, mob)
        expect(lava == full and blow is not None and blow < full, f"lava does nothing to it, a blow does ({full}, {lava}, {blow})")
        op.said.clear()
        op.seen.clear()
        gone = fell(op, f)
        op.pump(0.5)
        got = data(op, "@s", "Inventory")
        expect(gone and all(w in got for w in (f["trophy"], f["prize"], "relic_fragment", "minecraft:diamond")), f"{f['name']} falls and leaves {f['trophy']} and {f['prize']}")
        expect(any(f"beat {f['name']}" in re.sub("§.", "", c) for c in op.said), "everyone hears of it")
        again = " ".join(op.run(f"advancement grant @s only landmarks:beaten/{f['id']}", 0.2))
        expect("Couldn't" in again, f"the advancement was earned ({again[:80]})")
    op.run("clear @s", 0.1)
    op.seen.clear()
    op.run("landmarks journal", 0.6)
    expect(raw(op, "Beaten: 1") and raw(op, "Found: "), "the journal counts them")


def attacks(op):
    """Everybody shows all they know to a player who stands about and can take it."""
    words = {"Gaze": "Look away", "Pull": "It pulls", "Dirge": "The dirge", "Shell": "guard is up", "Feast": "feeds on"}
    for f in FOES:
        arena(op, dz=0.5)
        mob = "landmarks:" + f["id"]
        op.run(f"landmarks {'boss' if f['boss'] else 'champion'} {f['id']}", 0.5)
        tough(op)
        op.run("effect give @s minecraft:resistance 1 0 true", 0.05)
        op.run(f"data merge entity @e[type={mob},limit=1] {{Health:{f['health'] * .7:.0f}f}}", 0.1)
        op.run("gamemode survival @s", 0.1)
        op.seen.clear()
        before, want = op.health, {w for a, w in words.items() if a in f["attacks"]}
        heard, spots, t, helpers = set(), set(), time.time(), 0
        for i in range(45):
            # A rare attack may take a while to come.
            if i >= (26 if f["boss"] else 14) and heard == want:
                break
            # Back and forth, near and far.
            op.run(f"tp @s {X + .5} {Y} {Z + (.5 if i % 6 < 3 else 9.5)} 180 0", 0.9)
            heard |= {w for w in want if raw(op, w)}
            if i % 5 == 4:
                pos = re.findall(r"-?[\d.]+(?=d)", data(op, f"@e[type={mob},limit=1]", "Pos"))
                spots.add(tuple(round(float(p)) for p in pos))
        at = [float(p) for p in re.findall(r"-?[\d.]+(?=d)", data(op, f"@e[type={mob},limit=1]", "Pos"))]
        home = len(at) == 3 and abs(at[0] - X) < 26 and abs(at[2] - Z) < 26 and at[1] > Y - 9
        expect(op.health < before - (12 if f["boss"] else 4) and home and heard == want, f"{f['name']} fights: took {before - op.health:.0f}, showed {sorted(heard)} of {sorted(want)}, stands at {at}")
        op.run("gamemode creative @s", 0.1)
        tough(op, False)


def champions(op):
    for f in (f for f in FOES if not f["boss"]):
        arena(op)
        op.run("clear @s", 0.1)
        mob = "landmarks:" + f["id"]
        # As a place holds it: just the mob, which nobody woke.
        op.run("gamemode survival @s", 0.1)
        tough(op)
        op.seen.clear()
        op.run(f"summon {mob} {X + .5} {Y} {Z + 6.5}", 3.0)
        titles = [b[1] for b in bars(op) if b[0] in (0, 3)]
        full = health_of(op, mob)
        expect(full and any(f["name"] in t for t in titles), f"{f['name']} notices the player, with {full} health and a bar")
        op.run("gamemode creative @s", 0.1)
        gone = fell(op, f, 40)
        op.pump(0.3)
        expect(gone and "relic_fragment" in data(op, "@s", "Inventory"), "and leaves relic fragments")
        tough(op, False)
    op.run("clear @s", 0.1)


def dig(op, x, y, z, secs=1.6):
    op.dig_seq += 1
    op.send(41, javabot.vi(0) + javabot.pos_long(x, y, z) + bytes([1]) + javabot.vi(op.dig_seq))
    op.pump(secs)
    op.dig_seq += 1
    op.send(41, javabot.vi(3) + javabot.pos_long(x, y, z) + bytes([1]) + javabot.vi(op.dig_seq))
    op.pump(0.5)


def gear(op):
    def target(dz=4, mob="husk"):
        arena(op)
        op.run(f"summon minecraft:{mob} {X + .5} {Y} {Z + .5 + dz} {{NoAI:1b,PersistenceRequired:1b,attributes:[{{id:\"minecraft:max_health\",base:200d}}],Health:200f}}", 0.4)

    target()  # the first one only wakes the place up
    for item, dz in (("stonefist", 3), ("hollow_edge", 8), ("sunlance", 12), ("frostfang", 7), ("thornwhip", 4), ("stormcaller", 14), ("tidecaller", 4), ("gladius", 4)):
        target(dz)
        hold(op, f"landmarks:{item}")
        op.look(0, 0)
        op.use_item(0, 0)
        op.pump(1.5)
        after = health_of(op, "husk")
        expect(after is not None and after < 197, f"the {item} hurts what it should ({after} of 200)")
        op.run("data merge entity @e[type=husk,limit=1] {Health:200f}", 0.1)
        op.use_item(0, 0)
        op.pump(0.3)
        again = health_of(op, "husk")
        expect(again and again > 190, f"and then it rests ({again})")
    target(3)
    op.run(f"summon minecraft:villager {X + 2.5} {Y} {Z + 2.5} {{NoAI:1b}}", 0.2)
    hold(op, "landmarks:stonefist")
    op.pump(8)
    op.use_item(0, 0)
    op.pump(0.6)
    expect(health_of(op, "villager") == 20 and health_of(op, "husk") < 200, "villagers are left alone")
    # The pick.
    arena(op)
    op.run("gamemode survival @s", 0.1)
    op.run("clear @s", 0.1)
    hold(op, "landmarks:kings_pick")
    op.run(f"fill {X - 1} {Y} {Z + 2} {X + 1} {Y + 2} {Z + 2} minecraft:stone", 0.1)
    op.run(f"setblock {X - 1} {Y} {Z + 2} minecraft:barrel", 0.1)
    op.look_at(X + .5, Y + 1.5, Z + 2.5)
    dig(op, X, Y + 1, Z + 2, 0.8)
    op.run("tp @e[type=item] @s", 0.9)
    inv = data(op, "@s", "Inventory")
    left = [any("passed" in q for q in op.run(f"execute if block {X - 1} {Y} {Z + 2} minecraft:barrel", 0.1)), any("passed" in q for q in op.run(f"execute if block {X + 1} {Y + 2} {Z + 2} minecraft:air", 0.1))]
    expect("count: 8" in inv and "cobblestone" in inv and all(left), f"the king's pick digs three by three, but no barrel ({re.findall('count: [0-9]+', inv)}, {left})")
    # Armour.
    op.run("effect clear @s", 0.1)
    for slot, piece in (("head", "helmet"), ("chest", "chestplate"), ("legs", "leggings"), ("feet", "boots")):
        op.run(f"item replace entity @s armor.{slot} with landmarks:relic_{piece}", 0.1)
    op.pump(2.4)
    before = op.health
    op.run("damage @s 8 minecraft:fall", 0.4)
    expect("minecraft:resistance" in data(op, "@s", "active_effects") and op.health == before, "a whole relic set makes hard to hurt, and no fall harms")
    op.run("clear @s", 0.1)
    # Damage is told to the plugin only while somebody wears the set.
    op.pump(2.4)
    before = op.health
    op.run("damage @s 4 minecraft:fall", 0.4)
    expect(op.health < before, "without it a fall hurts again")
    # Charm, lamp, pathfinder.
    target(3)
    op.run("gamemode creative @s", 0.1)
    for item, effect in (("feather_charm", "slow_falling"), ("delvers_lamp", "night_vision"), ("tidecaller", "water_breathing")):
        op.run("effect clear @s", 0.1)
        hold(op, f"landmarks:{item}")
        if item != "tidecaller":
            op.use_item(0, 0)
        op.pump(2.2)
        expect(effect in data(op, "@s", "active_effects"), f"the {item} gives {effect}")
    expect("glowing" in data(op, "@e[type=husk,limit=1]", "active_effects"), "the lamp shows who hides")
    arena(op)
    hold(op, "landmarks:pathfinder")
    op.seen.clear()
    op.pk.clear()
    op.use_item(0, 0)
    op.pump(0.6)
    page = Page(op).look()
    expect("By the wayside" in page.names() and "In the sky" in page.names(), f"the pathfinder asks where to ({page.names()})")
    page.pick("By the wayside", 0.6)
    expect("Traveller's Camp" in page.names(), f"it lists the places of a kind ({page.names()})")
    page.pick("Traveller's Camp")
    expect(raw(op, "Tracking: "), "a click chooses one")
    op.pump(0.5)
    op.seen.clear()
    op.use_item(0, 0)
    op.pump(1.5)
    expect(raw(op, "sneak-use to switch") or raw(op, "right here"), "and then it points there")
    op.run("clear @s", 0.1)


def loot(op):
    arena(op)
    for table in ("castle_treasure", "mage_treasure", "sky_treasure", "deep_treasure", "corsair_treasure", "galleon_treasure"):
        op.run("clear @s", 0.1)
        for _ in range(8):
            op.run(f"loot give @s loot landmarks:chests/{table}", 0.05)
        inv = data(op, "@s", "Inventory")
        expect("landmarks:" in inv and inv.count("id:") > 6, f"chests/{table} holds the plugin's things among the game's")
    op.run("clear @s", 0.1)
    for r in ("stonefist", "kings_pick", "relic_helmet", "pathfinder"):
        r2 = " ".join(op.run(f"recipe give @s landmarks:{r}", 0.2))
        expect("Unlocked" in r2 or "No new recipes" in r2, f"there is a recipe for {r} ({r2})")


def chunk_blocks(d, state):
    """Where a block state is in a chunk packet (id 47): the chunk, and its places there."""
    import struct
    vi = javabot.rvi
    cx, cz = struct.unpack(">ii", d[:8])
    n, j = vi(d, 8)
    for _ in range(n):  # height maps
        _, j = vi(d, j)
        size, j = vi(d, j)
        j += 8 * size
    _, j = vi(d, j)
    out = []
    for sec in range(24):
        j += 4  # how many blocks and fluids
        for kind, cells in (("block", 4096), ("biome", 4096)):
            bits, j = d[j], j + 1
            palette = None
            if bits == 0:
                _, j = vi(d, j)
                continue
            if bits <= 8:
                size, j = vi(d, j)
                palette = []
                for _ in range(size):
                    v, j = vi(d, j)
                    palette.append(v)
            each = 64 // bits
            words = -(-cells // each)
            if kind == "block" and (palette is None or state in palette):
                longs = struct.unpack(f">{words}Q", d[j:j + 8 * words])
                want = palette.index(state) if palette is not None else state
                for i in range(cells):
                    if longs[i // each] >> (i % each * bits) & (1 << bits) - 1 == want:
                        out.append((cx * 16 + (i & 15), sec * 16 - 64 + (i >> 8), cz * 16 + (i >> 4 & 15)))
            j += 8 * words
    return out


def halls(op, only=""):
    """The nine bosses where they belong: every seal in the world as it was made wakes its own."""
    state = 26016  # minecraft:lodestone
    for id, name, group, size, boss in (p for p in PLACES if p[4] and (not only or p[0] in only.split(","))):
        op.run("gamemode spectator @s", 0.1)
        op.said.clear()
        said = " ".join(op.run(f"landmarks locate {id}", 0.5) + op.said)
        # A rare one takes the server a while.
        t = time.time()
        while not re.search(r"is at|anywhere near", said) and time.time() < t + 20:
            op.pump(0.2)
            said = " ".join(op.said + op.chat)
        m = re.search(r"is at (-?\d+) ~ (-?\d+)", said)
        if not m:
            expect(False, f"{name}: none near ({said})")
            continue
        x, z = map(int, m.groups())
        op.run(f"tp @s {x + 3000} 300 {z}", 1.0)
        op.seen.clear()
        op.run(f"tp @s {x + 8} 120 {z + 8}", 5.0)
        found = []
        for pid, d in op.seen:
            if len(d) > 4000 and pid == CHUNK:
                found += chunk_blocks(d, state)
        found = [f for f in found if abs(f[0] - x) < 90 and abs(f[2] - z) < 90]
        if not expect(len(found) == 1, f"{name} has one seal: {found}"):
            continue
        at = found[0]
        op.run("landmarks clear", 0.1)
        op.run(f"tp @s {at[0] + 2.5} {at[1]} {at[2] + .5}", 1.0)
        op.run("gamemode survival @s", 0.1)
        tough(op)
        hold(op, "minecraft:air")
        op.run("attribute @s minecraft:gravity base set 0", 0.1)
        op.seen.clear()
        op.use_on(*at)
        op.pump(3.9)
        who = f"@e[type=landmarks:{boss},limit=1]"
        pos = [float(p) for p in re.findall(r"-?[\d.]+(?=d)", data(op, who, "Pos"))]
        near = len(pos) == 3 and abs(pos[0] - at[0]) < 8 and abs(pos[2] - at[2]) < 8 and abs(pos[1] - at[1]) < 4
        expect(near, f"and {boss} steps out beside it: seal {at}, boss {[round(p, 1) for p in pos]}")
        op.pump(10)
        pos = [float(p) for p in re.findall(r"-?[\d.]+(?=d)", data(op, who, "Pos"))]
        blessed = any(raw(op, w) for w in ("inactive here",))
        expect(len(pos) == 3 and not blessed and op.health < 1000, f"and fights ({1000 - op.health:.0f} hurt, now at {[round(p, 1) for p in pos]})")
        op.run("landmarks clear", 0.2)
        tough(op, False)
    op.run("attribute @s minecraft:gravity base set 0.08", 0.1)
    op.run("gamemode creative @s", 0.1)


CHUNK = 47


def places(op, which=""):
    ids = [p for p in PLACES]
    if "/" in which:
        k, n = map(int, which.split("/"))
        ids = ids[k - 1::n]
    elif which:
        ids = [p for p in PLACES if p[0] in which.split(",")]
    op.run("gamemode spectator @s", 0.2)
    slow, spots = {}, {}
    for id, name, group, size, boss in ids:
        op.run(f"execute in minecraft:overworld run tp @s 0 150 0", 0.1)
        t = time.time()
        op.seen.clear()
        op.said.clear()
        op.run(f"landmarks locate {id}", 0.05)
        m = None
        while not m and time.time() < t + 40:
            op.pump(0.05)
            m = re.search(r"is at (-?\d+) ~ (-?\d+)", " ".join(op.said + op.chat))
            if "anywhere near" in " ".join(op.said + op.chat):
                break
        slow[id] = round(time.time() - t, 2)
        if not m:
            expect(False, f"{name}: none near ({slow[id]} s)")
            continue
        x, z = map(int, m.groups())
        op.run(f"advancement revoke @s only landmarks:found/{id}", 0.05)
        op.seen.clear()
        op.run(f"tp @s {x + 8} 180 {z + 8}", 2.5)
        ok = False
        for dx, dz in ((8, 8), (1, 1), (-5, -5), (8, -5), (-5, 8)):
            # Into the first height where the game says this is the place.
            test = f"if predicate {{type:\"minecraft:location_check\",predicate:{{structures:\"landmarks:{id}\"}}}} run tp @s ~ ~ ~"
            for y in range(-60, 316, 4):
                op.run(f"execute positioned {x + dx} {y} {z + dz} {test}", 0.0)
            op.pump(1.6)
            ok = any(b"landmarks:found/" + id.encode() in d or b"Discovered" in d for _, d in op.seen)
            if ok:
                break
        spots[id] = [round(v) for v in op.pos[:3]] if op.pos else None
        expect(ok, f"{name} at {spots[id]} (looked for {slow[id]} s)")
    json.dump(spots, open(f"{op.out}/../spots_{which.replace('/', '_').replace(',', '_')[:20]}.json", "w"))
    print("slowest to find:", sorted(slow.items(), key=lambda s: -s[1])[:8])
    op.run("gamemode creative @s", 0.2)


def walls(op):
    """A wall hides a boss: its bar goes, and comes back when it can be seen."""
    arena(op)
    op.run("landmarks boss undefeated", 1.0)
    who = "@e[type=landmarks:undefeated,limit=1]"
    op.run(f"data merge entity {who} {{NoAI:1b}}", 0.1)

    def bar(secs, *lines):
        """Whether a bar comes (0) or goes (1) in this time, from these commands on."""
        op.seen.clear()
        for line in lines:
            op.run(line, 0.1)
        op.pump(secs)
        return [b[0] for b in bars(op) if b[0] in (0, 1)]

    wall = f"fill {X - 12} {Y} {Z + 5} {X + 12} {Y + 10} {Z + 5} minecraft:"
    expect(health_of(op, "landmarks:undefeated") and "CustomNameVisible" not in data(op, who), "its name is not on show through walls")
    op.run(wall + "stone", 0.1)
    op.run(f"tp {who} {X + .5} {Y} {Z + 10.5}", 0.1)
    expect(bar(12.5) == [1], "behind a wall its bar goes, and stays away")
    back = bar(1.5, wall + "glass")
    expect(back == [0], f"through glass it is seen ({back})")
    op.run(wall + "air", 0.1)


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("MarkOp", out)
    op.out = out
    # What came in since a test last cleared it: `run` forgets packets and chat each time.
    op.seen, op.said, take = [], [], op.on_packet

    def on_packet(pid, d):
        n = len(op.chat)
        take(pid, d)
        op.seen.append((pid, d))
        op.said += op.chat[n:]

    op.on_packet = on_packet
    for line in ("gamerule spawn_mobs false", "gamerule keep_inventory true", "gamerule natural_health_regeneration false", "difficulty normal", "gamemode creative @s", "clear @s"):
        op.run(line, 0.15)
    if op.health <= 0:
        op.send(12, b"\x00")
        op.pump(1.0)
    parts = {"seals": seals, "bosses": bosses, "walls": walls, "champions": champions, "attacks": attacks, "gear": gear, "loot": loot, "places": places, "halls": halls}
    names = sys.argv[5:] or list(parts)
    if any(not n.startswith(("places", "halls")) for n in names):
        op.run(f"execute in minecraft:overworld run tp @s {X + .5} {Y} {Z + .5}", 3)
        op.run(f"fill {X - 24} {Y - 1} {Z - 24} {X + 24} {Y - 1} {Z + 24} minecraft:polished_blackstone", 0.3)
    for name in names:
        what, _, more = name.partition(":")
        parts[what](op, more) if more else parts[what](op)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
