#!/usr/bin/env python3
"""End-to-end test of the Byways plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository). It plays every
encounter through, more than one way.

The server runs in offline mode on a flat world with byways.wasm in plugins/, allow_flight =
true, no spawn protection, and ops.json naming ByOp0 to ByOp5 at level 4:

    python3 tools/byways_bot.py ops > <server folder>/ops.json
    FLINT_LANG=<vanilla dir>/lang_en.json \\
    python3 tools/byways_bot.py <flint tools folder> <host> <port> <outdir> [--as N] [encounter ...]

Without names it plays all of them, which takes a while: up to six can play at once on one
server, each with a number and names of its own. `road` tests that they begin by themselves.
"""

import hashlib
import json
import math
import re
import sys
import time
import traceback
import uuid


def op_id(name):
    h = bytearray(hashlib.md5(b"OfflinePlayer:" + name.encode()).digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(f"ByOp{n}"), "name": f"ByOp{n}", "level": 4, "bypassesPlayerLimit": False} for n in range(6)]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import vi  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import bars, join  # noqa: E402

RESULTS = []


class Nowhere:
    def write(self, _):
        pass


# (The client keeps every packet in a file, which is gigabytes after some encounters.)
javabot.open = lambda *_: Nowhere()


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


class Over(Exception):
    """The encounter has ended."""


