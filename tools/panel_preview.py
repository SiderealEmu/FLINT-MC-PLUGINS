#!/usr/bin/env python3
"""Checks the panels' Bedrock screen and draws what it should look like, since no Bedrock game
runs here:

    python3 tools/panel_preview.py <pack> <the game's ui folder> <form.json> <picture.png>

<pack>: the plugins' Bedrock pack, unpacked (tools/join_test.sh keeps it as bedrock.mcpack).
<the game's ui folder>: resource_pack/ui of Mojang's bedrock-samples.
<form.json>: a form as the server sends it (tools/skills_bedrock.js saves some).

It reads the screen files as the game does, as far as our screen needs it: elements that build on
others (`name@space.base`), `$` variables, bindings and their sums, sizes and stacks. Whatever it
does not know, a name that leads nowhere or a missing picture ends it with an error. The real
game's letters are wider or narrower in places, and its scroll bar is not drawn.
"""

import glob
import json
import os
import re
import sys

from PIL import Image

SCALE = 3
HERE = os.path.dirname(os.path.abspath(__file__))
problems = []


def problem(text):
    if text not in problems:
        problems.append(text)


def load(path):
    text = open(path, encoding="utf-8-sig").read()
    # Comments, but not what looks like one in a string.
    text = re.sub(r'("(?:\\.|[^"\\])*")|//[^\n]*|/\*.*?\*/', lambda m: m[1] or "", text, flags=re.S)
    return json.loads(re.sub(r",(\s*[}\]])", r"\1", text), strict=False)


class Screen:
    def __init__(self, pack, vanilla):
        self.pack, self.elements = pack, {}
        for path in sorted(glob.glob(os.path.join(vanilla, "**", "*.json"), recursive=True)):
            try:
                self.add(load(path), True)
            except ValueError:
                pass  # Not a screen we need; what is missing is named later.
        for path in glob.glob(os.path.join(pack, "ui", "*.json")):
            if not path.endswith("_ui_defs.json"):
                self.add(load(path), False)

    def add(self, screens, vanilla):
        if not isinstance(screens, dict) or "namespace" not in screens:
            return
        space = screens["namespace"]
        for key, body in screens.items():
            if not isinstance(body, dict):
                continue
            name, _, base = key.partition("@")
            if "/" in name:  # A change to a child of one of the game's own.
                head, *way = name.split("/")
                at = self.elements.get(f"{space}.{head}")
                for step in way:
                    at = at and next((v for c in at[1].get("controls", []) for k, v in c.items() if k.split("@")[0] == step), None)
                    at = at and ("", at)
                if not at:
                    problem(f"{space}.{name} is not in the game's files")
                else:
                    at[1].update(body)
                continue
            full = f"{space}.{name}"
            if full in self.elements and not vanilla:
                self.elements[full][1].update(body)
            else:
                self.elements[full] = (self.full(base, space), dict(body))

    @staticmethod
    def full(base, space):
        return base if not base or "." in base or base.startswith("$") else f"{space}.{base}"

    def build(self, key, body, outer, space):
        """A control with all it builds on: its own values over those of its bases."""
        name, _, base = key.partition("@")
        layers = [body]
        base = self.value(base, outer) if base.startswith("$") else base
        base = self.full(base, space) if base else ""
        while base:
            if base not in self.elements:
                problem(f"{name} builds on {base}, which nobody has")
                break
            up, more = self.elements[base]
            layers.append(more)
            space = base.split(".")[0]
            base = up
        whole, variables = {}, dict(outer)
        # A default counts only where nothing outside or nearer sets it.
        near = {}
        for layer in reversed(layers):
            for k, v in layer.items():
                if k.startswith("$"):
                    n, _, default = k.partition("|")
                    if not default or (n not in outer and n not in near):
                        near[n] = v
                else:
                    whole[k] = v
        variables.update({n: v for n, v in near.items()})
        return name, whole, variables, space

    def value(self, v, variables, bag=None):
        for _ in range(8):
            if isinstance(v, str) and v.startswith("$") and re.fullmatch(r"\$\w+", v):
                if v not in variables:
                    problem(f"{v} is not set")
                    return None
                v = variables[v]
            else:
                break
        if isinstance(v, str) and v.startswith("("):
            return Sum(v, variables, bag or {}).all()
        if isinstance(v, list):
            return [self.value(x, variables, bag) for x in v]
        return v


