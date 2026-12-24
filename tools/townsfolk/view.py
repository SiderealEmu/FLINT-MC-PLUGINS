#!/usr/bin/env python3
"""Pictures of the buildings without the game, to look at while drawing them:

    python3 tools/townsfolk/view.py <client.jar> <out.png> <part of a name> ...

Seen from the street; `cut:name` leaves out the near half, `back:name` turns it round.
"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import base
import look
from PIL import Image


def sheet(canvases, out, size=5, wide=2000):
    """canvases: (canvas, cut, turn)"""
    ims = []
    for c, cut, turn in canvases:
        if not getattr(c, 'done', False):
            c.finish()
        b = base.Build()
        b.add(c, 0, 0, 0, turn)
        if cut:
            lo, hi = b.size()
            m = (lo[0] + hi[0]) // 2
            b.b = {p: s for p, s in b.b.items() if p[0] <= m}
        look.render(b, '/tmp/_v.png', False, size)
        ims.append(Image.open('/tmp/_v.png').convert('RGB'))
    rows, x = [[]], 0
    for im in ims:
        if x + im.width > wide and rows[-1]:
            rows.append([]); x = 0
        rows[-1].append(im); x += im.width + 4
    s = Image.new('RGB', (max(sum(i.width + 4 for i in r) for r in rows), sum(max(i.height for i in r) + 4 for r in rows)), (235, 235, 235))
    y = 0
    for r in rows:
        x = 0
        for im in r:
            s.paste(im, (x, y)); x += im.width + 4
        y += max(i.height for i in r) + 4
    s.save(out)


if __name__ == '__main__':
    import gen
    gen.draw()
    import kit
    todo = []
    for w in sys.argv[3:]:
        *how, name = w.split(':')
        todo += [(c, 'cut' in how, 0 if 'back' in how else 2) for n, c in kit.DRAWN.items() if name in n]
    sheet(todo, sys.argv[2])
