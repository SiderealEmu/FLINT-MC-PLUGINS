#!/usr/bin/env python3
"""Test of what the animals of Wilderkin do and what can be done with them, with Flint's own scripted
Java client. The server runs in offline mode on a flat world with wilderkin.wasm (allow_flight = true,
spawn_protection = 0), and ops.json names MobOp at level 4:

    python3 tools/wilderkin_bot.py <flint tools folder> <host> <port> <outdir> [parts]

Parts, with commas: friends care moods myths wild life homes looks. Each may have a server of its own, side by side.
The part looks plays the look tests and needs testbench.wasm on the server too.
"""

import re
import sys
import time

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from javabot import vi  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import bars, join  # noqa: E402

RESULTS = []
Y = -60  # the ground of a flat world


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


class Game:
    def __init__(self, op):
        self.op = op
        self.ids = []

    def run(self, line, wait=0.08):
        return list(self.op.run(line, wait))

    def say(self, line, wait=0.15):
        return " ".join(self.run(line, wait))

    def until(self, secs, what, step=0.3):
        end = time.monotonic() + secs
        while time.monotonic() < end:
            if what():
                return True
            self.op.pump(step - 0.15)
        return False

    def data(self, path="", who="@e[tag=t,limit=1]"):
        return self.say(f"data get entity {who} {path}".strip(), 0.2)

    def pos(self, who="@e[tag=t,limit=1]"):
        found = re.findall(r"(-?[\d.]+(?:E-?\d+)?)d", self.data("Pos", who))
        return [float(v) for v in found] if len(found) == 3 else None

    def far(self, who="@e[tag=t,limit=1]"):
        """How far the animal is from the bot."""
        a, b = self.pos(who), self.pos("@s")
        return ((a[0] - b[0]) ** 2 + (a[2] - b[2]) ** 2) ** 0.5 if a and b else None

    def fresh(self, mode="survival"):
        self.run("gamemode creative @s")
        self.run("kill @e[type=!player]")
        self.run("kill @e[type=item]")
        self.run("effect clear @s")
        self.run("clear @s")
        self.run(f"fill -14 {Y} -14 14 {Y + 5} 14 air")
        self.run(f"fill -14 {Y - 1} -14 14 {Y - 1} 14 grass_block")
        self.run(f"tp @s 0.5 {Y} 0.5 0 20", 0.3)
        self.run("effect give @s instant_health 1 10 true")
        self.run(f"gamemode {mode} @s", 0.2)
        self.op.sneak(False)

    def bring(self, kind, away=2.5, still=True, more=""):
        """An animal in front of the bot, and what the client knows it by."""
        self.op.events.clear()
        speed = '"minecraft:movement_speed",base:0.0d' if still else ""
        attributes = f",attributes:[{{id:{speed}}}]" if still else ""
        self.run(f'summon wilderkin:{kind} 0.5 {Y} {0.5 + away} {{Tags:["t"]{attributes}{more}}}', 0.5)
        self.ids = [e[1] for e in self.op.events if e[0] == "add_entity"]

    def hold(self, item, n=1):
        self.run(f"item replace entity @s weapon.mainhand with {item} {n}", 0.2)

    def click(self, wait=0.45, sneak=False):
        """Clicks the animal; gives what the action bar says."""
        self.op.sneak(sneak)
        self.op.pump(0.1)
        self.op.pk.clear()
        for i in self.ids:
            self.op.send(26, vi(i) + vi(0) + b"\0" + (b"\1" if sneak else b"\0"))
        self.op.pump(wait)
        said = " ".join(bars(self.op))
        self.op.sneak(False)
        return re.sub("§.", "", said)

    def use(self, wait=0.5, sneak=False):
        self.op.sneak(sneak)
        self.op.pump(0.15)
        self.op.pk.clear()
        self.op.use_item(0, 0)
        self.op.pump(wait)
        self.op.sneak(False)
        return re.sub("§.", "", " ".join(bars(self.op)))

    def tame(self, kind, **more):
        self.bring(kind, **more)
        self.hold("wilderkin:animal_treat", 16)
        said = ""
        for _ in range(8):
            said = self.click()
            if "companion" in said:
                break
        self.run("clear @s", 0.15)
        return "is now your companion" in said

    def has(self, item):
        return "Found" in (r := self.say(f"clear @s {item} 0", 0.2)) and "No items" not in r

    def lies(self, item):
        return "passed" in self.say(f'execute if entity @e[type=item,nbt={{Item:{{components:{{"minecraft:custom_data":{{"flint:item":"{item}"}}}}}}}}]', 0.2)


