#!/usr/bin/env python3
"""Looks for what is wrong with a plugin's buildings:

    python3 tools/structures/check.py <plugin folder or data folder> [name ...] [-v]

`-v` lists every place, else the first few. Coordinates count from the corner of the first
template; `/place template` with that corner puts them in the same place in a world. Not
everything it finds is a mistake (a ruin may have a hole in its fence), but every line is
worth a look. What it knows:

    gap        half a block of air between a slab and what stands on it or hangs under it
    short      a post, a trunk or a wall that ends just below the roof it should carry
    loose      blocks that touch nothing that touches the ground
    corner     a few blocks that hang on the rest by an edge or a corner only
    railing    a railing one can slip through where it goes round a corner slantwise
    open edge  a railed place from which one steps into nothing
    falls      sand, gravel or the like over air
    drops      a torch, lantern, ladder, plant, carpet or door with nothing to hold it
    pane       a pane, bar or fence that stands alone
    spills     water or lava with a side open
    shut       a chest that a block above it keeps shut, a ladder that ends under a block
    far        a chest no way leads to
"""
import os, sys
from collections import Counter, deque

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import parts
from parts import split

SIDES = {'north': (0, -1), 'south': (0, 1), 'west': (-1, 0), 'east': (1, 0)}
BACK = {'north': 'south', 'south': 'north', 'west': 'east', 'east': 'west'}
AIR = ('air', 'cave_air', 'void_air', 'structure_void', 'light')
PLANTS = ('short_grass', 'tall_grass', 'fern', 'large_fern', 'dandelion', 'poppy', 'blue_orchid', 'allium', 'azure_bluet', 'oxeye_daisy', 'cornflower', 'lily_of_the_valley', 'wither_rose', 'sunflower', 'lilac', 'rose_bush',
          'peony', 'dead_bush', 'wheat', 'carrots', 'potatoes', 'beetroots', 'nether_wart', 'red_mushroom', 'brown_mushroom', 'crimson_fungus', 'warped_fungus', 'crimson_roots', 'warped_roots', 'nether_sprouts',
          'sweet_berry_bush', 'pink_petals', 'wildflowers', 'leaf_litter', 'torchflower', 'bush', 'firefly_bush', 'short_dry_grass', 'tall_dry_grass', 'cactus_flower', 'sugar_cane', 'hanging_roots', 'open_eyeblossom', 'closed_eyeblossom', 'seagrass', 'tall_seagrass', 'kelp', 'kelp_plant', 'spore_blossom')
SOFT = ('torch', '_sapling', '_carpet', 'moss_carpet', '_button', 'lever', '_pressure_plate', 'rail', 'vine', 'ladder', 'cobweb', 'banner', 'tripwire', 'sign', 'glow_lichen', '_fan', '_coral', 'sculk_vein', 'snow', 'scaffolding', 'sea_pickle', 'roots', 'fire')
HEAVY = ('sand', 'red_sand', 'gravel', 'suspicious_sand', 'suspicious_gravel', 'anvil', 'chipped_anvil', 'damaged_anvil', 'dragon_egg')
SMALL = ('lantern', 'candle', 'chain', 'skull', '_head', 'flower_pot', 'potted_', 'lightning_rod', 'end_rod', 'amethyst_cluster', '_bud', 'pointed_dripstone', 'bell', 'decorated_pot', 'brewing_stand', 'conduit', 'turtle_egg', 'cake')


