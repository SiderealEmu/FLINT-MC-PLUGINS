#!/usr/bin/env python3
"""End-to-end test of the Mobwright plugin on a real Flint server, with Flint's own scripted Java client
(tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world without structures, difficulty normal, with mobwright.wasm in
plugins/ and ops.json naming MwOp at level 4:

    python3 tools/mobwright_bot.py ops > <server folder>/ops.json
    FLINT_LANG=<vanilla dir>/lang_en.json \\
        python3 tools/mobwright_bot.py <flint tools folder> <host> <port> <outdir> <server folder> <part>

Parts, each on a server of its own: `examples` (the three mobs that come with it), `acts` and `acts2` (every ability), `workshop`
(the screens), `world` (eggs, spawners, those that turn up by themselves, places), and after `world` and a restart
of its server `again`.
"""

import hashlib
import json
import math
import os
import re
import struct
import sys
import uuid


def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:MwOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": "MwOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path[:0] = [sys.argv[1], os.path.dirname(os.path.abspath(__file__))]
import javabot  # noqa: E402
from javabot import rvi, vi  # noqa: E402
from plugin_bot import boss, dialog, join, press  # noqa: E402
from panel_words import Page  # noqa: E402

RESULTS = []
HOME = os.path.join(sys.argv[5], "plugins", "mobwright")
ARMOUR = ("head", "chest", "legs", "feet")


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


class Play:
    def __init__(self, op):
        self.op = op

    def run(self, line, secs=0.3):
        return re.sub("§.", "", " ".join(self.op.run(line, secs)))

    def get(self, mob, path=""):
        return self.run(f"data get entity @e[tag=mobwright.{mob},limit=1,sort=nearest] {path}".strip())

    def number(self, mob, path):
        found = re.search(r"entity data: (-?[\d.]+)", self.get(mob, path))
        return float(found[1]) if found else None

    def value(self, mob, name):
        found = re.search(r"is (-?[\d.]+)\s*$", self.run(f"attribute @e[tag=mobwright.{mob},limit=1,sort=nearest] minecraft:{name} base get"))
        return float(found[1]) if found else None

    def count(self, what):
        found = re.search(r"[Cc]ount: ?(\d+)", self.run(f"execute if entity @e[{what}]"))
        return int(found[1]) if found else 0

    def write(self, mob, text):
        with open(os.path.join(HOME, "mobs", mob + ".toml"), "w", encoding="utf-8") as f:
            f.write(text)
        return self.run("mobwright reload")

    def file(self, mob):
        path = os.path.join(HOME, "mobs", mob + ".toml")
        return open(path, encoding="utf-8").read() if os.path.exists(path) else ""

    def clear(self):
        self.run("mobwright clear", 0.2)
        self.run("kill @e[type=!player]", 0.3)
        while self.count("type=slime"):  # One leaves smaller ones, which would be all the monsters the land has room for.
            self.run("kill @e[type=slime]", 1.3)

    def hit(self, mob, amount):
        return self.run(f"damage @e[tag=mobwright.{mob},limit=1,sort=nearest] {amount} minecraft:player_attack by MwOp", 0.3)

    def bars(self):
        return [b for b in boss(self.op)]


