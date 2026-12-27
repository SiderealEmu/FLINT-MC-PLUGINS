#!/usr/bin/env python3
"""Writes the Bedrock screens of the panels (shared/panels/assets/*.json):

    python3 tools/gen_panel_screen.py

Bedrock draws the forms of a server with `ui/server_form.json`. The file made here puts the
screens `cards`, `rows` and `text` into it, for forms whose title starts with a mark. All 32
buttons a form of Flint's can have are there, each with a place (`shared/panels/src/bedrock.rs` fills
them):

    0 to 19   the cards (five lines of four) or the rows (one under the other); not on a text
    20 to 24  the tabs on the right
    25 to 28  the buttons below
    29 to 31  words over the second, third and fourth column of cards

A button's text starts with letters that are not for reading, always as many:

    24  its picture, textures/flint_panels/icon/<24 letters>.png
     4  its bar, textures/flint_panels/bar_<b05_>.png, or "none"
     8  its box, textures/flint_panels/box_<grey____>.png

A fifth, `scene`, shows a looping animation (textures/flint_panels/scene/<button 0>.png, with its
steps in the .json of the same name) over a text. The game's own tips are animated in this way
(`ui/game_tip_screen.json`), so what the game does with them it does with ours.

A fourth screen, `items`, is `cards` with pictures from anywhere in the packs, the game's own too.
Its first letters are PATH instead of 24: a path under textures/, a Z if the picture is a strip of
several of which the first counts, and capitals that fill it up: A, BB, CCCC and so on, each at
most once, so that taking each of them out leaves the path.

Only patterns the game's own files use are used here, because nothing but the game can try them:
a stack with a `collection_name` and children with a `collection_index`, pictures and words that
come from a `view` binding. `'%.24s' * #text` are the first 24 bytes of a text, and `-` takes a
text out of another.

All other forms (a list of buttons, fields to fill in) keep the game's own layout, and get our
colours: the game's files leave those to `$` variables, so nothing of them is written anew.

`ui/chest_screen.json` and `ui/pocket_containers.json` (with `ui/ui_common.json`) have a panel of
ours for a chest screen whose title starts with BOX_MARK (`panels::title`), on big and on small
screens. The game's two chest screens get conditions added that choose it. The real game does
not see `$container_title` in a condition, only a copy of it that the screen itself makes, and
that is how every pack that is known to work does it. Every other chest stays the game's.
"""

import json
import os

ICON, PATH = 24, 64
# How long the parts after the picture are: the bar and the box.
BAR, BOX = 4, 8
FILL = [chr(ord("A") + n) * 2**n for n in range(7)]
W, H = 320, 206
CELL = [71, 26]
SIDE = 4 * CELL[0]

# What the title of a chest screen of ours starts with: codes that show nothing.
BOX_MARK = "\u00a7r\u00a7f\u00a7r"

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


