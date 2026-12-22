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
from plugin_bot import dialog, join, press, suggestions, wait  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


class Menu:
    """The dialog a bot has open."""

    def __init__(self, bot):
        self.bot, self.d = bot, {}

    def look(self):
        self.d = dialog(self.bot) or {}
        return self

    def open(self, line):
        self.bot.pk.clear()
        self.bot.run(line, 0.6)
        return self.look()

    @property
    def title(self):
        return self.d.get("title", "")

    @property
    def body(self):
        return "\n".join(b["contents"] for b in self.d.get("body", []))

    def buttons(self):
        acts = self.d.get("actions") or [self.d[k] for k in ("yes", "no", "action") if k in self.d]
        return {a["label"]: a["action"]["payload"] for a in acts}

    def pick(self, start, secs=0.5):
        found = [v for k, v in self.buttons().items() if k.startswith(start)]
        if not found:
            print(f"  (no button {start!r} among {list(self.buttons())})")
            self.d = {}
            return self
        press(self.bot, found[0], secs)
        return self.look()

    def wait(self, title, secs=20.0):
        """Until a dialog with this title comes up by itself."""
        self.d = {}
        for _ in range(int(secs / 0.1)):
            self.bot.pump(0.1)
            if self.look().title == title:
                break
        return self


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("GuideOp", out)
    me = join("Reader", out)

    wait(me, "/guide", 8.0)
    told = [c for c in me.chat if "/guide" in c]
    expect(len(told) == 1 and "plugins" in told[0], f"a new player is told of the menu ({told})")

    m = Menu(me).open("guide")
    names = list(m.buttons())
    expect(m.title == "Plugins on this server" and {"Create", "Maps", "Guide"} <= set(names), f"it lists the plugins ({names})")
    expect("Manage plugins" not in names, "and offers a player nothing to manage")
    m.pick("Create")
    expect(m.title == "Create" and "What it adds" in m.body and "How to begin" in m.body and "create.wasm" not in m.body, f"a plugin's page says what it adds ({m.body[:80]!r})")
    expect(not any(b.startswith("Switch") for b in m.buttons()), "with no switch")
    m.pick("Commands")
    expect("/create" in m.body or "no commands" in m.body, f"the commands are listed ({m.body[:120]!r})")
    m.pick("Back").pick("Spoilers")
    expect(m.d.get("type") == "minecraft:confirmation" and "explosion" not in m.body, f"spoilers ask first ({m.body[:80]!r})")
    m.pick("Show me")
    expect("explosion" not in m.body and "Two odd clocks and an odd bell" in m.buttons(), "then show titles only")
    m.pick("Two odd clocks")
    expect("explosion" in m.body, "then the one that was picked")
    expect(Menu(me).open("guide maps").title == "Maps", "/guide maps goes straight there")
    # A press nobody was offered: the form's number with a button that is not there.
    form = next(iter(Menu(me).open("guide").buttons().values()))["form"]
    press(me, {"form": form, "button": 31})
    expect(Menu(me).open("plugins off maps").title == "" and "maps" in str(me.run("plugins")), "a player switches nothing off")

    n = Menu(op).open("guide")
    expect("Manage plugins" in n.buttons() and any(b.startswith("Maps§r: §aOn") for b in n.buttons()), f"an operator sees how each is doing ({list(n.buttons())})")
    n.pick("Maps")
    expect("maps.wasm" in n.body and "Switch off" in n.buttons(), f"and may switch it ({n.body[:80]!r})")
    n.pick("Switch off")
    expect(n.title == "Switch Maps off?", "after a question")
    op.chat.clear()
    n.pick("Switch off", 0.2).wait("Maps")
    expect("Switched off" in n.body and "Switch on" in n.buttons(), f"the menu comes back and says it is off ({n.body[:80]!r})")
    names = list(Menu(me).open("guide").buttons())
    expect("Maps" not in names and "Create" in names, f"players do not see it any more ({names})")
    n.pick("Switch on").pick("Switch on", 0.2).wait("Maps")
    expect(n.body.startswith("§aOn"), f"and on again ({n.body[:60]!r})")
    expect("Maps" in Menu(me).open("guide").buttons(), "for the players too")

    n.open("guide").pick("Manage plugins")
    expect("switched off" in n.body and "Reload all plugins" in n.buttons(), f"the owner's page ({n.body[:200]!r})")
    n.pick("What would a reload change?", 0.2)
    wait(op, "would change", 20.0)
    expect(any("Nothing would change" in c for c in op.chat), f"tells in the chat what a reload would do ({op.chat})")
    n.open("guide").pick("Manage plugins").pick("Reload all plugins").pick("Reload", 0.2).wait("Manage plugins")
    expect(n.title == "Manage plugins", "a reload comes back to it")
    me.chat.clear()
    me.pump(1.0)
    expect(not any("/guide" in c for c in me.chat), "nobody is welcomed twice")

    # Someone the owner lets manage, below the level /plugins asks for.
    op.run("perm player Reader add guide.manage", 0.5)
    m = Menu(me).open("guide maps")
    m.pick("Switch off").pick("Switch off", 0.2).wait("Maps")
    expect("Switched off" in m.body, f"the permission guide.manage is enough ({m.body[:60]!r})")
    op.run("perm player Reader remove guide.manage", 0.5)
    m.pick("Switch on")
    expect(m.title == "Plugins on this server", f"and without it an old button leads nowhere ({m.title!r})")
    Menu(op).open("guide maps").pick("Switch on").pick("Switch on", 0.2).wait("Maps")
    s = suggestions(op, "guide ")
    expect(s and {"create", "maps"} <= set(s[1]), f"names complete ({s})")

    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
