#!/usr/bin/env python3
"""End-to-end test of the Broadside plugin on a real Flint server, with Flint's own scripted Java client (tools/javabot.py
and tools/plugin_bot.py in the Flint repository). About two minutes.

The server runs in offline mode with allow_flight = true on a flat sea (layers of the level type "flat": bedrock, 3 sand,
60 water; the top of the sea is at y -1), with broadside.wasm, tidewright.wasm and powderkeg.wasm in plugins/ and
`minutes_between = 1000` in plugins/broadside/config.toml:

    python3 tools/broadside_bot.py ops > <server folder>/ops.json
    python3 tools/broadside_bot.py <flint tools folder> <host> <port> <outdir> [part...]

The part "sighting" needs `minutes_between = 0.2` instead, and "bare" a server without powderkeg.wasm.

Every part plays with a bot of its own, far from the others, so they all run at the same time.
"""

import json
import math
import multiprocessing
import os
import re
import struct
import sys
import time

PARTS = ["loading", "crew", "talk", "battle", "hunted", "prize", "angry", "rocket", "boarding", "admiral", "sinking"]
EXTRA = ["sighting", "bare"]
HERE = os.path.dirname(os.path.abspath(__file__))


def bot_name(part):
    return "Bs_" + part


if len(sys.argv) > 1 and sys.argv[1] == "ops":
    import hashlib
    import uuid

    ops = []
    for n in map(bot_name, PARTS + EXTRA):
        h = bytearray(hashlib.md5(b"OfflinePlayer:" + n.encode()).digest())
        h[6], h[8] = h[6] & 0x0F | 0x30, h[8] & 0x3F | 0x80
        ops.append({"uuid": str(uuid.UUID(bytes=bytes(h))), "name": n, "level": 4, "bypassesPlayerLimit": False})
    print(json.dumps(ops))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
sys.path.insert(1, HERE)
import javabot  # noqa: E402
import plugin_bot  # noqa: E402
from javabot import rvi, vi  # noqa: E402
from panel_words import Page  # noqa: E402



class Nowhere:
    """The bot keeps a file of every packet. Ships send too many for that."""

    def write(self, data):
        pass


files = open
javabot.open = lambda path, mode="r", *a, **k: Nowhere() if "w" in mode else files(path, mode, *a, **k)

FAR = 1200  # farther than ships see


def drawing(ship):
    """A ship's blocks by their places, and those of her crew."""
    palette, blocks, spots = [], {}, []
    for line in open(os.path.join(HERE, "..", "plugins", "broadside", "assets", "ships", ship + ".txt"), encoding="utf-8"):
        first, _, rest = line.strip().partition(" ")
        if first == "=":
            palette.append(rest)
        elif first == "@":
            role, *at = rest.split(" ")
            spots.append((role, tuple(map(int, at))))
        elif first != "floats":
            x, y, z, i = map(int, line.split())
            blocks[x, y, z] = palette[i]
    return blocks, spots