def friends(g):
    g.fresh()
    g.bring("raccoon")
    said = g.click()
    expect("likes nearly anything" in said, f"an empty hand tells what it likes ({said})")
    g.hold("minecraft:sweet_berries", 16)
    said = g.click()
    expect("is warming up to you" in said, f"it eats out of the hand ({said})")
    for _ in range(8):
        if "companion" in said:
            break
        said = g.click()
    expect("is now your companion" in said, f"until it is a friend ({said})")
    g.run("clear @s", 0.2)
    said = [g.click(), g.click(), g.click()]
    expect("stays right here" in said[0] and "at home around here" in said[1] and "comes with you" in said[2], f"three clicks, three orders ({said})")
    said = g.click(sneak=True)
    expect(g.op.sounds and "stays" not in said, "sneaking, it is petted")
    g.hold("minecraft:stick")
    g.click()
    expect("NoAI: 1b" in g.data(), "with a stick it shows a trick")
    expect(g.until(6, lambda: "NoAI: 1b" not in g.data()), "and is itself again after it")
    g.hold("wilderkin:basket")
    g.click()
    expect(g.pos() is None and g.has("wilderkin:full_basket"), "it goes into the basket")
    g.op.look(0, 60)
    g.op.use_on(1, Y - 1, 2)
    g.op.use_item(0, 60)
    g.op.pump(0.6)
    back = "passed" in g.say("execute if entity @e[type=wilderkin:raccoon]", 0.2)
    expect(back and g.has("wilderkin:basket"), "and out of it again")
    expect("friend" in g.data("", "@e[type=wilderkin:raccoon,limit=1]"), "as the friend it was")

    # Along, and the whistle.
    g.fresh()
    expect(g.tame("fennec", still=False), "a fennec becomes a friend")
    g.run(f"tp @s 12.5 {Y} -11.5", 0.2)
    expect(g.until(9, lambda: (g.far() or 99) < 7), "a friend follows")
    g.hold("wilderkin:whistle")
    said = g.use(sneak=True)
    expect("companion to stay" in said, f"the whistle, sneaking: stay ({said})")
    g.run(f"tp @s -8.5 {Y} 8.5", 0.2)
    g.op.pump(3)
    expect((g.far() or 0) > 14, f"it stays ({g.far()})")
    said = g.use()
    expect("Called 1" in said and g.until(10, lambda: (g.far() or 99) < 7), f"the whistle again: it comes ({said})")

    # Two of a kind.
    g.fresh()
    g.tame("doe", away=2.0)
    first = g.ids
    g.run("tag @e[tag=t] add one")
    g.run("tag @e[tag=t] remove t")
    g.tame("stag", away=3.0)
    g.hold("wilderkin:animal_treat", 8)
    a = g.click()
    g.ids = first
    g.op.pump(0.2)
    b = g.click()
    expect("ready to breed" in a and "had a baby" in b, f"doe and stag have a young one ({a}; {b})")
    expect("data: -" in g.say("execute as @e[distance=..20,type=!player] run data get entity @s Age", 0.4), "which is small")


