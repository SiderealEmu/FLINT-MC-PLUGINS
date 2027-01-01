#!/usr/bin/env python3
"""How much each plugin costs, measured the same way every time.

    tools/perf.py <flint tools folder> run <plugin> <name>=<flint binary>,<folder with the .wasm files> ...
                  [--rounds 3] [--out results.json] [--keep folder]
    tools/perf.py <flint tools folder> spread <a,b,c or none or all> ... --build <name>=<flint>,<folder>
                  [--rounds 3] [--out results.json]
    tools/perf.py <flint tools folder> impact <plugin or all> ... --build <flint>,<folder> [--rounds 2] [--out results.json]
    tools/perf.py <flint tools folder> closely <plugin> <name>=<flint>,<folder> ... [--seconds 20]
    tools/perf.py row <results.json> <base> <new> [--old row.json] [--note "what was done"]
    tools/perf.py list

Each plugin has a scene of its own (SCENES below): a new world where twenty players walk about,
ten build, sixty mobs roam, and what the plugin is for goes on (Create's machines run, ships sail, items
lie about). The plugin runs alone but for what it needs, and Flint's own clock (`/plugins times <plugin>`)
says what it took over a minute.

Machines differ and so do their moods, so numbers from two runs on two days say little. Name two
builds or more (`base=...` and `new=...`): they take turns on this machine, and it is how they compare that counts.
Run nothing else meanwhile, not even a build. `all` as the plugin measures all of them together.

What is told for each build is the median of its rounds:
  tick_us    the game's own time the plugin takes of each tick (a tick has 50,000)
  longest_us its longest call in that minute: a hitch, if it is long
  away_us    the same for work beside the game, on other cores (land, maps), for each tick
  each_away  and for each piece of that work
  land_us    the processor time the whole server needs for a chunk of new land, for those that change it
  start_us   starting it, on a new world, if this Flint says it
  rss_mb, cpu_pct, mspt  the whole server's memory, processor time (of one core) and tick
  drawn, behind  for maps: the chunks drawn since the start, and the tiles that still wait for some
  events     the calls behind it: [calls, us in all, longest us]
Flint tells hundredths of a millisecond, so what is below 20 us a tick is hardly more than nothing.

`spread` is for what no clock of a plugin shows. Flint ticks one world on several cores when players are far
apart, and a plugin that wants to know something at the wrong moment brings it all back to one core. Thirty
players stand 512 blocks from each other, each with eighty mobs, a field and some redstone, and what counts is `mspt`, the
whole server's tick, with each of the sets of plugins named: `none` against `<plugin>`, or `all`.

`impact` gives each plugin its number from 1 (next to nothing) to 10 (a quarter of what the server has), which owners
see. It writes `<plugin>/impact.txt`, which goes into the plugin's file and into the Guide. How
the number comes about stands above FIRST below. What was measured is only told here and in `--out`.

`closely` sets up the same scene once and has Flint look at the plugin for some seconds: which calls to the server
and which of its own functions take the time (`/plugins times <plugin> <seconds>`, Flint 95562fb8 or newer).
Build the plugin with CARGO_PROFILE_RELEASE_STRIP=debuginfo, or its functions have no names. Work on other cores is not in it.

`row` turns the results into what the page of all plugins shows of this one: the new measurement
beside the ones before, which `--old` holds.

Needs `cargo build --release` in Flint's tools/bench.
"""

import argparse
import hashlib
import json
import os
import random
import re
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
OPS = [f"Perf{i}" for i in range(10)]
G = -60  # the first block above a flat world's ground
MINUTE = 1200
TICKS = 1100  # that the clock of `/plugins times` remembers: 1,000 to 1,200
SEA = '{"layers":[{"block":"minecraft:bedrock","height":1},{"block":"minecraft:sand","height":3},{"block":"minecraft:water","height":60}],"biome":"minecraft:deep_ocean"}'


# ---- a server, and who plays on it ----

def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def offline(name):
    h = bytearray(hashlib.md5(b"OfflinePlayer:" + name.encode()).digest())
    h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


class Scene:
    """One server with one scene on it."""

    def __init__(self, tools, flint, wasm, plugins, folder, level="flat", layers="{}", settings={}):
        self.tools, self.folder, self.port = tools, folder, free_port()
        self.players, self.jobs, self.over = [], [], threading.Event()
        self.walkers = 0
        self.failed = []
        os.makedirs(f"{folder}/plugins")
        for p in plugins:
            shutil.copy(f"{wasm}/{p}.wasm", f"{folder}/plugins/")
        for p, text in settings.items():
            if p in plugins:
                os.makedirs(f"{folder}/plugins/{p}")
                with open(f"{folder}/plugins/{p}/config.toml", "w") as f:
                    f.write(text)
        with open(f"{folder}/ops.json", "w") as f:
            json.dump([{"uuid": offline(n), "name": n, "level": 4, "bypassesPlayerLimit": False} for n in OPS], f)
        with open(f"{folder}/flint.toml", "w") as f:
            f.write(f"""online_mode = false
gamemode = "creative"
difficulty = "normal"
allow_flight = true
level_type = "{level}"
seed = "1"
generator_settings = '{layers}'
generate_structures = {"true" if level == "normal" else "false"}
view_distance = 10
fit_to_machine = false
command_spam_threshold_seconds = 0
chat_spam_threshold_seconds = 0
spawn_protection = 0
[java]
bind = "127.0.0.1:{self.port}"
[bedrock]
bind = "127.0.0.1:{free_port()}"
""")
        self.lines, self.boot = [], time.time()
        self.server = subprocess.Popen([flint], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1, errors="replace")
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()
        self.wait_for("Bedrock Edition listening", 300)
        enabled = lambda: sum("Enabled plugin" in line for line in self.lines)
        end = time.time() + 60
        while (on := enabled()) < len(plugins) and time.time() < end:
            time.sleep(0.02)
        self.boot = time.time() - self.boot
        if on != len(plugins):
            raise RuntimeError(f"{on} of {len(plugins)} plugins run:\n" + "".join(self.lines[-15:]))

    def read(self):
        for line in self.server.stdout:
            self.lines.append(re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]", "", line))

    def wait_for(self, what, secs, since=0):
        end = time.time() + secs
        while time.time() < end:
            for line in self.lines[since:]:
                if what in line:
                    return line
            if self.server.poll() is not None:
                break
            time.sleep(0.02)
        raise RuntimeError(f"the server never said {what!r}:\n" + "".join(self.lines[-15:]))

    def con(self, *commands):
        for c in commands:
            self.server.stdin.write(c + "\n")
        self.server.stdin.flush()

    def ask(self, command, what, secs=10):
        since = len(self.lines)
        self.con(command)
        return self.wait_for(what, secs, since)

    def settled(self):
        """All commands so far are done."""
        word = f"done{random.random()}"
        self.ask(f"say {word}", word, 120)

    def crowd(self, bots, mode, prefix=None):
        """Bots of flint-bench, which cost this machine little."""
        bench = f"{self.tools}/bench/target/release/flint-bench"
        prefix = prefix or f"{mode.split(':')[0]}{len(self.jobs)}n"
        self.walkers += bots
        self.jobs.append(subprocess.Popen([bench, f"127.0.0.1:{self.port}", str(bots), "3600", mode, "50", prefix], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))

    def player(self):
        """A scripted player, an operator, who has to be listened to until `go_on`."""
        bot = join(OPS[len(self.players)], self.folder)
        self.players.append(bot)
        return bot

    def go_on(self, bot, play=None):
        """From now on a thread of its own does `play(bot)` over and over; without it the player
        stands there."""

        def loop():
            try:
                while not self.over.is_set():
                    if play:
                        play(bot)
                    else:
                        bot.pump(0.25)
                    bot.pk.clear()
                    bot.chat.clear()
                    bot.events.clear()
            except Exception as e:  # noqa: BLE001
                if not self.over.is_set():
                    self.failed.append(f"{bot.name}: {type(e).__name__} {e}")

        threading.Thread(target=loop, daemon=True).start()

    def worked(self):
        """The processor time it has used, in seconds."""
        return sum(map(int, open(f"/proc/{self.server.pid}/stat").read().rsplit(")", 1)[1].split()[11:13])) / os.sysconf("SC_CLK_TCK")

    def times(self, plugin):
        """What `/plugins times <plugin>` tells, for `told`."""
        since = len(self.lines)
        self.con(f"plugins times {plugin}")
        self.settled()
        time.sleep(0.3)  # lines of the answer may come after the word that follows it
        said = "".join(re.sub("§.", "", line) for line in self.lines[since:])
        return clock(said, plugin)

    def closely(self, plugin, seconds):
        """What `/plugins times <plugin> <seconds>` tells."""
        time.sleep(30)  # what is only done at the start is over
        since = len(self.lines)
        self.con(f"plugins times {plugin} {seconds}")
        time.sleep(seconds + 2)
        self.sound()
        said = [re.sub("§.", "", line) for line in self.lines[since:]]
        at = [i for i, line in enumerate(said) if re.search("of each tick:|did next to nothing", line)]
        if not at:
            raise RuntimeError("Flint did not say what it saw (it can since 95562fb8):\n" + "".join(said))
        # (Without what the players did meanwhile.)
        return "".join(line for line in said[at[0] :] if re.search(r"\d%|did next to|With all that|have no names", line))

    def whole(self):
        """The whole server's tick, over three quarters of a minute, and its processor time."""
        time.sleep(15)
        used, began, ticks = self.worked(), time.time(), []
        for _ in range(9):
            time.sleep(5)  # as long as `tick query` looks back
            ticks.append(self.tick())
        cpu = 100 * (self.worked() - used) / (time.time() - began)
        self.sound()
        return {"mspt": round(statistics.mean(ticks), 1), "cpu_pct": round(cpu, 1)}

    def tick(self):
        return float(re.search(r"([\d.]+)\s*ms", self.ask("tick query", "Average time per tick")).group(1))

    def sound(self):
        broken = [line.strip() for line in self.lines if re.search(r"panicked|stopped and is now disabled", line)]
        if broken or self.failed:
            raise RuntimeError("; ".join(broken + self.failed))
        if any(j.poll() is not None for j in self.jobs):
            raise RuntimeError("the walking players left")

    def measure(self, plugin, settle=15):
        time.sleep(settle)
        # What the clock remembers has to be from after the scene was set up.
        time.sleep(MINUTE / 20 + 11)
        said = {p: told(self.times(p)) for p in (sorted(SCENES) if plugin == "all" else [plugin])}
        mspt = self.tick()
        used, began = self.worked(), time.time()
        time.sleep(5)
        cpu = 100 * (self.worked() - used) / (time.time() - began)
        rss = int(re.search(r"VmRSS:\s+(\d+)", open(f"/proc/{self.server.pid}/status").read()).group(1)) / 1024
        self.sound()
        whole = {"players": self.walkers + len(self.players), "rss_mb": round(rss), "cpu_pct": round(cpu, 1), "mspt": mspt, "boot_s": round(self.boot, 2)}
        if plugin == "maps":
            # It draws for as long as it may: how much it drew by now, and the tiles that wait.
            whole |= dict(zip(("drawn", "behind"), map(int, re.search(r"(?:Drew|Rendered) (\d+) chunks.*?(\d+) (?:2D )?tiles", self.ask("map status", " tiles")).groups())))
        if plugin == "all":
            return whole | {"tick_us": round(sum(e["tick_us"] for e in said.values()), 1), "longest_us": max(e["longest_us"] for e in said.values()), "plugins": said}
        return whole | said[plugin]

    def stop(self):
        self.over.set()
        for j in self.jobs:
            j.kill()
        self.server.kill()
        self.server.wait()


