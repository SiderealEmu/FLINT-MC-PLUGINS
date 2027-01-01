#!/usr/bin/env python3
"""End-to-end test of the Saga plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with saga.wasm (best with all other plugins too) in plugins/,
a normal world, allow_flight = true, and ops.json naming SagaOp at level 4:

    python3 tools/saga_bot.py ops > <server>/ops.json
    FLINT_LANG=<vanilla dir>/lang_en.json \\
    python3 tools/saga_bot.py <flint tools folder> <host> <port> <outdir> [part ...]

Parts: start, story, side, fights, siege, finale, finale2 (Corvin is fought), places, lost, guard, guard2, animals (with wilderkin.wasm), build, own, late, calm (also with uniquemobs.wasm), snow, level. All of them when none is named.
`story` goes through every main quest in turn: it talks to whoever offers it, brings what is
asked for, takes the other steps with /saga step, and hears the end of it.
"""

import gzip
import io
import json
import math
import re
import struct
import sys
import time

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:SagaOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "SagaOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

import os  # noqa: E402
import tomllib  # noqa: E402

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import rvi, vi  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import bars, boss as boss_bars, join  # noqa: E402

FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../plugins/saga/story")
QUESTS, CONTRACTS, STANDS = {}, [], {}
for f in sorted(os.listdir(FOLDER)):
    told = tomllib.load(open(f"{FOLDER}/{f}", "rb"))
    QUESTS.update({q["id"]: q for q in told.get("quest", [])})
    CONTRACTS += told.get("contract", [])
    STANDS.update({s["id"]: s for s in told.get("stand", [])})
RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


class Player:
    def __init__(self, out):
        self.out = out
        self.op = join("SagaOp", out)
        self.page = Page(self.op)
        self.op.run("gamerule keep_inventory true", 0.2)

    heard = ""

    def run(self, line, secs=0.15):
        before = " ".join(map(str, self.op.chat))
        now = " ".join(self.op.run(line, secs))
        self.heard = f"{self.heard} {before} {now}"[-20000:]
        return now

    def sync(self):
        """Waits until all that the server said so far is here: under load it comes late."""
        self.marks = getattr(self, "marks", 0) + 1
        mark = f"mark{self.marks}."
        self.op.run(f'tellraw SagaOp "{mark}"', 0.05)
        for _ in range(200):
            if any(mark in line for line in self.op.chat):
                return
            self.op.pump(0.1)

    def status(self):
        self.sync()
        for _ in range(60):
            for line in self.op.run("saga status", 0.25):
                if "{" in line:
                    return json.loads(line[line.index("{"):])
        raise SystemExit("no answer to /saga status")

    def hearth(self, secs=150):
        end = time.time() + secs
        while time.time() < end:
            m = re.search(r"at (-?\d+) (-?\d+) (-?\d+)\.", self.run("saga hearth", 0.3))
            if m:
                return tuple(map(int, m.groups()))
            self.op.pump(1.5)

    def tp(self, x, y, z, secs=0.6, dim=None):
        where = f"execute in {dim} run " if dim else ""
        self.run(f"{where}tp SagaOp {x} {y} {z}", secs)

    def talk(self, who):
        """Speaks to somebody. What is on the screen then."""
        self.op.close()
        self.sync()
        self.told = " ".join(self.op.run(f"saga talk {who}", 0.2))
        return self.shown()

    def shown(self, secs=12):
        """Waits for something on the screen (a server that makes land is slow to answer)."""
        for _ in range(int(secs / 0.2)):
            if self.page.look().title:
                break
            self.op.pump(0.2)
        return self.page

    def leaving(self):
        """The button that ends it: one on the last page of what is said, another on the list of what to talk about."""
        return next((n for n in ("Close", "Leave") if n in self.page.names()), None)

    def through(self):
        """Reads to the last page. The words, all of them."""
        said = [self.page.body]
        for _ in range(12):
            names = self.page.names()
            if "Continue" not in names:
                break
            self.page.pick("Continue", 0.1)
            self.shown()
            said.append(self.page.body)
        return "\n".join(said)

    def bring(self, q, stage):
        """Hands over what a step asks for. Whether it asks for anything."""
        who = None
        for t in q["steps"][stage]:
            m = re.match(r"(?:[?][\w:]+ )?give (\S+) (\d+) (\w+) \|", t)
            if m:
                item, n, who = m[1].split(",")[0], int(m[2]), m[3]
                item = {"#minecraft:logs": "minecraft:oak_log", "#minecraft:planks": "minecraft:oak_planks", "#minecraft:wool": "minecraft:white_wool"}.get(item, item)
                if item[0] in "#" or "*" in item:
                    return None
                self.run(f"give SagaOp {item} {n}", 0.12)
        return who

    def finish(self, id, stop=90):  # (A house that goes up by itself meanwhile is a change each time.)
        """Plays an active quest to its end."""
        q = QUESTS[id]
        for _ in range(stop):
            s = self.status()
            a = s["active"].get(id)
            if a is None:
                return True
            if a["stage"] >= len(q["steps"]):
                who = q.get("ends") or q["giver"]
                self.talk(who)
                said = self.through()
                want = (q.get("done") or [""])[0][:20].replace("—", "-").replace("–", "-")
                if want and "{" not in want and want not in said.replace("\n", " "):
                    print(f"  {id}: {who} said {said[:120]!r}, not {want!r}")
                    return False
                continue
            who = self.bring(q, a["stage"])
            if who:
                self.talk(who)
                after = self.status()["active"].get(id)
                if after != a:
                    continue
            self.run("saga step", 0.12)
        return False

    def take(self, id):
        """Has somebody offer a quest, and says yes."""
        q = QUESTS[id]
        self.talk(q["giver"])
        heard = []
        for _ in range(5):  # What else they have to say comes first.
            if id in self.status()["active"]:
                return True
            if not self.page.title:
                self.talk(q["giver"])
            heard.append((self.page.names(), self.page.body[:60]))
            if self.page.title != "" and any(n.startswith(q["title"][:16]) for n in self.page.names()):
                self.page.pick(q["title"][:16], 0.2)
            said = self.through()
            if self.leaving() and q.get("stood") and q["stood"][0][:20] in heard[-1][1] + said:
                self.page.pick(self.leaving(), 0.2)
                return True  # Others have built it.
            yes = (q.get("yes") or "Accept")
            found = next((n for n in self.page.names() if n.startswith(yes[:12])), None)
            if found:
                self.page.pick(found, 0.2)
                if id in self.status()["active"]:
                    return True
            elif self.leaving():
                self.page.pick(self.leaving(), 0.2)
        print(f"  {id}: {q['giver']} does not offer it: {heard} (told: {self.told[:200]!r})")
        return False