def examples(p):
    op = p.op
    p.run("gamemode creative")
    said = p.run("mobwright call frostking", 1.2)
    bars = p.bars()
    expect("Frost King is here" in said and "The air turns cold" in said, f"a boss is called ({said})")
    expect(any(b[0] == 0 and "Frost King" in b[1] and b[2] == 1.0 for b in bars), f"his bar comes when he is seen ({bars})")
    whole = p.get("frostking")
    expect("mobwright:frostking" in whole or p.count("type=mobwright:frostking") == 1, "he has a look of his own")
    got = (p.number("frostking", "Health"), p.value("frostking", "max_health"), p.value("frostking", "scale"), p.value("frostking", "armor"), p.value("frostking", "attack_damage"))
    expect(got == (300, 300, 1.5, 6, 5), f"his strengths are those of his file {got}")
    expect("Winter's Word" in whole and "diamond_sword" in whole, "he holds his sword")
    op.pk.clear()
    p.run("setblock ~ ~ ~ air", 0.1)
    # Half of him is gone: the second phase, a shield, and his guard.
    p.run("gamemode survival")
    p.run("effect give MwOp resistance 600 4 true")
    said = p.hit("frostking", 150)
    op.pump(3.0)
    said += re.sub("§.", "", " ".join(op.chat))
    bars = p.bars()
    expect("You should not have come here" in said and "Guards!" in said, f"below 60% he changes and calls ({said[-300:]})")
    expect(p.count("type=stray") == 3, f"three guards come ({p.count('type=stray')})")
    before = p.number("frostking", "Health")
    p.hit("frostking", 40)
    expect(before is not None and p.number("frostking", "Health") == before, f"nothing hurts him behind his shield ({before})")
    expect(any(b[0] in (0, 2) or len(b) == 1 for b in bars), f"the bar follows ({bars[-4:]})")
    expect(abs(p.value("frostking", "attack_damage") - 5 * 1.15) < 0.01, "he hits harder now")
    op.pump(5.0)
    p.hit("frostking", 100)
    op.pump(1.0)
    expect(abs(p.value("frostking", "movement_speed") / 0.25 - 1.15 * 1.25) < 0.01, f"the last phase is faster ({p.value('frostking', 'movement_speed')})")
    p.run("kill @e[type=stray]")
    p.run("clear MwOp")
    said = p.hit("frostking", 500)
    op.pump(1.0)
    said += re.sub("§.", "", " ".join(op.chat))
    if p.count("tag=mobwright.frostking"):
        said += p.hit("frostking", 500)
        op.pump(1.0)
    expect("MwOp broke the ice around the heart of Frost King" in said, f"all are told who beat him ({said})")
    have = p.run("data get entity MwOp Inventory")
    expect("minecraft:diamond" in have, f"who beat him gets diamonds ({have[:200]})")
    p.clear()

    said = p.run("mobwright call slaghulk", 0.8)
    expect("Slag Hulk is here" in said and p.count("type=mobwright:slaghulk") == 1 and p.value("slaghulk", "max_health") == 90, f"the Slag Hulk comes in its own shape ({said})")
    p.run("gamemode survival")
    op.pump(8)
    expect(p.count("tag=mobwright.slaghulk") == 1, "and fights")
    p.clear()

    said = p.run("mobwright call bandit 2", 0.8)
    expect("2 of Bandit" in said and p.count("type=vindicator") == 2, f"two bandits come ({said})")
    worn = p.get("bandit", "equipment")
    expect("iron_sword" in worn, f"with their gear ({worn})")
    p.hit("bandit", 15)
    op.pump(2.5)
    expect(p.count("type=vindicator") >= 3, f"one that is weak calls friends ({p.count('type=vindicator')})")
    n = p.run("mobwright clear")
    expect("Removed" in n and p.count("tag=mobwright.bandit") == 0, f"/mobwright clear ({n})")


# What each act needs said, and how one knows that it happened: "hurt", "moved", "effect <id>", "said <words>", "self", or a command
# that finds something.
ACTS = {
    "leap": ("", "flies"),
    "charge": ("", "hurt"),
    "slam": ("radius = 16", "hurt"),
    "fireball": ("count = 3\nwhat = \"snowball\"", "saw snowball"),
    "arrows": ("", "saw arrow"),
    "frost": ("radius = 16", "hurt slowness"),
    "flames": ("radius = 16", "hurt fire"),
    "cloud": ("effect = \"wither\"\nseconds = 5", "effect wither"),
    "lightning": ("", "hurt"),
    "meteors": ("", "hurt"),
    "beam": ("", "hurt"),
    "pull": ("", "moved"),
    "push": ("radius = 16", "moved"),
    "blink": ("", "behind"),
    "summon": ("mob = \"silverfish\"\ncount = 3\nmost = 4", "saw silverfish"),
    "heal": ("percent = 20", "heals"),
    "shield": ("percent = 100\nseconds = 20", "shield"),
    "rage": ("", "its strength"),
    "effect": ("effect = \"glowing\"", "effect glowing"),
    "say": ("text = \"Boo from {mob}\"", "said Boo from Trier"),
    "title": ("text = \"BEHOLD\"", "title BEHOLD"),
    "sound": ("sound = \"entity.goat.scream.ambient\"", "sound entity.goat.scream.ambient"),
    "particles": ("particle = \"heart\"", "particles"),
    "command": ("line = \"summon minecraft:chicken ~ ~ ~\"", "saw chicken"),
}
MOTION, PARTICLES = 2, 49  # (an added speed, not a whole new one)


