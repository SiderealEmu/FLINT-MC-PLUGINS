#!/usr/bin/env python3
"""Pictures of the places without the game (as tools/landmarks/look.py):

    python3 tools/lastlight/view.py <client.jar> <folder> [name | cut:name ...]
"""
import os, sys

import base
import numpy as np
from PIL import Image

import halls
import importlib.util

spec = importlib.util.spec_from_file_location('landmarks_look', os.path.join(base.HERE, '../landmarks/look.py'))
look = importlib.util.module_from_spec(spec)
spec.loader.exec_module(look)
plain = look.colour


def colour(s):
    n = s.split('[')[0]
    if not n.startswith(base.NS + ':'):
        return plain({'end_stone_brick_wall': 'end_stone_bricks', 'chiseled_bookshelf': 'chiseled_bookshelf_empty', 'purple_carpet': 'purple_wool'}.get(n, n) if '[' not in s else s)
    f = os.path.join(base.HOME, 'assets/blocks', n.split(':')[1])
    f = next((p for p in (f + '.png', f + '_top.png') if os.path.exists(p)), None)
    a = np.asarray(Image.open(f).convert('RGBA'), float)
    return a[..., :3][a[..., 3] > 20].mean(0)


look.colour = colour
want = sys.argv[3:]
halls.draw([w.split(':')[-1] for w in want] or None)
os.makedirs(sys.argv[2], exist_ok=True)
for n, c in halls.kit.DRAWN.items():
    for w in want or [n]:
        if n.split('/')[0] == w.split(':')[-1]:
            cut = w.startswith('cut:')
            look.render(c, os.path.join(sys.argv[2], ('cut_' if cut else '') + n.replace('/', '_') + '.png'), cut, 3 if len(c.b) > 40000 else 6)
            print(n, 'blocks', len(c.b), c.size(), 'mobs', len(c.entities))
