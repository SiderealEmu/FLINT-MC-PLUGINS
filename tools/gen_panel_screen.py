#!/usr/bin/env python3
"""Writes the Bedrock screens of the panels (shared/panels/assets/*.json):

    python3 tools/gen_panel_screen.py

Bedrock draws the forms of a server with `ui/server_form.json`. The file made here puts our screens
into it, for forms whose title starts with a mark. Where everything is on them is in
`tools/panel_layout.py`, the same as on Java: a screen has a button for each of its places, in that
order (`shared/panels/src/bedrock.rs` fills them), and one without words is not shown.

A title starts with 21 letters that are not for reading: `flint:`, six for the kind of screen, `:`
and eight for the look, a folder in textures/flint_panels/ with the picture behind the screen.

So does the text of a button that has a box or a picture:

    64  its picture: a path under textures/, a Z if the picture is a strip of several of which the
        first counts, and capitals that fill it up: A, BB, CCCC and so on, each at most once, so
        that taking each of them out leaves the path
     4  its bar, textures/flint_panels/bar_<b05_>.png, or "none"
    17  its box, textures/flint_panels/<look/tone>.png

Some have more: a button for each of the 24 places of a stone on the dial, with the picture there,
and one on the blackboard with the name of the looping animation (textures/flint_panels/scene/, with its
steps in the .json of the same name). The game's own tips are animated in this way
(`ui/game_tip_screen.json`), so what the game does with them it does with ours.

Only patterns the game's own files use are used here, because nothing but the game can try them:
a stack with a `collection_name` and children with a `collection_index`, pictures and words that
come from a `view` binding. `'%.64s' * #text` are the first 64 bytes of a text, and `-` takes a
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
import math
import os

from panel_layout import DIAL, FILM, KINDS, RINGS, TEXT, H, W

PATH, BAR, BOX = 64, 4, 17
MARK, KIND = 21, 13
FILL = [chr(ord("A") + n) * 2**n for n in range(7)]

# What the title of a chest screen of ours starts with: codes that show nothing.
BOX_MARK = "\u00a7r\u00a7f\u00a7r"

TEXT_OF = {"binding_name": "#form_button_text", "binding_type": "collection", "binding_collection_name": "form_buttons"}
WHITE_INK = [1.0, 1.0, 1.0]


def view(source, target):
    return {"binding_type": "view", "source_property_name": source, "target_property_name": target}


def first(n, of="#form_button_text"):
    return f"('%.{n}s' * {of})"


def at(x, y, **more):
    return {"anchor_from": "top_left", "anchor_to": "top_left", "offset": [x, y], **more}


def picture(name, **more):
    return {"type": "image", "texture": "textures/flint_panels/" + name, **more}


# Of the title: what kind of screen it is, the folder of its look, and the words.
TITLE = [{"binding_name": "#title_text"}, view(first(MARK, "#title_text"), "#head"), view(first(KIND, "#title_text"), "#kind")]


def label(place, scale, middle=False, right=False, half=False):
    """Words that a button's text has after what is not for reading. `half`: one line or two, in
    the middle between its top and its bottom."""
    x, y, w, h = place
    where = {"size": [w, "default"], "anchor_from": "left_middle", "anchor_to": "left_middle", "offset": [x, y]} if half else {"size": [w, h], **at(x, y)}
    return {
        "type": "label", "layer": 4, **where, "text": "#words", "color": WHITE_INK, "font_scale_factor": scale,
        **({"text_alignment": "center"} if middle else {"text_alignment": "right"} if right else {}),
        "bindings": [TEXT_OF, view(first(PATH + BAR + BOX), "#front"), view("(#form_button_text - #front)", "#words")],
    }


def pointed_at(inside=False):
    """What shows that the pointer is on a button, or a controller's choice: a bright frame between two
    dark lines, seen on any look and across a room, that goes a little over the button's edges.
    `inside`: not over them, for a list, which cuts off what is beside it."""
    size = ["100%", "100%"] if inside else ["100% + 4px", "100% + 4px"]
    return [
        {"default": {"type": "panel", "size": ["100%", "100%"]}},
        {"hover": picture("pointed", layer=5, size=size)},
        {"pressed": picture("pointed", layer=5, size=size, alpha=0.6)},
    ]


def button(size, controls, pressable=True, inside=False):
    """A button of the collection, with what shows that the pointer is on it."""
    # (A controller begins on one of these and not on the cross, which has 0.)
    first_choice = {"$button_focus_precedence": 1} if pressable else {}
    if pressable:
        controls = controls + pointed_at(inside)
    return {
        "$pressed_button_name": "button.form_button_click", **first_choice, "size": size,
        "bindings": [
            {"binding_type": "collection_details", "binding_collection_name": "form_buttons"},
            TEXT_OF, view("(not (#form_button_text = ''))", "#visible"),
        ],
        "controls": controls,
    }


def face():
    past_bar, past_box = PATH + BAR, PATH + BAR + BOX
    return {"face": {"type": "image", "layer": 1, "size": ["100%", "100%"], "bindings": [
        TEXT_OF, view(f"({first(past_box)} - {first(past_bar)})", "#box"), view("('textures/flint_panels/' + #box)", "#texture"),
    ]}}


def icon(x, y, size):
    place = {"type": "image", "layer": 3, "size": [size, size], **at(x, y)}
    path = "#head"
    for fill in [*FILL, "Z"]:
        path = f"({path} - '{fill}')"
    found = [TEXT_OF, view(first(PATH), "#head"), view(path, "#path"), view("('textures/' + #path)", "#texture")]
    return [
        {"icon": {**place, "bindings": [*found, view("((#head - 'Z') = #head)", "#visible")]}},
        {"strip": {**place, "uv": [0, 0], "uv_size": [16, 16], "bindings": [*found, view("(not ((#head - 'Z') = #head))", "#visible")]}},
    ]


def bar(x, y):
    return {"bar": {"type": "image", "layer": 3, "size": [40, 3], **at(x, y), "bindings": [
        TEXT_OF, view(f"({first(PATH + BAR)} - {first(PATH)})", "#bar"), view("('textures/flint_panels/bar_' + #bar)", "#texture"),
        view("(not (#bar = 'none'))", "#visible"),
    ]}}


def bare(place, scale, way):
    """A text that is all words."""
    x, y, w, h = place
    return {"type": "label", "layer": 4, "size": [w, h], **at(x, y), "text": "#form_button_text", "color": WHITE_INK, "font_scale_factor": scale,
            "text_alignment": way, "bindings": [TEXT_OF]}


def style(name, w, h, inside=False):
    """How a place looks, in its own width and height. `inside`: see `pointed_at`."""
    if name == "Card":
        return button([w, h], [face(), *icon(2, 2, 16), {"label": label((21, -1, w - 22, h), 0.6, half=True)}, bar(21, 15)])
    if name == "Tile":
        return button([w, h], [face(), *icon(2, (h - 32) // 2, 32), {"label": label((37, 0, w - 38, h), 0.9, half=True)}])
    if name in ("Row", "Foot"):
        return button([w, h], [face(), *icon(2, (h - 16) // 2, 16), {"label": label((21, 0, w - 23, h), 0.7 if name == "Row" else 0.65, half=True)}], inside=inside)
    if name == "Listed":
        return button(["100%", 30], [face(), *icon(4, 7, 16), {"label": label((24, 4, w - 40, 24), 0.75)}], inside=True)
    if name in ("Tab", "Icon"):
        return button([w, h], [*([face()] if name == "Tab" else []), *icon((w - 15) // 2, (h - 16) // 2, 16)])
    if name in ("Slot", "Large"):
        size = 32 if name == "Large" else 16
        return button([w, h], [*icon((w - size + 1) // 2, (h - size) // 2, size), {"label": label((1, h - 7, w - 2, 7), 0.5, right=True)}], name == "Slot")
    if name == "Entry":
        return button([w, h], [*icon(2, 1, 16), {"label": label((20, 3, w - 21, 14), 0.65)}])
    if name == "Plate":
        return button([w, h], [face(), *icon(2, 4, 16), {"label": label((21, 4, w - 44, 18), 0.75)}])
    if name == "Chip":
        return button([w, h], [face(), {"label": label((1, 5, w - 2, h - 5), 0.6, middle=True)}])
    if name in ("Link", "Field", "Line"):
        words = {"Link": bare((0, 2, w, h - 2), 0.8, "center"), "Field": bare((13, 3, w - 14, 10), 0.8, "left"), "Line": bare((5, 5, w - 6, 10), 0.8, "left")}[name]
        return button([w, h], [{"label": words}])
    return {**bare((0, 0, w, h), {"Name": 0.9, "Middle": 0.8, "Small": 0.6}[name], "center" if name == "Middle" else "left")}


def stack(way, size, children, **more):
    return {"type": "stack_panel", "orientation": way, "size": size, "collection_name": "form_buttons", "controls": children, **more}


def placed(n, x, y, w, h, child):
    """One button of the collection anywhere on the screen: a stack of one."""
    return {f"place_{n}": stack("vertical", [w, h], [{"in": {"type": "panel", "size": [w, h], "collection_index": n, "controls": [child]}}], layer=2, **at(x, y))}


def scrolling(content, place):
    x, y, w, h = place
    return {"scrolling@common.scrolling_panel": {
        "layer": 2, "size": [w, h], **at(x, y), "$show_background": False, "$scrolling_content": content,
        "$scroll_size": [5, "100% - 4px"], "$scrolling_pane_size": ["100% - 6px", "100%"], "$scrolling_pane_offset": [0, 0], "$scroll_bar_right_padding_size": [0, 0],
    }}


def kind(name):
    """A screen of ours: the picture behind it, its words, its places."""
    back, (x, y, way), right, note, places = KINDS[name]
    controls = [
        {"back": {"type": "image", "layer": 1, "size": ["100%", "100%"], "bindings": [
            *TITLE, view("(#head - #kind)", "#look"), view(f"(('textures/flint_panels/' + #look) + '/{back}')", "#texture"),
        ]}},
        {"title": {
            "type": "label", "layer": 4, "size": [70 if name == "home__" else W - 40 if back == "back" else 128, 10], **at(x - (64 if way == "Middle" else 0), y), "text": "#words", "color": WHITE_INK,
            "text_alignment": "center" if way == "Middle" else "left", "bindings": [*TITLE, view("(#title_text - #head)", "#words")],
        }},
    ]
    if note:
        controls.append({"note": {
            "type": "label", "layer": 4, "size": [290 if back == "back" else 130, 7], **at(*note), "text": "#form_text", "color": WHITE_INK, "font_scale_factor": 0.65,
            "bindings": [{"binding_name": "#form_text"}],
        }})
    if name == "text__":
        controls.append(scrolling("server_form.flint_words", (28, 23, 298, 113)))
    if name == "lesson":
        x, y, w, lines = TEXT[name]
        controls.append({"words": {
            "type": "label", "layer": 4, "size": [w, 9 * lines + 2], **at(x, y), "text": "#form_text", "color": WHITE_INK, "font_scale_factor": 0.85, "bindings": [{"binding_name": "#form_text"}],
        }})
    if name == "ask___":
        controls.append(scrolling("server_form.flint_asked", (28, 23, 298, 132)))
    elif name == "list__":
        controls.append(scrolling("server_form.flint_row_list", (28, 30, 298, 106)))
    for n, (s, px, py, w, h, *_) in enumerate(places):
        if s == "Listed" or name == "ask___":
            continue
        used = f"flint_{s.lower()}_{w}" + ("" if h != 19 else "_19")
        STYLES[used] = style(s, w, h)
        common = "" if s in ("Name", "Small", "Middle") else "@server_form." + used
        controls.append(placed(n, px, py, w, h, {"button" + common: {**at(0, 0), **({} if common else STYLES.pop(used))}}))
    n = len(places)
    if name == "dial__":
        for ring in RINGS:
            for turn in range(8):
                px, py = DIAL[0] + ring * math.cos(turn * math.pi / 4), DIAL[1] + ring * math.sin(turn * math.pi / 4)
                controls.append(placed(n, round(px) - 4, round(py) - 4, 9, 9, {"dot": {
                    "type": "image", "layer": 3, "size": [9, 9], "bindings": [TEXT_OF, view("('textures/flint_panels/' + #form_button_text)", "#texture"), view("(not (#form_button_text = ''))", "#visible")],
                }}))
                n += 1
    if name == "lesson":
        controls.append(placed(n, *FILM, {"moving": {
            "type": "image", "layer": 2, "size": [FILM[2], FILM[3]], "texture": "#texture", "uv": "@server_form.flint_scene_steps", "uv_size": [288, 144],
            "disable_anim_fast_forward": True, "bindings": [TEXT_OF, view("('textures/flint_panels/scene/' + #form_button_text)", "#texture")],
        }}))
    controls.append({"close@server_form.flint_close": {"layer": 5, **at(W - 9, -3)}})
    return {"type": "panel", "size": [W, H], "layer": 5, "bindings": [*TITLE, view(f"(#kind = 'flint:{name}:')", "#visible")], "controls": controls}


STYLES = {}


def screen():
    kinds = {f"flint_kind_{name}": kind(name) for name in KINDS if name != "rows__"}
    rows = [{f"row_{i}@server_form.flint_listed": {"collection_index": i}} for i in range(20)]
    asked = [{f"line_{i}": stack("horizontal", ["100%", 21], [
        {f"place_{2 * i + c}": {"type": "panel", "size": ["50%", 21], "collection_index": 2 * i + c, "controls": [{"button@server_form.flint_asked_button": at(0, 0)}]}} for c in range(2)
    ])} for i in range(4)]
    return {
        "namespace": "server_form",
        "main_screen_content/server_form_factory": {
            "control_ids": {"long_form": "@server_form.flint_forms", "custom_form": "@server_form.custom_form"},
        },
        "flint_forms": {
            "type": "panel", "size": [W, H], "layer": 2,
            "controls": [
                {"plain@server_form.long_form": {"bindings": [*TITLE, view("((#kind - 'flint:') = #kind)", "#visible")]}},
                *[{f"{name}@server_form.{name}": {}} for name in kinds],
            ],
        },
        **kinds,
        **{f"{name}@common.button": made for name, made in sorted(STYLES.items())},
        "flint_listed@common.button": style("Listed", 292, 30),
        "flint_asked_button@common.button": style("Row", 144, 20, inside=True),
        "flint_scene_steps": {"anim_type": "aseprite_flip_book", "initial_uv": [0, 0]},
        "flint_words": {
            "type": "panel", "size": ["100%", "100%c + 8px"], **at(0, 0),
            "controls": [{"words": {
                "type": "label", "size": ["100% - 6px", "default"], **at(2, 2), "text": "#form_text", "color": WHITE_INK, "bindings": [{"binding_name": "#form_text"}],
            }}],
        },
        "flint_row_list": stack("vertical", ["100%", "100%c"], rows, **at(0, 0)),
        "flint_asked": {
            "type": "stack_panel", "orientation": "vertical", "size": ["100%", "100%c"], "collection_name": "form_buttons", **at(0, 0),
            "controls": [
                {"words": {"type": "label", "size": ["100% - 6px", "default"], "text": "#form_text", "color": WHITE_INK, "bindings": [{"binding_name": "#form_text"}]}},
                {"gap": {"type": "panel", "size": ["100%", 6]}},
                *asked,
            ],
        },
        "flint_close@common.button": {
            "$pressed_button_name": "button.menu_exit", "size": [14, 14],
            "controls": [
                {"face": picture("box_grey____", layer=1, size=["100%", "100%"])},
                {"icon": picture("close", layer=3, size=[12, 12])},
                *pointed_at(),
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
            # (A line for each element: every plugin carries these files.)
            lines = [f"{json.dumps(k)}: {json.dumps(v, separators=(',', ':'))}" for k, v in made.items()]
            f.write("{\n" + ",\n".join(lines) + "\n}\n")