def acts(p, half=0):
    """Half of the acts; the other half on another server at the same time."""
    op = p.op
    p.run("gamemode survival")
    p.run("attribute MwOp max_health base set 1000")
    for name, (more, sign) in list(ACTS.items())[half::2]:
        p.run("effect clear MwOp", 0.1)
        p.run("effect give MwOp instant_health 1 20", 0.2)
        p.run("tp MwOp 0.5 ~ 0.5 0 0", 0.2)
        p.write("trier", f"name = \"Trier\"\nkind = \"husk\"\nhealth = 200\ndamage = 0\nusual_drops = false\n[[abilities]]\ndo = \"{name}\"\nevery = 2\nwithin = 32\n{more}\n")
        r = p.run("mobwright call trier", 0.2)
        if "is here" not in r:
            expect(False, f"{name}: {r}")
            continue
        p.hit("trier", 60)
        op.pk.clear(), op.chat.clear(), op.events.clear(), op.sounds.clear()
        start = op.health
        op.pump(3.5)
        packets, hurt = list(op.pk), op.health < start
        chat, sounds = re.sub("§.", "", " ".join(op.chat)), [s[0] for s in op.sounds]
        what, _, rest = sign.partition(" ")
        more = ""
        if what == "hurt":
            ok = hurt
            if ok and rest == "slowness":
                ok = "slowness" in p.run("data get entity MwOp active_effects")
            if ok and rest == "fire":
                more = p.run("data get entity MwOp Fire")
                ok = not re.search(r"data: (-|0s)", more)
        elif what == "saw":
            ok = p.count(f"type={rest}") > 0 or any(e[0] == "add_entity" for e in op.events)
        elif what == "effect":
            more = p.run("data get entity MwOp active_effects")
            ok = rest in more
        elif what == "said":
            ok = rest in chat
        elif what == "title":
            ok = any(rest.encode() in d for _, d in packets)
        elif what == "sound":
            ok = any(rest in s for s in sounds) or any(rest.encode() in d for _, d in packets)
        elif what == "its":
            ok = rest in p.get("trier", "active_effects")
        elif what == "moved":
            ok = any(rvi(d, 0)[0] == op.id for n, d in packets if n == MOTION)
        elif what == "flies":
            ok = "goat.long_jump" in " ".join(sounds)
        elif what == "behind":
            more = f"{sounds[:4]}"
            ok = any("enderman.teleport" in s for s in sounds)
        elif what == "heals":
            health = p.number("trier", "Health")
            ok, more = health is not None and health > 145, str(health)
        elif what == "shield":
            before = p.number("trier", "Health")
            p.hit("trier", 50)
            ok, more = p.number("trier", "Health") == before, str(before)
        else:
            ok = any(n == PARTICLES for n, _ in packets)
        expect(ok, f"{name} ({sign}) {more} {op.health - start:+.0f}")
        p.clear()
    if half:
        return
    # A file with a mistake in it.
    said = p.write("trier", "name = \"T\"\nhelth = 3\n")
    expect("line 2" in said and "helth" in said, f"a mistake is told with its line ({said})")
    said = p.write("trier", "kind = \"husk\"\nhealth = 50000\n")
    p.run("mobwright call trier")
    p.hit("trier", 5000)
    left = p.number("trier", "Health")
    expect(left and abs(left - 1024 * 0.9) < 12, f"more health than the game has room for counts ({left})")
    p.write("trier", "kind = \"husk\"\nhealth = 100\nsize = 2\n")
    expect(p.value("trier", "scale") == 2 and abs(p.number("trier", "Health") - 90) < 2, "and a new file changes those that are there")
    p.clear()


