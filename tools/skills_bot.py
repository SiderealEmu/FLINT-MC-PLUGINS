#!/usr/bin/env python3
"""End-to-end test of the skills plugin on a real Flint server, with Flint's own scripted
Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world, with skills.wasm in plugins/ and an
ops.json that names the bots:

    python3 tools/skills_bot.py ops > <server folder>/ops.json
    python3 tools/skills_bot.py config > <server folder>/plugins/skills/config.toml
    python3 tools/skills_bot.py <flint tools folder> <host> <port> <outdir> [section...]

Every section plays with a bot of its own, four hundred blocks from the others, so they all
run at the same time. Start with a fresh database (delete plugins/sqlite.databases).
"""

import json
import multiprocessing
import os
import re
import struct
import sys
import time

SECTIONS = ["mining", "digging", "wood", "farm", "melee", "ranged", "falls", "pets", "fishing", "forge", "furnace", "brewing", "screens", "party", "duel"]


def bot_name(section):
    return "Sk_" + section


if len(sys.argv) > 1 and sys.argv[1] == "ops":
    import hashlib
    import uuid

    out = []
    for n in [bot_name(s) for s in SECTIONS]:
        h = bytearray(hashlib.md5(b"OfflinePlayer:" + n.encode()).digest())
        h[6] = (h[6] & 0x0F) | 0x30
        h[8] = (h[8] & 0x3F) | 0x80
        out.append({"uuid": str(uuid.UUID(bytes=bytes(h))), "name": n, "level": 4, "bypassesPlayerLimit": False})
    print(json.dumps(out))
    sys.exit(0)

if len(sys.argv) > 1 and sys.argv[1] == "config":
    # Everything as it comes, but death costs levels (the "duel" section looks at that).
    print("[death]\nlevels_lost_percent = 10\nlevels_stolen_percent = 10")
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
import plugin_bot  # noqa: E402
from command_bot import text  # noqa: E402
from javabot import rvi, vi  # noqa: E402

# (This folder's own modules, too.)
sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from panel_words import Page  # noqa: E402

FAR = 400  # farther than the server shows things


class Play:
    """A bot in survival mode on a stone floor of its own."""

    def __init__(self, section, host, port, out):
        javabot.setup(host, port, out, {})
        self.section = section
        self.name = bot_name(section)
        self.results = []
        self.op = plugin_bot.join(self.name, out)
        self.x0 = FAR * (SECTIONS.index(section) + 1)
        r = self.op.run
        r("gamerule spawn_mobs false")
        r("gamerule mob_drops false")
        r(f"tp {self.name} {self.x0}.5 ~ 0.5", 1.0)
        self.fy = int(round(self.op.pos[1]))
        fy, x = self.fy, self.x0
        r(f"kill @e[type=!player,distance=..60]")
        r(f"fill {x - 8} {fy} -8 {x + 8} {fy + 12} 12 air", 0.5)
        r(f"fill {x - 8} {fy - 1} -8 {x + 8} {fy - 1} 12 stone", 0.5)
        r(f"clear {self.name}")
        r(f"gamemode survival {self.name}", 0.3)
        r(f"effect give {self.name} saturation 600 0 true")

    def expect(self, cond, what):
        print(("PASS " if cond else "FAIL ") + f"[{self.section}] {what}", flush=True)
        self.results.append(bool(cond))
        return cond

    def run(self, cmd, secs=0.35):
        """What a command answers, without what the other bots are told about theirs."""
        self.op.run(cmd, secs)
        return self.heard()

    def heard(self):
        return [c for c in self.op.chat if not re.match(r"\[Sk_|Sk_\w+ (left|joined|has made)", c)]

    def passed(self, test):
        return any("Test passed" in x for x in self.run("execute " + test, 0.25))

    def is_block(self, x, y, z, block):
        return self.passed(f"if block {x} {y} {z} {block}")

    def xp(self, skill):
        """(level, experience) as /<skill> tells them."""
        lines = self.run(skill)
        for line in lines:
            m = re.search(r"Level §?a?(\d+).*?- ([\d,. ]+) (?:of|/)", line)
            if m:
                return int(m[1]), int(re.sub(r"\D", "", m[2]))
        print("no level in", lines)
        return None

    def level(self, skill, n):
        self.run(f"setlevel {self.name} {skill} {n}")

    def hold(self, item, count=1):
        """The item in the first hotbar slot, which is the hand."""
        self.run(f"item replace entity {self.name} hotbar.0 with {item} {count}", 0.25)

    def empty_hand(self):
        self.run(f"item replace entity {self.name} hotbar.0 with air", 0.25)

    def dig(self, x, y, z, secs=0.6):
        op = self.op
        op.dig_seq += 1
        op.send(41, vi(0) + javabot.pos_long(x, y, z) + bytes([1]) + vi(op.dig_seq))
        op.send(46)
        op.pump(secs)
        op.dig_seq += 1
        op.send(41, vi(3) + javabot.pos_long(x, y, z) + bytes([1]) + vi(op.dig_seq))
        op.pump(0.3)

    def lying(self, item):
        """How many of an item lie around or are in the bot's pockets."""
        n = 0
        for line in self.run(f"execute as @e[type=item,distance=..20,nbt={{Item:{{id:\"minecraft:{item}\"}}}}] run data get entity @s Item.count", 0.4):
            m = re.search(r"data: (\d+)", line)
            n += int(m[1]) if m else 0
        for line in self.run(f"clear {self.name} minecraft:{item} 0", 0.25):
            m = re.search(r"Found (\d+)", line)
            n += int(m[1]) if m else 0
        return n

    def tidy(self):
        self.run("kill @e[type=item,distance=..30]", 0.2)
        self.run(f"clear {self.name}", 0.2)

    def attack(self, eid, secs=0.8):
        self.op.send(1, vi(eid))
        self.op.send(46)
        self.op.pump(secs)

    def jab(self, secs=0.5):
        """A spear's attack: the client says it stabs, the server finds what it hits."""
        self.op.send(41, vi(9) + javabot.pos_long(0, 0, 0) + bytes([0]) + vi(0))
        self.op.pump(secs)

    def summon(self, kind, x, z, nbt="", y=None):
        self.run(f"summon {kind} {x} {self.fy if y is None else y} {z} {nbt}", 0.5)
        for d in self.op.got(1):  # add_entity: id, uuid, type, position
            eid, j = rvi(d, 0)
            _, j = rvi(d, j + 16)
            ex, _, ez = struct.unpack(">ddd", d[j : j + 24])
            if abs(ex - x) < 0.3 and abs(ez - z) < 0.3:
                return eid
        raise RuntimeError(f"no {kind} came")

    def health(self, tag):
        for line in self.run(f"data get entity @e[tag={tag},limit=1] Health", 0.25):
            m = re.search(r"data: ([\d.]+)", line)
            if m:
                return float(m[1])
        return 0.0

    def bars(self):
        """Action bar lines and chat since the last command."""
        return plugin_bot.bars(self.op) + self.heard()


