#!/usr/bin/env python3
"""Where somebody can stand and walk in a drawing. The generator asks it where people begin, and run by
itself it looks over the pieces that were written:

    python3 tools/townsfolk/stand.py [-v]

It fails when somebody begins in a block, in the air, on a bed or with no way out, or two begin side by side.
"""
import functools, glob, multiprocessing, os, sys

SIDES = ((0, -1), (1, 0), (0, 1), (-1, 0))
# How far apart two begin at least, from middle to middle.
APART = 2.0
# What one walks through. (A closed door of wood is no hindrance to the people of a village.)
OPEN = ('air', 'cave_air', 'void_air', 'light', 'jigsaw', 'vine', 'ladder', 'fern', 'bush', 'short_grass', 'dead_bush', 'rail', 'lever', 'tripwire', 'cobweb', 'sugar_cane', 'wheat', 'carrots', 'potatoes', 'beetroots',
        'dandelion', 'golden_dandelion', 'poppy', 'allium', 'azure_bluet', 'cornflower', 'oxeye_daisy', 'blue_orchid', 'lily_of_the_valley', 'sunflower', 'lilac', 'peony', 'pink_petals', 'wildflowers', 'leaf_litter', 'brown_mushroom', 'red_mushroom', 'glow_lichen', 'hanging_roots', 'closed_eyeblossom', 'open_eyeblossom', 'torch', 'wall_torch')
OPEN_ENDS = ('_button', '_sign', '_banner', '_pressure_plate', '_tulip', '_sapling', '_torch', '_fan', '_grass', '_bush', '_vines', '_door', '_fern', '_rail', '_roots', '_stem_plant')
# Too narrow to stand on, or higher than one climbs.
THIN = ('_fence', '_wall', '_fence_gate', '_bars', '_pane', '_bed', 'iron_chain', 'chain', 'lightning_rod', 'end_rod', 'bell', 'lantern', '_lantern', 'campfire', 'soul_campfire', 'candle', '_candle', 'flower_pot', 'cactus', 'magma_block', 'bamboo', 'pointed_dripstone', 'decorated_pot', 'lectern', 'composter', 'cauldron', 'water_cauldron', 'brewing_stand', 'grindstone', '_leaves')
# Big animals need room to all sides.
WIDE = {'horse': 1.4, 'donkey': 1.4, 'camel': 1.7, 'llama': .9, 'cow': .9, 'mooshroom': .9, 'goat': .9, 'sheep': .9, 'pig': .9}


def alive(id):
    return id not in ('minecraft:marker', 'minecraft:armor_stand', 'minecraft:item_frame', 'minecraft:glow_item_frame', 'minecraft:painting', 'minecraft:text_display', 'minecraft:block_display', 'minecraft:item_display')


@functools.lru_cache(None)
def form(s):
    """How high a block reaches as far as walking goes, and whether one may stand on it."""
    name, _, props = (s or 'air').removeprefix('minecraft:').partition('[')
    if name in ('water', 'lava') or 'waterlogged=true' in props:
        return 1.5, False
    if name.endswith('_carpet') or name == 'lily_pad':
        return .0625, True
    if name == 'snow':
        return (int(props.split('layers=')[1].split(',')[0].rstrip(']')) - 1) / 8 if 'layers=' in props else 0, True
    if name.endswith('_trapdoor'):
        return (0, True) if 'open=true' in props else (.1875, True) if 'half=bottom' in props else (1, True)
    if name.startswith('potted_') or name.endswith(THIN):
        return 1.5, False
    if name in OPEN or name.endswith(OPEN_ENDS):
        return 0, True
    if name.endswith('_slab') and 'type=bottom' in props:
        return .5, True
    return 1, True


def floor(b, x, y, z):
    """How high the ground is for somebody whose feet are in this block, or None if nobody can stand there."""
    h, firm = form(b.get((x, y, z)))
    if h >= 1 or not firm:
        return None
    if h <= .1875:
        under, firm = form(b.get((x, y - 1, z)))
        if (x, y - 1, z) not in b or under != 1 or not firm:
            return None
    return y + h if all(form(b.get((x, y + k, z)))[0] == 0 for k in ((1,) if h < .2 else (1, 2))) else None


def walk(b, *starts):
    """Everywhere somebody gets to from there: the block of their feet, and how high the ground is."""
    seen = {p: h for p in starts if (h := floor(b, *p)) is not None}
    todo = list(seen)
    while todo:
        x, y, z = todo.pop()
        for dx, dz in SIDES:
            for dy in (1, 0, -1, -2, -3):
                q = (x + dx, y + dy, z + dz)
                if q in seen or (h := floor(b, *q)) is None or h - seen[x, y, z] > 1.1:
                    continue
                # Room over the head to go up, or over the edge to come down.
                if dy > 0 and form(b.get((x, y + 2, z)))[0] or dy < 0 and any(form(b.get((x + dx, y + k, z + dz)))[0] for k in range(dy + 2, 2)):
                    continue
                seen[q] = h
                todo.append(q)
    return seen