class Play:
    def __init__(self, n, out):
        self.name = f"ByOp{n}"
        self.op = join(self.name, out)
        self.page = Page(self.op)
        self.home = (n * 1500 + 500.5, 500.5)
        self.said, self.last = [], {}
        self.run("gamemode survival")
        self.run(f"effect give {self.name} resistance infinite 4 true")
        self.run(f"effect give {self.name} saturation infinite 0 true")

    def run(self, line, secs=0.12):
        return " ".join(self.op.run(line.replace("@me", self.name), secs))

    # What goes on.

    def look(self, over_is_fine=False):
        """My encounter as the plugin reports it."""
        for _ in range(8):
            for line in self.op.run("byways status all", 0.12):
                if "{" in line:
                    told = json.loads(line[line.index("{") :])
                    self.last = next((r for r in told["running"] if r["player"] == self.name), None)
                    if self.last is None:
                        if over_is_fine:
                            return None
                        raise Over()
                    for s in self.last["said"]:
                        if s not in self.said[-30:]:
                            self.said.append(s)
                    return self.last
        raise SystemExit("no answer to /byways status all")

    def who(self, name):
        found = [c for c in self.look()["cast"] if c["name"] == name]
        if not found:
            raise SystemExit(f"nobody is called {name}: {[c['name'] for c in self.last['cast']]}")
        return found[0]

    def is_there(self, name):
        return any(c["name"] == name for c in self.look()["cast"])

    def heard(self, words, secs=30):
        """Waits until somebody said this."""
        end = time.time() + secs
        while time.time() < end:
            try:
                self.look()
            except Over:
                return any(words in s for s in self.said)
            if any(words in s for s in self.said):
                return True
            self.op.pump(0.15)
        return False

    def over(self, secs=60):
        end = time.time() + secs
        while time.time() < end:
            if self.look(True) is None:
                return True
            self.op.pump(0.3)
        return False

    # What I do.

    def tp(self, x, y, z, secs=0.25):
        self.run(f"tp @me {x:.2f} {y:.2f} {z:.2f}", secs)

    def near(self, name, far=2.6, turn=0):
        """Goes to somebody, on the side they look to, and looks at them."""
        x, y, z = self.who(name)["at"]
        a = math.radians(self.last["yaw"] + turn)
        self.tp(x - math.sin(a) * far, self.ground, z + math.cos(a) * far)
        self.see(x, y, z)

    def see(self, x, y, z):
        self.op.look_at(x, y + 1.4, z)
        self.op.pump(0.05)

    def walk(self, x, z, step=0.21, each=None, stop=0.3):
        """On foot, in a straight line."""
        while (far := math.hypot(x - self.op.pos[0], z - self.op.pos[2])) > stop:
            k = min(1, step / far)
            px, py, pz = self.op.pos
            self.op.rot = [-math.degrees(math.atan2(x - px, z - pz)), self.op.rot[1]]
            self.op.look(*self.op.rot)
            self.op.move(px + (x - px) * k, py, pz + (z - pz) * k)
            self.op.pump(0.05)
            if each and each():
                return

    def click(self, name):
        self.op.pk.clear()
        self.op.send(26, vi(self.who(name)["id"]) + vi(0) + b"\0" + b"\0")
        self.op.pump(0.2)

    def hit(self, name, secs=0.2):
        self.op.send(1, vi(self.who(name)["id"]))
        self.op.pump(secs)

    def answer(self, name, words, secs=40):
        """Waits until they ask something, and gives this answer."""
        end = time.time() + secs
        while time.time() < end:
            if not self.is_there(name):  # (They may come back.)
                self.op.pump(0.3)
                continue
            self.click(name)
            if self.page.look().title == name and words is not None:
                if not any(n.startswith(words) for n in self.page.names()):
                    self.op.close()
                    self.op.pump(0.4)
                    continue
                self.page.pick(words, 0.2)
                return True
            self.op.pump(0.3)
        expect(False, f"{name} asks something that is answered with {words!r}")
        return False

    def has(self, item):
        m = re.search(r"Found (\d+)", self.run(f"clear @me {item} 0", 0.2))
        return int(m[1]) if m else 0

    def on(self, right, front):
        """A place of the encounter, counted from its middle as the plugin does (`Stage::on`)."""
        x, _, z = self.last["at"]
        a = math.radians(self.last["yaw"])
        fx, fz = -math.sin(a), math.cos(a)
        return x + fx * front + fz * right, z + fz * front - fx * right

    def at(self, right, front, sneak=False):
        """Stands there and looks to the middle."""
        x, z = self.on(right, front)
        self.op.sneak(sneak)
        self.tp(x, self.ground, z)
        self.see(self.last["at"][0], self.ground, self.last["at"][2])

    def things(self, kind, holds, far=70, wait=True):
        """Where the displays of this block or item are, nearest first."""
        nbt = f'{{block_state:"minecraft:{holds}"}}' if kind == "block" else f'{{item:{{id:"minecraft:{holds}"}}}}'
        for _ in range(12):
            told = self.run(f"execute at @me as @e[type={kind}_display,distance=..{far},sort=nearest,nbt={nbt}] run data get entity @s Pos", 0.3)
            if "Display has" in told or not wait:
                break
        return [tuple(float(n) for n in m) for m in re.findall(r"\[(-?[\d.]+)d, (-?[\d.]+)d, (-?[\d.]+)d\]", told)]

    def hints(self):
        """What stands above my hotbar now."""
        self.op.pk.clear()
        self.op.pump(0.12)
        return " ".join(bars(self.op))

    def jump(self):
        x, y, z = self.op.pos
        for up in (0.42, 0.75, 1.0, 0.75, 0.42):
            self.op.move(x, y + up, z, False)
            self.op.pump(0.05)
        self.op.move(x, y, z, True)
        self.op.pump(0.2)

    def creep(self, x, z):
        self.op.sneak(True)
        self.walk(x, z, 0.075)

    def fight(self, names, secs=60):
        """Strikes them until none is left."""
        self.run("item replace entity @me weapon.mainhand with netherite_sword[enchantments={sharpness:5}]")
        end = time.time() + secs
        while time.time() < end:
            try:
                left = [n for n in names if self.is_there(n)]
                if not left:
                    return True
                self.near(left[0], 1.8)
                self.hit(left[0], 0.6)
            except SystemExit:
                pass  # (Beaten just now.)
        return False

    def ends(self, words, secs=45):
        """The line that only somebody hears who did it right."""
        ok = expect(self.heard(words, secs), f"{self.id} ends well ({words!r}; last: {self.said[-1:]})")
        self.op.sneak(False)
        self.run("byways stop @me")
        return ok

    def got(self, item, secs=12):
        end = time.time() + secs
        while time.time() < end and not self.has(item):
            self.op.pump(0.2)
        expect(self.has(item), f"{self.id} gives {item}")

    def start(self, id, before=None):
        """Empties the place and my bag, and begins it ahead of me."""
        self.id = id
        self.said = []
        self.op.sneak(False)
        self.op.close()
        self.run("clear @me")
        self.home = (self.home[0], self.home[1] + 230)
        self.run(f"tp @me {self.home[0]} 0 {self.home[1]}", 0.9)
        self.run(f"spreadplayers {self.home[0]} {self.home[1]} 0 1 false @me", 0.4)
        self.run(f"execute as @me at @s run tp @s {self.home[0]} ~ {self.home[1]} 0 0", 0.5)
        self.ground = self.op.pos[1]
        if before:
            before(self)
        told = self.run(f"byways start {id} @me", 0.4)
        if not expect("blocks ahead" in told, f"{id} begins ({told[:90]})"):
            raise Over()
        return self.look()


