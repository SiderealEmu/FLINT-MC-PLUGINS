#!/usr/bin/env python3
"""Checks what gen.py makes against the game's own reports: every block state, item, mob, loot
table and link between the files.

    FATHOMS_GAME_DATA=<folder> python3 tools/fathoms/check.py
"""
import json, os, re, sys

import base, common, gen
from base import GAME, HOME, NS

blocks = json.load(open(GAME + '/reports/blocks.json'))
registries = json.load(open(GAME + '/reports/registries.json'))
ids = lambda k: set(registries['minecraft:' + k]['entries'])
src = lambda f: open(os.path.join(HOME, 'src', f)).read()
items = ids('item')
mobs = ids('entity_type') | {f'{NS}:{i}' for f in ('foes.rs', 'creatures.rs') for i in re.findall(r'\bid: "(\w+)"', src(f))} | {f'{NS}:pearlmonger'}
own_blocks = {f'{NS}:{i}' for i in re.findall(r'block!\("(\w+)"\)', src('gear.rs'))}
bad = set()
gen.everything()
own = set(common.FILES)


def has(kind, name):
    ns, p = name.split(':')
    return ns != NS and ns == 'minecraft' or any(f'{ns}/{kind}/{p}{e}' in own for e in ('.json', '.nbt'))


def look(where, v):
    if isinstance(v, dict):
        if 'id' in v and 'count' in v and v['id'] not in items:
            bad.add(f'{where}: no item {v["id"]}')
        if 'LootTable' in v and not has('loot_table', v['LootTable']):
            bad.add(f'{where}: no loot table {v["LootTable"]}')
        for x in v.values():
            look(where, x)
    elif isinstance(v, list):
        for x in v:
            look(where, x)


for name, c in common.SAVED:
    for s in set(c.b.values()) - {'structure_void'}:
        st = common.state(s)
        if st['id'] in own_blocks:
            continue
        d = blocks.get(st['id'])
        if not d:
            bad.add(f'{name}: no block {st["id"]}')
            continue
        have = d.get('properties', {})
        for k, v in st.get('properties', {}).items():
            if v not in have.get(k, ()):
                bad.add(f'{name}: {st["id"]} has no {k}={v}')
        # Doors, fans and the like do not say what they leave out; those in water have to.
        if 'waterlogged' in have and 'waterlogged' not in st.get('properties', {}):
            bad.add(f'{name}: {s} does not say whether it is in water')
    for n in c.nbt.values():
        look(name, n)
    for _, n in c.entities:
        if n['id'] not in mobs:
            bad.add(f'{name}: no mob {n["id"]}')
        look(name, n)


def walk(where, v):
    if isinstance(v, dict):
        if v.get('type') == 'minecraft:item' and v.get('name') not in items:
            bad.add(f'{where}: no item {v["name"]}')
        for k, x in v.items():
            if k in ('start_pool', 'fallback') and x != 'minecraft:empty' and not has('worldgen/template_pool', x):
                bad.add(f'{where}: no pool {x}')
            if k == 'location' and isinstance(x, str) and not has('structure', x):
                bad.add(f'{where}: no template {x}')
            if k == 'icon' and x['id'] not in items:
                bad.add(f'{where}: no item {x["id"]}')
            if k == 'parent' and not has('advancement', x):
                bad.add(f'{where}: no parent {x}')
            walk(where, x)
    elif isinstance(v, list):
        for x in v:
            walk(where, x)


for f, raw in common.FILES.items():
    if f.endswith('.json'):
        walk(f, json.loads(raw))
print('\n'.join(sorted(bad)) or f'{len(common.FILES)} files and {len(common.SAVED)} templates are sound')
sys.exit(bool(bad))