def care(g):
    g.fresh()
    g.tame("yak")
    g.hold("minecraft:bucket")
    g.click()
    expect(g.has("minecraft:milk_bucket"), "a yak gives milk")
    g.hold("wilderkin:grooming_brush")
    said = g.click()
    expect(g.lies("wilderkin:soft_fur"), f"brushing gives fur ({said})")
    said = g.click()
    expect("Already groomed" in said, f"but only now and then ({said})")

    g.fresh()
    g.bring("rattlesnk")
    g.op.pump(2)
    g.hold("minecraft:glass_bottle")
    said = g.click()
    expect("Tame this snake" in said and not g.has("wilderkin:venom"), f"no venom from a stranger ({said})")
    g.fresh("creative")
    expect(g.tame("rattlesnk"), "a rattlesnake for a friend")
    g.hold("minecraft:glass_bottle")
    g.click()
    expect(g.has("wilderkin:venom"), "it gives its venom")
    g.run("gamemode survival @s", 0.2)
    g.run("effect give @s poison 60")
    g.hold("wilderkin:antidote")
    g.op.use_item(0, -60)
    g.op.pump(2.2)
    expect("poison" not in g.say("data get entity @s active_effects"), "an antidote ends poison")

    # The saddle.
    g.fresh("creative")
    g.tame("zebra")
    g.hold("minecraft:saddle")
    said = g.click()
    expect("empty hand to ride" in said, f"a zebra takes a saddle ({said})")
    g.run("clear @s", 0.2)
    g.click()
    expect("RootVehicle" in g.say("data get entity @s", 0.4) or (g.far() or 9) < 0.3, "and carries who has tamed it")
    g.run("ride @s dismount", 0.3)

    # The elephant.
    g.fresh()
    expect(g.tame("elephant", away=4.0), "an elephant for a friend")
    g.run(f"setblock 3 {Y} 3 minecraft:fire")
    g.run(f"setblock -3 {Y - 1} 3 minecraft:farmland")
    g.hold("minecraft:water_bucket")
    said = g.click()
    fire = "passed" in g.say(f"execute if block 3 {Y} 3 minecraft:fire")
    wet = "passed" in g.say(f"execute if block -3 {Y - 1} 3 minecraft:farmland[moisture=7]")
    expect(wet and not fire and g.has("minecraft:bucket"), f"it showers everything around ({said}, wet {wet}, fire {fire})")

    # The field notes.
    g.hold("wilderkin:field_notes")
    g.use(0.8)
    expect(Page(g.op).look().every(), "the field notes open")
    g.op.close()
    g.fresh()
    g.bring("bison", away=8)
    g.hold("minecraft:spyglass")
    g.op.pk.clear()
    g.op.use_item(0, 6)
    g.op.pump(0.5)
    said = re.sub("§.", "", " ".join(bars(g.op)))
    expect("Logged in Field Notes: Bison" in said, f"one seen through a spyglass goes into them ({said})")


def moods(g):
    """Who runs, who warns, who hunts."""
    g.run("time set noon")
    g.fresh()
    g.bring("doe", away=7, still=False)
    expect(g.until(7, lambda: (g.far() or 0) > 13), f"a doe runs from who comes near ({g.far()})")
    g.fresh()
    g.op.sneak(True)
    g.bring("doe", away=7, still=False)
    for _ in range(12):
        g.op.sneak(True)
        g.op.pump(0.5)
    far = g.far()
    expect(far is not None and far < 14, f"not from who sneaks ({far})")

    g.fresh()
    g.op.pk.clear()
    g.bring("boar", away=5, still=False)
    said = lambda: re.sub("§.", "", " ".join(bars(g.op)))
    expect(g.until(4, lambda: "warns you" in said() or "warns" in said()), "a boar warns")
    expect(g.until(9, lambda: g.op.health < 19), "and charges who stays")
    g.fresh()
    g.op.pk.clear()
    g.bring("boar", away=5, still=False)
    g.until(4, lambda: "warns" in said())
    g.run(f"tp @s 0.5 {Y} -20.5", 0.3)
    g.op.pump(5)
    expect(g.op.health >= 20, "but not who steps back")

    g.fresh()
    g.bring("skunk", away=3)
    expect(g.until(8, lambda: "nausea" in g.say("data get entity @s active_effects")), "a skunk sprays")

    g.run("time set midnight")
    g.fresh()
    g.bring("hyena", away=9, still=False)
    expect(g.until(12, lambda: g.op.health < 19), "hyenas hunt by night")
    g.fresh()
    g.hold("minecraft:torch")
    g.bring("hyena", away=9, still=False)
    g.op.pump(7)
    expect(g.op.health >= 20, "a torch keeps them away")
    g.run("time set noon")
    g.fresh()
    g.bring("hyena", away=9, still=False)
    g.op.pump(6)
    expect(g.op.health >= 20, "by day they leave people alone")

    g.fresh()
    g.hold("minecraft:sweet_berries", 5)
    g.op.pk.clear()
    g.bring("monkey", away=2)
    # (One chance in eight a second, while it does nothing else.)
    expect(g.until(80, lambda: "took your food" in said()), "a monkey steals")


