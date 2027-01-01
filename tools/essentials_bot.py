#!/usr/bin/env python3
"""End-to-end test of the Essentials plugin on a real Flint server, with Flint's own
scripted Java client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a new flat world, with essentials.wasm in plugins/, and
both spam thresholds in flint.toml at 0 (the bots type faster than people):

    python3 tools/essentials_bot.py ops > <server folder>/ops.json
    python3 tools/essentials_bot.py config > <server folder>/plugins/essentials/config.toml
    python3 tools/essentials_bot.py <flint tools folder> <host> <port> <outdir> [part...]

Parts (places, teleports, kits, economy, talking, moderation, items, players, worlds, staff,
signs, last) can each run alone, so several servers can share the work. Afterwards, restart the server and run it once more with `again` as a fifth argument: that
checks what must still be there.
"""

import json
import os
import re
import struct
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:EssOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "EssOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

if sys.argv[1] == "config":
    print("""[teleport]
delay = "2s"
[random-teleport]
min-range = 100
max-range = 900
[newcomers]
kit = "hello"
[messages]
motd = ["Hi {PLAYER}, {ONLINE} here"]
quit = "&8{DISPLAYNAME} is gone"
death = "&4{MESSAGE}"
[messages.commands]
discord = ["Join us: example"]
[commands.cost]
compass = 5
[commands.cooldown]
depth = "1m"
[worth]
diamond = 25
[kits.hello]
items = ["bread 3"]
level = 4
[kits.tools]
cooldown = "10m"
level = 0
items = ["stone_sword 1", "stone_pickaxe 1 efficiency:2 name:&bDigger"]
[kits.once]
cooldown = "once"
level = 0
items = ["torch 5"]
[[chat.ranks]]
name = "admin"
prefix = "&c[Admin] "
level = 4
[protect]
creeper-block-damage = true
no-place = ["tnt"]
no-spawn = ["phantom"]
no-damage = ["fall"]
""")
    sys.exit(0)

FLINT = sys.argv[1]
sys.path.insert(0, FLINT)
import javabot  # noqa: E402
from javabot import st  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
BOTS = {}


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def bare(lines):
    return re.sub("§.", "", " | ".join(str(x) for x in lines))


def says(who, cmd, *parts, secs=0.25, no=()):
    """The command's answer holds every part and none of `no`."""
    r = bare(who.run(cmd, secs))
    expect(all(p in r for p in parts) and not any(p in r for p in no), f"{who.name}: /{cmd} -> {r!r}" + ("" if all(p in r for p in parts) else f"  wanted {parts}"))
    return r


def hears(who, *parts, secs=0.3):
    """Everything the player was told since last asked."""
    who.pump(secs)
    r = bare(who.chat)
    who.chat.clear()
    expect(all(p in r for p in parts), f"{who.name} hears {parts}" + ("" if all(p in r for p in parts) else f", not {r!r}"))
    return r


def quiet(*who):
    for w in who:
        w.pump(0.15)
        w.chat.clear()


def near(who, x, z, d=2.0):
    return abs(who.pos[0] - x) <= d and abs(who.pos[2] - z) <= d


def held(op, name):
    return " ".join(op.run(f"data get entity {name} SelectedItem", 0.2))


def count(op, name, item):
    r = " ".join(op.run(f"clear {name} {item} 0", 0.2))
    m = re.search(r"Found (\d+)", r)
    return int(m.group(1)) if m else 0


def dead(who):
    """Whether the server closed this connection."""
    try:
        who.pump(0.5)
        who.pump(0.3)
    except (EOFError, OSError):
        return True
    return False


def write_sign(op, who, x, y, z, lines):
    """Put a sign in the world and write on it as this player."""
    op.run(f"setblock {x} {y} {z} air", 0.15)
    op.run(f"clear {who.name} oak_sign", 0.1)
    op.run(f"item replace entity {who.name} hotbar.8 with oak_sign", 0.15)
    who.send(54, struct.pack(">h", 8))
    who.use_on(x, y - 1, z, 1)
    who.pump(0.3)
    who.chat.clear()
    who.send(62, javabot.pos_long(x, y, z) + b"".join(st(t) for t in lines) + b"\x01")
    who.pump(0.3)
    return bare(who.chat)


def click(who, x, y, z):
    who.chat.clear()
    who.use_on(x, y, z, 1)
    who.pump(0.35)
    return bare(who.chat)


def prepare(op):
    """What a part needs that another part tests, so each can run alone."""
    # A wild slime can kill a test player, whose clicks and looks count for nothing then.
    op.run("gamerule spawn_mobs false", 0.1)
    op.run("kill @e[type=slime]", 0.1)
    op.run("perm player Alice add essentials.bypass.teleport-delay", 0.1)
    op.run("tp EssOp 30 -60 30", 0.3)
    op.run("setwarp Market", 0.1)
    op.run("tp EssOp 0 -60 0", 0.3)
    op.run("setspawn", 0.1)


