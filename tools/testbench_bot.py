#!/usr/bin/env python3
"""End-to-end test of Test Bench on a real Flint server, with Flint's own scripted Java client. The
server runs in offline mode on a flat world with testbench.wasm, and ops.json from the first line:

    python3 tools/testbench_bot.py ops > <server folder>/ops.json
    python3 tools/testbench_bot.py <flint tools folder> <host> <port> <outdir> <plugins folder>
"""

import hashlib
import json
import os
import re
import sys
import uuid

if sys.argv[1] == "ops":
    h = bytearray(hashlib.md5(b"OfflinePlayer:BenchOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "BenchOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import join, wait  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out, plugins = sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5]
    folder = os.path.join(plugins, "testbench")
    javabot.setup(host, port, out, {})
    op = join("BenchOp", out)
    me = join("Nobody", out)

    def slot(who):
        r = " ".join(op.run(f"data get entity {who} Inventory", 0.5))
        m = re.search(r"Slot: ?(\d+)b[^{}]*testbench:tests|testbench:tests[^{}]*Slot: ?(\d+)b", r)
        return int(m[1] or m[2]) if m else 0 if "testbench:tests" in r else None

    def count(tag):
        r = " ".join(op.run(f"execute if entity @e[tag={tag}]", 0.4))
        m = re.search(r"Count: ?(\d+)", r)
        return int(m[1]) if m else 0

    def turn():
        r = " ".join(op.run("data get entity @e[tag=l3_t1,limit=1] Rotation", 0.3))
        return re.findall(r"-?[\d.]+f", r)[:1]

    def use(bot):
        bot.pk.clear()
        bot.chat.clear()
        bot.use_item(0, 0)
        bot.pump(0.7)
        return Page(bot).look()

    def command(bot, line):
        bot.close()
        bot.pk.clear()
        bot.run(line, 0.6)
        return Page(bot).look()

    wait(op, "Tests", 10.0)
    expect(any("Tests" in c for c in op.chat) and slot("BenchOp") is not None, f"an operator gets the item ({op.chat})")
    me.pump(0.5)
    expect(slot("Nobody") is None, "nobody else does")
    expect(command(me, "tests").title == "" and command(me, "tests run look3").title == "" and count("look3") == 0, f"nor can they use the command ({me.chat})")
    op.run("item replace entity Nobody hotbar.0 with testbench:tests", 0.4)
    m = use(me)
    expect(m.title == "" and any("for operators" in c for c in me.chat), f"nor the item, if they come by one ({m.title!r}, {me.chat})")

    op.send(54, slot("BenchOp").to_bytes(2, "big"))
    m = use(op)
    names = m.every()
    expect(m.title == "TESTS" and {"Wool row", "Moving pictures", "Chest screen"} <= set(names), f"the item opens the list ({m.title}, {names})")
    m.pick("Wool row")
    expect(m.title == "WOOL ROW" and "south side" in m.body and "Start" in m.names(), f"a test says what to look for ({m.title}, {m.names()})")
    m.pick("Start", 1.5)
    expect(len(op.chat) == 1 and "started" in op.chat[0], f"Start says so in one line ({op.chat[:4]})")
    expect(count("look3") == 8, f"it builds the row ({count('look3')})")
    op.chat.clear()
    op.pump(1.5)
    expect(not op.chat, f"without a word in the chat ({op.chat[:3]})")
    r = " ".join(op.run("gamerule send_command_feedback", 0.4))
    expect("true" in r, f"and leaves the game rule for that as it was ({r})")
    a = turn()
    expect(a and a != turn(), "and keeps it moving")
    m = use(op)
    expect(m.title.startswith("RED") and "All right" in m.names(), f"the item then asks ({m.title}, {m.names()})")
    m.pick("Not there")
    expect(m.title.startswith("ORANGE"), f"one after the other ({m.title})")
    last = json.loads(open(os.path.join(folder, "results.jsonl")).read().strip().split("\n")[-1])
    expect((last["test"], last["question"], last["answer"], last["player"], last["edition"]) == ("look3", "Red", "Not there", "BenchOp", "java"), f"the answer is in the file ({last})")

    # From far away, where only the plugin knows where it was.
    op.run("tp BenchOp ~300 ~ ~", 1.0)
    m = command(op, "tests")
    m.pick("Stop all", 1.0)
    expect(count("look3") == 0 and "Stop all" not in m.names(), f"Stop clears it away from anywhere ({count('look3')}, {m.names()})")
    r = " ".join(op.run("forceload query", 0.4))
    expect("No force" in r or "no force" in r.lower(), f"and keeps no land loaded ({r})")

    op.close()
    m = use(op)
    expect(m.title == "TESTS", f"the item no longer asks about it ({m.title})")

    # New files, without a reload.
    os.makedirs(os.path.join(folder, "tests"), exist_ok=True)
    with open(os.path.join(folder, "tests", "mine.toml"), "w") as f:
        f.write('name = "Mine"\nstart = ["summon armor_stand ~ ~ ~ {Tags:[\\"mine\\"]}", "/tests run chest"]\nstop = ["kill @e[tag=mine]"]\n')
    with open(os.path.join(folder, "tests", "slip.toml"), "w") as f:
        f.write('nmae = "Slip"\n')
    m = command(op, "tests")
    names = m.every()
    expect("Mine" in names and "slip" in names, f"a new file is there at once, and so is one with a slip ({names})")
    command(op, "tests")
    m.look()
    m.pick("Mine")
    m.pick("Start", 1.0)
    expect(count("mine") == 1, "it runs")
    # A plugin that starts anew clears away what ran.
    op.run("plugins reload", 6.0)
    expect(count("mine") == 0, "a reload clears it away")

    m = command(op, "tests")
    old = m.names()
    op.run("deop BenchOp", 0.6)
    m.pick("Chest screen" if "Chest screen" in old else old[0])
    expect(m.title in ("", "TESTS") and any("for operators" in c for c in op.chat), f"an open screen does nothing for one who is no operator any more ({m.title!r}, {op.chat})")
    for name in ("mine", "slip"):
        os.remove(os.path.join(folder, "tests", name + ".toml"))
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
