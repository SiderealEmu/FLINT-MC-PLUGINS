#!/usr/bin/env python3
"""Checks the panels' Bedrock screen and draws what it should look like, since no Bedrock game
runs here:

    python3 tools/panel_preview.py <pack> <the game's ui folder> <form.json> <picture.png> [pocket] [step=<n>] [on=<n>]

<pack>: the plugins' Bedrock pack, unpacked (tools/join_test.sh keeps it as bedrock.mcpack).
<the game's ui folder>: resource_pack/ui of Mojang's bedrock-samples.
<form.json>: a form as the server sends it (tools/skills_bedrock.js saves some), or a chest screen:
{"type": "chest", "title": "...", "rows": 3 or 6}. `pocket` draws a chest as phones show it, `step=7` an animation at its eighth picture,
`on=3` the pointer on the form's fourth button, `on=x` on the cross.

It reads the screen files as the game does, as far as our screen needs it: elements that build on
others (`name@space.base`), `$` variables, also those with a condition, bindings and their sums,
sizes, stacks, grids and what a form makes of its fields. Whatever it does not know, a name that
leads nowhere or a missing picture ends it with an error. In the game's own parts it is less
strict: of what they are told while they run it knows only what a form says. The real game's
letters are wider or narrower in places, and its scroll bar is not drawn.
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
STEP = next((int(a[5:]) for a in sys.argv if a.startswith("step=")), 0)
ON = next((a[3:] for a in sys.argv if a.startswith("on=")), None)


def problem(text):
    if text not in problems:
        problems.append(text)


def load(path):
    text = open(path, encoding="utf-8-sig").read()
    # Comments, but not what looks like one in a string.
    text = re.sub(r'("(?:\\.|[^"\\])*")|//[^\n]*|/\*.*?\*/', lambda m: m[1] or "", text, flags=re.S)
    return json.loads(re.sub(r",(\s*[}\]])", r"\1", text), strict=False)


class Screen:
    def __init__(self, pack, vanilla, pocket=False):
        self.pack, self.elements, self.vanilla = pack, {}, os.path.join(vanilla, "..")
        self.outer = load(os.path.join(vanilla, "_global_variables.json"))
        self.outer.update({"$desktop_screen": not pocket, "$pocket_screen": pocket, "$touch": False, "$is_ps4": False, "$game_pad": False})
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
                was = self.elements[full][1]
                for change in body.get("modifications", []):
                    if change.get("operation") != "insert_back" or not isinstance(was.get(change.get("array_name")), list):
                        problem(f"{full}: a change this does not know, or to a list the game does not have: {change.get('array_name')}")
                        continue
                    was[change["array_name"]] = was[change["array_name"]] + change["value"]
                was.update({k: v for k, v in body.items() if k != "modifications"})
            else:
                self.elements[full] = (self.full(base, space), dict(body))

    @staticmethod
    def full(base, space):
        return base if not base or "." in base or base.startswith("$") else f"{space}.{base}"

    def build(self, key, body, outer, space):
        """A control with all it builds on: its own values over those of its bases."""
        name, _, base = key.partition("@")
        layers = [body]
        if base.startswith("$"):
            base = self.value(base, outer) or ""
            if "@" in base:  # A name and what it builds on.
                name, _, base = base.partition("@")
        base = self.full(base, space) if base else ""
        while base:
            if base.startswith("$"):
                near = {k.partition("|")[0]: v for layer in reversed(layers) for k, v in layer.items() if k.startswith("$")}
                base = self.full(self.value(base, {**near, **outer}) or base, space)
            if base not in self.elements:
                problem(f"{name} builds on {base}, which nobody has")
                break
            up, more = self.elements[base]
            layers.append(more)
            space = base.split(".")[0]
            base = up
        # (A change to one of the game's parts by its name keeps the part's own base.)
        whole, variables = {}, dict(outer)
        # A default counts only where nothing outside or nearer sets it; one outside is no more
        # than a default itself. ("|soft": the names that have only that.)
        near, soft = {}, set(outer.get("|soft", ()))
        for layer in reversed(layers):
            for k, v in layer.items():
                if k.startswith("$"):
                    n, _, default = k.partition("|")
                    if v != n and (not default or ((n not in outer or n in soft) and near.get(n, "|soft") == "|soft") or n in soft and default):
                        near[n] = v
                        (soft.add if default else soft.discard)(n)
                else:
                    whole[k] = v
        variables.update(near)
        variables["|soft"] = soft
        for layer in reversed(layers):
            some = layer.get("variables") or []
            for block in some if isinstance(some, list) else [some]:
                if "$container_title" in str(block.get("requires")):
                    problem(f"{name}: the game does not know $container_title in a condition, only a copy of it")
                if self.value(block.get("requires", True), variables):
                    variables.update({k.partition("|")[0]: v for k, v in block.items() if k.startswith("$")})
        if name.startswith("$"):
            name = self.value(name, variables)
        return name, whole, variables, space

    def value(self, v, variables, bag=None):
        for _ in range(8):
            if isinstance(v, str) and v.startswith("$") and re.fullmatch(r"\$\w+", v):
                if v not in variables:
                    if "flint" in v:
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
        v = self.variables.get(v, v) if isinstance(v, str) and v.startswith("$") else v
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
            v = self.variables.get(t, "")
            while isinstance(v, str) and v in self.variables:  # A copy of another.
                v = self.variables[v]
            return v
        if t[0] == "#":
            if t not in self.bag and "flint" in self.text:
                problem(f"nothing sets {t} before {self.text}")
            return self.bag.get(t, "")
        if t == "-":
            return -self.one()
        return {"true": True, "false": False}.get(t, float(t) if t[0].isdigit() else t)


class Box:
    """A control on the screen: what it is, and its size once that is known."""

    def __init__(self, s, form, key, body, outer, space, collection=(None, None)):
        self.s, self.form = s, form
        self.name, self.p, self.v, self.space = s.build(key, body, outer, space)
        get = lambda k, d=None: s.value(self.p.get(k, d), self.v)
        self.get = get
        self.type = get("type")
        self.gone = bool(get("ignored", False))
        if self.type is None and not self.gone:
            problem(f"{self.name} has no type")
        ours = "flint" in f"{key} {self.name} {space}" or self.name in ("face", "icon", "bar")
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
        kids = [(k, b) for c in get("controls") or [] for k, b in c.items() if "gamepad" not in k and "focus_border" not in k and k.split("@")[0] != "border"]
        content = self.v.get("$scrolling_content")
        fields = [(k, b, self.collection) for k, b in kids]
        if self.type == "scroll_view":  # Only what is scrolled matters here.
            fields = [(f"content@{content}", {}, self.collection)]
        made = get("factory") or {}
        if made.get("name") == "buttons" and "dropdown" not in str(made.get("control_name")):  # One part for each button or field of the form.
            for n, field in enumerate(form.get("buttons") or form["content"]):
                kind = made["control_ids"].get(field.get("type", "button")) if "control_ids" in made else made["control_name"]
                fields.append((f"made@{kind.lstrip('@')}", {}, (self.collection[0], n)))
        if self.type == "grid":
            self.across, down = get("grid_dimensions") or self.fitting()
            fields = [(f"item@{get('grid_item_template')}", {}, (self.collection[0], n)) for n in range(self.across * down)]
        # What is only there while something is pointed at, held or typed.
        away = {"checked_control", "checked_hover_control", "unchecked_hover_control", "unchecked_locked_control", "checked_locked_control",
                "unchecked_locked_hover_control", "checked_locked_hover_control", "slider_box_hover_control", "slider_box_indent_control", "slider_box_locked_control",
                "hover_control", "pressed_control", "locked_control", "indent_control", "drop_down_area"}
        if self.type == "toggle" and self.field().get("default") is True:
            away = away - {"checked_control"} | {"unchecked_control"}
        away = {get(a) for a in away} if self.type != "image" and self.type != "button" else set()
        for k, b, collection in fields:
            if k.split("@")[0] in away:
                continue
            kid = Box(s, form, k, b, self.v, self.space, collection)
            if not kid.gone:
                self.kids.append(kid)
        if self.type == "button" and not ours:
            self.kids = [k for k in self.kids if k.name == get("default_control")]
        elif self.type == "button":
            for state in ("default_control", "hover_control", "pressed_control"):
                if get(state) not in [k.name for k in self.kids]:
                    problem(f"the button {self.name} has no {state} {get(state)}")
            if not get("button_mappings") or not self.v.get("$pressed_button_name"):
                problem(f"the button {self.name} does nothing")
            on = self.name == "close" if ON == "x" else ON is not None and bool(self.collection) and self.collection[1] == int(ON)
            away = [get("default_control") if on else get("hover_control"), get("pressed_control")]
            self.kids = [k for k in self.kids if k.name not in away]

    def known(self):
        """What the game says of the whole form."""
        return {"#title_text": self.form["title"], "#form_text": self.form.get("content"), "#submit_text": self.form.get("submit", "Submit")}

    def fitting(self):
        """How many places a grid that fits the screen has: phones show it so."""
        n = {"container_items": 9 * self.form.get("rows", 0), "inventory_items": 27, "hotbar_items": 9, "combined_hotbar_and_inventory_items": 36}.get(self.collection[0], 0)
        return 6, -(-n // 6)

    def field(self):
        """The field of a form to fill in that this is in."""
        content, n = self.form.get("content"), self.collection[1]
        return content[n] if isinstance(content, list) and n is not None and self.collection[0] == "custom_form" and n < len(content) else {}

    def told(self, name):
        """What the game says of a field."""
        f = self.field()
        now = {"slider": lambda: f["default"], "dropdown": lambda: f["options"][f.get("default", 0)], "input": lambda: f.get("default", "")}.get(f.get("type"), str)()
        return {
            "#custom_text": f.get("text", ""), "#custom_slider_text": f"{f.get('text')}: {now}", "#dropdown_option_text": now, "#custom_input_text": now,
            "#custom_placeholder_text": f.get("placeholder", ""),
        }.get(name)

    def bind(self, b):
        kind, name = b.get("binding_type", "global"), b.get("binding_name")
        to = b.get("binding_name_override", name)
        if isinstance(name, bool):  # A sum of things nobody told: no slot is pointed at.
            self.bag[to] = name
            return
        if kind == "collection_details":
            if self.collection[1] is None:
                problem(f"{self.name} is in no collection")
            return
        if kind == "view":
            source = b["source_property_name"]
            if b.get("source_control_name"):
                if b["target_property_name"] == "#visible":  # No button of ours has a picture of its own.
                    self.bag["#visible"] = False
                return
            self.bag[b["target_property_name"]] = Sum(source, {k: self.s.value(v, self.v) for k, v in self.v.items() if k in source}, self.bag).all()
        elif kind == "collection":
            collection, index = self.collection
            if collection != "form_buttons":
                told = self.told(name) if collection == "custom_form" else None
                self.bag[to] = to == "#enabled" if told is None else told
                return
            if b.get("binding_collection_name") != collection or index is None:
                return problem(f"{self.name} reads {name} of {b.get('binding_collection_name')}, but is in {collection} at {index}")
            buttons = self.form["buttons"]
            self.bag[to] = {"#form_button_text": buttons[index]["text"] if index < len(buttons) else ""}.get(name, "")
            if to == "#visible" and not self.bag[to]:
                self.bag[to] = False
        else:
            if name in self.known():
                self.bag[to] = self.known()[name]

    # ----- sizes -----

    def length(self, v, axis, room):
        """`v`: 12, "100% - 4px", "100%c"."""
        if isinstance(v, (int, float)):
            return v
        if v == "default":
            return words(self.text(), self.get("font_scale_factor") or 1, room, None, self.name)[1][axis] if self.type == "label" else room
        total = 0
        for sign, n, unit in re.findall(r"([+-]?)\s*(\d+\.?\d*)\s*(%cm|%c|%|px|)", v):
            n = float(n) * (-1 if sign == "-" else 1)
            if unit.startswith("%c"):
                sizes = [k.size[axis] for k in self.kids if k.visible]
                across = self.type == "stack_panel" and axis != (0 if self.get("orientation") == "horizontal" else 1)
                n *= (max(sizes, default=0) if across or unit == "%cm" else sum(sizes)) / 100
            elif unit == "%":
                n *= room / 100
            total += n
        return total

    def layout(self, room, fill=(None, None)):
        size = self.get("size") or (["default", "default"] if self.type == "label" else ["100%", "100%"])
        self.size = [0, 0]
        ready = [None, None]
        for a in (0, 1):
            if size[a] == "default" and self.type == "label":
                pass
            elif size[a] == "fill":
                ready[a] = fill[a] if fill[a] is not None else room[a]
            elif size[a] == "default":
                ready[a] = room[a]
            elif not (isinstance(size[a], str) and "%c" in size[a]):
                ready[a] = self.length(size[a], a, room[a])
        inner = [r if r is not None else room[a] for a, r in enumerate(ready)]
        if self.type == "label":  # As wide as its words, if nothing else is said.
            wide = ready[0] if ready[0] is not None else room[0]
            made = words(self.text(), self.get("font_scale_factor") or 1, wide, None, self.name)[1]
            self.size = [r if r is not None else made[a] for a, r in enumerate(ready)]
            return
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
        if self.get("min_size"):
            self.size = [max(v, self.length(m, a, room[a])) for a, (v, m) in enumerate(zip(self.size, self.get("min_size")))]

    # ----- drawing -----

    def text(self):
        text = self.get("text") or ""
        return str(self.bag.get(text) or self.known().get(text) or "" if text.startswith("#") else {"container.inventory": "Inventory", "chestScreen.header.player": "Inventory"}.get(text, text))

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
            colour = [c for c in self.get("color") or [] if isinstance(c, (int, float))][:3]
            colour = "".join(f"{round(c * 255):02x}" for c in colour) if len(colour) == 3 else "ffffff"
            out.append((layer, len(out), words(self.text(), self.get("font_scale_factor") or 1, w, h, self.name, colour)[0], x, y, clip))
        if self.type == "scroll_view":
            clip = (x, y, x + w, y + h)
        spots = {"top_left": (0, 0), "top_middle": (0.5, 0), "top_right": (1, 0), "left_middle": (0, 0.5), "center": (0.5, 0.5), "right_middle": (1, 0.5),
                 "bottom_left": (0, 1), "bottom_middle": (0.5, 1), "bottom_right": (1, 1)}
        down = 0
        for n, k in enumerate(self.kids):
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
            if self.type == "grid":
                at = [n % self.across * k.size[0], n // self.across * k.size[1]]
            if self.type in ("panel", "button") and self.name.startswith(("flint", "place")) and self.name != "flint_forms" and "scroll" not in self.space + self.name:
                if at[0] < -1 or at[0] + k.size[0] > w + 1:
                    if w > 0 and k.type != "panel" and k.type != "scroll_view" and k.name not in ("over", "close"):
                        problem(f"{k.name} sticks out of {self.name} ({at[0]:.0f}+{k.size[0]:.0f} of {w:.0f})")
            k.draw(out, x + at[0], y + at[1], layer, clip)

    def step(self, sheet, steps):
        """One picture of an animation, as Aseprite's list beside the sheet has them."""
        animation = self.s.elements[self.p["uv"][1:]][1]
        if animation.get("anim_type") != "aseprite_flip_book":
            problem(f"{self.name}: {animation} is no list of pictures")
        frames = load(steps)["frames"]
        for f in (f["frame"] for f in frames):
            if [f["w"], f["h"]] != self.get("uv_size") or f["x"] + f["w"] > sheet.width or f["y"] + f["h"] > sheet.height:
                problem(f"{steps}: a picture is not in the sheet, or not as large as uv_size")
        f = frames[STEP % len(frames)]["frame"]
        return sheet.crop((f["x"], f["y"], f["x"] + f["w"], f["y"] + f["h"]))

    def picture(self, path, w, h):
        if not path or not isinstance(path, str):
            return None
        file = os.path.join(self.s.pack, path + ".png")
        if not os.path.exists(file) and not path.startswith("textures/flint_panels"):
            file = os.path.join(self.s.vanilla, path + ".png")
        if not os.path.exists(file):
            if path.startswith("textures/flint_panels"):
                problem(f"there is no picture {path}")
            return None
        p = Image.open(file).convert("RGBA")
        if str(self.p.get("uv", "")).startswith("@"):
            p = self.step(p, file[:-4] + ".json")
        w, h = max(round(w), 1), max(round(h), 1)
        about = file[:-4] + ".json"
        if os.path.exists(about):
            e = load(about).get("nineslice_size", 0) if "nineslice_size" in open(about).read() else 0
            left, top, right, below = e if isinstance(e, list) else [e] * 4
            out = Image.new("RGBA", (w, h))
            for sx0, sx1, x0, x1 in [(0, left, 0, left), (left, p.width - right, left, w - right), (p.width - right, p.width, w - right, w)]:
                for sy0, sy1, y0, y1 in [(0, top, 0, top), (top, p.height - below, top, h - below), (p.height - below, p.height, h - below, h)]:
                    if x1 > x0 and y1 > y0 and sx1 > sx0 and sy1 > sy0:
                        out.paste(p.crop((sx0, sy0, sx1, sy1)).resize((x1 - x0, y1 - y0), 0), (x0, y0))
            p = out
        return p.resize((w * SCALE, h * SCALE), 0)


