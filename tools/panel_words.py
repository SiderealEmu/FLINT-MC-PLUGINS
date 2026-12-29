"""Reads the drawn screens (shared/panels) that the scripted Java client is shown: a dialog whose
text is letters of fonts of ours, with stretches of it that can be clicked. A chest menu of a
plugin's is read by the names of its items.

Import it after Flint's tools folder is in sys.path:

    page = Page(bot).look()      # what is on the bot's screen
    page.title, page.body        # what is written on it
    page.names()                 # what can be clicked
    page.pick("Commands")        # clicks what starts with this, turning the pages of a list
"""

import os
import re
import struct

import command_bot
import plugin_bot
from command_bot import rvi

ASSETS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared", "panels", "assets")
OPEN_SCREEN, CONTENT, DIALOG, CLOSE = 61, 19, 144, 18
LINE = 9


def rust(file, name):
    """A list of numbers in one of the library's files."""
    text = open(os.path.join(ASSETS, "..", "src", file), encoding="utf-8").read()
    return [int(n) for n in re.search(r"const " + name + r"[^=]*= \[(.*?)\];", text, re.S)[1].replace("\n", " ").replace(" ", "").strip(",").split(",")]


GAME = rust("java.rs", "GAME")
BIG, SMALL = (open(os.path.join(ASSETS, "java", f), "rb").read() for f in ("big.bin", "small.bin"))
LOOKS = {
    name: ([[int(n) for n in pair.split(",")] for pair in re.findall(r"\[(\d+, \d+)\]", halves)], re.findall(r'"(\w+)"', sheets))
    for name, halves, sheets in re.findall(r'look!\("(\w+)", \[[^\]]*\], \[((?:\[\d+, \d+\](?:, )?)+)\], \[([^\]]*)\]', open(os.path.join(ASSETS, "..", "src", "looks.rs"), encoding="utf-8").read())
}


