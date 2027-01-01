#!/usr/bin/env python3
"""End-to-end test of the Bulwark plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode with bulwark, maps, regalia, create and fathoms in plugins/ and ops.json naming
BulwarkOp at level 4:

    python3 tools/bulwark_bot.py ops > <server folder>/ops.json
    python3 tools/bulwark_bot.py <flint tools folder> <host> <port> <outdir>

It reads the numbers off the pictures it is sent, and saves each as <outdir>/<what>.png.
"""

import hashlib
import json
import os
import re
import sys
import uuid


def op_id():
    h = bytearray(hashlib.md5(b"OfflinePlayer:BulwarkOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(h)))


if sys.argv[1] == "ops":
    print(json.dumps([{"uuid": op_id(), "name": "BulwarkOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [sys.argv[1], HERE]
import javabot  # noqa: E402
from maps_bot import pictures, png  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import join  # noqa: E402

# The letters of sheet.rs, and the colours they are written in.
FONT = {tuple(int(n) for n in rows.split(", ")): ch for ch, rows in re.findall(r"\('(.)', \[([\d, ]+)\]\)", open(os.path.join(HERE, "..", "plugins", "bulwark", "src", "sheet.rs"), encoding="utf-8").read())}
COLOURS = {0xFFFFFF: "white", 0xFFD83A: "yellow", 0xFF9A2E: "orange", 0xFF5048: "red"}
RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


class Heard:
    """The boss bars of all the time: a command of the bot's forgets what came before it."""

    def __init__(self, bot):
        self.bars, before = [d for p, d in bot.pk if p == 10], bot.on_packet

        def on_packet(pid, data):
            if pid == 10 and bot.state == "play":
                self.bars.append(data)
            return before(pid, data)

        bot.on_packet = on_packet

    def got(self, _):
        return self.bars


def line(seen, y):
    """The numbers whose letters begin in this row, as "363 white", or nothing if something else is there."""
    on = {x: [n for n in range(5) if seen.get((x, y + n)) in COLOURS] for x in {x for x, _ in seen}}
    xs, groups = sorted(x for x in on if on[x]), []
    for x in xs:
        if groups and x - groups[-1][-1] <= 2:
            groups[-1].append(x)
        else:
            groups.append([x])
    out = []
    for g in groups:
        text = ""
        for left in range(g[0], g[-1] + 1, 4):
            text += FONT.get(tuple(sum((n in on.get(left + i, [])) << (2 - i) for i in range(3)) for n in range(5)), "?")
        at = next((g[0] + i, y + n) for i in range(3) for n in range(5) if seen.get((g[0] + i, y + n)) in COLOURS)
        out.append(f"{text} {COLOURS[seen[at]]}")
    return [] if any("?" in t for t in out) else out


def numbers(seen, below=0):
    """All rows of numbers lower than this."""
    rows = [(y, line(seen, y)) for y in sorted({y for _, y in seen}) if y >= below]
    return [t for _, t in rows if t]


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    os.makedirs(out, exist_ok=True)
    javabot.setup(host, port, out, {})
    op = join("BulwarkOp", out)
    heard = Heard(op)
    op.pump(3)
    now = {}

    def look(name, secs=1.2):
        """What is on the screen; pictures come only when they change."""
        op.pump(secs)
        for seen, _ in pictures(heard):
            now["seen"] = seen or {}
        heard.bars.clear()
        seen = now.get("seen", {})
        if seen:
            png(f"{out}/{name}.png", seen)
        return seen

    def wear(**what):
        for slot, item in what.items():
            at = "weapon.offhand" if slot == "off" else "hotbar.0" if slot == "hand" else f"armor.{slot}"
            op.run(f"item replace entity @s {at} with {item}", 0.1)

    for c in ("gamemode survival", "difficulty peaceful", "gamerule spawn_mobs false", "time set noon", "item replace entity @s hotbar.0 with air"):
        op.run(c, 0.2)
    op.pump(5)
    bare = look("bare", 3)
    low = max(y for _, y in bare) + 1 if bare else 0
    expect(low > 40, f"the minimap is there, and nothing of ours without armor ({low})")
    wear(head="diamond_helmet[damage=40]", chest="iron_chestplate[damage=130]", legs="leather_leggings[damage=60,dyed_color=3847130]", feet="golden_boots[damage=85]")
    # (The first time the pictures come from Mojang.)
    seen = look("worn", 8)
    got = numbers(seen, low)
    expect(got == [["323 white", "110 yellow", "15 orange", "6 red"]], f"four pieces with what is left of them ({got})")
    expect(all(seen.get(k) for k in bare), "the minimap is as large as before")
    items = [[seen.get((x, y)) for x in range(-300, 300) for y in range(low, low + 19) if seen.get((x, y)) is not None]]
    expect(len(items[0]) > 400 and len(set(items[0])) > 15, f"with their pictures ({len(items[0])} pixels, {len(set(items[0]))} colours)")
    wear(hand="iron_pickaxe[damage=100]")
    got = numbers(look("pickaxe"), low)
    expect(got[1:] == [["150 white"]], f"a pickaxe in the hand ({got})")
    op.run("item replace entity @s hotbar.8 with arrow 37", 0.1)
    wear(hand="bow[damage=20]", off="shield[damage=300]")
    got = numbers(look("bow"), low)
    expect(got[1:] == [["364 white", "37 white", "36 orange"]] or got[1:] == [["364 white", "36 orange", "37 white"]], f"a bow with its arrows, and a shield ({got})")
    wear(hand="air", off="air")
    got = numbers(look("empty"), low)
    expect(len(got) == 1, f"gone with empty hands ({got})")

    # Things of other plugins.
    for name, head, chest, legs, feet in (
        ("regalia", "regalia:gale_helmet", "regalia:gale_chestplate", "regalia:gale_leggings", "regalia:gale_boots"),
        ("diving", "fathoms:diving_helmet", "create:copper_backtank", "create:netherite_diving_boots", "create:copper_diving_boots"),
    ):
        wear(head=head, chest=chest, legs=legs if name == "regalia" else "air", feet=feet)
        seen = look(name, 1.5)
        got = numbers(seen, low)
        want = 4 if name == "regalia" else 3
        colours = {c for (x, y), c in seen.items() if low <= y < low + 19}
        expect(len(got) == 1 and len(got[0]) == want and all(t.endswith("white") for t in got[0]) and len(colours) > 12, f"{name}: {want} pieces, whole ({got}, {len(colours)} colours)")
    wear(head="carved_pumpkin", chest="air", legs="air", feet="air")
    seen = look("pumpkin")
    expect(numbers(seen, low) == [] and max(y for _, y in seen) > low, "a pumpkin is shown without a number")

    # A hit wears it.
    wear(head="diamond_helmet", chest="diamond_chestplate")
    before = numbers(look("whole"), low)
    op.run("damage @s 8 mob_attack", 0.3)
    after = numbers(look("hit"), low)
    expect(before == [["363 white", "528 white"]] and after == [["361 white", "526 white"]], f"a hit is counted ({before} to {after})")

    # Without the minimap, and off.
    op.run("minimap off", 0.3)
    seen = look("alone")
    expect(min(y for _, y in seen) < 8 and numbers(seen) == after, f"without the minimap it stands in the corner ({numbers(seen)})")
    op.run("effect give @s speed 60 0", 0.3)
    # (Java's icons of effects are 24 high.)
    expect(min(y for _, y in look("effects")) >= 24, "below the icons of effects")
    op.run("effect clear @s", 0.3)
    op.run("minimap on", 0.3)
    got = numbers(look("again", 2), low)
    expect(got == after, f"and below it again when it is back ({got})")
    op.run("armorhud off", 0.3)
    expect(numbers(look("off"), low) == [], "/armorhud off")
    op.run("armorhud on", 0.3)
    expect(numbers(look("on"), low) == after, "/armorhud on")
    op.run("gamemode spectator", 0.3)
    expect(numbers(look("spectator"), low) == [], "not for spectators")
    op.run("gamemode survival", 0.3)
    op.run("armorhud", 0.6)
    page = Page(op).look()
    expect("Armor Display" in page.title and len([n for n in page.names() if n.startswith(("Armor Display", "Tools", "Durability"))]) == 3, f"/armorhud opens the settings ({page.title}, {page.names()})")
    page.pick("Durability")
    op.close()
    got = numbers(look("percent"), low)
    expect(got == [["100% white", "100% white"]], f"percent ({got})")

    print(f"{sum(RESULTS)} of {len(RESULTS)} checks passed")
    sys.exit(0 if all(RESULTS) else 1)


if __name__ == "__main__":
    main()