def button(size, icon, label, bar=None, head=ICON):
    """A button of the collection: its box, its picture, its words, its bar, and what shows that
    the pointer is on it. `head`: how many letters say its picture."""
    past_bar, past_box = head + BAR, head + BAR + BOX
    place = {"type": "image", "layer": 3, "size": [16, 16], **at(*icon)}
    if head == ICON:
        pictures = [{"icon": {**place, "bindings": [
            TEXT, view(first(head), "#icon"), view("('textures/flint_panels/icon/' + #icon)", "#texture"),
        ]}}]
    else:
        path = "#head"
        for fill in [*FILL, "Z"]:
            path = f"({path} - '{fill}')"
        found = [TEXT, view(first(head), "#head"), view(path, "#path"), view("('textures/' + #path)", "#texture")]
        pictures = [
            {"icon": {**place, "bindings": [*found, view("((#head - 'Z') = #head)", "#visible")]}},
            {"strip": {**place, "uv": [0, 0], "uv_size": [16, 16], "bindings": [*found, view("(not ((#head - 'Z') = #head))", "#visible")]}},
        ]
    controls = [
        {"face": {"type": "image", "layer": 1, "size": ["100%", "100%"], "bindings": [
            TEXT, view(f"({first(past_box)} - {first(past_bar)})", "#box"), view("('textures/flint_panels/box_' + #box)", "#texture"),
        ]}},
        *pictures,
        {"default": {"type": "panel", "size": ["100%", "100%"]}},
        {"hover": picture("white", layer=2, size=["100%", "100%"], alpha=0.25)},
        {"pressed": picture("white", layer=2, size=["100%", "100%"], alpha=0.1)},
    ]
    if label:
        x, y, w, h, scale = label
        controls.insert(1 + len(pictures), {"label": {
            "type": "label", "layer": 4, "size": [w, h], **at(x, y), "text": "#words", "color": [1.0, 1.0, 1.0], "shadow": True,
            "font_scale_factor": scale, "bindings": [TEXT, view(first(past_box), "#front"), view("(#form_button_text - #front)", "#words")],
        }})
    if bar:
        controls.insert(2 + len(pictures), {"bar": {"type": "image", "layer": 3, "size": [40, 3], **at(*bar), "bindings": [
            TEXT, view(f"({first(past_bar)} - {first(head)})", "#bar"), view("('textures/flint_panels/bar_' + #bar)", "#texture"),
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


def cards(card):
    lines = [{f"line_{y}": stack("horizontal", [SIDE, CELL[1]], [cell(card, 4 * y + x, CELL) for x in range(4)])} for y in range(5)]
    return {
        "type": "panel", "size": [SIDE, 5 * CELL[1]],
        "controls": [
            {"over": {"type": "stack_panel", "orientation": "horizontal", "size": [SIDE - CELL[0], 10], "layer": 2, "collection_name": "form_buttons",
                      **at(CELL[0] + 1, -12), "controls": [words(29), words(30), words(31)]}},
            {"lines": {"type": "stack_panel", "orientation": "vertical", "size": [SIDE, 5 * CELL[1]], **at(0, 0), "controls": lines}},
        ],
    }


def panel(foot, tab):
    return {
        "type": "panel", "size": [W, H], "layer": 5, "$about|default": True, "bindings": shown_by("$mark"),
        "controls": [
            {"frame": picture("frame", size=["100%", "100%"], layer=1)},
            {"title": {
                "type": "label", "layer": 4, "size": [W - 40, 10], **at(9, 8), "text": "#words", "color": [1.0, 1.0, 1.0],
                "bindings": [{"binding_name": "#title_text"}, view("(#title_text - $mark)", "#words")],
            }},
            {"about": {
                "type": "label", "ignored": "(not $about)", "layer": 4, "size": [SIDE, 10], **at(9, 24), "text": "#form_text", "color": [1.0, 1.0, 1.0],
                "bindings": [{"binding_name": "#form_text"}],
            }},
            {"middle@$middle": {"layer": 2, **at(8, 36)}},
            {"below": stack("horizontal", [SIDE, CELL[1]], [cell(foot, 25 + i, CELL) for i in range(4)], layer=2, **at(8, 172))},
            {"tabs": stack("vertical", [24, 5 * CELL[1]], [cell(tab, 20 + i, [24, CELL[1]]) for i in range(5)], layer=2, **at(288, 36))},
            {"close@server_form.flint_close": {"layer": 2, **at(288, 172)}},
        ],
    }


def screen():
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
                    view("(((#title_text - 'flint:cards:') = #title_text) and ((#title_text - 'flint:rows:') = #title_text) and ((#title_text - 'flint:text:') = #title_text) and ((#title_text - 'flint:items:') = #title_text) and ((#title_text - 'flint:scene:') = #title_text))", "#visible"),
                ]}},
                {"cards@server_form.flint_panel": {"$mark": "flint:cards:", "$middle": "server_form.flint_cards"}},
                {"rows@server_form.flint_panel": {"$mark": "flint:rows:", "$middle": "server_form.flint_rows"}},
                {"text@server_form.flint_panel": {"$mark": "flint:text:", "$middle": "server_form.flint_text", "$about": False}},
                {"scene@server_form.flint_panel": {"$mark": "flint:scene:", "$middle": "server_form.flint_scene", "$about": False}},
                {"items@server_form.flint_item_panel": {"$mark": "flint:items:", "$middle": "server_form.flint_items"}},
            ],
        },
        "flint_panel": panel("flint_foot", "flint_tab"),
        "flint_item_panel": panel("flint_item_foot", "flint_item_tab"),
        "flint_cards": cards("flint_card"),
        "flint_items": cards("flint_item"),
        "flint_rows": {
            "type": "panel", "size": [SIDE, 5 * CELL[1]],
            "controls": [{"scrolling@common.scrolling_panel": {
                "size": ["100%", "100%"], **at(0, 0), "$show_background": False, "$scrolling_content": "server_form.flint_row_list",
                "$scroll_size": [5, "100% - 4px"], "$scrolling_pane_size": ["100% - 4px", "100% - 2px"], "$scrolling_pane_offset": [0, 0],
                "$scroll_bar_right_padding_size": [0, 0],
            }}],
        },
        "flint_text": {
            "type": "panel", "size": [SIDE, 5 * CELL[1]],
            "controls": [
                {"sheet": picture("sunk", layer=1, size=["100% - 4px", "100% + 12px"], **at(0, -12))},
                {"scrolling@common.scrolling_panel": {
                    "layer": 2, "size": ["100% - 6px", "100% + 8px"], **at(1, -10), "$show_background": False, "$scrolling_content": "server_form.flint_words",
                    "$scroll_size": [5, "100% - 4px"], "$scrolling_pane_size": ["100% - 4px", "100% - 2px"], "$scrolling_pane_offset": [0, 0],
                    "$scroll_bar_right_padding_size": [0, 0],
                }},
            ],
        },
        "flint_scene_steps": {"anim_type": "aseprite_flip_book", "initial_uv": [0, 0]},
        "flint_scene": {
            "type": "panel", "size": [SIDE, 5 * CELL[1]],
            "controls": [
                {"stage": stack("vertical", [220, 112], [{"place": {
                    "type": "panel", "size": [220, 112], "collection_index": 0,
                    "controls": [
                        {"edge": picture("sunk", layer=1, size=["100%", "100%"])},
                        {"moving": {
                            "type": "image", "layer": 2, "size": [216, 108], **at(2, 2), "texture": "#texture", "uv": "@server_form.flint_scene_steps", "uv_size": [288, 144],
                            "disable_anim_fast_forward": True,
                            "bindings": [TEXT, view("('textures/flint_panels/scene/' + #form_button_text)", "#texture")],
                        }},
                    ],
                }}], **at(32, -16))},
                {"words": {
                    "type": "label", "layer": 2, "size": [SIDE, 34], **at(2, 100), "text": "#form_text", "color": [1.0, 1.0, 1.0],
                    "bindings": [{"binding_name": "#form_text"}],
                }},
            ],
        },
        "flint_words": {
            "type": "panel", "size": ["100%", "100%c + 8px"], **at(0, 0),
            "controls": [{"words": {
                "type": "label", "size": ["100% - 14px", "default"], **at(5, 4), "text": "#form_text", "color": [1.0, 1.0, 1.0],
                "bindings": [{"binding_name": "#form_text"}],
            }}],
        },
        "flint_row_list": stack("vertical", ["100%", "100%c"], rows, **at(0, 0)),
        "flint_card@common.button": button([CELL[0] - 1, CELL[1] - 1], (4, 4), (23, 4, 47, 14, 0.65), bar=(24, 18)),
        "flint_row@common.button": button([SIDE - 14, 36], (5, 10), (26, 5, SIDE - 46, 27, 0.8)),
        "flint_foot@common.button": button([CELL[0] - 1, CELL[1] - 1], (4, 4), (23, 6, 47, 14, 0.65)),
        "flint_tab@common.button": button([24, CELL[1] - 1], (4, 4), None),
        "flint_item@common.button": button([CELL[0] - 1, CELL[1] - 1], (3, 4), (21, 3, 49, 20, 0.6), head=PATH),
        "flint_item_foot@common.button": button([CELL[0] - 1, CELL[1] - 1], (4, 4), (23, 6, 47, 14, 0.65), head=PATH),
        "flint_item_tab@common.button": button([24, CELL[1] - 1], (4, 4), None, head=PATH),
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
        **plain_forms(),
    }