def workshop(p):
    op = p.op
    p.run("gamemode creative")

    def page(line="mobwright", secs=0.6):
        op.run(line, secs)
        return Page(op).look()

    def write(row, words):
        """A line of text in a form that is filled in click by click."""
        s = Page(op).look()
        s.pick(row)
        d = dialog(op) or {}
        form = (d.get("actions") or [{}])[0].get("action", {}).get("additions", {}).get("form", -1)
        press(op, {"form": form, "f0": words}, 0.5)

    s = page()
    print(s.title, s.names(), s.words)
    expect("Mobs" in s.title and any("Frost King" in n for n in s.names()) and any("Bandit" in n for n in s.names()), "the workshop lists the mobs")
    s.pick("New mob")
    d = dialog(op) or {}
    form = (d.get("actions") or [{}])[0].get("action", {}).get("additions", {}).get("form", -1)
    press(op, {"form": form, "f0": "Pit Lord", "f1": "§cPit Lord", "f2": "husk"}, 0.6)
    s = Page(op).look()
    expect(s.title.startswith("Pit Lord") and 'kind = "husk"' in p.file("pit_lord"), f"a new one is made ({s.title}, {p.file('pit_lord')!r})")
    print(s.names())
    s.pick("Strengths")
    write("Health", "80")
    s = Page(op).look()
    print(s.names())
    s.pick("Size")
    Page(op).look().pick("+")
    Page(op).look().pick("Back")
    Page(op).look().pick("Save")
    text = p.file("pit_lord")
    expect("health = 80" in text and "size = " in text and "damage" not in text, f"strengths are in the file, what is as usual is not ({text!r})")
    s = Page(op).look()
    s.pick("Nature")
    s = Page(op).look()
    print(s.names())
    s.pick("A boss")
    Page(op).look().pick("Save")
    expect("boss = true" in p.file("pit_lord"), "a switch")
    s = Page(op).look()
    s.pick("Abilities")
    Page(op).look().pick("New ability")
    s = Page(op).look()
    expect("Leap" in s.names(), f"what it can do is listed ({s.names()})")
    s.pick("Meteors")
    s = Page(op).look()
    print(s.names())
    s.pick("Add")
    s = Page(op).look()
    expect('do = "meteors"' in p.file("pit_lord") and any(n.startswith("Meteors") for n in s.names()), f"an ability is added ({s.names()})")
    s.pick("Back")
    Page(op).look().pick("Phases")
    Page(op).look().pick("New phase")
    write("What it says", "Now \"you\" burn!")
    Page(op).look().pick("Add")
    expect("[[phases]]" in p.file("pit_lord") and "burn" in p.file("pit_lord"), "a phase, with quotes in its words")
    Page(op).look().pick("Back")
    p.run('item replace entity MwOp weapon.mainhand with minecraft:netherite_axe[custom_name="Gorehook",enchantments={sharpness:4}]')
    p.run("item replace entity MwOp armor.head with minecraft:golden_helmet")
    s = page()
    s.pick("Pit Lord")
    Page(op).look().pick("Gear")
    Page(op).look().pick("Take mine")
    s = Page(op).look()
    print(s.names(), s.words)
    Page(op).look().pick("Back")
    Page(op).look().pick("Drops")
    Page(op).look().pick("Add mine")
    s = Page(op).look()
    text = p.file("pit_lord")
    expect(text.count("netherite_axe") == 2 and "golden_helmet" in text and "Gorehook" in text and "sharpness" in text, f"gear and drops are taken from who makes it ({text!r})")
    first = next((n for n in s.names() if "Gorehook" in n), "Gorehook")
    s.pick(first)
    write("Chance", "12,5")
    Page(op).look().pick("One for all")
    Page(op).look().pick("Save")
    text = p.file("pit_lord")
    expect("chance = 0.125" in text and "each = true" in text, "a drop's chance")
    Page(op).look().pick("Back")
    Page(op).look().pick("Turns up")
    Page(op).look().pick("Add")
    write("In place", "zombie, #undead")
    write("In which dimension", "nowhere")
    r = Page(op).look()
    r.pick("Add")
    expect("no dimension" in re.sub("§.", "", " ".join(op.chat)) and "[[spawns]]" not in p.file("pit_lord"), f"a wrong word changes nothing ({op.chat})")
    Page(op).look().pick("Add")
    write("In place", "zombie, #undead")
    Page(op).look().pick("Add")
    expect('instead_of = ["zombie", "#undead"]' in p.file("pit_lord"), f"it can turn up by itself ({p.file('pit_lord')[-200:]!r})")
    Page(op).look().pick("Back")
    Page(op).look().pick("Call one", 1.0)
    worn = p.get("pit_lord", "equipment")
    expect(p.count("type=husk") == 1 and p.value("pit_lord", "max_health") == 80 and "Gorehook" in worn and "golden_helmet" in worn, f"it comes as it was made ({worn})")
    s = page()
    s.pick("Pit Lord")
    Page(op).look().pick("Place here")
    s = Page(op).look()
    print(s.names())
    s.pick("Place it")
    expect("Pit Lord" in p.run("mobwright places").replace("pit_lord", "Pit Lord"), "a place")
    s = page()
    s.pick("Pit Lord")
    Page(op).look().pick("Delete")
    s = Page(op).look()
    print(s.names())
    s.pick("Delete")
    expect(not p.file("pit_lord") and p.count("type=husk") == 0 and "no places" in p.run("mobwright places"), "deleted, with those who were there and its place")
    expect(os.path.exists(os.path.join(HOME, "mobs", "pit_lord.deleted")), "its file is kept aside")
    # The owner's notes stay.
    before = p.file("frostking")
    s = page()
    s.pick("Frost King")
    Page(op).look().pick("Abilities")
    s = Page(op).look()
    s.pick("Frost")
    s = Page(op).look()
    s.pick("Save")
    after = p.file("frostking")
    expect("# A ring on the ground shows how far it reaches: run." in after and after.count("[[abilities]]") == before.count("[[abilities]]"), "notes in a file stay when a screen changes it")
    a, b = before.splitlines(), after.splitlines()
    print("changed lines:", [x for x in b if x not in a], [x for x in a if x not in b])
    # Somebody else.
    guest = join("MwGuest", op.out)
    guest.pump(1)
    said = " ".join(guest.run("mobwright call frostking", 0.6))
    expect(p.count("tag=mobwright.frostking") == 0, f"who is no operator can't ({said})")


