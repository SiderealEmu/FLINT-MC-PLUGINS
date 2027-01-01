#!/usr/bin/env python3
"""End-to-end test of the Emberdeep plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with emberdeep.wasm in plugins/, a fresh world, and ops.json
naming EmberOp at level 4:

    python3 tools/emberdeep_bot.py ops > <server>/ops.json
    python3 tools/emberdeep_bot.py <flint tools folder> <host> <port> <outdir> [part ...]

Parts: elites, altars, bosses, walls, gear, loot, land, refuge, shrine, caravan. All of them when none is named.
"""

import json
import re
import struct
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:EmberOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "EmberOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import boss as boss_bars, join  # noqa: E402

RESULTS = []
X, Y, Z = 8, 60, 8  # the arena in the Nether
NORTH = 2  # the side of an altar that the player before it sees (the anti-cheat knows it cannot see the top)
ELITES = {
    "prism_piglin": "piglin", "ash_stalker": "wither_skeleton", "fen_stinger": "bogged", "dune_reaver": "husk", "charwood_burner": "wither_skeleton",
    "silkweaver": "cave_spider", "rift_spawn": "magma_cube", "rimebound": "stray", "gilded_champion": "piglin", "spire_watcher": "enderman",
}
BOSSES = {
    "cinder_king": ("wither_skeleton", "ember_sigil", "cinder_heart", "Cinder King"),
    "pale_abbot": ("evoker", "pale_sigil", "pale_heart", "Pale Abbot"),
    "slagbeast": ("ravager", "forge_sigil", "molten_heart", "Slagbeast"),
}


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
    op.run("emberdeep clear", 0.15)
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


def altar(op, name):
    """An altar before the player. Gives the place of its lodestone."""
    r = " ".join(op.run(f"emberdeep altar {name}", 0.3))
    m = re.search(r" at (-?\d+),? (-?\d+),? (-?\d+)", r)
    return tuple(map(int, m.groups())) if m else print(r)


def call(op, name):
    at = altar(op, name)
    hold(op, f"emberdeep:{BOSSES[name][1]}")
    op.use_on(*at, NORTH)
    op.pump(3.8)
    return at


def bars(op):
    """The boss bar packets since the last clear."""
    op.pk = list(op.seen)
    return boss_bars(op)


def raw(op, words):
    """Whether any packet since the last clear carries these words."""
    return any(words.encode() in d for _, d in op.seen)


def health_of(op, mob):
    return number(data(op, f"@e[type={mob},limit=1,sort=nearest]", "Health"))


def let_go(op):
    op.send(41, javabot.vi(6) + javabot.pos_long(0, 0, 0) + b"\x00" + javabot.vi(0))


def elites(op):
    for name, mob in ELITES.items():
        arena(op)
        r = " ".join(op.run(f"emberdeep elite {name}", 0.3))
        d = data(op, f"@e[type={mob},limit=1,sort=nearest]")
        title = name.replace("_", " ").title()
        hp = re.search(r"Health: ([\d.]+)f", d)
        expect(title in r and title in d and hp and float(hp.group(1)) >= 30, f"{title} comes with its name and health {hp and hp.group(1)}")
    arena(op)
    op.run("emberdeep elite ash_stalker", 0.3)
    op.run("damage @e[type=wither_skeleton,limit=1] 500 minecraft:player_attack by @s", 0.6)
    op.run("tp @e[type=item] @s", 0.8)
    expect("ember_shard" in data(op, "@s", "Inventory"), "a beaten elite leaves shards")
    op.run("clear @s", 0.1)
    arena(op)
    op.run("gamemode survival @s", 0.2)
    op.run("emberdeep elite ash_stalker", 0.2)
    op.run("damage @s 2 minecraft:mob_attack by @e[type=wither_skeleton,limit=1]", 0.4)
    expect("minecraft:blindness" in data(op, "@s", "active_effects"), "the ash stalker's blows blind")
    op.run("gamemode creative @s", 0.2)


