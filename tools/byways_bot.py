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
    p.start("letter"), p.near("Pell"), p.answer("Pell", "Hand it over")
    p.heard("Up that way! Follow the campfire smoke. Hurry")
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
    p.start("cart"), p.near("Bram"), p.answer("Bram", "Sure, I'll lift")
    p.at(-1.6, 2.4, True)
    end = time.time() + 25
    while time.time() < end and not p.heard("Hold it right there", 0.3) and not p.heard("Hold it steady... and there! Solid as new.", 0.3):
        pass
    p.op.sneak(False)
    if any("Hold it right" in s for s in p.said):
        p.op.pump(1.5)
        p.fight(["Robber"])
        p.got("emerald")
    else:
        p.near("Bram"), p.answer("Bram", "The one that rattles"), p.ends("Spare horseshoes. Wondered where those went.")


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
        if any("stubborn old mare" in s for s in p.said):
            break
    p.ends("more than fair")


@play
def child(p):
    p.start("child"), p.near("Pim"), p.answer("Pim", "Let's go look for them")
    while not p.is_there("Pim's mother"):
        p.op.pump(0.2)
    p.near("Pim's mother"), p.ends("Okay, your turn to hide!")


@play
def mapmaker(p):
    p.start("mapmaker"), p.near("Linnea"), p.answer("Linnea", "Plains")
    p.heard("Second—which way is north? Don't say it, just")
    p.op.look(180, 0), p.op.sneak(True), p.op.pump(0.5), p.op.sneak(False)
    p.near("Linnea"), p.answer("Linnea", f"About {int(p.last['at'][1])}.")
    p.got("compass", 25)
    p.run("byways stop @me")


@play
def pot_shots(p):
    p.start("pot_shots"), p.near("Sorrel"), p.answer("Sorrel", "Deal")
    p.op.pump(0.6)
    for x in (-3.0, 0.0, 3.0):
        for _ in range(2):
            p.at(x, -2.6)
            wx, wz = p.on(x, -5.5)
            yaw, pitch = p.op.look_at(wx, p.ground + 1.42, wz)
            p.op.pump(0.1), p.op.use_item(yaw, pitch), p.op.pump(0.7)
            if len(p.things("block", "decorated_pot", 20, False)) < {-3.0: 3, 0.0: 2, 3.0: 1}[x]:
                break
    expect(p.heard("All three! Just finished setting those up, to", 6) or p.heard("Alright, I know when I'm beat. Take the purse", 3), f"three pots are broken ({p.said[-2:]})")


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
        while time.time() < end and "which cup?" not in p.look()["said"][-1]:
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
    p.ends("Alright, alright, keep it down! Take the whol")


@play
def race(p):
    p.start("race"), p.near("Tam"), p.answer("Tam", "You're on")
    flag = p.things("block", "red_banner", 120)[0]
    p.heard("Go!")
    p.tp(flag[0] + 1, p.ground, flag[2]), p.ends("Alright, no excuses. You beat me clean. Here.")


@play
def duel(p):
    p.start("duel"), p.near("Ysolde"), p.answer("Ysolde", "I'm ready")
    for _ in range(2):
        n = len(p.op.sounds)
        end = time.time() + 12
        while time.time() < end and not any("bell.use" in s[0] for s in p.op.sounds[n:]):
            p.op.pump(0.02)
        p.op.send(1, vi(p.last["cast"][0]["id"])), p.op.pump(2.0)
    p.ends("Three years on the road looking for a proper ")


@play
def stone_sword(p):
    p.start("stone_sword"), p.run("give @me emerald 3"), p.near("Ambrose"), p.answer("Ambrose", "Pull the sword (1 emerald)")
    hold = p.who("The sword in the stone")["id"]
    p.at(0, 1.9), p.op.pump(0.5)
    for _ in range(60):
        p.op.send(1, vi(hold)), p.op.pump(0.05)
    p.ends("Well... congratulations, Your Majesty. You wo")


@play
def wolves(p):
    p.start("wolves"), p.run("give @me beef 3")
    p.at(0, 6), p.heard("They're just starving, not rabid. Got any mea")
    for n in range(3):
        p.op.drop_one(), p.op.pump(4)
    p.ends("Didn't even have to hurt them! Appreciate tha")