def places(op, al, bob):
    says(al, "home", "no home yet")
    says(al, "sethome base", "Home base set")
    hx, hz = al.pos[0], al.pos[2]
    op.run("tp Alice 30 -60 30", 0.3)
    al.pump(0.3)
    says(al, "home base", "Teleporting in 2 seconds")
    al.pump(2.5)
    expect(near(al, hx, hz), f"she is home after the wait ({al.pos})")
    says(al, "back", "Teleporting in")
    al.move(al.pos[0] + 1, al.pos[1], al.pos[2])
    hears(al, "cancelled: you moved", secs=0.6)
    op.run("perm player Alice add essentials.bypass.teleport-delay", 0.2)
    says(al, "back", "where you were")
    expect(near(al, 30, 30), f"/back leads to where she was ({al.pos})")
    for n in ("two", "three"):
        says(al, f"sethome {n}", f"Home {n} set")
    says(al, "sethome four", "3 homes at most")
    says(al, "homes", "3 of 3", "base", "three", "two")
    says(al, "renamehome two deux", "two is now deux")
    says(al, "delhome deux", "deleted")
    says(al, "home nope", "no home of that name")
    says(op, "home Alice:three", "Alice's three")
    says(op, "setwarp Market", "Warp Market set")
    says(al, "warp", "Market")
    says(al, "setwarp mine", "Unknown")
    op.run("tp EssOp 0 -60 0", 0.3)
    says(op, "setspawn", "Spawn set")
    says(al, "spawn", "the spawn")
    expect(near(al, 0, 0), f"/spawn leads to /setspawn's place ({al.pos})")
    says(al, "warp market", "Market")
    expect(near(al, 30, 30), f"warps are found whatever their case ({al.pos})")
    # A home that was walled in since: she is put beside it.
    op.run("fill 28 -60 28 32 -58 32 stone", 0.3)
    al.run("spawn", 0.3)
    al.run("home three", 0.5)
    r = bare(op.run("execute at Alice if block ~ ~ ~ air if block ~ ~1 ~ air", 0.3))
    expect("passed" in r and near(al, 30, 30, 5), f"a buried home is not where she ends up ({al.pos}, {r})")
    op.run("fill 28 -60 28 32 -58 32 air", 0.3)


def teleports(op, al, bob):
    quiet(op, al, bob)
    op.run("tp EssOp 60 -60 0", 0.2)
    says(al, "tpa Bob", "Request sent to Bob")
    r = hears(bob, "Alice asks to teleport to you", "[Accept]")
    op.run("tp Bob 50 -60 -50", 0.3)
    says(bob, "tpaccept", "Accepted Alice")
    al.pump(0.4)
    expect(near(al, 50, -50), f"she came to Bob ({al.pos})")
    says(bob, "tpahere Alice", "Request sent")
    says(al, "tpdeny", "Refused Bob")
    hears(bob, "Alice refused")
    says(al, "tpaccept", "Nobody asked")
    says(al, "tptoggle off", "off")
    says(bob, "tpa Alice", "does not take teleport requests")
    al.run("tptoggle on")
    says(al, "tpauto on", "on")
    says(bob, "tpa Alice", "takes every request")
    al.run("tpauto off")
    says(op, "tphere Bob", "Brought Bob")
    says(op, "tpo Bob Alice", "Bob")
    says(op, "tppos 10 -60 12", "10 -60 12")
    says(op, "world nether", "the Nether", secs=2.5)
    r = bare(op.run("execute at EssOp if block ~ ~ ~ air if block ~ ~1 ~ air unless block ~ ~-1 ~ air", 0.3))
    d = bare(op.run("data get entity EssOp Dimension", 0.2))
    expect("passed" in r and "the_nether" in d, f"/world puts her on her feet in the Nether ({op.pos}, {d}, {r})")
    says(op, "world overworld", "the Overworld", secs=1.5)
    expect(op.pos[1] == -60, f"and on the ground on the way back ({op.pos})")
    says(al, "tpr", "Looking for a safe place", secs=3)
    far = (al.pos[0] ** 2 + al.pos[2] ** 2) ** 0.5
    expect(95 <= far <= 905 and al.pos[1] == -60, f"/tpr went {far:.0f} blocks away ({al.pos})")
    says(al, "tpr", "Wait")