def clock(said, plugin):
    """Reads the text of `/plugins times <plugin>` (its last line only since Flint f96d83d):

        In the last minute heft took 1.49 ms of each tick, 3.0% of what it has
        on_timer 1.45 ms a tick: 1145 calls, 1.45 ms each, the longest 18.7 ms
        Besides the game, on other cores: 31 jobs in 97.3 ms, 340 chunks of land in 5120 ms
        It took 0.4 ms to start
    """
    us = lambda ms: round(float(ms) * 1000)
    whole = re.search(rf"In the last (?:minute|\d+ s) {plugin} took ([\d.]+) ms of each tick", said)
    if not whole:
        raise RuntimeError(f"Flint did not say how long {plugin} takes:\n{said}")
    game = {}
    for what, tick, calls, each, longest in re.findall(r"(\w+) ([\d.]+) ms a tick: (\d+) calls?, ([\d.]+) ms each, the longest ([\d.]+) ms", said):
        # Of two rounded numbers the one with more digits says more.
        time_us = int(calls) * us(each) if float(each) > float(tick) else us(tick) * TICKS
        game[what] = [int(calls), time_us, us(longest)]
    away = {}
    for line in re.findall(r"Besides the game, on other cores: (.*)", said):
        for part in line.split(", "):
            m = re.match(r"(?:(\d+) (jobs?|chunks? of land)|(\w+) (\d+) times) in ([\d.]+) ms", part.strip())
            if m:
                away[m[3] or m[2].replace("jobs", "job").replace("chunks", "chunk")] = [int(m[1] or m[4]), us(m[5]), None]
    start = re.search(r"It took ([\d.]+) ms to start", said)
    return {"tick_us": us(whole[1]), "game": game, "away": away, "start_us": us(start[1]) if start else None}


def told(load):
    game, away = load["game"], load["away"]
    work = sum(v[1] for v in away.values())
    pieces = sum(v[0] for v in away.values())
    return {
        "tick_us": load["tick_us"],
        "longest_us": max([v[2] for v in game.values()], default=0),
        "away_us": round(work / TICKS, 1),
        "each_away": round(work / pieces, 1) if pieces else 0,
        "start_us": load["start_us"],
        "events": dict(sorted(game.items(), key=lambda e: -e[1][1])[:8]) | {f"{k} (other cores)": v for k, v in away.items()},
    }


def join(name, folder):
    bot = plugin_bot.join(name, f"{folder}/bots")
    bot.pump(0.5)
    return bot


# ---- what goes on in the scenes ----

RULES = ["gamerule spawn_mobs false", "gamerule advance_time false", "gamerule advance_weather false", "gamerule mob_griefing false", "gamerule random_tick_speed 0", "time set midnight"]
MOBS = ["zombie", "skeleton", "cow", "sheep", "villager", "spider"]