def myths(g):
    g.run("time set noon")
    g.fresh("creative")
    g.tame("phoenix")
    g.run("damage @e[tag=t,limit=1] 1000 minecraft:generic")
    g.op.pump(1)
    expect(g.lies("wilderkin:phoenix_plume") or g.has("wilderkin:phoenix_plume"), "a phoenix leaves a plume")
    g.op.pump(5.5)
    who = "@e[type=wilderkin:phoenix,limit=1,sort=nearest]"
    expect("friend" in g.data("", who), "and rises from its ashes, still a friend")

    g.fresh("creative")
    g.tame("griffin", still=False)
    g.hold("minecraft:saddle")
    g.click()
    g.run("clear @s", 0.2)
    said = g.click()
    expect("Hold jump" in said, f"a griffin is ridden ({said})")
    # (What a Java player rides is moved by their game: here it is only told of the push.)
    pushed = lambda: any(pid == 104 and vi(i) == d[:len(vi(i))] for pid, d in g.op.pk for i in g.ids)
    g.op.pk.clear()
    g.op.pump(1)
    before = pushed()
    g.op.send(43, bytes([0x10]))
    g.op.pump(1)
    expect(pushed() and not before, "and is pushed up while jump is held")
    g.op.send(43, bytes([0]))
    g.run("ride @s dismount", 0.3)

    g.fresh()
    g.tame("unicorn")
    g.run("effect give @s poison 60")
    expect(g.until(6, lambda: "poison" not in g.say("data get entity @s active_effects")), "a unicorn ends poison")

    g.fresh()
    g.tame("jackalope")
    expect(g.until(6, lambda: "luck" in g.say("data get entity @s active_effects")), "a jackalope brings luck")

    g.fresh("creative")
    g.bring("tortoise")
    g.run("damage @e[tag=t,limit=1] 1 minecraft:player_attack by @s", 0.4)
    expect("NoAI: 1b" in g.data(), "a tortoise hides in its shell")


def wild(g):
    """What comes by itself to a flat, plain land."""
    g.run("time set noon")
    g.fresh("creative")
    g.run("gamerule spawn_mobs true")
    g.run("difficulty peaceful")
    count = lambda: int((re.findall(r"(\d+) of them wild", g.say("execute as @e[type=!player,limit=1] run animals", 0.2)) or [0])[-1])
    g.op.pump(34)
    said = g.run("execute as @e[type=!player,distance=..90] run data get entity @s Health", 1.0)
    kinds = {line.split(" has the following")[0] for line in said if " has the following" in line}
    print("came:", sorted(kinds), count())
    expect(len(kinds) >= 2, "animals come by themselves")
    g.run("gamerule spawn_mobs false")
    g.run("difficulty normal")


def places_of(g, kind):
    r = g.say(f"execute as @e[type={kind}] run data get entity @s Pos", 0.2)
    return [tuple(map(float, m)) for m in re.findall(r"\[(-?[\d.E-]+)d, ?(-?[\d.E-]+)d, ?(-?[\d.E-]+)d\]", r)]


def block(g, at, what):
    return "passed" in g.say(f"execute if block {at} {what}", 0.1).lower()