def mining(p):
    x, y, z = p.x0, p.fy, 2
    p.hold("netherite_pickaxe[enchantments={efficiency:5}]")
    p.run(f"effect give {p.name} haste 600 1 true")
    p.run(f"setblock {x} {y} {z} iron_ore")
    p.dig(x, y, z)
    p.expect(p.is_block(x, y, z, "air"), "the ore breaks")
    got = p.xp("mining")
    p.expect(got == (0, 850), f"iron ore teaches 850 Mining ({got})")
    p.tidy()

    # A block the player put down teaches nothing.
    p.hold("stone")
    p.op.use_on(x, y - 1, z)
    p.op.pump(0.4)
    placed = p.is_block(x, y, z, "stone")
    p.hold("netherite_pickaxe[enchantments={efficiency:5}]")
    p.dig(x, y, z)
    p.expect(placed and p.xp("mining") == got, f"a block they placed teaches nothing ({placed})")

    # The same for one a piston moved.
    p.hold("stone")
    p.op.use_on(x, y - 1, z)
    p.op.pump(0.4)
    p.run(f"setblock {x - 1} {y} {z} piston[facing=east]")
    p.run(f"setblock {x - 2} {y} {z} redstone_block", 0.8)
    moved = p.is_block(x + 1, y, z, "stone")
    p.hold("netherite_pickaxe[enchantments={efficiency:5}]")
    p.dig(x + 1, y, z)
    p.expect(moved and p.xp("mining") == got, f"nor when a piston moved it ({moved}, {p.xp('mining')})")
    p.run(f"fill {x - 3} {y} {z} {x + 3} {y} {z} air")

    # Obsidian that water makes of lava could be made forever: it teaches nothing.
    p.run(f"fill {x - 3} {y} {z - 1} {x + 1} {y} {z + 1} glass")
    p.run(f"fill {x - 2} {y} {z} {x} {y} {z} air")
    p.run(f"setblock {x} {y} {z} lava")
    p.run(f"setblock {x - 2} {y} {z} water", 1.5)
    made = p.is_block(x, y, z, "obsidian")
    p.dig(x, y, z, 2.5)
    gone = not p.is_block(x, y, z, "obsidian")
    p.expect(made and gone and p.xp("mining") == got, f"nor obsidian that water made ({made}, {gone}, {p.xp('mining')})")
    p.run(f"fill {x - 3} {y} {z - 1} {x + 1} {y} {z + 1} air", 0.6)

    # A blast takes the block and what was known of it: another one in its place teaches again.
    p.hold("stone")
    p.op.use_on(x, y - 1, z)
    p.op.pump(0.4)
    placed = p.is_block(x, y, z, "stone")
    p.run(f"effect give {p.name} resistance 5 4 true")
    p.run(f"summon tnt {x}.5 {y + 1} {z}.5 {{fuse:1}}", 1.0)
    gone = p.is_block(x, y, z, "air")
    p.run(f"fill {x - 8} {y - 1} -8 {x + 8} {y - 1} 12 stone", 0.5)
    p.run(f"tp {p.name} {x}.5 {y} 0.5", 0.5)
    p.run(f"setblock {x} {y} {z} stone")
    p.hold("netherite_pickaxe[enchantments={efficiency:5}]")
    p.dig(x, y, z)
    after = p.xp("mining")
    p.expect(placed and gone and after != got, f"a new block where a blast took theirs teaches ({placed}, {gone}, {after})")
    p.tidy()

    # Double Drops always work at level 100.
    p.level("mining", 100)
    p.tidy()
    p.hold("netherite_pickaxe[enchantments={efficiency:5}]")
    p.run(f"setblock {x} {y} {z} iron_ore")
    p.dig(x, y, z)
    n = p.lying("raw_iron")
    p.expect(n >= 2, f"Double Drops: {n} raw iron from one ore")

    # Super Breaker: ready, dig, three times the drops.
    p.tidy()
    p.hold("netherite_pickaxe[enchantments={efficiency:5}]")
    p.op.pk.clear(), p.op.chat.clear()
    p.op.use_item(0, 0)
    p.op.pump(0.4)
    ready = p.bars()
    p.run(f"setblock {x} {y} {z} iron_ore", 0.2)
    p.op.chat.clear()
    p.dig(x, y, z)
    said = p.heard()
    n = p.lying("raw_iron")
    p.expect(any("ready your pickaxe" in l for l in ready), f"a right-click readies the pickaxe ({ready})")
    p.expect(any("Super Breaker!" in l for l in said) and n >= 3, f"Super Breaker starts and triples the drops ({said}, {n})")
    cd = p.run("mccooldown")
    p.expect(any("Super Breaker: §e" in l for l in cd), f"and is cooling down ({cd})")
    p.run("skillrefresh")
    cd = p.run("mccooldown")
    p.expect(any("Super Breaker: §aReady" in l for l in cd), "until an operator refreshes it")

    # Blast Mining.
    p.tidy()
    p.hold("netherite_pickaxe")
    p.run(f"effect give {p.name} resistance 30 4 true")
    p.run(f"setblock {x} {y} {z + 8} tnt")
    p.run(f"setblock {x + 1} {y} {z + 8} iron_ore")
    before = p.xp("mining")
    p.op.look_at(x + 0.5, y + 0.5, z + 8.5)
    p.op.sneak(True)
    p.op.send(13)
    p.op.pump(0.3)
    p.op.chat.clear(), p.op.pk.clear()
    p.op.use_item(*p.op.look_at(x + 0.5, y + 0.5, z + 8.5))
    p.op.pump(2.0)
    p.op.sneak(False)
    p.op.send(13)
    n = p.lying("raw_iron")
    after = p.xp("mining")
    p.expect(p.is_block(x + 1, y, z + 8, "air") and n >= 1 and after > before, f"TNT is set off from afar and its ores count ({n} raw iron, {before} to {after}, {p.bars()})")