def altars(op):
    arena(op)
    at = altar(op, "pale_abbot")
    hold(op, "emberdeep:ember_sigil")
    op.seen.clear()
    op.use_on(*at, NORTH)
    op.pump(0.5)
    expect(raw(op, "does not know this sigil"), "an altar refuses another boss's sigil")
    op.run("gamemode survival @s", 0.2)
    hold(op, "emberdeep:pale_sigil")
    op.seen.clear()
    op.use_on(*at, NORTH)
    op.pump(0.6)
    expect("pale_sigil" not in data(op, "@s", "Inventory"), "the altar takes the sigil")
    op.pump(3.2)
    expect(health_of(op, "evoker") and (raw(op, "The ice is listening") or raw(op, "Pale Abbot")), "the boss comes and says its line")
    op.run("gamemode spectator @s", 0.1)
    op.pump(24)
    here = op.run("execute if entity @e[type=evoker]", 0.3)
    left = " ".join(op.run("data get entity @e[type=item,limit=1,sort=nearest] Item", 0.3))
    expect(not any("passed" in x for x in here) and "pale_sigil" in left, "a boss nobody fights goes back to sleep and leaves the sigil")
    op.run("gamemode creative @s", 0.2)
    arena(op)
    at = call(op, "pale_abbot")
    here = health_of(op, "evoker")
    op.run("difficulty peaceful", 1.0)
    gone = health_of(op, "evoker")
    op.run("difficulty normal", 0.3)
    hold(op, "emberdeep:pale_sigil")
    op.use_on(*at, NORTH)
    op.pump(3.8)
    expect(here and not gone and health_of(op, "evoker"), "an altar works again after its boss vanished on peaceful")


def bosses(op):
    for name, (mob, _, heart, title) in BOSSES.items():
        arena(op)
        op.seen.clear()
        call(op, name)
        who = f"@e[type={mob},limit=1,name=!nobody]"
        full = health_of(op, mob)
        titles = [b[1] for b in bars(op) if b[0] in (0, 3)]
        expect(full and full >= 250 and any(title in t for t in titles), f"{title} stands there with {full} health and a boss bar")
        op.run(f"damage {who} 30 minecraft:lava", 0.3)
        lava = health_of(op, mob)
        op.run(f"damage {who} 20 minecraft:player_attack by @s", 0.3)
        blow = health_of(op, mob)
        expect(lava == full and blow is not None and blow < full, f"lava does nothing to it, a blow does ({full}, {lava}, {blow})")
        # A fight: the player is tough and stands about; everything it knows happens.
        op.run("attribute @s minecraft:max_health base set 1000", 0.1)
        op.run("effect give @s minecraft:instant_health 1 20 true", 0.1)
        op.run("gamemode survival @s", 0.1)
        if name == "slagbeast":
            op.run(f"data merge entity {who} {{Health:250f}}", 0.1)
        op.pump(0.5)
        before, shell = op.health, False
        op.seen.clear()
        for _ in range(16):
            op.pump(1.0)
            shell = shell or raw(op, "shell closed")
            if shell and name == "slagbeast":
                break
        print(name, "took", before - op.health, "from a player who stood about")
        expect(op.health < before - 5, f"{title} hurts who stands about")
        if name == "slagbeast":
            a = health_of(op, mob)
            op.run(f"damage {who} 40 minecraft:player_attack by @s", 0.2)
            b = health_of(op, mob)
            expect(shell and a - b < 10, f"blows slide off its glowing shell ({a}, {b})")
            op.pump(6.5)
            expect(raw(op, "shell cracked"), "then the shell cracks")
        op.run("gamemode creative @s", 0.1)
        op.run("clear @s", 0.1)
        op.said.clear()
        for _ in range(40):
            if not any("passed" in x for x in op.run(f"execute if entity @e[type={mob},name=\"The {title}\"]", 0.1)) and any("beat" in c for c in op.said):
                break
            op.run(f"damage {who} 100 minecraft:player_attack by @s", 0.5)
        got = data(op, "@s", "Inventory")
        expect(heart in got and "minecraft:diamond" in got, f"{title} falls, and who fought it gets its heart")
        expect(any(f"beat The {title}" in re.sub("§.", "", c) for c in op.said), "everyone hears of it")
        expect(been(op, f"beat/{name}"), "the server knows who beat it, for other plugins to ask")
        op.seen.clear()
        op.pump(0.5)
        expect(not bars(op), "the boss bar is gone")
        op.run("clear @s", 0.1)
        op.run("attribute @s minecraft:max_health base set 20", 0.1)
    op.seen.clear()
    op.run("emberdeep journal", 0.6)
    expect(raw(op, "Defeated: 1") and raw(op, "Biomes discovered"), "the journal counts them")