def start(p):
    at = p.hearth()
    if not expect(at, f"the Hearth stands ({at})"):
        sys.exit(1)
    x, y, z = at
    p.run("saga reset", 0.5)
    p.run("clear SagaOp", 0.2)
    p.tp(x + 200, y + 60, z, 0.5)
    p.op.pump(2.5)
    s = p.status()
    expect(s["tracked"] == "wake" and s["aim"][0], f"the story begins by itself and leads there ({s['aim']})")
    p.op.pk.clear()
    p.run("gamemode survival")
    p.run("difficulty normal")
    p.tp(x + 0.5, y + 1, z + 6.5, 2.0)
    p.op.pump(2.0)
    came = p.op.got(1)
    expect(p.status()["active"].get("wake", {}).get("stage") == 1, "coming to the fire is noticed")
    mx, _, mz = p.status()["aim"][0][1:]
    people = []
    for d in came:
        eid, j = rvi(d, 0)
        _, j = rvi(d, j + 16)
        px, py, pz = struct.unpack(">ddd", d[j : j + 24])
        if abs(px - mx) < 1.1 and abs(pz - mz) < 1.1:
            people.append(eid)
    expect(people, f"Maren stands at the fire ({people})")
    for eid in people:
        p.op.pk.clear()
        p.op.send(26, vi(eid) + vi(0) + b"\0" + b"\0")
        p.op.pump(0.5)
        if p.page.look().title:
            break
    expect(p.page.title == "Maren Vale" and "you're alive" in p.page.body, f"using her begins the talk ({p.page.title}, {p.page.body[:40]!r})")
    said = p.through()
    expect("SagaOp" in said, "she writes down the player's own name")
    expect(p.status()["done"] == 1, "the first quest is done")
    expect("found 1" in p.run("clear SagaOp saga:lantern 0", 0.3).lower(), "and Maren gives her lantern")
    p.op.pk.clear()
    p.run("saga", 0.4)
    p.page.look()
    expect(p.page.title.startswith("The Long Quiet"), f"/saga opens the journal ({p.page.title}, {p.page.names()[:4]})")
    for tab in ["Side Quests", "Echoes", "People", "Options"]:
        p.page.pick(tab, 0.3)
        expect(len(p.page.names()) > 4, f"the page {tab} ({p.page.names()[:3]})")
    p.page.pick("Quest Tracker", 0.3)
    p.page.pick("Quest Tracker", 0.3)
    p.op.close()


def chain(p, which, name):
    """Every quest of a list, as soon as somebody offers it."""
    p.run("gamemode creative")
    runs = " ".join(p.op.run("plugins", 0.5)).lower().replace(" ", "")
    without = {n for q in which for n in QUESTS[q].get("needs", []) if ":" not in n and n not in runs}
    if without:
        print(f"  not here: {sorted(without)}")
        which = [q for q in which if not without & set(QUESTS[q].get("needs", []))]
    s = p.status()
    known = set(done_of(p))
    left, t0 = [q for q in which if q not in known], time.time()
    bad = []
    while left:
        ready = [q for q in left if all(a.removeprefix("open:") in known for a in QUESTS[q].get("after", []))]
        if not ready:
            break
        id = ready[0]
        q = QUESTS[id]
        left.remove(id)
        if q.get("when"):
            continue
        ok = id in p.status()["active"] or p.take(id)
        ok = ok and p.finish(id)
        if not ok:
            bad.append(id)
            p.op.close()
            if id in p.status()["active"] or True:
                p.run(f"saga goto {id}")
                p.run("saga skip")
        known.add(id)
    expect(not bad and not left, f"{name}: {len(which)} quests in {time.time() - t0:.0f} s (went wrong: {bad}, never offered: {left})")


def done_of(p):
    p.sync()
    p.op.run("saga done", 0.2)
    for _ in range(100):
        for line in p.op.chat:
            if line.startswith("[") and line.endswith("]") and "SagaOp:" not in line:
                return json.loads(line)
        p.op.pump(0.1)
    raise SystemExit("no answer to /saga done")


def story(p):
    chain(p, [i for i, q in QUESTS.items() if q.get("chapter")], "the main story")


def side(p):
    p.hearth()
    if "empty_shelves" in done_of(p):  # Corvin has left, and what he asked for with him.
        p.run("saga reset", 0.5)
    sides = [i for i, q in QUESTS.items() if not q.get("chapter")]
    if len(done_of(p)) < 30:  # On its own: as if the story were nearly over.
        # Corvin is there only until the shelves are empty, and what he asked for ends with him.
        p.run(f"saga goto {QUESTS['empty_shelves']['after'][0]}", 0.5)
        p.run("saga skip", 0.5)
        his = [i for i in sides if QUESTS[i]["giver"] == "corvin"]
        chain(p, his, "Corvin's side quests")
        sides = [i for i in sides if i not in his]
        p.run("saga goto home", 0.5)
        p.run("saga skip", 0.5)
        # What stands beside the story is not done by that: somebody who comes to it late.
        chain(p, [i for i, q in QUESTS.items() if q.get("aside")], "what is beside the story, late")
    chain(p, sides, "side quests")


def middle_step(p, id, word):
    """Puts the player at the step of a quest that has `word`."""
    steps = QUESTS[id]["steps"]
    p.run(f"saga goto {id}", 0.4)
    k = next(i for i, step in enumerate(steps) if any(word in t for t in step))
    for _ in range(12):
        a = p.status()["active"].get(id)
        if a is None or a["stage"] >= k:
            return a is not None
        p.run("saga step", 0.2)
    return False


FOES = ["zombie", "skeleton", "husk", "stray", "drowned", "spider", "wither_skeleton", "blaze", "bogged", "vindicator", "pillager", "piglin_brute", "zombified_piglin"]

NEW_FOES = ["weaverling", "mosscrawl", "glowspin", "dreadweave"]


def slay(p, own=("hushed", "hushed_archer", "herald", "shade")):
    for kind in [f"saga:{k}" for k in own] + [f"minecraft:{k}" for k in FOES] + [f"uniquemobs:{k}" for k in NEW_FOES]:
        p.op.run(f"kill @e[type={kind},distance=..90]", 0.03)


def armour(p):
    p.run("gamemode survival")
    p.run("effect give SagaOp minecraft:resistance infinite 255 true")
    p.run("effect give SagaOp minecraft:saturation infinite 10 true")


def fight(p, id, stand, at, secs=150):
    """Fights through all the waves of one stand. The names of the bars it saw."""
    waves = STANDS[stand]["waves"]
    armour(p)  # (By night a monster may come while the quest is still being taken.)
    if not expect(middle_step(p, id, f"stand {stand}"), f"{id} gets to its fight"):
        return
    p.run("gamemode creative")
    p.tp(at[0] + 3.5, at[1] + 1, at[2] + 3.5, 1.5)
    armour(p)
    p.op.pk.clear()
    began = p.status()["active"].get(id)
    seen, end = set(), time.time() + secs
    while time.time() < end:
        p.op.pump(1.0)
        for b in boss_bars(p.op):
            if b[0] in (0, 3):
                seen.add(re.sub("§.", "", b[1]))
        p.op.pk.clear()
        if p.status()["active"].get(id) != began:
            break
        # A wave is let live for a moment, so that its bar is seen.
        if time.time() % 4 < 1.4:
            slay(p)
    over = p.status()["active"].get(id) != began
    counted = {int(m[1]) for s in seen for m in [re.search(r"Wave (\d+)/", s)] if m}
    expect(over, f"{stand}: all {len(waves)} waves are fought and it counts (bars: {sorted(seen)[:6]}, waves seen: {sorted(counted)})")


def site(p, name, secs=60):
    end = time.time() + secs
    while time.time() < end:
        m = re.search(r": (-?\d+) (-?\d+) (-?\d+) \((\S+)\)", p.run(f"saga where {name}", 0.3))
        if m:
            return int(m[1]), int(m[2]), int(m[3]), m[4]
        p.op.pump(1.0)


def fights(p):
    hearth = p.hearth()
    fight(p, "drill", "drill", hearth) if "drill" in QUESTS else None
    for id, q in QUESTS.items():
        for step in q["steps"]:
            for t in step:
                m = re.match(r"stand (\w+) \|", t)
                if m and id != "drill" and m[1] != "long_night":
                    where = STANDS[m[1]]["at"]
                    at = hearth if where == "hearth" else site(p, where.removeprefix("site:"))
                    if expect(at, f"{where} is there for {m[1]}"):
                        fight(p, id, m[1], at)


def siege(p):
    fight(p, "long_night", "long_night", p.hearth(), 300)


# Where things are in the last place, from its middle.
SPOTS = json.load(open(os.path.join(FOLDER, "../data/spots.json"), encoding="utf-8"))["unwritten"]["spots"]


def go(p, spot, up=0.2):
    x, y, z, _ = SPOTS[spot]
    p.tp(round(0.5 + x, 2), round(80 + y + up, 2), round(0.5 + z, 2), 0.4)