class Play:
    def __init__(self, part, host, port, out):
        javabot.setup(host, port, out, {})
        self.part, self.name, self.results = part, bot_name(part), []
        self.op = plugin_bot.join(self.name, out)
        self.watch()
        self.x = FAR * ((PARTS + EXTRA).index(part) + 1)
        r = self.op.run
        for rule in ("spawn_mobs false", "advance_time false", "natural_health_regeneration false", "send_command_feedback true", "keep_inventory true"):
            r(f"gamerule {rule}", 0.1)
        r("difficulty normal", 0.1)
        r("time set noon", 0.1)
        r(f"gamemode creative {self.name}", 0.2)
        r(f"clear {self.name}", 0.1)
        r(f"effect give {self.name} saturation infinite 0 true", 0.1)
        self.away()

    def watch(self):
        """Notes where boxes to click on (interaction entities) appear: a ship's blocks have them."""
        self.op.boxes, self.barred, was = {}, [], self.op.on_packet

        def on_packet(pid, data):
            if pid == 1:
                eid, j = rvi(data, 0)
                kind, j = rvi(data, j + 16)
                if kind == 72:
                    self.op.boxes[eid] = struct.unpack(">ddd", data[j : j + 24])
            elif pid == 10 and data[16] == 0:  # (A new boss bar.)
                self.barred.append(data)
            return was(pid, data)

        self.op.on_packet = on_packet

    def expect(self, cond, what):
        print(("PASS " if cond else "FAIL ") + f"[{self.part}] {what}", flush=True)
        self.results.append(bool(cond))
        return cond

    def run(self, cmd, secs=0.25):
        self.op.run(cmd, secs)
        return [re.sub("§.", "", c) for c in self.op.chat if not re.match(r"\[Bs_|Bs_\w+ (left|joined|has made)", c)]

    def away(self, y=30):
        """High over the place of this part, looking north."""
        self.to(self.x + 0.5, y, 0.5, 180, 30, 1.0)

    def to(self, x, y, z, yaw=0.0, pitch=0.0, secs=0.3):
        self.op.run(f"tp {self.name} {x:.2f} {y:.2f} {z:.2f} {yaw:.1f} {pitch:.1f}", secs)
        self.op.pos = [x, y, z]

    def hears(self, words, secs, every=None):
        """Waits until this is said, in the chat or over the hotbar."""
        end, seen = time.time() + secs, [re.sub("§.", "", c) for c in self.op.chat]
        while time.time() < end:
            self.op.chat.clear()
            self.op.pump(0.4)
            seen += [re.sub("§.", "", c) for c in self.op.chat]
            if any(words in s for s in seen):
                return True
            if every and every():
                return False
        print("     heard:", seen[-8:])
        return False

    # Ships.

    def ships(self):
        """Those near this part's place: id, class, how many aboard, water, where."""
        out = []
        for line in self.run("broadside", 0.3):
            m = re.match(r"(.+) \((\w+) (\d+)\): (\d+) aboard, (-?\d+)% water, at (-?\d+) (-?\d+)$", line)
            if m and abs(int(m[6]) - self.x) < FAR / 2:
                out.append({"name": m[1], "class": m[2], "id": int(m[3]), "crew": int(m[4]), "water": int(m[5]), "at": (int(m[6]), int(m[7]))})
        return out

    def spawn(self, ship, far=40):
        said = self.run(f"broadside spawn {ship} {far}", 1.2)
        for _ in range(8):
            now = [s for s in self.ships() if s["class"] == ship]
            if now and now[-1]["crew"]:
                return now[-1]["id"]
        raise RuntimeError(f"no {ship}: {said}")

    def duel(self):
        """A navy brig and a reaver."""
        self.run("broadside battle 40", 1.5)
        for _ in range(10):
            now = self.ships()
            if len(now) == 2 and all(s["crew"] for s in now):
                break
        return now

    def pose(self, ship):
        """Where a ship is and how she is turned."""
        for _ in range(5):
            text = " ".join(self.run(f"broadside where {ship}", 0.15))
            if m := re.search(r"Position: (-?[\d.]+), (-?[\d.]+), (-?[\d.]+) \(heading (-?[\d.]+)", text):
                return tuple(map(float, m.groups()))
        raise RuntimeError(f"nobody knows where {ship} is")

    def aboard(self, ship, cell, yaw=0.0, pitch=0.0, secs=0.3):
        """Goes to a place on a ship, which may be sailing."""
        x, y, z, turn = self.pose(ship)
        a = math.radians(turn)
        at = [x + cell[0] * math.cos(a) - cell[2] * math.sin(a), y + cell[1] - 0.45, z + cell[0] * math.sin(a) + cell[2] * math.cos(a)]
        self.to(*at, yaw + turn + 180, pitch, secs)
        return at

    def crew(self, ship):
        """Her crew: kind, role, entity, where they are and should be aboard, and what they do."""
        n = r"(-?[\d.]+) (-?[\d.]+) (-?[\d.]+)"
        out = []
        for line in self.run("broadside crew", 0.4):
            if (m := re.match(rf"(\d+) (\w+) (\w+) (\d+): at {n}, place {n}, (.*)$", line)) and int(m[1]) == ship:
                v = list(map(float, m.groups()[4:10]))
                out.append({"kind": m[2], "role": m[3], "id": int(m[4]), "at": v[:3], "place": v[3:], "does": m[11]})
        return out

    def click(self, entity, secs=0.4):
        self.op.pk.clear()
        self.op.send(26, vi(entity) + vi(0) + b"\0" + b"\0")
        self.op.pump(secs)

    def hit(self, entity, secs=0.7):
        self.op.send(1, vi(entity))
        self.op.pump(secs)

    # What the bot has and is.

    def count(self, item):
        for line in self.run(f"clear {self.name} {item} 0", 0.3):
            if m := re.search(r"Found (\d+) matching", line):
                return int(m[1])
        return 0

    def give(self, item, n=1):
        self.run(f"give {self.name} {item} {n}", 0.2)

    def number(self, cmd):
        for _ in range(5):
            for line in self.run(cmd, 0.25):
                if m := re.search(r"data: (-?[\d.]+)[fdbs]?$", line):
                    return float(m[1])
        raise RuntimeError(f"no answer to {cmd}")

    def health(self):
        return self.number(f"data get entity {self.name} Health")

    def has_feat(self, feat):
        return any("Test passed" in c for c in self.run(f"execute if entity @s[advancements={{broadside:{feat}=true}}]", 0.3))