def gear(op):
    def target(dz=4, mob="husk"):
        """A husk that stands still before the player."""
        arena(op)
        op.run(f"summon minecraft:{mob} {X + .5} {Y} {Z + .5 + dz} {{NoAI:1b,PersistenceRequired:1b,attributes:[{{id:\"minecraft:max_health\",base:200d}}],Health:200f}}", 0.25)

    for item, dz in (("kingsbrand", 5), ("ash_reaper", 2), ("abbots_crook", 4), ("foundry_maul", 3)):
        target(dz)
        hold(op, f"emberdeep:{item}")
        op.look(0, 0)
        op.use_item(0, 0)
        op.pump(1.3)
        after = health_of(op, "husk")
        expect(after is not None and after < 197, f"the {item} hurts what it should ({after} of 200)")
        op.run("data merge entity @e[type=husk,limit=1] {Health:200f}", 0.1)
        op.use_item(0, 0)
        op.pump(0.3)
        again = health_of(op, "husk")
        expect(again > 190, f"and then it rests ({again})")
    # A villager beside is left alone.
    target(3)
    op.run(f"summon minecraft:villager {X + 2.5} {Y} {Z + 2.5} {{NoAI:1b}}", 0.2)
    hold(op, "emberdeep:foundry_maul")
    op.pump(8)
    op.use_item(0, 0)
    op.pump(0.6)
    expect(health_of(op, "villager") == 20 and health_of(op, "husk") < 200, "villagers are left alone")
    # The censer and the bow are held in use.
    target(8)
    hold(op, "emberdeep:soul_censer")
    op.look(0, 0)
    op.use_item(0, 0)
    op.pump(2.2)
    let_go(op)
    op.pump(0.4)
    after = health_of(op, "husk")
    expect(after < 190, f"souls fly from the censer ({after} of 200)")
    target(8)
    op.run("gamemode survival @s", 0.1)
    op.run("clear @s", 0.1)
    hold(op, "emberdeep:ember_bow")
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
    fire = data(op, "@e[type=husk,limit=1]", "Fire")
    expect(none == 200 and after < 194 and "count: 4" in data(op, "@s", "Inventory"), f"the ember bow needs an arrow, and it bursts ({none}, {after}, {fire})")
    # The pick.
    arena(op)
    op.run("clear @s", 0.1)
    hold(op, "emberdeep:smelters_pick")
    bx, by, bz = X, Y, Z + 2
    op.run(f"setblock {bx} {by} {bz} minecraft:iron_ore", 0.2)
    op.look_at(bx + .5, by + .5, bz + .5)
    javabot_dig(op, bx, by, bz)
    op.run("tp @e[type=item] @s", 0.8)
    inv = data(op, "@s", "Inventory")
    expect("minecraft:iron_ingot" in inv and "raw_iron" not in inv, f"the smelter's pick digs ingots ({re.findall('minecraft:[a-z_]*i[a-z_]*', inv)})")
    # Armour.
    for set_, effect in (("cinder", "fire_resistance"), ("rime", "speed")):
        op.run("effect clear @s", 0.1)
        for slot, piece in (("head", "helmet"), ("chest", "chestplate"), ("legs", "leggings"), ("feet", "boots")):
            op.run(f"item replace entity @s armor.{slot} with emberdeep:{set_}_{piece}", 0.1)
        op.pump(2.4)
        expect(f"minecraft:{effect}" in data(op, "@s", "active_effects"), f"a whole {set_} set gives {effect}")
        op.run("item replace entity @s armor.feet with air", 0.1)
        op.pump(2.4)
        op.run("effect clear @s", 0.1)
        op.pump(2.4)
        expect(f"minecraft:{effect}" not in data(op, "@s", "active_effects"), "and without the boots not")
        op.run(f"item replace entity @s armor.feet with emberdeep:{set_}_boots", 0.1)
        op.pump(2.4)
        expect(f"minecraft:{effect}" in data(op, "@s", "active_effects"), "and with them again")
    # The rime set is still on. Who dies with it keeps its power only if they keep the set.
    for keep in ("true", "false"):
        op.run(f"gamerule keep_inventory {keep}", 0.1)
        op.run("kill @s", 0.5)
        op.send(12, b"\x00")
        op.pump(1.0)
        # What was given before the death's news came may last eleven seconds; it is the next look that counts.
        op.pump(2.4)
        op.run("effect clear @s", 0.1)
        op.pump(2.4)
        has = "minecraft:speed" in data(op, "@s", "active_effects")
        expect(has == (keep == "true"), "whoever dies and keeps the set keeps its power" if keep == "true" else "whoever loses the set by dying loses its power")
    op.run("gamerule keep_inventory true", 0.1)
    op.run(f"execute in minecraft:the_nether run tp @s {X + .5} {Y} {Z + .5}", 2)
    op.run("clear @s", 0.1)
    # Food.
    op.run("effect clear @s", 0.1)
    hold(op, "emberdeep:ember_fruit")
    op.use_item(0, 0)
    op.pump(2.2)
    expect("minecraft:fire_resistance" in data(op, "@s", "active_effects"), "an ember fruit keeps the fire off")
    # Horn and wayfinder.
    target(3)
    op.run("data merge entity @e[type=husk,limit=1] {NoAI:0b}", 0.1)
    hold(op, "emberdeep:gale_horn")
    op.use_item(0, 0)
    op.pump(1.0)
    far = op.run(f"execute positioned {X + .5} {Y} {Z + .5} if entity @e[type=husk,distance=4.5..]", 0.3)
    expect(any("passed" in x for x in far), "the horn blows monsters away")
    arena(op)
    op.run("gamemode creative @s", 0.2)
    hold(op, "emberdeep:wayfinder")
    op.seen.clear()
    op.use_item(0, 0)
    op.pump(1.5)
    expect(raw(op, "Cinder Citadel") and raw(op, "blocks to the"), "the wayfinder points to a citadel")
    op.run("clear @s", 0.1)


