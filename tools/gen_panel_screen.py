#!/usr/bin/env python3
"""Writes the Bedrock screen of the panels (panels/assets/server_form.json):

    python3 tools/gen_panel_screen.py

Bedrock draws the forms of a server with `ui/server_form.json`. The file made here leaves the
game's own form as it is and puts two screens next to it, `cards` and `rows`, for forms whose
title starts with a mark. All 32 buttons a form of Flint's can have are there, each with a place
(`panels/src/bedrock.rs` fills them):

    0 to 19   the cards (five lines of four) or the rows (one under the other)
    20 to 24  the tabs on the right
    25 to 28  the buttons below
    29 to 31  words over the second, third and fourth column of cards

A button's text starts with letters that are not for reading, always as many:

    24  its picture, textures/flint_panels/icon/<24 letters>.png
     4  its bar, textures/flint_panels/bar_<b05_>.png, or "none"
     8  its box, textures/flint_panels/box_<grey____>.png

Only patterns the game's own files use are used here, because nothing but the game can try them:
a stack with a `collection_name` and children with a `collection_index`, pictures and words that
come from a `view` binding. `'%.24s' * #text` are the first 24 bytes of a text, and `-` takes a
text out of another.
"""

import json
import os

ICON, BAR, BOX = 24, 28, 36
W, H = 320, 206
CELL = [71, 26]
SIDE = 4 * CELL[0]

TEXT = {"binding_name": "#form_button_text", "binding_type": "collection", "binding_collection_name": "form_buttons"}


def view(source, target):
    return {"binding_type": "view", "source_property_name": source, "target_property_name": target}


def first(n):
    return f"('%.{n}s' * #form_button_text)"


def at(x, y, **more):
    return {"anchor_from": "top_left", "anchor_to": "top_left", "offset": [x, y], **more}


def picture(name, **more):
    return {"type": "image", "texture": "textures/flint_panels/" + name, **more}


def shown_by(mark, name="#title_text"):
    return [{"binding_name": name}, view(f"(not (({name} - {mark}) = {name}))", "#visible")]


def button(size, icon, label, bar=None):
    """A button of the collection: its box, its picture, its words, its bar, and what shows that
    the pointer is on it."""
    controls = [
        {"face": {"type": "image", "layer": 1, "size": ["100%", "100%"], "bindings": [
            TEXT, view(f"({first(BOX)} - {first(BAR)})", "#box"), view("('textures/flint_panels/box_' + #box)", "#texture"),
        ]}},
        {"icon": {"type": "image", "layer": 3, "size": [16, 16], **at(*icon), "bindings": [
            TEXT, view(first(ICON), "#icon"), view("('textures/flint_panels/icon/' + #icon)", "#texture"),
        ]}},
        {"default": {"type": "panel", "size": ["100%", "100%"]}},
        {"hover": picture("white", layer=2, size=["100%", "100%"], alpha=0.25)},
        {"pressed": picture("white", layer=2, size=["100%", "100%"], alpha=0.1)},
    ]
    if label:
        x, y, w, h, scale = label
        controls.insert(2, {"label": {
            "type": "label", "layer": 4, "size": [w, h], **at(x, y), "text": "#words", "color": [1.0, 1.0, 1.0], "shadow": True,
            "font_scale_factor": scale, "bindings": [TEXT, view(first(BOX), "#head"), view("(#form_button_text - #head)", "#words")],
        }})
    if bar:
        controls.insert(3, {"bar": {"type": "image", "layer": 3, "size": [40, 3], **at(*bar), "bindings": [
            TEXT, view(f"({first(BAR)} - {first(ICON)})", "#bar"), view("('textures/flint_panels/bar_' + #bar)", "#texture"),
            view("(not (#bar = 'none'))", "#visible"),
        ]}})
    return {
        "$pressed_button_name": "button.form_button_click", "size": size,
        "bindings": [
            {"binding_type": "collection_details", "binding_collection_name": "form_buttons"},
            TEXT, view("(not (#form_button_text = ''))", "#visible"),
        ],
        "controls": controls,
    }


def stack(way, size, children, **more):
    return {"type": "stack_panel", "orientation": way, "size": size, "collection_name": "form_buttons", "controls": children, **more}


def cell(name, index, size):
    """A place in a stack, which stays when nothing is in it."""
    return {f"place_{index}": {"type": "panel", "size": size, "collection_index": index, "controls": [{f"button@server_form.{name}": at(0, 0)}]}}


def words(index):
    return {f"words_{index}": {
        "type": "label", "size": [CELL[0], 10], "collection_index": index, "text": "#form_button_text", "color": [1.0, 1.0, 1.0], "bindings": [TEXT],
    }}