def ours(name):
    return "textures/flint_panels/" + name


# (The game's own light cross.)
CLOSE = "textures/ui/close_button_default_light"
LIGHT, WHITE, GOLD = [0.86, 0.87, 0.92], [1.0, 1.0, 1.0], [0.96, 0.79, 0.35]

# What the game's buttons and the heads of its dropdowns ask for.
BUTTONS = {
    "$default_button_texture": ours("box_grey____"), "$hover_button_texture": ours("box_gold____"), "$pressed_button_texture": ours("box_gold____"),
    "$light_button_default_text_color": WHITE,
}
DROPDOWN = {
    "$default_texture": ours("box_grey____"), "$hover_texture": ours("box_gold____"), "$pressed_texture": ours("box_gold____"),
    "$pressed_no_hover_texture": ours("box_gold____"), "$default_chevron": "textures/ui/chevron_white_down",
    "$light_toggle_default_text_color": WHITE, "$light_toggle_checked_default_text_color": WHITE,
    "$dropdown_background_control": "server_form.flint_sunk",
}


def plain_forms():
    """The game's own two forms in our colours. A form's parts are made one by one while it is
    shown, so each of them says itself what it wants."""
    look = {"$custom_background": "server_form.flint_dialog", "$title_text_color": GOLD, "$close_button_default_texture": CLOSE}
    image = lambda name, **more: {"type": "image", "texture": ours(name), **more}
    switch = lambda name: {"type": "image", "texture": ours(name), "size": [30, 16], "anchor_from": "top_left", "anchor_to": "top_left"}
    return {
        "long_form": look,
        "custom_form": look,
        # The game's picture behind a form is hollow, and ours is not: the fields go before it.
        "custom_form_panel": {"layer": 2},
        "dynamic_button": BUTTONS,
        "custom_form_scrolling_content": BUTTONS,
        "custom_toggle": {"$control_name": "server_form.flint_toggle"},
        "custom_slider": {
            "$slider_box_layout": "server_form.flint_knob", "$slider_box_hover_layout": "server_form.flint_knob_on", "$slider_box_indent_layout": "server_form.flint_knob_on",
        },
        "custom_dropdown": DROPDOWN,
        "custom_input": {"$control_name": "server_form.flint_line"},
        "flint_dialog": image("dialog"),
        "flint_sunk": image("sunk", layer=1),
        "flint_knob": image("box_grey____", layer=2),
        "flint_knob_on": image("box_gold____", layer=2),
        "flint_on": switch("switch_on"),
        "flint_off": switch("switch_off"),
        "flint_on_hover": switch("switch_on_hover"),
        "flint_off_hover": switch("switch_off_hover"),
        "flint_toggle@settings_common.option_toggle_control": {
            "$unchecked_control": "server_form.flint_off", "$checked_control": "server_form.flint_on",
            "$unchecked_hover_control": "server_form.flint_off_hover", "$checked_hover_control": "server_form.flint_on_hover",
        },
        "flint_line_back": image("sunk", alpha="$alpha", **{"$alpha|default": 1.0}),
        "flint_line_back_on": image("sunk_on", alpha="$alpha", **{"$alpha|default": 1.0}),
        "flint_line@settings_common.option_text_edit_control": {
            "$text_background_default": "server_form.flint_line_back", "$text_background_hover": "server_form.flint_line_back_on",
        },
    }


