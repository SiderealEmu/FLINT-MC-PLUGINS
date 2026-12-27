#!/usr/bin/env python3
"""End-to-end test of the Homegrown plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with homegrown.wasm in plugins/, beside it
seasons.wasm of tools/homegrown/fakesky (built there by itself; a stand-in that says on any topic what an operator types,
so that every season and storm comes when it is wanted), and ops.json naming FarmOp at level 4:

    python3 tools/homegrown_bot.py ops > <server folder>/ops.json
    python3 tools/homegrown_bot.py <flint tools folder> <host> <port> <outdir> [part...]

The parts are fields, houses and hands; each can run by itself on a fresh world, and so all at
once on three servers. Set spawn_protection = 0: the test builds near 0, 0.
"""

import hashlib
import json
import re
import sys
import uuid

if sys.argv[1] == "ops":
    h = bytearray(hashlib.md5(b"OfflinePlayer:FarmOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "FarmOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import vi  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
OWN = "lettuce strawberry onion rice flax tomato cucumber chili corn eggplant grape cabbage leek kale coffee".split()


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


class Farm:
    def __init__(self, out):
        self.op = op = join("FarmOp", out)
        op.pump(2)
        for line in ("gamerule spawn_mobs false", "difficulty peaceful", "gamemode survival", "clear", "time set noon", "gamerule advance_time false", "gamerule advance_weather false",
                     "gamerule random_tick_speed 0", "tp FarmOp 0.5 ~ 0.5 0 0"):
            op.run(line, 0.25)
        self.fy = int(round(op.pos[1]))
        self.cmd(f"fill -30 {self.fy} -30 30 {self.fy + 12} 0 air", f"fill -30 {self.fy} 1 30 {self.fy + 12} 30 air")

    def cmd(self, *lines):
        r = ""
        for line in lines:
            r = "".join(self.op.run(line, 0.15))
        return r

    def ok(self, test):
        return "passed" in "".join(self.op.run(f"execute {test}", 0.25)).lower()

    def put(self, x, y, z, block):
        self.cmd(f"setblock {x} {self.fy + y} {z} {block}")

    def at(self, x, y, z, block):
        return self.ok(f"if block {x} {self.fy + y} {z} {block}")

    def ages(self, block, z, xs):
        """How old the plants in a row are."""
        got = []
        for x in xs:
            r = next((n for n in range(8) if self.at(x, 0, z, f"{block}[age={n}]")), None)
            got.append(r)
        return got

    def season(self, name, *biomes):
        told = json.dumps({"season": name, "progress": 0.5, "day": 3, "days": 7, "biomes": list(biomes or ["minecraft:plains"])}, separators=(",", ":"))
        self.cmd(f"tell_plugins seasons:now {told}")

    def storm(self, kind=None):
        told = [{"id": 1, "kind": kind, "dimension": "minecraft:overworld", "x": 0, "z": 0, "radius": 200, "strength": 1}] if kind else []
        self.cmd(f"tell_plugins tempest:storms {json.dumps(told, separators=(',', ':'))}")

    def grow(self, secs, speed=1500):
        self.cmd(f"gamerule random_tick_speed {speed}")
        self.op.pump(secs)
        self.cmd("gamerule random_tick_speed 0")

    def field(self, z, xs=range(0, 8)):
        """A row of wet farmland with water along it."""
        xs = list(xs)
        self.cmd(f"fill {xs[0]} {self.fy - 1} {z} {xs[-1]} {self.fy - 1} {z} farmland[moisture=7]", f"fill {xs[0]} {self.fy - 1} {z + 1} {xs[-1]} {self.fy - 1} {z + 1} water")

    def stand(self, x, z, yaw=0, pitch=30):
        self.cmd(f"tp FarmOp {x} {self.fy} {z} {yaw} {pitch}")
        self.op.rot = [yaw, pitch]
        self.op.look(yaw, pitch)
        self.op.move(x, self.fy, z)
        self.op.pump(0.2)

    def hold(self, item="air"):
        self.cmd("clear", f"item replace entity FarmOp hotbar.0 with {item}")
        self.op.pump(0.2)

    def click(self, x, y, z, face=1, wait=0.6):
        self.op.pk.clear()
        self.op.chat.clear()
        self.op.use_on(x, self.fy + y, z, face)
        self.op.pump(wait)
        self.said = [re.sub("§.", "", t) for t in self.op.chat]

    def words(self):
        """The page on the screen, and what the action bar and chat said to the last click."""
        p = Page(self.op).look()
        return " | ".join([p.title, p.body, *p.names(), *self.bar()])

    def bar(self):
        return self.said

    def has(self, item):
        m = re.search(r"Found (\d+)", "".join(self.op.run(f"clear FarmOp {item} 0", 0.25)))
        return int(m[1]) if m else 0

    def lying(self, item):
        """How many of an item lie around, in all. (An item of a plugin says in its data what it is.)"""
        what = f'{{Item:{{components:{{"minecraft:custom_data":{{"flint:item":"{item}"}}}}}}}}'
        return sum(int(m) for m in re.findall(r"data: (\d+)", " ".join(self.op.run(f"execute as @e[type=item,nbt={what}] run data get entity @s Item.count", 0.4))))

    def sweep(self):
        self.cmd("kill @e[type=item]", "clear")


def fields(f):
    f.season("summer")
    f.field(4, range(0, 15))
    for x, c in enumerate(OWN):
        f.put(x, 0, 4, f"homegrown:{c}_seeds[age=0]")
    f.field(7)
    f.cmd(f"fill 0 {f.fy} 7 7 {f.fy} 7 wheat[age=0]")
    f.field(10)
    f.cmd(f"fill 0 {f.fy} 10 7 {f.fy} 10 carrots[age=0]")
    f.grow(9)
    ages = {c: f.ages(f"homegrown:{c}_seeds", 4, [x])[0] for x, c in enumerate(OWN)}
    summer = {"onion", "rice", "flax", "tomato", "cucumber", "chili", "corn", "eggplant"}
    expect(all((ages[c] or 0) >= 1 if c in summer else ages[c] == 0 for c in OWN), f"in summer the summer crops grow and the others wait ({ages})")
    wheat, carrots = f.ages("wheat", 7, range(8)), f.ages("carrots", 10, range(8))
    expect(sum(wheat) > 20 and sum(carrots) == 0, f"wheat grows in summer, carrots wait ({wheat}, {carrots})")
    f.season("autumn")
    f.grow(5)
    carrots = f.ages("carrots", 10, range(8))
    expect(sum(carrots) > 10, f"in autumn they grow ({carrots})")

    # A biome that has no seasons goes by its climate, whatever the season is elsewhere.
    f.season("winter", "minecraft:snowy_plains")
    f.cmd(f"fill 0 {f.fy} 7 7 {f.fy} 7 homegrown:tomato_seeds[age=0]", f"fill 0 {f.fy} 10 7 {f.fy} 10 homegrown:kale_seeds[age=0]")
    f.grow(5)
    tomatoes, kale = f.ages("homegrown:tomato_seeds", 7, range(8)), f.ages("homegrown:kale_seeds", 10, range(8))
    expect(None not in tomatoes and sum(tomatoes) > 6 and sum(kale) == 0, f"land without seasons goes by its climate ({tomatoes}, {kale})")

    # A melon's stem bears in summer only.
    f.cmd(f"fill 0 {f.fy - 1} 13 7 {f.fy - 1} 13 dirt")
    f.field(14)
    f.cmd(f"fill 0 {f.fy} 14 7 {f.fy} 14 melon_stem[age=7]")
    f.season("spring")
    f.grow(4)
    none = [x for x in range(8) if f.at(x, 0, 13, "melon")]
    f.season("summer")
    f.grow(6)
    some = [x for x in range(8) if f.at(x, 0, 13, "melon")]
    expect(not none and some, f"melons come in summer, not in spring ({none}, {some})")

    # Dry ground.
    f.cmd(f"fill 0 {f.fy - 1} 8 7 {f.fy - 1} 8 dirt", f"fill 0 {f.fy - 1} 7 7 {f.fy - 1} 7 farmland[moisture=0]")
    f.cmd(f"fill -30 {f.fy - 1} 9 30 {f.fy - 1} 15 dirt", f"fill -30 {f.fy - 1} 1 30 {f.fy - 1} 6 dirt", f"fill 0 {f.fy} 4 14 {f.fy} 14 air")
    f.cmd(f"fill 0 {f.fy} 7 7 {f.fy} 7 homegrown:rice_seeds[age=0]", f"fill 0 {f.fy - 1} 7 7 {f.fy - 1} 7 farmland[moisture=0]")
    f.grow(5)
    dry = f.ages("homegrown:rice_seeds", 7, range(8))
    # With a sprinkler that has water, hung up over the field.
    f.put(3, 2, 8, "homegrown:sprinkler")
    f.op.pump(11)
    still = f.at(3, -1, 7, "farmland[moisture=0]")
    f.put(3, 2, 9, "glass"); f.put(4, 2, 8, "water_cauldron[level=3]")
    f.op.pump(11)
    wet = [f.at(x, -1, 7, "farmland[moisture=7]") for x in (0, 3, 7)]
    f.grow(5)
    watered = f.ages("homegrown:rice_seeds", 7, range(8))
    expect(sum(dry) == 0 and still and all(wet) and sum(watered) > 4, f"rice wants wet ground, and a sprinkler with water makes it ({dry}, {still}, {wet}, {watered})")

    # Frost and hail. (Nothing dies in the first minute after the start.)
    f.op.pump(max(0, 62 - f.age()))
    f.field(4)
    f.cmd(f"fill 0 {f.fy} 4 7 {f.fy} 4 homegrown:tomato_seeds[age=1]", f"fill 0 {f.fy} 7 7 {f.fy} 7 homegrown:onion_seeds[age=1]")
    f.storm("hail")
    f.grow(15)  # each may live through several tries
    dead = [x for x in range(8) if f.at(x, 0, 4, "homegrown:withered_crop")]
    onions = f.ages("homegrown:onion_seeds", 7, range(8))
    expect(len(dead) >= 6 and onions == [1] * 8, f"hail kills tomatoes, onions only wait ({dead}, {onions})")
    f.storm()
    f.sweep()
    if dead:
        f.stand(dead[0] + 0.5, 2.5)
        f.op.dig(dead[0], f.fy, 4)
        f.op.pump(1.5)
        n = f.lying("homegrown:tomato_seeds") + f.has("homegrown:tomato_seeds")
        expect(n == 1, f"a withered plant gives its seed back ({n})")
    f.season("winter")
    f.cmd(f"fill 0 {f.fy} 4 7 {f.fy} 4 homegrown:corn_seeds[age=1]", f"fill 0 {f.fy + 4} 4 7 {f.fy + 4} 4 glass", f"fill 0 {f.fy} 7 7 {f.fy} 7 homegrown:corn_seeds[age=1]")
    f.grow(8)
    dead = [sum(f.at(x, 0, z, "homegrown:withered_crop") for x in range(8)) for z in (4, 7)]
    expect(dead[0] == 0 and dead[1] >= 6, f"frost kills corn under the open sky, not under glass ({dead})")

    # Without the plugin that makes the seasons there are none.
    f.cmd(f"fill 0 {f.fy + 4} 4 7 {f.fy + 4} 4 air", f"fill 0 {f.fy} 4 7 {f.fy} 4 homegrown:corn_seeds[age=0]", "plugins off seasons")
    f.op.pump(1.5)
    f.grow(6)
    corn = f.ages("homegrown:corn_seeds", 4, range(8))
    expect(None not in corn and sum(corn) > 6, f"without seasons corn grows in mild land ({corn})")


def houses(f):
    y = f.fy
    f.season("winter")
    # Seven by seven with five by five inside, three high.
    f.cmd(f"fill 0 {y} 4 6 {y + 3} 10 oak_planks", f"fill 1 {y} 5 5 {y + 2} 9 air", f"fill 1 {y + 3} 5 5 {y + 3} 9 glass")
    f.put(3, 0, 4, "oak_door[half=lower,facing=south]"); f.put(3, 1, 4, "oak_door[half=upper,facing=south]")
    f.cmd(f"fill 1 {y - 1} 6 5 {y - 1} 6 farmland[moisture=7]", f"fill 1 {y - 1} 7 5 {y - 1} 7 water")
    for x, c in enumerate(["tomato", "corn", "coffee", "grape", "kale"], 1):
        f.put(x, 0, 6, f"homegrown:{c}_seeds[age=0]")
    f.put(1, 0, 9, "homegrown:weather_glass")
    f.op.pump(1.5)
    glass = lambda s: f.at(1, 0, 9, f"homegrown:weather_glass[shows={s}]")
    expect(glass("mild"), "a closed room with a glass roof is a greenhouse")
    f.grow(8)
    ages = [f.ages(f"homegrown:{c}_seeds", 6, [x])[0] for x, c in enumerate(["tomato", "corn", "coffee", "grape", "kale"], 1)]
    expect(all(a for i, a in enumerate(ages) if i != 2) and ages[2] == 0, f"everything grows in it in winter, but coffee wants a fire ({ages})")
    f.put(5, 0, 9, "campfire[lit=true]")
    f.stand(2.5, 8.5, 90)
    f.click(1, 0, 9, 5)
    said = f.words()
    expect(glass("warm") and "warm" in said and "Fire: yes" in said, f"a campfire warms it, and a click says so ({said[:300]})")
    f.cmd(f"fill 1 {y + 4} 5 5 {y + 4} 9 snow")
    f.op.pump(1)
    dark = f.ok(f"unless block 3 {y + 4} 7 air")
    f.click(1, 0, 9, 5)
    f.op.pump(1.5)
    expect(dark and glass("warm") and not any(f.at(x, 4, z, "snow") for x in (1, 3, 5) for z in (5, 9)), "snow on its roof melts")
    f.grow(7)
    expect((f.ages("homegrown:coffee_seeds", 6, [3])[0] or 0) > 0, "then coffee grows too")

    # A player breaks a pane.
    f.stand(3.5, 8.5, 0, -90)
    f.cmd("gamemode creative")
    f.op.dig(3, y + 3, 8)
    f.op.pump(1.5)
    f.cmd("gamemode survival")
    expect(glass("nothing"), "without one pane it is none any more")
    f.stand(2.5, 8.5, 90)
    f.click(1, 0, 9, 5)
    said = f.words()
    expect(f"3 {y + 3} 8" in said, f"and it says where it is open ({said[:300]})")
    f.put(3, 3, 8, "oak_trapdoor[open=false]")
    f.click(1, 0, 9, 5)
    expect(glass("warm"), "a trapdoor closes it")
    f.cmd(f"fill 1 {y + 3} 5 5 {y + 3} 7 stone")
    f.click(1, 0, 9, 5)
    said = f.words()
    expect(glass("nothing") and "% of the ceiling" in said, f"too little glass is not enough ({said[:200]})")
    f.cmd(f"fill 1 {y + 3} 5 5 {y + 3} 9 glass", f"fill 0 {y + 6} 4 6 {y + 6} 10 stone")
    f.op.pump(1)
    f.click(1, 0, 9, 5)
    print("  roofed over:", f.words()[:200])
    f.cmd(f"fill -8 {y + 6} -4 14 {y + 6} 18 stone")
    f.op.pump(2)
    f.click(1, 0, 9, 5)
    said = f.words()
    expect(glass("nothing") and "daylight" in said, f"and it needs the sky ({said[:200]})")
    f.cmd(f"fill -8 {y + 6} -4 14 {y + 6} 18 air")
    f.op.pump(1)
    f.click(1, 0, 9, 5)
    expect(glass("warm"), "which it gets back")

    # A large one, beyond the first look.
    f.cmd(f"fill -28 {y} -28 4 {y + 5} -8 glass", f"fill -27 {y} -27 3 {y + 4} -9 air")
    f.put(-12, 0, -18, "homegrown:weather_glass")
    f.op.pump(1.5)
    expect(f.at(-12, 0, -18, "homegrown:weather_glass[shows=mild]"), "a large one of glass works as well")

    # It is still one after a reload.
    f.cmd("plugins reload homegrown")
    f.op.pump(2.5)
    f.season("winter")
    f.cmd(f"fill 1 {y} 6 5 {y} 6 homegrown:grape_seeds[age=0]")
    f.grow(6)
    ages = f.ages("homegrown:grape_seeds", 6, range(1, 6))
    expect(None not in ages and sum(ages) > 3, f"after a reload it goes on ({ages})")


def hands(f):
    y = f.fy
    f.season("summer")
    f.field(4)
    # Planting.
    f.stand(1.5, 2.5)
    f.hold("homegrown:tomato_seeds 5")
    f.click(1, -1, 4)
    expect(f.at(1, 0, 4, "homegrown:tomato_seeds[age=0]") and f.has("homegrown:tomato_seeds") == 4, f"seeds are planted in farmland ({f.has('homegrown:tomato_seeds')} left)")
    f.click(1, -1, 3)
    expect(f.at(1, 0, 3, "air"), "not in grass or dirt")
    f.hold("homegrown:kale_seeds 5")
    f.click(2, -1, 4)
    expect(f.at(2, 0, 4, "homegrown:kale_seeds") and any("Kale rests in summer" in t for t in f.bar()), f"planted out of season they say so ({f.bar()})")
    f.hold("bone_meal 5")
    f.click(2, 0, 4)
    expect(f.at(2, 0, 4, "homegrown:kale_seeds[age=0]") and f.has("bone_meal") == 5 and any("Kale" in t for t in f.bar()), f"and no bone meal helps ({f.bar()})")
    f.click(1, 0, 4)
    expect(not f.at(1, 0, 4, "homegrown:tomato_seeds[age=0]") and f.has("bone_meal") == 4, "in season it does")

    # Picking.
    f.sweep()
    f.put(1, 0, 4, "homegrown:tomato_seeds[age=3]"); f.put(2, 0, 4, "homegrown:corn_seeds[age=3]"); f.put(3, 0, 4, "homegrown:corn_seeds[age=2]")
    f.click(1, 0, 4, wait=1.0)
    n = f.lying("homegrown:tomato") + f.has("homegrown:tomato")
    expect(f.at(1, 0, 4, "homegrown:tomato_seeds[age=1]") and 2 <= n <= 3, f"tomatoes are picked and bear again ({n})")
    f.click(2, 0, 4, wait=1.0)
    n, s = f.lying("homegrown:corn") + f.has("homegrown:corn"), f.lying("homegrown:corn_seeds") + f.has("homegrown:corn_seeds")
    expect(f.at(2, 0, 4, "homegrown:corn_seeds[age=0]") and 2 <= n <= 3, f"corn is harvested and planted again ({n}, {s} seeds left)")
    f.click(3, 0, 4)
    expect(f.at(3, 0, 4, "homegrown:corn_seeds[age=2]"), "what is not ripe stays")

    # The game sends such a click a second time, for what is in the hand. A clock's beat later it is a new one.
    f.hold("minecraft:snowball 3")
    f.put(1, 0, 4, "homegrown:tomato_seeds[age=3]")
    f.op.pump(0.8)
    f.op.use_on(1, y, 4)
    f.op.use_item(0, 60)
    f.op.pump(1.5)
    expect(f.at(1, 0, 4, "homegrown:tomato_seeds[age=1]") and f.has("snowball") == 3, f"whoever picks does not throw what they hold as well ({f.has('snowball')})")
    f.op.use_item(0, 60)
    f.op.pump(0.6)
    expect(f.has("snowball") == 2, f"but can throw it after that ({f.has('snowball')})")

    # The soil.
    f.sweep()
    counts = []
    for _ in range(5):
        f.put(5, 0, 4, "homegrown:cucumber_seeds[age=3]")
        f.stand(5.5, 2.5)
        f.click(5, 0, 4, wait=0.9)
        counts.append(f.lying("homegrown:cucumber") + f.has("homegrown:cucumber"))
        tired = f.bar()
        f.sweep()
    expect(any("tired" in t for t in tired), f"the same crop over and over tires the soil ({counts}, {tired})")
    f.hold("homegrown:compost 3")
    f.click(5, -1, 4, wait=0.6)
    fed = f.bar()
    f.click(5, 0, 4)
    expect(f.has("homegrown:compost") == 2 and any("good as new" in t for t in fed) and any("plenty" in t for t in f.bar()), f"compost makes it new, once ({fed}, {f.bar()}, {f.has('homegrown:compost')})")
    f.sweep()
    f.put(5, 0, 4, "homegrown:cucumber_seeds[age=3]")
    f.click(5, 0, 4, wait=0.9)
    n = f.lying("homegrown:cucumber") + f.has("homegrown:cucumber")
    expect(2 <= n <= 4 and not any("tired" in t for t in f.bar()), f"and gives one more ({n})")

    # The almanac.
    f.hold("homegrown:almanac")
    f.click(5, 0, 4)
    said = f.words()
    expect("Cucumbers" in said and "Season: summer" in said and "compost" in said, f"the almanac tells of a plant ({said[:500]})")
    f.op.pk.clear()
    f.op.use_item(0, -60)
    f.op.pump(0.8)
    page = Page(f.op).look()
    names = page.names()
    expect(all(any(c in n for n in names) for c in ("Lettuce", "Corn", "Coffee")), f"in the air it opens ({names})")
    page.pick("Corn")
    f.op.pump(0.5)
    said = f.words()
    expect("Corn" in said and "summer and autumn" in said, f"a crop has its page ({said[:300]})")
    for tab, word in (("Back", "Lettuce"), ("The game's crops", "Wheat"), ("Greenhouses", "Weather Glass"), ("Soil and water", "Sprinkler")):
        page = Page(f.op).look()
        f.op.pk.clear()
        page.pick(tab)
        f.op.pump(0.5)
        said = f.words()
        expect(word in said, f"{tab} ({said[:160]})")
    f.op.close()

    # Eating, and what grass and traders have.
    f.sweep()
    f.cmd("gamerule random_tick_speed 0")
    f.hold("minecraft:stick")
    f.cmd(f"fill -20 {y - 1} 3 -5 {y - 1} 20 grass_block", f"fill -20 {y} 3 -5 {y} 20 short_grass")
    f.stand(-10.5, 1.5)
    for i in range(70):
        x, z = -20 + i % 14, 3 + i // 14
        f.cmd(f"tp FarmOp {x + 0.5} {y} {z - 1.5}")
        f.op.dig(x, y, z)
        f.op.pump(0.03)
    f.op.pump(1)
    seeds = sum(f.lying(f"homegrown:{c}_seeds") + f.has(f"homegrown:{c}_seeds") for c in OWN)
    expect(1 <= seeds <= 16, f"grass has seeds now and then ({seeds} of 70)")
    f.sweep()
    f.stand(0.5, 0.5)
    f.cmd(f"summon wandering_trader 0.5 {y} 2.5 {{NoAI:1b,Tags:[t]}}")
    f.op.pump(0.5)
    r = f.cmd("data get entity @e[type=wandering_trader,limit=1] UUID")
    ints = [int(v) for v in re.findall(r"-?\d+", r.split("I;")[-1])][:4]
    eid = SHOWN.get(b"".join(v.to_bytes(4, "big", signed=True) for v in ints))
    if eid is not None:
        f.op.send(26, vi(eid) + vi(0) + b"\0" + b"\0")
        f.op.pump(0.8)
    offers = f.cmd("data get entity @e[type=wandering_trader,limit=1] Offers")
    n = len(re.findall(r'"homegrown:\w+_seeds"', offers))
    expect(n >= 3 and "wheat_seeds" not in offers.split("homegrown")[0][-3:], f"a wandering trader sells seeds ({n})")
    f.op.close()

    # Recipes and dishes: the game must know them all.
    f.cmd("clear")
    wrong = [i for i in ("compost", "almanac", "weather_glass", "sprinkler", "greenhouse_glass", "pizza", "coffee", "string") if "nknown" in f.cmd(f"recipe give FarmOp homegrown:{i}") or "No recipe" in "".join(f.op.chat[-2:])]
    expect(not wrong, f"the recipes are there ({wrong})")
    f.cmd("difficulty easy", "effect give FarmOp hunger 5 200")
    f.op.pump(5)
    f.hold("homegrown:garden_salad")
    f.op.use_item(0, 0)
    f.op.pump(2.4)
    expect(f.has("homegrown:garden_salad") == 0, "a dish can be eaten")


SHOWN = {}


def main():
    import time

    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    from javabot import rvi
    from plugin_bot import Bot

    before = Bot.on_packet

    def on_packet(bot, pid, data):
        if pid == 1 and bot.state == "play" and len(data) > 40:
            eid, j = rvi(data, 0)
            SHOWN[bytes(data[j : j + 16])] = eid
        return before(bot, pid, data)

    Bot.on_packet = on_packet
    started = time.time()
    f = Farm(out)
    f.age = lambda: time.time() - started
    for part in (fields, houses, hands):
        if not sys.argv[5:] or part.__name__ in sys.argv[5:]:
            print("==", part.__name__)
            part(f)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


if __name__ == "__main__":
    main()