def life(g):
    """Hunting, fighting, grazing, fishing: as `/animals scene` shows them."""
    op = g.op
    g.run("time set noon")
    g.run("gamerule mob_griefing true")

    def scene(what):
        g.run("animals away test", 0.3)
        g.fresh("creative")
        return g.say(f"animals scene {what}", 0.3)

    expect("hunt" in scene("hunt"), "a wolf goes after a rabbit")
    gone = lambda: not places_of(g, "minecraft:rabbit")
    expect(g.until(26, gone), "it catches the rabbit")
    lies = lambda: re.findall(r"rabbit", g.say("execute as @e[type=item] run data get entity @s Item.id", 0.2))
    expect(lies(), "whose meat lies there")
    expect(g.until(20, lambda: not lies()), "and is eaten")
    expect(len(places_of(g, "minecraft:wolf")) == 1, "the wolf is still there")

    scene("escape")
    g.op.pump(26)
    expect(len(places_of(g, "minecraft:rabbit")) == 1, "another rabbit gets away")

    scene("hunt lynx")
    g.run("data merge entity @e[type=rabbit,limit=1] {CustomName:\"Bun\"}", 0.1)
    g.op.pump(22)
    expect(len(places_of(g, "minecraft:rabbit")) == 1, "one with a name is never killed")

    scene("duel")

    def close():
        at = places_of(g, "wilderkin:stag")
        return len(at) == 2 and ((at[0][0] - at[1][0]) ** 2 + (at[0][2] - at[1][2]) ** 2) ** 0.5
    expect(g.until(8, lambda: 1.4 < (close() or 0) < 4), f"two stags face each other ({close()})")
    g.op.pump(4)
    expect(1.4 < (close() or 0) < 4, f"and keep that distance while they fight ({close()})")
    expect(g.until(14, lambda: (close() or 0) > 6), f"until one gives way ({close()})")
    health = re.findall(r"([\d.]+)f", g.say("execute as @e[type=wilderkin:stag] run data get entity @s Health", 0.2))
    expect(len(health) == 2 and all(float(h) == 16 for h in health), f"neither is hurt ({health})")

    scene("graze")
    count = lambda: sum(block(g, f"{x} {Y} {z}", "short_grass") for x in range(-6, 7) for z in range(4, 17))
    before = count()
    expect(g.until(12, lambda: count() < before, 2), f"does eat the grass off ({before} tufts)")

    scene("fish bear")
    got = lambda: "salmon" in g.say("execute as @e[type=item] run data get entity @s Item.id", 0.1)
    expect(g.until(24, got), "a bear gets a fish out of the water")
    expect(g.until(12, lambda: not got()), "and eats it")
    g.run("animals away test", 0.3)
    expect(block(g, f"0 {Y - 1} 13", "grass_block"), "the land is as before")


def homes(g):
    """Each kind of home stands, has somebody in it, and is gone again."""
    g.run("time set noon")
    for kind, who in (("cave", "wilderkin:bear"), ("den", "minecraft:wolf"), ("nest", "wilderkin:robin"), ("reeds", "wilderkin:duck"), ("burrow", "minecraft:rabbit"), ("lodge", "wilderkin:beaver")):
        g.run("animals away test", 0.3)
        g.fresh("creative")
        g.run(f"fill -14 {Y} 14 14 {Y + 9} 30 air")
        said = g.say(f"animals scene {kind}", 0.6)
        expect(kind in said and "no room" not in said, f"there is a {kind}")
        # (Those of burrows and lodges are inside, and come out when nobody is near.)
        if kind in ("burrow", "lodge"):
            g.run("tp @s 0.5 -60 -12.5", 0.3)
        expect(g.until(60, lambda: places_of(g, who), 1.0), f"with a {who} ({places_of(g, who)[:3]})")
        if kind == "cave":
            bears = places_of(g, who)
            expect(any(13 < b[2] < 19 and abs(b[0]) < 4 for b in bears), f"that lies in it ({bears})")
        if kind == "burrow":
            fox = (places_of(g, who) or [(0, 0, 0)])[0]
            g.run("gamemode survival @s")
            g.run(f"tp @s {fox[0]:.1f} {Y} {fox[2] - 2:.1f}", 0.2)
            n = len(places_of(g, who))
            expect(g.until(12, lambda: len(places_of(g, who)) < n), "which runs into its hole from who comes near")
    g.run("animals away test", 0.4)
    expect(not any(places_of(g, w) for w in ("wilderkin:bear", "minecraft:rabbit", "wilderkin:beaver")), "all are gone after the test")
    expect(block(g, f"0 {Y} 11", "air"), "and so are their homes")


