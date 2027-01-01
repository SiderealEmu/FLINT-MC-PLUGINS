#!/usr/bin/env python3
"""End-to-end test of the Creel plugin on a real Flint server, with Flint's own scripted Java client
(tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with creel.wasm in plugins/, and ops.json naming
AnglerOp at level 4. Set spawn_protection = 0: the test digs a pond near 0, 0.

    python3 tools/creel_bot.py ops > <server folder>/ops.json
    python3 tools/creel_bot.py <flint tools folder> <host> <port> <outdir> [bites | fights | log]

Each part can run by itself on a fresh world, and so all at once on three servers.

It casts, strikes when the float goes under, and fights as a player does: by what the two bars say.
"""

import hashlib
import json
import math
import re
import struct
import sys
import time
import uuid

if sys.argv[1] == "ops":
    h = bytearray(hashlib.md5(b"OfflinePlayer:AnglerOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "AnglerOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from command_bot import rvi, text  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import bars, join  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))
    return cond


bare = lambda t: re.sub("§.", "", t)


class Angler:
    def __init__(self, out):
        self.op = op = join("AnglerOp", out)
        self.bar, self.seen = {}, 0
        op.pump(2)
        for line in ("gamerule spawn_mobs false", "difficulty peaceful", "gamemode survival", "clear", "time set noon", "gamerule advance_time false", "gamerule advance_weather false", "weather clear", "tp AnglerOp 0.5 ~ 0.5 0 0"):
            op.run(line, 0.2)
        self.fy = int(round(op.pos[1]))
        self.cmd(f"fill -14 {self.fy - 3} 3 14 {self.fy - 1} 30 water")
        self.hold("fishing_rod[enchantments={lure:3}]")

    def cmd(self, *lines):
        got = ""
        for line in lines:
            self.watch()
            got += "".join(self.op.run(line, 0.12))
            # (It begins with a clean sheet.)
            self.seen = 0
            self.watch()
        return got

    def hold(self, item):
        self.op.send(54, struct.pack(">h", 0))
        self.cmd(f"item replace entity AnglerOp hotbar.0 with {item}")

    def pump(self, secs):
        self.op.pump(secs)
        self.watch()

    def watch(self):
        """The bars at the top: id to [title, full]."""
        for pid, d in self.op.pk[self.seen:]:
            if pid != 10:
                continue
            bar, (op, j) = d[:16], rvi(d, 16)
            if op == 0:
                title, j = text(d, j)
                # (Skills shows one of its own after a catch.)
                if not re.match(r"[A-Z]\w+ \d+", bare(title)):
                    self.bar[bar] = [bare(title), struct.unpack(">f", d[j:j + 4])[0]]
            elif op == 1:
                self.bar.pop(bar, None)
            elif bar not in self.bar:
                pass
            elif op == 2:
                self.bar[bar][1] = struct.unpack(">f", d[j:j + 4])[0]
            elif op == 3:
                self.bar[bar][0] = bare(text(d, j)[0])
        self.seen = len(self.op.pk)

    def look(self, aside=0.0):
        yaw, pitch = self.at
        self.op.look(yaw + aside, pitch)

    def click(self, aside=0.0):
        self.op.use_item(self.at[0] + aside, self.at[1])

    def cast(self):
        self.op.pk.clear()
        self.seen = 0
        self.op.events.clear()
        self.at = (0.0, 5.0)
        self.look()
        self.click()
        self.pump(2)

    def bite(self, secs=40):
        end = time.time() + secs
        self.op.events.clear()
        while time.time() < end:
            self.pump(0.05)
            if any(e[0] == "sound" and "fishing_bobber.splash" in e[1] for e in self.op.events):
                return True
        return False

    def fight(self, well=True, secs=90):
        """Until the bars go. What the action bar said then."""
        start, last, aside = time.time(), 0, 0.0
        words = set()
        while time.time() - start < secs:
            self.pump(0.05)
            line = next((b for b in self.bar.values() if "m away" not in b[0]), None)
            if line is None:
                break
            words.add(line[0])
            want = 25.0 if "Look right" in line[0] else -25.0 if "Look left" in line[0] else aside if "this way" in line[0] else 0.0
            if well and want != aside:
                aside = want
                self.look(aside)
            reel = line[1] < 0.66 and "leaps" not in line[0] and "Let it go" not in line[0] if well else True
            if reel and time.time() - last > 0.3:
                last = time.time()
                self.click(aside)
        self.pump(0.5)
        return time.time() - start, words, [bare(b) for b in bars(self.op)]

    def number(self, what):
        m = re.search(r": (-?[\d.]+)", self.cmd(what))
        return float(m[1]) if m else None

    def has(self, item):
        m = re.search(r"Found (\d+)", self.cmd(f"clear AnglerOp {item} 0"))
        return int(m[1]) if m else 0


