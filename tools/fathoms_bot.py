#!/usr/bin/env python3
"""End-to-end test of the Fathoms plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with fathoms.wasm in plugins/, a fresh normal world,
allow_flight = true, and ops.json naming MarkOp at level 4 (tools/landmarks_bot.py ops):

    FLINT_LANG=<vanilla dir>/lang_en.json \\
    python3 tools/fathoms_bot.py <flint tools folder> <host> <port> <outdir> [part ...]

Parts: bells, gear, power, kraken, empress, foreman, life, trade, places, homes. All of them when
none is named, bells first: a beaten boss sleeps for days. `places:2/3` is the second third of the places: it goes to one of each in the world
as it was made, and finds it. `homes` rings the bells that hang there.
"""

import json
import os
import re
import sys
import time

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import boss as boss_bars, join  # noqa: E402

RESULTS = []
X, Y, Z = 8, 180, 8  # the tank in the air: its floor's top is Y
SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../plugins/fathoms/src")
PLACES = re.findall(r'Place \{ id: "(\w+)", name: "([^"]+)", about: ".*?", size: (\w+), weight: \d+, boss: (?:Some\("(\w+)"\)|None)', open(f"{SRC}/list.rs").read())
CREATURES = re.findall(r'\bid: "(\w+)"', open(f"{SRC}/creatures.rs").read())


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def data(op, who, path=""):
    return " ".join(op.run(f"data get entity {who} {path}".strip(), 0.25))


def number(text):
    m = re.search(r"data: ([-\d.]+)[fd]?", text)
    return float(m.group(1)) if m else None


def raw(op, words):
    """Whether any packet since the last clear carries these words."""
    return any(words.encode() in d for _, d in op.seen)


def one(mob):
    return f"@e[type={mob if ':' in mob else 'minecraft:' + mob},limit=1,sort=nearest]"


def health(op, mob):
    return number(data(op, one(mob), "Health"))


def where(op, who):
    return [float(p) for p in re.findall(r"-?[\d.]+(?=d)", data(op, who, "Pos"))]


def there(op, mob):
    return any("passed" in x for x in op.run(f"execute if entity @e[type={mob}]", 0.2))


def hold(op, item):
    op.run(f"item replace entity @s weapon.mainhand with {item}", 0.25)


def effects(op, who="@s"):
    return data(op, who, "active_effects")


def tank(op, dx=0.0, dy=4.0, dz=0.0):
    """Back into the tank, healthy, everything else gone."""
    op.run("fathoms clear", 0.1)
    for _ in range(2):
        op.run("kill @e[type=!player]", 0.15)
    op.run("effect clear @s", 0.05)
    p = where(op, "@s")
    op.run(f"tp @s {X + .5} {Y + dy} {Z + .5} 0 0", 0.3 if len(p) == 3 and abs(p[0] - X) + abs(p[2] - Z) < 100 else 3)
    op.run(f"fill {X - 22} {Y} {Z - 22} {X + 22} {Y + 13} {Z + 22} minecraft:water", 0.2)
    op.run(f"tp @s {X + .5 + dx} {Y + dy} {Z + .5 + dz} 0 0", 0.3)
    op.seen.clear()


def build(op):
    op.run(f"execute in minecraft:overworld run tp @s {X} {Y + 30} {Z}", 3)
    op.run(f"fill {X - 24} {Y - 2} {Z - 24} {X + 24} {Y - 1} {Z + 24} minecraft:sandstone", 0.2)
    for a, b, c, d in ((-23, -23, 23, -23), (-23, 23, 23, 23), (-23, -22, -23, 22), (23, -22, 23, 22)):
        op.run(f"fill {X + a} {Y} {Z + b} {X + c} {Y + 14} {Z + d} minecraft:glass", 0.1)
    op.run(f"fill {X - 22} {Y} {Z - 22} {X + 22} {Y + 6} {Z + 22} minecraft:water", 0.2)
    op.run(f"fill {X - 22} {Y + 7} {Z - 22} {X + 22} {Y + 13} {Z + 22} minecraft:water", 0.2)


def tough(op, on=True):
    op.run(f"attribute @s minecraft:max_health base set {1000 if on else 20}", 0.1)
    op.run("effect give @s minecraft:instant_health 1 20 true", 0.1)