def digging(p):
    x, y, z = p.x0, p.fy, 3
    shovel = "netherite_shovel[enchantments={efficiency:5}]"
    p.run(f"effect give {p.name} haste 600 1 true")
    p.hold(shovel)
    p.run(f"setblock {x} {y} {z} dirt")
    p.dig(x, y, z)
    got = p.xp("excavation")
    p.expect(got is not None and got[1] >= 40, f"dirt teaches Excavation ({got})")
    p.level("excavation", 100)
    p.hold(shovel)
    p.op.look(0, 0)
    p.run(f"fill {x - 2} {y} {z} {x + 2} {y + 4} {z} dirt")
    p.op.use_item(0, 0)
    p.op.pump(0.3)
    p.op.chat.clear()
    # The face dug is the north side of the wall.
    p.op.dig_seq += 1
    p.op.look_at(x + 0.5, y + 1.5, z)
    p.op.send(41, vi(0) + javabot.pos_long(x, y + 1, z) + bytes([2]) + vi(p.op.dig_seq))
    p.op.pump(0.4)
    p.op.dig_seq += 1
    p.op.send(41, vi(3) + javabot.pos_long(x, y + 1, z) + bytes([2]) + vi(p.op.dig_seq))
    p.op.pump(0.4)
    said = p.heard()
    hole = sum(p.is_block(x + a, y + 1 + b, z, "air") for a in (-1, 0, 1) for b in (-1, 0, 1))
    p.expect(any("Giga Drill Breaker!" in l for l in said) and hole == 9, f"Giga Drill Breaker digs three by three ({said}, {hole} of 9)")
    # Treasure turns up in a lot of dirt.
    xp0 = p.xp("excavation")
    for i in range(12):
        p.run(f"setblock {x} {y} {z} dirt", 0.05)
        p.dig(x, y, z, 0.1)
    p.expect(p.xp("excavation") > xp0, f"digging goes on teaching ({xp0} to {p.xp('excavation')})")


def tree(p, x, z, h=5):
    y = p.fy
    p.run(f"fill {x - 1} {y + h - 1} {z - 1} {x + 1} {y + h} {z + 1} oak_leaves", 0.2)
    p.run(f"fill {x} {y} {z} {x} {y + h - 1} {z} oak_log", 0.2)


def wood(p):
    x, y, z = p.x0, p.fy, 3
    axe = "netherite_axe[enchantments={efficiency:5}]"
    p.run(f"effect give {p.name} haste 600 1 true")
    p.hold(axe)
    tree(p, x, z)
    p.dig(x, y, z)
    got = p.xp("woodcutting")
    p.expect(got == (0, 70), f"an oak log teaches 70 Woodcutting ({got})")
    p.expect(p.is_block(x, y + 1, z, "oak_log"), "and the rest of the tree stands")
    p.level("woodcutting", 100)
    p.tidy()
    p.hold(axe)
    tree(p, x, z)
    p.op.use_item(0, 0)
    p.op.pump(0.3)
    p.op.chat.clear()
    p.dig(x, y, z)
    p.op.pump(1.0)
    said = p.heard()
    gone = all(p.is_block(x, y + i, z, "air") for i in range(5))
    n = p.lying("oak_log")
    p.expect(any("Tree Feller!" in l for l in said) and gone and n >= 10, f"Tree Feller fells it all, doubled ({said}, {gone}, {n} logs)")
    p.expect(p.xp("woodcutting")[1] > 200, f"and every log teaches ({p.xp('woodcutting')})")


def farm(p):
    x, y, z = p.x0, p.fy, 2
    p.run(f"setblock {x} {y - 1} {z} farmland[moisture=7]")
    p.run(f"setblock {x} {y} {z} wheat[age=3]")
    p.empty_hand()
    p.dig(x, y, z, 0.1)
    p.expect(p.xp("herbalism") == (0, 0), "unripe wheat teaches nothing")
    p.run(f"setblock {x} {y - 1} {z} farmland[moisture=7]")
    p.run(f"setblock {x} {y} {z} wheat[age=7]")
    p.dig(x, y, z, 0.1)
    p.expect(p.xp("herbalism") == (0, 50), f"ripe wheat teaches 50 Herbalism ({p.xp('herbalism')})")
    # Sugar cane: the parts above count too.
    p.run(f"setblock {x + 3} {y - 1} {z} grass_block")
    p.run(f"setblock {x + 4} {y - 1} {z} water")
    p.run(f"fill {x + 3} {y} {z} {x + 3} {y + 2} {z} sugar_cane", 0.4)
    p.dig(x + 3, y, z, 0.1)
    p.op.pump(0.5)
    p.expect(p.xp("herbalism") == (0, 140), f"three sugar canes teach 90 ({p.xp('herbalism')})")
    p.level("herbalism", 100)
    p.tidy()
    p.hold("diamond_hoe")
    p.run(f"give {p.name} wheat_seeds 8")
    p.run(f"setblock {x} {y - 1} {z} farmland[moisture=7]")
    p.run(f"setblock {x} {y} {z} wheat[age=7]")
    p.dig(x, y, z, 0.1)
    p.op.pump(1.0)
    n = p.lying("wheat")
    p.expect(p.is_block(x, y, z, "wheat") and n >= 2, f"Green Thumb replants, Double Drops double ({n} wheat)")
    p.run(f"setblock {x} {y} {z} wheat[age=7]")
    p.tidy()
    p.hold("diamond_hoe")
    p.run(f"give {p.name} wheat_seeds 8")
    p.op.use_item(0, 0)
    p.op.pump(0.3)
    p.op.chat.clear()
    p.dig(x, y, z, 0.1)
    p.op.pump(1.0)
    said = p.heard()
    n = p.lying("wheat")
    p.expect(any("Green Terra!" in l for l in said) and n >= 3 and p.is_block(x, y, z, "wheat"), f"Green Terra triples and replants ({said}, {n})")
    p.run(f"setblock {x - 3} {y} {z} cobblestone")
    ok = False
    for _ in range(5):
        p.hold("wheat_seeds", 5)
        p.op.use_on(x - 3, y, z)
        p.op.pump(0.3)
        ok = ok or p.is_block(x - 3, y, z, "mossy_cobblestone")
    p.expect(ok, "seeds turn cobblestone mossy")