COLOURS = {"0": "000000", "1": "0000aa", "2": "00aa00", "3": "00aaaa", "5": "aa00aa", "4": "aa0000", "6": "ffaa00", "7": "c6c6c6", "8": "555555", "9": "5555ff", "a": "55ff55", "b": "55ffff", "c": "ff5555", "d": "ff55ff", "e": "ffff55", "f": "ffffff"}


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


def words(text, scale, room, high, who, colour="ffffff"):
    """Text in our own letters, which are about as wide as the game's, and its size."""
    folder = os.path.join(HERE, "..", "shared", "panels", "assets", "java")
    sheet, widths = Image.open(os.path.join(folder, "big.png")).convert("RGBA"), open(os.path.join(folder, "big.bin"), "rb").read()
    text = wrap(text, max(room, 8) / scale, widths)
    out = Image.new("RGBA", (600, 10 * text.count("\n") + 20))
    x, y, widest = 0, 0, 0
    first = colour
    i = 0
    while i < len(text):
        c = text[i]
        i += 1
        if c == "§":
            colour = first if text[i] == "r" else COLOURS.get(text[i], colour)
            i += 1
        elif c == "\n":
            x, y = 0, y + 10
        else:
            n = ord(c) - 0x20
            w = widths[n] if 0 <= n < 224 else 5
            letter = sheet.crop((n % 16 * 8, n // 16 * 24, n % 16 * 8 + 8, n // 16 * 24 + 11))
            out.paste(tuple(bytes.fromhex(colour)) + (255,), (x, y), letter)
            x += (w + 1) if w else 4
            widest = max(widest, x)
    if high is not None and "flint" in who and (y + 9) * scale > high + 1:
        problem(f"the words {text!r} are {(y + 9) * scale:.0f} high and have {high:.0f} in {who}")
    return out.resize((round(out.width * SCALE * scale), round(out.height * SCALE * scale)), Image.BILINEAR if scale != 1 else 0), (widest * scale, (y + 10) * scale)


def main():
    pack, vanilla, form, picture = sys.argv[1:5]
    form = json.load(open(form))
    pocket = "pocket" in sys.argv[5:]
    s = Screen(pack, vanilla, pocket)
    if form["type"] == "chest":
        size = "small" if form["rows"] <= 3 else "large"
        s.outer["$container_title"] = form["title"]
        # The game's screen chooses the panel, by the title and the kind of screen.
        chosen = s.build(f"screen@chest.{size}_chest_screen", {}, s.outer, "chest")[2]
        top = Box(s, form, f"chest@{chosen['$screen_content']}", {}, chosen, "chest")
    else:
        factory = next(c["server_form_factory"] for c in s.elements["server_form.main_screen_content"][1]["controls"])
        top = Box(s, form, "form" + factory["control_ids"]["custom_form" if form["type"] == "custom_form" else "long_form"], {}, s.outer, "server_form")
    screen = (400, 240)
    top.layout(screen)
    out = []
    top.draw(out, (screen[0] - top.size[0]) / 2, (screen[1] - top.size[1]) / 2, 0, None)
    image = Image.new("RGBA", (screen[0] * SCALE, screen[1] * SCALE), (92, 118, 92, 255))
    for _, _, p, x, y, clip in sorted(out, key=lambda o: o[:2]):
        x, y = round(x * SCALE), round(y * SCALE)
        if clip:
            x0, y0, x1, y1 = (round(c * SCALE) for c in clip)
            p = p.crop((max(x0 - x, 0), max(y0 - y, 0), min(x1 - x, p.width), min(y1 - y, p.height))) if y1 > y and y + p.height > y0 and x1 > x and x + p.width > x0 else None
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
