#!/usr/bin/env python3
"""Checks Landmarks' world files against the game's own reports.

    java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --reports --server --output out
    python3 tools/landmarks/check.py out [write]

`write` makes the files too, as gen.py does. Looks at every block state, item, entity, sherd, biome, loot table and link between the files.
"""
import json, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kit, gen, common

out = sys.argv[1]
blocks = json.load(open(out + '/reports/blocks.json'))
reg = json.load(open(out + '/reports/registries.json'))
ids = lambda k: set(reg['minecraft:' + k]['entries'])
items, mobs = ids('item'), ids('entity_type')
CHAMPIONS = set(re.findall(r'id: "(\w+)"', open(os.path.join(gen.HOME, 'src/foes.rs')).read())) if os.path.exists(os.path.join(gen.HOME, 'src/foes.rs')) else set()
bad = set()
gen.everything()
own = set(common.FILES)


def has(kind, name):
    ns, p = name.split(':')
    if ns != 'landmarks':
        return ns == 'minecraft'
    return any(f'{ns}/{kind}/{p}{e}' in own for e in ('.json', '.nbt'))


def game(kind, name):
    return os.path.exists(f'{out}/data/minecraft/{kind}/{name}.json')


def look(where, v):
    """Items and mobs inside a block's or mob's data."""
    if isinstance(v, dict):
        if 'id' in v and 'count' in v and v['id'] not in items:
            bad.add(f'{where}: no item {v["id"]}')
        if 'LootTable' in v and not has('loot_table', v['LootTable']):
            bad.add(f'{where}: no loot table {v["LootTable"]}')
        if 'entity' in v and isinstance(v['entity'], dict) and v['entity']['id'] not in mobs:
            bad.add(f'{where}: no mob {v["entity"]["id"]}')
        for x in v.values():
            look(where, x)
    elif isinstance(v, list):
        for x in v:
            look(where, x)


for name, c in common.SAVED:
    for s in set(c.b.values()):
        if s == 'structure_void':
            continue
        st = common.state(s)
        d = blocks.get(st['id'])
        if not d:
            bad.add(f'{name}: no block {st["id"]}')
            continue
        have = d.get('properties', {})
        for k, v in st.get('properties', {}).items():
            if k not in have or v not in have[k]:
                bad.add(f'{name}: {st["id"]} has no {k}={v}')
    for n in c.nbt.values():
        look(name, n)
    for _, n in c.entities:
        ns, e = n['id'].split(':')
        if n['id'] not in mobs and not (ns == 'landmarks' and e in CHAMPIONS):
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
        v = json.loads(raw)
        walk(f, v)
        if '/tags/worldgen/biome/' in f:
            for b in v['values']:
                if not (game('tags/worldgen/biome', b[11:]) if b[0] == '#' else game('worldgen/biome', b[10:])):
                    bad.add(f'{f}: no biome {b}')
print('\n'.join(sorted(bad)) or f'{len(common.FILES)} files and {len(common.SAVED)} templates are sound')
if not bad and 'write' in sys.argv:
    gen.write()
sys.exit(bool(bad))