class Sum:
    """An expression: `(not (#a = 'b'))`, `('%.4s' * #text)`."""

    def __init__(self, text, variables, bag):
        self.tokens = re.findall(r"'[^']*'|[#$][\w]+|\d+\.?\d*|\w+|[()=<>+\-*/]", text)
        self.text, self.variables, self.bag, self.at = text, variables, bag, 0

    def peek(self):
        return self.tokens[self.at] if self.at < len(self.tokens) else None

    def take(self):
        self.at += 1
        return self.tokens[self.at - 1]

    def all(self):
        v = self.any_of()
        if self.peek() is not None:
            problem(f"cannot read {self.text}")
        return v

    def any_of(self):
        v = self.each_of()
        while self.peek() in ("or", "and", "=", "<", ">"):
            op, w = self.take(), self.each_of()
            v = {"or": lambda: v or w, "and": lambda: v and w, "=": lambda: v == w, "<": lambda: v < w, ">": lambda: v > w}[op]()
        return v

    def each_of(self):
        v = self.one()
        while self.peek() in ("+", "-", "*", "/"):
            op, w = self.take(), self.one()
            if isinstance(v, str) and v.startswith("%") and op == "*":
                n = re.fullmatch(r"%\.(\d+)s", v)
                v = str(w).encode()[: int(n[1])].decode(errors="replace")
            elif isinstance(v, str) or isinstance(w, str):
                if op not in "+-":
                    problem(f"{op} between words in {self.text}")
                v = str(v) + str(w) if op == "+" else str(v).replace(str(w), "") if w else v
            else:
                v = {"+": lambda: v + w, "-": lambda: v - w, "*": lambda: v * w, "/": lambda: v / w}[op]()
        return v

    def one(self):
        t = self.take()
        if t == "(":
            v = self.any_of()
            if self.peek() != ")":
                problem(f"a bracket is open in {self.text}")
            self.at += 1
            return v
        if t == "not":
            return not self.one()
        if t[0] == "'":
            return t[1:-1]
        if t[0] == "$":
            return self.variables.get(t, "")
        if t[0] == "#":
            if t not in self.bag and not t.startswith("#is_"):  # (What kind of device it is.)
                problem(f"nothing sets {t} before {self.text}")
            return self.bag.get(t, "")
        return {"true": True, "false": False}.get(t, float(t) if t[0].isdigit() else t)