@play
def toll(p):
    p.start("toll"), p.near("Magpie"), p.answer("Magpie", "Not happening")
    p.heard("Alright boys, grab their pack!"), p.op.pump(1)
    expect(p.fight(["Hob", "Little Hob"]), "both Hobs are beaten")
    p.near("Magpie"), p.answer("Magpie", "Go find honest work"), p.ends("Honest work")


@play
def knight(p):
    p.start("knight"), p.run("give @me bread 2"), p.near("Sir Odo"), p.answer("Sir Odo", "Here, have some food")
    p.answer("Sir Odo", "I'll handle it")
    while not p.is_there("The Bristleback"):
        p.op.pump(0.2)
    p.near("The Bristleback", 9), p.op.pump(1)
    p.fight(["The Bristleback"]), p.op.pump(1)
    p.near("Sir Odo"), p.answer("Sir Odo", "Take the credit"), p.got("golden_apple", 20)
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
    p.start("pickpocket"), p.run("give @me arrow 40"), p.heard("See ya!")
    had = p.has("arrow")
    expect(had < 40, f"he took some ({had} of 40 arrows are left)")
    p.near("Wick", 1.5), p.answer("Wick", "Hand it over"), p.op.pump(1)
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
    p.ends("Gotcha!")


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
    p.heard("Oh, a visitor! Got anything interesting? Drop")
    x, _, z = p.last["at"]
    p.op.look_at(x, p.ground + 0.9, z)
    for _ in range(3):
        p.op.drop_one(), p.op.pump(3.5)
    p.answer("Somebody down there", "How many"), p.ends("Shh! Quiet, you guys! Just me!")


@play
def majesty(p):
    p.start("majesty"), p.near("Her Majesty", 4), p.op.pump(1), p.op.sneak(True)
    p.ends("Knight of the Egg", 30)


@play
def flute(p):
    p.start("flute"), p.at(0, 17, True)
    p.creep(*p.on(0, 6.5)), p.ends("You're welcome to listen—the fox seems to lik", 40)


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
    west = any("toward the setting" in s for s in p.said)
    x += -10 if west else 10
    p.heard("Don't say a word. Just go dig."), p.op.pump(4)
    p.tp(x + 1, p.ground, z), p.op.dig(math.floor(x), int(p.ground) - 1, math.floor(z)), p.op.pump(1)
    p.heard("You hit wood! That's gotta be it!"), p.near("Hester"), p.answer("Hester", "Nothing"), p.got("iron_shovel", 20)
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
    p.heard("Stand behind me and brace when it pulls! Ease"), p.op.pump(1)
    end = time.time() + 45
    while time.time() < end and not any("the size of that monster" in s or "witness" in s for s in p.said):
        if bar := p.hints():
            p.op.sneak("IT PULLS" in bar.split("it rests")[-1])
        p.look()
    p.answer("Bart", "Put it back"), p.ends("Whoa—did it just spit a treasure up onto the ")


@play
def castaway(p):
    p.start("castaway", pool(4, 90)), p.near("Cuthbert", 5), p.answer("Cuthbert", "Sorry about")
    p.heard("Whoa—my hat! Grab my sunhat before it drifts "), p.op.pump(1), p.near("Cuthbert's hat", 2), p.click("Cuthbert's hat"), p.op.pump(1)
    p.near("Cuthbert", 4), p.ends("on a business trip")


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
    p.ends("Remember: if you ever hear three fast knocks ")


@play
def cards(p):
    for _ in range(12):
        p.start("cards"), p.near("Renske"), p.answer("Renske", "I'll play")
        while True:
            p.op.pump(0.5)
            low = {w: n + 1 for n, w in enumerate("one two three four five six seven eight nine ten jack queen king".split())}
            if not p.heard("Next card?", 8):
                break
            card = low[re.search(r"Showing an? (\w+)\.", [s for s in p.said if "Next card?" in s][-1])[1]]
            p.answer("Renske", "Higher" if card < 7 else "Lower")
            p.said = []
            p.op.pump(2.5), p.look()
            if any("laughing" in s for s in p.said) or any("Paid out double" in s for s in p.said):
                break
        if any("Paid out double" in s for s in p.said):
            return p.ends("I'm going to back away slowly, and then sprin")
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
    p.heard("Fresh air! Oh, that breeze goes right through"), p.op.sneak(False), p.near("Mr. Pettle")
    p.answer("Mr. Pettle", "Have you seen"), p.got("clock", 25)
    p.over()