def bites(a):
    a.cmd("give AnglerOp creel:worm 12")
    a.cast()
    expect("entity data" in a.cmd("data get entity @e[type=fishing_bobber,limit=1] Pos"), "the hook is out")
    kinds = []
    for _ in range(4):
        if not a.bite():
            break
        a.click()
        a.pump(0.4)
        if a.bar:
            secs, words, said = a.fight()
            a.pump(0.5)  # The rod stays still for a moment after a fight.
            kinds.append(("fought", said[-1:] or ["nothing"], round(secs)))
        else:
            a.pump(0.6)
            kinds.append(("plain", [bare(b) for b in bars(a.op)][-1:], 0))
        a.cast()
    print(kinds)
    expect(len(kinds) == 4, "four bites in a row")
    expect(a.has("creel:worm") == 12 - len(kinds), f"each bite takes a worm ({a.has('creel:worm')} of 12 left)")


def fights(a):
    # A strong one, well fought.
    a.cast()
    xp = a.number("data get entity AnglerOp XpTotal")
    a.cmd("fish hook salmon 110")
    a.pump(0.3)
    expect(len(a.bar) == 2, f"two bars show a fight ({list(a.bar.values())})")
    expect("entity data" in a.cmd("data get entity @e[type=salmon,limit=1] Pos"), "a fish is seen under the hook")
    secs, words, said = a.fight()
    print(round(secs), words, said[-3:])
    expect(any("Salmon" in s and "1.10 m" in s for s in said), f"it is landed in {secs:.0f} s")
    expect("No entity" in a.cmd("data get entity @e[type=salmon,limit=1] Pos") and "No entity" in a.cmd("data get entity @e[type=fishing_bobber,limit=1] Pos"), "fish and hook are gone after it")
    a.pump(1.5)
    expect(a.has("minecraft:salmon") == 1, "the salmon flies into the hands")
    expect(a.number("data get entity AnglerOp XpTotal") >= (xp or 0) + 5, "it gives experience")

    # Who only pulls loses it.
    a.cast()
    a.cmd("fish hook bluefin_tuna")
    a.pump(0.2)
    secs, words, said = a.fight(well=False)
    expect(any("snapped" in s for s in said), f"who only pulls snaps the line ({secs:.0f} s, {said[-1:]})")

    # Nobody at the rod, another slot.
    a.cast()
    a.cmd("fish hook pike")
    a.pump(1)
    a.op.send(54, struct.pack(">h", 3))
    a.pump(1)
    expect(not a.bar and "No entity" in a.cmd("data get entity @e[type=cod,limit=1] Pos"), "another thing in the hand ends the fight")
    a.op.send(54, struct.pack(">h", 0))

    # A great one.
    a.cast()
    a.cmd("fish hook the_duke 185")
    a.pump(0.2)
    secs, words, said = a.fight()
    print(round(secs), words, said[-1:])
    expect(any("The Duke" in s and "Trophy" in s for s in said), f"a legend is landed in {secs:.0f} s")
    a.pump(1.5)
    has = a.cmd("data get entity AnglerOp Inventory")
    expect("Trophy The Duke" in has, f"a trophy has its name ({has[-400:]})")


def log(a):
    a.cast()
    a.cmd("fish hook salmon 50")
    a.pump(0.2)
    a.fight()
    a.op.pk.clear()
    a.seen = 0
    a.cmd("fish")
    a.pump(0.6)
    page = Page(a.op).look()
    print(page.title, "|", page.right, "|", page.names())
    expect("Rivers" in page.title and "of 80 kinds" in page.right and "Salmon" in page.names(), "the log opens")
    page.pick("Salmon")
    a.pump(0.6)
    page = Page(a.op).look()
    print(page.title, "|", page.body, "|", page.names())
    expect("Salmon" in page.title, "a fish has its page")

    # Tackle.
    a.hold("creel:iron_reel")
    a.op.pk.clear()
    a.seen = 0
    a.click()
    a.pump(0.6)
    expect(any("Fitted: Iron Reel" in bare(b) for b in bars(a.op)) and a.has("creel:iron_reel") == 0, "a reel is fitted by using it")
    a.cmd("fish tackle")
    a.pump(0.5)
    page = Page(a.op).look()
    print(page.title, "|", page.body, "|", page.names())
    expect("Iron Reel" in page.names(), "the tackle box has it")


def main():
    _, host, port, out, *parts = sys.argv[1:]
    javabot.setup(host, int(port), out, {})
    a = Angler(out)
    for part in parts or ["bites", "fights", "log"]:
        {"bites": bites, "fights": fights, "log": log}[part](a)
    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