def kits(op, al, bob):
    op.run("clear Alice", 0.2)
    al.run("spawn", 0.3)
    al.events.clear()
    al.run("kit", 0.4)
    expect(al.opened(), "/kit opens a menu")
    al.close()
    says(al, "kit tools", "Here is your kit tools")
    r = bare(op.run("data get entity Alice Inventory", 0.3))
    expect("Digger" in r and "efficiency" in r and "stone_sword" in r, f"the kit has its enchanted, named pickaxe ({r[:200]})")
    says(al, "kit tools", "again in ")
    says(al, "kit once", "Here is")
    says(al, "kit once", "only once")
    says(al, "kit hello", "no kit of that name")
    says(op, "kit once Alice", "Gave once to Alice")
    expect(count(op, "Alice", "torch") == 10, "two times five torches")
    says(op, "kitreset tools Alice", "tools")
    says(al, "kit tools", "Here is")
    op.run("clear EssOp", 0.2)
    op.run("give EssOp diamond 7", 0.2)
    says(op, "createkit gems 1h", "gems")
    says(op, "kit gems Bob", "Gave gems to Bob")
    expect(count(op, "Bob", "diamond") == 7, "a kit made in the game holds what was carried")
    says(op, "delkit gems", "gems")


def economy(op, al, bob):
    op.run("clear Alice", 0.2)
    says(al, "bal", "You have $0", no=("NaN",))
    says(op, "eco give Alice 100", "Alice has $100")
    says(op, "eco take Alice 1000", "does not have that much")
    says(op, "eco set Alice 100.50", "$100.50")
    says(al, "pay Bob 10.5", "paid Bob $10.50")
    says(bob, "bal", "$10.50")
    for bad in ("-5", "0", "nan", "1e9", "0.001", "9999999999999999999999"):
        r = bare(al.run(f"pay Bob {bad}", 0.2))
        expect("paid" not in r, f"/pay {bad} pays nothing ({r!r})")
    says(al, "pay Bob 1000", "do not have that much")
    says(bob, "paytoggle off", "off")
    r = bare(al.run("pay Bob 1", 0.2))
    expect("paid Bob" not in r, f"Bob takes no payments ({r!r})")
    bob.run("paytoggle on", 0.2)
    says(al, "baltop", "1. Alice: $90", "2. Bob: $10.50")
    op.run("give Alice diamond 10", 0.2)
    says(al, "worth diamond 2", "$50")
    says(al, "sell diamond 4", "$100")
    expect(count(op, "Alice", "diamond") == 6, "four of ten diamonds were taken")
    says(al, "sell all", "$150")
    says(al, "bal", "$340")
    says(al, "compass", "You face")
    says(al, "bal", "$335")
    says(al, "depth", "sea level")
    says(al, "depth", "Wait")
    op.run("eco set Bob 1", 0.2)
    r = says(bob, "compass", "$5", no=("You face",))
    says(op, "setworth bread 2", "Bread sells for $2")
    says(al, "setworth bread 900", "Unknown")


def talking(op, al, bob):
    quiet(op, al, bob)
    al.say("hi &ccolour")
    hears(bob, "<Alice> hi &ccolour")
    op.say("hi &ccolour")
    hears(bob, "[Admin] <EssOp> hi colour")
    says(al, "msg Bob hello", "[me -> Bob] hello")
    hears(bob, "[Alice -> me] hello")
    says(bob, "r hey", "[me -> Alice] hey")
    says(op, "socialspy on", "on")
    quiet(op, al)
    al.run("msg Bob secret", 0.2)
    hears(op, "[Alice -> Bob] secret")
    op.run("socialspy off", 0.2)
    bob.run("ignore Alice", 0.2)
    quiet(bob)
    al.run("msg Bob psst", 0.2)
    al.say("anyone?")
    r = hears(bob)
    expect("psst" not in r and "anyone" not in r, "Bob does not hear who he ignores")
    says(bob, "unignore Alice", "hear Alice again")
    says(op, "nick Alice &aAl", "Alice is ~Al now")
    quiet(bob)
    al.say("new me")
    hears(bob, "<~Al> new me")
    says(op, "realname al", "is Alice")
    says(op, "nick Bob Alice", no=("is ~Alice now",))
    says(op, "nick Alice off", "Alice")
    says(op, "mail send Alice read me", "Mail sent")
    says(al, "mail read", "EssOp", "read me")
    says(al, "mail clear", "Deleted 1")
    quiet(op)
    al.run("helpop lost", 0.2)
    hears(op, "[Help] Alice: lost")
    says(al, "afk brb", "Alice is away: brb")
    quiet(al)
    al.look(40, 5)
    hears(al, "Alice is back", secs=1.4)
    quiet(bob)
    op.run("broadcast &aHello", 0.2)
    hears(bob, "[Broadcast] Hello")
    says(al, "discord", "Join us")
    says(al, "motd", "Hi Alice, 3 here")