def world(p):
    op = p.op
    p.run("gamemode creative")
    p.run("mobwright egg bandit", 0.4)
    held = p.run("data get entity MwOp Inventory")
    expect("vindicator_spawn_egg" in held and "mobwright.bandit" in held, f"an egg ({held[:300]})")
    x, y, z = (math.floor(v) for v in op.pos)
    op.use_on(x + 2, y - 1, z)
    op.pump(1.0)
    expect(p.count("tag=mobwright.bandit") == 1 and p.value("bandit", "max_health") == 26 and "iron_sword" in p.get("bandit", "equipment"), "the egg brings one, with all it has")
    p.clear()
    p.run("mobwright egg frostking", 0.3)
    p.run("clear MwOp *[count~{max:0}]", 0.1)
    said = p.run("summon minecraft:stray ~3 ~ ~ {Tags:[\"mobwright.frostking\"]}", 1.0)
    expect(p.value("frostking", "max_health") == 300, f"/summon with its tag works too ({said})")
    p.clear()
    # A spawner.
    p.run("gamemode survival")
    p.run("effect give MwOp resistance 600 4 true")
    p.run("setblock ~4 ~ ~ spawner{SpawnData:{entity:{id:\"minecraft:vindicator\",Tags:[\"mobwright.bandit\"]},custom_spawn_rules:{sky_light_limit:[0,15],block_light_limit:[0,15]}},Delay:20,MinSpawnDelay:20,MaxSpawnDelay:40,SpawnCount:2,SpawnRange:3}")
    for _ in range(10):
        op.pump(1)
        if p.count("tag=mobwright.bandit"):
            break
    expect(p.count("tag=mobwright.bandit") > 0 and p.value("bandit", "max_health") == 26, f"and a spawner ({p.count('tag=mobwright.bandit')})")
    p.run("setblock ~4 ~ ~ air")
    p.clear()
    # In place of the game's.
    print(p.write("swapper", 'kind = "husk"\nname = "Swapper"\nhealth = 44\nburns = false\n[[spawns]]\ninstead_of = ["zombie", "skeleton", "creeper", "spider", "slime"]\nchance = 1\nmost = 16\n'))
    p.run("gamemode creative")
    p.run("time set midnight")
    p.run("gamerule spawn_mobs true")
    for _ in range(25):
        op.pump(1)
        if p.count("tag=mobwright.swapper") > 2:
            break
    n, others = p.count("tag=mobwright.swapper"), [p.count(f"type={k}") for k in ("zombie", "skeleton", "creeper", "spider")]
    if n <= 2:
        print(p.run("time query gametime"), {k: p.count(f"type={k}") for k in ("slime", "husk", "cow", "sheep", "pig", "chicken", "item", "experience_orb", "vindicator", "stray", "witch", "enderman")}, p.run("execute if entity @e"), op.pos)
    p.run("gamerule spawn_mobs false")
    expect(n > 2 and p.value("swapper", "max_health") == 44, f"they turn up in place of the game's ({n}, others {others})")
    expect(n <= 16, f"never more than it says ({n})")
    p.run("time set noon", 6.0)
    expect(p.count("tag=mobwright.swapper") > 0, "and those that should not do not burn")
    os.remove(os.path.join(HOME, "mobs", "swapper.toml"))
    p.run("time set midnight")
    p.clear()
    p.run("mobwright reload")
    # A place: it comes, and again some time after it is beaten.
    p.run("tp MwOp 0.5 ~ 0.5 0 0")
    p.write("guard", 'kind = "iron_golem"\nname = "Old Guard"\nhealth = 60\nfights = ["zombie"]\n')
    said = p.run("mobwright place guard 5 1", 1.5)
    expect("lives here now" in said and p.count("tag=mobwright.guard") == 1, f"a place ({said})")
    p.hit("guard", 500)
    op.pump(1.5)
    gone = p.count("tag=mobwright.guard")
    op.pump(6)
    expect(gone == 0 and p.count("tag=mobwright.guard") == 1, f"it comes back when it was beaten ({gone})")
    p.run("tp @e[tag=mobwright.guard] ~60 ~ ~", 1.5)
    expect(p.count("tag=mobwright.guard,distance=..20") == 1, "and does not go far")
    p.run("summon zombie ~6 ~ ~6")
    p.run("gamemode survival")
    hit = False
    for _ in range(12):
        op.pump(1)
        if p.count("type=zombie") == 0:
            hit = True
            break
    expect(hit, "one that fights monsters does")
    p.run("gamemode creative")
    p.run(f"mobwright call frostking {x + 30} {y} {z}", 1.0)
    p.run("data merge entity @e[tag=mobwright.frostking,limit=1] {NoAI:1b}")
    p.hit("frostking", 150)
    op.pump(1.5)
    p.run("save-all", 1.5)
    expect(p.count("tag=mobwright.frostking") == 1, "(a boss waits for the restart)")