def last_fight(p, spare):
    """The finale once through, with Corvin spared or fought."""
    how = "spared" if spare else "fought"
    p.run("saga reset", 0.4)
    if not expect(middle_step(p, "finale", "finale"), "the finale can be played"):
        return
    p.run("gamemode creative")
    p.tp(100, 60, 0, 2.5, "minecraft:the_end")
    p.run("clear SagaOp")
    p.run("give SagaOp saga:page 1")
    p.run("item replace entity SagaOp weapon.mainhand with saga:page", 0.3)
    p.op.pk.clear()
    p.op.use_item(0.0, 0.0)
    p.op.pump(4.0)
    where = " ".join(p.op.run("execute as SagaOp at SagaOp run tp SagaOp ~ ~ ~", 0.4))
    expect(abs(p.op.pos[0]) < 60 and abs(p.op.pos[2]) < 60 and p.op.pos[1] > 70, f"the page brings one to the last place ({p.op.pos}, {where[:80]})")
    armour(p)
    go(p, "corvin")
    p.talk("corvin")
    p.through()
    expect(len(p.page.names()) >= 2, f"Corvin leaves a choice ({p.page.names()})")
    choice = [n for n in p.page.names() if n != "Leave"]
    p.page.pick(choice[0 if spare else 1], 0.5)
    seen, stones, kneels, end = set(), 0, False, time.time() + 150
    foe = "saga:quiet"
    p.seen = set()
    p.op.pump(3.0)  # His bar shows, and the first blow falls.
    while time.time() < end and not kneels:
        p.op.pump(0.5)
        p.seen |= {rvi(d, 0)[0] for d in p.op.got(1)}
        words = " ".join(re.sub("§.", "", str(b)) for b in bars(p.op))
        for b in boss_bars(p.op):
            if b[0] in (0, 3):
                seen.add(re.sub("§.", "", b[1]))
        if "The Quiet kneels" in words:
            kneels = True
        elif "glowing stones" in words:
            for k in range(1, 10):
                go(p, f"word{k}")
            stones += 1
            go(p, "quiet")
        else:
            if not spare:
                p.op.run("damage @e[type=saga:scholar,limit=1,sort=nearest] 60 minecraft:generic", 0.1)
            p.op.run(f"damage @e[type={foe},limit=1,sort=nearest] 70 minecraft:generic", 0.1)
        p.op.pk.clear()
    wild = p.op.run("execute as @e[type=minecraft:ender_dragon] run data get entity @s Pos", 0.4) + p.op.run("execute as @e[type=minecraft:enderman,distance=..60] run data get entity @s Pos", 0.4)
    wild = [w for w in wild if "entity data" in w]
    expect(not wild, f"{how}: no dragon and no endermen in the last place ({wild[:2]})")
    holes = [w for w in p.op.run("execute in saga:unwritten run fill -16 80 -16 16 80 16 minecraft:smooth_quartz keep", 0.4) if "filled" in w]
    expect(holes == ["No blocks were filled"], f"{how}: its floor is whole ({holes})")
    expect(kneels, f"{how}: the Quiet comes, is beaten through its shields and kneels (stones {stones} times, bars {sorted(seen)})")
    if not kneels:
        return
    expect(stones >= 3, f"{how}: the shield went up three times ({stones})")
    if not spare:
        expect("Corvin Ashe" in seen, "Corvin had a bar of his own")
    asked = ask_name(p)
    expect(sorted(n for n in asked if n in ("Lio", "Silence", "Ilse", "Maren")) == ["Ilse", "Lio", "Maren", "Silence"], f"it can be given a name ({asked})")
    if spare:
        p.page.pick("Lio", 0.5)
        p.op.pump(1.0)
        expect("finale" in p.status()["active"] and p.status()["active"]["finale"]["have"][1] == 0, "a wrong name does not end it")
        end = time.time() + 60
        while time.time() < end:
            p.op.pk.clear()
            p.op.run(f"damage @e[type={foe},limit=1,sort=nearest] 70 minecraft:generic", 0.1)
            p.op.pump(0.6)
            if "The Quiet kneels" in " ".join(str(b) for b in bars(p.op)):
                break
        ask_name(p)
    p.page.pick("Ilse", 0.5)
    p.op.pump(1.5)
    s = p.status()
    a = s["active"].get("finale")
    expect(a is None or a["stage"] >= 1, f"{how}: the right name ends it ({a}, {s['choices']})")
    expect(s["choices"].get("corvin") == ("spare" if spare else "fight"), f"what was done with Corvin is kept ({s['choices']})")
    p.op.pump(16.0)
    hx, _, hz = p.hearth()
    expect(abs(p.op.pos[0] - hx) < 60 and abs(p.op.pos[2] - hz) < 60, f"and everybody is home again ({p.op.pos})")
    p.op.close()
    expect(p.finish("finale"), "Maren hears of it")
    expect(p.take("home") and p.finish("home"), "the last quest plays, and the story is over")


def ask_name(p):
    """Uses the one that kneels, and reads what it can be called."""
    ids = sorted(p.seen, reverse=True)
    uuid = " ".join(p.op.run("data get entity @e[type=saga:quiet,limit=1,sort=nearest] Pos", 0.4))
    m = re.findall(r"(-?\d+\.\d+)d", uuid)
    if len(m) == 3:
        p.op.pk.clear()
        p.tp(float(m[0]) + 1.5, float(m[1]) + 0.2, float(m[2]), 0.3)
    for eid in ids:
        p.op.pk.clear()
        p.op.send(26, vi(eid) + vi(0) + b"\0" + b"\0")
        p.op.pump(0.35)
        if p.page.look().title and "Ilse" in p.page.names():
            break
    return p.page.names()


def finale(p):
    p.hearth()
    last_fight(p, True)


def finale2(p):
    p.hearth()
    last_fight(p, False)


def places(p):
    """Every place of the story is found or made."""
    p.hearth()
    p.run("gamemode creative")
    want = sorted({m[1] for q in QUESTS.values() for step in q["steps"] for t in step for m in [re.match(r"(?:[!?]\w+ )?(?:find|go) (\S+)", t)] if m and m[1] not in ("hearth", "here")})
    left, found, end = set(want), {}, time.time() + 420
    while left and time.time() < end:
        for w in sorted(left):
            said = p.run(f"saga where {w}", 0.1)
            m = re.search(r": (-?\d+) (-?\d+) (-?\d+) \((\S+)\)", said)
            if m or "has none" in said:
                found[w] = m.groups() if m else None
                left.discard(w)
        p.op.pump(2.0)
    none = [w for w, at in found.items() if at is None]
    expect(not left, f"{len(found)} of {len(want)} places are known (still looking for: {sorted(left)}, not in this world: {none})")


def die(p):
    """Dies and comes back at the world's spawn, as somebody without a bed does."""
    p.op.chat.clear()
    p.run("kill SagaOp", 0.6)
    p.op.send(12, vi(0))
    p.op.pump(4.0)
    return " ".join(map(str, p.op.chat))


def smokes(p):
    """How many lumps of smoke are in the world, near the player or not."""
    # (Other lines have numbers too: how many blocks it is to somebody.)
    return int((re.findall(r"[Cc]ount: (\d+)", p.run("execute if entity @e[tag=saga_smoke]", 0.4)) or ["0"])[-1])


