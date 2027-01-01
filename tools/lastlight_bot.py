#!/usr/bin/env python3
"""End-to-end test of the Lastlight plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with lastlight.wasm in plugins/, a fresh normal world,
allow_flight = true, and ops.json naming LightOp at level 4:

    python3 tools/lastlight_bot.py ops > <server>/ops.json
    FLINT_LANG=<vanilla dir>/lang_en.json \\
    python3 tools/lastlight_bot.py <flint tools folder> <host> <port> <outdir> [part ...]

Parts: bosses, seals, walls, champions, attacks, creatures, elites, land, gear, void, loot, spread,
places, halls. All of them when none is named. `places` and `attacks` take ids after them
(`places:waylight,lost_vault`), and `places:2/3` is the second third of all.
"""

import json
import re
import sys
import time

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:LightOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "LightOp", "level": 4, "bypassesPlayerLimit": False}]))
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
SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../plugins/lastlight/src")
PLACES = re.findall(r'Place \{ id: "(\w+)", name: "([^"]+)", about: ".*?", group: (\w+), size: (\w+), weight: \d+, boss: (?:Some\("(\w+)"\)|None)', open(f"{SRC}/list.rs").read())
LANDS = re.findall(r'\("(\w+)", "([^"]+)", "§', open(f"{SRC}/land.rs").read())
ELITES = re.findall(r'Elite \{ id: "(\w+)", name: "([^"]+)", land: "(\w+)", from: ([\w":]+), health: ([\d.]+)', open(f"{SRC}/beasts.rs").read())
FROM = dict(re.findall(r'const (\w+): &str = "([\w:]+)"', open(f"{SRC}/beasts.rs").read()))
FOES = []
for part in open(f"{SRC}/foes.rs").read().split("    Foe {\n")[1:]:
    one = lambda what: re.search(what, part).group(1)  # noqa: E731
    FOES.append(dict(id=one(r'id: "(\w+)"'), name=one(r'name: "([^"]+)"'), boss="mark: Some" in part, health=float(one(r"health: ([\d.]+)")), trophy=one(r'trophy: "(\w+)"'),
                     prize=one(r'prizes: &\[\("(\w+)"'), attacks=re.findall(r"\((\w+), \d+\)", one(r"attacks: &\[(.*?)\],"))))
END = "execute in minecraft:the_end "


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def data(op, who, path=""):
    return " ".join(op.run(f"data get entity {who} {path}".strip(), 0.25))


def number(text):
    m = re.search(r"data: ([\d.]+)f", text)
    return float(m.group(1)) if m else None


def place_of(op, who):
    return [float(p) for p in re.findall(r"-?[\d.]+(?=d)", data(op, who, "Pos"))]


def clear(op):
    op.run("lastlight clear", 0.15)
    op.run("kill @e[type=!player]", 0.25)
    op.run("kill @e[type=!player]", 0.15)


def arena(op, dx=0.5, dz=0.5):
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
    r = " ".join(op.run(f"lastlight seal {name}", 0.3))
    m = re.search(r"(?:stands|seal) at (-?\d+) (-?\d+) (-?\d+)", r)
    return tuple(map(int, m.groups())) if m else print(r)


def tough(op, on=True):
    op.run(f"attribute @s minecraft:max_health base set {1000 if on else 20}", 0.1)
    op.run("effect give @s minecraft:instant_health 1 20 true", 0.1)


def fell(op, f, blow=100):
    """Beat a foe with blows of the player's. True when it is gone."""
    who = f"@e[type=lastlight:{f['id']},limit=1]"
    for _ in range(60):
        if not there(op, "lastlight:" + f["id"]):
            return True
        op.run(f"damage {who} {blow} minecraft:player_attack by @s", 0.45)
    return False


def let_go(op):
    op.send(41, javabot.vi(6) + javabot.pos_long(0, 0, 0) + b"\x00" + javabot.vi(0))


