#!/usr/bin/env python3
"""Test of what the creatures of Unique Mobs do (spiders, creepers, the dead and the Dread Weaver),
with Flint's own scripted Java client. The server is set up as for tools/uniquemobs_bot.py:

    python3 tools/uniquemobs_beasts_bot.py <flint tools folder> <host> <port> <outdir> [parts]

Parts, with commas: spiders creepers dead tricks giant. Each builds its own hall on a flat world.
"""

import re
import sys

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
Y = -60  # the ground of a flat world


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


class Game:
    def __init__(self, op):
        self.op = op

    def run(self, line, wait=0.1):
        return list(self.op.run(line, wait))

    def say(self, line, wait=0.2):
        return " ".join(self.run(line, wait))

    def is_so(self, test, wait=0.15):
        return "passed" in self.say(f"execute if {test}", wait)

    def until(self, secs, what, step=0.25):
        """Waits for something to be so; gives whether it was."""
        for _ in range(int(secs / step)):
            if what():
                return True
            self.op.pump(step - 0.15)
        return False

    def data(self, mob, path):
        return self.say(f"data get entity @e[type={mob},limit=1,sort=nearest] {path}", 0.25)

    def y(self, mob):
        found = re.findall(r"(-?[\d.]+)d", self.data(mob, "Pos"))
        return float(found[1]) if len(found) == 3 else None

    def does(self, secs, state):
        """Whether one of the creatures comes to do this."""
        return self.until(secs, lambda: state in self.say("uniquemobs creatures", 0.15))

    def fresh(self, x, z, ground="grass_block", roof=0):
        """A clean field round the bot, in survival and healthy, with a roof so high or none."""
        self.run("uniquemobs clear")
        for _ in range(2):
            self.run("kill @e[type=!player]")
        self.run("gamemode creative @s")
        self.run(f"tp @s {x}.5 {Y} {z}.5 0 0", 0.8)
        self.run(f"fill {x - 12} {Y - 1} {z - 12} {x + 12} {Y - 1} {z + 12} minecraft:{ground}")
        self.run(f"fill {x - 12} {Y - 2} {z - 12} {x + 12} {Y - 2} {z + 12} minecraft:stone")
        self.run(f"fill {x - 12} {Y} {z - 12} {x + 12} {Y + 14} {z + 12} minecraft:air")
        if roof:
            self.run(f"fill {x - 12} {Y + roof} {z - 12} {x + 12} {Y + roof} {z + 12} minecraft:stone")
        self.heal()

    def heal(self):
        self.run("effect clear @s")
        self.run("effect give @s minecraft:instant_health 1 10 true")

    def effects(self):
        return self.say("data get entity @s active_effects", 0.2)

    def survive(self):
        self.run("gamemode survival @s", 0.2)


def spiders(g):
    # Up a wall, to somebody on top.
    g.fresh(0, 0)
    g.run(f"fill -4 {Y} 4 4 {Y + 6} 8 minecraft:stone")
    g.run("effect give @s minecraft:resistance 60 4 true")
    g.run(f"tp @s 0.5 {Y + 7} 4.6", 0.3)
    g.survive()
    g.run(f"summon uniquemobs:mosscrawler 0.5 {Y} 0.5")
    expect(g.until(10, lambda: (g.y("uniquemobs:mosscrawler") or Y) > Y + 6), "a spider climbs a wall to who stands on top")

    for kind, effect in (("mosscrawler", "poison"), ("rimecrawler", "slowness"), ("glowspinner", "slowness")):
        g.fresh(0, 0)
        g.run(f"summon uniquemobs:{kind} 8.5 {Y} 0.5 {{Tags:[\"far\"],attributes:[{{id:\"minecraft:movement_speed\",base:0.0d}}]}}")
        g.survive()
        webbed = lambda: kind != "glowspinner" or g.is_so("entity @e[type=block_display]")
        expect(g.until(14, lambda: effect in g.effects() and webbed()), f"{kind} spits from afar: {effect}")

    # In wait on the ceiling, then down on who walks under it.
    g.fresh(0, 0, "stone", 8)
    r = g.say("uniquemobs creature glowspinner hide")
    high = g.y("uniquemobs:glowspinner")
    expect("lies in wait" in r and high and high > Y + 6.5, "a spider hides on the ceiling")
    g.run(f"tp @s 9.5 {Y} -9.5", 0.3)
    g.survive()
    g.op.pump(1.5)
    expect("Hides" in g.say("uniquemobs creatures"), "it stays there while nobody comes near")
    g.run(f"tp @s 0.5 {Y} 1.5", 0.2)
    expect(g.until(8, lambda: (g.y("uniquemobs:glowspinner") or 0) < Y + 1), "and comes down on who walks under it")
    expect(g.until(8, lambda: "Free" in g.say("uniquemobs creatures")) and "NoAI: 1b" not in g.data("uniquemobs:glowspinner", ""), "then it fights on the ground like any spider")

    # Up to the ceiling by itself.
    g.fresh(0, 0, "stone", 8)
    g.run("effect give @s minecraft:resistance 60 4 true")
    g.run(f"summon uniquemobs:mosscrawler 7.5 {Y} 0.5 {{attributes:[{{id:\"minecraft:movement_speed\",base:0.02d}}]}}")
    g.survive()
    expect(g.does(40, "Aloft"), "a spider goes up to the ceiling in a fight")

    # Under the sand.
    g.fresh(0, 0, "sand")
    g.run(f"summon uniquemobs:dunestalker 9.5 {Y} 0.5")
    g.survive()
    dug = g.does(8, "Dug")
    expect(dug and g.until(5, lambda: g.op.health < 19), "a dune stalker digs itself in and comes up under who stands still")