def lost(p):
    """Whoever dies in the middle of a quest finds the way back, and every step leads somewhere."""
    x, y, z = p.hearth()
    p.run("saga reset", 0.5)
    p.run("saga goto first_night", 0.5)
    p.run("gamerule keep_inventory false")
    p.run("gamerule respawn_radius 0")
    p.run("difficulty peaceful")
    sx, sz = x + 260, z - 40
    p.tp(sx, 200, sz, 3.0)
    p.run(f"setworldspawn {sx} 200 {sz}", 0.3)
    p.run("clear SagaOp")
    p.run("give SagaOp saga:lantern")
    p.run("gamemode survival")
    if "first_night" not in p.status()["active"]:
        p.take("first_night")
    p.tp(sx - 90, 200, sz, 1.0)
    told = die(p)
    s = p.status()
    expect(s["tracked"] == "first_night" and s["aim"] and s["aim"][0] and abs(s["aim"][0][1] - x) < 30 and abs(s["aim"][0][3] - z) < 30, f"a quest without a place leads back to who gave it ({s['aim']})")
    expect("Smoke still drifts overhead from the west" in told, f"the smoke is told of ({told[-160:]!r})")
    p.op.pump(6.0)
    n = smokes(p)
    expect(n > 20, f"and it is there ({n})")
    expect("found 1 " in p.run("clear SagaOp saga:lantern 0", 0.3).lower(), "the lantern came along")
    p.run("gamemode creative")
    p.tp(x + 0.5, y + 1, z + 6.5, 3.0)
    p.tp(sx, 200, sz, 9.0)
    n = smokes(p)
    expect(n == 0, f"once at the fire again, it no longer leads ({n})")
    p.run("gamemode survival")
    p.run(f"spawnpoint SagaOp {sx} 200 {sz}", 0.3)
    expect("Smoke still drifts" not in die(p), "whoever has a bed is not led by it")
    p.run("gamemode creative")
    # Through a portal, and dead on the other side.
    p.tp(sx, 210, sz, 1.0)
    p.run(f"fill {sx - 2} 209 {sz} {sx + 1} 213 {sz} obsidian")
    p.run(f"fill {sx - 1} 210 {sz} {sx} 212 {sz} nether_portal[axis=x]")
    p.tp(sx, 210, sz + 0.5, 12.0)
    there = "nether" in p.run("data get entity SagaOp Dimension", 0.4)
    expect(there, "the portal leads to the Nether")
    id = next(q["id"] for q in QUESTS.values() if any(t.startswith(("find emberdeep:", "?emberdeep find emberdeep:")) for t in q["steps"][0]))
    p.run(f"saga goto {id}", 0.5)
    if id not in p.status()["active"]:
        p.take(id)
    for _ in range(40):
        s = p.status()
        if s["aim"] and s["aim"][0]:
            break
        p.op.pump(1.0)
    print("  in the Nether:", id, s["aim"])
    p.run("gamemode survival")
    die(p)
    s = p.status()
    expect(s["aim"] and s["aim"][0] and s["aim"][0][0] == "minecraft:overworld" and abs(s["aim"][0][1] - sx) < 4 and "portal" in s["aim"][1], f"who dies in the Nether is led to their portal ({s['aim']})")
    p.run("gamemode creative")
    # Every step of every quest.
    dark, steps = [], 0
    for q in [q for q in QUESTS.values() if q["id"] != "wake"]:
        p.run("saga reset", 0.05)
        p.run(f"saga goto {q['id']}", 0.1)
        for _ in q["steps"]:
            s = p.status()
            steps += 1
            if not s["aim"] or not s["aim"][1]:
                dark.append((q["id"], s["tracked"], s["aim"]))
            p.run("saga step", 0.05)
    expect(not dark, f"every step leads somewhere ({steps} looked at, {dark[:5]})")
    p.run("gamerule keep_inventory true")


def nums(text):
    return [float(n) for n in re.findall(r"(-?\d+(?:\.\d+)?)[dfb]?(?=[,\]\s]|$)", text.split("data:")[-1])]


def at_the_fire(p):
    """At the Hearth by night, and what is needed to look round there."""
    x, y, z = p.hearth()
    p.run("gamemode creative")
    p.run("gamerule spawn_mobs false")
    p.run("difficulty normal")
    p.run("time set 18000")
    p.run("saga reset", 0.5)
    p.run("saga goto first_night", 0.5)
    p.tp(x + 0.5, y + 1, z + 6.5, 4.0)
    maren = "@e[type=mannequin,limit=1,sort=nearest,x=%s,y=%s,z=%s]" % (x, y, z)

    def where(who=maren):
        return nums(p.run(f"data get entity {who} Pos", 0.2))

    def held(who=maren):
        return p.run(f"data get entity {who} equipment.mainhand.id", 0.2)

    def far(a, b):
        return ((a[0] - b[0]) ** 2 + (a[2] - b[2]) ** 2) ** 0.5

    def left(tag):
        for _ in range(10):  # Under load the answer comes late.
            said = p.run(f"execute if entity @e[tag={tag}]", 0.2)
            if found := re.findall(r"[Cc]ount: (\d+)", said):
                return int(found[-1])
            if "failed" in said:
                break
        return 0

    def ground(dx, dz):
        """Over open ground there."""
        return f"positioned {x + dx} {y} {z + dz} positioned over motion_blocking_no_leaves"

    def summon(kind, dx, dz, tag, more=""):
        data = f'Tags:["{tag}"],PersistenceRequired:1b' + (f",{more}" if more else "")
        return p.run(f"execute {ground(dx, dz)} run summon {kind} ~ ~ ~ {{{data}}}", 0.1)

    def playing(stand):
        """At the step of the story where a fight is to be won."""
        q = next(q for q in QUESTS.values() if any(t.startswith(f"stand {stand} ") for s in q["steps"] for t in s))
        p.run(f"saga goto {q['id']}", 0.5)
        p.take(q["id"])
        p.op.close()
        while not any(t.startswith(f"stand {stand} ") for t in q["steps"][p.status()["active"][q["id"]]["stage"]]):
            p.run("saga step", 0.4)
    return x, y, z, maren, where, held, far, left, ground, summon, playing


def guard(p):
    """The people of the Hearth go for monsters that come near, and for nothing else."""
    x, y, z, maren, where, held, far, left, ground, summon, playing = at_the_fire(p)
    post = where()
    if not expect(len(post) == 3 and "book" in held(), f"Maren stands there with her book ({post}, {held()})"):
        return
    # A player who is chased to the fire.
    p.run("gamemode survival")
    p.run("effect give SagaOp resistance 600 4 true")
    p.heard = ""
    for k in range(3):
        summon("zombie", 12 + k, 9, "foe")
    strayed, armed, end = 0.0, False, time.time() + 45
    while time.time() < end:
        at = where()
        if len(at) == 3:
            strayed = max(strayed, far(at, post))
        armed |= "iron_sword" in held()
        if not left("foe"):
            break
        p.op.pump(0.4)
    n = left("foe")
    expect(n == 0 and strayed > 1.0 and armed, f"Maren kills what chases a player ({n} left, she went {strayed:.1f} blocks, sword {armed}, {45 - (end - time.time()):.0f} s)")
    expect("Maren Vale: " in re.sub("§.", "", p.heard), "and says something")
    p.op.pump(14.0)
    at = where()
    expect(far(at, post) < 0.1 and "book" in held(), f"she goes back to where she stood, and to her book ({far(at, post):.2f}, {held()[-40:]})")
    # Friends, pets, and what somebody put into a boat.
    p.run("kill @e[tag=friend]")
    summon("zombie", 7, 9, "friend", 'CustomName:"Bob",NoAI:1b')
    summon("iron_golem", 9, 9, "friend", "NoAI:1b")
    summon("cow", 11, 9, "friend", "NoAI:1b")
    summon("wolf", 7, 12, "friend", "NoAI:1b")
    p.run(f'execute {ground(9, 12)} run summon oak_boat ~ ~ ~ {{Tags:["friend"],Passengers:[{{id:"minecraft:zombie",Tags:["friend"],PersistenceRequired:1b,NoAI:1b}}]}}', 0.2)
    summon("enderman", 11, 12, "friend", "NoAI:1b")
    p.run("gamemode creative")
    before = left("friend")
    p.op.pump(14.0)
    hurt = p.run("execute as @e[tag=friend,type=!oak_boat] unless data entity @s {HurtTime:0s} run say hurt", 0.3)
    expect(before == 7 and left("friend") == 7 and far(where(), post) < 0.1 and "hurt" not in hurt, f"pets, tame ones and quiet ones are left alone ({before}, {left('friend')})")
    p.run("kill @e[tag=friend]")
    # A creeper does not get to the end of its fuse.
    p.run("gamemode survival")
    summon("creeper", 10, 9, "boom")
    end = time.time() + 30
    while time.time() < end and left("boom"):
        p.op.pump(0.4)
    p.op.pump(0.5)
    xp = p.run("execute if entity @e[type=item,nbt={Item:{id:\"minecraft:gunpowder\"}}]", 0.2)
    expect(not left("boom"), f"a creeper is dealt with ({xp[:60]})")
    # What a player fought is theirs.
    p.run(f"saga goto {DEAD}", 0.5)
    p.take(DEAD)
    p.op.close()
    p.run("effect give SagaOp resistance 600 4 true")

    def have():
        return p.status()["active"][DEAD]["have"][0]

    for struck in (False, True):
        was = have()
        p.tp(x + 0.5, y + 1, z + 6.5, 0.5)
        summon("zombie", 10, 9, "one")
        end = time.time() + 40
        while time.time() < end and left("one"):
            if struck:
                p.run("damage @e[tag=one,limit=1] 1 minecraft:player_attack by SagaOp", 0.1)
                struck = None
            p.op.pump(0.4)
        gone = not left("one")
        if struck is False:
            expect(gone and have() == was, f"a kill of hers is not the player's ({was}, {have()})")
        else:
            expect(gone and have() == was + 1, f"one the player fought is ({was}, {have()})")
    p.run("gamerule spawn_mobs true")