def seals(op):
    arena(op)
    op.run("advancement revoke @s everything", 0.2)
    f = FOES[1]
    at = seal(op, f["id"])
    hold(op, "minecraft:air")
    op.use_on(*at, face=2)  # The side towards the player: the top is above their eyes.
    op.pump(3.8)
    expect(there(op, "lastlight:" + f["id"]) and raw(op, "You still have a name"), "a touched seal wakes its boss, which says its line")
    op.seen.clear()
    op.use_on(*at, face=2)
    op.pump(0.4)
    expect(raw(op, "already active here"), "one at a time")
    op.run("gamemode spectator @s", 0.1)
    op.pump(23)
    expect(not there(op, "lastlight:" + f["id"]), "a boss nobody fights goes back to sleep")
    op.run("gamemode survival @s", 0.2)
    tough(op)
    op.use_on(*at, face=2)
    op.pump(3.8)
    expect(there(op, "lastlight:" + f["id"]), "and can be woken again at once")
    op.run("gamemode creative @s", 0.1)
    expect(fell(op, f), "it falls")
    op.seen.clear()
    op.use_on(*at, face=2)
    op.pump(0.4)
    expect(raw(op, "will respawn in"), "after a win the seal sleeps for some days")
    # Flint tells the plugin where lodestones are: what it hears has to follow them as they come and go.
    x, y, z = at
    op.run("gamemode survival @s", 0.2)
    hold(op, "minecraft:diamond_pickaxe")
    op.seen.clear()
    dig(op, x, y, z, 2.5)
    expect(raw(op, "The seal does not move") and is_block(op, x, y, z, "minecraft:lodestone"), "nobody digs a seal out")
    op.run(f"setblock {x} {y} {z} minecraft:air", 0.5)
    op.run(f"setblock {x} {y} {z} minecraft:lodestone", 0.3)
    hold(op, "minecraft:air")
    op.seen.clear()
    op.use_on(*at, face=2)
    op.pump(0.4)
    expect(raw(op, "will respawn in"), "a seal that was gone and is back hears a touch again")
    op.run("gamemode creative @s", 0.1)
    tough(op, False)


def bosses(op):
    for f in (f for f in FOES if f["boss"]):
        arena(op)
        op.run(f"advancement revoke @s only lastlight:beaten/{f['id']}", 0.1)
        op.run("clear @s", 0.1)
        op.seen.clear()
        op.run(f"lastlight boss {f['id']}", 1.0)
        mob = "lastlight:" + f["id"]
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
        gone = fell(op, f)
        op.pump(0.5)
        got = data(op, "@s", "Inventory")
        expect(gone and all(w in got for w in (f["trophy"], f["prize"], "raw_star", "minecraft:diamond")), f"{f['name']} falls and leaves {f['trophy']} and {f['prize']}")
        expect(any(f"beat {f['name']}" in re.sub("§.", "", c) for c in op.said), "everyone hears of it")
        again = " ".join(op.run(f"advancement grant @s only lastlight:beaten/{f['id']}", 0.2))
        expect("Couldn't" in again, f"the advancement was earned ({again[:80]})")
    op.run("clear @s", 0.1)
    op.seen.clear()
    op.run("lastlight journal", 0.6)
    expect(raw(op, "Beaten: 1") and raw(op, "Places: "), "the journal counts them")


def attacks(op, only=""):
    """Everybody shows all they know to a player who stands about and can take it."""
    words = {"Eclipse": "The light goes out", "Silence": "It listens", "Pull": "It pulls", "Shell": "guard is up", "Feast": "feeds on"}
    for f in (f for f in FOES if not only or f["id"] in only.split(",")):
        arena(op)
        mob = "lastlight:" + f["id"]
        op.run(f"lastlight {'boss' if f['boss'] else 'champion'} {f['id']}", 0.5)
        tough(op)
        op.run(f"data merge entity @e[type={mob},limit=1] {{Health:{f['health'] * .7:.0f}f}}", 0.1)
        op.run("gamemode survival @s", 0.1)
        op.seen.clear()
        before, want = op.health, {w for a, w in words.items() if a in f["attacks"]}
        heard = set()
        for i in range(60):
            if i >= (26 if f["boss"] else 14) and heard == want:
                break
            op.run(f"tp @s {X + .5} {Y} {Z + (.5 if i % 6 < 3 else 9.5)} 180 0", 0.9)
            heard |= {w for w in want if raw(op, w)}
        at = place_of(op, f"@e[type={mob},limit=1]")
        home = len(at) == 3 and abs(at[0] - X) < 26 and abs(at[2] - Z) < 26 and at[1] > Y - 9
        expect(op.health < before - (12 if f["boss"] else 4) and home and heard == want, f"{f['name']} fights: took {before - op.health:.0f}, showed {sorted(heard)} of {sorted(want)}, stands at {[round(v) for v in at]}")
        op.run("gamemode creative @s", 0.1)
        tough(op, False)