def moderation(op, al, bob):
    quiet(op, al, bob)
    says(op, "mute Alice 10m spam", "muted Alice for 10 minutes")
    quiet(bob)
    al.say("let me talk")
    al.run("msg Bob please", 0.2)
    al.run("me shouts", 0.2)
    r = hears(bob)
    expect(not any(w in r for w in ("let me", "please", "shouts")), f"a muted player is not heard ({r!r})")
    op.run("mute Alice", 0.2)
    quiet(al, bob)
    al.say("again")
    hears(bob, "again")
    op.run("tp EssOp 80 -60 80", 0.3)
    says(op, "setjail cell", "Jail cell set")
    says(op, "jail Alice cell 6s bad", "in jail cell for 6 seconds")
    al.pump(0.4)
    expect(near(al, 80, 80), f"she is in jail ({al.pos})")
    says(al, "spawn", "cannot do that in jail")
    for _ in range(12):
        al.move(al.pos[0] + 1, al.pos[1], al.pos[2])
    al.pump(1.3)
    expect(near(al, 80, 80, 9), f"she cannot walk out ({al.pos})")
    al.pump(4.5)
    says(al, "spawn", "the spawn")
    says(op, "history Alice", "jail", "bad", "mute", "spam")
    says(op, "kick Bob bye", "kicked Bob: bye")
    expect(dead(bob), "Bob is gone")
    bob = BOTS["bob"] = join("Bob", bob.out.rsplit("/", 1)[0])
    says(op, "tempban Bob 6s naughty", "banned Bob for 6 seconds")
    expect(dead(bob), "the banned Bob is gone")
    out = bob.out.rsplit("/", 1)[0]
    try:
        again = dead(join("Bob", out))
    except (EOFError, OSError):
        again = True
    expect(again, "he cannot come back")
    says(op, "bans", "Bob", "naughty")
    op.pump(6)
    bob = BOTS["bob"] = join("Bob", out)
    expect(not dead(bob), "until the ban is over")
    says(op, "seen Bob", "online", "127.0.0.1")
    says(al, "seen EssOp", "online", no=("127.0.0.1",))
    says(al, "ban Bob", "Unknown")
    says(op, "whois Alice", "survival mode", "Java edition", "Money")
    says(op, "ban Nobody", "never played")
    # An admin cannot ban an owner, here or away.
    op.run("perm player Bob add essentials.ban", 0.2)
    says(bob, "ban EssOp", "cannot be punished")
    op.run("perm player Bob add essentials.punish.exempt", 0.2)
    op.run("perm player Alice add essentials.ban", 0.2)
    bob.sock.close()
    bob.online.remove(bob)
    al.pump(0.6)
    says(al, "ban Bob", "cannot be punished")
    bob = BOTS["bob"] = join("Bob", out)
    # A whole name counts before the start of someone else's.
    ali = join("Ali", out)
    ali.sock.close()
    ali.online.remove(ali)
    op.pump(0.6)
    says(op, "ban Ali", "banned Ali ")
    says(op, "unban Ali", "lifted the ban of Ali")
    says(op, "unban Ali", "not banned")
    says(op, "banip 10.9.8.7", "10.9.8.7")
    says(op, "unbanip 10.9.8.7", "lifted the ban of 10.9.8.7")
    expect(not dead(al), "Alice is still here")
    op.run("perm player Bob remove essentials.punish.exempt", 0.2)
    op.run("perm player Bob remove essentials.ban", 0.2)
    op.run("perm player Alice remove essentials.ban", 0.2)
    says(op, "sudo Alice me dances", "Alice does: me dances")
    return bob