SIZES = {"small": 27, "large": 54}


def chests():
    cell = lambda name, shown: {
        **(picture("cell") if name == "cell" else {}), "layer": 1,
        "bindings": [{"binding_name": shown, "binding_name_override": "#visible", "binding_type": "collection", "binding_collection_name": "$item_collection_name"}],
    }
    ours_if = f"(not (($flint_title - '{BOX_MARK}') = $flint_title))"
    made = {
        "namespace": "chest",
        "flint_box": picture("box", layer=1),
        "flint_cell": {
            "type": "panel",
            "controls": [
                {"cell": cell("cell", "(not #is_selected_slot)")},
                {"cell_selected@common.cell_image_selected": {"visible": False, **cell("", "#is_selected_slot")}},
            ],
        },
    }
    for size in SIZES:
        made[f"flint_{size}_panel@chest.{size}_chest_panel"] = {
            "$dialog_background": "chest.flint_box", "$background_images": "chest.flint_cell", "$title_text_color": LIGHT, "$close_button_default_texture": CLOSE,
        }
        made[f"{size}_chest_screen"] = {
            "$flint_title|default": "$container_title",
            "modifications": [{
                "array_name": "variables",
                "operation": "insert_back",
                "value": [
                    {"requires": f"($desktop_screen and {ours_if})", "$screen_content": f"chest.flint_{size}_panel"},
                    {"requires": f"($pocket_screen and {ours_if})", "$screen_content": f"pocket_containers.flint_{size}_panel"},
                ],
            }],
        }
    return made