def champions(op):
    for f in (f for f in FOES if not f["boss"]):
        arena(op)
        op.run("clear @s", 0.1)
        mob = "lastlight:" + f["id"]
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
        expect(gone and "raw_star" in data(op, "@s", "Inventory"), "and leaves raw stars")
        tough(op, False)
    op.run("clear @s", 0.1)


def spawned(op, kind, nbt=""):
    """Summon a mob before the player. Gives its entity id."""
    op.events.clear()
    op.run(f"summon {kind} {X + .5} {Y} {Z + 2.5} {nbt}".strip(), 0.6)
    return next((e[1] for e in op.events if e[0] == "add_entity"), None)


def click_mob(op, entity):
    op.send(26, javabot.vi(entity) + javabot.vi(0) + b"\x00\x00")
    op.pump(0.5)


def creatures(op):
    want = {"stargrazer": 26, "lanternmoth": 8, "drifter": 20, "gloamling": 18, "shardback": 24, "riftstalker": 26, "husher": 30, "voidwisp": 16}
    for mob, health in want.items():
        arena(op)
        op.run(f"summon lastlight:{mob} {X + .5} {Y} {Z + 4.5}", 0.5)
        have = health_of(op, "lastlight:" + mob)
        op.run("clear @s", 0.1)
        op.run(f"damage @e[type=lastlight:{mob},limit=1] 500 minecraft:player_attack by @s", 0.4)
        expect(have == health and not there(op, "lastlight:" + mob), f"a {mob} stands there with {have} health, and can be beaten")
    # Monsters do fight.
    op.run("gamemode survival @s", 0.1)
    for mob in ("gloamling", "shardback", "riftstalker", "husher", "voidwisp"):
        arena(op)
        tough(op)
        before = op.health
        op.run(f"summon lastlight:{mob} {X + .5} {Y} {Z + 8.5}", 7)
        # (A wisp is as slow to notice somebody as a blaze is.)
        for _ in range(20 if mob == "voidwisp" else 0):
            if op.health < before:
                break
            op.pump(1)
        dark = "minecraft:darkness" in data(op, "@s", "active_effects")
        expect(op.health < before and (mob != "husher" or dark), f"a {mob} attacks ({before} to {op.health})")
    # Riftstalkers leap.
    arena(op)
    op.run(f"tp @s {X + .5} {Y} {Z - 10} 0 0", 0.2)
    op.run(f"summon lastlight:riftstalker {X + .5} {Y} {Z + 6.5} {{attributes:[{{id:\"minecraft:movement_speed\",base:0d}}]}}", 0.2)
    leapt = False
    for _ in range(30):
        op.pump(0.5)
        at = place_of(op, "@e[type=lastlight:riftstalker,limit=1]")
        if len(at) == 3 and at[2] < Z - 5:
            leapt = True
            break
    expect(leapt, "a riftstalker is suddenly behind its prey")
    tough(op, False)
    # Honey and silk.
    for mob, tool, thing in (("lanternmoth", "minecraft:glass_bottle", "moth_honey"), ("stargrazer", "minecraft:shears", "void_silk")):
        arena(op)
        op.run("clear @s", 0.1)
        hold(op, f"{tool} 1")
        entity = spawned(op, "lastlight:" + mob, "{NoAI:1b}")
        click_mob(op, entity)
        got = data(op, "@s", "Inventory")
        op.seen.clear()
        hold(op, f"{tool} 1")
        click_mob(op, entity)
        expect(thing in got and (raw(op, "no honey left") or raw(op, "grow back")), f"a {mob} gives {thing} once for a while")
    op.run("gamemode creative @s", 0.1)
    op.run("clear @s", 0.1)