MOB = '{NoAI:1b,PersistenceRequired:1b,Tags:["%s"],Health:%d,attributes:[{id:"max_health",base:%d},{id:"armor",base:0},{id:"knockback_resistance",base:1}]}'


def melee(p):
    x, z = p.x0 + 0.5, 2.5
    p.run(f"effect give {p.name} resistance 600 4 true")
    n = 0

    def dummy(dz=0.0):
        nonlocal n
        n += 1
        p.run("kill @e[type=husk,distance=..30]", 0.2)
        return p.summon("husk", x, z + dz, MOB % (f"d{n}", 200, 200)), f"d{n}"

    def blow(item, tag=None, eid=None):
        spear = bool(item) and item.endswith("_spear")
        if item:
            p.hold(item)
        else:
            p.empty_hand()
        if eid is None:
            # A spear only reaches what is two blocks away or more.
            eid, tag = dummy(1.0 if spear else 0.0)
        p.op.pump(1.3)
        h = p.health(tag)
        p.op.look_at(x, p.fy + 1, z)
        if spear:
            p.jab()
        else:
            p.attack(eid, 0.5)
        return h - p.health(tag)

    for item, skill, plain in [("iron_sword", "swords", 6), ("iron_axe", "axes", 9), (None, "unarmed", 1), ("mace", "maces", 6), ("iron_spear", "spears", None), ("trident", "tridents", 9)]:
        first = blow(item)
        got = p.xp(skill)
        p.expect(got is not None and got[1] > 0, f"hitting with {item or 'a fist'} teaches {skill} ({got}, {first} damage)")
        if plain:
            p.expect(abs(first - plain) < 1.6 or first >= plain, f"  a beginner does the plain damage ({first} of {plain})")
        p.level(skill, 100)
        most = max(blow(item) for _ in range(2))
        p.expect(most > first + 0.9, f"  a master hits harder ({first} to {most})")

    # A mob from a spawner teaches nothing (experience.spawner_mobs is 0).
    p.run("kill @e[type=husk,distance=..30]", 0.2)
    p.op.pk.clear()
    husk = f'{{id:"minecraft:husk",NoAI:1b,Silent:1b,Tags:["born"],Pos:[{x}d,{p.fy}d,{z}d]}}'
    light = "{block_light_limit:[0,15],sky_light_limit:[0,15]}"
    at = f"{p.x0} {p.fy} 5"
    p.run(f"setblock {at} spawner{{Delay:0s,SpawnCount:1s,SpawnRange:1s,MaxNearbyEntities:1s,SpawnData:{{entity:{husk},custom_spawn_rules:{light}}}}}", 2.0)
    born = [rvi(d, 0)[0] for d in p.op.got(1)]
    p.run(f"setblock {at} air")
    lives = p.passed("if entity @e[tag=born]")
    p.hold("iron_sword")
    p.level("swords", 0)
    before, h = p.xp("swords"), p.health("born")
    p.op.pump(1.0)
    p.op.look_at(x, p.fy + 1, z)
    if born:
        p.attack(born[-1], 0.5)
    hurt = h - p.health("born")
    p.expect(lives and hurt > 0 and p.xp("swords") == before, f"a mob from a spawner teaches nothing ({hurt} damage, {before} to {p.xp('swords')})")
    p.run("kill @e[type=husk,distance=..30]", 0.2)
    p.level("swords", 100)

    # Rupture: bleeding goes on after the blow.
    bled = False
    for _ in range(6):
        eid, tag = dummy()
        blow("iron_sword", tag, eid)
        a = p.health(tag)
        p.op.pump(1.6)
        b = p.health(tag)
        if b < a:
            bled = True
            break
    p.expect(bled, f"Rupture makes it bleed ({a} to {b})")

    # Serrated Strikes hit those around the target too.
    p.run("kill @e[type=husk,distance=..30]")
    e1 = p.summon("husk", x, z, MOB % ("s1", 200, 200))
    p.summon("husk", x + 1.5, z, MOB % ("s2", 200, 200))
    p.hold("iron_sword")
    p.op.pump(0.8)
    p.op.use_item(0, 0)
    p.op.pump(0.4)
    p.op.chat.clear()
    p.op.look_at(x, p.fy + 1, z)
    p.attack(e1)
    said = p.heard()
    h1, h2 = p.health("s1"), p.health("s2")
    p.expect(any("Serrated Strikes!" in l for l in said) and h1 < 200 and h2 < 200, f"Serrated Strikes cut the one beside it too ({said}, {h1}, {h2})")

    # Death gives no trouble and Tridents' Limit Break leaves plain mobs alone.
    eid = p.summon("husk", x, z, MOB % ("weak", 2, 20))
    blow("iron_sword", "weak", eid)
    p.expect(not p.passed("if entity @e[tag=weak]"), "a weak mob dies")
    p.run("kill @e[type=husk,distance=..30]")


def ranged(p):
    x, z = p.x0 + 0.5, 8.5
    p.run(f"effect give {p.name} resistance 600 4 true")

    def shoot(item, skill, how):
        n = p.op.seq
        tag = f"t{n}"
        p.run("kill @e[type=husk,distance=..30]", 0.2)
        p.run("kill @e[type=arrow,distance=..30]", 0.2)
        p.summon("husk", x, z, MOB % (tag, 200, 200))
        p.hold(item)
        if skill != "tridents":
            p.run(f"item replace entity {p.name} hotbar.3 with arrow 16")
        yaw, pitch = p.op.look_at(x, p.fy + 1.55, z)
        p.op.use_item(yaw, pitch)
        p.op.pump(how)
        p.op.send(41, vi(6) + javabot.pos_long(0, 0, 0) + bytes([0]) + vi(0))
        p.op.pump(0.3)
        if skill == "crossbows":
            p.op.use_item(yaw, pitch)
        p.op.pump(1.0)
        return 200 - p.health(tag)

    for item, skill, how in [("bow", "archery", 1.3), ("crossbow", "crossbows", 1.6), ("trident", "tridents", 0.9)]:
        d = shoot(item, skill, how)
        got = p.xp(skill)
        p.expect(d > 0 and got[1] > 0, f"a {item} from afar teaches {skill} ({d} damage, {got})")
        p.level(skill, 100)
        most = max(shoot(item, skill, how) for _ in range(3))
        p.expect(most > d + 1, f"  a master's shot hits harder ({d} to {most})")