def items(op, al, bob):
    op.run("clear EssOp", 0.2)
    op.send(54, struct.pack(">h", 0))
    says(op, "i diamond_sword 1 sharpness:5 name:&bFrost lore:One|Two", "1 Diamond Sword")
    says(op, "itemlore add third", "Done")
    says(op, "enchant unbreaking 3", "Enchanted")
    # The game's own form, which newer servers hand back to the plugin.
    op.run("enchant @s looting 1", 0.3)
    says(op, "itemname &cHot", "Named")
    says(op, "itemname &cHot", "Named")
    r = held(op, "EssOp")
    expect(all(w in r for w in ("Hot", '"One"', '"third"', '"minecraft:sharpness": 5', '"minecraft:unbreaking": 3')), f"the sword is as told ({r})")
    op.run("clear EssOp", 0.2)
    op.run("give EssOp iron_pickaxe[damage=100,custom_name=\"Mine\"]", 0.2)
    says(op, "repair", "epaired")
    r = held(op, "EssOp")
    expect("damage" not in r and "Mine" in r, f"mended, and still itself ({r})")
    says(op, "hat", "hat")
    r = bare(op.run("data get entity EssOp equipment", 0.2))
    expect("iron_pickaxe" in r, "worn on the head")
    op.run("hat remove", 0.2)
    op.run("clear EssOp", 0.2)
    op.run("give EssOp iron_ingot 20", 0.2)
    says(op, "condense", "")
    expect((count(op, "EssOp", "iron_block"), count(op, "EssOp", "iron_ingot")) == (2, 2), "twenty ingots are two blocks and two")
    op.run("clear EssOp", 0.2)
    op.run("i bread 3", 0.2)
    says(op, "more", "")
    expect(count(op, "EssOp", "bread") == 64, "/more fills the stack")
    says(op, "i nonsense_item", no=("You got",))
    says(op, "i diamond 100000", no=("100000 Diamond",))
    op.run("clear Alice", 0.2)
    op.run("give Alice diamond 5", 0.2)
    op.run("invsee Alice", 0.4)
    slot = next((s for (w, s), v in op.slots.items() if w == op.window and w and v[1] == 5), None)
    expect(slot is not None, "/invsee shows her diamonds")
    if slot is not None:
        op.click(slot, 0, 1)
        op.pump(0.4)
        expect(count(op, "Alice", "diamond") == 0 and count(op, "EssOp", "diamond") == 5, "staff may take them")
        mine = next((s for (w, s), v in op.slots.items() if w == op.window and v[1] == 5), None)
        op.click(mine, 0, 0)
        op.pump(0.2)
        op.click(0, 0, 0)
        op.pump(0.4)
        r = bare(op.run("execute if items entity Alice container.9 diamond", 0.2))
        expect("passed" in r and count(op, "EssOp", "diamond") == 0, f"and put them back ({r})")
    op.close()
    op.run("clear EssOp", 0.2)
    op.run("i stick 1", 0.2)
    says(op, "powertool feed", "feed")
    op.chat.clear()
    op.use_item(0, 0)
    hears(op, "full", secs=0.4)
    says(op, "powertool", "")
    op.run("clear EssOp", 0.2)
    # /unlimited gives the block back.
    op.run("gms", 0.2)
    op.run("i stone 1", 0.2)
    says(op, "unlimited stone", "Unlimited Stone: on")
    op.run("tp EssOp 70 -60 70", 0.3)
    op.use_on(72, -61, 70, 1)
    op.pump(0.6)
    placed = bare(op.run("execute if block 72 -60 70 stone", 0.2))
    expect("passed" in placed and count(op, "EssOp", "stone") == 1, "the block placed came back")
    op.run("unlimited clear", 0.2)


def players(op, al, bob):
    op.run("effect give Alice instant_damage 1 0", 0.4)
    says(op, "heal Alice", "Alice is healed")
    says(op, "god Alice on", "on")
    op.run("damage Alice 10 minecraft:cactus", 0.3)
    r = bare(op.run("data get entity Alice Health", 0.2))
    expect("20.0" in r, f"gods are not hurt ({r})")
    op.run("god Alice off", 0.2)
    op.run("damage Alice 4 minecraft:fall", 0.3)
    r = bare(op.run("data get entity Alice Health", 0.2))
    expect("20.0" in r, f"the config's no-damage holds ({r})")
    op.run("damage Alice 4 minecraft:cactus", 0.3)
    r = bare(op.run("data get entity Alice Health", 0.2))
    # (They may have healed a little by now.)
    expect(re.search(r"\b1[67]\.", r), f"and other damage does hurt ({r})")
    says(op, "gmc Alice", "creative mode")
    says(op, "gms Alice", "survival mode")
    says(op, "exp give Alice 5L", "level 5")
    says(op, "potion speed 30 2 Alice", "Speed 2")
    r = bare(op.run("data get entity Alice active_effects", 0.2))
    expect("speed" in r, "the effect is on her")
    op.run("tp Alice ~5 ~ ~", 0.3)
    says(op, "near", "Alice")
    says(al, "list", "3 of", "EssOp", "Alice", "Bob")
    says(al, "playtime", "has played")
    # Dying, and going back.
    op.run("tp Alice 100 -60 40", 0.3)
    al.pump(0.2)
    op.run("kill Alice", 0.4)
    hears(al, "/back")
    al.send(12, b"\x00")
    al.pump(1.0)
    expect(near(al, 0, 0, 3), f"she comes back at the spawn ({al.pos})")
    says(al, "back", "")
    expect(near(al, 100, 40), f"/back leads to where she died ({al.pos})")