def elites(op):
    for id, name, _, mob, health in ELITES:
        arena(op)
        mob = FROM.get(mob, mob.strip('"'))
        r = " ".join(op.run(f"lastlight elite {id}", 0.3))
        d = data(op, f"@e[type={mob},limit=1]")
        hp = re.search(r"Health: ([\d.]+)f", d)
        expect(name in r and name in d and hp and float(hp.group(1)) == float(health), f"{name} comes with its name and health {hp and hp.group(1)}")
    arena(op)
    op.run("clear @s", 0.1)
    op.run("gamemode survival @s", 0.1)
    tough(op)
    op.run("lastlight elite prismback", 0.3)
    before = op.health
    op.run("damage @e[type=lastlight:shardback,limit=1] 30 minecraft:player_attack by @s", 0.3)
    thorn = op.health
    op.run("damage @e[type=lastlight:shardback,limit=1] 500 minecraft:player_attack by @s", 0.3)
    op.run("tp @e[type=item] @s", 2.0)
    expect(thorn < before and op.health < thorn - 2, f"a prismback gives blows back, and bursts ({before}, {thorn}, {op.health})")
    expect("raw_star" in data(op, "@s", "Inventory"), "a beaten elite leaves raw stars")
    op.run("gamemode creative @s", 0.1)
    tough(op, False)


def dig(op, x, y, z, secs=1.6):
    op.dig_seq += 1
    op.send(41, javabot.vi(0) + javabot.pos_long(x, y, z) + bytes([1]) + javabot.vi(op.dig_seq))
    op.pump(secs)
    op.dig_seq += 1
    op.send(41, javabot.vi(3) + javabot.pos_long(x, y, z) + bytes([1]) + javabot.vi(op.dig_seq))
    op.pump(0.5)


def is_block(op, x, y, z, block):
    return any("passed" in q for q in op.run(f"execute if block {x} {y} {z} {block}", 0.15))


def suit(op):
    for slot, piece in (("head", "helmet"), ("chest", "chestplate"), ("legs", "leggings"), ("feet", "boots")):
        op.run(f"item replace entity @s armor.{slot} with lastlight:star_{piece}", 0.1)