def spots(n, side):
    k = int(n**0.5 + 0.999)
    return [((i % k + 0.5) * side / k - side / 2, (i // k + 0.5) * side / k - side / 2) for i in range(n)]


def everyday(s, mobs=60):
    s.con(*RULES)
    for i, (x, z) in enumerate(spots(mobs, 90)):
        s.con(f"summon {MOBS[i % len(MOBS)]} {x:.1f} {G} {z:.1f} {{PersistenceRequired:1b,Health:1000f,attributes:[{{id:\"max_health\",base:1000}}]}}")
    s.crowd(20, "walk")
    s.crowd(10, "build")


def herd(s, kinds, n=60, y=G, side=70, more=""):
    for i, (x, z) in enumerate(spots(n, side)):
        s.con(f"summon {kinds[i % len(kinds)]} {x:.1f} {y} {z:.1f} {{PersistenceRequired:1b{more}}}")


def survivor(s, x, z, y=G):
    """Somebody whom monsters go for and who does not die of it."""
    bot = s.player()
    bot.run(f"tp @s {x} {y} {z}", 1.0)
    bot.run("gamemode survival @s", 0.2)
    for e in ("resistance infinite 255", "saturation infinite 10", "instant_health 1 20"):
        bot.run(f"effect give @s {e} true", 0.1)
    return bot


def says(*commands, wait=0.5):
    def play(bot):
        for c in commands:
            bot.run(c, wait)

    return play


def fighter(s, x, z, item, foe="husk"):
    """Hits somebody who takes it, twice a second."""
    bot = survivor(s, x, z)
    bot.run(f"item replace entity @s weapon.mainhand with {item}", 0.3)
    bot.pk.clear()
    s.con(f"summon {foe} {x} {G} {z + 2} {{NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:[\"dummy\"],Health:1000f,attributes:[{{id:\"max_health\",base:1000}},{{id:\"knockback_resistance\",base:1}}]}}")
    eid = None
    for _ in range(40):
        bot.pump(0.1)
        near = [javabot.rvi(d, 0)[0] for d in bot.got(1)]
        if near:
            eid = near[-1]
            break
    if eid is None:
        raise RuntimeError("nobody to hit came")
    bot.look(0, 0)

    def play(bot):
        bot.send(1, javabot.vi(eid))
        bot.send(46)
        bot.pump(0.5)
        if random.random() < 0.05:
            s.con("effect give @e[tag=dummy] instant_damage 1 0 true" if foe != "husk" else "effect give @e[tag=dummy] regeneration 10 20 true")

    s.go_on(bot, play)


def pastimes(s):
    """Beside everybody who walks and builds, twenty who sit, each with a campfire before them."""
    everyday(s)
    s.crowd(20, "walk", "sit")
    time.sleep(4)
    for i in range(20):
        s.con(f"tp sit{i} {120 + i % 5 * 20} {G} {120 + i // 5 * 20}")
    for _ in range(20):  # nobody sits down in the middle of a jump or a fall
        time.sleep(0.7)
        for i in range(20):
            on_foot = f"execute as @a[name=sit{i},tag=!sits] at @s"
            s.con(f"{on_foot} run setblock ~2 {G} ~ campfire[lit=true]", f"{on_foot} run sit")
        s.con("execute as @e[tag=pastimes_seat] on passengers run tag @s add sits")
        s.settled()
        if "ount: 20" in s.ask("execute if entity @a[tag=sits]", "Test "):
            return
    raise RuntimeError("not all twenty sit")


def tempest(s):
    """Everybody in a snowstorm of everyday size, near trees, with a thunderstorm beside it."""
    everyday(s)
    for x in range(-60, 200, 9):
        for z in range(-60, 200, 45):
            s.con(f"fill {x} {G + 4} {z} {x + 3} {G + 6} {z + 3} oak_leaves[persistent=true]")
    s.con("tempest end", f"execute positioned 60 {G} 60 run tempest make blizzard 60 300", f"execute positioned 260 {G} 60 run tempest make thunderstorm 60 300")
    time.sleep(12)


def homegrown(s):
    """Beside everybody who walks and builds: 6,000 plants of the game's and of ours, forty sprinklers and
    a greenhouse of 21 by 21."""
    everyday(s)
    s.con("gamerule random_tick_speed 3", "time set noon", "forceload add 60 60 218 132")
    time.sleep(4)
    for i, plant in enumerate(("wheat", "carrots", "homegrown:corn_seeds", "homegrown:tomato_seeds", "homegrown:onion_seeds")):
        x = 60 + 32 * i
        s.con(f"fill {x} {G - 1} 60 {x + 29} {G - 1} 99 farmland[moisture=7]", f"fill {x} {G} 60 {x + 29} {G} 99 {plant}")
        for n in range(8):
            at = f"{x + 7 + n % 2 * 14} {G - 1} {64 + n // 2 * 10}"
            s.con(f"setblock {at} water", f"setblock {at.replace(str(G - 1), str(G), 1)} homegrown:sprinkler")
    s.con(f"fill 60 {G} 110 82 {G + 6} 132 glass", f"fill 61 {G} 111 81 {G + 5} 131 air", f"fill 61 {G - 1} 111 81 {G - 1} 131 farmland[moisture=7]",
          f"fill 61 {G} 111 81 {G} 130 homegrown:grape_seeds", f"setblock 70 {G} 131 homegrown:weather_glass")
    s.go_on(s.player(), says("homegrown", "crops"))


def armsmaster(s):
    everyday(s)
    kinds = re.findall(r'kind!\("(\w+)"', open(f"{HERE}/../plugins/armsmaster/src/arms.rs").read())
    for i in range(4):
        fighter(s, 60 + 12 * i, 0, f"armsmaster:{kinds[i]}")


def compendium(s):
    everyday(s)
    for _ in range(3):
        s.go_on(s.player(), says("compendium", "compendium iron_sword", "compendium minecraft:oak_planks", "compendium stone"))
    from panel_words import Page

    def browse(bot):
        bot.pk.clear()
        bot.run("compendium", 0.5)
        page = Page(bot).look()
        if not (page.pick("Building Blocks") and page.pick("Stairs") and page.pick("Next page")):
            raise RuntimeError("the book does not turn its pages")

    s.go_on(s.player(), browse)


def create(s):
    """168 machines in seven kinds; what they work on does not run out in the time it takes."""
    everyday(s, 30)
    y = G
    s.con("forceload add -64 -64 79 95")
    s.settled()
    full = lambda item: "{Items:[" + ",".join(f'{{Slot:{i}b,id:"minecraft:{item}",count:64}}' for i in range(27)) + "]}"
    kinds = 7
    for i in range(24 * kinds):
        x, z, kind = -60 + 10 * (i % 12), 30 + 5 * (i // 12) - 80, i % kinds
        s.con(f"fill {x} {y} {z} {x + 8} {y + 4} {z + 3} air")
        if kind == 0:  # a line of shafts and cogs
            s.con(f"setblock {x} {y} {z} create:creative_motor[facing=east]", *(f"setblock {x + j} {y} {z} create:{'cogwheel' if j % 2 else 'shaft'}[axis=x]" for j in range(1, 7)), f"setblock {x + 7} {y} {z} create:speedometer[axis=x]")
        elif kind == 1:  # a millstone, fed and emptied by hoppers
            s.con(f"setblock {x} {y} {z} create:creative_motor[facing=up]", f"setblock {x} {y + 1} {z} create:cogwheel", f"setblock {x + 1} {y + 1} {z} create:millstone", f"setblock {x + 1} {y} {z} chest", f"setblock {x + 1} {y + 3} {z} chest{full('wheat')}", f"setblock {x + 1} {y + 2} {z} hopper[facing=down]")
        elif kind == 2:  # a fan over things in its stream
            s.con(f"setblock {x} {y} {z} create:creative_motor[facing=east]", f"setblock {x + 1} {y} {z} create:encased_fan[facing=east]", f"setblock {x + 2} {y - 1} {z} netherrack", f"setblock {x + 2} {y} {z} fire", f"fill {x + 6} {y} {z - 1} {x + 6} {y + 1} {z + 1} stone")
            s.con(*(f'summon item {x + 3 + 0.5 * j} {y + 0.2} {z + 0.5} {{Item:{{id:"minecraft:cobblestone",count:64}},Age:-32768s,PickupDelay:32767s}}' for j in range(4)))
        elif kind == 3:  # a drill on what it takes long to dig
            s.con(f"setblock {x} {y} {z} create:creative_motor[facing=east]", f"setblock {x + 1} {y} {z} create:mechanical_drill[facing=east]", f"setblock {x + 2} {y} {z} obsidian")
        elif kind == 4:  # a press over a basin that a hopper fills
            s.con(f"setblock {x} {y + 2} {z} create:creative_motor[facing=east]", f"setblock {x + 1} {y + 2} {z} create:mechanical_press[facing=east]", f"setblock {x + 1} {y - 1} {z} chest", f"setblock {x + 1} {y} {z} create:basin", f"setblock {x + 1} {y} {z + 1} hopper[facing=north]", f"setblock {x + 1} {y + 1} {z + 1} chest{full('iron_nugget')}")
        elif kind == 5:  # a bearing that turns blocks
            s.con(f"setblock {x + 4} {y + 1} {z + 1} create:mechanical_bearing[facing=up]", f"fill {x + 4} {y + 2} {z + 1} {x + 4} {y + 3} {z + 1} slime_block", f"setblock {x + 5} {y + 2} {z + 1} stone", f"setblock {x + 3} {y + 3} {z + 1} stone", f"setblock {x + 4} {y} {z + 1} create:creative_motor[facing=up]")
        else:  # crushing wheels
            s.con(f"setblock {x + 1} {y + 1} {z + 1} create:creative_motor[facing=north]", f"setblock {x + 1} {y + 1} {z} create:crushing_wheel[axis=z]", f"setblock {x + 3} {y + 1} {z - 1} create:creative_motor[facing=south]", f"setblock {x + 3} {y + 1} {z} create:crushing_wheel[axis=z]", f"setblock {x + 2} {y + 3} {z} hopper[facing=down]", f"setblock {x + 2} {y + 4} {z} chest{full('raw_iron')}")
    s.go_on(s.player())


def emberdeep(s):
    everyday(s, 30)
    names = re.findall(r'\bid: "(\w+)"', open(f"{HERE}/../plugins/emberdeep/src/elites.rs").read())
    boss = survivor(s, 0, 20)
    for i in range(40):
        boss.run(f"emberdeep elite {names[i % len(names)]}", 0.1)
    boss.run("emberdeep boss cinder_king", 1.0)
    s.go_on(boss)


def essentials(s):
    everyday(s)
    for i in range(4):
        b = s.player()
        b.run(f"sethome h{i}", 0.3)
        b.run(f"setwarp w{i}", 0.3)
        s.go_on(b, says(f"home h{i}", "balance", f"warp w{i}", "homes", "kits", "near", wait=0.35))


def tidy(s):
    """Beside everybody who walks and builds, two sort a mess over and over."""
    everyday(s)
    for _ in range(2):
        s.go_on(s.player(), says("item replace entity @s inventory.5 with stone 9", "item replace entity @s inventory.13 with bread 3", "sort"))


def bulwark(s):
    """Everybody walks and builds, and ten wear armor and a bow that are damaged twice a second."""
    everyday(s)
    for _ in range(10):
        b = s.player()
        for slot, item in (("armor.head", "diamond_helmet"), ("armor.chest", "iron_chestplate"), ("armor.legs", "golden_leggings"), ("armor.feet", "leather_boots"), ("weapon.offhand", "bow"), ("hotbar.8", "arrow 40")):
            b.run(f"item replace entity @s {slot} with {item}", 0.1)
        s.go_on(b, says("item replace entity @s armor.head with diamond_helmet[damage=40]", "item replace entity @s armor.head with diamond_helmet[damage=41]"))


def haversack(s):
    """Everybody walks and builds, and ten wear a backpack with a magnet, a pouch and a lunch box, among things that drop."""
    everyday(s)
    for _ in range(10):
        b = s.player()
        b.run("give @s haversack:diamond_backpack", 0.2)
        b.run("backpack on", 0.3)
        for upgrade in ("magnet", "collector", "lunch_box"):
            b.run(f"backpack fit {upgrade}", 0.1)
        s.go_on(b, says("summon item ~3 ~ ~ {Item:{id:\"minecraft:cobblestone\",count:4}}", "clear @s cobblestone"))


def creel(s):
    """Everybody walks and builds, and eight fish: strong ones are always on their hooks, and they reel."""
    everyday(s)
    s.con(f"fill -12 {G - 3} -12 12 {G - 1} 12 water")
    for i in range(8):
        x, z = [(-9, -14), (-3, -14), (3, -14), (9, -14), (-9, 14), (-3, 14), (3, 14), (9, 14)][i]
        b = survivor(s, x, z)
        b.run("item replace entity @s weapon.mainhand with fishing_rod[unbreakable={}]", 0.3)
        way = 0.0 if z < 0 else 180.0
        b.use_item(way, 5.0)
        b.pump(2.0)

        def play(b, way=way, rounds=[0]):
            # (In again and out, in case the last one got away.)
            if rounds[0] % 20 == 0:
                b.run("fish hook pike 100", 0.5)
            rounds[0] += 1
            b.use_item(way, 5.0)
            b.pump(0.9)

        s.go_on(b, play)


def homestead(s):
    """Everybody walks and builds, on and beside the claims of four players, two of whom look at their land."""
    everyday(s)
    for i in range(4):
        b = s.player()
        b.run(f"tp @s {i % 2 * 40 - 20}.5 ~ {i // 2 * 40 - 20}.5", 0.4)
        b.run("claim 10", 0.3)
        if i < 2:
            s.go_on(b, says("claim show", "claim", wait=2))


def farsight(s):
    """Two look through a weaker spyglass, put it down and set it to another strength, and one zooms without."""
    everyday(s)
    lookers = [s.player(), s.player()]
    b = s.player()
    for i, look in enumerate(lookers):
        look.run(f"tp @s {i * 3} ~ 30.5", 0.3)
        look.run("item replace entity @s weapon.mainhand with spyglass", 0.3)

    def sneak(b, wait):
        b.sneak(True)
        b.pump(0.1)
        b.sneak(False)
        b.pump(wait)

    def look(b):
        b.use_item(0, 0)
        b.pump(1.5)
        sneak(b, 1.5)
        b.send(41, b"\x06" + bytes(10))  # (it is let go)
        b.pump(1.0)

    def zoom(b):
        sneak(b, 0.1)
        for _ in range(4):
            sneak(b, 1.0)

    for one in lookers:
        s.go_on(one, look)
    s.go_on(b, zoom)


def fathoms(s):
    s.con(*RULES)
    names = re.findall(r'\bid: "(\w+)"', open(f"{HERE}/../plugins/fathoms/src/creatures.rs").read())
    s.crowd(20, "walk")
    herd(s, [f"fathoms:{n}" for n in names], 70, y=-20)
    b = survivor(s, 0, 0, y=-30)
    b.run("effect give @s water_breathing infinite 0 true", 0.2)
    b.run("fathoms boss kraken", 1.0)
    s.go_on(b)


def byways(s):
    everyday(s)
    s.con("time set noon")
    # Five people in the middle of something, each a good way from the next.
    for i, scene in enumerate(["cart", "toll", "flute", "giant", "wolves"]):
        b = survivor(s, 400 + 300 * i, 0)
        b.run("effect give @s resistance infinite 4 true", 0.1)
        b.pump(1.5)
        b.run(f"byways start {scene}", 0.3)
        s.go_on(b, says(f"byways start {scene}", wait=30.0))


def groundswell(s):
    """Twenty players at sea, boats without anybody, and one that is rowed."""
    s.con(*RULES)
    s.crowd(20, "walk")
    for x, z in spots(20, 60):
        s.con(f"summon oak_boat {x:.1f} 0 {z:.1f}")
    b = s.player()
    b.run("tp @s 40.5 0 40.5", 1.0)
    b.run('summon oak_boat 40.5 0 40.5 {Tags:["mine"]}', 0.3)
    b.run("ride @s mount @e[tag=mine,limit=1]", 0.3)
    s.go_on(b)


def guide(s):
    everyday(s)
    for _ in range(3):
        s.go_on(s.player(), says("guide", "menu", "guide guide", "advancements", "tutorial"))


def handiwork(s):
    """A hundred benches with things in them, and somebody who crafts."""
    everyday(s)
    s.con("forceload add -32 -32 31 47")  # (nobody is here yet, and a block goes only where land is loaded)
    s.settled()
    kinds = ["furnace[facing=north]", "smoker[facing=east]", "blast_furnace[facing=south]", "crafting_table", "jukebox", "loom[facing=west]", "brewing_stand", "smithing_table"]
    for i, (x, z) in enumerate(spots(100, 40)):
        at = f"{int(x)} {G} {int(z)}"
        s.con(f"setblock {at} {kinds[i % 8]}")
        if i % 8 < 3:
            s.con(f"item replace block {at} container.0 with raw_iron 64", f"item replace block {at} container.1 with coal 64")
    b = s.player()
    b.run("tp @s 0.5 ~ 30.5", 0.3)
    s.con(f"setblock 0 {G} 33 crafting_table")
    b.run("item replace entity @s hotbar.0 with diamond 64", 0.3)
    b.use_on(0, G, 33, 2)
    b.pump(0.5)

    def play(b):
        b.click(10 + 27)
        b.click(4)
        b.pump(0.5)
        b.click(4)
        b.click(10 + 27)
        b.pump(0.5)

    s.go_on(b, play)


def joinery(s):
    """Two hundred tables and shelves with things on them, eighty sofas and lamps, and somebody who lays a table."""
    everyday(s)
    s.con("forceload add -32 -32 31 47")  # (nobody is here yet, and a block goes only where land is loaded)
    s.settled()
    kinds = ["oak_table", "spruce_display_shelf[facing=north]", "birch_table", "red_sofa[facing=east]", "cherry_display_shelf[facing=west]", "floor_lamp", "oak_chair"]
    for i, (x, z) in enumerate(spots(350, 60)):
        at = f"{int(x)} {G} {int(z)}"
        s.con(f"setblock {at} joinery:{kinds[i % 7]}")
        if i % 7 in (0, 1, 2, 4):
            s.con(*(f"item replace block {at} container.{n} with {item}" for n, item in enumerate(("bread", "book", "clock", "stone")[: 1 if i % 7 in (0, 2) else 4])))
    b = s.player()
    b.run("tp @s 0.5 ~ 30.5", 0.3)
    s.con(f"setblock 0 {G} 33 joinery:oak_table", f"setblock 1 {G} 33 joinery:table_lamp")
    b.run("item replace entity @s hotbar.0 with bread", 0.3)

    def play(b):
        b.use_on(0, G, 33)
        b.pump(0.5)
        b.use_on(1, G, 33)
        b.pump(0.5)

    s.go_on(b, play)


def heft(s):
    everyday(s)
    kinds = ["stone", "iron_sword", "feather", "diamond", "oak_log", "bread", "iron_block", "stick"]
    for i, (x, z) in enumerate(spots(500, 80)):
        # Apart in name, so that they do not become one. (A delay of 32767 is for show, and Heft leaves those alone.)
        s.con(f'summon item {x:.2f} {G + 3} {z:.2f} {{Item:{{id:"minecraft:{kinds[i % 8]}",count:1,components:{{"minecraft:custom_data":{{n:{i}}}}}}},Age:-32768s,PickupDelay:32000s}}')

    def play(b):
        """And some are always falling."""
        for i in range(10):
            s.con(f'summon item {20 + i} {G + 12} 20 {{Item:{{id:"minecraft:{kinds[i % 8]}",count:1,components:{{"minecraft:custom_data":{{n:{random.random()}}}}}}},Age:5900s,PickupDelay:32000s,Motion:[0.1,0.2,0.1]}}')
        b.pump(1.0)

    s.go_on(s.player(), play)


def horizons(s):
    """Two players' Distant Horizons ask for land, 20 sections at a time."""
    import struct

    st = plugin_bot.st
    text = lambda t: struct.pack(">H", len(t)) + t.encode()
    channel = "distant_horizons:msg"
    s.con(*RULES)
    s.crowd(10, "hover")
    for i in range(2):
        b = s.player()
        b.run("gamemode spectator", 0.3)
        say = lambda b, message, data: b.send(22, st(channel) + struct.pack(">HH", 17, message) + data)
        b.pk.clear()
        say(b, 3, text("minecraft:overworld"))
        say(b, 4, b"")
        state = {"level": None, "open": set(), "n": 0}

        def around(middle):
            """All the land 128 chunks around, coarser farther away, as the mod asks for it."""
            out = []

            def cover(level, x, z):
                wide = 1 << level
                off = lambda at, n: max(n * wide - at, at - (n + 1) * wide, 0)
                away = max(off(middle, x), off(0, z))
                if away <= 2048 and level > 6 and away < 384 << (level - 6):
                    for k in range(4):
                        cover(level - 1, x * 2 + k % 2, z * 2 + k // 2)
                elif away <= 2048:
                    out.append((away, level, x, z))

            for x in range(-3, 4):
                for z in range(-3, 4):
                    cover(10, middle // 1024 + x, z)
            return iter([at for _, *at in sorted(out)])

        # A place of its own for each; when all the land round it is there, the next one.
        state["at"], state["todo"] = i * 1000, iter(())

        def play(b, state=state, say=say, around=around):
            b.pump(0.1)
            for d in b.got(25):
                n, j = javabot.rvi(d, 0)
                if d[j : j + n].decode() != channel:
                    continue
                d = d[j + n :]
                message = struct.unpack_from(">HH", d)[1]
                if message == 2:
                    k = 4
                    for _ in range(3):
                        size = struct.unpack_from(">H", d, k)[0]
                        state["level"], k = d[k + 2 : k + 2 + size].decode(), k + 2 + size
                elif message in (6, 8):
                    state["open"].discard(struct.unpack_from(">i", d, 4)[0])
            b.pk.clear()
            while state["level"] and len(state["open"]) < 20:
                at = next(state["todo"], None)
                if at is None:
                    state["at"] += 100
                    b.run(f"tp @s {state['at'] * 64} 200 0", 0.5)
                    state["todo"] = around(state["at"] * 64)
                    break
                state["n"] += 1
                state["open"].add(state["n"])
                n = at[0] | (at[1] & 0xFFFFFFF) << 8 | (at[2] & 0xFFFFFFF) << 36
                say(b, 7, struct.pack(">i", state["n"]) + text(state["level"]) + struct.pack(">Q", n) + b"\0")

        s.go_on(b, play)


def landmarks(s):
    everyday(s, 30)
    for i, (kind, name) in enumerate([("boss", "stonewarden"), ("boss", "watcher"), ("champion", "chief"), ("champion", "baron")]):
        b = survivor(s, 60 + 50 * (i % 2), 60 + 50 * (i // 2))
        b.run(f"landmarks {kind} {name}", 1.0)
        s.go_on(b)


def lastlight(s):
    everyday(s, 30)
    names = re.findall(r'Elite \{ id: "(\w+)"', open(f"{HERE}/../plugins/lastlight/src/beasts.rs").read())
    for i, boss in enumerate(["vesper", "nameless"]):
        b = survivor(s, 60 + 60 * i, 60)
        for j in range(20):
            b.run(f"lastlight elite {names[j % len(names)]}", 0.1)
        b.run(f"lastlight boss {boss}", 1.0)
        s.go_on(b)


def maps(s):
    """Land nobody has seen yet, with everyone's minimap on and the web map making its tiles."""
    s.con(*RULES)
    s.crowd(6, "fly:200:10")
    s.crowd(14, "hover")
    b = s.player()
    b.run("minimap on", 0.3)
    s.go_on(b, lambda b: (b.run("tp @s ~1 ~ ~1", 0.25)))


def saga(s):
    everyday(s)
    for i in range(4):
        b = s.player()
        b.run(f"tp @s {20 * i} {G} 30", 0.4)
        b.run("saga begin", 0.5)
        s.go_on(b, says("saga", "saga status", f"tp @s {20 * i} {G} 32", f"tp @s {20 * i} {G} 28", wait=1.0))


def skills(s):
    everyday(s)
    for i, item in enumerate(["diamond_sword", "iron_axe"]):
        fighter(s, 60 + 12 * i, 0, item)
    for i in range(2):
        b = survivor(s, 60 + 12 * i, 40)
        x = 60 + 12 * i
        b.run("item replace entity @s weapon.mainhand with diamond_pickaxe", 0.3)

        def play(b, x=x):
            s.con(f"fill {x - 1} {G} 42 {x + 1} {G + 1} 42 iron_ore")
            b.pump(0.15)
            for dx in (-1, 0, 1):
                for dy in (0, 1):
                    b.dig(x + dx, G + dy, 42)
                    b.pump(0.12)

        s.go_on(b, play)


def skywright(s):
    """Four airships of 200 blocks, flown in circles."""
    everyday(s, 30)
    for i in range(4):
        x, z, y = 100 * i - 150, 100, G
        b = s.player()
        b.run(f"tp @s {x + .5} {y + 1} {z + 1.5} 180 30", 2.0)
        c = lambda t, b=b: b.run(t, 0.05)
        at = lambda dx, dy, dz: f"{x + dx} {y + dy} {z + dz}"
        c(f"fill {at(-2, 0, -3)} {at(2, 0, 2)} oak_planks")
        for (dx, dy, dz), what in {(0, 1, 0): "skywright:helm[facing=south]", (1, 1, 0): "skywright:bench", (0, 1, -2): "skywright:ember_box", (-2, 1, 1): "skywright:clatter_engine[facing=south]", (-1, 0, 3): "skywright:airscrew[facing=south]", (1, 0, 3): "skywright:airscrew[facing=south]"}.items():
            c(f"setblock {at(dx, dy, dz)} {what}")
        for dx, dz in ((-2, -3), (2, 2)):
            c(f"fill {at(dx, 1, dz)} {at(dx, 4, dz)} oak_fence keep")
        c(f"fill {at(-3, 5, -4)} {at(3, 10, 2)} skywright:sailcloth")
        c(f"fill {at(-2, 5, -3)} {at(2, 9, 1)} air")
        b.run("gamemode survival @s", 0.2)
        b.run("give @s coal 64", 0.5)
        b.run(f"tp @s {x + .5} {y + 1} {z + 1.5}", 0.5)
        for dx, dy, dz in ((0, 1, -2), (-2, 1, 1), (0, 1, 0)):
            click(b, x + dx, y + dy, z + dz)
            b.pump(0.8)
        aboard(b)
        cast_off(b, "ship list", x)
        steer(s, b)


def click(b, x, y, z):
    ex, ey, ez = b.pos[0], b.pos[1] + 1.62, b.pos[2]
    beyond = {1: ey - y - 1, 0: y - ey, 3: ez - z - 1, 2: z - ez, 5: ex - x - 1, 4: x - ex}
    b.use_on(x, y, z, max(beyond, key=beyond.get))


def aboard(b):
    d = panel_words.dialog(b) or {}
    form = next((a["action"]["payload"]["form"] for a in d.get("actions", []) if "form" in a.get("action", {}).get("payload", {})), None)
    if form is None:
        raise RuntimeError(f"the helm asks nothing: {str(d)[:200]}")
    plugin_bot.press(b, {"form": form, "button": 0}, 1.0)


def cast_off(b, listing, x):
    said = " ".join(b.run(listing, 0.5))
    if "blocks at" not in said:
        raise RuntimeError(f"no ship cast off at {x}: {said}")


def steer(s, b, follow=None):
    """Up at first, then ahead and to the right."""
    began = time.time()

    def play(b):
        b.send(43, bytes([16 | 1 if time.time() - began < 6 else 1 | 8]))
        b.pump(0.5)

    s.go_on(b, play)


def tidewright(s):
    """Four rowing boats of 79 blocks, steered in circles."""
    s.con(*RULES)
    s.crowd(20, "hover")
    for i in range(4):
        x, z = 60 * i - 90, 60
        b = s.player()
        b.run(f"tp @s {x + .5} 1 {z + 2.5} 180 30", 2.0)
        c = lambda t, b=b: b.run(t, 0.05)
        at = lambda dx, dy, dz: f"{x + dx} {dy} {z + dz}"
        for a, e, what in (((-1, -1, -3), (1, -1, 3), "oak_planks"), ((-2, 0, -4), (2, 0, 4), "oak_planks"), ((-2, -1, -4), (2, -1, 4), "oak_planks"), ((-1, 0, -3), (1, 0, 3), "air")):
            c(f"fill {at(*a)} {at(*e)} {what}")
        c(f"setblock {at(0, 0, 1)} tidewright:helm[facing=south]")
        c(f"setblock {at(0, 0, 4)} tidewright:rudder[facing=south]")
        for dz in (-1, 0, 1, 2):
            c(f"setblock {at(-3, 0, dz)} tidewright:oar[facing=west]")
            c(f"setblock {at(3, 0, dz)} tidewright:oar[facing=east]")
        b.run("gamemode survival @s", 0.2)
        b.run(f"tp @s {x + .5} 0 {z + 2.5}", 0.6)
        b.use_on(x, 0, z + 1)
        b.pump(1.0)
        aboard(b)
        cast_off(b, "vessel list", x)
        steer(s, b)


def townsfolk(s):
    everyday(s, 30)
    s.con("time set noon")
    b = s.player()
    b.run("tp @s 300.5 -40 300.5", 2.0)
    b.run("place structure townsfolk:oakstead_village 300 -60 300", 8)
    herd(s, ["villager"], 80, side=80)
    s.con(*(f'summon marker {x} {G + 5} {x} {{Tags:["townsfolk.heart","townsfolk.style.redgrass","townsfolk.size.village"]}}' for x in (0, 60)))
    herd(s, ["townsfolk:grd_north"], 10, side=60)
    b.run(f"tp @s 300.5 {G + 1} 300.5", 0.5)
    s.go_on(b)


def uniquemobs(s):
    everyday(s)
    b = survivor(s, 0, 40)
    for i in range(60):
        b.run(f"uniquemobs folk {['zombie', 'skeleton', 'husk', 'stray'][i % 4]}", 0.05)
    for kind in ("butcher", "dread_ranger", "broodmother", "plague_doctor", "dreadweave"):
        b.run(f"uniquemobs boss {kind}", 0.3)
    # (The first version knows none of these and says so.)
    for kind in ("mosscrawl", "glowspin", "dunestalk", "rimecrawl", "rimefuse", "gravecrawl", "rattler"):
        for _ in range(3):
            b.run(f"uniquemobs creature {kind}", 0.05)
    s.go_on(b)


def mobwright(s):
    everyday(s)
    b = survivor(s, 0, 40)
    b.run("effect give @s minecraft:resistance infinite 4 true", 0.1)
    for mob, n in (("bandit", 20), ("bandit", 10), ("slaghulk", 8), ("frostking", 2)):
        b.run(f"mobwright call {mob} {n}", 0.3)
    b.run("mobwright place bandit 5 4", 0.3)
    s.go_on(b)


def nightfall(s):
    """A red moon over everybody, with monsters that come, are made stronger and fight four players."""
    everyday(s)
    for i in range(4):
        b = survivor(s, 40 * i, 40)
        b.run("effect give @s minecraft:resistance infinite 4 true", 0.1)
        s.go_on(b)
    s.con("time set 14000", "gamerule spawn_mobs true", "nightfall red")


def whistle(bot):
    bot.use_item(0, 0)
    bot.pump(8.0)


def wilderkin(s):
    """A hundred animals of all kinds among everybody, more that come by themselves, and four players with ten friends each."""
    everyday(s)
    kinds = [line.split()[0] for line in open(f"{HERE}/../plugins/wilderkin/assets/mobs/list.txt")]
    herd(s, [f"wilderkin:{k}" for k in kinds], n=100, side=90)
    for i, kind in enumerate(("doe", "raccoon", "goose", "capybara")):
        b = survivor(s, 40 * i, 40)
        b.run(f"animals bring {kind} 10 friend", 0.5)
        b.run("give @s wilderkin:whistle", 0.2)
        s.go_on(b, whistle)
    s.con("time set noon", "gamerule spawn_mobs true")


def waystones(s):
    everyday(s)
    for i in range(4):
        b = s.player()
        b.run(f"tp @s {30 * i} {G} 50", 0.5)
        b.run("waystones give waystone @s 8", 0.3)
        for j in range(6):
            s.con(f"setblock {30 * i + 2 * j} {G} 54 waystones:waystone")
        if i == 0:
            linked_plates(b)
        s.go_on(b, says("waystones list", "waystones all", wait=1.0))


def linked_plates(b):
    """Four warp plates in two pairs, with somebody on one and a cow on another."""
    for x, other in ((0, 3), (6, 9)):
        for at in (x, other):
            b.run(f"setblock {at} {G} 48 waystones:warp_plate", 0.2)
        for held, at in (("dormant_shard", other), ("attuned_shard", x)):
            b.run(f"tp @s {at + .5} {G} 50.5 180 0", 0.6)
            if held == "dormant_shard":
                b.run("clear @s", 0.2)
                b.run("waystones give dormant_shard @s 1", 0.4)
            click(b, at, G, 48)
            b.pump(0.6)
    b.pk.clear()
    if not any("4 stones" in c or "warp plate" in c.lower() for c in b.run("waystones all", 0.6)):
        raise RuntimeError("no warp plate was taken in")
    b.run(f"summon cow 9.5 {G + 1} 48.5 {{NoAI:1b,PersistenceRequired:1b}}", 0.3)
    b.run(f"tp @s 3.5 {G + 1} 48.5", 0.5)


def fly(s):
    """New land, as fast as ten players fly over it."""
    s.con(*RULES)
    s.crowd(10, "fly:200:12")


def land(s, dimension, plugin):
    """What new land costs the server: its processor time for each chunk of the same 2,048. No plugin: the game's own land."""
    s.con(*RULES)
    s.settled()
    time.sleep(3)
    before, chunks = s.worked(), 0
    for i in range(8):
        # (From a chunk's corner on: a square across 17 chunks is more than one command may load.)
        x, z = 4096 + 1024 * (i % 4), 4096 + 3072 * (i // 4)
        s.con(f"execute in {dimension} run forceload add {x} {z} {x + 255} {z + 255}")
        chunks += 256
    last, quiet = s.worked(), 0
    end = time.time() + 240
    while quiet < 4 and time.time() < end:
        time.sleep(1)
        now = s.worked()
        quiet = quiet + 1 if now - last < 0.25 else 0
        last = now
    away = s.times(plugin)["away"] if plugin else {}
    return {"land_us": round(1e6 * (last - before) / chunks, 1), "land_calls": away}


def torchlight(s):
    """At night everybody carries a torch, forty lie about and twenty of the mobs burn."""
    everyday(s)
    b = s.player()
    b.run("tp @s 0 -40 0", 0.5)

    def play(b):
        s.con("time set 18000", "item replace entity @a weapon.mainhand with torch", "execute as @e[type=!player,type=!item,limit=20,sort=nearest,x=0,y=-60,z=0] run data merge entity @s {Fire:400s}")
        b.pump(10)

    for i in range(40):
        s.con(f"summon item {i % 8 * 9 - 32} {G} {i // 8 * 9 - 20} {{Age:-32768,PickupDelay:32767,Item:{{id:\"minecraft:lantern\",count:1}}}}")
    s.go_on(b, play)


def earshot(s):
    """Walls and a hall among everybody, and eight of the mobs heard every half second besides all else."""
    everyday(s)
    for i in range(6):
        s.con(f"fill {i * 24 - 70} {G} -40 {i * 24 - 69} {G + 7} 40 stone", f"fill {i * 24 - 70} {G} -4 {i * 24 - 69} {G + 2} -2 air")
    s.con(f"fill -20 {G - 1} 44 20 {G + 12} 80 stone", f"fill -19 {G} 45 19 {G + 11} 79 air", f"fill -2 {G} 44 2 {G + 4} 44 air")

    def play(b):
        for sound in ("cow.ambient", "zombie.ambient", "sheep.ambient", "villager.ambient"):
            s.con(f"execute as @e[type=!player,limit=4,sort=random] at @s run playsound minecraft:entity.{sound} neutral @a[distance=..16]")
            b.pump(0.25)

    s.go_on(s.player(), play)


def seasons(s):
    """Winter comes, deepens and goes again while players walk about: snow is laid and melts all around them."""
    everyday(s)
    b = s.player()

    def play(b):
        for when in ("winter 0", "winter 10", "winter 50", "spring 50"):
            s.con(f"season set {when}")
            b.pump(6)

    s.go_on(b, play)


def caldera(s):
    """A great volcano beside them erupts for as long as this takes."""
    everyday(s)
    b = s.player()
    b.run("tp @s 0 -40 0 0 0", 0.5)
    b.run("volcano raise great", 1)
    end = time.time() + 90
    while '"known":1' not in " ".join(b.run("volcano status", 1)):
        if time.time() > end:
            raise RuntimeError("no volcano rose")
    b.run("volcano erupt giant", 0.5)
    # (It grows for a minute or so before the great blast. The first versions do not.)
    end = time.time() + 120
    while '"burst":false' in " ".join(b.run("volcano status", 1)) and time.time() < end:
        pass
    s.go_on(b)


def powderkeg(s):
    """Two batteries of cannons fire at a wall every other second, and somebody beside them fires a blunderbuss.
    It is away from those who build, or the shots would drive them off and each round would hear another number of clicks."""
    everyday(s)
    guns = [(x, z) for z in (-20, 20) for x in range(208, 233, 6)]
    # (Nobody is there yet, so without this no gun would stand anywhere.)
    s.con("forceload add 200 -24 240 40")
    s.settled()
    for x, z in guns:
        s.con(f"setblock {x} {G} {z} powderkeg:cannon[facing=north]", f"fill {x - 2} {G} {z + 14} {x + 2} {G + 3} {z + 14} obsidian")
    b = s.player()
    b.run(f"tp @s 220 {G} 0", 1.0)
    b.run("item replace entity @s hotbar.0 with powderkeg:blunderbuss_loaded", 0.3)
    held = "'{\"load\":\"round_shot\",\"n\":1,\"hot\":0}'"

    def play(b):
        for x, z in guns:
            s.con(f"data merge block {x} {G} {z} {{components:{{\"minecraft:custom_data\":{{\"flint:plugins\":{{powderkeg:{{gun:{held}}}}}}}}}}}")
            s.con(f"setblock {x} {G} {z - 1} redstone_block")
            b.pump(0.2)
            s.con(f"setblock {x} {G} {z - 1} air")
        b.run("item replace entity @s hotbar.0 with powderkeg:blunderbuss_loaded", 0.1)
        b.use_item(0, 0)
        b.pump(0.6)
        b.send(41, b"\x06" + bytes(9) + b"\0")

    s.go_on(b, play)


def threshold(s):
    """Two linked doorways with mobs and things behind them. Three walk about before one and go through, over and over."""
    everyday(s)
    for x, z in ((0, 0), (0, 60)):
        s.con(f"fill {x - 2} {G} {z} {x + 2} {G + 3} {z} stone", f"fill {x - 1} {G} {z} {x + 1} {G + 2} {z} air")
    herd(s, ["cow", "sheep", "villager"], 10, side=8, more=",NoAI:1b")
    s.con(f"fill -8 {G} 52 8 {G + 5} 52 gold_block", f"summon armor_stand 1 {G} 56", f"summon oak_boat -2 {G} 57", f"summon chest_minecart 2 {G} 55")
    walkers = [s.player() for _ in range(3)]
    b = walkers[0]
    b.run("item replace entity @s hotbar.0 with threshold:key 2", 0.3)
    b.run(f"tp @s 0.5 {G} -3 0 0", 0.5)
    b.use_on(-2, G + 1, 0, 2)
    b.pump(0.3)
    b.run(f"tp @s 0.5 {G} 57 0 0", 0.8)
    b.use_on(-2, G + 1, 60, 2)
    b.pump(0.3)

    def play(b):
        n = walkers.index(b)
        b.run(f"tp @s {n - 0.5} {G} -4 0 0", 0.5)
        for step in range(40):
            x, y, z = b.pos
            b.move(x + (0.15 if step % 20 < 10 else -0.15) * (step < 20), y, z + 0.15 * (step >= 10))
            b.pump(0.05)
        b.pump(1.0)

    for b in walkers:
        s.go_on(b, play)


def gravestones(s):
    """Twelve graves stand about, and somebody among them dies and takes everything back, over and over."""
    everyday(s)
    b = s.player()
    b.run("gamerule immediate_respawn false", 0.2)
    b.run("gamemode survival @s", 0.2)
    full = [f"item replace entity @s {slot} with stone_pickaxe[damage={n}]" for n, slot in enumerate([f"hotbar.{i}" for i in range(9)] + [f"inventory.{i}" for i in range(27)])]

    def die(b, x, z):
        b.run(f"tp @s {x} {G} {z}", 0.3)
        b.run("kill @s", 0.5)
        b.send(12, javabot.vi(0))
        b.pump(0.8)

    for n in range(12):
        b.run("item replace entity @s hotbar.0 with bread 7", 0.1)
        die(b, 8 * (n % 4) - 12, 8 * (n // 4) - 8)
    for line in full:
        b.run(line, 0.02)

    def play(b):
        die(b, 0, 20)
        b.run(f"tp @s 0 {G} 21.5", 0.3)
        # (Sneaking beside a grave opens it.)
        b.move(*b.pos)
        b.sneak(True)
        b.pump(1.0)
        b.sneak(False)
        b.pump(1.0)

    s.go_on(b, play)


def apart(s, players=30, mobs=80, gap=512):
    """Players far from each other, and something for the game to do around each of them."""
    s.con(*RULES[:4], "time set midnight")
    places = [((i % 6 - 3) * gap, (i // 6 - 2) * gap) for i in range(players)]

    def come():
        since = len(s.lines)
        s.crowd(players, "walk", "far")
        end = time.time() + 60
        while (on := sum("joined the game" in line for line in s.lines[since:])) < players:
            if time.time() > end:
                raise RuntimeError(f"only {on} of {players} players came")
            time.sleep(0.2)

    # A bot walks round the place where it came into the world, and back there if it is moved. So they come twice.
    come()
    for i, (x, z) in enumerate(places):
        s.con(f"tp far{i} {x} {G} {z}")
    s.settled()
    first, since = s.jobs.pop(), len(s.lines)
    first.kill()
    first.wait()
    s.wait_for(" left; 0 online", 20, since)
    come()
    time.sleep(20)  # until their land is there
    for x, z in places:
        for i, (a, b) in enumerate(spots(mobs, 40)):
            s.con(f"summon {MOBS[i % len(MOBS)]} {x + a:.1f} {G} {z + b:.1f} {{PersistenceRequired:1b}}")
        # A field that grows, and clocks of two observers that look at each other.
        s.con(f"fill {x + 10} {G - 1} {z + 10} {x + 25} {G - 1} {z + 25} farmland[moisture=7]", f"fill {x + 10} {G} {z + 10} {x + 25} {G} {z + 25} wheat")
        for i in range(20):
            s.con(f"setblock {x - 10 - 3 * (i // 10)} {G} {z + 2 * (i % 10)} observer[facing=east]", f"setblock {x - 9 - 3 * (i // 10)} {G} {z + 2 * (i % 10)} observer[facing=west]")
    s.settled()


def broadside(s):
    """A brig and a reaver fight at sea, and a trader sails by."""
    s.con(*RULES)
    s.crowd(20, "hover")
    b = s.player()
    b.run("tp @s 0.5 20 0.5 180 20", 2.0)
    b.run("gamemode creative @s", 0.2)
    b.run("broadside battle 45", 1.0)
    b.run("tp @s 0.5 20 0.5 0 20", 0.5)
    b.run("broadside spawn trader 60", 1.0)
    s.go_on(b)


def together(s):
    everyday(s)
    s.go_on(s.player())


# Those that change the land a world is made of, and in which dimension.
GROUND = {p: "minecraft:overworld" for p in ("fathoms", "landmarks", "pangaea", "townsfolk", "undergrowth", "wildlands")} | {"emberdeep": "minecraft:the_nether", "lastlight": "minecraft:the_end"}
FLAT, LAND, WATER = {}, {"level": "normal"}, {"layers": SEA, "settings": {"groundswell": "sea_level = -1\n"}}
# What each plugin's scene is, the world it is in and which other plugins it needs.
SCENES = {
    "armsmaster": (armsmaster, FLAT, []),
    "biometitles": (fly, LAND, []),
    "byways": (byways, FLAT, []),
    "caldera": (caldera, {"settings": {"caldera": "minutes = 60.0\namount = 4.0\n"}}, []),
    "compendium": (compendium, FLAT, []),
    "create": (create, FLAT, []),
    "creel": (creel, {"settings": {"creel": "[fight]\nstrength = 1.5\n"}}, []),
    "cumulus": (everyday, FLAT, []),
    "daybreak": (everyday, FLAT, []),
    "emberdeep": (emberdeep, FLAT, []),
    "embody": (everyday, FLAT, []),
    "emotes": (everyday, FLAT, ["guide"]),
    "essentials": (essentials, FLAT, []),
    "farsight": (farsight, FLAT, []),
    "fathoms": (fathoms, WATER, []),
    "gravestones": (gravestones, FLAT, []),
    "groundswell": (groundswell, WATER, []),
    "guide": (guide, FLAT, []),
    "handiwork": (handiwork, FLAT, []),
    "joinery": (joinery, FLAT, []),
    "undergrowth": (everyday, FLAT, []),
    "heft": (heft, FLAT, []),
    "homegrown": (homegrown, FLAT, []),
    "horizons": (horizons, LAND, []),
    "landmarks": (landmarks, FLAT, []),
    "lastlight": (lastlight, FLAT, []),
    "maps": (maps, LAND, []),
    "pangaea": (None, LAND, []),
    "powderkeg": (powderkeg, FLAT, []),
    "broadside": (broadside, WATER, ["tidewright", "powderkeg"]),
    "saga": (saga, FLAT, []),
    "skills": (skills, FLAT, []),
    "skywright": (skywright, FLAT, []),
    "tempest": (tempest, FLAT, []),
    "threshold": (threshold, FLAT, []),
    "tidewright": (tidewright, WATER, ["create"]),
    "earshot": (earshot, FLAT, []),
    "torchlight": (torchlight, FLAT, []),
    "seasons": (seasons, FLAT, []),
    "townsfolk": (townsfolk, FLAT, []),
    "uniquemobs": (uniquemobs, FLAT, []),
    "mobwright": (mobwright, FLAT, []),
    "nightfall": (nightfall, FLAT, []),
    "homestead": (homestead, FLAT, []),
    "bulwark": (bulwark, FLAT, ["maps"]),
    "haversack": (haversack, FLAT, []),
    "tidy": (tidy, FLAT, []),
    "waystones": (waystones, FLAT, []),
    "wilderkin": (wilderkin, FLAT, []),
    "pastimes": (pastimes, FLAT, []),
    "whatsit": (everyday, FLAT, []),
    "wildlands": (None, LAND, []),
}


# What a plugin is held to: its part of a tick, or, for those with nothing to do there, the time for
# each chunk of land it makes, or its start.
JOBS, LANDS, STARTS = ["horizons"], ["pangaea", "wildlands"], ["daybreak", "embody", "emotes"]


# A plugin's impact is a number from 1 to 10, and each is for twice as much as the one before: 1 is for less than
# FIRST ms of each tick, 2 for less than twice that, and 10 for 12.8 ms and more, a quarter of a tick. What counts is
# the time in the tick in the plugin's scene, plus a tenth of its time on other cores, as the game does not wait
# for that. New land is counted as if NEW_LAND chunks of it were made in each tick, as somebody who walks on needs them.
# (Flint's guide for plugin authors asks them to go by the same numbers.)
FIRST, AWAY, NEW_LAND = 0.05, 0.1, 0.25


def level(load):
    n = 1
    while n < 10 and load >= FIRST * 2 ** (n - 1):
        n += 1
    return n


def impact_of(r, plain):
    """The number and what was measured, from a round's results and what new land costs without the plugin."""
    tick, away = r.get("tick_us", 0) / 1000, r.get("away_us", 0) / 1000
    land = max(0, r["land_us"] - plain) / 1000 if "land_us" in r else 0
    said = []
    if "tick_us" in r:
        said.append(f"{tick:.2f} ms of each tick with {r['players']:.0f} players" if tick >= 0.005 else f"next to nothing with {r['players']:.0f} players")
    if away >= 0.1:
        said.append(f"{away:.0f} ms on other cores" if away >= 9.5 else f"{away:.1f} ms on other cores")
    if land >= 0.5:
        said.append(f"{land:.0f} ms on other cores for each new chunk of land")
    return level(tick + AWAY * (away + NEW_LAND * land)), " and ".join(said) or "next to nothing"


def impact(o, builds):
    (flint, wasm), = builds.values()
    plugins = sorted(SCENES) if o.what == ["all"] else o.what
    plain, out = {}, {}
    # (Twice as many rounds: all that is made of land is compared with this.)
    for where in sorted({GROUND[p] for p in plugins if p in GROUND}):
        plain[where] = statistics.median(play(o.tools, None, flint, wasm, o.keep, where)["land_us"] for _ in range(2 * o.rounds))
        print(f"  {where} without plugins: {plain[where]} us a chunk", file=sys.stderr, flush=True)
    for p in plugins:
        try:
            r = median([once(o.tools, p, flint, wasm, o.keep, starts=False) for _ in range(o.rounds)])
        except Exception as e:
            print(f"  {p} was not measured: {e}", file=sys.stderr, flush=True)
            continue
        n, said = impact_of(r, plain.get(GROUND.get(p)))
        out[p] = {"impact": n, "said": said} | r
        with open(f"{HERE}/../plugins/{p}/impact.txt", "w") as f:
            f.write(f"{n}\n")
        print(f"  {p}: {n}, {said}", file=sys.stderr, flush=True)
        if o.out:
            with open(o.out, "w") as f:
                json.dump({"plain": plain, "plugins": out}, f)


def row(o):
    said = json.load(open(o.results))
    base, new = said["builds"][o.base], said["builds"][o.new]
    key, unit = ("land_us", "ms a chunk") if said["plugin"] in LANDS else ("each_away", "ms a job") if said["plugin"] in JOBS else ("start_us", "ms to start") if said["plugin"] in STARTS else ("tick_us", "ms a tick")
    if base.get(key) is None or new.get(key) is None:
        sys.exit(f"This Flint does not say how long {said['plugin']} takes to start, and it does nothing else. Leave its row as it is.")
    ms = lambda us: None if us is None else round(us / 1000, 4)
    old = json.load(open(o.old)) if o.old else {}
    ratio = round(new[key] / base[key], 4) if base[key] else 1
    out = {"unit": unit, "base": ms(base[key]), "now": ms(new[key]), "longest_ms": ms(new.get("longest_us", 0)), "start_ms": ms(new.get("start_us")), "away_ms": ms(new.get("away_us", 0)), "land_ms": ms(new["land_us"]) if "land_us" in new else None,
           "wasm_kb": new["wasm_kb"], "when": said["when"], "note": o.note or old.get("note", "")}
    done = {"when": said["when"], "ratio": ratio, "base": out["base"], "now": out["now"]} | ({"note": o.note} if o.note else {})
    print(json.dumps(out | {"history": (old.get("history", []) + [done])[-400:]}))


def once(tools, plugin, flint, wasm, keep, starts=True):
    """One round: the scene, and the land of those that have some."""
    out = {}
    if plugin not in LANDS:
        out = play(tools, plugin, flint, wasm, keep)
    if plugin in GROUND:
        out |= play(tools, plugin, flint, wasm, keep, GROUND[plugin])
    if starts and plugin in STARTS and out["start_us"] is not None:
        out["start_us"] = statistics.median(first_start(tools, plugin, flint, wasm) for _ in range(10))
    return out


def first_start(tools, plugin, flint, wasm):
    """Starting it on a new world. One start may take five times what the next does, so it needs many."""
    with tempfile.TemporaryDirectory(prefix=f"perf_{plugin}_") as folder:
        s = Scene(tools, flint, wasm, [plugin], folder, **FLAT)
        try:
            time.sleep(0.3)  # until it stands in the list
            return s.times(plugin)["start_us"]
        finally:
            s.stop()


def play(tools, plugin, flint, wasm, keep, ground=None, seconds=None):
    if plugin == "all":
        scene, world, plugins = together, FLAT, sorted(SCENES)
    elif plugin is None:
        scene, world, plugins = None, FLAT, []
    else:
        scene, world, others = SCENES[plugin]
        plugins = [plugin, *others]
    if ground:
        world = LAND
    folder = tempfile.mkdtemp(prefix=f"perf_{plugin}_", dir=keep)
    s = None
    try:
        s = Scene(tools, flint, wasm, plugins, folder, **world)
        javabot.setup("127.0.0.1", s.port, f"{folder}/bots", {})
        if ground:
            return land(s, ground, plugin) | ({"start_us": s.times(plugin)["start_us"]} if plugin in LANDS else {})
        scene(s)
        s.settled()
        return s.closely(plugin, seconds) if seconds else s.measure(plugin)
    finally:
        if s:
            s.stop()
            with open(f"{folder}/server.log", "w") as f:
                f.writelines(s.lines)
        if not keep:
            shutil.rmtree(folder, ignore_errors=True)


def spread(o, builds):
    """The whole server's tick for each set of plugins, with everybody far apart."""
    cases = [(b, w) for w in o.what for b in builds]
    rounds = {c: [] for c in cases}
    for i in range(o.rounds):
        for b, what in cases[i % len(cases) :] + cases[: i % len(cases)]:
            flint, wasm = builds[b]
            plugins = sorted({f[:-5] for f in os.listdir(wasm) if f.endswith(".wasm")}) if what == "all" else [p for p in what.split(",") if p != "none"]
            folder = tempfile.mkdtemp(prefix="perf_spread_", dir=o.keep)
            s = None
            try:
                s = Scene(o.tools, flint, wasm, plugins, folder)
                apart(s)
                r = s.whole()
            finally:
                if s:
                    s.stop()
                    with open(f"{folder}/server.log", "w") as f:
                        f.writelines(s.lines)
                if not o.keep:
                    shutil.rmtree(folder, ignore_errors=True)
            rounds[b, what].append(r)
            print(f"  {b} with {what} round {i + 1}: mspt {r['mspt']}, cpu_pct {r['cpu_pct']}", file=sys.stderr, flush=True)
    out = {"when": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "rounds": o.rounds, "spread": [{"build": b, "with": w} | median(rs, "mspt") for (b, w), rs in rounds.items()]}
    print(text := json.dumps(out))
    if o.out:
        with open(o.out, "w") as f:
            f.write(text + "\n")


def median(rounds, key=None):
    """Of each number; the calls are those of the round in the middle."""
    key = key or ("tick_us" if "tick_us" in rounds[0] else "land_us")
    middle = sorted(rounds, key=lambda r: r[key])[(len(rounds) - 1) // 2]
    out = {k: round(statistics.median(r[k] for r in rounds), 1) for k, v in middle.items() if isinstance(v, (int, float))}
    out["spread"] = [min(r[key] for r in rounds), max(r[key] for r in rounds)]
    return out | {k: v for k, v in middle.items() if isinstance(v, dict)}


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("tools")
    does = a.add_subparsers(dest="does", required=True)
    run, far, close = does.add_parser("run"), does.add_parser("spread"), does.add_parser("closely")
    run.add_argument("plugin", choices=[*SCENES, "all"])
    run.add_argument("builds", nargs="+")
    close.add_argument("plugin", choices=SCENES)
    close.add_argument("builds", nargs="+")
    close.add_argument("--seconds", type=int, default=20)
    close.add_argument("--keep")
    far.add_argument("what", nargs="+")
    far.add_argument("--build", dest="builds", action="append", required=True)
    felt = does.add_parser("impact")
    felt.add_argument("what", nargs="+", metavar="plugin", choices=[*SCENES, "all"])
    felt.add_argument("--build", dest="builds", action="append", required=True)
    for b in (run, far, felt):
        b.add_argument("--rounds", type=int, default=2 if b is felt else 3)
        b.add_argument("--out")
        b.add_argument("--keep")
    o = a.parse_args()
    o.tools = os.path.abspath(o.tools)
    os.environ.setdefault("FLINT_VANILLA_DIR", "/tmp/vanilla")
    sys.path[:0] = [o.tools, HERE]
    lang = f"{os.environ['FLINT_VANILLA_DIR']}/lang_en.json"
    if not os.path.exists(lang):
        # A server's first start gets Mojang's data, which the scripted client reads too.
        with tempfile.TemporaryDirectory() as first:
            Scene(o.tools, os.path.abspath(o.builds[0].rpartition("=")[2].partition(",")[0]), "", [], first).stop()
    os.environ.setdefault("FLINT_LANG", lang)
    global javabot, plugin_bot, panel_words
    import javabot
    import panel_words
    import plugin_bot

    # Every bot has a thread of its own that listens for it.
    plugin_bot.Bot.others = lambda self: None
    # The scripted client keeps every packet in a file of its own; nobody reads them here.
    class Nowhere:
        def write(self, data):
            pass

    nowhere = Nowhere()
    javabot.open = lambda *_: nowhere
    builds = {}
    for b in o.builds:
        name, _, where = b.rpartition("=")
        flint, _, wasm = where.partition(",")
        builds[name] = (os.path.abspath(flint), os.path.abspath(wasm))
    if o.does == "spread":
        return spread(o, builds)
    if o.does == "impact":
        return impact(o, builds)
    if o.does == "closely":
        for n, (flint, wasm) in builds.items():
            print(f"{n}:\n{play(o.tools, o.plugin, flint, wasm, o.keep, seconds=o.seconds)}", flush=True)
        return
    rounds = {n: [] for n in builds}
    for i in range(o.rounds):
        # Each goes first as often as the others.
        order = list(builds)[i % len(builds) :] + list(builds)[: i % len(builds)]
        for n in order:
            r = once(o.tools, o.plugin, *builds[n], o.keep)
            rounds[n].append(r)
            print(f"  {o.plugin} {n} round {i + 1}: " + ", ".join(f"{k} {r[k]}" for k in ("tick_us", "longest_us", "away_us", "land_us", "drawn", "behind") if k in r), file=sys.stderr, flush=True)
    out = {"plugin": o.plugin, "when": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "rounds": o.rounds, "builds": {}}
    for n, (_, wasm) in builds.items():
        out["builds"][n] = median(rounds[n])
        files = [f"{wasm}/{o.plugin}.wasm"] if o.plugin != "all" else [f"{wasm}/{p}.wasm" for p in SCENES]
        out["builds"][n]["wasm_kb"] = round(sum(os.path.getsize(f) for f in files) / 1024)
    text = json.dumps(out)
    print(text)
    if o.out:
        with open(o.out, "w") as f:
            f.write(text + "\n")


if __name__ == "__main__":
    if sys.argv[1:] == ["list"]:
        print(*SCENES)
    elif sys.argv[1:2] == ["row"]:
        a = argparse.ArgumentParser()
        for what in ("results", "base", "new"):
            a.add_argument(what)
        a.add_argument("--old")
        a.add_argument("--note")
        row(a.parse_args(sys.argv[2:]))
    else:
        main()