def far(a, b):
    """Between two places; who is on another floor does not count."""
    return sum((p - q) ** 2 for p, q in zip(a[::2], b[::2])) ** .5 if abs(a[1] - b[1]) < 2 else 99.0


def room(b, x, y, z, wide):
    """Whether something as wide as that fits in there with its middle at this place."""
    e = wide / 2 - .001
    return all(form(b.get((int((x + i) // 1), int(y // 1) + k, int((z + j) // 1))))[0] < .2 for i in (-e, 0, e) for j in (-e, 0, e) for k in (0, 1))


def ways_out(b, lo, hi, joints):
    """Where one leaves a piece: at its rim, and where the next one is joined to it."""
    return [p for p in b if p[0] in (lo[0], hi[0]) or p[2] in (lo[2], hi[2])] + list(joints)


def settle(b, who, lo, hi):
    """Where each of them begins: on firm ground, and nobody beside somebody else. Who stands well stays; who has
    work keeps the place at it. `who` holds (id, (x, y, z), busy)."""
    at, out = [p for _, p, _ in who], None
    done = []
    for n in sorted(range(len(who)), key=lambda n: not who[n][2]):
        id, (x, y, z), _ = who[n]
        wide = WIDE.get(id.split(':')[1], .6)
        cell = (int(x // 1), int(y // 1), int(z // 1))
        h = floor(b, *cell)
        stays = h is not None and room(b, x, y, z, wide)
        if not stays or any(far(at[m], (x, y, z)) < APART for m in done):
            if h is not None:
                may = walk(b, cell)
            elif id.startswith(('townsfolk:', 'minecraft:pillager')):
                out = out or walk(b, *ways_out(b, lo, hi, [p for p, s in b.items() if s.startswith('jigsaw')]))
                may = out
            else:
                may = {q: g for i in range(-4, 5) for j in (0, 1, -1) for k in range(-4, 5) if (g := floor(b, *(q := (cell[0] + i, cell[1] + j, cell[2] + k)))) is not None}
            fit = [(abs(q[1] - cell[1]) * 4 + far((q[0] + .5, 0, q[2] + .5), (x, 0, z)), q, (q[0] + .5, g, q[2] + .5)) for q, g in may.items()]
            fit = [(d, q, p) for d, q, p in fit if all(far(at[m], p) >= APART for m in done) and room(b, *p, wide)]
            if fit:
                x, h, z = min(fit)[2]
        at[n] = (x, y if h is None else float(h), z)
        done.append(n)
    return at


def wrong(b, size, who, joints=(), apart=APART):
    """What is wrong with where they begin: (what, who, where). `who` holds (id, (x, y, z))."""
    out = []
    outside = None
    for n, (id, (x, y, z)) in enumerate(who):
        kind = id.split(':')[1]
        cell = (int(x // 1), int(y // 1), int(z // 1))
        h = floor(b, *cell)
        if h is None:
            out.append(('nowhere to stand', kind, (x, y, z), b.get((cell[0], cell[1] - 1, cell[2])), b.get(cell), b.get((cell[0], cell[1] + 1, cell[2]))))
        elif not -.01 <= y - h < .6:
            out.append(('not on the ground', kind, (x, y, z), h))
        elif not room(b, x, y, z, WIDE.get(kind, .6)):
            out.append(('no room', kind, (x, y, z)))
        elif id.startswith('townsfolk:'):
            outside = outside if outside is not None else {p for p in ways_out(b, (0, 0, 0), [n - 1 for n in size], joints) if floor(b, *p) is not None}
            if outside and not outside & walk(b, cell).keys():
                out.append(('no way out', kind, (x, y, z)))
        for other, at in who[:n]:
            if (d := far(at, (x, y, z))) < apart - .01:
                out.append(('side by side', kind, (x, y, z), other.split(':')[1], round(d, 2)))
    return out


HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.join(HERE, '../../plugins/townsfolk/data/townsfolk/structure')


def look(path):
    """One piece: its name, how many begin in it, and what is wrong there."""
    import parts
    raw = parts.nbt(open(path, 'rb').read())
    who = [(e['nbt']['id'], tuple(e['pos'])) for e in raw['entities'] if alive(e['nbt']['id'])]
    name = os.path.relpath(path, DATA)[:-4]
    t = parts.Template(path)
    # (The two in the cage of an outpost are not meant to get out, and have no more room.)
    cage = 'outpost' in name
    return name, len(who), [w for w in wrong(t.b, raw['size'], who, [j[0] for j in t.joints], 1.4 if cage else APART) if not (cage and w[0] == 'no way out')]


def main():
    sys.path.insert(0, os.path.join(HERE, '../structures'))
    count, people = {}, 0
    with multiprocessing.Pool() as pool:
        for name, n, bad in pool.imap(look, sorted(glob.glob(DATA + '/**/*.nbt', recursive=True)), 8):
            people += n
            for w in bad:
                count.setdefault(w[0], []).append((name, *w[1:]))
    print(people, 'begin somewhere')
    for what, where in count.items():
        print(f'{what}: {len(where)}')
        for w in where if '-v' in sys.argv else where[:4]:
            print('   ', *w)
    sys.exit(bool(count))


if __name__ == '__main__':
    main()