def javabot_dig(op, x, y, z):
    op.dig_seq += 1
    op.send(41, javabot.vi(0) + javabot.pos_long(x, y, z) + bytes([1]) + javabot.vi(op.dig_seq))
    op.pump(1.6)
    op.dig_seq += 1
    op.send(41, javabot.vi(3) + javabot.pos_long(x, y, z) + bytes([1]) + javabot.vi(op.dig_seq))
    op.pump(0.5)


def loot(op):
    arena(op)
    for table, item in (("citadel_treasure", "ember_s"), ("reliquary_treasure", "emberdeep:"), ("foundry_treasure", "emberdeep:"), ("observatory", "emberdeep:"), ("tower_top", "emberdeep:")):
        op.run("clear @s", 0.1)
        for _ in range(8):
            op.run(f"loot give @s loot emberdeep:chests/{table}", 0.05)
        inv = data(op, "@s", "Inventory")
        expect(item in inv and inv.count("id:") > 6, f"chests/{table} holds the plugin's things among the game's")
    op.run("clear @s", 0.1)


def land(op):
    """The new land is there: flying over it, the player finds new biomes."""
    op.run("gamemode spectator @s", 0.2)
    found = set()
    names = ("Quartz Steppe", "Ashfall", "Sulfur Fens", "Red Dunes", "Charwood", "Mushroom Vault", "Hanging Gardens", "Magma Rifts", "Soulfrost", "Gilded Hollows", "Weeping Spires")
    for i in range(40):
        op.seen.clear()
        op.run(f"tp @s {(i % 8) * 110 + 60} {50 + i % 3 * 12} {(i // 8) * 110 + 60}", 2.2)
        found |= {n for n in names if raw(op, n)}
        if len(found) >= 6:
            break
    print("found", sorted(found))
    expect(len(found) >= 6, "a short trip through the Nether finds six new biomes, each with its title")
    op.run("gamemode creative @s", 0.2)


def walls(op):
    """A wall hides a boss: its bar goes, and comes back when it can be seen."""
    arena(op)
    op.run("emberdeep boss cinder_king", 4.0)
    who = "@e[type=wither_skeleton,limit=1]"
    op.run(f"data merge entity {who} {{NoAI:1b}}", 0.1)

    def bar(secs, *lines):
        """Whether a bar comes (0) or goes (1) in this time, from these commands on."""
        op.seen.clear()
        for line in lines:
            op.run(line, 0.1)
        op.pump(secs)
        return [b[0] for b in bars(op) if b[0] in (0, 1)]

    wall = f"fill {X - 12} {Y} {Z + 5} {X + 12} {Y + 10} {Z + 5} minecraft:"
    expect(health_of(op, "wither_skeleton") and "CustomNameVisible" not in data(op, who), "its name is not on show through walls")
    op.run(wall + "stone", 0.1)
    op.run(f"tp {who} {X + .5} {Y} {Z + 10.5}", 0.1)
    expect(bar(12.5) == [1], "behind a wall its bar goes, and stays away")
    back = bar(1.5, wall + "glass")
    expect(back == [0], f"through glass it is seen ({back})")
    op.run(wall + "air", 0.1)