def guard2(p):
    """They leave the fights of the story to the player, and later all of them defend the village."""
    x, y, z, maren, where, held, far, left, ground, summon, playing = at_the_fire(p)
    # The drill is the player's own.
    p.run("kill @e[type=item]")
    p.run("gamemode survival")
    p.run("effect give SagaOp resistance 600 4 true")
    playing("drill")
    p.tp(x + 0.5, y + 1, z + 6.5, 0.5)
    p.op.pump(24.0)
    healthy = p.run("execute as @e[type=zombie,distance=..60] unless data entity @s {Health:20.0f} run say weak", 0.3)
    there = p.run("execute if entity @e[type=zombie,distance=..60]", 0.3)
    expect("passed" in there and "weak" not in healthy, f"nobody helps with the drill ({there[-30:]}, {healthy[:60]})")
    p.run("gamemode creative")  # Nobody fights any more: it is over after a while.
    p.op.pump(18.0)
    p.run("gamemode survival")
    # The First Hush: they help, and leave the end of it to the player.
    p.run("saga reset", 0.3)
    playing("first_hush")
    p.tp(x + 0.5, y + 1, z + 6.5, 0.5)
    low, most = 99.0, 0
    for _ in range(30):
        p.op.pump(1.2)
        p.run("effect give SagaOp resistance 600 4 true")
        hp = [float(h) for h in re.findall(r"data: (\d+\.?\d*)f", p.run("execute as @e[type=saga:hushed] run data get entity @s Health", 0.3))]
        most = max(most, len(hp))
        low = min([low, *hp])
    expect(most == 4 and len(hp) == 4 and 0 < low < 12, f"in a fight of the story they help but do not win it ({most}, {len(hp)}, weakest {low})")
    p.run("kill @e[type=saga:hushed]")
    # Everybody.
    p.run("saga reset", 0.3)
    p.run("saga goto home", 0.5)
    p.tp(x + 0.5, y + 1, z + 6.5, 8.0)
    for k in range(12):
        summon("zombie" if k % 3 else "skeleton", 14 * (1 if k % 2 else -1), 2 * k - 10, "horde")
    end = time.time() + 70
    armed = set()
    while time.time() < end and left("horde"):
        armed |= set(re.findall(r'"minecraft:(\w+)"', p.run("execute as @e[type=mannequin] run data get entity @s equipment.mainhand.id", 0.3)))
        p.op.pump(0.4)
    expect(not left("horde"), f"the whole village holds against twelve ({left('horde')} left after {70 - (end - time.time()):.0f} s, held {sorted(armed)})")
    p.op.pump(20.0)
    after = p.run("execute as @e[type=mannequin] run data get entity @s equipment.mainhand.id", 0.4)
    expect("iron_sword" not in after and "iron_axe" not in after, "and puts its weapons away")
    p.run("gamerule spawn_mobs true")


def animals(p):
    """The people of the Hearth help against wild animals that go for a player, and leave the others alone."""
    x, y, z, maren, where, held, far, left, ground, summon, playing = at_the_fire(p)
    post = where()

    def fight(tag, secs=45):
        armed, end = False, time.time() + secs
        while time.time() < end and left(tag):
            armed |= "iron_sword" in held()
            p.op.pump(0.4)
        return armed

    # Quiet ones, and a tame one that is after a player.
    p.run("gamemode survival")
    p.run("effect give SagaOp resistance 600 4 true")
    summon("polar_bear", 9, 12, "quiet")
    summon("wolf", 7, 9, "quiet")
    summon("wolf", 10, 9, "tame", "Owner:[I;1,2,3,4]")
    p.run("damage @e[tag=tame,limit=1] 1 minecraft:player_attack by SagaOp", 0.1)
    armed, end = False, time.time() + 10
    while time.time() < end:
        armed |= "iron_sword" in held()
        p.op.pump(0.4)
    expect(left("quiet") == 2 and left("tame") == 1 and not armed, f"quiet animals and tame ones are left alone ({left('quiet')}, {left('tame')}, sword {armed})")
    p.run("kill @e[tag=quiet]")
    p.run("kill @e[tag=tame]")
    # A frostbite needs no reason.
    summon("frostbite", 12, 9, "cold")
    armed = fight("cold")
    expect(armed and not left("cold"), f"Maren helps against a frostbite (sword {armed}, {left('cold')} left)")
    # Whatever hurts a player is an enemy, even without a target.
    summon("cow", 9, 9, "mad")
    p.run("effect clear SagaOp resistance", 0.1)
    p.run("damage SagaOp 1 minecraft:mob_attack by @e[tag=mad,limit=1]", 0.1)
    p.run("effect give SagaOp resistance 600 4 true")
    armed = fight("mad")
    expect(armed and not left("mad"), f"and against whatever hurt a player (sword {armed}, {left('mad')} left)")
    for kind in ("polar_bear", "wolf"):
        summon(kind, 9, 9, kind)
        p.run(f"damage @e[tag={kind},limit=1] 1 minecraft:player_attack by SagaOp", 0.1)
        armed = fight(kind)
        expect(armed and not left(kind), f"Maren helps against a {kind} (sword {armed}, {left(kind)} left)")
    # A boar, which goes for whoever comes too near.
    p.run("animals bring boar", 0.3)
    p.run("tag @e[type=wilderkin:boar] add boar")
    there = left("boar")
    end = time.time() + 40
    armed = False
    while time.time() < end and left("boar"):
        armed |= "iron_sword" in held()
        p.run("execute at @e[tag=boar,limit=1] run tp SagaOp ~2 ~ ~", 0.4)
        if armed:
            break
    # The player stays near it.
    end = time.time() + 30
    while time.time() < end and left("boar"):
        p.run("execute at @e[tag=boar,limit=1] run tp SagaOp ~2 ~ ~", 1.0)
    expect(there == 1 and armed and not left("boar"), f"and against a boar (sword {armed}, {left('boar')} left)")
    # A friend of a player's.
    p.run("animals away")
    p.run("animals bring boar friend", 0.4)
    data = p.run("data get entity @e[type=wilderkin:boar,limit=1]", 0.4)
    expect("friend:" in data, f"a friend is known as one ({len(data)})")
    p.run("animals away")
    p.op.pump(16.0)
    expect(far(where(), post) < 0.1 and "book" in held(), "and she goes back to her book")


