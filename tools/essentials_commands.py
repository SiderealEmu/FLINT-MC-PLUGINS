#!/usr/bin/env python3
"""Write plugins/essentials/COMMANDS.md from the plugin's own command and permission tables:

    python3 tools/essentials_commands.py
"""

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent / "plugins/essentials"
src = (ROOT / "src/commands/mod.rs").read_text()

SECTIONS = re.compile(r"^        // (.+)\.$|^        c\((.+)$", re.M)
ROW = re.compile(r'"([^"]+)", &\[(.*?)\], "((?:[^"\\]|\\.)*)", "((?:[^"\\]|\\.)*)", (\d), ')
NODE = re.compile(r'^    \("([^"]+)", "([^"]+)", (\d)\),$', re.M)
WHO = {"0": "everyone", "2": "operators (2)", "3": "admins (3)", "4": "owners (4)"}


def cell(s):
    return s.replace("|", "\\|")


out = [
    "# Commands and permissions",
    "",
    "Made by `tools/essentials_commands.py` from the plugin's code. A command's permission is",
    "`essentials.<command>`; \"for\" is who has it unless `/perm` says otherwise (the number is",
    "the operator level).",
]
for title, row in SECTIONS.findall(src[src.index("pub fn table()") : src.index("pub fn complete")]):
    if title:
        out += ["", f"## {title}", "", "| Command | What it does | For |", "|---|---|---|"]
        continue
    name, aliases, about, usage, level = ROW.match(row).groups()
    also = ", ".join("`/%s`" % a for a in re.findall(r'"([^"]+)"', aliases))
    use = f"`/{name} {usage}`" if usage else f"`/{name}`"
    out.append(f"| {cell(use)}{f' (also {also})' if also else ''} | {cell(about)} | {WHO[level]} |")
out += ["", "## Other permissions", "", "| Permission | What it allows | For |", "|---|---|---|"]
for node, about, level in NODE.findall(src):
    out.append(f"| `essentials.{node}` | {cell(about)} | {WHO[level]} |")
out += [
    "| `essentials.homes.<name>` | The number of homes set for `<name>` in the config | owners (4) |",
    "| `essentials.kits.<name>` | The kit `<name>` | the kit's `level` in the config |",
    "| `essentials.rank.<name>` | The rank and prefix `<name>` | the rank's `level` in the config |",
]
(ROOT / "COMMANDS.md").write_text("\n".join(out) + "\n")