def wear(op, kind):
    for slot, piece in (("head", "helmet"), ("chest", "suit"), ("legs", "leggings"), ("feet", "flippers")):
        op.run(f"item replace entity @s armor.{slot} with " + (f"fathoms:{kind}_{piece}" if kind else "minecraft:air"), 0.05)


def gear(op):
    tank(op)
    op.run("gamemode survival @s", 0.2)
    op.run("clear @s", 0.1)
    op.pump(1.5)
    expect("water_breathing" not in effects(op), "without gear there is no air")
    op.run("item replace entity @s armor.head with fathoms:diving_helmet", 0.1)
    # Two seconds until the next breath.
    op.pump(4.5)
    e = effects(op)
    expect("water_breathing" in e and "conduit_power" not in e, "the diving helmet lets one breathe")
    wear(op, "diving")
    op.pump(4.5)
    expect("conduit_power" in effects(op), "a whole diving set gives sight and quick digging too")
    # Who dies loses it, and with it what it gave.
    op.run("gamerule keep_inventory false", 0.1)
    op.run("kill @s", 0.5)
    op.send(12, b"\x00")
    op.pump(1.0)
    op.run("gamerule keep_inventory true", 0.1)
    tank(op)
    op.pump(4.5)
    e = effects(op)
    expect("conduit_power" not in e and "water_breathing" not in e, "whoever died with it on comes back without its air")
    # A short tank: config says 180 s, so only its start can be seen here; the rest is in the unit tests.
    wear(op, "")
    op.run("effect clear @s", 0.1)
    op.run(f"setblock {X} {Y + 1} {Z + 2} minecraft:sandstone", 0.1)
    hold(op, "fathoms:air_bell 4")
    op.look_at(X + .5, Y + 2, Z + 2.5)
    op.run(f"tp @s {X + .5} {Y + 2} {Z + .5} 0 20", 0.3)
    op.use_on(X, Y + 1, Z + 2)
    op.pump(3.5)
    placed = any("passed" in q for q in op.run(f"execute if block {X} {Y + 2} {Z + 2} fathoms:air_bell", 0.2))
    expect(placed and "water_breathing" in effects(op), f"an air bell gives air around it (placed: {placed})")
    op.run(f"tp @s {X + 12.5} {Y + 2} {Z + .5}", 0.2)
    op.pump(6)
    expect("water_breathing" not in effects(op), "but not far from it")
    op.run(f"tp @s {X + .5} {Y + 2} {Z + .5}", 0.2)
    op.run(f"setblock {X} {Y + 2} {Z + 2} minecraft:water", 0.2)
    op.pump(6.5)
    expect("water_breathing" not in effects(op), "nor when it is gone, whoever took it")
    # Abyssal: no tank, and jellies do not sting.
    wear(op, "abyssal")
    op.pump(4.5)
    expect("conduit_power" in effects(op), "the abyssal set does all of that")
    op.run("effect give @s minecraft:instant_health 1 5 true", 0.1)
    # The scooter pulls.
    hold(op, "fathoms:sea_scooter")
    op.run(f"tp @s {X + .5} {Y + 5} {Z - 15.5} 0 0", 0.5)
    op.seen.clear()
    op.use_item(0, 0)
    op.pump(1.0)
    expect(sum(pid == 101 or len(d) < 16 and d[:1] == javabot.vi(op.id)[:1] for pid, d in op.seen) > 3, "the sea scooter pulls its rider along")
    op.send(41, javabot.vi(5) + javabot.pos_long(0, 0, 0) + bytes([0]) + javabot.vi(0))
    op.run("clear @s", 0.1)
    # The flippers push who swims ahead, at every beat, and nobody else.
    pushes = lambda: sum(pid == 101 or len(d) < 25 and d.startswith(javabot.vi(op.id)) for pid, d in op.seen)
    wear(op, "diving")
    op.pump(2.5)
    op.seen.clear()
    op.pump(1.0)
    still = pushes()
    op.send(43, bytes([1]))
    op.seen.clear()
    op.pump(1.0)
    ahead = pushes()
    op.send(43, bytes([0]))
    expect(ahead >= still + 8, f"the flippers push who swims ahead ({still} at rest, {ahead} ahead)")
    # Loot and crafting.
    for table in ("flotsam", "amphora", "shrine", "bathysphere", "drowned_village", "whale", "wreck", "station", "station_treasure", "maw", "city", "city_treasure"):
        op.run("clear @s", 0.05)
        for _ in range(16):
            op.run(f"loot give @s loot fathoms:chests/{table}", 0.03)
        inv = data(op, "@s", "Inventory")
        expect("fathoms:" in inv and inv.count("id:") > 4, f"chests/{table} holds the plugin's things among the game's")
    op.run("clear @s", 0.1)
    for r in ("diving_helmet", "sea_scooter", "harpoon", "abyssal_suit", "maw_lash", "chowder", "abyssal_ingot"):
        said = " ".join(op.run(f"recipe give @s fathoms:{r}", 0.2))
        expect("Unlocked" in said or "No new recipes" in said, f"there is a recipe for {r}")