def gear(op):
    def target(dz=4, mob="husk"):
        arena(op)
        op.run(f"summon minecraft:{mob} {X + .5} {Y} {Z + .5 + dz} {{NoAI:1b,PersistenceRequired:1b,attributes:[{{id:\"minecraft:max_health\",base:200d}}],Health:200f}}", 0.4)

    target()  # the first one only wakes the place up
    for item, dz in (("dawnbreaker", 12), ("prismblade", 5), ("unwriter", 4)):
        target(dz)
        hold(op, f"lastlight:{item}")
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
    hold(op, "lastlight:unwriter")
    op.pump(8)
    op.use_item(0, 0)
    op.pump(0.6)
    expect(health_of(op, "villager") == 20 and health_of(op, "husk") < 200, "villagers are left alone")
    # The crook pulls.
    arena(op)
    op.run(f"summon minecraft:husk {X + .5} {Y} {Z + 11.5} {{attributes:[{{id:\"minecraft:movement_speed\",base:0d}}]}}", 0.4)
    hold(op, "lastlight:herders_crook")
    op.use_item(0, 0)
    op.pump(1.5)
    at = place_of(op, "@e[type=husk,limit=1]")
    expect(len(at) == 3 and at[2] < Z + 8, f"the herder's crook drags monsters near ({at})")
    # The bow.
    target(9)
    op.run("gamemode survival @s", 0.1)
    op.run("clear @s", 0.1)
    hold(op, "lastlight:starfall_bow")
    op.look(0, 0)
    op.use_item(0, 0)
    op.pump(1.3)
    let_go(op)
    op.pump(1)
    none = health_of(op, "husk")
    op.run("give @s minecraft:arrow 5", 0.2)
    op.use_item(0, 0)
    op.pump(1.4)
    let_go(op)
    op.pump(1.2)
    after = health_of(op, "husk")
    expect(none == 200 and after < 190 and "count: 4" in data(op, "@s", "Inventory"), f"the starfall bow needs an arrow, and it bursts ({none}, {after})")
    # The pick takes a vein.
    arena(op)
    op.run("clear @s", 0.1)
    hold(op, "lastlight:star_pick")
    op.run(f"fill {X - 1} {Y} {Z + 2} {X + 1} {Y + 1} {Z + 2} minecraft:iron_ore", 0.1)
    op.run(f"setblock {X + 2} {Y} {Z + 2} minecraft:stone", 0.1)
    op.look_at(X + .5, Y + 1.5, Z + 2.5)
    dig(op, X, Y + 1, Z + 2, 1.0)
    op.run("tp @e[type=item] @s", 0.9)
    inv = data(op, "@s", "Inventory")
    expect("raw_iron" in inv and "count: 6" in inv and is_block(op, X + 2, Y, Z + 2, "minecraft:stone"), f"the starmetal pick digs a whole vein and nothing else ({re.findall('count: [0-9]+', inv)})")
    op.run(f"setblock {X} {Y} {Z + 2} lastlight:star_ore", 0.1)
    op.look_at(X + .5, Y + .5, Z + 2.5)
    dig(op, X, Y, Z + 2, 1.6)
    op.run("tp @e[type=item] @s", 0.9)
    expect("lastlight:raw_star" in data(op, "@s", "Inventory"), "star ore gives raw stars")
    # The hook. The scripted player does not fly by itself: what the server sends it counts.
    arena(op)
    op.run(f"fill {X - 1} {Y} {Z + 14} {X + 1} {Y + 5} {Z + 14} minecraft:stone", 0.1)
    hold(op, "lastlight:starhook")
    op.look(0, 0)
    op.seen.clear()
    op.use_item(0, 0)
    op.pump(0.4)
    moved = [p for p, d in op.seen if p in VELOCITY]
    before = op.health
    op.run("damage @s 8 minecraft:fall", 0.3)
    expect(moved and op.health == before, f"the starhook throws the player, and the landing is soft ({len(moved)})")
    # Armour, food.
    op.run("effect clear @s", 0.1)
    suit(op)
    op.pump(1.6)
    expect("minecraft:night_vision" in data(op, "@s", "active_effects"), "a whole starmetal set sees in the dark")
    op.run("clear @s", 0.1)
    op.run("effect clear @s", 0.1)
    hold(op, "lastlight:moth_honey")
    op.use_item(0, 0)
    op.pump(2.2)
    have = data(op, "@s", "active_effects")
    expect("minecraft:slow_falling" in have, "moth honey makes light")
    op.run("gamemode creative @s", 0.1)
    # The compass.
    hold(op, "lastlight:star_compass")
    op.seen.clear()
    op.use_item(0, 0)
    op.pump(0.5)
    expect(raw(op, "only works in the End"), "the star compass knows only the End")
    op.run(END + "run tp @s 1500.5 200 0.5", 2.5)
    op.seen.clear()
    op.pk.clear()
    op.use_item(0, 0)
    op.pump(1.0)
    page = Page(op).look()
    expect("Wayfarer's Rest" in page.names() and ("The Lost Vault" in page.names() or "Next page" in page.names()), f"there it asks where to ({page.names()})")
    page.pick("Wayfarer's Rest")
    expect(raw(op, "Tracking: "), "a click chooses one")
    op.pump(1.5)
    op.seen.clear()
    op.use_item(0, 0)
    op.pump(4.0)
    expect(raw(op, "blocks to the") or raw(op, "right here"), "and then it points there")
    op.run("clear @s", 0.1)
    op.run(f"execute in minecraft:overworld run tp @s {X + .5} {Y} {Z + .5}", 2)


VELOCITY = (104,)