class Box:
    """A control on the screen: what it is, and its size once that is known."""

    def __init__(self, s, form, key, body, outer, space, collection=(None, None)):
        self.s, self.form = s, form
        self.name, self.p, self.v, self.space = s.build(key, body, outer, space)
        get = lambda k, d=None: s.value(self.p.get(k, d), self.v)
        self.get = get
        self.type = get("type")
        if self.type is None:
            problem(f"{self.name} has no type")
        self.gone = bool(get("ignored", False))
        self.collection = (get("collection_name") or collection[0], collection[1])
        if "collection_index" in self.p:
            self.collection = (self.collection[0], get("collection_index"))
        self.bag, self.kids = {}, []
        self.visible = get("visible", True) is not False
        if self.gone:
            return
        for b in get("bindings") or []:
            self.bind({k: s.value(x, self.v) if k != "source_property_name" else x for k, x in b.items()})
        self.visible = self.visible and self.bag.get("#visible", True) not in (False, "false")
        if not self.visible:
            return  # The game's own form, or an empty place.
        kids = [(k, b) for c in get("controls") or [] for k, b in c.items()]
        content = self.v.get("$scrolling_content")
        if self.type == "scroll_view":  # Only what is scrolled matters here.
            kids = [(f"content@{content}", {})]
        for k, b in kids:
            kid = Box(s, form, k, b, self.v, self.space, self.collection)
            if not kid.gone:
                self.kids.append(kid)
        if self.type == "button":
            for state in ("default_control", "hover_control", "pressed_control"):
                if get(state) not in [k.name for k in self.kids]:
                    problem(f"the button {self.name} has no {state} {get(state)}")
            if not get("button_mappings") or not self.v.get("$pressed_button_name"):
                problem(f"the button {self.name} does nothing")
            self.kids = [k for k in self.kids if k.name not in (get("hover_control"), get("pressed_control"))]

    def bind(self, b):
        kind, name = b.get("binding_type", "global"), b.get("binding_name")
        to = b.get("binding_name_override", name)
        if kind == "none" or kind == "collection_details":
            if kind != "none" and self.collection[1] is None:
                problem(f"{self.name} is in no collection")
            return
        if kind == "view":
            source = b["source_property_name"]
            if b.get("source_control_name"):
                return
            self.bag[b["target_property_name"]] = Sum(source, {k: self.s.value(v, self.v) for k, v in self.v.items() if k in source}, self.bag).all()
        elif kind == "collection":
            collection, index = self.collection
            if b.get("binding_collection_name") != collection or index is None:
                return problem(f"{self.name} reads {name} of {b.get('binding_collection_name')}, but is in {collection} at {index}")
            buttons = self.form["buttons"]
            self.bag[to] = {"#form_button_text": buttons[index]["text"] if index < len(buttons) else ""}.get(name, "")
        else:
            known = {"#title_text": self.form["title"], "#form_text": self.form["content"]}
            if name in known:
                self.bag[to] = known[name]

    # ----- sizes -----

    def length(self, v, axis, room):
        """`v`: 12, "100% - 4px", "100%c"."""
        if isinstance(v, (int, float)):
            return v
        total = 0
        for sign, n, unit in re.findall(r"([+-]?)\s*(\d+\.?\d*)\s*(%cm|%c|%|px|)", v):
            n = float(n) * (-1 if sign == "-" else 1)
            if unit.startswith("%c"):
                sizes = [k.size[axis] for k in self.kids if k.visible]
                along = self.type == "stack_panel" and axis == (0 if self.get("orientation") == "horizontal" else 1)
                n *= (sum(sizes) if along else max(sizes, default=0)) / 100
            elif unit == "%":
                n *= room / 100
            total += n
        return total

    def layout(self, room, fill=(None, None)):
        size = self.get("size") or ["100%", "100%"]
        self.size = [0, 0]
        ready = [None, None]
        for a in (0, 1):
            if size[a] == "fill":
                ready[a] = fill[a] if fill[a] is not None else room[a]
            elif size[a] == "default":
                ready[a] = room[a]
            elif not (isinstance(size[a], str) and "%c" in size[a]):
                ready[a] = self.length(size[a], a, room[a])
        inner = [r if r is not None else room[a] for a, r in enumerate(ready)]
        along = {"horizontal": 0}.get(self.get("orientation"), 1) if self.type == "stack_panel" else None
        rest = list(inner)
        waits = []
        for k in self.kids:
            if along is not None and (k.get("size") or [0, 0])[along] == "fill":
                waits.append(k)
                continue
            k.layout(inner)
            if along is not None and k.visible:
                rest[along] -= k.size[along]
        for k in waits:
            k.layout(inner, tuple(rest[a] if a == along else None for a in (0, 1)))
        self.size = [ready[a] if ready[a] is not None else self.length(size[a], a, room[a]) for a in (0, 1)]

    # ----- drawing -----

    def draw(self, out, x, y, layer, clip):
        """Collects (layer, order, picture, x, y, clip)."""
        if not self.visible:
            return
        layer += self.get("layer") or 0
        w, h = self.size
        if self.type == "image":
            path = self.bag.get("#texture") or self.get("texture")
            alpha = self.get("alpha")
            picture = self.picture(path, w, h)
            if picture:
                if alpha not in (None, 1):
                    picture.putalpha(picture.getchannel("A").point(lambda a: int(a * alpha)))
                out.append((layer, len(out), picture, x, y, clip))
        if self.type == "label":
            text = self.get("text") or ""
            text = self.bag.get(text, "") if text.startswith("#") else text
            out.append((layer, len(out), words(text, self.get("font_scale_factor") or 1, w, h, self.name), x, y, clip))
        if self.type == "scroll_view":
            clip = (x, y, x + w, y + h)
        spots = {"top_left": (0, 0), "top_middle": (0.5, 0), "top_right": (1, 0), "left_middle": (0, 0.5), "center": (0.5, 0.5), "right_middle": (1, 0.5),
                 "bottom_left": (0, 1), "bottom_middle": (0.5, 1), "bottom_right": (1, 1)}
        down = 0
        for k in self.kids:
            if not k.visible:
                continue
            fro, to = spots[k.get("anchor_from") or "center"], spots[k.get("anchor_to") or "center"]
            off = [k.length(v, a, self.size[a]) for a, v in enumerate(k.get("offset") or [0, 0])]
            at = [self.size[a] * fro[a] - k.size[a] * to[a] + off[a] for a in (0, 1)]
            if self.type == "stack_panel":
                along = 0 if self.get("orientation") == "horizontal" else 1
                at = [off[0], off[1]]
                at[along] += down
                down += k.size[along]
            if self.type in ("panel", "button") and self.name != "flint_forms" and "scroll" not in self.space + self.name:
                if at[0] < -1 or at[0] + k.size[0] > w + 1:
                    if w > 0 and k.type != "panel" and k.type != "scroll_view" and k.name not in ("over",):
                        problem(f"{k.name} sticks out of {self.name} ({at[0]:.0f}+{k.size[0]:.0f} of {w:.0f})")
            k.draw(out, x + at[0], y + at[1], layer, clip)

    def picture(self, path, w, h):
        file = os.path.join(self.s.pack, path + ".png")
        if not os.path.exists(file):
            if path.startswith("textures/flint_panels"):
                problem(f"there is no picture {path}")
            return None
        p = Image.open(file).convert("RGBA")
        w, h = max(round(w), 1), max(round(h), 1)
        about = file[:-4] + ".json"
        if os.path.exists(about):
            e = load(about)["nineslice_size"]
            out = Image.new("RGBA", (w, h))
            for sx0, sx1, x0, x1 in [(0, e, 0, e), (e, p.width - e, e, w - e), (p.width - e, p.width, w - e, w)]:
                for sy0, sy1, y0, y1 in [(0, e, 0, e), (e, p.height - e, e, h - e), (p.height - e, p.height, h - e, h)]:
                    if x1 > x0 and y1 > y0:
                        out.paste(p.crop((sx0, sy0, sx1, sy1)).resize((x1 - x0, y1 - y0), 0), (x0, y0))
            p = out
        return p.resize((w * SCALE, h * SCALE), 0)