DEAD = next(q["id"] for q in QUESTS.values() if any(t.startswith("kill dead 12") for s in q["steps"] for t in s))


def works(p):
    """How far the houses are."""
    p.sync()
    for _ in range(40):
        for line in p.op.run("saga works", 0.3):
            if line.startswith("["):
                return {h["house"]: h for h in json.loads(line)}
    raise SystemExit("no answer to /saga works")


def build(p):
    """The first houses: only stakes at first, and then block by block from what one brings."""
    x, y, z = p.hearth()
    p.run("saga reset", 0.5)
    p.run("clear SagaOp")
    p.run("gamerule spawn_mobs false")
    p.run("time set 1000")
    p.run("gamemode creative")
    p.tp(x + 0.5, y + 1, z + 6.5, 1.0)
    expect(works(p) == {}, "at first there is only the fire")
    p.finish("wake")
    p.take("first_night")
    p.finish("first_night")
    for _ in range(60):  # The trees round the fire are felled first.
        w = works(p)
        if len(w) > 1:
            break
        p.op.pump(1.5)
    expect(set(w) == {"inn", "forge"}, f"two plots are staked out ({set(w)})")
    expect(all(h["missing"] > 200 and h["parts"] == [0, 0, 0] and h["paid"] == 0 for h in w.values()), f"and nothing is built ({w})")
    inn = w["inn"]
    fx, fy, fz = inn["front"]
    p.tp(fx + 2, fy + 1, fz + 2, 1.0)
    for _ in range(20):  # She comes on foot, over even ground from far away.
        p.op.pump(1.5)
        if "Added" in p.run(f"execute positioned {fx} {fy} {fz} run tag @e[type=mannequin,distance=..0.9,sort=nearest,limit=1] add nell", 0.3):
            break

    def nell():
        for _ in range(5):  # (A busy server answers late.)
            at = nums(p.run("data get entity @e[tag=nell,limit=1] Pos", 0.2))
            if len(at) == 3:
                return at
        return []

    def held():
        return p.run("data get entity @e[tag=nell,limit=1] equipment.mainhand.id", 0.2)

    at = nell()
    expect(at and abs(at[0] - fx) + abs(at[2] - fz) < 1.0, f"Nell stands before her stakes ({at}, {inn['front']})")
    p.op.pump(6.0)
    expect(works(p)["inn"]["missing"] == inn["missing"], "and nothing happens by itself")
    expect(p.take("inn"), "she asks for stone")
    q, seen = QUESTS["inn"], [inn["missing"]]
    # Ground of the site that one can reach from before it.
    reach = [round(f + (m - f) * 0.45 - 0.5) for f, m in ((fx, inn["at"][0] + 0.5), (fz, inn["at"][2] + 0.5))]
    p.tp(fx + (fx - inn["at"][0] - 0.5) * 0.1, fy + 0.1, fz + (fz - inn["at"][2] - 0.5) * 0.1, 0.5)
    for part in (1, 2, 3):
        p.bring(q, part - 1)
        p.op.pump(1.5)
        p.talk("nell")
        p.op.close()
        a = p.status()["active"]["inn"]
        expect(a["stage"] == part, f"what part {part} takes is handed over ({a})")
        moved, axe, end, t0, big = 0.0, False, time.time() + 240, time.time(), 0
        while time.time() < end:
            h = works(p)["inn"]
            big = max(big, seen[-1] - h["missing"]) if part > 1 or h["parts"][0] else big
            seen.append(h["missing"])
            at = nell()
            if at:
                moved = max(moved, abs(at[0] - fx) + abs(at[2] - fz))
            axe = axe or "iron_axe" in held()
            if part == 1 and h["parts"][0] < 90 and time.time() - t0 > 12:
                p.bring(q, 1)  # The logs are there already, but the floor is not.
                p.talk("nell")
                p.op.close()
                if p.status()["active"]["inn"]["stage"] != 1:
                    expect(False, "the logs are taken before the floor lies")
            if part == 2:
                # A helping hand: a click on the site.
                for _ in range(6):
                    p.op.use_on(reach[0], inn["at"][1], reach[1])
                    p.op.pump(0.25)
            if h["parts"][part - 1] >= 100:
                break
        took = time.time() - t0
        later = works(p)["inn"]["parts"][part:]
        expect(h["parts"][part - 1] == 100 and all(k == 0 for k in later), f"part {part} is done after {took:.0f} s, and the next has not begun ({h['parts']})")
        expect(moved > 3 and axe, f"Nell is at it, with an axe, all round the house ({moved:.1f}, {axe})")
        if part == 2:
            expect(took < 60, f"with a helping hand it goes quicker ({took:.0f} s)")
        expect(big < 120, f"it grows bit by bit (at most {big} blocks between two looks)")
    p.op.pump(10.0)
    h = works(p)["inn"]
    expect(h["missing"] == 0, f"all of the inn is there ({h})")
    expect(h["at"] == inn["at"], f"and where its stakes were ({inn['at']})")
    # (Trees that stood on the plot were felled, and their leaves drop saplings and sticks for a while.)
    house = open(os.path.join(FOLDER, "../data/structure/inn.nbt"), "rb").read()
    made_of = {m.decode().replace("potted_", "").replace("wall_", "") for m in re.findall(rb"minecraft:[a-z_]+", gzip.decompress(house) if house[:2] == b"\x1f\x8b" else house)}
    lie = re.findall(r'data: "([^"]+)', p.run(f"execute positioned {fx} {fy} {fz} as @e[type=item,distance=..30] run data get entity @s Item.id", 0.5))
    fell = sorted(made_of.intersection(lie))
    expect(not fell, f"nothing of it fell off ({fell}; on the ground round it: {sorted(set(lie))})")
    a, held_now = nell(), held()
    expect(a and abs(a[0] - inn["at"][0]) < 7 and abs(a[2] - inn["at"][2]) < 7 and "shovel" in held_now, f"Nell has moved in ({a}, {held_now[-50:]})")
    expect(p.finish("inn"), "and she is glad")
    late(p)


def late(p):
    """Somebody who comes when the inn stands (after `build`)."""
    p.run("saga reset", 0.5)
    p.op.pump(3.0)
    p.finish("wake")
    p.take("first_night")
    p.finish("first_night")
    p.op.pump(2.0)
    p.talk("nell")
    said = p.through()
    p.page.pick("Close", 0.4)
    expect("helped put this place up" in said.replace("\n", " ") and "inn" in done_of(p), f"whoever comes later meets her in it ({said!r}, {done_of(p)})")
    p.run("gamerule spawn_mobs true")