def void(op):
    """Falling out of the End with a feather, with the whole set, and with nothing."""
    op.run(END + "run tp @s 3000.5 150 3000.5", 2.5)
    op.run(END + "run fill 2990 148 2990 3010 148 3010 minecraft:end_stone", 0.2)
    op.run("gamerule keep_inventory true", 0.1)

    def fall():
        op.run("gamemode survival @s", 0.1)
        op.run("effect give @s minecraft:instant_health 1 20 true", 0.1)
        op.run(END + "run tp @s 3000.5 149 3000.5", 1.6)
        op.run(END + "run tp @s 3060.5 -70 3000.5", 1.2)
        at = place_of(op, "@s")
        op.run(END + "run tp @s 3000.5 149 3000.5", 0.2)
        return at

    op.run("clear @s", 0.1)
    op.run("give @s lastlight:void_feather 2", 0.2)
    at = fall()
    expect(len(at) == 3 and at[1] > 140 and "count: 1" in data(op, "@s", "Inventory"), f"a feather brings back from the void, once each ({at})")
    op.run("clear @s", 0.1)
    suit(op)
    op.pump(1.2)
    at = fall()
    expect(len(at) == 3 and at[1] > 140, f"the starmetal set throws back from the void ({at})")
    before = op.health
    at = fall()
    expect(not (len(at) == 3 and at[1] > 140), f"but not twice at once ({at}, {before} to {op.health})")
    op.run("clear @s", 0.1)
    if op.health <= 0:
        op.send(12, b"\x00")
        op.pump(1.0)
    op.run("gamemode creative @s", 0.1)
    op.run(f"execute in minecraft:overworld run tp @s {X + .5} {Y} {Z + .5}", 2)

    # The set lets its wearer see in the dark, from when it is whole until it is not.
    def sees():
        op.pump(2.4)
        op.run("effect clear @s", 0.1)
        op.pump(2.4)
        return "minecraft:night_vision" in data(op, "@s", "active_effects")

    suit(op)
    whole = sees()
    op.run("item replace entity @s armor.feet with minecraft:air", 0.1)
    expect(whole and not sees(), "the whole starmetal set sees in the dark, three pieces do not")
    suit(op)
    for keep in ("true", "false"):
        op.run(f"gamerule keep_inventory {keep}", 0.1)
        op.run("kill @s", 0.5)
        op.send(12, b"\x00")
        op.pump(1.0)
        expect(sees() == (keep == "true"), "whoever dies and keeps the set sees on" if keep == "true" else "whoever loses the set by dying does not")
    op.run("gamerule keep_inventory true", 0.1)
    op.run("clear @s", 0.1)
    op.run(f"execute in minecraft:overworld run tp @s {X + .5} {Y} {Z + .5}", 2)


def loot(op):
    arena(op)
    for table in ("rest", "shrine", "waylight_top", "ship_treasure", "graveyard_treasure", "observatory_treasure", "rime_treasure", "archive_treasure", "court_treasure", "crown_treasure", "cloister", "vault_treasure"):
        op.run("clear @s", 0.1)
        for _ in range(8):
            op.run(f"loot give @s loot lastlight:chests/{table}", 0.05)
        inv = data(op, "@s", "Inventory")
        expect("lastlight:" in inv and inv.count("id:") > 4, f"chests/{table} holds the plugin's things among the game's")
    op.run("clear @s", 0.1)
    for r in ("star_ingot", "star_pick", "star_helmet", "star_compass", "dawnbreaker", "gloam_planks", "void_feather", "lumen_stew"):
        r2 = " ".join(op.run(f"recipe give @s lastlight:{r}", 0.2))
        expect("Unlocked" in r2 or "No new recipes" in r2, f"there is a recipe for {r} ({r2})")


def land(op):
    """Every biome is there, and a player who comes to it hears its name."""
    op.run("gamemode spectator @s", 0.2)
    op.run(END + "run tp @s 0 150 0", 2)
    for id, name in LANDS:
        op.said.clear()
        t = time.time()
        said = " ".join(op.run(END + f"positioned 0 80 0 run locate biome lastlight:{id}", 0.3))
        while "[" not in said and time.time() < t + 20:
            op.pump(0.3)
            said = " ".join(op.said + op.chat)
        m = re.search(r"\[(-?\d+), (-?\d+), (-?\d+)\]", said)
        if not m:
            expect(False, f"{name}: none near ({said})")
            continue
        op.seen.clear()
        op.run(END + "run tp @s {} {} {}".format(*m.groups()), 2.0)
        # (Biome Titles, where it is there, waits until one has come to stay.)
        for _ in range(12):
            if raw(op, name):
                break
            op.pump(0.5)
        expect(raw(op, name), f"{name} at {m.groups()}, and it says its name")
    op.run("gamemode creative @s", 0.1)
    op.run(f"execute in minecraft:overworld run tp @s {X + .5} {Y} {Z + .5}", 2)


