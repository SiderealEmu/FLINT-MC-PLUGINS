#!/usr/bin/env python3
"""Checks Emberdeep's world files against the game's own reports.

    java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --reports --output out
    python3 tools/emberdeep/check.py out/reports

Looks at every block state, item, entity, loot table and link between the files.
"""
import gzip, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import biomes, common, feats, plants, structures, terrain

rep = sys.argv[1]
blocks = json.load(open(rep + '/blocks.json'))
reg = json.load(open(rep + '/registries.json'))
ids = lambda k: set(reg['minecraft:' + k]['entries'])
items, mobs = ids('item'), ids('entity_type')
bad = set()


def block(where, name, props):
    d = blocks.get(name)
    if not d:
        return bad.add(f'{where}: no block {name}')
    if name in ('minecraft:lava', 'minecraft:water'):
        return  # also named as fluids, which have other properties
    have = d.get('properties', {})
    for k, v in props.items():
        if k not in have or v not in have[k]:
            bad.add(f'{where}: {name} has no {k}={v}')


plants.build(); biomes.build(); biomes.tags(); terrain.build(biomes.BIOMES); structures.build(); feats.build()
own = set(common.FILES)
for c in common.SAVED:
    for s in set(c[1].b.values()):
        if s == 'structure_void':
            continue
        st = common.state(s)
        block(c[0], st['id'], st.get('properties', {}))
    for _, n in c[1].entities:
        if n['id'] not in mobs:
            bad.add(f'{c[0]}: no mob {n["id"]}')


def has(kind, name):
    ns, p = name.split(':')
    return ns == 'minecraft' or any(f == f'{ns}/{kind}/{p}{e}' for f in own for e in ('.json', '.nbt'))


def walk(where, v):
    if isinstance(v, dict):
        for a, b in (('Name', 'Properties'), ('id', 'properties')):
            if isinstance(v.get(a), str) and (b in v or a == 'Name') and v[a] in blocks:
                block(where, v[a], v.get(b, {}))
        if v.get('type') == 'minecraft:item' and isinstance(v.get('name'), str) and v['name'] not in items:
            bad.add(f'{where}: no item {v["name"]}')
        if v.get('type') == 'minecraft:loot_table' and not has('loot_table', v['value']):
            bad.add(f'{where}: no loot table {v["value"]}')
        for k, x in v.items():
            if k in ('start_pool', 'fallback') and x != 'minecraft:empty' and not has('worldgen/template_pool', x):
                bad.add(f'{where}: no pool {x}')
            if k == 'location' and isinstance(x, str) and not has('structure', x):
                bad.add(f'{where}: no template {x}')
            walk(where, x)
    elif isinstance(v, list):
        for x in v:
            walk(where, x)


for f, raw in common.FILES.items():
    if f.endswith('.json'):
        walk(f, json.loads(raw))
    else:
        t = raw if raw[:2] != b'\x1f\x8b' else gzip.decompress(raw)
        for table in re.findall(rb'emberdeep:((?:chests|archaeology|spawners)/\w+)', t):
            if not has('loot_table', 'emberdeep:' + table.decode()):
                bad.add(f'{f}: no loot table {table.decode()}')
        for pool in re.findall(rb'pool..(emberdeep:[\w/]+)', t):
            if not has('worldgen/template_pool', pool.decode()):
                bad.add(f'{f}: no pool {pool.decode()}')
print('\n'.join(sorted(bad)) or f'{len(common.FILES)} files are fine')
sys.exit(bool(bad))