def own(p):
    """What players may put down at the Hearth, and the house of their own (best in a world where nobody has played)."""
    x, y, z = p.hearth()
    op = p.op

    def block(at, what):
        return "passed" in p.run(f"execute if block {at[0]} {at[1]} {at[2]} {what}", 0.15).lower()

    def put(item, at, on=(0, -1, 0), face=1):
        """Puts a block at a place, by using the one beside it."""
        p.run(f"item replace entity SagaOp weapon.mainhand with {item}", 0.15)
        op.use_on(at[0] + on[0], at[1] + on[1], at[2] + on[2], face)
        op.pump(0.4)

    def dig(at):
        op.move(*op.pos)  # (In the air one digs slowly.)
        for kind in (0, 3):
            op.dig_seq += 1
            op.send(41, vi(kind) + javabot.pos_long(*at) + bytes([1]) + vi(op.dig_seq))
            op.pump(0.6)

    def stage():
        a = p.status()["active"].get("own_house")
        return a and (a["stage"], a["have"])

    for line in ("saga reset", "clear SagaOp", "gamerule spawn_mobs false", "time set 1000", "gamemode creative"):
        p.run(line, 0.3)
    p.tp(x + 0.5, y + 1, z + 6.5, 1.0)
    p.finish("wake")
    p.run("gamemode survival")
    p.run("effect give SagaOp minecraft:haste infinite 100 true")
    # On the plaza, before any house stands.
    holes = [(i, k) for i in range(-8, 9) for k in range(-8, 9) if i * i + k * k <= 64 and "passed" in p.run(f"execute if block {x + i} {y} {z + k} #minecraft:air", 0.04).lower()]
    expect(not holes, f"its floor has no holes ({len(holes)}: {holes[:5]})")
    at = (x + 3, y + 1, z + 7)
    p.tp(x + 1.5, y + 1, z + 7.5, 0.6)
    put("minecraft:chest", at)
    expect(block(at, "minecraft:chest"), "a chest can stand on the plaza")
    p.run(f"item replace block {at[0]} {at[1]} {at[2]} container.0 with minecraft:diamond", 0.2)
    bench = (x - 2, at[1], at[2])
    put("minecraft:crafting_table", bench)
    expect(block(bench, "minecraft:crafting_table"), "and a crafting table")
    lava = (at[0] - 1, at[1], at[2])
    put("minecraft:lava_bucket", lava)
    put("minecraft:tnt", lava)
    expect(block(lava, "minecraft:air"), "but neither lava nor TNT")
    floor = (at[0], y, at[2] - 1)
    was = [block(floor, "minecraft:air"), block((floor[0], y - 1, floor[2]), "minecraft:air")]
    dig(floor)
    expect(not block(floor, "minecraft:air"), f"the plaza itself stays whole (air there and below before: {was})")
    op.chat.clear()
    dig(bench)
    expect(block(bench, "minecraft:air"), "what one has put down one can take away")
    p.run(f"setblock {bench[0]} {bench[1]} {bench[2]} minecraft:air")
    p.tp(x - 2.5, y + 1, z + 0.5, 0.6)
    fire = (x, y + 1, z - 1)
    put("minecraft:chest", (x, y + 1, z - 3))
    expect(not block((x, y + 1, z - 3), "minecraft:chest"), "nothing goes where Maren stands")

    # The quest.
    p.run("gamemode creative")
    p.take("first_night")
    p.finish("first_night")
    p.run("clear SagaOp", 0.3)
    expect(p.take("own_house"), "Maren offers a plot")
    expect("passed" in p.run("execute if items entity SagaOp container.* saga:stakes").lower(), "and hands over stakes")
    expect(stage() == (0, [0]), f"first one has to pick a spot ({stage()})")
    aim = None
    for _ in range(50):
        aim = p.status()["aim"]
        if aim and aim[0] and "good spot" in aim[1]:
            break
        op.pump(1.0)
    if not expect(aim and aim[0] and "good spot" in aim[1], f"the lantern shows a good one ({aim})"):
        return
    op.pump(15.0)
    hx, hy, hz = p.status()["aim"][0][1:]
    p.run("gamemode survival")
    p.tp(x + 0.5, y + 1, z + 12.5, 0.6)
    p.run("item replace entity SagaOp weapon.mainhand with saga:stakes", 0.3)
    op.use_on(x, y, z + 14, 1)
    op.pump(1.0)
    expect(stage()[0] == 0, "not right beside the fire")
    # (The height is that of most of the plot; its middle can lie a little higher or lower.)
    p.tp(hx + 0.5, hy + 4, hz + 0.5, 1.0)
    hy = next((h for h in range(hy + 4, hy - 8, -1) if not block((hx, h - 1, hz), "#minecraft:air") and not block((hx, h - 1, hz), "#minecraft:replaceable")), hy)
    p.tp(hx + 0.5, hy, hz + 0.5, 1.0)
    op.chat.clear()
    op.use_on(hx, hy - 1, hz, 1)
    op.pump(2.5)
    said = list(op.chat)
    expect(stage() == (1, [0, 0]), f"there the stakes are set ({stage()}, {(hx, hy, hz)}, {said}, ground {not block((hx, hy - 1, hz), 'minecraft:air')}, {p.run('saga home')!r})")
    expect(any(block((hx - 8, hy + k, hz - 8), "minecraft:oak_fence") for k in range(-8, 9)), "and seen")

    # A hut, five by five; the land under it is made even first.
    a, b = hy - 1, hy + 3
    p.tp(hx + 20.5, hy + 5, hz + 0.5, 0.5)
    p.run(f"fill {hx - 4} {a} {hz - 4} {hx + 4} {a} {hz + 4} minecraft:stone")
    p.run(f"fill {hx - 4} {hy} {hz - 4} {hx + 4} {hy + 9} {hz + 4} minecraft:air")
    p.run(f"fill {hx - 2} {hy} {hz - 2} {hx + 2} {b} {hz + 2} minecraft:oak_planks hollow")
    p.run(f"fill {hx - 1} {a} {hz - 1} {hx + 1} {a} {hz + 1} minecraft:stone")
    p.run(f"fill {hx - 1} {hy} {hz - 1} {hx + 1} {hy} {hz + 1} minecraft:air")
    p.run(f"setblock {hx + 1} {b} {hz} minecraft:air")
    op.chat.clear()
    p.tp(hx + 0.5, hy, hz + 0.5, 0.5)
    op.pump(4.0)
    expect(stage() == (1, [0, 0]), f"with a hole in the roof it is no house yet ({stage()})")
    p.run(f"setblock {hx + 1} {b} {hz} minecraft:oak_planks")
    op.pump(4.0)
    expect(stage() == (1, [1, 0]), f"walls and a roof ({stage()})")
    p.run(f"fill {hx} {hy} {hz + 2} {hx} {hy + 1} {hz + 2} minecraft:air")
    put("minecraft:oak_door", (hx, hy, hz + 2))
    expect(block((hx, hy, hz + 2), "minecraft:oak_door"), "on the plot one may build")
    op.pump(4.0)
    expect((stage() or (0,))[0] == 2, f"and a door ({stage()})")
    put("minecraft:chest", (hx - 1, hy, hz - 1))
    put("minecraft:torch", (hx + 1, hy, hz - 1))
    p.run(f"setblock {hx + 1} {hy} {hz} minecraft:red_bed[facing=south,part=foot]")
    p.run(f"setblock {hx + 1} {hy} {hz + 1} minecraft:red_bed[facing=south,part=head]")
    op.pump(4.0)
    expect(stage() == (3, []), f"a chest, a light and a bed ({stage()})")
    expect(p.status()["aim"][1] == "Maren Vale", "Maren wants to hear of it")
    p.run("gamemode creative")
    p.tp(x + 0.5, y + 1, z + 6.5, 1.0)
    expect(p.finish("own_house"), "and she writes it down")
    op.pump(1.0)
    expect("passed" not in p.run("execute if items entity SagaOp container.* saga:stakes").lower(), "the stakes are given back")
    expect(block((hx, hy, hz + 2), "minecraft:oak_door") and block((hx - 1, hy, hz - 1), "minecraft:chest"), "the house stays as it was built")

    # Somebody else.
    other = join("SagaGuest", p.out + "/guest")
    p.run("gamemode survival SagaGuest")
    p.run(f"tp SagaGuest {hx + 3.5} {hy} {hz + 0.5}", 1.0)
    p.run("effect give SagaGuest minecraft:haste infinite 100 true")

    def dig_as(at):
        other.move(*other.pos)
        for kind in (0, 3):
            other.dig_seq += 1
            other.send(41, vi(kind) + javabot.pos_long(*at) + bytes([1]) + vi(other.dig_seq))
            other.pump(0.6)

    wall = (hx + 2, hy + 1, hz)
    dig_as(wall)
    expect(block(wall, "minecraft:oak_planks"), "nobody else breaks it down")
    p.run(f"tp SagaGuest {hx + 0.5} {hy} {hz + 0.5}", 0.8)
    other.pump(0.3)
    other.events.clear()
    other.use_on(hx - 1, hy, hz - 1, 1)
    other.pump(0.6)
    expect(not other.opened(), "nor opens the chest in it")
    p.run(f"tp SagaGuest {x + 1.5} {y + 1} {z + 7.5}", 1.0)
    dig_as(at)
    expect(block(at, "minecraft:chest"), "nor takes what another has put down at the fire")
    p.run("saga goto own_house SagaGuest", 0.5)
    p.run(f"tp SagaGuest {hx + 3.5} {hy} {hz + 0.5}", 1.0)
    p.run("item replace entity SagaGuest weapon.mainhand with saga:stakes", 0.4)
    op.close()
    other.pump(0.5)
    other.use_on(hx + 3, hy - 1, hz + 1, 1)
    other.pump(0.5)
    p.sync()
    p.shown()
    expect("SagaGuest" in p.page.body, f"a guest asks to live there too ({p.page.body!r})")
    p.page.pick("Welcome in", 0.5)
    expect("SagaGuest" in p.run("saga home", 0.3), "and is let in")
    other.pump(0.5)
    dig_as(wall)
    expect(block(wall, "minecraft:air"), "then they may build there as well")
    p.run(f"tp SagaGuest {hx + 0.5} {hy} {hz + 0.5}", 0.8)
    other.pump(0.3)
    other.events.clear()
    other.use_on(hx - 1, hy, hz - 1, 1)
    other.pump(0.6)
    expect(other.opened(), "and the chest opens for them")
    p.run("saga home remove SagaGuest", 0.3)
    other.sock.close()
    p.run("gamerule spawn_mobs true")


