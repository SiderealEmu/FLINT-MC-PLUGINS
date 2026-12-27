#!/usr/bin/env python3
"""Makes Lastlight's world files (plugins/lastlight/data/, the list of them in src/files.rs and the
places in src/list.rs):

    python3 tools/lastlight/gen.py

Everything is drawn or computed here; nothing comes from another pack or mod.
"""
import json, os

import base
import growth, halls, hoard, lands, shape
from base import mc
from kit import PLACES


def everything():
    growth.build()
    lands.build()
    lands.tags()
    shape.build(lands.BIOMES)
    halls.draw()
    hoard.chests()
    hoard.advancements(lands.BIOMES)


def rust(s):
    return json.dumps(s, ensure_ascii=False)


def write():
    base.common.write_all(os.path.join(base.HOME, 'data'))
    with open(os.path.join(base.HOME, 'src/files.rs'), 'w') as f:
        f.write('//! The world files, in the order of their paths. Written by tools/lastlight/gen.py.\n\n#[rustfmt::skip]\npub static FILES: &[(&str, &[u8])] = &[\n')
        f.writelines(f'    ("{p}", include_bytes!("../data/{p}")),\n' for p in sorted(base.FILES))
        f.write('];\n')
    with open(os.path.join(base.HOME, 'src/list.rs'), 'w') as f:
        f.write('//! Every place there is. Written by tools/lastlight/gen.py.\n\nuse crate::places::{Group::*, Place, Size::*};\n\n#[rustfmt::skip]\npub static PLACES: &[Place] = &[\n')
        for p in PLACES:
            boss = f'Some({rust(p["boss"])})' if p['boss'] else 'None'
            f.write(f'    Place {{ id: {rust(p["id"])}, name: {rust(p["name"])}, about: {rust(p["about"])}, group: {p["group"].title()}, size: {p["size"].title()}, weight: {p["weight"]}, boss: {boss}, icon: {rust(mc(p["icon"]))} }},\n')
        f.write('];\n')
    print(len(PLACES), 'places', len(base.FILES), 'files', sum(map(len, base.FILES.values())), 'bytes')


if __name__ == '__main__':
    everything()
    write()