def creepers(g):
    for kind, wants in (("bramblefuse", "poison"), ("rimefuse", "slowness")):
        g.fresh(30, 0)
        g.run("effect give @s minecraft:resistance 60 3 true")
        g.survive()
        g.run(f"summon uniquemobs:{kind} 32.5 {Y} 0.5 {{ignited:1b}}")
        expect(g.until(5, lambda: wants in g.effects()), f"{kind} goes off: {wants}")
    g.fresh(30, 0)
    g.run("effect give @s minecraft:resistance 60 3 true")
    g.survive()
    g.run(f"summon uniquemobs:emberfuse 34.5 {Y} 0.5 {{ignited:1b}}")
    g.op.pump(2.0)
    fire = lambda: any(int(n) > 0 for n in re.findall(r"data: (-?\d+)s", g.say("data get entity @s Fire", 0.2)))
    expect(g.until(5, fire), "emberfuse leaves ground that sets fire to who stands in it")
    g.fresh(30, 0)
    g.run("effect give @s minecraft:resistance 60 3 true")
    g.survive()
    g.run(f"summon uniquemobs:stormfuse 33.5 {Y} 0.5 {{ignited:1b}}")
    expect(g.until(5, lambda: g.is_so("entity @e[type=lightning_bolt]", 0.12), 0.16), "stormfuse has lightning follow")
    g.fresh(30, 0)
    g.run(f"summon uniquemobs:splitfuse 34.5 {Y} 0.5 {{ignited:1b}}")
    expect(g.until(5, lambda: "count: 3" in g.say("execute if entity @e[type=uniquemobs:fuseling]").lower()), "splitfuse leaves three fuselings")
    # As the game's own creepers: the fuse is lit by who comes near.
    g.fresh(30, 0)
    g.run("effect give @s minecraft:resistance 60 3 true")
    g.run(f"summon uniquemobs:rimefuse 35.5 {Y} 0.5")
    g.survive()
    expect(g.until(12, lambda: not g.is_so("entity @e[type=uniquemobs:rimefuse]")), "a creeper walks up to somebody and goes off")
    g.fresh(30, 0)
    r = g.say("uniquemobs creature bramblefuse hide")
    g.run(f"tp @s 30.5 {Y} -9.5", 0.3)
    g.survive()
    g.op.pump(1.0)
    still = "Hides" in g.say("uniquemobs creatures")
    g.run(f"tp @s 30.5 {Y} -0.5", 0.3)
    expect("lies in wait" in r and still and g.until(5, lambda: "Hides" not in g.say("uniquemobs creatures")), "a bramblefuse stands as a bush until somebody comes near")


def dead(g):
    g.fresh(60, 0)
    r = g.say("uniquemobs creature gravecrawl hide")
    g.run(f"tp @s 60.5 {Y} -9.5", 0.3)
    g.survive()
    g.op.pump(1.0)
    still = "Hides" in g.say("uniquemobs creatures")
    g.run(f"tp @s 60.5 {Y} 1.5", 0.3)
    expect("lies in wait" in r and still and g.does(4, "Rises"), "a grave crawler comes out of the ground at who walks over it")
    expect(g.until(8, lambda: g.op.health < 20 and "slowness" in g.effects()), "it bites and holds on")

    g.fresh(60, 0)
    g.run(f"summon uniquemobs:rattler 64.5 {Y} 0.5")
    kill = "damage @e[type=uniquemobs:rattler,limit=1] 50 minecraft:player_attack by @s"
    g.run(kill, 0.4)
    heap = "Heap" in g.say("uniquemobs creatures")
    expect(heap and g.is_so("entity @e[type=uniquemobs:rattler]"), "a rattler falls into a heap of bones")
    expect(g.does(8, "Free"), "and gets up again")
    g.run(kill, 0.4)
    g.run(kill, 1.5)
    expect(not g.is_so("entity @e[type=uniquemobs:rattler]"), "who breaks the heap is rid of it")


