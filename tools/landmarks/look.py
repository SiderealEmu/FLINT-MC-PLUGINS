#!/usr/bin/env python3
"""Pictures of the buildings without the game, to look at while drawing them:

    python3 tools/landmarks/look.py <client.jar> <folder> [name ...]

Seen from the south-east, each block in the middle colour of its own picture. `cut:name`
leaves out the near half.
"""
import io, os, re, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image

jar = zipfile.ZipFile(sys.argv[1])
names = set(jar.namelist())
CACHE = {}
TINT = {'grass_block_top': (.5, .78, .33), 'vine': (.35, .6, .2), 'water_still': (.25, .4, .9), 'lily_pad': (.2, .6, .2), 'short_grass': (.5, .78, .33), 'fern': (.5, .78, .33)}


def tex(t):
    p = f'assets/minecraft/textures/block/{t}.png'
    if p not in names:
        return None
    a = np.asarray(Image.open(io.BytesIO(jar.read(p))).convert('RGBA'), float)
    m = a[..., 3] > 20
    if not m.any():
        return None
    c = a[..., :3][m].mean(0)
    k = TINT.get(t) or ((.4, .68, .25) if t.endswith('_leaves') and not t.startswith(('cherry', 'azalea', 'flowering', 'pale')) else None)
    return c * np.array(k) if k else c


def colour(s):
    if s in CACHE:
        return CACHE[s]
    n = s.split('[')[0]
    base = re.sub(r'_(stairs|slab|wall|fence_gate|fence|trapdoor|button|pressure_plate|wall_banner|banner|bed|carpet)$', '', n).replace('waxed_', '')
    tries = [n, base]
    for b in (n.replace('waxed_', ''), base):
        tries += [b + x for x in ('_top', '_side', 's', '_planks', '_block', '_front', '_still', '_bottom', '_0', '_log', '_wool')]
    if n.endswith('wood'):
        tries.insert(0, n[:-4] + 'log')
    got = {'grass_block': 'grass_block_top', 'snow_block': 'snow', 'campfire': 'campfire_fire', 'spawner': 'spawner', 'chest': 'oak_planks', 'smooth_quartz': 'quartz_block_bottom', 'smooth_sandstone': 'sandstone_top',
           'smooth_red_sandstone': 'red_sandstone_top', 'magma_block': 'magma', 'bubble_column': 'water_still', 'bed': 'red_wool', 'candle': 'yellow_wool'}
    if n in got:
        tries.insert(0, got[n])
    c = next((x for x in map(tex, tries) if x is not None), np.array([200, 0, 200.]))
    CACHE[s] = c
    return c


THIN = ('torch', 'candle', 'chain', 'button', 'lever', 'rod', 'flower', 'grass[', 'fern', 'cobweb', 'ladder', 'rail', 'vine', 'sapling', 'dandelion', 'poppy', 'short_grass', 'bars', 'pane')


def render(canvas, out, cut=False, size=5):
    b = {p: s for p, s in canvas.b.items() if s not in ('air', 'structure_void', 'cave_air') and (not cut or p[0] - 0 <= 0 or p[1] < 0)}
    if not b:
        return
    P = np.array(list(b))
    lo, hi = P.min(0), P.max(0)
    w = size  # half width of a block
    W = int((hi[0] - lo[0] + hi[2] - lo[2] + 4) * w)
    H = int((hi[0] - lo[0] + hi[2] - lo[2] + 4) * w / 2 + (hi[1] - lo[1] + 3) * w * 1.15)
    im = np.full((H, W, 3), 235, np.uint8)
    x0 = (hi[2] - lo[2] + 2) * w
    h = int(round(w * 1.15))
    for p in sorted(b, key=lambda p: (p[0] + p[2] + p[1], p[1])):
        s = b[p]
        x, y, z = p[0] - lo[0], p[1] - lo[1], p[2] - lo[2]
        sx = int(x0 + (x - z) * w)
        sy = int((x + z) * w / 2 + (hi[1] - lo[1] + 1 - y) * h)
        if all((p[0] + d[0], p[1] + d[1], p[2] + d[2]) in b and not any(t in b[(p[0] + d[0], p[1] + d[1], p[2] + d[2])] for t in THIN + ('slab', 'stairs', 'glass', 'fence', 'wall')) for d in ((1, 0, 0), (0, 1, 0), (0, 0, 1))):
            continue
        c = colour(s)
        if any(t in s for t in THIN):
            im[sy:sy + h, sx - 1:sx + 1] = c
            continue
        half = 'slab' in s and 'type=bottom' in s or 'carpet' in s or 'snow[' in s
        drop = h // 2 if half else 0
        for i in range(-w, w):
            d = abs(i) // 2 if i >= 0 else (abs(i) - 1) // 2
            top, mid = sy - w // 2 + d + drop, sy + w // 2 - d + drop
            im[max(0, top):max(0, mid), sx + i] = np.minimum(c * 1.12, 255)
            im[max(0, mid):mid + h - drop, sx + i] = c * (.62 if i >= 0 else .82)
    Image.fromarray(im).save(out)


if __name__ == '__main__':
    import build
    want = sys.argv[3:]
    build.draw([w.split(':')[-1] for w in want] or None)
    from kit import DRAWN
    os.makedirs(sys.argv[2], exist_ok=True)
    for n, c in DRAWN.items():
        for w in want or [n]:
            if n.split('/')[0] == w.split(':')[-1].split('/')[0]:
                cut = w.startswith('cut:')
                big = len(c.b) > 40000
                render(c, os.path.join(sys.argv[2], ('cut_' if cut else '') + n.replace('/', '_') + '.png'), cut, 3 if big else 6)
                lo, hi = c.size()
                print(n, 'blocks', len(c.b), 'from', lo, 'to', hi, 'mobs', len(c.entities))