def locate(op, id):
    op.said.clear()
    t = time.time()
    op.run(f"lastlight locate {id}", 0.05)
    while time.time() < t + 40:
        said = " ".join(op.said + op.chat)
        m = re.search(r"is at (-?\d+) ~ (-?\d+)", said)
        if m or "anywhere near" in said:
            return tuple(map(int, m.groups())) if m else None, round(time.time() - t, 2)
        op.pump(0.05)
    return None, 40


def spread(op):
    """How far it is to the nearest of each kind, from ten points of the outer islands."""
    points = [(1500, 0), (0, 1500), (-1500, 0), (0, -1500), (3000, 3000), (-3000, 3000), (-3000, -3000), (3000, -3000), (5000, 0), (-5000, 0)]
    op.run("gamemode spectator @s", 0.1)
    far = {}
    for x, z in points:
        op.run(END + f"run tp @s {x} 150 {z}", 0.2)
        for id, *_ in PLACES:
            at, _ = locate(op, id)
            far.setdefault(id, []).append(round(((at[0] - x) ** 2 + (at[1] - z) ** 2) ** .5) if at else 10 ** 6)
    for id, _, group, size, _ in PLACES:
        d = sorted(far[id])
        limit = {"Small": 3000, "Medium": 4000, "Large": 5000, "Colossal": 6000}[size]
        expect(d[5] < limit, f"{id}: usually {d[5]} blocks away, from {d[0]} to {d[-1]}")
    op.run("gamemode creative @s", 0.1)


def places(op, which=""):
    ids = list(PLACES)
    if "/" in which:
        k, n = map(int, which.split("/"))
        ids = ids[k - 1::n]
    elif which:
        ids = [p for p in PLACES if p[0] in which.split(",")]
    op.run("gamemode spectator @s", 0.2)
    spots = {}
    for id, name, group, size, boss in ids:
        op.run(END + "run tp @s 1500 150 0", 0.5)
        at, secs = locate(op, id)
        if not at:
            expect(False, f"{name}: none near ({secs} s)")
            continue
        x, z = at
        op.run(f"advancement revoke @s only lastlight:found/{id}", 0.05)
        op.seen.clear()
        op.run(END + f"run tp @s {x + 8} 180 {z + 8}", 2.5)
        ok = False
        for dx, dz in ((8, 8), (1, 1), (-5, -5), (8, -5), (-5, 8), (0, 14), (14, 0)):
            # Into the first height where the game says this is the place.
            test = f"if predicate {{type:\"minecraft:location_check\",predicate:{{structures:\"lastlight:{id}\"}}}} run tp @s ~ ~ ~"
            for y in range(0, 252, 4):
                op.run(f"execute positioned {x + dx} {y} {z + dz} {test}", 0.0)
            op.pump(1.6)
            ok = any(b"lastlight:found/" + id.encode() in d or b"Discovered" in d for _, d in op.seen)
            if ok:
                break
        spots[id] = [round(v) for v in op.pos[:3]] if op.pos else None
        expect(ok, f"{name} at {spots[id]}, {round((x - 1500) ** 2 + z ** 2) ** .5:.0f} blocks away (looked for {secs} s)")
    json.dump(spots, open(f"{op.out}/../spots_{which.replace('/', '_').replace(',', '_')[:20]}.json", "w"))
    op.run("gamemode creative @s", 0.2)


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
    for sec in range(16):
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
                        out.append((cx * 16 + (i & 15), sec * 16 + (i >> 8), cz * 16 + (i >> 4 & 15)))
            j += 8 * words
    return out


