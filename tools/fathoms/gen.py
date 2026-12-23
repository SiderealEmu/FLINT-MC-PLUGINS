#!/usr/bin/env python3
"""Makes the world files of Fathoms: `fathoms/data/`, the list of them in `src/files.rs`, the
places in `src/list.rs`, and `src/vanilla.bin`.

    FATHOMS_GAME_DATA=<folder> python3 tools/fathoms/gen.py

The folder is what the game's own data generator writes (see base.py). Everything else is drawn
or computed here; nothing comes from another pack or mod. `check.py` checks what this makes.
"""
import json, os, shutil, struct

import base
import waters
from base import GAME, HOME, NS
from common import FILES, put


def everything():
    waters.draw()
    for t, ids in waters.TAGS.items():
        put(f'minecraft/tags/worldgen/biome/{t}', {'values': ids})
    put(f'{NS}/tags/worldgen/biome/deep_sea', {'values': [f'{NS}:{b}' for b in waters.BIOMES]})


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
    with open(os.path.join(HOME, 'src/vanilla.bin'), 'wb') as f:
        f.write(vanilla_land())
    print(len(FILES), 'files', sum(map(len, FILES.values())), 'bytes')


if __name__ == '__main__':
    everything()
    write()