# ---- any encounter, without knowing it ----


def roughly(p, id, way):
    """Goes to everybody there and gives the answer with this number whenever somebody asks."""
    p.start(id)
    p.run("give @me gold_ingot 9"), p.run("give @me emerald 20"), p.run("give @me bread 9")
    end, picks = time.time() + 70, 0
    try:
        while time.time() < end:
            cast = p.look()["cast"]
            for c in cast[:4]:
                if not p.is_there(c["name"]):
                    continue
                p.near(c["name"], 2.4)
                p.op.pump(0.6)
                p.click(c["name"])
                names = p.page.look().names()
                if p.page.title == c["name"] and names:
                    p.page.pick(names[min(way, len(names) - 1)], 0.2)
                    picks += 1
    except (Over, SystemExit):
        pass
    p.run("byways stop @me")
    for s in p.said:
        print("   ", s)
    print(f"   {picks} answers, {len(p.said)} lines")


PLAYS = {}


def play(f):
    PLAYS[f.__name__] = f
    return f


# ---- those with something to do, done right ----


@play
def letter(p):
    p.start("letter"), p.near("Pell"), p.answer("Pell", "Give it")
    p.heard("Straight at it")
    while not p.is_there("Ada"):
        p.op.pump(0.2)
    p.near("Ada")
    p.heard("You're not Pell")
    end = time.time() + 25
    while time.time() < end and not any(p.has(i) for i in ("emerald", "leather_helmet", "diamond")):
        p.op.pump(0.5)
    expect(time.time() < end, "letter pays")
    p.over()


@play
def cart(p):
    p.start("cart"), p.near("Bram"), p.answer("Bram", "All right")
    p.at(-1.6, 2.4, True)
    end = time.time() + 25
    while time.time() < end and not p.heard("Stay just like that", 0.3) and not p.heard("grew there", 0.3):
        pass
    p.op.sneak(False)
    if any("Stay just" in s for s in p.said):
        p.op.pump(1.5)
        p.fight(["Robber"])
        p.got("emerald")
    else:
        p.near("Bram"), p.answer("Bram", "The one that rattles"), p.ends("Horseshoes")


@play
def loose_horse(p):
    p.start("loose_horse")
    p.op.pump(2)
    p.op.sneak(True)
    p.near("The horse", 1.6)
    p.op.pump(1)
    p.op.sneak(False)
    for _ in range(12):
        p.near("Dot", 2.5), p.op.pump(1)
        if any("BAD girl" in s for s in p.said):
            break
    p.ends("more than fair")


@play
def child(p):
    p.start("child"), p.near("Pim"), p.answer("Pim", "Shall we")
    while not p.is_there("Pim's mother"):
        p.op.pump(0.2)
    p.near("Pim's mother"), p.ends("Your turn to hide")


@play
def mapmaker(p):
    p.start("mapmaker"), p.near("Linnea"), p.answer("Linnea", "Plains")
    p.heard("Which way is north")
    p.op.look(180, 0), p.op.sneak(True), p.op.pump(0.5), p.op.sneak(False)
    p.near("Linnea"), p.answer("Linnea", f"About {int(p.last['at'][1])}.")
    p.got("compass", 25)
    p.run("byways stop @me")


@play
def pot_shots(p):
    p.start("pot_shots"), p.near("Sorrel"), p.answer("Sorrel", "You're on")
    p.op.pump(0.6)
    for x in (-3.0, 0.0, 3.0):
        for _ in range(2):
            p.at(x, -2.6)
            wx, wz = p.on(x, -5.5)
            yaw, pitch = p.op.look_at(wx, p.ground + 1.42, wz)
            p.op.pump(0.1), p.op.use_item(yaw, pitch), p.op.pump(0.7)
            if len(p.things("block", "decorated_pot", 20, False)) < {-3.0: 3, 0.0: 2, 3.0: 1}[x]:
                break
    expect(p.heard("I'd just set those up", 6) or p.heard("I taught you", 3), f"three pots are broken ({p.said[-2:]})")