def worlds(op, al, bob):
    op.run("gmc", 0.2)
    op.run("tp EssOp 120 -60 120 0 0", 0.3)
    op.run("setblock 120 -59 124 stone", 0.2)
    op.look(0, 0)
    op.pump(0.2)
    says(op, "break", "")
    expect("passed" in bare(op.run("execute if block 120 -59 124 air", 0.2)), "/break removes the block looked at")
    op.look(0, 45)
    op.pump(0.2)
    says(op, "spawnmob zombie 2 baby name:&cBob", "2")
    r = bare(op.run('execute if entity @e[type=zombie,nbt={IsBaby:1b},distance=..20]', 0.2))
    expect("count: 2" in r or "Count: 2" in r, f"two baby zombies ({r})")
    says(op, "remove monsters 50", "kept 2")
    op.run("kill @e[type=!player]", 0.2)
    says(op, "spawnmob zombie 3", "3")
    says(op, "remove monsters 50", "Removed 3")
    says(op, "day", "day")
    says(op, "storm 5m", "storm")
    says(op, "sun", "clear")
    says(op, "tree", "")
    r = bare(op.run("execute if blocks 110 -60 110 130 -50 135 110 -40 110 all", 0.2))
    expect("failed" in r.lower(), "a tree grew")
    op.run("remove all 60", 0.3)
    op.run("kill @e[type=creeper]", 0.2)
    op.run("setblock 140 -60 140 glass", 0.2)
    op.run("summon creeper 141 -60 140 {ignited:1b,Fuse:1s}", 1.5)
    expect("passed" in bare(op.run("execute if block 140 -60 140 glass", 0.2)), "a creeper breaks nothing")
    op.run("gms Alice", 0.2)
    op.run("tp Alice 150 -60 150", 0.3)
    op.run("clear Alice", 0.2)
    op.run("item replace entity Alice hotbar.0 with tnt 2", 0.2)
    al.send(54, struct.pack(">h", 0))
    al.pump(0.1)
    al.use_on(152, -61, 150, 1)
    al.pump(0.4)
    expect("passed" in bare(op.run("execute if block 152 -60 150 air", 0.2)), "nobody without the bypass places TNT")
    # A slow server is said to be slow.
    op.run("tick rate 8", 0.2)
    op.pump(8)
    r = bare(op.run("tps", 0.5))
    rate = re.search(r"TPS: ([\d.]+)", r)
    expect(rate and float(rate[1]) < 19, f"/tps sees ticks go missing: {r!r}")
    op.run("tick rate 20", 0.2)


def opened(who):
    """The titles and kinds of the screens opened since the last command."""
    return [d for p, d in who.pk if p == 61]


def staff(op, al, bob):
    out = sys.argv[4]
    # Flying and speed.
    op.run("gms", 0.2)
    says(op, "fly", "Flying: on")
    flags = [d[0] for p, d in op.pk if p == 66]
    expect(flags and flags[-1] & 4, f"/fly lets the client fly ({flags})")
    says(op, "speed fly 3", "Flying speed: 3")
    speed = [struct.unpack(">f", d[1:5])[0] for p, d in op.pk if p == 66]
    expect(speed and abs(speed[-1] - 0.15) < 1e-6, f"three times as fast ({speed})")
    says(op, "speed walk 2 Alice", "Alice has the walking speed 2")
    r = bare(op.run("attribute Alice minecraft:movement_speed base get", 0.2))
    expect("0.2" in r, f"Alice walks twice as fast ({r})")
    says(op, "speed walk 1 Alice", "1")
    says(op, "speed 11", no=("speed: 11",))
    says(op, "speed fly 1", "1")
    says(op, "fly Alice", "Alice has flying on")
    says(op, "fly Alice off", "Alice has flying off")
    quiet(al)
    says(al, "fly", no=("Flying",))
    says(al, "ping", "Your ping")

    # Hiding.
    quiet(op, al, bob)
    op.run("tp Alice EssOp", 0.3)
    says(op, "vanish", "You are hidden")
    says(al, "list", "2 of", no=("EssOp",))
    says(op, "list", "3 of", "[hidden]")
    says(al, "msg EssOp hi", "not online")
    says(al, "tpa EssOp", "not online")
    says(al, "seen EssOp", "was here")
    says(al, "motd", "2 here")
    op.run("clear EssOp", 0.1)
    op.run("execute at EssOp run summon item ~ ~ ~ {Item:{id:apple,count:1},PickupDelay:0}", 0.6)
    expect(count(op, "EssOp", "apple") == 0, "who is hidden picks nothing up")
    op.run("tp Alice ~20 ~ ~", 0.2)
    quiet(al)
    late = join("Late", out)
    names = b"".join(d for p, d in late.pk if p == 72)
    expect(b"Alice" in names and b"EssOp" not in names, "who joins does not see them")
    says(late, "list", no=("EssOp",))
    quiet(al)
    late.sock.close()
    hears(al, "Late is gone", secs=1.0)
    says(op, "vanish", "Everyone sees you")
    says(al, "list", "3 of", "EssOp")
    says(op, "vanish Alice", "Alice is hidden")
    says(op, "vanish Alice off", "seen by everyone")

    # Names in the player list: the rank, and who is away.
    quiet(al, op)
    al.pk.clear()
    op.run("nick EssOp Boss", 0.2)
    op.run("afk", 0.2)
    al.pump(1.4)
    names = b"".join(d for p, d in al.pk if p == 72)
    expect(b"[Admin]" in names and b"Boss" in names and b"[away]" in names, "the player list has ranks, nicknames and who is away")
    op.run("nick off", 0.2)

    # Screens without a block.
    kinds = {}
    for cmd in ("workbench", "anvil", "grindstone", "cartographytable", "loom", "smithingtable", "stonecutter", "disposal"):
        op.run(cmd, 0.3)
        kinds[cmd] = [javabot.rvi(d, javabot.rvi(d, 0)[1])[0] for d in opened(op)]
        op.close()
        op.pump(0.1)
    expect(list(kinds.values()) == [[13], [9], [16], [24], [19], [22], [25], [3]], f"every workstation opens ({kinds})")
    op.run("enderchest Alice", 0.3)
    expect(len(opened(op)) == 1, "and Alice's ender chest")
    op.close()
    al.run("disposal", 0.3)
    expect(len(opened(al)) == 1, "everyone may throw things away")
    al.close()
    al.run("invsee Bob", 0.3)
    expect(not opened(al), "but not open inventories")

    # A sky of one's own.
    says(op, "ptime @midnight", "For you it is 00:00 now, and stays so")
    says(op, "ptime 6pm Alice", "Alice: For you it is 18:00 now")
    hears(al, "18:00")
    says(op, "ptime 25:00", no=("For you",))
    says(op, "pweather storm Alice", "there is a storm")
    al.pump(0.2)
    rain = [d[0] for p, d in al.pk if p == 40]
    expect(1 in rain, f"it rains for Alice ({rain})")
    says(op, "pweather reset Alice", "own weather")
    says(op, "ptime reset", "own time")
    says(op, "ptime reset Alice", "own time")

    # Fire and frost.
    op.run("god Alice on", 0.2)
    says(op, "burn Alice 30", "Alice burns for 30 seconds")
    r = bare(op.run("data get entity Alice Fire", 0.2))
    expect(re.search(r"data: [345]\d\ds?$", r), f"she is on fire ({r})")
    says(op, "ext Alice", "not on fire")
    r = bare(op.run("data get entity Alice Fire", 0.2))
    expect(re.search(r"data: (-\d+|0)s?$", r), f"and is not any more ({r})")
    says(op, "ice Alice", "Alice freezes")
    r = bare(op.run("data get entity Alice TicksFrozen", 0.2))
    expect(re.search(r"data: [45]\d\d$", r), f"she is cold ({r})")
    op.run("god Alice off", 0.2)
    says(op, "whois Alice", "May fly: no", "hidden: no", "ping:")
    quiet(bob)
    op.run("kill Alice", 0.3)
    hears(bob, "Alice was killed")
    al.send(12, b"\x00")
    al.pump(0.8)


