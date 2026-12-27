"""What all parts of the Fathoms generator share: where things are, and the namespace. The NBT
writer and the canvas come from the generators of Emberdeep and Landmarks."""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = os.path.join(HERE, '../../plugins/fathoms')
sys.path += [os.path.join(HERE, '../landmarks'), os.path.join(HERE, '../emberdeep')]
# The game's own data: `java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --reports --server --output <folder>`.
GAME = os.environ.get('FATHOMS_GAME_DATA', '/tmp/van/run/generated')
VANILLA = GAME + '/data/minecraft'
NS = 'fathoms'

import kit
import common
import structures

common.NS = structures.NS = kit.NS = NS


THIN = ('water', 'air', 'seagrass', 'kelp', 'sea_pickle', 'hanging_roots', 'end_rod')


def firm(b, p):
    """Whether a block stands here that others can hold on to."""
    s = b.get(p, 'water').split('[')[0]
    return not (s in THIN or s.endswith(('_coral', '_coral_fan', '_carpet')))


def knit(c, *kinds):
    """Joins what touches by an edge or a corner only: thin slanting lines and curves of these
    blocks (of all, when none is named) get the cells between, so that nothing seems to hang."""
    mine = lambda p: firm(c.b, p) and (not kinds or c.b[p].startswith(kinds))
    add = lambda p, d: (p[0] + d[0], p[1] + d[1], p[2] + d[2])
    for p in sorted(p for p in c.b if mine(p)):
        for d in ((1, 0, 1), (1, 0, -1), (1, 1, 0), (1, -1, 0), (0, 1, 1), (0, 1, -1), (1, 1, 1), (1, 1, -1), (1, -1, 1), (1, -1, -1)):
            if not mine(add(p, d)):
                continue
            ways = [q for q in ((0, d[1], 0), (d[0], 0, 0), (0, 0, d[2])) if any(q)]
            if any(firm(c.b, add(p, q)) or firm(c.b, add(add(p, d), (-q[0], -q[1], -q[2]))) for q in ways):
                continue
            at = p
            for q in ways[:-1]:
                at = add(at, q)
                c.set(*at, c.b[p])


def crumble(c, *kinds, fill='water[level=0]'):
    """Takes away what a ruin left hanging: blocks of these kinds that nothing joins to the
    ground. `fill` takes their place; without it the cell is no longer drawn."""
    seen = {p for p in c.b if p[1] <= 0 and firm(c.b, p)}
    todo = list(seen)
    while todo:
        x, y, z = todo.pop()
        for q in ((x + 1, y, z), (x - 1, y, z), (x, y + 1, z), (x, y - 1, z), (x, y, z + 1), (x, y, z - 1)):
            if q not in seen and firm(c.b, q):
                seen.add(q); todo.append(q)
    for p in [p for p, s in c.b.items() if p not in seen and s.startswith(kinds)]:
        c.set(*p, fill) if fill else c.b.pop(p)