def yes(op, test):
    return "passed" in " ".join(op.run(f"execute {test}", 0.12))


def been(op, what):
    return yes(op, f"if entity @s[advancements={{emberdeep:{what}=true}}]")


def go_to(op, name):
    """To a building of a kind, far from the arena, whose tests kill everything. Gives its corner."""
    r = " ".join(op.run(f"execute in minecraft:the_nether positioned 2000 60 2000 run locate structure emberdeep:{name}", 1.0))
    m = re.search(r"\[(-?\d+), [^,]+, (-?\d+)\]", r)
    if not m:
        return print(r)
    x, z = int(m[1]), int(m[2])
    op.run("gamemode spectator @s", 0.1)
    op.seen.clear()
    op.run(f"tp @s {x} 70 {z}", 5.0)
    return x, z


def count(op, sel):
    m = re.search(r"Count: (\d+)", " ".join(op.run(f"execute if entity @e[{sel}]", 0.2)))
    return int(m[1]) if m else 0


def number_at(op, at):
    """The number of the entity that came into sight closest to a place."""
    best = None
    for pid, d in op.seen:
        if pid == 1 and len(d) > 42:
            eid, j = javabot.rvi(d, 0)
            _, j = javabot.rvi(d, j + 16)
            p = struct.unpack_from(">ddd", d, j)
            far = sum((a - b) ** 2 for a, b in zip(p, at))
            if best is None or far < best[0]:
                best = (far, eid)
    return best and best[1]


def middle(op, at, half, block, low=36, high=66):
    """A building's middle: its drawing is turned round the corner that /locate tells. The block is what lies there."""
    for sx, sz in ((1, 1), (-1, 1), (1, -1), (-1, -1)):
        for y in range(low, high):
            if yes(op, f"if block {at[0] + sx * half} {y} {at[1] + sz * half} {block}"):
                return at[0] + sx * half, y, at[1] + sz * half


def click(op, who):
    """Right-click an entity, from beside it."""
    op.run("gamemode creative @s", 0.1)
    x, y, z = where(op, who)
    op.run(f"tp @s {x} {y + 60} {z + 200}", 1.5)
    op.seen.clear()
    op.run(f"tp @s {x + 1} {y} {z}", 2.5)
    eid = number_at(op, where(op, who))
    op.send(26, javabot.vi(eid) + javabot.vi(0) + b"\x00\x00")
    op.pump(0.8)


def where(op, who):
    return tuple(map(float, re.findall(r"(-?[\d.]+)d", data(op, who, "Pos"))))


def refuge(op):
    """Lanternhold: open in the middle, people in it, and nothing hostile."""
    at = go_to(op, "lanternhold")
    c = at and middle(op, at, 23, "minecraft:shroomlight")
    if not expect(c, f"there is a Lanternhold not far away {at} {c}"):
        return
    x, y, z = c
    op.run(f"tp @s {x + .5} {y + 1} {z + .5}", 2.0)
    expect(been(op, "found/lanternhold"), "coming there is noticed")
    clear_floor = all(yes(op, f"if block {x + dx} {y + dy} {z + dz} minecraft:air") for dx in range(-4, 5) for dz in range(-4, 5) for dy in (1, 2, 3))
    expect(clear_floor, "its middle is open, nine blocks each way")
    box = f"x={x - 21},y={y},z={z - 21},dx=42,dy=20,dz=42"
    expect(count(op, f"type=villager,{box}") == 6 and count(op, f"type=iron_golem,{box}") == 2, "six people and two wardens live there")
    click(op, "@e[tag=emberdeep_smith,limit=1]")
    shown = data(op, "@e[tag=emberdeep_smith,limit=1]", "Offers")
    expect("emberdeep:smelters_pick" in shown and "minecraft:iron_pickaxe" in shown, "the smith sells the plugin's things beside the game's")
    op.close()
    # Hostile things come all around, none inside.
    op.run("difficulty hard", 0.1)
    op.run("gamerule spawn_mobs true", 0.1)
    op.run("gamemode creative @s", 0.1)
    op.run(f"tp @s {x} {y + 48} {z}", 45)
    calm = "type=!player,type=!villager,type=!iron_golem,type=!chicken,type=!item"
    around, inside = count(op, f"{calm},distance=..120"), count(op, f"{calm},{box}")
    expect(around > 5 and inside == 0, f"of {around} monsters around, {inside} are inside")
    people = count(op, f"type=villager,{box}")
    expect(people == 6, f"after a while everybody is still there ({people})")
    op.run("gamerule spawn_mobs false", 0.1)
    op.run("difficulty normal", 0.1)
    op.run("kill @e[type=!player,type=!villager,type=!iron_golem]", 0.2)