@play
def day_nine(p):
    p.start("day_nine"), p.near("Percy"), p.answer("Percy", "Follow me")
    x, z = p.op.pos[0], p.op.pos[2]
    p.walk(x + 45, z, 0.2), p.ends("left my hat")


@play
def one_missing(p):
    p.start("one_missing"), p.near("Ilvane"), p.answer("Ilvane", "Sure")
    for n in range(3):
        k, end = len(p.op.sounds), time.time() + 8
        star = None
        while time.time() < end and not star:
            p.op.pump(0.1)
            star = next((s[2] for s in p.op.sounds[k:] if "amethyst_block.chime" in s[0]), None)
        if star:
            p.op.look_at(*star), p.op.pump(2)
    p.ends("...Great, now I have to count the other side.")


@play
def it_worked(p):
    p.start("it_worked"), p.near("Tilda Brack"), p.answer("Tilda Brack", "I'll crank")
    end = time.time() + 40
    while time.time() < end and not any("kicking in" in s or "still there" in s for s in p.said):
        bar = re.findall(r"Steam ((?:§.\|)+|\|+)", p.hints())
        if bar and len(re.findall("§[ae]", bar[-1])) < 14:
            p.op.sneak(True), p.op.pump(0.12), p.op.sneak(False), p.op.pump(0.12)
        if time.time() % 2 < 0.15:
            p.look()
    p.ends("browned on both sides")


@play
def old_master(p):
    p.start("old_master"), p.near("Master Oren"), p.answer("Master Oren", "Alright, I'm ready"), p.heard("Good. Stand still and don't move until I give")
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
    p.ends("Take the compliment", 5)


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
    p.page.pick("Moo", 0.3), p.answer("Captain Nemony", "Here, take a bucket"), p.ends("Take her down! Not you, stay up here. Dive!")


@play
def which_way(p):
    p.start("which_way")
    for words in ("Down.", "Try the cork"):
        end = time.time() + 25
        while time.time() < end and p.page.look().title != "Mr. Loft":
            x, y, z = p.who("Mr. Loft")["at"]
            p.op.look_at(x, y + 1.3, z), p.op.pump(0.3)
        p.page.pick(words, 0.3), p.op.pump(1), p.op.close(), p.page.__init__(p.op)
    p.ends("Thanks anyway!")


@play
def queue(p):
    p.start("queue"), p.answer("Edwin", "Ever tried walking?", 60), p.ends("Take these. You're braver than I am.")


@play
def the_cards(p):
    p.start("the_cards"), p.run("give @me emerald 1"), p.near("Madam Orsolya"), p.answer("Madam Orsolya", "Here")
    while not p.is_there("A card"):
        p.op.pump(0.2)
    p.click("A card"), p.ends("Interesting draw")


# ---- those of the newer plugins ----


def near_quiet(p, name, far=2.6):
    """Goes there and waits until they have seen me."""
    p.near(name, far), p.op.pump(0.6)


def sized(p, scale):
    """Where the things of this size are."""
    told = p.run(f"execute at @me as @e[type=block_display,distance=..60,nbt={{transformation:{{scale:[{scale}]}}}}] run data get entity @s Pos", 0.12)
    return [tuple(float(n) for n in m) for m in re.findall(r"\[(-?[\d.]+)d, (-?[\d.]+)d, (-?[\d.]+)d\]", told)]


@play
def shoo(p):
    p.start("shoo"), p.near("Mrs. Marrow"), p.answer("Mrs. Marrow", "Sure thing")
    row = [p.on(k * 1.3 - 3.9, 0) for k in range(7)]
    while not p.heard("Found the net! Right on the hook where I left", 0.1):
        birds = [c["at"] for c in p.look()["cast"] if c["name"] == "A bird"]
        near = sorted((min(math.dist((x, z), r) for r in row), y, x, z) for x, y, z in birds)
        if near and near[0][0] < 3:
            p.tp(near[0][2], p.ground, near[0][3], 0.05)
    p.got("homegrown:cabbage", 30), p.ends("Saved most of the patch! Here, take your shar") if not p.heard("frightened", 5) else p.ends("Take these cabbage rolls too—made them this m")


CLUES = {"never let me touch": "Chili", "chuck them at fences": "Tomato", "no business being": "Strawberry", "wiping her eyes": "Onion", "Grandad's teeth": "Corn", "stuck out the side": "Leek"}


