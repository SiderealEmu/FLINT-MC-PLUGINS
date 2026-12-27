"""Reads the drawn screens (panels/) that the scripted Java client is shown: the panel is a chest
screen whose title is letters of a font of ours, or a dialog whose words have them too.

Import it after Flint's tools folder is in sys.path:

    page = Page(bot).look()      # what is on the bot's screen
    page.title, page.body        # a dialog's text, or what the chest's title says
    page.names()                 # what can be clicked
    page.pick("Commands")        # clicks what starts with this, turning the pages of a list
"""

import os
import re

import command_bot
import plugin_bot
from command_bot import rvi

ASSETS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared", "panels", "assets", "java")
PENS, WORDS, DOUBLE, LETTERS = 0xF0400, 0xF1000, 0xF4000, 224
PAIRS = open(os.path.join(ASSETS, "pairs.txt"), encoding="utf-8").read()
OPEN_SCREEN, CONTENT, DIALOG, CLOSE = 61, 19, 144, 18

theirs = command_bot.nbt


def nbt(b, i, t):
    """A string with letters outside the first plane has them in two halves."""
    if t != 8:
        return theirs(b, i, t)
    n = int.from_bytes(b[i : i + 2], "big")
    halves = b[i + 2 : i + 2 + n].decode("utf-8", "surrogatepass")
    return halves.encode("utf-16", "surrogatepass").decode("utf-16", "replace"), i + 2 + n


command_bot.nbt = plugin_bot.nbt = nbt


def read(text):
    """The words in a drawn text. The game's own letters stay; colours go."""
    out, was, gap = "", None, 0
    for c in re.sub("§.", "", text):
        n = ord(c)
        if n < 0xF0000:
            out, was, gap = out + c, None, 0
        elif PENS - 400 <= n <= PENS + 400:
            gap += n - PENS
        elif n >= WORDS:
            height = (n - (DOUBLE if n >= DOUBLE else WORDS)) // LETTERS
            letter = (n - WORDS) % LETTERS
            letter = PAIRS[2 * ((n - DOUBLE) % LETTERS) :][:2] if n >= DOUBLE else chr(letter + 0x20)
            # The pen goes over a blank between words, and goes away between two texts.
            if out and (was is not None or gap) and not out.endswith("\n"):
                out += "" if was == height and not gap else " " if was == height and 0 < gap < 8 else "|"
            out, was, gap = out + letter, height, 0
        else:
            was, gap = None, 0
    return out.strip("|")


def dialog(bot):
    """`plugin_bot.dialog`, with the words of ours readable."""

    def undress(v):
        if isinstance(v, dict):
            return {k: undress(x) for k, x in v.items()}
        if isinstance(v, list):
            return [undress(x) for x in v]
        return read(v) if isinstance(v, str) and any(ord(c) >= 0xF0000 for c in v) else v

    return undress(plugin_bot.dialog(bot))


class Page:
    def __init__(self, bot):
        self.bot, self.d, self.slots, self.title, self.body = bot, None, {}, "", ""

    def look(self):
        """What came last since the bot's packets were cleared."""
        self.d, self.slots, self.title, self.body = None, {}, "", ""
        last = [p for p, _ in self.bot.pk if p in (OPEN_SCREEN, DIALOG)]
        if last[-1:] == [DIALOG]:
            self.d = plugin_bot.dialog(self.bot) or {}
            self.title = read(self.d.get("title", ""))
            self.body = "\n".join(read(b["contents"]) for b in self.d.get("body", [])).strip("\n")
        elif last:
            data = self.bot.got(OPEN_SCREEN)[-1]
            words = read(command_bot.text(data, rvi(data, rvi(data, 0)[1])[1])[0])
            self.title, _, self.body = words.partition("|")
            try:
                _, stacks, _ = plugin_bot.screen(self.bot)
            except ValueError:  # Items with more to them than the bot reads: a title is all there is.
                return self
            for n, s in enumerate(stacks[:-36]):
                if s[1] and "custom_name" in s[2]:
                    self.slots.setdefault(re.sub("§.", "", s[2]["custom_name"]), n)
        return self

    def buttons(self):
        """A dialog's buttons: their words, and what to press."""
        acts = (self.d.get("actions") or [self.d[k] for k in ("yes", "no", "action") if k in self.d]) if self.d else []
        return {read(a["label"]): a["action"].get("payload") or a["action"].get("additions") for a in acts}

    def names(self):
        return list(self.slots) or list(self.buttons())

    def pick(self, start, secs=0.5, button=0):
        """Clicks what starts with these words; a list is turned to it. False: it is not there."""
        for _ in range(30):
            found = next((n for n in self.names() if n.startswith(start)), None)
            turn = "Next page" if found is None and "Next page" in self.names() else None
            if found is None and turn is None:
                print(f"  (nothing starts with {start!r} among {self.names()})")
                return False
            self.click(found or turn, secs if found else 0.3, button if found else 0)
            if found:
                return True
        return False

    def click(self, name, secs=0.5, button=0):
        if self.slots:
            slot = self.slots[name]
            self.bot.pk.clear()
            self.bot.chat.clear()
            self.bot.click(slot, button)
            self.bot.pump(secs)
        else:
            plugin_bot.press(self.bot, self.buttons()[name], secs)
        self.bot.others()  # They have to answer the server now and then too.
        return self.look()

    def every(self):
        """The names on all pages of a list, which is left on its last."""
        names = self.names()
        while "Next page" in self.names():
            self.click("Next page", 0.3)
            names += [n for n in self.names() if n not in names]
        return names