def power(op):
    def target(dz, mob="husk", **more):
        tank(op, dy=1.0)
        op.run("gamemode creative @s", 0.1)
        op.run(f"summon minecraft:{mob} {X + .5} {Y + 1} {Z + .5 + dz} {{NoAI:1b,PersistenceRequired:1b,attributes:[{{id:\"minecraft:max_health\",base:200d}}],Health:200f}}", 0.4)

    for item, dz, secs in (("harpoon_gun", 7, 1.5), ("depth_charge", 6, 2.0), ("volt_spear", 6, .8), ("maw_lash", 6, .8), ("moon_sceptre", 4, .8)):
        target(dz, "drowned" if item == "harpoon_gun" else "husk")
        mob = "drowned" if item == "harpoon_gun" else "husk"
        hold(op, f"fathoms:{item}")
        op.look(0, 0)
        op.use_item(0, 0)
        op.pump(secs)
        after = health(op, mob)
        expect(after is not None and after < 199, f"the {item} hurts what it should ({after} of 200)")
        op.pump(1.0)
    target(4)
    op.run(f"summon minecraft:dolphin {X + 2.5} {Y + 1} {Z + 3.5} {{NoAI:1b}}", 0.2)
    hold(op, "fathoms:volt_spear")
    op.pump(5)
    op.use_item(0, 0)
    op.pump(0.6)
    expect(health(op, "dolphin") == 10 and health(op, "husk") < 200, "dolphins are left alone")
    # In survival the gun needs harpoons, and one that hits pulls.
    target(9, "drowned")
    op.run("clear @s", 0.1)
    hold(op, "fathoms:harpoon_gun")
    op.run("gamemode survival @s", 0.1)
    op.seen.clear()
    op.use_item(0, 0)
    op.pump(0.5)
    expect(raw(op, "no harpoons"), "no harpoons, no shot")
    op.run("give @s fathoms:harpoon 3", 0.1)
    op.pump(1)
    op.use_item(0, 0)
    op.pump(1.0)
    left = re.search(r"harpoon\".*?", data(op, "@s", "Inventory"))
    expect(health(op, "drowned") < 200 and left, "with one it shoots")
    # The blade.
    target(2)
    hold(op, "fathoms:tooth_blade")
    op.run(f"damage {one('husk')} 1 minecraft:player_attack by @s", 0.2)
    first = health(op, "husk")
    op.pump(3)
    expect(health(op, "husk") < first - 2, "whoever the toothblade cuts goes on bleeding")
    # Sonar and bottle.
    tank(op)
    op.run("gamemode creative @s", 0.1)
    op.run(f"summon fathoms:tigershark {X + 6.5} {Y + 5} {Z + 6.5} {{NoAI:1b}}", 0.3)
    hold(op, "fathoms:sonar")
    op.seen.clear()
    op.use_item(0, 0)
    op.pump(4)
    expect(raw(op, "blocks to the") or raw(op, "right here"), "the sonar tells the way to something")
    expect("glowing" in effects(op, one("fathoms:tigershark")), "and shows who hides")
    hold(op, "minecraft:air")
    hold(op, "fathoms:bottle_note 2")
    op.seen.clear()
    op.said.clear()
    op.use_item(0, 0)
    for _ in range(20):
        op.pump(0.5)
        if any("The message tells" in s for s in op.said):
            break
    expect(any("The message tells" in s for s in op.said), f"a message in a bottle tells of a place ({[s for s in op.said if 'tells' in s]})")
    op.run("clear @s", 0.1)