def wide(font, c):
    """How far a letter moves the pen."""
    n = ord(c)
    if 0xF000 <= n < 0xF020:
        return -(1 << (n - 0xF010)) if n >= 0xF010 else 1 << (n - 0xF000)
    of, _, name = font.partition(":")
    if name.startswith("look/"):
        halves, sheets = LOOKS[name[5:]]
        if n < 0xE010:
            return halves[(n - 0xE000) // 2][n % 2]
        with open(os.path.join(ASSETS, "looks", name[5:], sheets[(n - 0xE100) // 64] + ".png"), "rb") as f:
            return struct.unpack(">I", f.read(20)[16:])[0] + 1
    if name.startswith("panel/"):
        return 17
    if n == 0xE0FF:
        return 1
    small = name[0] == "s"
    if c == " ":
        return 3 if small else 4
    return (SMALL[n - 0x20] if small else GAME[n - 0x20] if n < 0x7F else BIG[n - 0x20]) + 1


def read(contents):
    """What a drawn text has: the words with where they are, as (y, x, words, end), and what can be
    clicked or pointed at, as {"at": (x, lines), "click": payload, "hint": words}."""
    words, areas, line, x = [], [], 0, 0
    for piece in contents.get("extra", []):
        font, text = piece.get("font", ""), piece["text"]
        if "click_event" in piece or "hover_event" in piece:
            w = sum(wide(font, c) for c in text)
            hint = piece.get("hover_event", {}).get("value", "")
            click = piece.get("click_event", {}).get("payload")
            for a in areas:
                if a["x"] == (x, x + w) and a["click"] == click and a["hint"] == hint and a["lines"][-1] == line - 1:
                    a["lines"].append(line)
                    break
            else:
                areas.append({"x": (x, x + w), "lines": [line], "click": click, "hint": hint})
            x += w
            continue
        run, start = "", x
        for c in text:
            if c == "\n":
                line, x = line + 1, 0
                continue
            x += wide(font, c)
            if 0x20 <= ord(c) < 0xE000 and re.match(r"flint_panels:[ts]\d", font):
                run += c
            elif not run:
                start = x
        if run.strip("- ") or (run.strip() and len(run) < 3):
            words.append((LINE * line + int(font[-1]), start, run, x))
    return words, areas


def joined(words):
    """Runs of words beside each other as lines, with two spaces where there is a gap."""
    lines = {}
    for y, x, w, end in sorted(words):
        line = lines.setdefault(y, [])
        if line and x > line[-1][1] + 8:
            line.append(("  ", x))
        line.append((w, end))
    return ["".join(w for w, _ in line) for line in lines.values()]


def bare(text):
    return re.sub("§.", "", text)


def dialog(bot):
    """`plugin_bot.dialog`, and for a drawn one its "title" and what is written on it as text."""
    d = plugin_bot.dialog(bot)
    if d and is_drawn(d):
        page = Page(bot)
        page.take(d)
        d = {**d, "title": page.title, "body": [{"contents": page.body}], "actions": [{"label": n, "action": {"payload": p}} for n, p in page.areas.items()]}
    return d


def is_drawn(d):
    body = d.get("body") or [{}]
    contents = (body[0] if isinstance(body, list) else body).get("contents")
    return isinstance(contents, dict) and any("look/" in p.get("font", "") for p in contents.get("extra", []))


def said(text):
    """The words of a text of the game's."""
    if isinstance(text, dict):
        return bare(text.get("text", "")) + "".join(said(t) for t in text.get("extra", []))
    return bare(str(text))


class Page:
    def __init__(self, bot):
        self.bot, self.d, self.slots, self.areas, self.title, self.right, self.body = bot, None, {}, {}, "", "", ""

    def take(self, d):
        """What a drawn dialog shows. `hints`: what is said of a thing that is pointed at, `words`: what is
        written on it."""
        words, areas = read(d["body"][0]["contents"])
        self.hints, self.words = {}, {}
        for a in areas:
            low, high = LINE * a["lines"][0] - 3, LINE * a["lines"][-1] + 8
            mine = [w for w in words if a["x"][0] <= w[1] < a["x"][1] and low <= w[0] <= high]
            words = [w for w in words if w not in mine]
            hint = bare(a["hint"]).split("\n")
            name = hint[0] or (joined(mine) or [""])[0]
            if re.match(r"Page \d+ of \d+$", hint[-1]) and name in ("Next", "Previous"):
                name += " page"
            if name in ("<", ">"):  # Beside the title, or in a book: its list is on its left page, and the recipes of an item on its right.
                name = {"<": "Previous ", ">": "Next "}[name] + ("page" if a["x"][0] < 168 or a["lines"][0] < 2 else "recipe")
            self.hints.setdefault(name, "\n".join(hint[1:] if hint[0] else joined(mine)[1:]))
            self.words.setdefault(name, "\n".join(joined(mine)))
            if a["click"]:
                self.areas.setdefault(name, a["click"])
        lines = joined([w for w in words if w[2] not in ("<", ">")])
        self.title, _, self.right = (lines or [""])[0].partition("  ")
        self.body = "\n".join(lines[1:])

    def look(self):
        """What came last since the bot's packets were cleared."""
        self.d, self.slots, self.areas, self.title, self.right, self.body, self.hints, self.words = None, {}, {}, "", "", "", {}, {}
        last = [p for p, _ in self.bot.pk if p in (OPEN_SCREEN, DIALOG)]
        if last[-1:] == [DIALOG]:
            self.d = plugin_bot.dialog(self.bot) or {}
            if self.d and is_drawn(self.d):
                self.take(self.d)
                return self
            self.title = said(self.d.get("title", ""))
            body = self.d.get("body", [])
            self.body = "\n".join(said(b["contents"]) for b in (body if isinstance(body, list) else [body]) if "contents" in b).strip("\n")
        elif last:
            data = self.bot.got(OPEN_SCREEN)[-1]
            self.title = bare(command_bot.text(data, rvi(data, rvi(data, 0)[1])[1])[0])
            try:
                _, stacks, _ = plugin_bot.screen(self.bot)
            except ValueError:  # Items with more to them than the bot reads: a title is all there is.
                return self
            for n, s in enumerate(stacks[:-36]):
                if s[1] and "custom_name" in s[2]:
                    self.slots.setdefault(bare(s[2]["custom_name"]), n)
        return self

    def buttons(self):
        """A dialog's buttons: their words, and what to press."""
        if self.areas:
            return self.areas
        acts = (self.d.get("actions") or [self.d[k] for k in ("yes", "no", "action") if k in self.d]) if self.d else []
        return {said(a["label"]): a["action"].get("payload") or a["action"].get("additions") for a in acts}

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

    def whole(self):
        """A text with all its pages, which is left on its last."""
        text = self.body
        while "Next page" in self.names():
            self.click("Next page", 0.3)
            text += "\n" + self.body
        return text

    def every(self):
        """The names on all pages of a list, which is left on its last."""
        names = self.names()
        while "Next page" in self.names():
            self.click("Next page", 0.3)
            names += [n for n in self.names() if n not in names]
        return names