@play
def soup(p):
    p.start("soup"), near_quiet(p, "Bettina")
    end, what = time.time() + 30, None
    while not what and time.time() < end:
        p.look(), p.op.pump(0.3)
        what = next((v for k, v in CLUES.items() if any(k in s for s in p.said)), None)
    p.near(what, 2), p.op.pump(0.5), p.click(what)
    p.got("homegrown:chili_stew", 30), p.ends("take a few bowls")


@play
def snowballs(p):
    p.start("snowballs"), p.near("Nell", 6), p.answer("Nell", "You're on"), p.heard("no packing ice")
    end = time.time() + 60
    while time.time() < end and not p.heard("Nell, I made up the secret move. There is no ", 0.05) and not p.heard("We win! Better luck next winter!", 0.05):
        p.at(0, 7.6, True)
        for k in ("Nell", "Otis"):
            x, y, z = p.who(k)["at"]
            if y > p.ground - 0.5:
                yaw, pitch = p.op.look_at(x, y + 2.0, z)
                p.op.use_item(yaw, pitch), p.op.pump(0.25)
                break
    p.got("cookie"), p.ends("Ugh, fine, you win! Here's the fort's prize s")


@play
def last_leaf(p):
    p.start("last_leaf"), near_quiet(p, "Wren"), p.heard("Just stand right underneath them as they drif", 20)
    end = time.time() + 70
    while time.time() < end and not p.heard("That's a wish", 0.02):
        leaf = sized(p, "0.55f,0.07f,0.55f")
        if leaf:
            p.tp(leaf[0][0], p.ground, leaf[0][2], 0.03)
    p.near("Wren"), p.answer("Wren", "A wish for you, too"), p.got("golden_apple"), p.ends("No way... it actually worked!")


@play
def overslept(p):
    p.start("overslept", lambda p: p.run("season set winter", 0.6)), near_quiet(p, "Rolf")
    expect(p.heard("It was sweltering when I lay down... why is i", 15), "he knows that it is winter"), p.heard("Don't just tell me—show me! Point to somethin", 15)
    p.near("A heap of snow", 2), p.op.pump(0.3), p.click("A heap of snow"), p.got("turtle_helmet", 25), p.ends("I'm on my way, honey!")


@play
def teeth(p):
    p.start("teeth"), near_quiet(p, "Ebbo", 5), p.heard("Toss him some food", 25)
    for _ in range(3):
        n = len(p.said)
        p.run('execute at @me run summon item ~2 ~0.5 ~2 {Item:{id:"minecraft:bread",count:1}}'), p.op.pump(4)
    end = time.time() + 30
    while time.time() < end and not p.is_there("The teeth"):
        p.op.pump(0.3)
    p.op.pump(2), p.near("The teeth", 1.8), p.click("The teeth"), p.op.pump(0.5), p.near("Ebbo"), p.got("emerald", 30), p.ends("Go ahead and keep the extra bread. Hard crust")


@play
def ducks(p):
    p.start("ducks"), near_quiet(p, "Miss Duckworth"), p.heard("Hear that? He's right nearby—he loves playing", 20)
    end = time.time() + 60
    while time.time() < end and not p.heard("One, two, three, four, five! All present and ", 0.05):
        p.op.look((p.op.rot[0] + 330) % 360 - 180, 20), p.op.pump(1.6)
    p.got("egg"), p.ends("Come along, everybody! Single file! Eyes fron")


@play
def good_boy(p):
    p.start("good_boy"), p.near("Mrs. Pomeroy", 9), p.answer("Mrs. Pomeroy", "Ma'am, that's a crocodile"), p.heard("Come give his nose a scratch", 20)
    p.op.pump(1)
    end, away = time.time() + 70, False
    while time.time() < end and not p.heard("Who's a good boy", 0.02):
        p.op.pump(0.04)
        told = " ".join(bars(p.op))
        away = told.rfind("looks away") > told.rfind("is looking")
        if away:
            x, _, z = p.who("Biscuit")["at"]
            p.op.pk.clear()
            p.walk(x, z, 0.13, lambda n=[0]: n.append(0) or len(n) > 6, 2)
    p.got("leather_boots"), p.ends("Oh, look—he brought you a present! That's a s")