def bells(op):
    tank(op)
    op.run("gamemode creative @s", 0.1)
    op.run(f"setblock {X} {Y} {Z + 3} fathoms:pearl_block", 0.1)
    op.run(f"setblock {X} {Y + 1} {Z + 3} minecraft:bell", 0.1)
    hold(op, "minecraft:air")
    op.run(f"tp @s {X + .5} {Y + 1} {Z + .5} 0 0", 0.2)
    op.seen.clear()
    op.use_on(X, Y + 1, Z + 3)
    op.pump(5)
    expect(there(op, "fathoms:empress") and raw(op, "Air-breather"), "a rung bell calls its boss, which says its line")
    op.seen.clear()
    op.use_on(X, Y + 1, Z + 3)
    op.pump(0.5)
    expect(raw(op, "already active here"), "one at a time")
    op.run("gamemode spectator @s", 0.1)
    op.pump(23)
    expect(not there(op, "fathoms:empress"), "a boss nobody fights goes back to sleep")
    op.run("difficulty peaceful", 0.4)
    op.run("gamemode creative @s", 0.1)
    op.run(f"tp @s {X + .5} {Y + 1} {Z + .5} 0 0", 0.2)
    op.seen.clear()
    op.use_on(X, Y + 1, Z + 3)
    op.pump(0.5)
    expect(raw(op, "Bosses cannot be summoned on Peaceful difficulty."), "nothing answers on peaceful")
    op.run("difficulty normal", 0.2)
    # So quick with the hands that one blow is enough.
    for what, much in (("block_break_speed", 1024), ("submerged_mining_speed", 20)):
        op.run(f"attribute @s minecraft:{what} base set {much}", 0.05)
    op.run("gamemode survival @s", 0.1)
    hold(op, "minecraft:diamond_pickaxe")
    for y, what in ((Y + 1, "a boss's bell"), (Y, "the block it hangs over")):
        op.seen.clear()
        op.dig(X, y, Z + 3)
        op.pump(0.5)
        expect(raw(op, "does not move"), f"nobody digs up {what}")
    op.run(f"setblock {X} {Y + 1} {Z + 3} minecraft:air", 0.3)
    op.seen.clear()
    op.dig(X, Y, Z + 3)
    op.pump(0.5)
    gone = any("passed" in q for q in op.run(f"execute unless block {X} {Y} {Z + 3} fathoms:pearl_block", 0.2))
    expect(gone and not raw(op, "does not move"), "without its bell the block is like any other")
    for what in ("block_break_speed", "submerged_mining_speed"):
        op.run(f"attribute @s minecraft:{what} base reset", 0.05)
    op.run("gamemode creative @s", 0.1)


def fight(op, id, secs, want, step, champion=False):
    """Stand it out for a while: what it says, how much it hurts. Gives what was heard."""
    op.run("gamemode survival @s", 0.1)
    tough(op)
    op.run("effect give @s minecraft:water_breathing infinite 0 true", 0.05)
    op.run("effect give @s minecraft:resistance infinite 0 true", 0.05)
    op.seen.clear()
    before, heard, end = op.health, set(), time.time() + secs
    k = 0
    while time.time() < end and not (heard == want and time.time() > end - secs * .6):
        x, y, z = step(k)
        op.run(f"tp @s {X + x + .5} {Y + y} {Z + z + .5}", 0.9)
        heard |= {w for w in want if raw(op, w)}
        k += 1
    at = where(op, one("fathoms:" + id))
    home = len(at) == 3 and abs(at[0] - X) < 27 and abs(at[2] - Z) < 27 and at[1] > Y - 3
    expect(op.health < before - (4 if champion else 15) and home and heard == want, f"{id} fights: took {before - op.health:.0f}, showed {sorted(heard)} of {sorted(want)}, is at {[round(a) for a in at]}")


def beaten(op, id, name, prizes, strike):
    op.run(f"advancement revoke @s only fathoms:beaten/{id}", 0.1)
    op.run("clear @s", 0.1)
    op.said.clear()
    for _ in range(70):
        if not there(op, "fathoms:" + id):
            break
        strike()
        op.run(f"damage {one('fathoms:' + id)} 100 minecraft:player_attack by @s", 0.5)
    op.pump(0.5)
    got = data(op, "@s", "Inventory")
    expect(not there(op, "fathoms:" + id) and all(p in got for p in prizes), f"{name} falls and leaves {prizes} ({re.findall('fathoms:[a-z_]+', got)[:9]})")
    again = " ".join(op.run(f"advancement grant @s only fathoms:beaten/{id}", 0.2))
    expect("Couldn't" in again, "the advancement was earned")
    tough(op, False)


