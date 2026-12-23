#!/usr/bin/env python3
"""Makes Lastlight's world files (lastlight/data/, the list of them in src/files.rs and the
places in src/list.rs):

    python3 tools/lastlight/gen.py

Everything is drawn or computed here; nothing comes from another pack or mod.
"""
import base
import growth, lands, shape


def everything():
    growth.build()
    lands.build()
    lands.tags()
    shape.build(lands.BIOMES)


def write():
    import os
    base.common.write_all(os.path.join(base.HOME, 'data'))
    with open(os.path.join(base.HOME, 'src/files.rs'), 'w') as f:
        f.write('//! The world files, in the order of their paths. Written by tools/lastlight/gen.py.\n\n#[rustfmt::skip]\npub static FILES: &[(&str, &[u8])] = &[\n')
        f.writelines(f'    ("{p}", include_bytes!("../data/{p}")),\n' for p in sorted(base.FILES))
        f.write('];\n')
    print(len(base.FILES), 'files', sum(map(len, base.FILES.values())), 'bytes')


if __name__ == '__main__':
    everything()
    write()