@play
def bushes(p):
    p.start("bushes"), near_quiet(p, "Fern"), p.heard("Watch closely—it twitches now and then, and i", 25)
    seen, shaken = {}, None
    end = time.time() + 40
    while time.time() < end and not shaken:
        for x, y, z in sized(p, "1.15f,1.25f,1.15f"):
            if (round(x), round(z)) in seen and math.dist(seen[round(x), round(z)], (x, z)) > 0.02:
                shaken = (x, z)
            seen[round(x), round(z)] = (x, z)
    mine = min((c for c in p.look()["cast"] if c["name"] == "A bush"), key=lambda c: math.dist((c["at"][0], c["at"][2]), shaken))
    p.tp(shaken[0], p.ground, shaken[1] + 2), p.op.look_at(shaken[0], p.ground + 0.6, shaken[1])
    p.op.send(26, vi(mine["id"]) + vi(0) + b"\0" + b"\0"), p.op.pump(0.3)
    p.got("flowering_azalea", 40), p.ends("Thanks for the help! Take the berries and gun")


@play
def bones(p):
    p.start("bones"), near_quiet(p, "Yorick")
    for part, words in (("His legs", "Something to stand on"), ("His hips", "the bit I sit on"), ("His ribs", "My ribs"), ("His arms", "The long one")):
        expect(p.heard(words, 25), f"he asks for {part}"), p.near(part, 2), p.click(part), p.op.pump(1)
    p.got("bone", 40), expect(p.heard("First try", 10), "all in the right order"), p.ends("Ah... ah")


@play
def kite(p):
    p.start("kite"), near_quiet(p, "Posy"), p.heard("hold the kite string", 15)
    end = time.time() + 70
    while time.time() < end and not p.heard("All tied!", 0.02):
        sail = sized(p, "0.9f,1.1f,0.08f")
        if sail:
            p.op.look_at(sail[0][0], sail[0][1] + 0.5, sail[0][2]), p.op.pump(0.03)
    p.got("wind_charge", 30), p.ends("Welp... at least my shoes are tied tight.")


@play
def forecast(p):
    p.start("forecast"), near_quiet(p, "Professor Plimm")
    expect(p.heard("rain all week", 30), "he says that it will rain all week")
    p.answer("Professor Plimm", "What are those boxes?"), p.heard("Definitely not the", 25)
    box = f"The {re.search(r'NOT in the (red|blue|yellow)', ' '.join(p.said))[1]} box"
    p.near(box, 2), p.click(box), p.got("emerald", 25), p.ends("One last prediction before you go: you're goi")


@play
def two_lights(p):
    p.start("two_lights")
    for k in ("Rowan", "Hazel"):
        p.near(k), p.answer(k, "Is it night")
        if p.heard("Last I checked the sky, yeah.", 4):
            break
    p.answer(k, "I'll go with you"), p.op.pump(1)
    end = time.time() + 40
    while time.time() < end and not p.heard("Here we are—warm up by the fire. Good thing y", 0.1):
        p.near(k, 3), p.op.pump(0.5)
    p.got("lantern", 30), p.ends("See? Sweet as ever.", 60)


@play
def own_cloud(p):
    p.start("own_cloud"), near_quiet(p, "Dorian"), p.heard("Right here", 25)
    x, _, z = p.last["at"]
    p.tp(x + 1, p.ground, z), expect(p.heard("Hey, it latched onto you! Walk slowly so it k", 10), "the cloud takes a liking to me")
    p.walk(*p.on(-7.5, 5.5), 0.05, lambda: False)
    p.got("sunflower", 60), p.ends("Finally dry!")


@play
def egg(p):
    p.start("egg"), p.near("Signe", 2), p.answer("Signe", "Isn't this"), p.heard("Egg's in", 20)
    clock = lambda: int(re.search(r"(\d+)", p.run("time query gametime").split("time")[-1])[1])
    start = clock()
    while clock() < start + 1190:
        p.op.pump(0.1)
    p.click("Signe"), p.got("diamond", 25), p.ends("by the way")


@play
def bottle(p):
    p.start("bottle", pool(-10, 60))
    p.answer("A bottle", "A friend"), p.answer("A bottle", "She won"), p.answer("A bottle", "Come home"), p.answer("A bottle", "Take the")
    p.got("cocoa_beans"), p.ends("P.S. How are these reaching you so fast? I'm ")