def fall(p, h, sneaking=False):
    """Falls from h blocks up as the client would; the health it cost."""
    p.run(f"effect give {p.name} instant_health 1 5 true", 0.3)
    x, z = p.x0 + 0.5, 0.5
    # `pump` says that ticks of the game went by in which the player did not move. In the air that is hovering, which
    # Flint's anti-cheat undoes. Each move below is a whole tick, so the waits between them must not say so.
    p.op.pump = super(type(p.op), p.op).pump
    p.run(f"tp {p.name} {x} {p.fy + h} {z}", 0.05)
    before = p.op.health if hasattr(p.op, "health") else 20.0
    y, v = float(p.fy + h), 0.0
    if sneaking:
        p.op.sneak(True)
    while y > p.fy:
        v = (v + 0.08) * 0.98
        y = max(y - v, float(p.fy))
        p.op.move(x, y, z, y == p.fy)
        p.op.pump(0.05)
    del p.op.pump
    if sneaking:
        p.op.sneak(False)
    p.op.send(13)
    p.op.pump(0.4)
    for line in p.run(f"data get entity {p.name} Health", 0.3):
        m = re.search(r"data: ([\d.]+)", line)
        if m:
            return 20.0 - float(m[1])


def falls(p):
    p.run(f"effect clear {p.name}")
    p.run("gamerule natural_health_regeneration false")
    d = fall(p, 12)
    got = p.xp("acrobatics")
    p.expect(d and abs(d - 9) <= 1.1 and got[1] > 0, f"a fall of 12 hurts and teaches Acrobatics ({d}, {got})")
    p.level("acrobatics", 100)
    p.op.move(p.x0 + 4.5, p.fy, 4.5)
    d2 = fall(p, 12)
    p.expect(d2 is not None and d2 < d - 3, f"Roll softens it ({d2} instead of {d})")
    d3 = fall(p, 18, True)
    p.expect(d3 is not None and d3 <= 2, f"a Graceful Roll takes off up to 14 ({d3} of a fall of 18)")
    p.run("gamerule natural_health_regeneration true")


def interact(p, eid, secs=0.4, sneaking=False):
    p.op.send(26, vi(eid) + vi(0) + b"\x00" + bytes([sneaking]))
    p.op.pump(secs)


def pets(p):
    x, z = p.x0 + 0.5, 2.5
    p.run(f"effect give {p.name} resistance 600 4 true")
    wolf = p.summon("wolf", x, z, '{NoAI:1b,Tags:["w"]}')
    p.hold("bone", 64)
    tame = False
    for _ in range(40):
        interact(p, wolf, 0.15)
        if p.passed("if entity @e[tag=w,nbt={Sitting:1b}]") or p.xp("taming")[1] > 0:
            tame = True
            break
    p.op.pump(0.3)
    got = p.xp("taming")
    p.expect(tame and got[1] >= 200, f"taming a wolf teaches Taming ({got})")
    p.level("taming", 1)
    p.op.sneak(True)
    p.op.send(13)
    p.op.pump(0.2)
    p.hold("bone", 64)
    p.op.chat.clear()
    interact(p, wolf, sneaking=True)
    said = p.heard()
    p.op.sneak(False)
    p.op.send(13)
    p.expect(any("ealth" in l for l in said), f"Beast Lore tells about it ({said})")

    # The wolf fights: its bites teach its owner.
    p.run("data merge entity @e[tag=w,limit=1] {NoAI:0b,Sitting:0b}")
    before = p.xp("taming")
    husk = p.summon("husk", x + 2, z, MOB % ("prey", 200, 200))
    p.empty_hand()
    p.op.move(x, p.fy, 0.5)
    p.op.pump(0.3)
    p.op.move(x + 1.5, p.fy, 1.0)
    p.op.pump(0.2)
    p.attack(husk, 5.0)
    after = p.xp("taming")
    p.expect(after > before, f"a wolf's bites teach its owner ({before} to {after})")
    p.run("kill @e[type=husk,distance=..30]")
    p.run("kill @e[type=wolf,distance=..30]")

    # Call of the Wild.
    p.level("taming", 50)
    p.hold("bone", 64)
    p.op.sneak(True)
    p.op.send(13)
    p.op.pump(0.2)
    p.op.chat.clear()
    p.op.use_item(0, 60)
    p.op.pump(0.6)
    said = p.heard()
    p.op.sneak(False)
    p.op.send(13)
    p.expect(p.passed("if entity @e[type=wolf,distance=..10]"), f"Call of the Wild brings a wolf ({said})")
    p.run("kill @e[type=wolf,distance=..30]")


def fishing(p):
    x, y, z = p.x0, p.fy, 3
    p.run(f"fill {x - 3} {y - 2} {z} {x + 3} {y - 1} {z + 6} water", 0.5)
    p.run("weather clear")
    rod = "fishing_rod[enchantments={lure:5}]"
    p.hold(rod)

    def cast():
        yaw, pitch = p.op.look_at(x + 0.5, y + 1.0, z + 4.5)
        p.op.sounds.clear()
        p.op.events.clear()
        p.op.pk.clear()
        p.op.use_item(yaw, pitch)
        end = time.time() + 30
        while time.time() < end:
            p.op.pump(0.05)
            if any("fishing_bobber.splash" in str(e[1]) for e in p.op.events if e[0] == "sound"):
                break
        p.op.use_item(yaw, pitch)
        p.op.pump(1.2)

    cast()
    got = p.xp("fishing")
    p.expect(got[1] > 0, f"a catch teaches Fishing ({got})")
    p.level("fishing", 100)
    p.hold(rod)
    cast()
    p.op.move(x + 0.5, y, 1.5)
    got = p.xp("fishing")
    p.expect(got[0] >= 100 and got[1] > 0, f"and again as a master ({got})")
    # Ice Fishing.
    p.run(f"fill {x - 3} {y - 1} {z} {x + 3} {y - 1} {z + 6} ice", 0.4)
    p.hold(rod)
    p.op.move(x + 0.5, y, 2.5)
    p.op.pump(0.2)
    p.op.look_at(x + 0.5, y, z + 2.5)
    p.op.use_on(x, y - 1, z + 2)
    p.op.pump(0.5)
    p.expect(p.is_block(x, y - 1, z + 2, "water"), "a rod opens a hole in the ice")