GAMES = "zombie zombie_villager husk drowned skeleton stray bogged parched spider cave_spider creeper enderman witch slime phantom".split()
OURS = "mosscrawl glowspin dunestalk rimecrawl weaverling briarfuse rimefuse emberfuse stormfuse splitfuse".split()


def calm(p):
    """Few monsters around somebody who has only begun, and more and worse ones for whoever is far on."""
    x, _, z = p.hearth()
    p.run("saga reset", 0.5)
    p.run("gamemode creative")
    p.run("difficulty hard")
    p.run("gamerule advance_time false")
    p.run("time set 18000")

    def count(kinds):
        n = 0
        for k in kinds:
            m = re.search(r"Count: (\d+)", p.run(f"execute if entity @e[type={k},distance=..128]", 0.15))
            n += int(m.group(1)) if m else 0
        return n

    def look(dx):
        p.tp(x + dx, 120, z, 3.0)
        p.run(f"spreadplayers {x + dx} {z} 0 20 false SagaOp", 1.0)
        p.run("kill @e[type=!player,distance=..160]", 1.0)
        p.op.pump(30.0)
        nasty = count(["creeper", "witch", "enderman", "phantom", "cave_spider"])
        ours = count([f"uniquemobs:{o}" for o in OURS])
        return count(GAMES), nasty, ours

    p.op.pump(4.0)
    expect(p.status()["peril"] == 0.25, "a quarter of the usual at first")
    first = look(700)
    expect(0 < first[0] + first[2] <= 24 and first[1] <= 3, f"few come up, and hardly a nasty one {first}")
    last = [q for q in QUESTS.values() if not q.get("side") and q.get("chapter") == 11][-1]["id"]
    p.run(f"saga goto {last}", 0.5)
    p.op.pump(4.0)
    expect(p.status()["peril"] == 2.0, f"twice the usual in the last chapter ({last})")
    late = look(1500)
    expect(late[0] + late[2] > 1.7 * (first[0] + first[2]) and late[1] + late[2] > 3 + first[1] + first[2], f"many, and more of the bad ones {late}")
    p.run("gamerule advance_time true")


def snow(p):
    """Nothing the story shows at the fire stands in snow: Bedrock would draw it black."""
    x, y, z = p.hearth()
    p.run("saga reset", 0.5)
    p.run("gamemode creative")
    p.run("gamerule random_tick_speed 0")
    p.tp(x + 0.5, y + 3, z + 0.5, 1.0)
    p.finish("wake")
    p.take("first_night")
    p.finish("first_night")

    def fall():
        for layers in (1, 3, 6):  # All that is open gets snow, of three depths.
            p.run(f"fill {x - 8} {y + 1} {z - 8 + layers} {x + 8} {y + 1} {z + 8} minecraft:snow[layers={layers}] replace minecraft:air", 0.2)

    def lies(cx, cz):
        return "passed" in p.run(f"execute if block {cx} {y + 1} {cz} minecraft:snow", 0.15).lower()

    for when in ("snow that lay there first", "snow that falls later"):
        fall()
        p.op.pump(7.0)
        p.sync()
        up = {}
        for line in p.op.run("saga shows", 0.4):
            if line.startswith("["):
                up = {k: (a, b, c) for k, a, b, c, _ in json.loads(line)}
        expect({"woodpile", "book1"} <= set(up), f"the wood and the book are there ({up})")
        for k in ("woodpile", "book1"):
            a, _, c = up[k]
            cells = {(math.floor(a + e), math.floor(c + f)) for e in (-0.4, 0.4) for f in (-0.4, 0.4)}
            left = [at for at in cells if lies(*at)]
            expect(not left, f"{when}: {k} stands free ({sorted(cells)}, snow in {left})")
        expect(lies(x + 5, z + 4) and lies(x - 1, z + 6), f"{when}: the rest of it stays")


def level(p):
    """The owner has the land of the village shaped: what a player put there stays, and the plaza."""
    x, y, z = p.hearth()
    p.run("gamemode creative")
    p.run("item replace entity SagaOp weapon.mainhand with minecraft:cobblestone 64")
    p.tp(x + 14.5, y + 30, z - 13.5, 2.0)
    # A heap in the way of everything, on a pillar that nothing natural has.
    top = y + 9
    p.run(f"fill {x + 14} {y - 3} {z - 14} {x + 14} {top} {z - 14} minecraft:dirt", 0.3)
    p.tp(x + 15.5, top + 1, z - 13.5, 0.8)
    p.op.use_on(x + 14, top, z - 14)
    p.op.pump(0.6)
    there = lambda dy, what: "passed" in p.run(f"execute if block {x + 14} {top + dy} {z - 14} {what}", 0.3).lower()
    expect(there(1, "minecraft:cobblestone"), "a player builds near the fire")
    said = p.run("saga hearth level", 0.5)
    expect("leveled" in said, f"the owner has the land shaped ({said[:80]!r})")
    for _ in range(60):
        p.op.pump(1.0)
        said = p.run("saga hearth level", 0.3)
        if "already" not in said:
            break
    expect("leveled" in said, f"it is done after a while ({said[:80]!r})")
    expect(there(1, "minecraft:cobblestone") and there(0, "minecraft:dirt") and there(-4, "minecraft:dirt"), "what the player built stands as it was")
    expect("passed" in p.run(f"execute if block {x} {y + 1} {z} minecraft:campfire", 0.3).lower(), "and so does the fire")


PARTS = {"start": start, "story": story, "side": side, "fights": fights, "siege": siege, "finale": finale, "finale2": finale2, "places": places, "lost": lost, "guard": guard, "guard2": guard2, "animals": animals, "build": build, "own": own, "late": late, "calm": calm, "snow": snow, "level": level}


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    os.makedirs(out, exist_ok=True)
    # The bot writes down each packet it gets, gigabytes in a whole story.
    javabot.open = lambda path, *a, **k: io.BytesIO() if str(path).startswith(out) else open(path, *a, **k)
    javabot.setup(host, port, out, {})
    p = Player(out)
    for part in sys.argv[5:] or PARTS:
        print(f"== {part}", flush=True)
        PARTS[part](p)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