def kraken(op):
    tank(op, dy=6)
    op.run("gamemode creative @s", 0.1)
    op.run("fathoms boss kraken", 2.5)
    who = one("fathoms:kraken")
    op.pump(3)
    arms = lambda: len(re.findall(r"passed", " ".join(op.run("execute as @e[type=fathoms:tentacle] run execute if entity @s", 0.3))))  # noqa: E731
    n = arms()
    full = health(op, "fathoms:kraken")
    expect(full == 440 and n >= 4, f"the Kraken comes with its arms ({full} health, {n} arms)")
    op.run(f"damage {who} 40 minecraft:player_attack by @s", 0.3)
    shut = health(op, "fathoms:kraken")
    expect(shut is not None and full - shut < 8, f"while they live nothing much hurts it ({full} to {shut})")
    fight(op, "kraken", 55, {"An arm has you", "draws the water"}, lambda k: ((0, 5, 0) if k % 6 < 3 else (6, 4, 5)))
    op.run("effect give @s minecraft:instant_health 1 20 true", 0.1)
    for _ in range(40):
        if not there(op, "fathoms:tentacle"):
            break
        op.run(f"damage {one('fathoms:tentacle')} 100 minecraft:player_attack by @s", 0.55)
    expect(raw(op, "Strike the head"), "the last arm opens the head")
    was = health(op, "fathoms:kraken")
    op.run(f"damage {who} 40 minecraft:player_attack by @s", 0.3)
    now = health(op, "fathoms:kraken")
    expect(was - now > 40, f"then every blow counts ({was} to {now})")
    beaten(op, "kraken", "The Kraken", ["kraken_eye", "maw_lash", "abyssal_ingot"], lambda: [op.run(f"damage {one('fathoms:tentacle')} 100 minecraft:player_attack by @s", 0.55) for _ in range(6) if there(op, "fathoms:tentacle")])


def empress(op):
    tank(op, dy=5)
    op.run("gamemode creative @s", 0.1)
    op.run("fathoms boss empress", 2.0)
    full = health(op, "fathoms:empress")
    op.pk = list(op.seen)
    expect(full == 380 and any("Pearl Empress" in str(b) for b in boss_bars(op)), f"the Pearl Empress is there with {full} health and a bar")
    op.run(f"data merge entity {one('fathoms:empress')} {{Health:300f}}", 0.1)
    fight(op, "empress", 60, {"tide shines", "shell closes", "shell opens"}, lambda k: ((0, 5, 0) if k % 6 < 3 else (-7, 4, 6)))
    beaten(op, "empress", "The Pearl Empress", ["empress_crown", "moon_sceptre"], lambda: None)


def foreman(op):
    tank(op, dy=1)
    op.run("gamemode survival @s", 0.1)
    tough(op)
    op.run(f"fill {X - 22} {Y} {Z - 22} {X + 22} {Y + 13} {Z + 22} minecraft:air", 0.2)
    op.run(f"tp @s {X + .5} {Y} {Z + .5} 0 0", 0.2)
    # As the station holds him: nobody called him.
    op.run(f"summon fathoms:foreman {X + .5} {Y} {Z + 7.5}", 6)
    hp = health(op, "fathoms:foreman")
    op.pk = list(op.seen)
    bars = [str(b) for b in boss_bars(op)]
    expect(hp == 150 and any("Foreman" in b for b in bars), f"the Foreman notices a visitor ({hp} health, bars {bars})")
    fight(op, "foreman", 20, set(), lambda k: ((0, 0, 0) if k % 4 < 2 else (0, 0, -4)), True)
    op.run("gamemode creative @s", 0.1)
    beaten(op, "foreman", "The Foreman", ["raw_abyssal"], lambda: None)