def forge(p):
    x, y, z = p.x0, p.fy, 2
    p.run(f"setblock {x} {y} {z} iron_block")
    p.run(f"setblock {x + 2} {y} {z} gold_block")
    p.hold("iron_pickaxe[damage=200]")
    p.run(f"give {p.name} iron_ingot 5")
    p.op.use_on(x, y, z)
    p.op.pump(0.5)
    r = p.run(f"data get entity {p.name} Inventory")
    got = p.xp("repairing")
    p.expect(got[1] > 0 and "200" not in "".join(re.findall(r"damage\"?: (\d+)", "".join(r))), f"the iron block repairs a pickaxe ({got}, {r})")
    n = p.lying("iron_ingot")
    p.expect(n == 4, f"for one ingot ({n} of 5 left)")

    # Enchanted: it asks first.
    p.hold("iron_pickaxe[damage=200,enchantments={efficiency:3}]")
    p.op.chat.clear()
    p.op.use_on(x, y, z)
    p.op.pump(0.5)
    p.expect(any("Click again" in l for l in p.op.chat), f"it asks before it risks enchantments ({p.op.chat})")
    p.op.chat.clear()
    p.op.use_on(x, y, z)
    p.op.pump(0.5)
    p.expect(any("nchantments" in l for l in p.op.chat), f"and a second click goes ahead ({p.op.chat})")

    p.tidy()
    p.level("salvage", 100)
    p.hold("diamond_chestplate[enchantments={protection:4}]")
    p.op.chat.clear()
    p.op.use_on(x + 2, y, z)
    p.op.pump(0.5)
    asked = p.heard()
    p.op.use_on(x + 2, y, z)
    p.op.pump(0.7)
    n = p.lying("diamond")
    b = p.lying("enchanted_book")
    got = p.xp("salvage")
    p.expect(any("Click again" in l for l in asked) and 4 <= n <= 8 and b == 1 and got[1] > 0, f"the gold block takes a chestplate apart ({n} diamonds, {b} book, {got})")
    # Things that are not gear are placed as always.
    p.hold("stone")
    p.op.use_on(x, y, z)
    p.op.pump(0.4)
    p.expect(p.is_block(x, y + 1, z, "stone"), "stone is still placed on the iron block")


def furnace(p):
    x, y, z = p.x0, p.fy, 2
    p.level("smelting", 100)
    p.run(f"setblock {x} {y} {z} furnace")
    p.empty_hand()
    p.op.use_on(x, y, z)
    p.op.pump(0.5)
    p.op.close()
    p.run(f"item replace block {x} {y} {z} container.0 with raw_iron 3")
    p.run(f"item replace block {x} {y} {z} container.1 with coal 1", 1.5)
    r = "".join(p.run(f"data get block {x} {y} {z}"))
    lit = re.search(r"lit_time_remaining: (\d+)", r)
    p.expect(lit and int(lit[1]) > 5000, f"Fuel Efficiency: coal burns longer ({lit and lit[1]} ticks left)")
    p.op.pump(32.0)
    r = "".join(p.run(f"data get block {x} {y} {z} Items"))
    got = p.xp("smelting")
    m = re.search(r"iron_ingot\"[^}]*count: (\d+)|count: (\d+)[^}]*iron_ingot", r)
    n = int(m[1] or m[2]) if m else 0
    p.expect(got[1] > 0 and n >= 3, f"smelting three iron teaches Smelting ({got}, {n} ingots)")


def brewing(p):
    x, y, z = p.x0, p.fy, 2
    p.level("alchemy", 100)
    p.run(f"setblock {x} {y} {z} brewing_stand")
    p.empty_hand()
    p.op.use_on(x, y, z)
    p.op.pump(0.5)
    p.op.close()
    for i in range(3):
        p.run(f"item replace block {x} {y} {z} container.{i} with potion[potion_contents={{potion:\"minecraft:water\"}}]")
    p.run(f"item replace block {x} {y} {z} container.3 with nether_wart 1")
    p.run(f"item replace block {x} {y} {z} container.4 with blaze_powder 2")
    t = time.time()
    done = False
    while time.time() - t < 21:
        if "awkward" in "".join(p.run(f"data get block {x} {y} {z} Items")):
            done = True
            break
        p.op.pump(0.5)
    took = time.time() - t
    p.op.pump(0.8)
    got = p.xp("alchemy")
    p.expect(done and took < 12, f"Catalysis: potions are done in {took:.1f}s instead of 20")
    p.expect(got[1] > 0, f"and teach Alchemy ({got})")
    # A carrot makes an awkward potion a Tonic of Haste, for those who know how.
    p.run(f"item replace block {x} {y} {z} container.3 with carrot 1")
    p.op.pump(7.0)
    r = "".join(p.run(f"data get block {x} {y} {z} Items"))
    p.expect(r.count('"flint:item": "skills:haste_tonic"') == 3, f"awkward potions and a carrot make three Tonics of Haste ({r[:300]})")
    p.level("alchemy", 0)
    p.run(f"item replace block {x} {y} {z} container.0 with potion[potion_contents={{potion:\"minecraft:awkward\"}}]")
    p.run(f"item replace block {x} {y} {z} container.3 with carrot 1", 1.5)
    p.expect(p.lying("carrot") == 1, "a beginner's stand gives the carrot back")
    r = p.run(f"give {p.name} skills:haste_tonic 1")
    p.expect(any("Gave" in l for l in r), f"tonics are items ({r})")
    p.tidy()
    p.hold("skills:haste_tonic")
    p.op.use_item(0, 0)
    p.op.pump(2.2)
    r = p.run(f"data get entity {p.name} active_effects")
    p.expect("haste" in "".join(r), f"and drinking one helps ({r})")


