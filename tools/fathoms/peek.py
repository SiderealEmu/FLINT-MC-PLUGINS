#!/usr/bin/env python3
"""Pictures of the places without the game, to look at while drawing them:

    python3 tools/fathoms/peek.py <client.jar> <folder> [name ...]     (`cut:name`: without the near half)
"""
import os, sys

import base, places
from kit import DRAWN
from look import render

want = sys.argv[3:]
places.draw()
os.makedirs(sys.argv[2], exist_ok=True)
for n, c in DRAWN.items():
    c.b = {p: s for p, s in c.b.items() if not s.startswith('water')}
    for w in want or [n]:
        if n.split('/')[0] == w.split(':')[-1].split('/')[0]:
            cut = w.startswith('cut:')
            render(c, os.path.join(sys.argv[2], ('cut_' if cut else '') + n.replace('/', '_') + '.png'), cut, 3 if len(c.b) > 30000 else 6)
            print(n, 'blocks', len(c.b), *c.size(), 'mobs', len(c.entities))