def looks(g):
    """The look tests, started from the Tests item's list and ended from far away."""
    op = g.op

    def bench():
        op.close()
        op.pk.clear()
        op.chat.clear()
        op.run("tests", 0.8)
        return Page(op).look()

    def places(kind):
        """Where all of a kind are."""
        r = g.say(f"execute as @e[type=wilderkin:{kind}] run data get entity @s Pos", 0.3)
        return [(float(x), float(z)) for x, z in re.findall(r"\[(-?[\d.E-]+)d, ?-?[\d.E-]+d, ?(-?[\d.E-]+)d\]", r)]

    def all_of(kinds):
        return [at for k in kinds for at in places(k)]

    def start(name):
        m = bench()
        if name not in m.every():
            return expect(False, f"{name} is in the list ({m.every()}, {op.chat})")
        bench().look()
        m = Page(op).look()
        m.pick(name)
        m.pick("Start", 2.5)
        expect(any("started" in c for c in op.chat), f"{name} is in the list and starts ({op.chat[:3]})")

    g.fresh("creative")
    g.run("animals bring otter 1 friend", 0.5)
    ten = "elephant giraffe stag boar bear zebra lion flamingo peacock unicorn".split()
    start("Wilderkin: Wildlife Showcase")
    at = all_of(ten)
    expect(len(at) == 10, f"ten animals come ({len(at)})")
    near = min((((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2) ** 0.5 for i, a in enumerate(at) for b in at[:i]), default=0)
    expect(near > 2, f"each with room of its own ({near:.1f})")
    g.run("tp @s 900 100 900", 2.0)
    expect(len(all_of(ten)) == 10, "they stay while the player is far away")
    g.run("execute in the_nether run tp @s 0 100 0", 2.0)
    m = bench()
    m.pick("Stop All", 1.5)
    expect(not all_of(ten), f"Stop has them gone, from another dimension too ({len(all_of(ten))})")
    expect("no force" in g.say("execute in overworld run forceload query", 0.4).lower(), "and keeps no land loaded")
    g.run(f"execute in overworld run tp @s 0.5 {Y} 0.5 0 20", 2.0)
    expect(len(places("otter")) == 1, "somebody's friend is left alone")

    g.fresh("survival")
    start("Wilderkin: Taming & Mounts")
    expect([len(places(k)) for k in ("doe", "zebra", "griffin")] == [1, 1, 1], "a doe, a zebra and a griffin come")
    inv = g.data("Inventory", "@s")
    expect(all(i in inv for i in ("wilderkin:animal_treat", "minecraft:saddle", "minecraft:stick", "wilderkin:whistle", "wilderkin:field_notes")), "with all it takes in the bag")
    g.run("tests stop wilderkin:wilderkin2", 1.0)
    expect(not all_of(("doe", "zebra", "griffin")), "and go when it is stopped")


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("MobOp", out)
    g = Game(op)
    for line in ("gamerule spawn_mobs false", "gamerule keep_inventory true", "gamerule natural_health_regeneration false", "gamerule advance_time false", "gamerule send_command_feedback true", "difficulty normal"):
        g.run(line, 0.1)
    if op.health <= 0:
        op.send(12, b"\x00")  # it died the last time
        op.pump(1.0)
    parts = {"friends": friends, "care": care, "moods": moods, "myths": myths, "wild": wild, "life": life, "homes": homes, "looks": looks}
    for part in sys.argv[5].split(",") if len(sys.argv) > 5 else parts:
        parts[part](g)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if RESULTS and all(RESULTS) else 1)


main()