# ---------- the parts ----------


def loading(p):
    p.expect(any("Broadside" in c for c in p.run("plugins", 0.4)), "the plugin runs")
    p.expect("spawn" in str(plugin_bot.suggestions(p.op, "/broadside s")), "the command says what it can do")
    p.expect("dread" in str(plugin_bot.suggestions(p.op, "/broadside spawn d")), "and which ships there are")
    p.expect(any("Unknown ship class" in c for c in p.run("broadside spawn canoe")), "nobody sails a canoe")
    p.run("gamemode creative", 0.1)
    for ship in ("cutter", "trader", "brig", "raider", "reaver", "dread"):
        s = p.spawn(ship)
        blocks, spots = drawing(ship)
        crew = p.crew(s)
        p.expect(len(crew) == len(spots), f"a {ship} has a crew of {len(crew)}")
        p.run(f"broadside remove {s}", 0.3)
        p.expect(not p.ships(), f"and the {ship} can be taken away")
    p.give("broadside:ensign")
    p.give("broadside:flare")
    p.expect(p.count("broadside:ensign") == 1 and p.count("broadside:flare") == 1, "there are ensigns and rockets")


def crew(p):
    """They keep their places while she sails and turns."""
    s = p.spawn("brig")
    start, worst = p.pose(s), 0.0
    for _ in range(20):
        p.op.pump(1.0)
        for c in p.crew(s):
            worst = max(worst, math.dist(c["at"], c["place"]))
    now = p.pose(s)
    p.expect(math.dist(start[::2], now[::2]) > 25, f"she sails ({math.dist(start[::2], now[::2]):.0f} blocks in 20 seconds)")
    p.expect(worst < 1.3, f"her crew stay where they belong (at most {worst:.1f} blocks off)")
    p.expect(abs(now[1] - start[1]) < 0.6, "and she floats")