COLOURS = {"0": "000000", "4": "aa0000", "6": "ffaa00", "7": "c6c6c6", "8": "555555", "9": "5555ff", "a": "55ff55", "b": "55ffff", "c": "ff5555", "d": "ff55ff", "e": "ffff55", "f": "ffffff"}


def wrap(text, room, widths):
    """Breaks lines where the game would: before the word that is too long."""
    wide = lambda t: sum((widths[ord(c) - 0x20] or 3) + 1 if 0x20 <= ord(c) < 0x100 else 6 for c in re.sub("§.", "", t))
    lines = []
    for line in text.split("\n"):
        now = ""
        for word in line.split(" "):
            if now and wide(now + " " + word) > room + 1:
                lines.append(now)
                now = word
            else:
                now = now + " " + word if now else word
        lines.append(now)
    return "\n".join(lines)


def words(text, scale, room, high, who):
    """Text in our own letters, which are about as wide as the game's."""
    folder = os.path.join(HERE, "..", "panels", "assets", "java")
    sheet, widths = Image.open(os.path.join(folder, "big.png")).convert("RGBA"), open(os.path.join(folder, "big.bin"), "rb").read()
    out = Image.new("RGBA", (600, 60))
    x, y, colour = 0, 0, "ffffff"
    text = wrap(text, room / scale, widths)
    i = 0
    while i < len(text):
        c = text[i]
        i += 1
        if c == "§":
            colour = COLOURS.get(text[i], "ffffff")
            i += 1
        elif c == "\n":
            x, y = 0, y + 10
        else:
            n = ord(c) - 0x20
            w = widths[n] if 0 <= n < 224 else 5
            letter = sheet.crop((n % 16 * 8, n // 16 * 24, n % 16 * 8 + 8, n // 16 * 24 + 11))
            out.paste(tuple(bytes.fromhex(colour)) + (255,), (x, y), letter)
            x += (w + 1) if w else 4
    if (y + 9) * scale > high + 1:
        problem(f"the words {text!r} are {(y + 9) * scale:.0f} high and have {high:.0f} in {who}")
    return out.resize((round(600 * SCALE * scale), round(60 * SCALE * scale)), Image.BILINEAR if scale != 1 else 0)


def main():
    pack, vanilla, form, picture = sys.argv[1:5]
    form = json.load(open(form))
    s = Screen(pack, vanilla)
    factory = next(c["server_form_factory"] for c in s.elements["server_form.main_screen_content"][1]["controls"])
    top = Box(s, form, "form" + factory["control_ids"]["long_form"], {}, {"$touch": False}, "server_form")
    screen = (400, 240)
    top.layout(screen)
    out = []
    top.draw(out, (screen[0] - top.size[0]) / 2, (screen[1] - top.size[1]) / 2, 0, None)
    image = Image.new("RGBA", (screen[0] * SCALE, screen[1] * SCALE), (92, 118, 92, 255))
    for _, _, p, x, y, clip in sorted(out, key=lambda o: o[:2]):
        x, y = round(x * SCALE), round(y * SCALE)
        if clip:
            x0, y0, x1, y1 = (round(c * SCALE) for c in clip)
            p = p.crop((max(x0 - x, 0), max(y0 - y, 0), min(x1 - x, p.width), min(y1 - y, p.height))) if y1 > y and y + p.height > y0 else None
            x, y = max(x, x0), max(y, y0)
        if p and p.width and p.height:
            image.alpha_composite(p.crop((0, 0, min(p.width, image.width - x), min(p.height, image.height - y))), (x, y))
    image.convert("RGB").save(picture)
    for p in problems:
        print("PROBLEM", p)
    print("FAILED" if problems else "PASS", picture)
    sys.exit(bool(problems))


if __name__ == "__main__":
    main()