def screens(p):
    p.level("mining", 42)
    p.op.pk.clear()
    r = p.run("skills", 0.6)
    page = Page(p.op).look()
    p.expect(page.title == "Skills" and "Mining" in page.names(), f"/skills opens a screen ({r}, {page.title}, {page.names()})")
    page.pick("Mining")
    p.expect(page.title.startswith("Mining"), f"a click opens a skill's page ({page.title}, {page.names()})")
    page.pick("Back")
    p.expect(page.title == "Skills", f"and the way leads back ({page.title})")
    p.op.close()
    p.op.pump(0.2)
    r = p.run("skills stats")
    p.expect(any("Mining §a42" in l for l in r), f"/skills stats lists the levels ({r})")
    r = p.run("mctop mining")
    p.expect(any(p.name in l and "42" in l for l in r) or any("100" in l for l in r), f"/mctop mining ranks ({r})")
    r = p.run("mcrank")
    p.expect(any("Mining: §a#" in l for l in r), f"/mcrank tells the place ({r})")
    r = p.run(f"inspect {p.name.lower()}")
    p.expect(any("'s Skills" in l for l in r), f"/inspect ({r})")
    r = p.run("inspect Nobody_Here")
    p.expect(any("not found" in l for l in r), f"/inspect of a stranger says so ({r})")
    p.op.pk.clear()
    p.run(f"addskillxp {p.name} mining 100000", 0.8)
    said = [l for l in p.op.chat]
    p.expect(any("leveled up to" in l for l in said) and p.op.got(10), f"experience levels up and shows a bar ({said})")
    p.op.pump(4.0)
    p.expect(any(plugin_bot.boss(p.op)[-1][0] == 1 for _ in [0]) if p.op.got(10) else False, f"the bar goes again ({plugin_bot.boss(p.op)[-2:]})")
    p.op.pk.clear()
    p.run("skillboard", 0.6)
    s = plugin_bot.scores(p.op)
    p.expect(any("Mining" in str(x) for x in s), f"the sidebar shows levels ({s[:3]})")
    p.run("skillboard")
    s = plugin_bot.suggestions(p.op, "/mctop mi")
    p.expect(s and "mining" in s[1], f"names complete ({s})")
    r = p.run("skills reload")
    p.expect(any("reloaded" in l for l in r), f"/skills reload ({r})")
    r = p.run("setlevel Nobody_Here mining 3")
    p.expect(any("not found" in l for l in r), f"/setlevel of a stranger ({r})")
    r = p.run("xprate 1")
    p.expect(any("Event" in l for l in r), f"/xprate tells everyone ({r})")
    p.run("xprate reset")


def party(p):
    pal = plugin_bot.join("Sk_pal", sys.argv[4])
    p.run(f"tp Sk_pal {p.x0 + 2}.5 {p.fy} 0.5", 0.5)
    p.run("gamemode survival Sk_pal")
    r = p.run("party create Moles")
    p.expect(any("Created party" in l for l in r), f"a party starts ({r})")
    pal.chat.clear()
    p.run("party invite Sk_pal")
    pal.pump(0.4)
    said = list(pal.chat)
    r = list(pal.run("party accept", 0.5))
    p.expect(any("invited you" in l for l in said) and any("joined" in l for l in r), f"a friend is invited and joins ({said}, {r})")
    pal.chat.clear()
    p.run("p hello there")
    pal.pump(0.3)
    p.expect(any("hello there" in l for l in pal.chat), f"party chat arrives ({pal.chat})")
    p.hold("netherite_pickaxe[enchantments={efficiency:5}]")
    p.run(f"effect give {p.name} haste 600 1 true")
    p.run(f"setblock {p.x0} {p.fy} 2 iron_ore")
    p.dig(p.x0, p.fy, 2)
    pal.chat.clear()
    theirs = list(pal.run("mining", 0.5))
    mine = p.xp("mining")
    p.expect(mine[1] in (467, 468) and any("468" in l or "467" in l for l in theirs), f"experience is shared with a tenth extra ({mine}, {theirs})")
    # Friends do not hurt each other.
    p.run("gamerule pvp true")
    pal.pump(3.0)
    p.run("effect clear Sk_pal")
    pal.pump(0.5)
    h = getattr(pal, "health", 20.0)
    p.op.look_at(p.x0 + 2.5, p.fy + 1, 0.5)
    p.attack(pal.id)
    pal.pump(0.5)
    p.expect(getattr(pal, "health", 20.0) >= h, f"friendly fire is off ({h} to {getattr(pal, 'health', 20.0)})")
    r = p.run("ptp Sk_pal")
    pal.pump(0.2)
    pal.run("ptp accept", 0.5)
    p.op.pump(0.6)
    p.expect(abs(p.op.pos[0] - (p.x0 + 2.5)) < 0.6, f"/ptp teleports ({r}, {p.op.pos})")
    r = p.run("party kick Sk_pal", 0.5)
    r2 = p.run("party disband")
    p.expect(any("was kicked" in l for l in r) and any("disbanded" in l for l in r2), f"kick and disband ({r}, {r2})")