def life(op):
    """In a real sea: it fills by itself, and each animal does what it does."""
    op.run("gamerule spawn_mobs true", 0.1)
    op.run("gamemode creative @s", 0.1)
    # The plugin asks for the rule every half minute.
    op.pump(31)
    said = " ".join(op.run("execute positioned 0 60 0 run locate biome #minecraft:is_deep_ocean", 2))
    x, z = map(int, re.search(r"at \[(-?\d+), [-~\d]+, (-?\d+)\]", said).groups())
    op.run(f"tp @s {x} 45 {z}", 4)
    op.pump(25)
    found = {m: len(re.findall("passed", " ".join(op.run(f"execute as @e[type=fathoms:{m}] run execute if entity @s", 0.15)))) for m in CREATURES}
    expect(3 <= sum(found.values()) <= 40 and sum(n > 0 for n in found.values()) >= 2, f"the sea around a diver fills: {({m: n for m, n in found.items() if n})}")
    op.run("gamerule spawn_mobs false", 0.1)
    # A shark minds its own business until there is blood in the water.
    tank(op, dy=5)
    op.run("gamemode survival @s", 0.1)
    tough(op)
    op.run("effect give @s minecraft:water_breathing infinite 0 true", 0.05)
    for mob, secs, least in (("volteel", 12, 3), ("anglerfish", 12, 3), ("moonjelly", 5, 1)):
        op.run("kill @e[type=!player]", 0.2)
        op.run("effect give @s minecraft:instant_health 1 20 true", 0.1)
        op.run(f"summon fathoms:{mob} {X + .5} {Y + 5} {Z + (1.0 if mob == 'moonjelly' else 4.5)} {{{'NoAI:1b' if mob == 'moonjelly' else ''}}}", 0.1)
        before = op.health
        for _ in range(secs):
            op.run(f"tp @s {X + .5} {Y + 5} {Z + .5}", 0.9)
        expect(op.health <= before - least, f"the {mob} hurts whoever comes near ({before - op.health:.1f})")
    tough(op, False)
    op.run("kill @e[type=!player]", 0.2)
    op.run("gamemode creative @s", 0.1)
    # A whale's thanks.
    tank(op, dy=4)
    op.run(f"summon fathoms:bluewhale {X + .5} {Y + 4} {Z + 5.5} {{NoAI:1b}}", 0.5)
    op.shown = list(op.seen)
    hold(op, "fathoms:jelly 3")
    op.seen.clear()
    op.run(f"tp {one('fathoms:bluewhale')} {X + .5} {Y + 4} {Z + 4.5}", 0.3)
    for i in {javabot.rvi(d, 0)[0] for pid, d in op.shown if pid == 1}:
        op.send(26, javabot.vi(i) + javabot.vi(0) + b"\0" + b"\0")
        op.pump(0.2)
    expect(raw(op, "The whale sings for you") and "ambergris" in data(op, "@s", "Inventory"), "a whale thanks for jelly with ambergris")
    # A creature that somebody breeds or tames keeps; all have an egg.
    for m in CREATURES:
        op.run(f"summon fathoms:{m} {X + 8.5} {Y + 6} {Z + 8.5} {{NoAI:1b}}", 0.05)
    op.pump(0.5)
    ok = [m for m in CREATURES if there(op, "fathoms:" + m)]
    expect(len(ok) == len(CREATURES), f"every creature can be there ({set(CREATURES) - set(ok)})")
    op.run("kill @e[type=!player]", 0.2)


def trade(op):
    tank(op)
    op.run("gamemode creative @s", 0.1)
    op.run(f"fill {X - 22} {Y} {Z - 22} {X + 22} {Y + 13} {Z + 22} minecraft:air", 0.2)
    op.run(f"tp @s {X + .5} {Y} {Z + .5} 0 0", 0.2)
    op.seen.clear()
    op.run(f"summon fathoms:pearlmonger {X + .5} {Y} {Z + 2.5} {{NoAI:1b}}", 0.6)
    ids = [javabot.rvi(d, 0)[0] for pid, d in op.seen if pid == 1]
    op.seen.clear()
    for i in ids:
        op.send(26, javabot.vi(i) + javabot.vi(0) + b"\0" + b"\0")
        op.pump(0.4)
    expect(raw(op, "Sea Market") and raw(op, "pearl"), "the Pearlmonger shows what there is")
    op.close()
    op.run(f"damage {one('fathoms:pearlmonger')} 100 minecraft:player_attack by @s", 0.3)
    expect(there(op, "fathoms:pearlmonger"), "and nobody can hurt them")