@play
def cups(p):
    p.start("cups"), p.run("give @me emerald 2"), p.near("Quill")
    for n in range(3):
        p.answer("Quill", "Play")
        sel = '@e[type=block_display,distance=..9,nbt={block_state:"minecraft:flower_pot"}]'
        if n < 2:
            # The one that is lifted, with the emerald under it.
            gem = '@e[type=item_display,distance=..9,nbt={item:{id:"minecraft:emerald"}},limit=1]'
            line = f"execute at @me as {gem} at @s run tag {sel.replace('distance=..9', 'sort=nearest,limit=1')} add bw{p.name}"
            while "dded tag" not in p.run(line, 0.1):
                pass
        end = time.time() + 15
        while time.time() < end and "Which one?" not in p.look()["said"][-1]:
            p.op.pump(0.1)
        p.op.pump(0.5)
        if n == 2:
            p.click("Quill")
            break
        told = p.run(f"data get entity @e[tag=bw{p.name},limit=1] Pos", 0.2)
        x, z = [float(v) for v in re.search(r"\[(-?[\d.]+)d, -?[\d.]+d, (-?[\d.]+)d", told).groups()]
        cup = min((c for c in p.look()["cast"] if c["name"] == "cup"), key=lambda c: math.hypot(c["at"][0] - x, c["at"][2] - z))
        p.op.send(26, vi(cup["id"]) + vi(0) + b"\0\0"), p.op.pump(0.2)
        p.run(f"tag @e[tag=bw{p.name}] remove bw{p.name}", 0.1)
        p.op.pump(2)
        p.look(), p.near("Quill")
    p.ends("never saw me")


@play
def race(p):
    p.start("race"), p.near("Tam"), p.answer("Tam", "Go on")
    flag = p.things("block", "red_banner", 120)[0]
    p.heard("GO!")
    p.tp(flag[0] + 1, p.ground, flag[2]), p.ends("what it feels like")


@play
def duel(p):
    p.start("duel"), p.near("Ysolde"), p.answer("Ysolde", "Ready")
    for _ in range(2):
        n = len(p.op.sounds)
        end = time.time() + 12
        while time.time() < end and not any("bell.use" in s[0] for s in p.op.sounds[n:]):
            p.op.pump(0.02)
        p.op.send(1, vi(p.last["cast"][0]["id"])), p.op.pump(2.0)
    p.ends("for three years")


@play
def stone_sword(p):
    p.start("stone_sword"), p.run("give @me emerald 3"), p.near("Ambrose"), p.answer("Ambrose", "Pull it")
    hold = p.who("The sword in the stone")["id"]
    p.at(0, 1.9), p.op.pump(0.5)
    for _ in range(60):
        p.op.send(1, vi(hold)), p.op.pump(0.05)
    p.ends("Hail, I suppose")


@play
def wolves(p):
    p.start("wolves"), p.run("give @me beef 3")
    p.at(0, 6), p.heard("They're hungry")
    for n in range(3):
        p.op.drop_one(), p.op.pump(4)
    p.ends("Not a scratch")


@play
def toll(p):
    p.start("toll"), p.near("Magpie"), p.answer("Magpie", "No.")
    p.heard("Not the face"), p.op.pump(1)
    expect(p.fight(["Hob", "Little Hob"]), "both Hobs are beaten")
    p.near("Magpie"), p.answer("Magpie", "Go home"), p.ends("Honest work")


@play
def knight(p):
    p.start("knight"), p.run("give @me bread 2"), p.near("Sir Odo"), p.answer("Sir Odo", "Here, take")
    p.answer("Sir Odo", "I'll do it")
    while not p.is_there("The Bristleback"):
        p.op.pump(0.2)
    p.near("The Bristleback", 9), p.op.pump(1)
    p.fight(["The Bristleback"]), p.op.pump(1)
    p.near("Sir Odo"), p.answer("Sir Odo", "That you did it"), p.got("golden_apple", 20)
    p.over()


