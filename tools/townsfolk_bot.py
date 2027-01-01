#!/usr/bin/env python3
"""End-to-end test of the Townsfolk plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with townsfolk.wasm in plugins/, a fresh flat world without
buildings of its own (generate_structures = false, or a city may stand where the test puts its
village), allow_flight = true, and ops.json naming MarkOp at level 4 (tools/landmarks_bot.py ops):

    FLINT_LANG=<vanilla dir>/lang_en.json \\
    python3 tools/townsfolk_bot.py <flint tools folder> <host> <port> <outdir> [part ...]

Parts: names, trade, talk, guards, children, village, journal. All of them when none is named.
"""

import os
import re
import sys

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join  # noqa: E402

RESULTS = []
X, Y, Z = 8, -60, 8


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


def data(op, who, path=""):
    return " ".join(op.run(f"data get entity {who} {path}".strip(), 0.25))


def raw(op, words):
    return any(words.encode() in d for _, d in op.seen)


def clear(op):
    # A flat world's slimes would fall into small ones, which `summon` takes for its own.
    op.run("execute as @e[type=slime] run data merge entity @s {Size:0}", 0.2)
    op.run("kill @e[type=!player]", 0.3)
    op.run(f"tp @s {X + .5} {Y} {Z + .5} 0 0", 0.3)


def summon(op, kind, more="", away=2.5):
    """Gives the ids the client knows it by."""
    op.seen.clear()
    op.run(f"summon {kind} {X + .5} {Y} {Z + away} {{NoAI:1b,Tags:[\"t\"]{more}}}", 0.6)
    return [javabot.rvi(d, 0)[0] for pid, d in op.seen if pid == 1]


def click(op, ids):
    op.seen.clear()
    for i in ids:
        op.send(26, javabot.vi(i) + javabot.vi(0) + b"\0" + b"\0")
        op.pump(0.5)


JOB = ',Xp:1,VillagerData:{profession:"minecraft:%s",level:1,type:"minecraft:plains"}'


def names(op):
    clear(op)
    summon(op, "townsfolk:oak_woman", JOB % "farmer")
    op.pump(3)
    said = data(op, "@e[tag=t,limit=1]", "CustomName")
    expect(re.search(r'"\w+, farmer"', said), f"a farmer has a name and says what they do: {said}")
    op.run(f"tp @s {X + .5} {Y} {Z + .5} 0 0", 0.3)
    op.pump(3)
    expect(raw(op, "§f") and raw(op, ", farmer"), "Java players read it when they look at them")
    op.run('data merge entity @e[tag=t,limit=1] {CustomName:"Bob"}', 0.2)
    op.pump(1)
    expect("Bob" in data(op, "@e[tag=t,limit=1]", "CustomName"), "a name tag stays")


def trade(op):
    clear(op)
    ids = summon(op, "townsfolk:tim_worker", JOB % "fletcher")
    op.pump(1)
    click(op, ids)
    op.pump(1)
    offers = re.findall(r'id: "minecraft:(\w+)"', data(op, "@e[tag=t,limit=1]", "Offers"))
    n = data(op, "@e[tag=t,limit=1]", "Offers").count("sell:")
    own = {"oak_log", "birch_log", "charcoal", "iron_axe", "sweet_berries"} & set(offers)
    expect(4 <= n <= 5 and own, f"the usual offers and goods of the village, {n}: {offers}")
    op.close()
    click(op, ids)
    op.pump(1)
    expect(data(op, "@e[tag=t,limit=1]", "Offers").count("sell:") == n, "only once")
    op.close()


def talk(op):
    clear(op)
    ids = summon(op, "townsfolk:can_elder")
    click(op, ids)
    op.pump(1)
    said = " ".join(op.run("execute as @e[type=text_display] run data get entity @s text", 0.4))
    expect("data:" in said, f"somebody without a trade answers: {said[-90:]}")
    op.run("kill @e[tag=t]", 0.1)
    op.pump(2)
    expect("data:" not in " ".join(op.run("execute as @e[type=text_display] run data get entity @s text", 0.4)), "and the words go with them")


def guards(op):
    clear(op)
    op.run("time set midnight", 0.1)
    op.run("gamemode creative @s", 0.1)
    op.run(f"summon townsfolk:grd_north {X + .5} {Y} {Z + 6.5}", 0.3)
    op.run(f"summon townsfolk:oak_man {X + 8.5} {Y} {Z + 8.5}", 0.3)
    op.run(f"summon zombie {X + 4.5} {Y} {Z + 9.5} {{PersistenceRequired:1b,Tags:[\"z\"]}}", 0.3)
    for _ in range(25):
        op.pump(1)
        if "data:" not in data(op, "@e[tag=z,limit=1]", "Health"):
            break
    expect("data:" not in data(op, "@e[tag=z,limit=1]", "Health"), "a guard strikes a zombie down")
    expect("data:" in data(op, "@e[type=townsfolk:oak_man,limit=1]", "Health"), "and the villager lives")
    op.run("time set noon", 0.1)


def children(op):
    clear(op)
    op.run(f"summon marker {X + .5} {Y + 5} {Z + .5} {{Tags:[\"townsfolk.heart\",\"townsfolk.style.redgrass\",\"townsfolk.size.village\"]}}", 0.3)
    op.pump(3)
    summon(op, "minecraft:villager", ",Age:-100")
    op.pump(3)
    op.run("data merge entity @e[tag=t,limit=1] {Age:0}", 0.2)
    looks = ["man", "woman", "worker", "farmer", "scholar"]
    for _ in range(12):
        op.pump(4)
        said = " ".join(" ".join(op.run(f"execute if entity @e[type=townsfolk:red_{k}]", 0.1)) for k in looks)
        if "passed" in said:
            break
    expect("passed" in said, "a child of the village grows up as one of its people")


def village(op):
    clear(op)
    op.run("tp @s 700.5 -40 700.5", 1)
    op.seen.clear()
    op.run("place structure townsfolk:oakstead_village 700 -60 700", 6)
    op.run("tp @s 700.5 -59 700.5", 0.3)
    op.pump(5)
    expect(raw(op, "Oakstead village"), "the name of a new village is shown")
    said = " ".join(op.run("execute if entity @e[distance=..90,nbt={VillagerData:{}}]", 0.5))
    n = int((re.findall(r"[Cc]ount: (\d+)", said) or [0])[0])
    expect(n >= 20, f"people live there: {n}")


def journal(op):
    op.seen.clear()
    op.run("townsfolk", 1)
    expect(raw(op, "Sunmarket"), "/townsfolk shows the kinds")
    op.close()
    said = " ".join(op.run("townsfolk locate oakstead", 5))
    expect("Searching" in said, "and locate answers")


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    os.makedirs(out, exist_ok=True)
    javabot.setup(host, port, out, {})
    op = join("MarkOp", out)
    # What came in since a test last cleared it: `run` forgets packets and chat each time.
    op.seen, take = [], op.on_packet

    def on_packet(pid, d):
        take(pid, d)
        op.seen.append((pid, d))

    op.on_packet = on_packet
    op.run("gamerule spawn_mobs false", 0.1)
    op.run("gamemode creative @s", 0.1)
    parts = dict(names=names, trade=trade, talk=talk, guards=guards, children=children, village=village, journal=journal)
    for name in sys.argv[5:] or list(parts):
        parts[name](op)
    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
