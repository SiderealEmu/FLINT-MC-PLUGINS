#!/usr/bin/env python3
"""Makes Townsfolk's world files (plugins/townsfolk/data/, the list of them in src/files.rs and the kinds
of villages in src/list.rs):

    python3 tools/townsfolk/gen.py

Everything is drawn or computed here; nothing comes from another pack or mod.
"""
import os, shutil, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import base, loot, outpost, towns, under
from base import FILES, HOME, NS, mc, put
from styles import ALL


def draw(only=None):
    for s in ALL.values():
        if only and s.id not in only:
            continue
        (under if s.deep else towns).draw(s)
        if s.outpost:
            outpost.draw(s)


def advancements():
    def adv(name, title, text, icon, criteria, parent=None, frame='task', **more):
        d = {'display': {'title': title, 'description': text, 'icon': {'id': mc(icon)}, 'frame': frame, 'show_toast': parent is not None and not name.startswith('found/'), 'announce_to_chat': frame != 'task'}, 'criteria': criteria, **more}
        if parent:
            d['parent'] = f'{NS}:{parent}'
        else:
            d['display']['background'] = 'minecraft:gui/advancements/backgrounds/adventure'
        put(f'{NS}/advancement/{name}', d)
    at = lambda ids: {'trigger': 'minecraft:location', 'conditions': {'player': {'type': 'minecraft:entity_properties', 'entity': 'this', 'predicate': {'minecraft:location': {'structures': ids}}}}}
    adv('root', 'Townsfolk', 'Discover settlements scattered across the world', 'bell', {'start': {'trigger': 'minecraft:tick'}})
    for s in ALL.values():
        adv(f'found/{s.id}', s.name, s.about, s.icon, {'found': at([f'{NS}:{s.id}_{z}' for z in s.sizes])}, 'root')
    cities = [f'{NS}:{s.id}_city' for s in ALL.values() if 'city' in s.sizes]
    adv('city', 'Big City', 'Enter a full-sized city', 'chiseled_stone_bricks', {'found': at(cities)}, 'root')
    adv('outpost', 'Hostile Outpost', 'Discover a regional pillager outpost', 'crossbow', {'found': at([f'{NS}:{s.id}_outpost' for s in ALL.values() if s.outpost])}, 'root')
    adv('some', 'Well-Traveled', 'Visit six different types of settlements', 'leather_boots', {'told': {'trigger': 'minecraft:impossible'}}, 'root', 'goal', rewards={'experience': 100})
    adv('every', 'Known Everywhere', 'Visit every type of settlement', 'filled_map', {s.id: at([f'{NS}:{s.id}_{z}' for z in s.sizes]) for s in ALL.values()}, 'some', 'challenge', rewards={'experience': 500})


def tags():
    v = [f'{NS}:{s.id}_{z}' for s in ALL.values() for z in s.sizes if not s.deep]
    put('minecraft/tags/worldgen/structure/village', {'values': v})
    for s in ALL.values():  # for /townsfolk locate
        put(f'{NS}/tags/worldgen/structure/{s.id}', {'values': [f'{NS}:{s.id}_{z}' for z in s.sizes]})
    # What the maps of a cartographer lead to.
    for tag, ids in {'on_plains_village_maps': ['oakstead'], 'on_desert_village_maps': ['sunmarket'], 'on_savanna_village_maps': ['redgrass'], 'on_snowy_village_maps': ['frosthold'], 'on_taiga_village_maps': ['longhall']}.items():
        put(f'minecraft/tags/worldgen/structure/{tag}', {'values': [f'{NS}:{i}_{z}' for i in ids for z in ('village', 'town', 'city')]})


def rust(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'


def write():
    data = os.path.join(HOME, 'data')
    shutil.rmtree(data, ignore_errors=True)
    os.makedirs(os.path.join(HOME, 'src'), exist_ok=True)
    for path, raw in FILES.items():
        os.makedirs(os.path.dirname(os.path.join(data, path)), exist_ok=True)
        with open(os.path.join(data, path), 'wb') as f:
            f.write(raw)
    with open(os.path.join(HOME, 'src/files.rs'), 'w') as f:
        f.write('//! The world files, in the order of their paths. Written by tools/townsfolk/gen.py.\n\n#[rustfmt::skip]\npub static FILES: &[(&str, &[u8])] = &[\n')
        f.writelines(f'    ("{p}", include_bytes!("../data/{p}")),\n' for p in sorted(FILES))
        f.write('];\n')
    from plans import CODE
    with open(os.path.join(HOME, 'src/list.rs'), 'w') as f:
        f.write('//! Every kind of village. Written by tools/townsfolk/gen.py.\n\nuse crate::towns::{Level, Size::*, Style};\n\n#[rustfmt::skip]\npub static STYLES: &[Style] = &[\n')
        for s in ALL.values():
            level = 'Below' if s.deep else 'Sea' if s.id == 'driftmoor' else 'Land'
            f.write(f'    Style {{ id: {rust(s.id)}, code: {rust(CODE[s.id])}, name: {rust(s.name)}, about: {rust(s.about)}, icon: {rust(mc(s.icon))}, level: Level::{level}, outpost: {str(s.outpost).lower()}, sizes: &[{", ".join(z.title() for z in s.sizes)}] }},\n')
        f.write('];\n')


if __name__ == '__main__':
    draw()
    base.write_pools(towns.FALLBACK)
    loot.draw(); advancements(); tags()
    write()
    print(len(FILES), 'files,', sum(map(len, FILES.values())) // 1024, 'KB')