def halls(op, only=""):
    """The bosses where they belong: every seal in the world as it was made wakes its own."""
    state, chunk = 26016, 47  # minecraft:lodestone, and the packet that brings a chunk
    for id, name, group, size, boss in (p for p in PLACES if p[4] and (not only or p[0] in only.split(","))):
        op.run("gamemode spectator @s", 0.1)
        op.run(END + "run tp @s 1500 150 0", 0.5)
        at, _ = locate(op, id)
        if not at:
            expect(False, f"{name}: none near")
            continue
        x, z = at
        op.run(END + f"run tp @s {x + 3000} 300 {z}", 1.0)
        op.seen.clear()
        op.run(END + f"run tp @s {x + 8} 120 {z + 8}", 6.0)
        found = []
        for pid, d in op.seen:
            if len(d) > 4000 and pid == chunk:
                found += chunk_blocks(d, state)
        found = [f for f in found if abs(f[0] - x) < 90 and abs(f[2] - z) < 90]
        if not expect(len(found) == 1, f"{name} has one seal: {found}"):
            continue
        at = found[0]
        op.run("lastlight clear", 0.1)
        op.run(END + f"run tp @s {at[0] + 2.5} {at[1]} {at[2] + .5}", 1.0)
        op.run("gamemode survival @s", 0.1)
        tough(op)
        hold(op, "minecraft:air")
        op.run("attribute @s minecraft:gravity base set 0", 0.1)
        op.seen.clear()
        op.use_on(*at)
        op.pump(3.9)
        who = f"@e[type=lastlight:{boss},limit=1]"
        pos = place_of(op, who)
        near = len(pos) == 3 and abs(pos[0] - at[0]) < 8 and abs(pos[2] - at[2]) < 8 and abs(pos[1] - at[1]) < 4
        expect(near, f"and {boss} steps out beside it: seal {at}, boss {[round(p, 1) for p in pos]}")
        op.pump(12)
        pos = place_of(op, who)
        expect(len(pos) == 3 and not raw(op, "inactive here") and op.health < 1000, f"and fights ({1000 - op.health:.0f} hurt, now at {[round(p, 1) for p in pos]})")
        op.run("lastlight clear", 0.2)
        tough(op, False)
    op.run("attribute @s minecraft:gravity base set 0.08", 0.1)
    op.run("gamemode creative @s", 0.1)


def walls(op):
    """A wall hides a boss: its bar goes, and comes back when it can be seen."""
    arena(op)
    op.run("lastlight boss nameless", 1.0)
    who = "@e[type=lastlight:nameless,limit=1]"
    op.run(f"data merge entity {who} {{NoAI:1b}}", 0.1)

    def bar(secs, *lines):
        """Whether a bar comes (0) or goes (1) in this time, from these commands on."""
        op.seen.clear()
        for line in lines:
            op.run(line, 0.1)
        op.pump(secs)
        return [b[0] for b in bars(op) if b[0] in (0, 1)]

    wall = f"fill {X - 12} {Y} {Z + 5} {X + 12} {Y + 10} {Z + 5} minecraft:"
    expect(health_of(op, "lastlight:nameless") and "CustomNameVisible" not in data(op, who), "its name is not on show through walls")
    op.run(wall + "stone", 0.1)
    op.run(f"tp {who} {X + .5} {Y} {Z + 10.5}", 0.1)
    expect(bar(12.5) == [1], "behind a wall its bar goes, and stays away")
    back = bar(1.5, wall + "glass")
    expect(back == [0], f"through glass it is seen ({back})")
    op.run(wall + "air", 0.1)


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("LightOp", out)
    op.out = out
    # What came in since a test last cleared it: `run` forgets packets and chat each time.
    op.seen, op.said, take = [], [], op.on_packet

    def on_packet(pid, d):
        n = len(op.chat)
        take(pid, d)
        op.seen.append((pid, d))
        op.said += op.chat[n:]

    op.on_packet = on_packet
    for line in ("gamerule spawn_mobs false", "gamerule keep_inventory true", "gamerule natural_health_regeneration false", "difficulty normal", "time set midnight", "gamerule advance_time false", "gamemode creative @s", "clear @s"):
        op.run(line, 0.15)
    if op.health <= 0:
        op.send(12, b"\x00")
        op.pump(1.0)
    parts = {"seals": seals, "bosses": bosses, "walls": walls, "champions": champions, "attacks": attacks, "creatures": creatures, "elites": elites, "land": land, "gear": gear, "void": void, "loot": loot,
             "spread": spread, "places": places, "halls": halls}
    names = sys.argv[5:] or list(parts)
    op.run(f"execute in minecraft:overworld run tp @s {X + .5} {Y} {Z + .5}", 3)
    op.run(f"fill {X - 24} {Y - 1} {Z - 24} {X + 24} {Y - 1} {Z + 24} minecraft:polished_blackstone", 0.3)
    for name in names:
        what, _, more = name.partition(":")
        parts[what](op, more) if more else parts[what](op)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