@play
def giant(p):
    p.start("giant")
    p.at(5.5, 20, True)
    p.creep(*p.on(5.5, 6.8)), p.click("The giant's bag")
    expect(p.has("emerald") == 6, "the giant sleeps on, and his bag is lighter")
    p.op.pump(1)
    p.creep(*p.on(5.5, 26))
    p.over(20)


@play
def pickpocket(p):
    p.start("pickpocket"), p.run("give @me arrow 40"), p.heard("Bye!")
    had = p.has("arrow")
    expect(had < 40, f"he took some ({had} of 40 arrows are left)")
    p.near("Wick", 1.5), p.answer("Wick", "Give it back"), p.op.pump(1)
    expect(p.has("arrow") == 40, "and it all came back")
    p.over()


@play
def bride(p):
    p.start("bride"), p.near("Elsbeth"), p.answer("Elsbeth", "I promise")
    light = p.things("block", "soul_lantern")[0]
    p.see(light[0], p.ground, light[2]), p.op.pump(0.6)
    x, y, z = p.op.pos
    p.walk(light[0], light[2], 0.21, stop=2.5), p.op.pump(2)
    x, _, z = p.who("Elsbeth")["at"]
    p.see(x, p.ground, z), p.ends("kept your promise")


@play
def star(p):
    p.start("star"), p.op.pump(3), p.near("A fallen star", 1.8), p.click("A fallen star")
    for _ in range(3):
        p.jump()
    p.got("diamond", 14)
    p.run("byways stop @me")


@play
def funeral(p):
    p.start("funeral"), p.at(0, 9, True)
    p.ends("liked that", 60)


@play
def scarecrow(p):
    p.start("scarecrow"), p.at(0, 28), p.op.pump(1)
    for _ in range(8):
        crow = p.look()["cast"]
        x, y, z = crow[0]["at"] if crow else p.last["at"]
        p.see(x, p.ground, z), p.op.pump(0.4)
        if math.hypot(x - p.op.pos[0], z - p.op.pos[2]) < 4:
            break
        p.op.look(p.op.rot[0] + 180, 0), p.op.pump(1.8)
    p.ends("Your FACE")


@play
def double(p):
    p.start("double"), p.op.pump(0.5)
    x, _, z = p.last["at"]
    try:
        p.walk(x, z, 0.21), p.op.pump(3)
    except Over:
        pass
    p.got("amethyst_shard")


@play
def well(p):
    p.start("well"), p.run("give @me bread 3"), p.near("Somebody down there", 1.6)
    p.heard("Throw it in")
    x, _, z = p.last["at"]
    p.op.look_at(x, p.ground + 0.9, z)
    for _ in range(3):
        p.op.drop_one(), p.op.pump(3.5)
    p.answer("Somebody down there", "How many"), p.ends("I SAID one")


@play
def majesty(p):
    p.start("majesty"), p.near("Her Majesty", 4), p.op.pump(1), p.op.sneak(True)
    p.ends("Knight of the Egg", 30)


@play
def flute(p):
    p.start("flute"), p.at(0, 17, True)
    p.creep(*p.on(0, 6.5)), p.ends("the fox likes you", 40)


@play
def fox(p):
    p.start("fox")
    for _ in range(70):
        if not p.is_there("The white fox") or p.is_there("An old satchel"):
            break
        x, _, z = p.who("The white fox")["at"]
        p.walk(x, z, 0.24, stop=3.0), p.op.pump(0.2)
    end = time.time() + 20
    while time.time() < end and not p.is_there("An old satchel"):
        p.op.pump(0.3)
    p.near("An old satchel", 1.8), p.click("An old satchel"), p.got("emerald")
    p.run("byways stop @me")


@play
def ten_paces(p):
    p.start("ten_paces"), p.near("Hester"), p.answer("Hester", "Which way")
    x, _, z = p.last["at"]
    west = any("goes down, from" in s for s in p.said)
    x += -10 if west else 10
    p.heard("Just dig"), p.op.pump(4)
    p.tp(x + 1, p.ground, z), p.op.dig(math.floor(x), int(p.ground) - 1, math.floor(z)), p.op.pump(1)
    p.heard("wood noise"), p.near("Hester"), p.answer("Hester", "Nothing"), p.got("iron_shovel", 20)
    p.over()