def pocket_chests():
    """The game's panel for phones has its pictures written into it, so ours is a panel of its own."""
    header = lambda **more: {
        "type": "panel", "size": ["50%", "27px"], "anchor_from": "top_left", "anchor_to": "top_left",
        "controls": [
            {"header_background": picture("header")},
            {"title_label@pocket_containers.generic_label": {"color": LIGHT, "text": "$header_label", "localize": "$localize_title", "enable_profanity_filter": True}},
        ],
        **more,
    }
    made = {
        "namespace": "pocket_containers",
        "flint_back": picture("box", size=["100%", "100%"], layer=2),
        "flint_header": header(layer=1),
        "flint_header_area": {
            "type": "panel",
            "controls": [
                {"x@common.legacy_pocket_close_button": {"layer": 3, "$flint_cross": CLOSE}},
                {"inventory_header@pocket_containers.flint_header": {"$header_label": "chestScreen.header.player", "$localize_title": True}},
                {"container_header@pocket_containers.flint_header": {"layer": 2, "anchor_from": "top_middle", "$header_label": "$container_title"}},
            ],
        },
        "flint_panel": {
            "type": "panel",
            "$background_images": "chest.flint_cell",
            "controls": [
                {"container_gamepad_helpers@common.container_gamepad_helpers": {"layer": 3}},
                {"header@pocket_containers.flint_header_area": {"layer": 2}},
                {"bg@pocket_containers.flint_back": {"layer": 0}},
                {"inventory@pocket_containers.half_screen": {"$container_size": 36, "$pane_collection": "combined_hotbar_and_inventory_items"}},
                {"container@pocket_containers.half_screen": {"anchor_from": "top_middle", "$pane_collection": "container_items"}},
                {"selected_item_details_factory@common.selected_item_details_factory": {}},
                {"item_lock_notification_factory@common.item_lock_notification_factory": {"$offset": [0, "85%"]}},
                {"gamepad_cursor@common.gamepad_cursor_button": {}},
                {"inventory_selected_icon_button@common.inventory_selected_icon_button": {}},
                {"hold_icon@common.inventory_take_progress_icon_button": {}},
                {"flying_item_renderer@common.flying_item_renderer": {"layer": 12}},
            ],
        },
    }
    for size, slots in SIZES.items():
        made[f"flint_{size}_panel@pocket_containers.flint_panel"] = {"$container_size": slots}
    return made


def common():
    """The cross on a phone's chest screen, which is too dark for ours."""
    return {
        "namespace": "common",
        "legacy_pocket_close_button_default": {"$flint_cross|default": "textures/ui/legacy_pocket_close_button_default", "texture": "$flint_cross"},
    }


if __name__ == "__main__":
    for name, made in [("ui_common", common()), ("server_form", screen()), ("chest_screen", chests()), ("pocket_containers", pocket_chests())]:
        with open(os.path.join(os.path.dirname(__file__), "..", "shared", "panels", "assets", name + ".json"), "w") as f:
            json.dump(made, f, indent=1)
            f.write("\n")
