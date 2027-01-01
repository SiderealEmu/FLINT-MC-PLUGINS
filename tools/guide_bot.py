#!/usr/bin/env python3
"""End-to-end test of the Guide plugin on a real Flint server, with Flint's own scripted Java
client (tools/javabot.py and tools/plugin_bot.py in the Flint repository).

The server runs in offline mode on a flat world with guide.wasm, create.wasm and maps.wasm (or
all plugins) in plugins/, and ops.json naming GuideOp at level 4:

    python3 tools/guide_bot.py ops > <server folder>/ops.json
    python3 tools/guide_bot.py <flint tools folder> <host> <port> <outdir>

A player reads about the plugins and finds no switches. An operator switches Maps off and on,
reloads the plugins and finds the menu again each time.
"""

import json
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:GuideOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "GuideOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import join, press, suggestions, wait  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


class Menu(Page):
    """The page a bot has open."""

    def open(self, line):
        self.bot.close()
        self.bot.pk.clear()
        self.bot.run(line, 0.6)
        return self.look()

    def pick(self, start, secs=0.5, button=0):
        super().pick(start, secs, button)
        return self

    def wait(self, title, secs=20.0):
        """Until a page with this title comes up by itself."""
        self.title = ""
        for _ in range(int(secs / 0.1)):
            self.bot.pump(0.1)
            self.bot.others()
            if self.look().title == title:
                break
        return self


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("GuideOp", out)
    me = join("Reader", out)

    wait(me, "Menu", 8.0)
    told = [c for c in me.chat if "Menu" in c]
    expect(len(told) == 1 and "guides" in told[0], f"a new player is told of the menu ({told})")

    m = Menu(me).open("guide")
    names = m.every()
    expect(m.title == "Plugins" and {"Create", "Maps", "Guide"} <= set(names), f"it lists the plugins ({m.title}, {names})")
    expect("Manage plugins" not in names, "and offers a player nothing to manage")
    m.open("guide").pick("Create")
    text = m.whole()
    expect(m.title == "Create" and "Features" in text and "Getting Started" in text and "create.wasm" not in text, f"a plugin's page says what it adds ({m.title}, {text[:80]!r})")
    expect(not any(b.startswith(("Enable", "Disable")) for b in m.names()), f"with no switch ({m.names()})")
    m.pick("Commands")
    expect(any("/create" in n for n in m.names()), f"the commands are listed ({m.names()})")
    m.pick("Back").pick("Spoilers")
    expect(m.title == "Spoilers" and "View spoilers" in m.names() and "explosion" not in m.body, f"spoilers ask first ({m.body[:80]!r})")
    m.pick("View spoilers")
    expect("explosion" not in m.body and "Secret clocks and the haunted bell" in m.names(), f"then show titles only ({m.names()})")
    m.pick("Secret clocks and the haunted bell")
    expect("explosion" in m.body, f"then the one that was picked ({m.body[:200]!r})")
    m.pick("Back").pick("Back").pick("Back")
    expect(m.title == "Plugins" and "Create" in m.names(), f"and back to where the list was ({m.title}, {m.names()})")
    expect(Menu(me).open("guide maps").title == "Maps", "/guide maps goes straight there")
    # A press nobody was offered: the form's number with a button that is not there.
    form = next(iter(Menu(me).open("guide maps").buttons().values()))["form"]
    press(me, {"form": form, "button": 31})
    expect(Menu(me).open("plugins off maps").title == "" and "maps" in str(me.run("plugins")), "a player switches nothing off")

    n = Menu(op).open("guide")
    expect("Manage plugins" in n.names() and "Enabled" in n.words.get("Maps", ""), f"an operator sees how each is doing ({n.words})")
    n.pick("Maps")
    expect("Server impact: " in n.body, f"how heavy it is ({n.body[:200]!r})")
    expect("maps.wasm" in n.body and "Disable" in n.names(), f"and may switch it ({n.body[:80]!r}, {n.names()})")
    n.pick("Disable")
    expect(n.title == "Disable Maps?", f"after a question ({n.title})")
    op.chat.clear()
    n.pick("Disable", 0.2).wait("Maps")
    expect("Disabled" in n.body and "Enable" in n.names(), f"the menu comes back and says it is off ({n.body[:80]!r})")
    names = Menu(me).open("guide").every()
    expect("Maps" not in names and "Create" in names, f"players do not see it any more ({names})")
    n.pick("Enable").pick("Enable", 0.2).wait("Maps")
    expect(n.body.startswith("Enabled"), f"and on again ({n.body[:60]!r})")
    expect("Maps" in Menu(me).open("guide").every(), "for the players too")

    n.open("guide").pick("Manage plugins")
    expect(" disabled" in n.body and "Reload all" in n.names(), f"the owner's page ({n.body[:200]!r}, {n.names()})")
    n.pick("Check changes", 0.2)
    wait(op, "would", 20.0)
    expect(any("Nothing would change" in c or "reload would do" in c for c in op.chat), f"tells in the chat what a reload would do ({op.chat})")
    n.open("guide").pick("Manage plugins").pick("Reload all").pick("Reload", 0.2).wait("Manage plugins")
    expect(n.title == "Manage plugins", f"a reload comes back to it ({n.title})")
    me.chat.clear()
    me.pump(1.0)
    expect(not any("Menu" in c for c in me.chat), "nobody is welcomed twice")

    # Someone the owner lets manage, below the level /plugins asks for.
    op.run("perm player Reader add guide.manage", 0.5)
    m = Menu(me).open("guide maps")
    m.pick("Disable").pick("Disable", 0.2).wait("Maps")
    expect("Disabled" in m.body, f"the permission guide.manage is enough ({m.body[:60]!r})")
    op.run("perm player Reader remove guide.manage", 0.5)
    m.pick("Enable")
    expect(m.title == "Plugins", f"and without it an old button leads nowhere ({m.title!r})")
    Menu(op).open("guide maps").pick("Enable").pick("Enable", 0.2).wait("Maps")
    s = suggestions(op, "guide ")
    expect(s and {"create", "maps"} <= set(s[1]), f"names complete ({s})")

    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