def talk(p):
    p.give("emerald", 60)
    s = p.spawn("trader")
    blocks, spots = drawing("trader")
    page = Page(p.op)

    def speak(ship, words=None):
        for _ in range(4):
            who = next(c for c in p.crew(ship) if c["role"] == "Captain")
            c = who["at"]
            p.aboard(ship, [c[0] + 0.3, c[1] + 0.5, c[2] - 1.2])
            p.click(who["id"], 0.5)
            page.look()
            if page.names():
                return True
        return False

    p.run(f"gamemode survival {p.name}")
    p.expect(speak(s), f"the captain speaks ({page.title!r}: {page.names()})")
    p.expect(p.has_feat("captain"), "which is an advancement")
    speak(s)
    page.pick("News")
    p.expect(any(n.startswith("Trade") for n in page.names()), "they tell the news")
    page.pick("Trade")
    wares, more = [], True
    while more:
        here = page.names()
        wares += [n for n in here if n not in ("Back", "Close", "Next page", "Previous page")]
        more = "Next page" in here and page.pick("Next page")
    p.expect(len(wares) >= 6, f"they have things to sell: {wares}")
    was = p.count("emerald")
    speak(s)
    page.pick("Trade")
    page.pick(wares[0])
    p.expect(p.count("emerald") < was, f"{wares[0]} can be bought ({was} emeralds, then {p.count('emerald')})")
    p.run(f"gamemode creative {p.name}")
    p.run(f"broadside remove {s}")
    p.away()
    s = p.spawn("cutter")
    p.give("broadside:ensign")
    p.run(f"gamemode survival {p.name}")
    speak(s)
    was = p.count("emerald")
    page.pick("Turn In")
    p.expect(p.count("broadside:ensign") == 0 and p.count("emerald") == was + 10 and p.count("broadside:flare") == 1, "an ensign is worth ten emeralds and a rocket")
    speak(s)
    page.pick("Hire Escort")
    p.expect(p.count("emerald") == was + 4, "a navy ship sails with somebody for six")
    p.run(f"gamemode creative {p.name}")
    x, _, z, _ = p.pose(s)
    p.to(x + 100, 20, z, secs=0.5)
    p.op.pump(18)
    a = p.pose(s)
    p.expect(math.hypot(a[0] - x - 100, a[2] - z) < 60, f"and comes along ({math.hypot(a[0] - x - 100, a[2] - z):.0f} blocks off)")


def battle(p):
    """The two sides fight each other without anybody's help."""
    first = p.duel()
    p.expect({s["class"] for s in first} == {"brig", "reaver"}, "a brig and a reaver meet")
    whole = sum(s["crew"] for s in first)
    water, left, end = 0, whole, time.time() + 80
    while time.time() < end and not (water > 3 and left < whole):
        p.op.pump(1.5)
        now = p.ships()
        x, z = now[0]["at"] if now else (p.x, 0)
        p.to(x, 25, z + 10, 180, 60, 0.2)
        water = max([water] + [s["water"] for s in now])
        left = min(left, sum(s["crew"] for s in now))
    p.expect(water > 3, f"cannons make holes that let the water in ({water}%)")
    p.expect(left < whole, f"and hand guns hit ({whole - left} of {whole} are gone)")


def hunted(p):
    """The Pale Fleet goes for players at sea."""
    p.run(f"summon oak_boat {p.x} 0 0.5 {{Tags:[\"b\"]}}", 0.3)
    p.spawn("reaver", 45)
    p.op.chat.clear()
    p.op.run(f"gamemode survival {p.name}", 0.05)
    p.expect(p.hears("has spotted you", 20), "they say that they have seen me")
    p.to(p.x + 0.5, -0.2, 0.5, 180)
    p.run(f"ride {p.name} mount @e[tag=b,limit=1,sort=nearest]", 0.2)
    was, end = 20.0, time.time() + 60
    while time.time() < end and p.health() >= was:
        p.op.pump(0.6)
    p.expect(p.health() < was, f"and shoot at me ({was} to {p.health()})")
    p.run(f"gamemode creative {p.name}")


