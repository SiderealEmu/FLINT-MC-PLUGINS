#!/usr/bin/env python3
"""End-to-end test of the Unique Mobs plugin on a real Flint server, with Flint's own
scripted Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world, with uniquemobs.wasm in plugins/, ops.json
naming MobOp at level 4, and the plugin's config.toml as `config` prints it (every monster
a mini-boss, from the first day on):

    python3 tools/uniquemobs_bot.py ops > <server>/ops.json
    python3 tools/uniquemobs_bot.py config > <server>/plugins/uniquemobs/config.toml
    python3 tools/uniquemobs_bot.py <flint tools folder> <host> <port> <outdir>
"""

import json
import re
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:MobOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "MobOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

if sys.argv[1] == "config":
    print("[looks]\nface_chance = 1.0\nclothes_chance = 1.0\n\n[bosses]\ngrace_days = 0\nsafe_radius = 0.0\nchance = 0.0\nchance_per_1000_blocks = 0.0")
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import boss as boss_bars, join  # noqa: E402

RESULTS = []
KINDS = {
    "butcher": "zombie", "plague_doctor": "zombie", "gravedigger": "zombie", "riot_guard": "zombie", "sand_pharaoh": "husk", "drowned_admiral": "drowned",
    "dread_ranger": "skeleton", "frost_reaver": "stray", "ember_knight": "wither_skeleton", "broodmother": "spider", "walking_bomb": "creeper", "dreadweave": "uniquemobs:dreadweave",
}


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def data(op, mob, path=""):
    r = op.run(f"data get entity @e[type={mob},limit=1,sort=nearest] {path}".strip(), 0.4)
    return " ".join(r)