def pool(near, far):
    """Turns the land ahead of me into water, from so near to so far."""

    def fill(p):
        x, z = p.home
        p.run(f"fill {x - 40.5:.0f} {p.ground - 1:.0f} {z + near:.0f} {x + 40.5:.0f} {p.ground - 1:.0f} {z + far:.0f} water", 0.6)

    return fill


@play
def angler(p):
    p.start("angler", pool(33, 60)), p.near("Bart", 1.5, 180)
    p.heard("dig your heels in"), p.op.pump(1)
    end = time.time() + 45
    while time.time() < end and not any("Oh, you beauty" in s or "witness" in s for s in p.said):
        if bar := p.hints():
            p.op.sneak("IT PULLS" in bar.split("it rests")[-1])
        p.look()
    p.answer("Bart", "Put it back"), p.ends("spit something")


@play
def castaway(p):
    p.start("castaway", pool(4, 90)), p.near("Cuthbert", 5), p.answer("Cuthbert", "Sorry about")
    p.heard("Not the hat"), p.op.pump(1), p.near("Cuthbert's hat", 2), p.click("Cuthbert's hat"), p.op.pump(1)
    p.near("Cuthbert", 4), p.ends("On business")


@play
def knocker(p):
    p.start("knocker")
    x, y, z = [math.floor(v) for v in p.op.pos]
    knocks = lambda: sum("stone.hit" in s[0] and "deepslate" not in s[0] for s in p.op.sounds)
    for want in (2, 4, 2):
        n, end = knocks(), time.time() + 12
        while time.time() < end:
            before = knocks()
            p.op.pump(0.7)
            if before > n and knocks() == before:
                break
        for _ in range(want):
            p.op.dig(x, y - 1, z), p.op.pump(0.2)
        p.op.pump(1.0)
    p.ends("Just get out")


@play
def cards(p):
    for _ in range(12):
        p.start("cards"), p.near("Renske"), p.answer("Renske", "I'll play")
        while True:
            p.op.pump(0.5)
            low = {w: n + 1 for n, w in enumerate("one two three four five six seven eight nine ten jack queen king".split())}
            if not p.heard("The next one?", 8):
                break
            card = low[re.search(r"It's a (\w+)\.", [s for s in p.said if "The next one?" in s][-1])[1]]
            p.answer("Renske", "Higher" if card < 7 else "Lower")
            p.said = []
            p.op.pump(2.5), p.look()
            if any("laughing" in s for s in p.said) or any("up your sleeve" in s for s in p.said):
                break
        if any("up your sleeve" in s for s in p.said):
            return p.ends("away fast")
    expect(False, "cards are won once in twelve times")


@play
def muster(p):
    p.start("muster"), p.near("Bosun Crail")
    for _ in range(4):
        p.answer("Bosun Crail", "Aye"), p.op.pump(2.5)
    p.got("nautilus_shell"), p.ends("All hands")


@play
def not_today(p):
    p.start("not_today"), p.near("Mr. Pettle", 2), p.answer("Mr. Pettle", "Hold on"), p.op.sneak(True)
    p.heard("goes right through one"), p.op.sneak(False), p.near("Mr. Pettle")
    p.answer("Mr. Pettle", "Have you seen"), p.got("clock", 25)
    p.over()


@play
def day_nine(p):
    p.start("day_nine"), p.near("Percy"), p.answer("Percy", "Follow me")
    x, z = p.op.pos[0], p.op.pos[2]
    p.walk(x + 45, z, 0.2), p.ends("left my hat")


@play
def one_missing(p):
    p.start("one_missing"), p.near("Ilvane"), p.answer("Ilvane", "All right")
    for n in range(3):
        k, end = len(p.op.sounds), time.time() + 8
        star = None
        while time.time() < end and not star:
            p.op.pump(0.1)
            star = next((s[2] for s in p.op.sounds[k:] if "amethyst_block.chime" in s[0]), None)
        if star:
            p.op.look_at(*star), p.op.pump(2)
    p.ends("do the other side")