def tricks(g):
    """Ordinary zombies and skeletons, one in four of whom knows something (by its UUID)."""
    for mob, distance, wants in (("zombie", 6, {"Howler", "Lunger"}), ("skeleton", 8, {"Volley", "Skirmisher"})):
        g.fresh(90, 0)
        g.run("effect give @s minecraft:resistance 60 4 true")
        for i in range(24):
            g.run(f"summon minecraft:{mob} {90 + distance}.5 {Y} {i // 3 - 4}.5", 0.05)
        g.survive()
        known = set()
        g.until(6, lambda: known.update(re.findall(r"Howler|Lunger|Volley|Skirmisher", g.say("uniquemobs creatures"))) or known == wants)
        expect(known == wants, f"some of the {mob}s know a trick: {', '.join(sorted(known))}")


def giant(g):
    kind = "uniquemobs:dreadweaver"
    it = f"@e[type={kind},limit=1]"
    doing = lambda: " ".join(re.findall(r"It (\w+) just", g.say("uniquemobs list", 0.15)))
    does = lambda secs, what: g.until(secs, lambda: doing() in what)

    g.fresh(120, 0, "stone", 11)
    g.run("effect give @s minecraft:resistance 600 3 true")
    g.run("effect give @s minecraft:regeneration 600 4 true")
    r = g.say(f"summon {kind} 120.5 {Y} 9.5", 0.6)
    expect("Summoned" in r and "Dread Weaver" in g.say("uniquemobs list"), "the giant is a mini-boss, however it comes")
    g.survive()
    seen = set()
    for _ in range(170):
        seen.add(doing())
        if {"webs", "aloft", "braces", "falls"} <= seen or {"webs", "aloft", "braces", "stays"} <= seen:
            break
        g.op.pump(0.05)
    print("seen:", sorted(seen))
    expect({"webs", "aloft"} <= seen, "it throws webs and goes up to the ceiling")
    # Its young.
    for share in (0.55, 0.2):
        g.run("kill @e[type=uniquemobs:weaverling]")
        most = float(re.search(r"of (\d+) health", g.say("uniquemobs list")).group(1))
        g.run(f"data merge entity {it} {{Health:{most * share:.1f}f}}")
        expect(g.until(25, lambda: g.is_so("entity @e[type=uniquemobs:weaverling]")), f"its young come at {share:.0%} of its health")

    # Shot off its thread.
    g.fresh(120, 0, "stone", 11)
    g.run("effect give @s minecraft:resistance 600 4 true")
    g.run(f"summon {kind} 120.5 {Y} 9.5", 0.6)
    g.survive()
    up = does(25, ("aloft",))
    for _ in range(3):
        g.run(f"damage {it} 1 minecraft:arrow by @s", 0.55)
    expect(up and does(3, ("stays",)) and (g.y(kind) or 0) < Y + 1, "three arrows cut its thread, and it lies there")
    g.op.pump(1.0)
    expect(doing() == "stays", "for a while")
    expect(does(5, ("walks", "webs", "drags", "braces", "climbs")), "then it fights on")

    # Left hanging by the plugin's end: back to an ordinary mob.
    if does(40, ("aloft",)):
        g.run("reload confirm", 0.1)
        g.run("plugins reload uniquemobs", 4.0)
        expect("NoAI: 1b" not in g.data(kind, "") and "Dread Weaver" in g.say("uniquemobs list", 0.5), "a reload with it in the air leaves it whole")
    else:
        expect(False, "it goes up once more")

    # For show it hurts nobody.
    g.fresh(120, 0, "stone", 11)
    g.run(f"summon {kind} 120.5 {Y} 9.5 {{Tags:[\"uniquemobs_show\"]}}", 0.6)
    g.survive()
    for _ in range(40):
        doing()
        g.op.pump(0.25)
    expect(g.op.health == 20, "the one for show hurts nobody")

    g.fresh(120, 0)
    g.run(f"summon {kind} 124.5 {Y} 0.5", 0.6)
    g.run(f"damage {it} 5000 minecraft:player_attack by @s", 0.8)
    expect(g.is_so("entity @e[type=item]"), "it leaves its loot")


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("MobOp", out)
    g = Game(op)
    for line in ("gamerule spawn_mobs false", "gamerule keep_inventory true", "gamerule natural_health_regeneration false", "gamerule mob_griefing false", "gamerule send_command_feedback true", "time set midnight", "difficulty normal"):
        g.run(line, 0.1)
    if op.health <= 0:
        op.send(12, b"\x00")  # it died the last time
        op.pump(1.0)
    parts = {"spiders": spiders, "creepers": creepers, "dead": dead, "tricks": tricks, "giant": giant}
    for part in sys.argv[5].split(",") if len(sys.argv) > 5 else parts:
        parts[part](g)
    g.run("kill @e[type=!player]")
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if RESULTS and all(RESULTS) else 1)


main()