def signs(op, al, bob):
    x, y, z = 200, -60, 200
    op.run("gms", 0.2)
    op.run(f"tp EssOp {x} {y} {z}", 0.6)
    op.run(f"fill {x - 4} {y} {z - 4} {x + 10} {y + 6} {z + 4} air", 0.2)
    op.run(f"fill {x - 4} {y - 1} {z - 4} {x + 10} {y - 1} {z + 4} stone", 0.2)
    for n, dx in (("EssOp", 0), ("Alice", 2), ("Bob", 4)):
        op.run(f"tp {n} {x + dx} {y} {z - 2}", 0.3)
        op.run(f"clear {n}", 0.1)
    quiet(op, al, bob)
    r = write_sign(op, al, x, y, z, ["[Warp]", "Market", "", ""])
    expect("may not make signs" in r, f"players cannot make a [Warp] sign ({r!r})")
    r = write_sign(op, op, x, y, z, ["[Warp]", "Nowhere", "", ""])
    expect("name of a warp" in r, f"a sign to no warp is refused ({r!r})")
    r = write_sign(op, op, x, y, z, ["[Warp]", "Market", "", "$10"])
    expect("[Warp] sign works" in r, f"staff can ({r!r})")
    op.run("eco set Alice 15", 0.2)
    r = click(al, x, y, z)
    expect(near(al, 30, 30) or "Market" in r, f"clicking it goes there ({al.pos}, {r!r})")
    says(al, "bal", "$5")
    op.run(f"tp Alice {x + 2} {y} {z - 2}", 0.4)
    al.pump(0.3)
    r = click(al, x, y, z)
    expect("You need $10" in r, f"but not for free ({r!r})")
    r = write_sign(op, op, x + 1, y, z, ["[Buy]", "4", "bread", "$2"])
    r = click(al, x + 1, y, z)
    expect("bought 4 Bread" in r and count(op, "Alice", "bread") == 4, f"[Buy] sells bread ({r!r})")
    r = write_sign(op, op, x + 2, y, z, ["[Sell]", "4", "bread", "$1"])
    r = click(al, x + 2, y, z)
    expect("sold 4 Bread" in r and count(op, "Alice", "bread") == 0, f"[Sell] buys it ({r!r})")
    r = click(al, x + 2, y, z)
    expect("You need 4 Bread" in r, f"only what she has ({r!r})")
    says(al, "bal", "$4")
    # Two players trade through a sign.
    op.run("clear Bob", 0.2)
    op.run("give Bob apple 10", 0.2)
    r = write_sign(op, bob, x + 4, y, z, ["[Trade]", "$1", "2 apple:5", ""])
    expect("[Trade] sign works" in r and count(op, "Bob", "apple") == 0, f"Bob's apples are in the sign ({r!r})")
    r = click(al, x + 4, y, z)
    expect("got 2 Apple" in r and count(op, "Alice", "apple") == 2, f"Alice buys two ({r!r})")
    op.run("eco set Bob 0", 0.2)
    r = click(bob, x + 4, y, z)
    expect("collected $1" in r, f"Bob collects ({r!r})")
    r = click(bob, x + 4, y, z)
    expect("Nobody bought" in r, f"once ({r!r})")
    al.dig(x + 4, y, z)
    al.send(41, javabot.vi(0) + javabot.pos_long(x + 4, y, z) + bytes([1]) + javabot.vi(400))
    al.pump(0.3)
    op.run(f"setblock {x + 4} {y} {z} air", 0.3)
    hears(bob, "got back what your [Trade] sign held", secs=11)
    expect(count(op, "Bob", "apple") == 8, "Bob gets back the apples of a sign that is gone")
    op.run(f"tp EssOp {x + 9} {y} {z - 2}", 0.3)
    write_sign(op, op, x + 8, y, z, ["[Workbench]", "", "", ""])
    write_sign(op, op, x + 10, y, z, ["[Disposal]", "", "", ""])
    op.run(f"tp Alice {x + 9} {y} {z - 2}", 0.4)
    al.pump(0.3)
    for dx in (8, 10):
        al.pk.clear()
        r = click(al, x + dx, y, z)
        expect(len(opened(al)) == 1, f"a sign opens a screen ({r!r})")
        al.close()
        al.pump(0.2)
    # The colours of a sign.
    write_sign(op, al, x + 6, y, z, ["&cred", "", "", ""])
    r = " ".join(op.run(f"data get block {x + 6} {y} {z} front_text.messages", 0.2))
    expect("&cred" in r, f"players write no colours ({r})")
    op.run(f"tp EssOp {x + 5} {y} {z - 2}", 0.3)
    write_sign(op, op, x + 6, y, z, ["&cred", "", "", ""])
    r = " ".join(op.run(f"data get block {x + 6} {y} {z} front_text.messages", 0.2))
    expect("&c" not in r and "red" in r, f"staff do ({r})")