def again(p):
    op = p.op
    op.pump(4)
    expect(p.count("tag=mobwright.guard") == 1, f"after a restart there is still one guard ({p.count('tag=mobwright.guard')})")
    said = p.run("mobwright list")
    expect("Frost King" in said and "phase 2" in said, f"and the boss, as weak as he was ({said})")
    op.pump(1)
    expect(140 < (p.number("frostking", "Health") or 0) < 200, "with the health he had")
    said = p.run("mobwright unplace 1")
    expect("gone" in said and p.count("tag=mobwright.guard") == 0, f"a place is taken away with who is there ({said})")
    p.clear()


def main():
    host, port, out, part = sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[6]
    javabot.setup(host, port, out, {})
    op = join("MwOp", out)
    op.pump(2)
    for line in ("gamerule spawn_mobs false", "gamerule keep_inventory true", "gamerule natural_health_regeneration false", "time set midnight", "difficulty normal"):
        op.run(line, 0.2)
    if part != "again":
        op.run("tp MwOp 0.5 ~ 0.5 0 0", 0.3)
    try:
        {"examples": examples, "acts": acts, "acts2": lambda p: acts(p, 1), "workshop": workshop, "world": world, "again": again}[part](Play(op))
    except Exception:
        import traceback

        traceback.print_exc(file=sys.stdout)
        RESULTS.append(False)
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