class Kind:
    """What a block is like, by its name alone."""

    def __init__(self, s):
        n, p = split(s)
        self.s, self.n, self.p = s, n, p
        e = n.endswith
        self.air = n in AIR
        self.liquid = n in ('water', 'lava', 'bubble_column')
        self.wet = self.liquid or p.get('waterlogged') == 'true' or n in ('kelp', 'kelp_plant', 'seagrass', 'tall_seagrass')
        self.plant = n in PLANTS or e(('_sapling', '_tulip'))
        self.slab = p.get('type') if e('_slab') else None
        self.stairs = p.get('half') if e('_stairs') else None
        self.post = e(('_fence', '_wall')) and 'wall_' not in n
        self.pane = e(('_pane', '_bars'))
        self.door = e('_door')
        self.gate = e('_fence_gate')
        self.trap = e('_trapdoor')
        self.leaf = e('_leaves')
        self.climb = n in ('ladder', 'vine', 'scaffolding', 'weeping_vines', 'weeping_vines_plant', 'twisting_vines', 'twisting_vines_plant', 'cave_vines', 'cave_vines_plant', 'water', 'bubble_column')
        self.small = any(k in n for k in SMALL) and not e('_wall') or n in ('campfire', 'soul_campfire')
        self.soft = self.air or self.liquid or self.plant or self.door or self.gate or self.trap or (any(k in n for k in SOFT) and n not in ('muddy_mangrove_roots', 'mangrove_roots', 'snow_block', 'powder_snow')) or e('_fan')
        self.solid = not self.soft and not self.small
        # Whole cubes: what a pane takes hold of, what stands under and over things.
        self.cube = self.solid and not (self.slab in ('top', 'bottom') or self.stairs or self.post or self.pane or 'chest' in n or e('_bed') or n in ('lectern', 'stonecutter', 'cauldron', 'water_cauldron', 'lava_cauldron', 'enchanting_table', 'hopper', 'grindstone', 'dirt_path', 'farmland', 'composter', 'end_portal_frame', 'daylight_detector', 'cactus', 'mud', 'soul_sand', 'azalea', 'flowering_azalea', 'big_dripleaf', 'chorus_plant', 'chorus_flower', 'candle_cake', 'heavy_core') or 'anvil' in n or 'shulker_box' in n)
        self.low = self.slab == 'bottom'
        self.high = self.slab == 'top'
        self.tall = self.post or (self.n.endswith('_fence_gate'))

    def carries(self):
        """Something can stand on its upper side."""
        return self.solid and not self.low or self.stairs == 'top' or self.trap and self.p.get('half') == 'top' and self.p.get('open') == 'false' or self.n in ('farmland', 'dirt_path')


KINDS = {}


def kind(s):
    if s not in KINDS:
        KINDS[s] = Kind(s)
    return KINDS[s]


NOTHING, EARTH = kind('air'), kind('stone')