def last(op, al, bob):
    """What the second run looks for."""
    op.run("eco set Alice 77", 0.2)
    for home in ("base", "three"):
        al.run(f"sethome {home}", 0.2)
    op.run("setjail cell", 0.2)
    op.run("setworth bread 2", 0.2)
    op.run("nick Bob Bobby", 0.2)
    op.run("tempban Nobody2 1h", 0.2)
    op.run("mail send Bob for later", 0.2)
    op.run("perm player Bob add essentials.vanish", 0.2)
    says(bob, "vanish", "You are hidden")
    op.run("gms", 0.2)
    says(op, "fly on", "Flying: on")
    says(op, "essentials reload", "Config read again")
    says(op, "essentials help", "Commands")


def again(op, al, bob):
    says(al, "list", "2 of", no=("Bob",))
    r = says(op, "whois Bob", "hidden: yes")
    says(op, "whois EssOp", "May fly: yes")
    says(bob, "vanish", "Everyone sees you")
    says(al, "list", "3 of", "Bob")
    says(al, "bal", "$77")
    says(al, "homes", "base", "three")
    says(al, "warp", "Market")
    says(bob, "mail read", "for later")
    says(op, "realname Bobby", "is Bob")
    says(op, "jails", "cell")
    says(op, "worth bread", "$2")
    op.run("tp Alice 198 -60 198", 0.3)
    al.pump(0.3)
    op.run("eco set Alice 10", 0.2)
    al.run("sethome x", 0.2)
    # (Made by the part `signs`.)
    r = click(al, 200, -60, 200)
    expect(near(al, 30, 30) or "Market" in r, f"the [Warp] sign still works ({al.pos}, {r!r})")


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    os.makedirs(out, exist_ok=True)
    javabot.setup(host, port, out, {})
    op, al = join("EssOp", out), join("Alice", out)
    BOTS["bob"] = join("Bob", out)
    if "again" in sys.argv[5:]:
        again(op, al, BOTS["bob"])
    else:
        expect(count(op, "Alice", "bread") == 3, "a newcomer gets the newcomers' kit")
        op.run("gamerule spawn_mobs false", 0.2)
        only = sys.argv[5:]
        for part in (places, teleports, kits, economy, talking, moderation, items, players, worlds, staff, signs, last):
            if only and part.__name__ not in only:
                continue
            print(f"--- {part.__name__}", flush=True)
            if part is not places:  # which starts from nothing
                prepare(op)
            part(op, al, BOTS["bob"])
    print(f"{sum(RESULTS)} of {len(RESULTS)} checks passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
