#!/usr/bin/env python3
"""Makes Landmarks' world files (landmarks/data/, the list of them in src/files.rs and the
places in src/places.rs):

    python3 tools/landmarks/gen.py

Everything is drawn or computed here; nothing comes from another pack or mod.
"""
import json, os, shutil, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kit, build, loot
from common import FILES, mc, put
from kit import NS, PLACES, SETS

HOME = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../landmarks')
GROUPS = [('wayside', 'By the Wayside', 'Find something small that somebody left behind', 'campfire'), ('land', 'Seen from Afar', 'Find something large on land', 'stone_bricks'),
          ('sea', 'Salt and Silence', 'Find something at sea', 'nautilus_shell'), ('sky', 'Head in the Clouds', 'Reach something that hangs in the sky', 'feather'),
          ('under', 'What Lies Below', 'Find something under the ground', 'lantern')]


# The plugin itself says what was found, so `found/` shows no toast.
def advancement(id, title, about, icon, parent=None, criteria=None, frame='task', loose=False, **more):
    d = {'icon': {'id': mc(icon)}, 'title': title, 'description': about, 'frame': frame, 'announce_to_chat': False, 'show_toast': parent is not None and not id.startswith('found/')}
    if parent is None:
        d['background'] = 'minecraft:gui/advancements/backgrounds/adventure'
    a = {'display': d, 'criteria': criteria, **more}
    if loose:
        a['requirements'] = [list(criteria)]
    if parent:
        a['parent'] = f'{NS}:{parent}'
    put(f'{NS}/advancement/{id}', a)


def there(ids):
    ids = [f'{NS}:{i}' for i in ids]
    return {'trigger': 'minecraft:location', 'conditions': {'player': {'type': 'minecraft:entity_properties', 'entity': 'this', 'predicate': {'minecraft:location': {'structures': ids if len(ids) > 1 else ids[0]}}}}}


def advancements():
    advancement('root', 'Landmarks', 'The world is full of things that somebody built', 'spyglass', criteria={'start': {'trigger': 'minecraft:tick'}})
    for g, title, about, icon in GROUPS:
        advancement(g, title, about, icon, 'root', {'found': there([p['id'] for p in PLACES if p['group'] == g])})
    for p in PLACES:
        advancement('found/' + p['id'], p['name'], p['about'], p['icon'], p['group'], {'found': there([p['id']])}, 'goal' if p['size'] == 'colossal' else 'task')
        if p['boss']:
            advancement('beaten/' + p['boss'], BOSSES[p['boss']], f'Wake what sleeps in the {p["name"]}, and win', 'lodestone', 'found/' + p['id'], {'beaten': {'trigger': 'minecraft:impossible'}}, 'challenge')


BOSSES = {'stone_warden': 'Heart of Stone', 'hollow_watcher': 'Do Not Blink', 'sun_devourer': 'After Sunset', 'winter_queen': 'Thaw', 'rootmother': 'Uprooted',
          'storm_regent': 'Clear Skies', 'king_below': 'Long Live the King', 'drowned_choirmaster': 'Last Verse', 'undefeated': 'Defeated'}


def everything():
    build.draw()
    loot.chests()
    advancements()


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
        f.write('//! The world files, in the order of their paths. Written by tools/landmarks/gen.py.\n\n#[rustfmt::skip]\npub static FILES: &[(&str, &[u8])] = &[\n')
        f.writelines(f'    ("{p}", include_bytes!("../data/{p}")),\n' for p in sorted(FILES))
        f.write('];\n')
    with open(os.path.join(HOME, 'src/list.rs'), 'w') as f:
        f.write('//! Every place there is. Written by tools/landmarks/gen.py.\n\nuse crate::places::{Group::*, Place, Size::*};\n\n#[rustfmt::skip]\npub static PLACES: &[Place] = &[\n')
        for p in PLACES:
            boss = f'Some({rust(p["boss"])})' if p['boss'] else 'None'
            f.write(f'    Place {{ id: {rust(p["id"])}, name: {rust(p["name"])}, about: {rust(p["about"])}, group: {p["group"].title()}, size: {p["size"].title()}, weight: {p["weight"]}, boss: {boss}, icon: {rust(mc(p["icon"]))} }},\n')
        f.write('];\n')
    print(len(PLACES), 'places', len(FILES), 'files', sum(map(len, FILES.values())), 'bytes')
    print({g: sum(w for _, w in v) for g, v in SETS.items()})


if __name__ == '__main__':
    everything()
    write()