@play
def lights_out(p):
    def cave(p):
        p.run("execute at @me run fill ~-6 ~-1 ~-6 ~6 ~5 ~6 minecraft:stone hollow"), p.run("give @me torch")
    p.start("lights_out", cave)
    expect(p.heard("Put that light away!", 8), "somebody minds my torch"), p.run("clear @me torch")
    end = time.time() + 60
    while time.time() < end and not p.heard("Nobody's really looked at those in ages. Ever", 0.05):
        for color in ("verdant", "pearlescent", "ochre"):
            spots = p.things("block", f"{color}_froglight", 20, False)
            if spots:
                p.op.look_at(*[sum(s[k] for s in spots) / len(spots) for k in range(3)]), p.op.pump(0.1)
                break
        p.op.pump(0.2)
    p.got("glow_berries", 20), p.ends("You'll see better in the dark now. Watch out ")


@play
def cannonball(p):
    p.start("cannonball"), p.near("Barnabas the Great"), p.answer("Barnabas the Great", "Is this safe?"), p.answer("Barnabas the Great", "Fine")
    for go in range(3):
        end = time.time() + 30
        while time.time() < end:
            p.op.pk.clear(), p.op.pump(0.05)
            told = re.sub("§.", "", " ".join(bars(p.op))[-120:])
            if "Powder" in told and told.rsplit("Powder ")[-1].find("█") in (15, 16):
                break
        p.op.send(26, vi(next(c for c in p.last["cast"])["id"]) + vi(0) + b"\0" + b"\0")
        # (I do not fly by myself.)
        p.heard("just one more!", 5), p.op.pump(1.2)
        x, _, z = next(iter(sized(p, "2.2f,0.12f,2.2f")), p.home)
        p.tp(x, p.ground + 6, z), p.op.pump(0.6), p.tp(x, p.ground, z)
        if p.heard("Dead center! Shame there wasn't a crowd to se", 14):
            break
        p.near("Barnabas the Great"), p.answer("Barnabas the Great", "Again")
    p.got("golden_helmet"), p.ends("Here's your pay, plus the helmet. Anyone who ")


@play
def fuse(p):
    p.start("fuse"), near_quiet(p, "Ignaz", 6), p.heard("Oops, dropped my match. Don't worry, these da", 15)
    end = time.time() + 60
    while time.time() < end and not p.heard("Why are you out of breath? Doing a little jig", 0.05):
        spark = p.things("block", "shroomlight", 40, False)
        if spark:
            p.tp(spark[0][0], spark[0][1], spark[0][2], 0.05)
    p.near("Ignaz"), p.answer("Ignaz", "Just stretching my legs"), p.got("gunpowder"), p.ends("Nothing wrong with that. Take some gunpowder ")


@play
def neighbours(p):
    p.start("neighbours"), near_quiet(p, "Albrecht")
    for words in ('"Your goat', '"Still have your ladder', '"Soup tonight', '"NO.'):
        p.answer("Albrecht", words)
    p.got("emerald", 40), p.ends("Go ahead and keep the spyglass. I won't need ")


@play
def stare(p):
    p.start("stare"), p.near("Gus"), p.answer("Gus", "Sit down"), p.op.pump(0.5)
    end = time.time() + 45
    while time.time() < end and not p.heard("Huh—what? Did I win?", 0.05):
        x, y, z = p.who("Gus")["at"]
        p.op.look_at(x, y + 1.35, z), p.op.pump(0.2)
        if any("asleep" in b for b in bars(p.op)):
            p.click("Gus")
    p.answer("Gus", "You fell asleep"), p.got("ender_eye", 25), p.ends("eyes open")


@play
def wrong_piece(p):
    p.start("wrong_piece"), near_quiet(p, "Cleat", 4)
    odd = {"Bone", "Powder Snow Bucket", "Copper Ingot", "Cobweb", "Brick", "Sweet Berries"}
    done, end = 0, time.time() + 60
    while time.time() < end and not p.heard("Three for three! Wish I could hire you, hones", 0.05):
        names = {c["name"] for c in p.look()["cast"]}
        for k in odd & names:
            if "Which one?" in p.said[-1] or "right" in p.said[-1]:
                p.op.pump(0.4)
                if p.is_there(k):
                    p.near(k, 1.5), p.click(k), p.op.pump(1)
    p.got("iron_ingot"), p.ends("Three for three! Wish I could hire you, hones")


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
