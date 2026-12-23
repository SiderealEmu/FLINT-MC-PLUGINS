#!/usr/bin/env python3
"""Finds the biomes' handicaps: how far each is held back so that all get their share.

    python3 tools/lastlight/shares.py      (needs numpy; copy the line it prints into lands.py)
"""
import numpy as np
import lands

WANT = {'end_highlands': .07, 'end_midlands': .05, 'end_barrens': .03, 'gloamwood': .13, 'chorus_tangle': .1, 'moonmoss_meadow': .12, 'starfall_fields': .11, 'umbral_reach': .11, 'dust_sea': .1, 'glass_wastes': .1, 'rimeglass_shelf': .1}
rng, n = np.random.default_rng(1), 60000
P = np.stack([*(rng.normal(0, .33, n) for _ in range(3)), rng.uniform(-.45, .55, n)], 1)
rows = [(b['id'].split(':')[1], p) for b in lands.BIOMES for p in b['at'] if b['id'].split(':')[1] in WANT]
ids = list(WANT)
own = np.array([ids.index(i) for i, _ in rows])


def far(p):
    t = 0
    for i, k in enumerate('tgse'):
        v = p.get(k, [-2, 2])
        a, b = v if isinstance(v, list) else (v, v)
        t = t + np.maximum(0, np.maximum(a - P[:, i], P[:, i] - b)) ** 2
    return t


D = np.stack([far(p) for _, p in rows], 1)
share = lambda q: np.bincount(own[np.argmin(D + q[own], 1)], minlength=len(ids)) / n
want = np.array([WANT[i] for i in ids])
q = np.zeros(len(ids))
for _ in range(400):
    q = q + .02 * (share(q) - want / want.sum())
    q -= q.min()
for i, s in zip(ids, share(q)):
    print('%-20s %.3f' % (i, s))
print('HANDICAP =', {i: round(float(x), 3) for i, x in zip(ids, np.sqrt(q))})
