#!/usr/bin/env python3
"""End-to-end test of the Guide's main menu on a real Flint server, with Flint's own scripted Java
client. The server runs in offline mode on a flat world with all plugins, and ops.json from
`tools/guide_bot.py ops`:

    python3 tools/menu_bot.py <flint tools folder> <host> <port> <outdir>

A new player gets the Menu item, opens the menu with it and the plugins' screens from there, puts it
away and gets it back, and has it after dying. What the G key opens is looked at in the tags and
registries the server sends.
"""

import struct
import sys

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import join, wait  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("GuideOp", out)
    me = join("Newcomer", out)
    op.run("gamemode survival Newcomer", 0.2)
    op.run("difficulty peaceful", 0.2)  # (Flat worlds have slimes.)

    def slot(n):
        r = " ".join(op.run(f"data get entity Newcomer Inventory[{{Slot:{n}b}}]", 0.5))
        return "guide:menu" in r

    def look():
        return Page(me).look()

    def use():
        me.pk.clear()
        me.chat.clear()
        me.use_item(0, 0)
        me.pump(0.8)
        op.others()
        return look()

    wait(me, "Menu", 10.0)
    told = [c for c in me.chat if "Menu" in c]
    expect(len(told) == 1 and "press §eG" in told[0], f"a new player is told of the item and the G key ({told})")
    expect(slot(8), "and has it in the last slot of the hotbar")

    me.send(54, (8).to_bytes(2, "big"))
    me.pump(0.3)
    m = use()
    names = m.every()
    expect(m.title == "Menu" and {"Skills", "Minimap", "Waystones", "Compendium", "All plugins"} <= set(names), f"it opens the menu ({m.title}, {names})")
    # The item in either hand, on blocks, and other things in the hand: Flint tells of clicks with the item only.
    # (Away from the start, where nobody but operators may use blocks.)
    op.run("tp Newcomer ~40 ~ ~", 0.3)
    me.pump(1.0)
    x, y, z = (int(v // 1) for v in me.pos)
    op.run(f"setblock {x + 1} {y} {z} stone", 0.3)
    op.run(f"setblock {x + 1} {y} {z + 1} chest", 0.3)

    def opens(what):
        me.close()
        me.pump(0.6)
        me.pk.clear()
        what()
        me.pump(0.8)
        op.others()
        return look().title

    def hold(n):
        me.send(54, n.to_bytes(2, "big"))
        me.pump(0.3)

    def with_other_hand():
        me.dig_seq += 1
        me.send(67, javabot.vi(1) + javabot.vi(me.dig_seq) + struct.pack(">ff", 0, 0))

    in_air = lambda: me.use_item(0, 0)  # noqa: E731
    on_stone, on_chest = (lambda: me.use_on(x + 1, y, z)), (lambda: me.use_on(x + 1, y, z + 1))
    title = opens(on_stone)
    expect(title == "Menu", f"the item opens it on a block too ({title})")
    title = opens(on_chest)
    expect(title not in ("", "Menu"), f"but a chest opens itself ({title})")
    op.run("item replace entity Newcomer hotbar.0 with stick", 0.3)
    hold(0)
    titles = [opens(in_air), opens(on_stone)]
    expect(titles == ["", ""], f"a stick opens nothing ({titles})")
    op.run("item replace entity Newcomer hotbar.0 with air", 0.3)
    title = opens(in_air)
    expect(not title, f"an empty hand opens nothing ({title})")
    op.run("item replace entity Newcomer weapon.offhand with guide:menu", 0.3)
    title = opens(with_other_hand)
    expect(title == "Menu", f"the item opens it from the other hand ({title})")
    op.run("item replace entity Newcomer weapon.offhand with air", 0.3)
    op.run("tp Newcomer ~-40 ~ ~", 0.3)
    hold(8)
    me.close()

    for name, title in [("Skills", "Skills"), ("Compendium", "Compendium"), ("Minimap", "Minimap"), ("Armoury", ""), ("Whatsit", "")]:
        m = use()
        me.chat.clear()
        m.pick(name, 1.2)
        m.look()
        expect(m.title.lower().startswith(title.lower()) and m.title not in ("", "Menu"), f"{name} opens its screen ({m.title!r}, {me.chat[:2]})")
    for name in ("Landmarks", "Waystones", "Home", "Warps", "Kits", "Waypoints", "World map", "Biomes", "Emberdeep", "Bestiary"):
        m = use()
        me.chat.clear()
        m.pick(name, 1.2)
        m.look()
        shown = m.title not in ("", "Menu") or bool(me.chat) or len(me.pk) > 0
        expect(shown and not any("Unknown" in c for c in me.chat), f"{name} answers ({m.title!r}, {me.chat[:3]})")

    m = use()
    m.pick("All plugins")
    expect(m.title == "Plugins" and "Main menu" in m.names(), f"all plugins are one click away ({m.title}, {m.names()})")
    m.pick("Main menu")
    expect(m.title == "Menu", f"and it leads back ({m.title})")
    m.pick("Shortcuts")
    expect("G" in m.body and "Get Menu item" in m.names(), f"the other ways are explained ({m.body[:120]!r})")

    me.close()
    me.chat.clear()
    me.drop_one()
    me.pump(1.0)
    expect(not slot(8) and any("removed" in c for c in me.chat), f"dropped, it is put away ({me.chat})")
    r = " ".join(op.run("execute if entity @e[type=item]", 0.5))
    expect("passed" not in r.lower(), f"and lies nowhere ({r})")
    me.run("menu item", 0.8)
    expect(slot(8) and any("Added the" in c for c in me.chat), f"/menu item brings it back ({me.chat})")
    me.run("menu item", 0.8)
    expect(any("already" in c for c in me.chat), f"but only one ({me.chat})")
    me.close()
    me.pk.clear()
    me.run("menu", 0.8)
    expect(look().title == "Menu", "/menu opens it too")

    op.run("kill Newcomer", 1.0)
    me.pump(1.5)
    me.send(12, b"\0")  # the button "Respawn"
    for _ in range(4):
        me.pump(0.5)
        op.others()
    expect(slot(8), "whoever dies has it again")

    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