def clear(op):
    op.run("uniquemobs clear", 0.2)
    op.run("kill @e[type=!player]", 0.4)
    op.run("kill @e[type=!player]", 0.2)


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("MobOp", out)
    for line in ("gamerule spawn_mobs false", "gamerule keep_inventory true", "gamerule natural_health_regeneration false", "time set midnight", "difficulty normal", "gamemode creative @s"):
        op.run(line, 0.2)
    if op.health <= 0:
        op.send(12, b"\x00")  # it died the last time
        op.pump(1.0)
    clear(op)

    # Looks.
    seen = set()
    for mob in ("zombie", "husk", "drowned", "skeleton", "wither_skeleton", "zombie_villager"):
        for _ in range(3):
            op.run(f"uniquemobs folk {mob}", 0.2)
            d = data(op, mob, "equipment")
            seen.update(re.findall(r"uniquemobs:\w+", d))
            clear(op)
    print("worn:", len(seen), sorted(seen)[:12])
    expect(len(seen) > 20 and any(s.startswith("uniquemobs:face_") for s in seen), "mobs wear faces and clothes, hardly two alike")
    expect(any(s.endswith("_husk") for s in seen) and any(s.endswith("_drowned") for s in seen) and any("skull_" in s for s in seen), "husks, drowned and skeletons have their own")
    op.run("summon minecraft:zombie ~ ~ ~3", 0.3)
    expect("uniquemobs:" in data(op, "zombie", "equipment"), "a summoned zombie is dressed too")
    clear(op)

    # Every mini-boss, at every tier.
    for kind, mob in KINDS.items():
        ok = []
        for tier in (1, 2, 3):
            r = " ".join(op.run(f"uniquemobs boss {kind} {tier}", 0.8))
            title = [b[1] for b in boss_bars(op) if b[0] == 0]
            d = data(op, mob)
            health = float(re.search(r"Health: ([\d.]+)f", d).group(1)) if "Health" in d else 0
            geared = d.count(f'"flint:item": "uniquemobs:{kind}_') == 4 or kind in ("broodmother", "walking_bomb", "dreadweave")
            ok.append("Spawned" in r and "☠" in d and geared and health > 30 and any("☠" in t for t in title))
            if not ok[-1]:
                print(kind, tier, r, health, geared, title)
            clear(op)
        expect(all(ok), f"{kind} comes in three tiers with its name, gear, health and boss bar")
    op.run("uniquemobs boss butcher 3", 1)  # its bar comes within half a second
    op.pk.clear()
    op.run("uniquemobs clear", 0.6)
    expect(any(b[0] == 1 for b in boss_bars(op)), "the boss bar goes with the mini-boss")

    # A wall hides it: no bar, and no name over its head but for who looks at it.
    def bar(secs, *lines):
        """Whether a bar comes (0) or goes (1) in this time, from these commands on."""
        op.pk.clear()
        got = []
        for line in lines:  # `run` forgets the packets before it
            op.run(line, 0.1)
            got += boss_bars(op)
            op.pk.clear()
        op.pump(secs)
        return [b[0] for b in got + boss_bars(op) if b[0] in (0, 1)]

    x, y, z = (int(v // 1) for v in op.pos)
    wall = f"fill {x + 5} {y - 1} {z - 8} {x + 5} {y + 8} {z + 8} minecraft:"
    op.run(wall + "stone", 0.2)
    op.run("uniquemobs boss butcher 3", 0.2)
    op.run("data merge entity @e[type=zombie,limit=1] {NoAI:1b}", 0.6)
    expect("CustomNameVisible" not in data(op, "zombie"), "its name is only for who looks at it")
    op.run(f"tp @e[type=zombie,limit=1] {x + 9} {y} {z}", 0.1)
    expect(bar(7) == [1] and bar(3) == [], "behind a wall its bar goes, and stays away")
    expect(bar(1.5, wall + "glass") == [0], "through glass it is seen")
    expect(bar(3, wall + "stone") == [], "a short while out of sight changes nothing")
    op.run(wall + "air", 0.1)
    # One of an older version still has its name on show.
    op.run("data merge entity @e[type=zombie,limit=1] {CustomNameVisible:1b}", 0.3)
    expect("CustomNameVisible" in data(op, "zombie"), "(the name is on show now)")
    op.run("plugins reload", 6)
    for _ in range(40):  # (With all plugins it takes some seconds.)
        if "CustomNameVisible" not in data(op, "zombie"):
            break
        op.pump(1)
    op.pump(2)
    expect("CustomNameVisible" not in data(op, "zombie"), "a mini-boss of an older version hides its name once it is found again")
    clear(op)

    # Loot and the count of kills. The player picks it up.
    op.run("clear @s", 0.2)
    op.run("uniquemobs boss butcher 3", 0.6)
    heard = []
    for _ in range(2):  # an undying one gets up once
        heard += op.run("damage @e[type=zombie,limit=1] 2000 minecraft:player_attack by @s", 0.8)
    op.run("tp @e[type=item] @s", 0.8)  # one that blinks may have died further off
    items = " ".join(op.run("data get entity @s Inventory", 1.5))
    print("loot:", re.findall(r'"flint:item": "([\w:]+)"', items), sorted(set(re.findall(r'id: "([\w:]+)"', items))))
    expect("uniquemobs:butcher_" in items and "minecraft:diamond" in items, "a beaten Nightmare leaves a piece of its gear and diamonds")
    expect(any(" defeated " in c for c in heard), "everyone hears of it")
    points = " ".join(op.run("xp query @s levels", 0.3))
    expect(int(re.search(r"has (\d+)", points).group(1)) >= 7, "it gives experience")
    op.pk.clear()
    op.run("bestiary", 0.8)
    expect(len(op.pk) > 0 and not any("cannot" in c for c in op.chat), "the bestiary opens")
    clear(op)

    # The riot guard and arrows.
    op.run("uniquemobs boss riot_guard 1", 0.5)
    before = data(op, "zombie", "Health")
    op.run("damage @e[type=zombie,limit=1] 10 minecraft:arrow", 0.6)
    arrow = data(op, "zombie", "Health")
    op.run("damage @e[type=zombie,limit=1] 10 minecraft:player_attack by @s", 0.6)
    sword = data(op, "zombie", "Health")
    print(before, arrow, sword)
    num = lambda s: float(re.search(r"([\d.]+)f", s).group(1))  # noqa: E731
    expect(num(arrow) >= num(before) and num(sword) < num(arrow), "arrows bounce off the riot guard, blows do not")
    clear(op)

    # Fights with a player who can be hurt.
    op.run("gamemode survival @s", 0.2)
    op.run("attribute @s minecraft:max_health base set 1000", 0.2)
    x, y, z = op.pos

    def fight(kind, distance, secs, wants):
        """Stand near a mini-boss until it did what it is known for."""
        clear(op)
        op.run("effect clear @s", 0.1)
        op.run("effect give @s minecraft:instant_health 1 10 true", 0.1)
        op.run(f"uniquemobs boss {kind} 2", 0.2)
        op.run(f"tag @e[type={KINDS[kind]},limit=1] add boss", 0.1)
        op.run(f"tp @e[type={KINDS[kind]},limit=1] {x + distance} {y} {z}", 0.1)
        for _ in range(int(secs / 0.4)):
            if wants in ("poison", "wither", "slowness", "blindness"):
                if f"minecraft:{wants}" in " ".join(op.run("data get entity @s active_effects", 0.4)):
                    return True
            elif wants.startswith("sound "):  # the bot is not moved by a pull, and a fireball is quick
                op.pump(0.4)
                if any(wants[6:] in str(sound[0]) for sound in op.sounds):
                    return True
            elif any("passed" in r for r in op.run("execute if entity " + wants, 0.4)):
                return True
        return False

    for kind, distance, secs, wants in (
        ("butcher", 2, 9, "wither"), ("plague_doctor", 6, 9, "@e[type=area_effect_cloud]"), ("sand_pharaoh", 5, 9, "blindness"), ("dread_ranger", 9, 12, "@e[type=arrow]"),
        ("frost_reaver", 3, 12, "slowness"), ("ember_knight", 14, 10, "sound blaze.shoot"), ("broodmother", 2, 9, "poison"),
        ("gravedigger", 6, 9, '@e[type=zombie,tag=!boss]'), ("drowned_admiral", 14, 9, "sound riptide_1"),
    ):
        expect(fight(kind, distance, secs, wants), f"{kind} does its trick: {wants}")
    clear(op)
    op.run("gamemode creative @s", 0.2)

    # The walking bomb breaks nothing.
    op.run(f"setblock {int(x) + 3} {int(y)} {int(z)} minecraft:glass", 0.2)
    op.run("uniquemobs boss walking_bomb 3", 0.3)
    op.run("data merge entity @e[type=creeper,limit=1] {ignited:1b}", 4.5)
    r = op.run(f"execute if block {int(x) + 3} {int(y)} {int(z)} minecraft:glass", 0.4)
    gone = op.run("execute unless entity @e[type=creeper]", 0.4)
    expect(any("passed" in q for q in r) and any("passed" in q for q in gone), "the walking bomb goes off and breaks no blocks")
    clear(op)

    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