def places(op, which=""):
    ids = list(PLACES)
    if "/" in which:
        k, n = map(int, which.split("/"))
        ids = ids[k - 1::n]
    elif which:
        ids = [p for p in PLACES if p[0] in which.split(",")]
    op.run("gamemode spectator @s", 0.2)
    for id, name, size, boss in ids:
        op.run("execute in minecraft:overworld run tp @s 0 150 0", 0.1)
        op.said.clear()
        t = time.time()
        op.run(f"fathoms locate {id}", 0.05)
        m = None
        while not m and time.time() < t + 30:
            op.pump(0.05)
            m = re.search(r"at \[(-?\d+), [-~\d]+, (-?\d+)\]", " ".join(op.said + op.chat))
        if not m:
            expect(False, f"{name}: none near")
            continue
        x, z = map(int, m.groups())
        op.run(f"advancement revoke @s only fathoms:found/{id}", 0.05)
        op.run(f"tp @s {x + 8} 180 {z + 8}", 2.5)
        op.seen.clear()
        ok = False
        for dx, dz in ((8, 8), (1, 1), (-5, -5), (8, -5), (-5, 8)):
            test = f"if predicate {{type:\"minecraft:location_check\",predicate:{{structures:\"fathoms:{id}\"}}}} run tp @s ~ ~ ~"
            for y in range(-20, 80, 3):
                op.run(f"execute positioned {x + dx} {y} {z + dz} {test}", 0.0)
            op.pump(1.6)
            ok = raw(op, f"fathoms:found/{id}") or raw(op, "Discovered")
            if ok:
                break
        expect(ok, f"{name} at {[round(v) for v in op.pos[:3]] if op.pos else None}")
    op.run("gamemode creative @s", 0.2)


def find_bell(op, x, z):
    """The only bell around: turn it on and off in ever smaller boxes, and see where that does something."""
    rung = [False]

    def has(box):
        state = "minecraft:bell[attachment=floor,facing=north,powered={}]"
        was, new = str(rung[0]).lower(), str(not rung[0]).lower()
        said = op.run(f"fill {' '.join(map(str, box))} {state.format(new)} replace minecraft:bell[powered={was}]", 0.12)
        if any("Successfully filled" in t for t in said):
            rung[0] = not rung[0]
            return True
        return False

    boxes = [[x + a, y, z + c, x + a + 31, y + 27, z + c + 31] for a in (-32, 0, 32, -64) for c in (-32, 0, 32, -64) for y in (4, -24, 32)]
    box = next((b for b in boxes if has(b)), None)
    while box and box[:3] != box[3:]:
        k = max(range(3), key=lambda i: box[i + 3] - box[i])
        half = list(box)
        half[k + 3] = (box[k] + box[k + 3]) // 2
        if has(half):
            box = half
        else:
            box[k] = half[k + 3] + 1
    return box and box[:3]


def homes(op):
    """The bells where they hang: each calls its own boss, and an ordinary player can ring it."""
    for id, name, size, boss in (p for p in PLACES if p[3]):
        op.run("gamemode spectator @s", 0.1)
        op.said.clear()
        op.run(f"fathoms locate {id}", 1.5)
        m = re.search(r"at \[(-?\d+), [-~\d]+, (-?\d+)\]", " ".join(op.said + op.chat))
        x, z = map(int, m.groups())
        op.run(f"tp @s {x} 60 {z}", 6)
        at = find_bell(op, x, z)
        if not expect(at, f"{name} has its bell at {at}"):
            continue
        op.run(f"tp @s {at[0] + 1.5} {at[1]} {at[2] + .5}", 1)
        op.run("gamemode survival @s", 0.1)
        tough(op)
        op.run("effect give @s minecraft:water_breathing infinite 0 true", 0.05)
        hold(op, "minecraft:air")
        op.seen.clear()
        op.use_on(*at)
        op.pump(5)
        b = where(op, one("fathoms:" + boss))
        expect(len(b) == 3, f"and {boss} comes: bell {at}, boss {[round(q) for q in b]}")
        said = " ".join(op.run("fathoms clear", 0.2))
        expect("1 boss" in said, "one, and it can be sent away")
        tough(op, False)
        op.run("effect clear @s", 0.1)
    op.run("gamemode creative @s", 0.1)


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
    parts = dict(bells=bells, gear=gear, power=power, kraken=kraken, empress=empress, foreman=foreman, life=life, trade=trade, places=places, homes=homes)
    names = sys.argv[5:] or list(parts)
    if any(not n.startswith(("places", "homes")) for n in names):
        build(op)
    for name in names:
        what, _, more = name.partition(":")
        parts[what](op, more) if more else parts[what](op)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