@play
def it_worked(p):
    p.start("it_worked"), p.near("Tilda Brack"), p.answer("Tilda Brack", "I'll crank")
    end = time.time() + 40
    while time.time() < end and not any("It's GOING" in s or "still there" in s for s in p.said):
        bar = re.findall(r"Steam ((?:§.\|)+|\|+)", p.hints())
        if bar and len(re.findall("§[ae]", bar[-1])) < 14:
            p.op.sneak(True), p.op.pump(0.12), p.op.sneak(False), p.op.pump(0.12)
        if time.time() % 2 < 0.15:
            p.look()
    p.ends("BOTH sides")


@play
def old_master(p):
    p.start("old_master"), p.near("Master Oren"), p.answer("Master Oren", "Yes, Master"), p.heard("Do NOTHING")
    acts = {"Down!": "s", "Jump!": "j", "Behind you!": "b", "Don't move!": "", "Look up!": "u"}
    end = time.time() + 40
    while time.time() < end and not any("compliment" in s or "goat" in s or "fence post" in s for s in p.said):
        was = p.last["said"]
        while time.time() < end and p.look(True) and p.last["said"] == was:
            pass
        if not p.last:
            break
        act = acts.get(p.last["said"][-1].split(": ", 1)[1], "")
        if act == "s":
            p.op.sneak(True), p.op.pump(0.35), p.op.sneak(False)
        elif act == "j":
            p.jump()
        elif act == "b":
            p.op.look(p.op.rot[0] + 180, 0)
        elif act == "u":
            p.op.look(p.op.rot[0], -80), p.op.pump(0.35), p.op.look(p.op.rot[0], 0)
    p.ends("That was a compliment", 5)


@play
def bounty(p):
    p.start("bounty"), p.near("Harrow"), p.answer("Harrow", "Let's go"), p.op.pump(1)
    foe = next(c["name"] for c in p.look()["cast"] if c["name"] != "Harrow")
    expect(p.fight([foe], 60), f"{foe} is beaten")
    p.answer("Harrow", "Half", 30), p.got("emerald")
    p.over()


@play
def periscope(p):
    p.start("periscope", pool(-20, 60)), p.op.pump(6)
    while not p.is_there("Captain Nemony"):
        p.op.pump(0.3)
    p.run("give @me milk_bucket")
    x, y, z = p.who("Captain Nemony")["at"]
    p.op.look_at(x, y + 1.3, z), p.op.pump(1.5)
    expect(p.page.look().title == "Captain Nemony", "the question comes to whoever looks at the captain")
    p.page.pick("Moo", 0.3), p.answer("Captain Nemony", "Here, a bucket"), p.ends("DIVE")


@play
def which_way(p):
    p.start("which_way")
    for words in ("Down.", "Try the cork"):
        end = time.time() + 25
        while time.time() < end and p.page.look().title != "Mr. Loft":
            x, y, z = p.who("Mr. Loft")["at"]
            p.op.look_at(x, y + 1.3, z), p.op.pump(0.3)
        p.page.pick(words, 0.3), p.op.pump(1), p.op.close(), p.page.__init__(p.op)
    p.ends("THANK YOU")


@play
def queue(p):
    p.start("queue"), p.answer("Edwin", "Have you tried", 60), p.ends("You'll need these")


@play
def the_cards(p):
    p.start("the_cards"), p.run("give @me emerald 1"), p.near("Madam Orsolya"), p.answer("Madam Orsolya", "Here")
    while not p.is_there("A card"):
        p.op.pump(0.2)
    p.click("A card"), p.ends("only turn them over")


def main():
    args = sys.argv[5:]
    n = 0
    if args[:1] == ["--as"]:
        n, args = int(args[1]), args[2:]
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    p = Play(n, out)
    print(p.run("tick query"), p.run("tick rate 40"))
    ways = [None]
    if args[:1] == ["--rough"]:
        ways, args = [int(w) for w in args[1].split(",")], args[2:]
    for id in args or list(PLAYS):
        for way in ways:
            print(f"---- {id}", flush=True)
            try:
                PLAYS[id](p) if way is None else roughly(p, id, way)
            except Over:
                expect(way is not None, f"{id} goes on to its end (said: {p.said[-4:]})")
            except SystemExit as e:
                expect(False, f"{id}: {e}")
            except (AttributeError, IndexError, StopIteration):
                expect(False, f"{id}: {traceback.format_exc()}")
        if not RESULTS[-1]:
            print("\n".join("    " + s for s in p.said))
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


if __name__ == "__main__":
    main()
