#!/usr/bin/env python3
"""Whether the game knows every block, item and entity that Townsfolk's world files name:

    python3 tools/townsfolk/check.py <what the game's data generator wrote>
"""
import glob, json, os, re, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '../structures'))
import gzip
import parts

GAME = sys.argv[1] if len(sys.argv) > 1 else '/tmp/van/run/generated'
DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/townsfolk/data')
blocks = json.load(open(f'{GAME}/reports/blocks.json'))
reg = json.load(open(f'{GAME}/reports/registries.json'))
items, mobs = set(reg['minecraft:item']['entries']), set(reg['minecraft:entity_type']['entries'])
wrong = {}


def bad(what, where):
    wrong.setdefault(what, set()).add(where)


for path in sorted(glob.glob(DATA + '/townsfolk/structure/**/*.nbt', recursive=True)):
    name = path.split('/structure/')[1][:-4]
    t = parts.nbt(gzip.decompress(open(path, 'rb').read()))
    t = t[1] if isinstance(t, tuple) else t
    for p in t['palette']:
        n = p.get('id', p.get('Name'))
        b = blocks.get(n)
        if not b:
            bad('block ' + p.get('id', p.get('Name')), name)
            continue
        have, may = p.get('properties', p.get('Properties', {})), b.get('properties', {})
        for k, v in have.items():
            if v not in may.get(k, ()):
                bad(f'{n}[{k}={v}]', name)
        for k in may:
            if k not in have:
                bad(f'{n} without {k}', name)
    for e in t['entities']:
        i = e['nbt']['id']
        if not i.startswith('townsfolk:') and i not in mobs:
            bad('entity ' + i, name)
for path in glob.glob(DATA + '/townsfolk/**/*.json', recursive=True):
    # The game before 26.4 called them so. Flint 0.99 let it pass, 0.104 does not start with it.
    if re.search(r'"(Name|Properties)":', open(path).read()):
        bad('old spelling of a block state', os.path.basename(path))
    text = open(path).read()
    if '/loot_table/' in path:
        for i in re.findall(r'"name":"(minecraft:[a-z_]+)"', text):
            if i not in items:
                bad('item ' + i, path.rsplit('/', 1)[1])
    if '/advancement/' in path:
        for i in re.findall(r'"icon":{"id":"(minecraft:[a-z_]+)"', text):
            if i not in items:
                bad('item ' + i, path.rsplit('/', 1)[1])
for k, v in sorted(wrong.items()):
    print(k, '-', len(v), sorted(v)[:3])
sys.exit(bool(wrong))