def duel(p):
    """Two players fight: what the skills do to players, on both sides."""
    foe = "Sk_foe"
    other = plugin_bot.join(foe, sys.argv[4])
    x, z = p.x0 + 0.5, 2.5
    p.run("gamerule pvp true")
    p.run(f"gamemode survival {foe}")
    p.run(f"tp {foe} {x} {p.fy} {z}", 0.5)
    other.pump(3.5)  # the moment after joining when nothing hurts

    bars = plugin_bot.bars

    def tough(on):
        for n in (foe, p.name):
            p.run(f"effect give {n} resistance 600 4 true" if on else f"effect clear {n}", 0.2)
        p.run(f"effect give {p.name} saturation 600 0 true", 0.2)
        p.run(f"effect give {foe} instant_health 1 5 true", 0.2)

    def gives(item):
        p.run(f"item replace entity {foe} weapon.mainhand with {item}", 0.2)

    def fight(times, done, before=None):
        """Hits the other up to some times, until it shows; how many hits it took."""
        for i in range(1, times + 1):
            if before:
                before()
            p.run(f"tp {foe} {x} {p.fy} {z}", 0.1)
            other.pk.clear()
            other.chat.clear()
            p.op.pk.clear()
            p.op.look_at(x, p.fy + 1, z)
            p.attack(other.id, 0.55)
            other.pump(0.1)
            if done():
                return i
        return 0

    def worn():
        for line in p.run(f"data get entity {foe} equipment.chest.components", 0.2):
            m = re.search(r"damage\W+(\d+)", line)
            if m:
                return int(m[1])
        return 0

    def life(name):
        for line in p.run(f"data get entity {name} Health", 0.2):
            m = re.search(r"data: ([\d.]+)", line)
            if m:
                return float(m[1])
        return 0.0

    def armed():
        return p.passed(f"if items entity {foe} weapon.mainhand stick")

    # Unarmed: Disarm, and the grip that stands against it.
    tough(True)
    p.empty_hand()
    p.level("unarmed", 100)
    n = fight(25, lambda: not armed(), lambda: gives("stick"))
    p.expect(n and any("disarmed" in c for c in other.chat), f"Disarm makes a player drop what they hold (hit {n}, {other.chat})")
    p.expect(p.lying("stick") > 0, "  and it lies on the ground")
    p.tidy()
    p.run(f"setlevel {foe} unarmed 100")
    gives("stick")
    n = fight(25, lambda: any("resisted being disarmed" in c for c in other.chat))
    p.expect(n and armed(), f"Iron Grip holds on (hit {n})")
    p.expect(p.xp("unarmed")[1] > 0, f"players teach too ({p.xp('unarmed')})")
    gives("air")

    # The other side: Dodge and Counter Attack.
    p.run(f"setlevel {foe} acrobatics 100")
    n = fight(40, lambda: any("dodge" in b for b in bars(other)))
    p.expect(n, f"Dodge (hit {n})")
    p.run(f"setlevel {foe} acrobatics 0")
    p.run(f"setlevel {foe} swords 100")
    gives("iron_sword")
    p.run(f"effect clear {p.name} resistance", 0.2)
    p.hold("iron_axe")
    n = fight(30, lambda: any("strike back" in b for b in bars(other)))
    p.expect(n and life(p.name) < 20, f"Counter Attack hurts the attacker (hit {n}, {life(p.name)} health)")
    gives("air")

    # Axes wear armor down: a hit now and then costs much more than the others.
    tough(True)
    p.level("axes", 100)
    p.hold("iron_axe")
    p.run(f"item replace entity {foe} armor.chest with netherite_chestplate", 0.2)
    wear = []

    def dented():
        wear.append(worn())
        steps = [b - a for a, b in zip([0] + wear, wear)]
        return max(steps) >= min(steps) + 8

    n = fight(30, dented)
    p.expect(n, f"Armor Impact ({wear})")
    p.run(f"item replace entity {foe} armor.chest with air", 0.2)

    # Swords: a player bleeds.
    tough(False)
    p.level("swords", 100)
    p.hold("wooden_sword")
    n = fight(12, lambda: any("bleeding" in b for b in bars(other)), lambda: p.run(f"effect give {foe} instant_health 1 5 true", 0.1))
    a = life(foe)
    p.op.pump(1.2)
    b = life(foe)
    p.expect(n and b < a, f"Rupture makes a player bleed (hit {n}, {a} to {b})")

    # Arrows: Daze, and hands that bat them away.
    tough(True)
    p.level("archery", 100)
    p.run(f"tp {foe} {x} {p.fy} 9.5", 0.2)

    def shoot(done):
        for i in range(1, 16):
            p.hold("bow")
            p.run(f"item replace entity {p.name} hotbar.3 with arrow 16", 0.1)
            p.run(f"tp {foe} {x} {p.fy} 9.5 0 0", 0.2)
            other.pump(0.1)
            other.pk.clear()
            yaw, pitch = p.op.look_at(x, p.fy + 1.4, 9.5)
            p.op.use_item(yaw, pitch)
            p.op.pump(1.1)
            p.op.send(41, vi(6) + javabot.pos_long(0, 0, 0) + bytes([0]) + vi(0))
            p.op.pump(0.6)
            other.pump(0.2)
            if done():
                return i
        return 0

    p.run(f"setlevel {foe} unarmed 0")
    n = shoot(lambda: any("dazed" in b for b in bars(other)))
    look = p.run(f"data get entity {foe} Rotation", 0.2)
    p.expect(n and any("90.0f]" in l for l in look), f"Daze (shot {n}, {look})")
    p.run(f"setlevel {foe} unarmed 100")
    n = shoot(lambda: any("bat the arrow" in b for b in bars(other)))
    p.expect(n, f"Arrow Deflect (shot {n})")

    # Death costs levels, and whoever killed takes some.
    p.level("mining", 10)
    p.run(f"setlevel {foe} mining 50")
    tough(False)
    p.hold("netherite_axe")
    n = fight(12, lambda: life(foe) == 0)
    p.op.pump(0.3)
    said = p.heard()
    other.pump(0.3)
    lost = [c for c in other.chat if "You lost" in c]
    p.expect(n and lost, f"dying costs levels ({lost})")
    theirs = [l for l in other.run("mining", 0.5) if "Level" in l]
    p.expect(any(re.search(r"Level (§a)?40\b", l) for l in theirs), f"  a tenth is gone and a tenth is taken ({theirs})")
    p.expect(p.xp("mining")[0] == 15, f"  the killer has it ({p.xp('mining')}, {said})")


def work(section, host, port, out, queue):
    p = None
    try:
        p = Play(section, host, port, out)
        globals()[section](p)
        queue.put((section, sum(p.results), len(p.results), None))
    except Exception as e:  # a section that breaks is a failure, not the end of the others
        import traceback

        traceback.print_exc()
        done = p.results if p else []
        queue.put((section, sum(done), len(done) + 1, repr(e)))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    chosen = sys.argv[5:] or SECTIONS
    queue = multiprocessing.Queue()
    jobs = [multiprocessing.Process(target=work, args=(s, host, port, out, queue)) for s in chosen]
    for j in jobs:
        j.start()
        time.sleep(0.15)
    got = [queue.get(timeout=240) for _ in jobs]
    for j in jobs:
        j.join()
    for section, ok, n, error in sorted(got):
        print(f"{section}: {ok}/{n}" + (f" broke off: {error}" if error else ""))
    sys.exit(0 if all(ok == n for _, ok, n, _ in got) else 1)


if __name__ == "__main__":
    main()