def shrine(op):
    """The Hushed Shrine: its keepers rise, leave a key, and the key opens the vault."""
    at = go_to(op, "hushed_shrine")
    c = at and middle(op, at, 13, "minecraft:trial_spawner")
    if not expect(c, f"there is a Hushed Shrine not far away {at} {c}"):
        return
    x, y, z = c
    vault = next(((x + dx, y, z + dz) for dx, dz in ((0, -2), (0, 2), (2, 0), (-2, 0)) if yes(op, f"if block {x + dx} {y} {z + dz} minecraft:vault")), None)
    out = (x * 2 - vault[0], z * 2 - vault[2])
    op.run("effect give @s minecraft:resistance infinite 4", 0.1)
    op.run("clear @s", 0.1)
    op.run("gamerule spawn_mobs true", 0.1)
    op.run("gamemode survival @s", 0.1)
    op.run(f"tp @s {out[0] + .5} {y} {out[1] + .5}", 2.0)
    expect(been(op, "found/hushed_shrine"), "coming there is noticed")
    rose, key = 0, False
    for _ in range(30):
        op.run(f"tp @s {out[0] + .5} {y} {out[1] + .5}", 1.5)
        n = count(op, "name=\"Hushed One\"")
        rose += n
        op.run("kill @e[name=\"Hushed One\"]", 0.4)
        if yes(op, "if entity @e[type=item,nbt={Item:{id:\"minecraft:trial_key\"}}]"):
            op.run("tp @e[type=item,nbt={Item:{id:\"minecraft:trial_key\"}}] @s", 2.5)
        key = "Hushed Key" in data(op, "@s", "Inventory")
        if key:
            break
    if expect(rose >= 6 and key, f"{rose} hushed ones rise, and the last leaves a key"):
        slot = re.findall(r"Slot: (\d+)b", data(op, "@s", "Inventory").split("minecraft:trial_key")[0])[-1]
        op.run(f"item replace entity @s weapon.mainhand from entity @s container.{slot}", 0.3)
        if slot != "0":
            op.run(f"item replace entity @s container.{slot} with air", 0.2)
        op.run(f"tp @s {(x + vault[0]) / 2 + .5} {y} {(z + vault[2]) / 2 + .5}", 2.5)
        op.use_on(*vault)
        op.pump(9)
        left = data(op, "@s", "Inventory")
        items = count(op, f"type=item,x={vault[0]},y={y},z={vault[2]},distance=..6")
        expect("Hushed Key" not in left and (items > 0 or left.count("id:") > 0), f"the key opens the vault ({items} things, {left[:200]})")
    op.run("gamerule spawn_mobs false", 0.1)
    op.run("gamemode creative @s", 0.1)
    op.run("effect clear @s", 0.1)
    op.run("clear @s", 0.1)


def caravan(op):
    """The Lost Caravan: raiders at the fire, a wayfarer in the cage, goods in the wagons."""
    at = go_to(op, "lost_caravan")
    if not expect(at and count(op, "name=\"Road Raider\"") == 4, f"four raiders sit at a Lost Caravan {at}"):
        return
    op.run("kill @e[name=\"Road Raider\"]", 0.3)
    who = "@e[name=\"Ivo the Wayfarer\",limit=1]"
    click(op, who)
    expect(been(op, "found/lost_caravan"), "coming there is noticed")
    expect("emberdeep:wayfinder" in data(op, who, "Offers"), "the wayfarer in the cage trades with who frees them")
    op.close()


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("EmberOp", out)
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
    op.run(f"execute in minecraft:the_nether run tp @s {X + .5} {Y} {Z + .5}", 3)
    op.run(f"fill {X - 15} {Y - 3} {Z - 15} {X + 15} {Y - 1} {Z + 15} minecraft:polished_blackstone", 0.3)
    parts = {"elites": elites, "altars": altars, "bosses": bosses, "walls": walls, "gear": gear, "loot": loot, "land": land, "refuge": refuge, "shrine": shrine, "caravan": caravan}
    for name in sys.argv[5:] or parts:
        parts[name](op)
    clear(op)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