def prize(p):
    """A ship without a crew is whose who takes her wheel."""
    s = p.spawn("raider")
    blocks, spots = drawing("raider")
    for c in p.crew(s):
        p.run(f"broadside kill {c['id']}", 0.1)
    p.expect(p.hears("is unmanned", 6), "it is said when the last one falls")
    p.op.pump(9)
    a = p.pose(s)
    p.op.pump(2)
    b = p.pose(s)
    p.expect(math.dist(a[::2], b[::2]) < 1.0, "she drifts to a stop")
    helm = next(c for c, k in blocks.items() if k.startswith("tidewright:helm"))
    stand = next(at for role, at in spots if role == "helm")
    p.run(f"gamemode survival {p.name}")
    p.op.boxes.clear()
    x, y, z, turn = p.pose(s)
    at = p.aboard(s, stand, 0, 20, 1.0)
    r = math.radians(turn)
    to = (x + helm[0] * math.cos(r) - helm[2] * math.sin(r), y + helm[1], z + helm[0] * math.sin(r) + helm[2] * math.cos(r))
    p.op.chat.clear()
    for e in sorted((e for e, b in p.op.boxes.items() if math.dist(b[::2], to[::2]) < 0.8 and abs(b[1] - to[1]) < 1.2), reverse=True):
        p.op.send(26, vi(e) + vi(0) + b"\0" + b"\0")
        p.op.pump(0.1)
    p.expect(p.hears("You have claimed", 5), f"the wheel makes her mine ({at})")
    p.expect(p.has_feat("prize"), "which is an advancement")
    p.expect(not p.ships(), "she is no ship of theirs any more")
    p.expect(any(str(s) in c or "blocks at" in c for c in p.run("vessel list", 0.4)), "but one of Tidewright's")


def angry(p):
    """The navy puts up with one blow."""
    s = p.spawn("cutter")
    p.run(f"gamemode survival {p.name}")
    who = next(c for c in p.crew(s) if c["role"] == "Captain")
    c = who["at"]
    p.op.chat.clear()
    p.aboard(s, [c[0] + 0.3, c[1] + 0.5, c[2] - 1.2])
    p.hit(who["id"], 0.2)
    p.expect(p.hears("Hold your fire", 3), "the first blow is forgiven")
    p.op.pump(0.8)
    # (She has sailed on.)
    p.aboard(s, [c[0] + 0.3, c[1] + 0.5, c[2] - 1.2])
    p.hit(who["id"], 0.2)
    p.expect(p.hears("All hands", 3), "the second is not")
    was = p.health()
    end = time.time() + 25
    while time.time() < end and p.health() >= was:
        p.op.pump(0.5)
    p.expect(p.health() < was, f"they fight ({was} to {p.health()})")
    p.run(f"gamemode creative {p.name}")
    p.run(f"broadside remove {s}")


def rocket(p):
    p.run(f"item replace entity {p.name} hotbar.0 with broadside:flare 2")
    p.op.chat.clear()
    p.op.use_item(180, 0)
    p.expect(p.hears("inbound", 3), "a signal rocket is seen")
    now = p.ships()
    p.expect(len(now) == 1 and now[0]["class"] in ("cutter", "brig"), f"the navy comes ({now})")
    far = math.dist(now[0]["at"], (p.x, 0)) if now else 0
    p.op.pump(15)
    now = p.ships()
    p.expect(now and math.dist(now[0]["at"], (p.x, 0)) < min(far - 10, 50), f"up to me ({far:.0f} blocks off, then {math.dist(now[0]['at'], (p.x, 0)) if now else -1:.0f})")


def boarding(p):
    """Blades for who comes aboard."""
    s = p.spawn("raider")
    p.run(f"gamemode survival {p.name}")
    p.run(f"effect give {p.name} resistance infinite 2 true")
    hand = next(at for role, at in drawing("raider")[1] if role == "hand")
    p.aboard(s, [hand[0], hand[1], hand[2] + 1])
    was, fights, end = p.health(), False, time.time() + 20
    while time.time() < end and not (fights and p.health() < was):
        p.op.pump(0.4)
        fights |= any("Fights" in c["does"] for c in p.crew(s))
    p.expect(fights, "they come for who boards them")
    p.expect(p.health() < was, f"and strike ({was} to {p.health()})")
    n = len(p.crew(s))
    p.run(f"effect give {p.name} strength infinite 20 true")
    p.run(f"item replace entity {p.name} weapon with diamond_sword")
    near = min(p.crew(s), key=lambda c: math.dist(c["at"], [hand[0], hand[1], hand[2] + 1]))
    c = near["at"]
    p.aboard(s, [c[0], c[1] + 0.5, c[2] + 1.2])
    p.hit(near["id"], 1.0)
    p.expect(len(p.crew(s)) < n and p.has_feat("bones"), "they can be beaten")
    p.run(f"gamemode creative {p.name}")
    p.run(f"broadside remove {s}")


