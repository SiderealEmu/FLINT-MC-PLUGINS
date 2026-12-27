"""Writes plugins/create/src/adv_data.rs from Create's AllAdvancements.java (MIT): each
advancement's id, icon, title, description, parent, kind and how it is earned.

    python3 tools/gen_advancements.py <create checkout> plugins/create/src/adv_data.rs
"""
import json
import re
import sys

src = open(sys.argv[1] + "/src/main/java/com/simibubi/create/foundation/advancement/AllAdvancements.java").read()
starts = [m.start() for m in re.finditer(r'\b(\w+) = create\("', src)]
consts = {}
rows = []
for i, at in enumerate(starts):
    end = starts[i + 1] if i + 1 < len(starts) else src.index("END = null", at)
    chunk = src[at:end]
    m = re.match(r'(\w+) = create\("(\w+)"', chunk)
    const, aid = m.group(1), m.group(2)
    consts[const] = aid

    def g(p, d=""):
        r = re.search(p, chunk, re.S)
        return r.group(1) if r else d

    def text(p):
        r = re.search(p + r'\(\s*((?:"[^"]*"\s*\+?\s*)+)\)', chunk, re.S)
        return "".join(re.findall(r'"([^"]*)"', r.group(1))) if r else ""

    icon = g(r'icon\(([\w.:()]+?)\)[\n.]')
    special = g(r'special\((\w+)\)', "NORMAL")
    rows.append(dict(id=aid, icon=icon, title=text("title"), desc=text("description"), parent=g(r'after\((\w+)\)'), special=special,
                     collect="whenIconCollected" in chunk, item=g(r'whenItemCollected\(([^)]*)\)'), free="awardedForFree" in chunk))


def icon_id(icon, aid):
    """The item that stands for it, as this port names it."""
    m = re.match(r'(AllItems|AllBlocks)\.(\w+)', icon)
    if m:
        return "create:" + m.group(2).lower()
    m = re.match(r'(Items|Blocks)\.(\w+)', icon)
    if m:
        return "minecraft:" + m.group(2).lower()
    return {"table_cloth_shop": "create:red_table_cloth", "package_chute_throw": "create:cardboard_package",
            "chocolate_bucket": "create:chocolate_bucket", "long_travel": "create:green_seat",
            "cardboard_armor_trim": "create:cardboard_chestplate"}.get(aid, "create:wrench")


out = ["// Written by tools/gen_advancements.py from Create's AllAdvancements (MIT). Do not edit.", "",
       "use crate::advancements::{Adv, Kind};", "", "pub static ALL: &[Adv] = &["]
for r in rows:
    parent = consts.get(r["parent"], "")
    item = r["item"]
    collect = icon_id(r["icon"], r["id"]) if r["collect"] else ""
    if item.startswith("AllItems.") or item.startswith("AllBlocks."):
        collect = "create:" + item.split(".")[1].lower()
    elif "TRACKS" in item:
        collect = "create:track"
    kind = {"SILENT": "Silent", "NORMAL": "Normal", "NOISY": "Noisy", "EXPERT": "Expert", "SECRET": "Secret"}[r["special"]]
    out.append(f'    Adv {{ id: {json.dumps(r["id"])}, icon: {json.dumps(icon_id(r["icon"], r["id"]))}, title: {json.dumps(r["title"])}, '
               f'description: {json.dumps(r["desc"])}, parent: {json.dumps(parent)}, kind: Kind::{kind}, collect: {json.dumps(collect)}, free: {"true" if r["free"] else "false"} }},')
out.append("];")
open(sys.argv[2], "w").write("\n".join(out) + "\n")
print(len(rows), "advancements")