def check(w):
    """(what, where, words) for everything odd in a building."""
    out = []
    b = {p: kind(s) for p, s in w.b.items()}
    g = w.ground
    lo, hi = w.box()
    if g is not None and lo[1] > g + 8:
        g = None  # it hangs in the sky
    if w.buried:
        at = lambda p: b.get(p) or EARTH
    elif g is None:
        at = lambda p: b.get(p, NOTHING)
    else:
        at = lambda p: b.get(p) or (EARTH if p[1] <= g else NOTHING)
    say = lambda what, p, words: out.append((what, p, words))
    up = lambda p, k=1: (p[0], p[1] + k, p[2])
    edge = g is None  # what lies at a piece's outside may hold on to the next piece
    rim = lambda p: edge and (p[0] in (lo[0], hi[0]) or p[2] in (lo[2], hi[2]) or p[1] in (lo[1], hi[1]))

    for p, k in b.items():
        if k.air:
            continue
        over, under = at(up(p)), at(up(p, -1))
        # half gaps
        if k.low and not over.air and not over.liquid and not over.leaf and not over.climb and not over.plant and not over.low and not over.trap and not over.n.endswith('_wall_banner') and 'wall_' not in over.n and over.p.get('hanging') != 'true':
            say('gap', p, f'{over.n} over a low {k.n}')
        # a post or a trunk that ends just below what it should carry
        if (k.post or k.p.get('axis') == 'y') and over.air and p[1] > (g or 0) and at(up(p, -1)).s == k.s:
            for n in (2, 3):
                q = at(up(p, n))
                if (q.solid or q.slab or q.stairs) and not q.leaf:
                    say('short', p, f'{k.n} ends {n - 1} below {q.n}')
                if not q.air:
                    break
        elif k.solid and not k.slab and not k.stairs and over.air and p[1] > (g or 0) and all(at(up(p, -n)).solid for n in (1, 2)) and p not in w.nbt:
            q = at(up(p, 2))  # a wall, and a slit under the eaves
            if q.stairs and q.p.get('half') == 'bottom':
                say('short', p, f'a wall of {k.n} ends 1 below {q.n}')
        if k.high and (under.p.get('hanging') == 'true' or under.post or under.p.get('axis') == 'y' and at(up(p, -2)).s == under.s):
            say('gap', p, f'{under.n} under a high {k.n}')
        # weight and holds
        if (k.n in HEAVY or k.n.endswith('_concrete_powder')) and under.soft and not rim(p):
            say('falls', p, k.n)
        need = None
        if k.p.get('hanging') == 'true' and 'lantern' in k.n:
            need = not (over.solid or over.post or over.pane or 'chain' in over.n or over.trap or over.leaf)
        elif k.p.get('hanging') == 'false' and 'lantern' in k.n or k.n.endswith(('candle', '_carpet', '_pressure_plate')) or k.n in ('torch', 'soul_torch', 'redstone_torch', 'copper_torch', 'rail', 'powered_rail', 'detector_rail', 'activator_rail') or k.plant and k.n not in ('hanging_roots', 'spore_blossom', 'kelp', 'kelp_plant', 'seagrass', 'tall_seagrass') or k.n.endswith('_banner') and 'wall' not in k.n or k.n in ('flower_pot',):
            need = not (under.carries() or under.post or under.pane or k.n.endswith('_carpet') and not under.air or 'potted' in k.n or under.n == k.n) and k.p.get('half') != 'upper'
        elif k.door:
            need = not (under.door if k.p.get('half') == 'upper' else under.carries() and over.door)
        elif k.n == 'ladder' or 'wall_' in k.n and 'facing' in k.p and 'fan' not in k.n:
            dx, dz = SIDES[BACK[k.p['facing']]]
            behind = at((p[0] + dx, p[1], p[2] + dz))
            need = not (behind.cube or behind.leaf or behind.stairs or 'banner' in k.n and not behind.air or 'skull' in k.n or 'head' in k.n)
        if need and not rim(p):
            say('drops', p, k.n)
        if (k.pane or k.post) and not any(k.p.get(d) not in (None, 'false', 'none') for d in SIDES) and not rim(p):
            if k.pane or not (over.post or under.post or not over.air or k.n.endswith('_wall') or 'lantern' in over.n):
                if not (k.pane and (over.pane or under.pane)):
                    say('pane', p, k.n)
        if k.liquid and k.n != 'bubble_column' and k.p.get('level', '0') == '0':
            for d in ((1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)):
                q = (p[0] + d[0], p[1] + d[1], p[2] + d[2])
                if q in b and b[q].air or q not in b and g is not None and q[1] > g and at(up(p)).n != k.n:
                    say('spills', p, k.n)
                    break
        if k.n in ('chest', 'trapped_chest', 'ender_chest') and over.cube:
            say('shut', p, f'{k.n} under {over.n}')
        if k.n == 'ladder' and over.cube and at(up(p, 2)).air:
            say('shut', p, f'ladder under {over.n}')

    # what hangs together
    def joined(p, k, q, m, d):
        if d[1] > 0:
            return not (k.low or m.high) or k.leaf or m.leaf
        if d[1] < 0:
            return joined(q, m, p, k, (0, 1, 0))
        if k.low and m.high or k.high and m.low:
            return False
        return not (('chain' in k.n and k.p.get('axis') == 'y' and not m.solid) or ('chain' in m.n and m.p.get('axis') == 'y' and not k.solid))
    solid = {p: k for p, k in b.items() if not k.air and not k.liquid}
    left, groups = set(solid), []
    while left:
        first = left.pop()
        seen, line, firm = [first], [first], False
        while line:
            p = line.pop()
            k = solid[p]
            for d in parts.DIRS.values():
                q = (p[0] + d[0], p[1] + d[1], p[2] + d[2])
                if q in left:
                    if joined(p, k, q, solid[q], d):
                        left.discard(q)
                        seen.append(q)
                        line.append(q)
                elif q not in b and g is not None and q[1] <= g:
                    firm = True
        groups.append((firm or (g is not None and any(p[1] <= g for p in seen)), seen))
    main = max(groups, key=lambda v: len(v[1]))[1] if groups else []
    held = {p for firm, v in groups if firm or v is main for p in v}
    rest = sorted((v for firm, v in groups if not firm and v is not main), key=len, reverse=True)
    grew = True
    corner = []
    while grew:  # those that touch by a corner, and what hangs on those
        grew = False
        for v in list(rest):
            if any((x + i, y + j, z + k) in held for x, y, z in v for i in (-1, 0, 1) for j in (-1, 0, 1) for k in (-1, 0, 1) if (i, j, k).count(0) < 2):
                held.update(v)
                corner.append(v)
                rest.remove(v)
                grew = True
    names = lambda v: ', '.join(f'{n} {k}' for k, n in Counter(b[p].n for p in v).most_common(3))
    for v in rest:
        if not all(rim(p) for p in v) and not (edge and any(rim(p) for p in v)):
            say('loose', min(v), names(v))
    for v in corner:
        # A roof's tiers of stairs, and boughs in their leaves, do touch by the edge.
        if len(v) <= 12 and not any(b[p].stairs or b[p].slab for p in v) and not all(b[p].leaf or b[p].plant or b[p].climb for p in v):
            say('corner', min(v), names(v))

    # where one can walk
    X0, Y0, Z0, X1, Y1, Z1 = lo[0] - 3, lo[1] - 1, lo[2] - 3, hi[0] + 3, hi[1] + 3, hi[2] + 3
    free = lambda p: at(p).soft or at(p).small and 'campfire' not in at(p).n
    def stands(p):
        if not (free(p) and free(up(p))):
            return False
        f = at(up(p, -1))
        return not free(up(p, -1)) or f.trap and f.p.get('open') == 'false' or at(p).climb or f.climb
    def drop(p):
        n = 0
        while free(up(p, -n - 1)) and not at(up(p, -n)).liquid and not at(up(p, -n)).climb and n < 12 and p[1] - n > Y0:
            n += 1
        return n
    start = []
    if g is not None:
        for x in range(X0, X1 + 1):
            for z in range(Z0, Z1 + 1):
                if x in (X0, X1) or z in (Z0, Z1):
                    start.append((x, g + 1, z))
    def flood(first):
        seen, line = set(first), deque(first)
        while line:
            p = line.popleft()
            x, y, z = p
            to = []
            if at(p).climb or at(up(p, -1)).climb:
                to += [(x, y + 1, z)] if at(p).climb else []
                to += [(x, y - 1, z)]
            if at(up(p)).climb:
                to.append((x, y + 1, z))
            if at(up(p, -1)).trap:
                to.append((x, y - 1, z))
            for dx, dz in SIDES.values():
                q = (x + dx, y, z + dz)
                if free(q) and free(up(q)):
                    n = drop(q)
                    to.append(up(q, -n))
                elif free(up(p, 2)) and not at(q).tall:
                    to.append(up(q))
            for q in to:
                if q not in seen and X0 <= q[0] <= X1 and Y0 <= q[1] <= Y1 and Z0 <= q[2] <= Z1 and stands(q):
                    seen.add(q)
                    line.append(q)
        return seen
    floor = [p for p, k in b.items() if k.air and stands(p)] + [up(p) for p, k in b.items() if k.solid and up(p) not in b and stands(up(p))]
    if start:
        walk = flood(start)
    else:
        walk, left = set(), set(floor)
        while left:
            f = flood([left.pop()])
            left -= f
            walk = max(walk, f, key=len)
    def sees(p):
        for q in walk:
            d = [p[0] - q[0], p[1] - q[1] - 1.12, p[2] - q[2]]  # from the eyes
            if max(map(abs, d)) <= 3:
                for n in range(1, 8):
                    c = (round(q[0] + d[0] * n / 8), round(q[1] + 1.12 + d[1] * n / 8), round(q[2] + d[2] * n / 8))
                    if c != p and not free(c) and not at(c).small:
                        break
                else:
                    return True
        return False
    for p, k in b.items():
        if (k.n in ('chest', 'trapped_chest', 'barrel') and p in w.nbt and w.nbt[p].get('LootTable')) and not sees(p):
            # Where the way there breaks off: the two closest cells of what can be walked.
            near = [q for q in ((p[0] + i, p[1] + j, p[2] + l) for i in (-1, 0, 1) for j in (-2, -1, 0, 1) for l in (-1, 0, 1)) if stands(q)]
            if not near or not walk:
                say('far', p, f'{k.n}, nobody can stand by it')
                continue
            room = flood(near) - walk
            by = {}
            for q in walk:
                by.setdefault((q[0] >> 3, q[1] >> 3, q[2] >> 3), []).append(q)
            best = None
            for r in room:
                for i in range(27):
                    for q in by.get(((r[0] >> 3) + i % 3 - 1, (r[1] >> 3) + i // 3 % 3 - 1, (r[2] >> 3) + i // 9 - 1), ()):
                        d = sum(abs(q[n] - r[n]) for n in range(3))
                        if best is None or d < best[0]:
                            best = (d, q, r)
            say('far', p, k.n + (f', the way ends at {" ".join(map(str, best[1]))} and starts again at {" ".join(map(str, best[2]))}' if best else ', far from any way'))

    # railings
    rails = {p for p, k in b.items() if (k.post or k.pane or k.trap and k.p.get('open') == 'true') and not free(up(p, -1)) and free(up(p)) and not at(up(p, -1)).post}
    stop = lambda p: not free(p) or at(p).trap or at(p).gate or at(p).door
    slips = set()
    for x, y, z in rails:
        for a in (-1, 1):
            if (x + a, y, z + 1) in rails:
                m, n = (x + a, y, z), (x, y, z + 1)
                if not stop(m) and not stop(n):
                    for p, q in ((m, n), (n, m)):
                        if stands(p) and drop(q) >= 3:
                            say('railing', q, f'between {b[(x, y, z)].n} at {x} {y} {z} and {x + a} {y} {z + 1}')
                            slips.add(q)
    for p in walk:
        if at(p).climb or free(up(p, -1)):
            continue
        near = sum((p[0] + i, p[1], p[2] + j) in rails for i in range(-2, 3) for j in range(-2, 3))
        if near < 2:
            continue
        for dx, dz in SIDES.values():
            q = (p[0] + dx, p[1], p[2] + dz)
            if q not in slips and not stop(q) and free(up(q)) and drop(q) >= 3 and not at(q).climb and not at(up(q, -1)).climb:
                slips.add(q)
                say('open edge', q, f'one steps off {at(up(p, -1)).n} and falls {drop(q)}')
    return out


def folder(p):
    return os.path.join(p, 'data') if os.path.isdir(os.path.join(p, 'data')) else p


if __name__ == '__main__':
    args = [a for a in sys.argv[1:] if a != '-v']
    show = 10 ** 6 if '-v' in sys.argv else 4
    total = Counter()
    for w in parts.load(folder(args[0]), args[1:]):
        found = {}
        for what, p, words in check(w):
            found.setdefault(what, []).append((p, words))
        lo, hi = w.box()
        print(f'{w.name}: {len(w.b)} blocks, {"x".join(str(hi[i] - lo[i] + 1) for i in range(3))}, ground {w.ground}' + ('' if found else ', nothing found'))
        for what, l in sorted(found.items()):
            total[what] += len(l)
            print(f'  {what} {len(l)}: ' + '; '.join(f'{" ".join(map(str, p))} {t}' for p, t in sorted(l)[:show]) + (' ...' if len(l) > show else ''))
    print(dict(total))