def admiral(p):
    s = p.spawn("dread")
    who = next(c for c in p.crew(s) if c["kind"] == "admiral")
    for c in p.crew(s):
        if c["role"] in ("Hand", "Shot"):
            p.run(f"broadside kill {c['id']}", 0.1)
    left = len(p.crew(s))
    c = who["at"]
    p.op.pk.clear()
    p.run(f"gamemode survival {p.name}")
    p.run(f"effect give {p.name} resistance infinite 4 true")
    p.aboard(s, [c[0], c[1] + 0.5, c[2] - 1.5], 180)
    p.op.pump(2.0)
    p.expect(any(b"Pale Admiral" in b for b in p.barred), "the admiral has a bar")
    p.run(f"effect give {p.name} strength infinite 9 true")
    p.run(f"item replace entity {p.name} weapon with diamond_sword")
    called = False
    for _ in range(8):
        now = next((c for c in p.crew(s) if c["kind"] == "admiral"), None)
        if called or not now:
            break
        c = now["at"]
        p.aboard(s, [c[0], c[1] + 0.5, c[2] - 1.5], 180)
        p.hit(who["id"], 0.1)
        called = p.hears("Rise, all hands", 1.2)
    p.expect(called, "he calls his crew back when he is half beaten")
    p.expect(len(p.crew(s)) > left, f"and they come ({left}, then {len(p.crew(s))})")
    for _ in range(8):
        now = next((c for c in p.crew(s) if c["kind"] == "admiral"), None)
        if not now:
            break
        c = now["at"]
        p.aboard(s, [c[0], c[1] + 0.5, c[2] - 1.5], 180)
        p.hit(who["id"], 0.7)
    p.expect(p.has_feat("lady"), "he can be beaten")
    p.run(f"gamemode creative {p.name}")
    p.run(f"broadside remove {s}")


def sinking(p):
    s = p.spawn("raider")
    x, y, z, _ = p.pose(s)
    p.run(f"broadside flood {s}")
    p.expect(p.hears("is going down", 45), "a ship full of holes goes down")
    end = time.time() + 30
    while time.time() < end and p.pose(s)[1] > y - 4:
        p.op.pump(1.0)
    p.expect(p.pose(s)[1] < y - 4, f"under the sea ({y} to {p.pose(s)[1]})")
    x, _, z, _ = p.pose(s)
    things = [c for c in p.run(f"execute positioned {x} 0 {z} as @e[type=item,distance=..30] run data get entity @s Item", 0.6) if "id:" in c]
    p.expect(len(things) >= 2, f"and some of what she carried comes up ({len(things)} things)")


def sighting(p):
    """Ships turn up by themselves near somebody at sea."""
    seen, end = [], time.time() + 60
    while time.time() < end and not seen:
        p.op.pump(1.0)
        seen = p.ships()
    p.expect(seen, f"a ship turns up ({seen})")
    p.expect(seen and 50 < math.dist(seen[0]["at"], (p.x, 0)) < 130, "at the edge of what is seen")
    p.run("difficulty peaceful", 6)
    p.expect(not p.ships(), "on peaceful they all go")
    p.run("difficulty normal")


def bare(p):
    """Without Powderkeg they have crossbows, and no cannons."""
    whole = sum(s["crew"] for s in p.duel())
    left, end = whole, time.time() + 90
    while time.time() < end and left == whole:
        p.op.pump(1.5)
        now = p.ships()
        x, z = now[0]["at"] if now else (p.x, 0)
        p.to(x, 25, z + 10, 180, 60, 0.2)
        left = sum(s["crew"] for s in now)
    p.expect(whole > 10 and left < whole, f"crews fight without Powderkeg too ({whole}, then {left})")


def play(part, host, port, out):
    p = None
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
        time.sleep(0.3)
    for j in jobs:
        j.join()
    bad = [s for s, j in zip(only or PARTS, jobs) if j.exitcode]
    print("all passed" if not bad else f"FAILED: {', '.join(bad)}")
    sys.exit(bool(bad))
