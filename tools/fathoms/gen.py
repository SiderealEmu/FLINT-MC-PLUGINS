#!/usr/bin/env python3
"""Makes the world files of Fathoms: `plugins/fathoms/data/`, the list of them in `src/files.rs`, the
places in `src/list.rs`, and `src/vanilla.bin`.

    FATHOMS_GAME_DATA=<folder> python3 tools/fathoms/gen.py

The folder is what the game's own data generator writes (see base.py). Everything else is drawn
or computed here; nothing comes from another pack or mod. `check.py` checks what this makes.
"""
import json, os, shutil, struct

import base
import chests
import places
import waters
from base import GAME, HOME, NS
from common import FILES, mc, put
from kit import PLACES


def advancement(id, title, about, icon, parent=None, criteria=None, frame='task'):
    """The plugin itself says what was found, so `found/` shows no toast."""
    d = {'icon': {'id': mc(icon)}, 'title': title, 'description': about, 'frame': frame, 'announce_to_chat': False, 'show_toast': parent is not None and not id.startswith('found/')}
    if parent is None:
        d['background'] = 'minecraft:gui/advancements/backgrounds/adventure'
    a = {'display': d, 'criteria': criteria or {'told': {'trigger': 'minecraft:impossible'}}}
    if parent:
        a['parent'] = f'{NS}:{parent}'
    put(f'{NS}/advancement/{id}', a)


def there(ids):
    ids = [f'{NS}:{i}' for i in ids]
    return {'trigger': 'minecraft:location', 'conditions': {'player': {'type': 'minecraft:entity_properties', 'entity': 'this', 'predicate': {'minecraft:location': {'structures': ids}}}}}


BEATEN = {'kraken': ('Let Go', "Ring the bell in the Kraken's Maw, and win"), 'empress': ('Long Live the Sea', 'Ring the bell in the Sunken City, and win'), 'foreman': ('End of Shift', 'Beat the Foreman of the Deep Station')}


def advancements():
    advancement('root', 'Fathoms', 'Most of the world is under water', 'nautilus_shell', criteria={'start': {'trigger': 'minecraft:tick'}})
    advancement('deep/twilight', 'Out of the Light', 'Swim below height 45', 'glow_ink_sac', 'root')
    advancement('deep/midnight', 'Midnight at Noon', 'Swim below height 20', 'ink_sac', 'deep/twilight')
    advancement('deep/abyss', 'The Bottom of It', 'Swim below height 0', 'sculk', 'deep/midnight', frame='goal')
    advancement('pearl', 'The World Is Yours', 'Find a pearl in an oyster bed', 'white_dye', 'root')
    advancement('places', 'Somebody Was Here', 'Find a place under the sea', 'compass', 'root', {'found': there([p['id'] for p in PLACES])})
    for p in PLACES:
        advancement('found/' + p['id'], p['name'], p['about'], p['icon'], 'places', {'found': there([p['id']])}, 'goal' if p['size'] == 'large' else 'task')
    for id, (title, about) in BEATEN.items():
        home = next((p['id'] for p in PLACES if p['boss'] == id), 'deep_station')
        advancement('beaten/' + id, title, about, 'bell' if id != 'foreman' else 'iron_pickaxe', 'found/' + home, frame='challenge')


def everything():
    waters.draw()
    for t, ids in waters.TAGS.items():
        put(f'minecraft/tags/worldgen/biome/{t}', {'values': ids})
    put(f'{NS}/tags/worldgen/biome/deep_sea', {'values': [f'{NS}:{b}' for b in waters.BIOMES]})
    # Where the places may stand: every sea without ice on it, with those of Wildlands if it is there.
    # The icebergs reach down to the ground and would bury them; the kelp forest of Wildlands would hide them.
    deep = ['minecraft:deep_ocean', 'minecraft:deep_cold_ocean', 'minecraft:deep_lukewarm_ocean'] + [i for i in waters.TAGS['is_deep_ocean'] if 'frost' not in i] + [{'id': 'wildlands:thermal_vents', 'required': False}]
    put(f'{NS}/tags/worldgen/biome/deep_floor', {'values': deep})
    theirs = [{'id': f'wildlands:{b}', 'required': False} for b in ('seagrass_meadows', 'coral_gardens')]
    put(f'{NS}/tags/worldgen/biome/open_sea', {'values': [f'#{NS}:deep_floor'] + [f'minecraft:{b}ocean' for b in ('', 'cold_', 'lukewarm_', 'warm_')] + waters.TAGS['is_ocean'] + theirs})
    places.draw()
    put(f'{NS}/tags/worldgen/structure/places', {'values': [f"{NS}:{p['id']}" for p in PLACES]})
    chests.draw()
    advancements()


def vanilla_land():
    """The game's own list of biomes and their climates, without the sea, packed small: the names,
    then for each entry the name's number and six spans in ten-thousandths."""
    entries = [e for e in json.load(open(GAME + '/reports/biome_parameters/minecraft/overworld.json'))['biomes'] if 'ocean' not in e['biome']]
    names = sorted({e['biome'][10:] for e in entries})
    out = bytes([len(names)]) + b''.join(bytes([len(n)]) + n.encode() for n in names) + struct.pack('<H', len(entries))
    for e in entries:
        p = e['parameters']
        assert not p['offset']
        out += bytes([names.index(e['biome'][10:])])
        for k in ('temperature', 'humidity', 'continentalness', 'erosion', 'depth', 'weirdness'):
            v = p[k] if isinstance(p[k], list) else [p[k]] * 2
            assert all(abs(x * 10000 - round(x * 10000)) < 1e-3 for x in v), v
            out += struct.pack('<hh', *(round(x * 10000) for x in v))
    return out


def rust(s):
    return json.dumps(s, ensure_ascii=False)


def write():
    data = os.path.join(HOME, 'data')
    shutil.rmtree(data, ignore_errors=True)
    for path, raw in FILES.items():
        os.makedirs(os.path.dirname(os.path.join(data, path)), exist_ok=True)
        with open(os.path.join(data, path), 'wb') as f:
            f.write(raw)
    with open(os.path.join(HOME, 'src/files.rs'), 'w') as f:
        f.write('//! The world files, in the order of their paths. Written by tools/fathoms/gen.py.\n\n#[rustfmt::skip]\npub static FILES: &[(&str, &[u8])] = &[\n')
        f.writelines(f'    ("{p}", include_bytes!("../data/{p}")),\n' for p in sorted(FILES))
        f.write('];\n')
    with open(os.path.join(HOME, 'src/list.rs'), 'w') as f:
        f.write('//! Every place there is. Written by tools/fathoms/gen.py.\n\nuse crate::places::{Place, Size::*};\n\n#[rustfmt::skip]\npub static PLACES: &[Place] = &[\n')
        for p in PLACES:
            boss = f'Some({rust(p["boss"])})' if p['boss'] else 'None'
            f.write(f'    Place {{ id: {rust(p["id"])}, name: {rust(p["name"])}, about: {rust(p["about"])}, size: {p["size"].title()}, weight: {p["weight"]}, boss: {boss}, icon: {rust(mc(p["icon"]))} }},\n')
        f.write('];\n')
    with open(os.path.join(HOME, 'src/vanilla.bin'), 'wb') as f:
        f.write(vanilla_land())
    print(len(FILES), 'files', sum(map(len, FILES.values())), 'bytes')


if __name__ == '__main__':
    everything()
    write()