def screen():
    lines = [{f"line_{y}": stack("horizontal", [SIDE, CELL[1]], [cell("flint_card", 4 * y + x, CELL) for x in range(4)])} for y in range(5)]
    rows = [{f"row_{i}@server_form.flint_row": {"collection_index": i}} for i in range(20)]
    return {
        "namespace": "server_form",
        "main_screen_content/server_form_factory": {
            "control_ids": {"long_form": "@server_form.flint_forms", "custom_form": "@server_form.custom_form"},
        },
        "flint_forms": {
            "type": "panel", "size": [W, H], "layer": 2,
            "controls": [
                {"plain@server_form.long_form": {"bindings": [
                    {"binding_name": "#title_text"},
                    view("(((#title_text - 'flint:cards:') = #title_text) and ((#title_text - 'flint:rows:') = #title_text))", "#visible"),
                ]}},
                {"cards@server_form.flint_panel": {"$mark": "flint:cards:", "$middle": "server_form.flint_cards"}},
                {"rows@server_form.flint_panel": {"$mark": "flint:rows:", "$middle": "server_form.flint_rows"}},
            ],
        },
        "flint_panel": {
            "type": "panel", "size": [W, H], "layer": 5, "bindings": shown_by("$mark"),
            "controls": [
                {"frame": picture("frame", size=["100%", "100%"], layer=1)},
                {"title": {
                    "type": "label", "layer": 4, "size": [W - 40, 10], **at(9, 8), "text": "#words", "color": [1.0, 1.0, 1.0],
                    "bindings": [{"binding_name": "#title_text"}, view("(#title_text - $mark)", "#words")],
                }},
                {"about": {
                    "type": "label", "layer": 4, "size": [SIDE, 10], **at(9, 24), "text": "#form_text", "color": [1.0, 1.0, 1.0],
                    "bindings": [{"binding_name": "#form_text"}],
                }},
                {"middle@$middle": {"layer": 2, **at(8, 36)}},
                {"below": stack("horizontal", [SIDE, CELL[1]], [cell("flint_foot", 25 + i, CELL) for i in range(4)], layer=2, **at(8, 172))},
                {"tabs": stack("vertical", [24, 5 * CELL[1]], [cell("flint_tab", 20 + i, [24, CELL[1]]) for i in range(5)], layer=2, **at(288, 36))},
                {"close@server_form.flint_close": {"layer": 2, **at(288, 172)}},
            ],
        },
        "flint_cards": {
            "type": "panel", "size": [SIDE, 5 * CELL[1]],
            "controls": [
                {"over": {"type": "stack_panel", "orientation": "horizontal", "size": [SIDE - CELL[0], 10], "layer": 2, "collection_name": "form_buttons",
                          **at(CELL[0] + 1, -12), "controls": [words(29), words(30), words(31)]}},
                {"lines": {"type": "stack_panel", "orientation": "vertical", "size": [SIDE, 5 * CELL[1]], **at(0, 0), "controls": lines}},
            ],
        },
        "flint_rows": {
            "type": "panel", "size": [SIDE, 5 * CELL[1]],
            "controls": [{"scrolling@common.scrolling_panel": {
                "size": ["100%", "100%"], **at(0, 0), "$show_background": False, "$scrolling_content": "server_form.flint_row_list",
                "$scroll_size": [5, "100% - 4px"], "$scrolling_pane_size": ["100% - 4px", "100% - 2px"], "$scrolling_pane_offset": [0, 0],
                "$scroll_bar_right_padding_size": [0, 0],
            }}],
        },
        "flint_row_list": stack("vertical", ["100%", "100%c"], rows, **at(0, 0)),
        "flint_card@common.button": button([CELL[0] - 1, CELL[1] - 1], (4, 4), (23, 4, 47, 14, 0.65), bar=(24, 18)),
        "flint_row@common.button": button([SIDE - 14, 36], (5, 10), (26, 5, SIDE - 46, 27, 0.8)),
        "flint_foot@common.button": button([CELL[0] - 1, CELL[1] - 1], (4, 4), (23, 6, 47, 14, 0.65)),
        "flint_tab@common.button": button([24, CELL[1] - 1], (4, 4), None),
        "flint_close@common.button": {
            "$pressed_button_name": "button.menu_exit", "size": [24, CELL[1] - 1],
            "controls": [
                {"face": picture("box_dark____", layer=1, size=["100%", "100%"])},
                {"icon": picture("close", layer=3, size=[16, 16])},
                {"default": {"type": "panel", "size": ["100%", "100%"]}},
                {"hover": picture("white", layer=2, size=["100%", "100%"], alpha=0.25)},
                {"pressed": picture("white", layer=2, size=["100%", "100%"], alpha=0.1)},
            ],
        },
    }


if __name__ == "__main__":
    out = os.path.join(os.path.dirname(__file__), "..", "panels", "assets", "server_form.json")
    with open(out, "w") as f:
        json.dump(screen(), f, indent=1)
        f.write("\n")
