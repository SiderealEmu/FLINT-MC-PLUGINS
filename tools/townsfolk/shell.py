"""Walls, floors, roofs and furniture: a house of any size in any style."""
import math

from base import BACK, CHAIN, NS, RIGHT, SIDES, Build, candle, fire, full, lamp, leaves, log, mc, slab, st, stairs, trapdoor
from stand import walk

POST = ('_log', '_wood', '_stem', 'basalt')
FERN = ('fern', 'short_grass')


def beam(style, axis='y'):
    f = style.frame
    if f == 'mushroom_stem':
        return f
    return f'{f}[axis={axis}]' if f.endswith(POST) else f


def flower(b, style):
    f = b.r.choice(style.flowers)
    return f


def pot(b, style):
    f = b.r.choice(style.pots)
    return 'potted_' + {'azalea_bush': 'azalea_bush'}.get(f, f)


def fence(style):
    return style.wood + '_fence'


# ================================================================ roofs
def pick_edge(style):
    return style.roof[2]


def fill_gable(b, style, inside, along, x0, x1, z0, z1, y0, y1):
    """The wall under a gable: everywhere under the roof, at both ends of the ridge."""
    for e in ((z0, z1) if along == 'z' else (x0, x1)):
        for a in (range(x0, x1 + 1) if along == 'z' else range(z0, z1 + 1)):
            for y in range(y0, y1 + 1):
                if y <= inside(a):
                    p = (a, y, e) if along == 'z' else (e, y, a)
                    mid = (x0 + x1) // 2 if along == 'z' else (z0 + z1) // 2
                    b.over(*p, beam(style) if a == mid else b.pick(style.up))


def roof(b, style, x0, z0, x1, z1, y, along='x', shape=None, over=1, deco=True):
    """Over a rectangle whose walls end at height `y`. Gives the height of its top."""
    shape0, kind, edge = style.roof
    shape = shape or shape0
    lo, hi = (x0, x1) if along == 'z' else (z0, z1)
    n = hi - lo + 1
    c0, c1 = ((z0, z1) if along == 'z' else (x0, x1))
    at = (lambda p, q: (p, q)) if along == 'z' else (lambda p, q: (q, p))
    up, down = ('east', 'west') if along == 'z' else ('south', 'north')
    ends = (c0 - over, c1 + over)
    mid = (lo + hi) / 2

    def course(k, yy, what):
        """One row on both slopes, `k` blocks in from the eaves."""
        for c in range(ends[0], ends[1] + 1):
            rim = c in ends
            for side, p in ((up, lo - 1 + k), (down, hi + 1 - k)):
                if (side == up and p > mid) or (side == down and p < mid):
                    continue
                x, z = at(p, c)
                b.set(x, yy, z, what(side, rim))

    if shape in ('gable', 'steep') and kind in ('hay',):
        shape = 'cone'
    if shape == 'gable':
        k = 0
        while lo - 1 + k <= mid:
            if lo - 1 + k == mid:
                course(k, y + k, lambda s, rim: slab(edge if rim else kind))
                # The ridge rests on whole blocks, or half a block of air shows from below.
                course(k, y + k - 1, lambda s, rim: full(edge if rim else kind))
            else:
                course(k, y + k, lambda s, rim: stairs(edge if rim else kind, s))
                if lo - 1 + k + 1 > hi + 1 - k - 1 and k:
                    course(k, y + k - 1, lambda s, rim: full(edge if rim else kind))
            k += 1
        top = y + k - 1
        fill_gable(b, style, lambda a: y + min(a - lo, hi - a), along, x0, x1, z0, z1, y + 1, top)
        hollow = lambda a: y + min(a - lo, hi - a)
    elif shape == 'steep':
        k, yy = 0, y - 1
        while lo - 1 + k <= mid:
            last = lo - 1 + k == mid
            if k == 0:
                course(0, yy, lambda s, rim: stairs(edge if rim else kind, s))
                yy += 1
            elif last:
                course(k, yy, lambda s, rim: full(edge if rim else kind))
                course(k, yy + 1, lambda s, rim: slab(edge if rim else kind))
                yy += 1
            else:
                course(k, yy, lambda s, rim: full(edge if rim else kind))
                course(k, yy + 1, lambda s, rim: stairs(edge if rim else kind, s))
                yy += 2
            k += 1
        top = yy
        hollow = lambda a: y - 1 + 2 * min(a - lo, hi - a)
        fill_gable(b, style, hollow, along, x0, x1, z0, z1, y + 1, top)
    elif shape == 'low':
        k = 0
        while lo - 1 + k <= mid:
            yy, t = y + k // 2, 'top' if k % 2 else 'bottom'
            course(k, yy, lambda s, rim: full(edge if rim else kind) if k == 1 else slab(edge if rim else kind, t) if not (lo - 1 + k == mid and t == 'bottom') else slab(edge if rim else kind))
            if t == 'bottom' and k:  # joins the half below
                course(k, yy - 1, lambda s, rim: full(edge if rim else kind))
            k += 1
        top = y + (k - 1) // 2
        hollow = lambda a: y - 1 + (min(a - lo, hi - a) + 1) // 2
        fill_gable(b, style, lambda a: hollow(a), along, x0, x1, z0, z1, y + 1, top)
    elif shape in ('hip', 'pagoda'):
        o = over + (1 if shape == 'pagoda' else 0)
        a0, a1, e0, e1 = x0 - o, x1 + o, z0 - o, z1 + o
        k, yy = 0, y - (1 if shape == 'pagoda' else 0)
        while True:
            X0, X1, Z0, Z1 = a0 + k, a1 - k, e0 + k, e1 - k
            if X0 > X1 or Z0 > Z1:
                break
            tip = X0 == X1 or Z0 == Z1
            for x in range(X0, X1 + 1):
                for z in range(Z0, Z1 + 1):
                    f = 'east' if x == X0 else 'west' if x == X1 else 'south' if z == Z0 else 'north' if z == Z1 else None
                    if x in (X0, X1) and z in (Z0, Z1) and not tip:
                        f = 'south' if z == Z0 else 'north'
                    if tip:
                        b.set(x, yy, z, slab(edge))
                        b.set(x, yy - 1, z, full(kind))
                    elif f:
                        b.set(x, yy, z, slab(kind) if shape == 'pagoda' and k == 0 else stairs(edge if k == 0 else kind, f))
                        if shape == 'pagoda' and k == 1:
                            b.set(x, yy, z, slab(kind, 'top'))
            if shape == 'pagoda' and k == 0:  # corners that turn up
                for x in (X0, X1):
                    for z in (Z0, Z1):
                        b.set(x, yy, z, full(kind))
                        b.set(x, yy + 1, z, slab(edge))
            if tip:
                break
            yy += 0 if shape == 'pagoda' and k == 0 else 1
            k += 1
        top = yy
        hollow = lambda a: y
        for x in range(x0 + 1, x1):
            for z in range(z0 + 1, z1):
                for h in range(y + 1, top):
                    d = min(x - x0, x1 - x, z - z0, z1 - z)
                    if h < y + d + (0 if shape == 'pagoda' else 1):
                        b.over(x, h, z, 'air')
        if deco and shape == 'pagoda' and min(x1 - x0, z1 - z0) >= 6:
            for x, z in ((a0, e0), (a1, e0), (a0, e1), (a1, e1)):
                b.set(x, yy_low(y), z, lamp('lantern', True)) if b.get(x, y - 1, z) == full(kind) else None
        return top
    elif shape == 'flat':
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                b.set(x, y, z, b.pick(style.found) if x in (x0, x1) or z in (z0, z1) else full(kind) if kind in ('sandstone',) else b.pick(style.wall))
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if x in (x0, x1) or z in (z0, z1):
                    corner = x in (x0, x1) and z in (z0, z1)
                    b.set(x, y + 1, z, b.pick(style.found) if corner or (x + z) % 2 else slab(kind))
                    if corner:
                        b.set(x, y + 2, z, slab(kind))
                else:
                    b.set(x, y + 1, z, 'air')
        for q in range(2, (x1 - x0) - 1, 2):  # the ends of the beams
            b.over(x0 + q, y - 1, z0 - 1, f'{style.wood}_button[face=wall,facing=north,powered=false]')
        if deco:
            r = b.r.random()
            if r < .35 and x1 - x0 >= 5 and z1 - z0 >= 5:  # a small dome
                cx, cz, q = (x0 + x1) // 2, (z0 + z1) // 2, min(x1 - x0, z1 - z0) / 2 - 1.2
                b.dome(cx, y + 1, cz, q, 'smooth_sandstone' if b.r.random() < .5 else 'waxed_oxidized_cut_copper', thick=1.4)
                b.set(cx, y + 1 + int(q) + 1, cz, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
            elif r < .8:  # shade
                c = b.r.choice(style.rugs)
                X0, X1, Z0, Z1 = x0 + 1, max(x0 + 3, x1 - 2), z0 + 1, max(z0 + 3, z1 - 2)
                for x in (X0, X1):
                    for z in (Z0, Z1):
                        b.box(x, y + 1, z, x, y + 2, z, fence(style))
                for x in range(X0, X1 + 1):
                    for z in range(Z0, Z1 + 1):
                        b.set(x, y + 3, z, f'{c}_wool' if (x - X0) % 2 == 0 else 'white_wool')
                b.set((X0 + X1) // 2, y + 1, (Z0 + Z1) // 2, f'{c}_carpet')
        return y + 1
    elif shape in ('cone', 'cap', 'dome'):
        cx, cz = (x0 + x1) // 2, (z0 + z1) // 2
        r = min(x1 - x0, z1 - z0) / 2 + .5
        if shape == 'cone':
            h = int(r * 1.35) + 1
            straw = style.straw if kind == 'hay' else full(kind)
            for k in range(h + 1):
                q = (r + 1.2) * (1 - k / (h + .4)) + .3
                for x in range(-int(q) - 1, int(q) + 2):
                    for z in range(-int(q) - 1, int(q) + 2):
                        d = math.hypot(x, z)
                        if d <= q and (d > q - 1.9 or q < 2.2):
                            b.set(cx + x, y + k, cz + z, straw)
                        elif d <= q and k:
                            b.over(cx + x, y + k, cz + z, 'air')
            b.set(cx, y + h + 1, cz, fence(style))
            return y + h + 1
        if shape == 'dome':
            b.dome(cx, y, cz, r + .4, full(kind), thick=1.5)
            return y + int(r) + 1
        # The cap of a mushroom: white dots, and gills below that shine a little.
        R, H = r + 1.9, max(3.2, r * .95)
        for x in range(-int(R) - 1, int(R) + 2):
            for z in range(-int(R) - 1, int(R) + 2):
                d = math.hypot(x, z) / R
                if d > 1:
                    continue
                t = H * math.sqrt(1 - d * d)
                for k in range(0, int(t) + 1):
                    rim = k > t - 1.35 or d > 1 - 1.25 / R
                    if rim:
                        spot = (math.sin(x * 1.3 + z * .4) + math.sin(z * 1.1 - x * .7 + 1)) > 1.1
                        b.set(cx + x, y + k, cz + z, 'mushroom_stem' if spot else kind)
                    elif k:
                        b.over(cx + x, y + k, cz + z, 'air')
                if r - .2 < d * R < R - 1.2:
                    b.set(cx + x, y, cz + z, 'shroomlight' if (x * 3 + z * 5) % 11 == 0 else 'mushroom_stem')
        return y + int(H)
    # Nothing but air between the slopes and the ceiling.
    for x in range(x0 + 1, x1):
        for z in range(z0 + 1, z1):
            for h in range(y + 1, top):
                a = x if along == 'z' else z
                if h <= hollow(a):
                    b.over(x, h, z, 'air')
    return top


def yy_low(y):
    return y - 2


# ================================================================ a house
class House:
    """`w` along the street, `d` away from it; its front wall is z = 0 and looks north."""

    def __init__(self, style, w, d, floors=1, seed=0, along=None, shape=None, door=None, tall=3, b=None, chimney=True, jetty=None):
        self.s, self.w, self.d, self.floors, self.tall = style, w, d, floors, tall
        b = self.b = b or Build(f'{style.id}{seed}')
        self.F = style.F
        self.round = style.foot == 'round'
        if self.round:  # a round one is as wide as it is deep, with a middle
            n = min(w, d)
            n = n if n % 2 else n - 1
            self.w = self.d = w = d = max(n, 7)
        self.door = w // 2 if door is None or self.round else door
        self.H = tall + 1
        self.used = set()
        self.jetty = (style.jetty if jetty is None else jetty) and floors > 1 and not self.round
        self.rects = [(0, 0, w - 1, d - 1)] + [(0, -1 if self.jetty else 0, w - 1, d - 1)] * (floors - 1)
        self.chim = None
        self.walls()
        self.top_y = self.F + self.H * floors
        x0, z0, x1, z1 = self.rects[-1]
        along = along or ('x' if x1 - x0 >= z1 - z0 else 'z')
        self.along = along
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if self.inside(x, z) is None:
                    continue
                edge = self.inside(x, z) == 0
                if edge:
                    b.set(x, self.top_y, z, beam(style, 'x' if z in (z0, z1) and not self.round else 'z') if not self.round else beam(style))
        self.peak = roof(b, style, x0, z0, x1, z1, self.top_y, along, shape)
        if floors > 1:
            self.flight()
        self.entry()
        if chimney and style.chimney and not self.round:
            self.stack()

    # ---- which cells
    def inside(self, x, z, level=None):
        """0: a wall, 1: in the room, None: outside."""
        x0, z0, x1, z1 = self.rects[-1 if level is None else level]
        if self.round:
            c = (self.w - 1) / 2
            r = self.w / 2
            d = math.hypot(x - c, z - c)
            if d > r - .1:
                return None
            return 0 if any(math.hypot(x + dx - c, z + dz - c) > r - .1 for dx, dz in SIDES.values()) else 1
        if not (x0 <= x <= x1 and z0 <= z <= z1):
            return None
        return 0 if x in (x0, x1) or z in (z0, z1) else 1

    def posts(self, x, z, level):
        x0, z0, x1, z1 = self.rects[level]
        if self.round:
            c = (self.w - 1) / 2
            a = math.atan2(z - c, x - c) / math.tau * 8
            return abs(a - round(a)) < .12 and round(a) % 2 == 1
        if x in (x0, x1) and z in (z0, z1):
            return True
        for v, lo, hi, on in ((x, x0, x1, z in (z0, z1)), (z, z0, z1, x in (x0, x1))):
            if on:
                n = hi - lo
                bays = max(1, round(n / 4))
                if any(v == lo + round(n * k / bays) for k in range(1, bays)):
                    return abs(v - self.door) > 0 or z != z0 or level > 0
        return False

    def walls(self):
        b, s = self.b, self.s
        for l in range(self.floors):
            f = self.F + l * self.H
            x0, z0, x1, z1 = self.rects[l]
            for x in range(x0, x1 + 1):
                for z in range(z0, z1 + 1):
                    kind = self.inside(x, z, l)
                    if kind is None:
                        continue
                    if kind == 0:
                        on_x = z in (z0, z1)
                        b.set(x, f, z, b.pick(s.found) if l == 0 and not (s.F >= 3) else beam(s, 'x' if on_x else 'z') if not self.round else beam(s))
                        post = self.posts(x, z, l)
                        for y in range(f + 1, f + self.H):
                            low = l == 0 and y == f + 1 and s.F < 3 and not self.round and s.id not in ('petalbrook', 'capholm')
                            b.set(x, y, z, beam(s) if post else b.pick(s.found) if low else b.pick(s.wall if l == 0 else s.up))
                    else:
                        b.set(x, f, z, b.pick(s.floor))
                        for y in range(f + 1, f + self.H):
                            b.set(x, y, z, 'air')
            if l and self.jetty:  # what carries the part that hangs over
                for x in range(x0, x1 + 1):
                    b.set(x, f, z0, beam(s, 'x'))
                    if self.posts(x, 0, 0):
                        b.set(x, f - 1, z0, stairs(s.wood, 'south', 'top'))
            self.windows(l)
        if self.F >= 3:
            self.stilts()
        elif self.F:
            x0, z0, x1, z1 = self.rects[0]
            for x in range(x0, x1 + 1):
                for z in range(z0, z1 + 1):
                    if self.inside(x, z, 0) is not None:
                        b.box(x, 0, z, x, self.F - 1, z, b.pick(s.found) if self.inside(x, z, 0) == 0 or not s.wet else s.floor)
                        if self.inside(x, z, 0) == 0:
                            for y in range(self.F):
                                b.set(x, y, z, b.pick(s.found))

    def stilts(self):
        b, s = self.b, self.s
        x0, z0, x1, z1 = self.rects[0]
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if self.inside(x, z, 0) is None:
                    continue
                for y in range(1, self.F):
                    b.set(x, y, z, 'air')
                near = (x - x0) % 4 == 0 or x == x1
                if near and ((z - z0) % 4 == 0 or z == z1) and self.inside(x, z, 0) is not None:
                    b.box(x, -7 if s.wet else 0, z, x, self.F - 1, z, beam(s))

    def windows(self, l):
        b, s = self.b, self.s
        f = self.F + l * self.H
        x0, z0, x1, z1 = self.rects[l]
        sides = {'north': [(x, z0) for x in range(x0 + 1, x1)], 'south': [(x, z1) for x in range(x0 + 1, x1)], 'west': [(x0, z) for z in range(z0 + 1, z1)], 'east': [(x1, z) for z in range(z0 + 1, z1)]}
        self.panes = getattr(self, 'panes', {})
        if self.round:
            c = (self.w - 1) // 2
            for f_, (x, z) in {'west': (0, c), 'east': (self.w - 1, c), 'south': (c, self.d - 1)}.items():
                for y in (f + 2,):
                    b.set(x, y, z, s.glass)
                self.panes[l, x, z] = f_
            return
        for face, cells in sides.items():
            run = []
            for p in cells + [None]:
                if p and not self.posts(*p, l) and not (l == 0 and face == 'north' and abs(p[0] - self.door) <= 1):
                    run.append(p)
                    continue
                if len(run) >= 2 or run and len(cells) <= 5:
                    n = len(run)
                    at = [run[n // 2]] if n % 2 else [run[n // 2 - 1], run[n // 2]]
                    for x, z in at:
                        b.set(x, f + 2, z, s.glass)
                        if self.tall > 3:
                            b.set(x, f + 3, z, s.glass)
                        self.panes[l, x, z] = face
                    dx, dz = SIDES[face]
                    a, e = at[0], at[-1]
                    if s.shutter and n >= len(at) + 2:
                        ax, az = (1, 0) if dx == 0 else (0, 1)
                        for x, z in ((a[0] - ax, a[1] - az), (e[0] + ax, e[1] + az)):
                            b.set(x + dx, f + 2, z + dz, trapdoor(s.wood, face, 'bottom', True))
                    if s.pots and face == 'north' and b.r.random() < .75 and not (l and False):
                        for x, z in at:
                            b.set(x + dx, f + 1, z + dz, trapdoor(s.wood, face, 'top', False))
                            b.set(x + dx, f + 2, z + dz, pot(b, s))
                run = []

    # ---- the door, and what is before it
    def entry(self):
        b, s, x, f = self.b, self.s, self.door, self.F
        c = self.w // 2
        b.gate(x, f + 1, 0, 'south', s.wood)
        for h in (1, 2):
            b.set(x, f + h, 1, 'air')
        self.used |= {(0, x, 1), (0, x, 2)}
        self.front = -1
        if f == 1:
            b.set(x, 1, -1, stairs(s.wood if s.wet or s.id == 'claimstake' else kind_of(s), 'south'))
            b.set(x, 0, -1, b.pick(s.found))
        porch = s.porch if not (self.round and s.porch == 'awning') else None
        if porch in ('awning', 'porch') and not self.jetty and self.floors > 1:
            for k in range(-3, 4):  # no flower boxes right over its roof
                for h in (5, 6):
                    b.b.pop((x + k, f + h, -1), None)
        if porch == 'awning' and not self.jetty:
            for k in (-1, 0, 1):
                b.set(x + k, f + 3, -1, stairs(s.roof[1] if s.roof[1] not in ('hay', 'red_mushroom_block') else s.wood, 'south'))
        elif porch == 'porch' and self.w >= 7:
            for k in range(-2, 3):
                for z in (-1, -2):
                    b.set(x + k, 1, z, s.wood + '_slab[type=bottom,waterlogged=false]') if k or z == -2 else None
                    b.over(x + k, 0, z, b.pick(s.found))
            b.set(x, 1, -1, s.wood + '_slab[type=top,waterlogged=false]')
            b.set(x, 1, -2, s.wood + '_slab[type=bottom,waterlogged=false]')
            for k in (-2, 2):
                b.set(x + k, 1, -2, full(s.wood))
                b.box(x + k, 2, -2, x + k, f + 3, -2, fence(s))
            for k in range(-3, 4):
                b.set(x + k, f + 3 + (0 if abs(k) < 3 else 0), -2, full(s.roof[1]) if abs(k) == 2 else slab(s.roof[1], 'top'))
                b.set(x + k, f + 4, -1, slab(s.roof[1]))
                b.set(x + k, f + 3, -1, slab(s.roof[1], 'top')) if abs(k) == 3 else None
            self.front = -2
        elif porch == 'deck':
            y0 = f
            for q in range(-1, self.w + 1):
                for z in (-1, -2):
                    b.set(q, y0, z, slab(s.wood, 'top') if s.F >= 3 else full(s.wood))
                    for h in range(1, 4):
                        b.over(q, y0 + h, z, 'air')
                    if s.F < 3:
                        b.set(q, 0, z, full(s.wood))
            for q in range(-1, self.w + 1):
                if abs(q - x) > 0:
                    b.set(q, y0 + 1, -2, fence(s))
            for q in (-1, self.w):
                b.set(q, y0 + 1, -1, fence(s))
                b.box(q, (-7 if s.wet else 0) if s.F >= 3 else 0, -2, q, y0 - 1, -2, beam(s))
                b.set(q, y0, -2, full(s.wood))
                b.set(q, y0 + 2, -2, lamp(s.lamp))
            for k in range(f):  # down to the street
                b.set(x, f - k, -3 - k, stairs(s.wood, 'south'))
                for y in range((-7 if s.wet else 0), f - k):
                    b.set(x, y, -3 - k, beam(s) if y > 0 or s.wet else beam(s))
                for h in (1, 2, 3):
                    b.over(x, f - k + h, -3 - k, 'air')
            self.front = -2 - f

    def stack(self):
        """A chimney on the back wall, with a fire in the room below it."""
        b, s = self.b, self.s
        x0, z0, x1, z1 = self.rects[-1]
        x = x0 + 2 if self.w >= 7 else x0 + 1
        if self.posts(x, z1, 0) or (0, x, z1) in self.panes:
            x = next((q for q in range(x0 + 1, x1) if not self.posts(q, z1, 0) and (0, q, z1) not in self.panes), x)
        top = self.peak + 1 if self.along == 'z' else min(self.peak + 1, self.top_y + 6)
        brick = {'bricks': 5, 'granite': 1} if s.id in ('oakstead', 'amberfield') else 'stone_bricks' if s.id not in ('duskmere',) else 'deepslate_bricks'
        for y in range(0, top + 1):
            b.set(x, y, z1 + 1, b.pick(brick))
        for q in (x - 1, x + 1):
            for y in range(0, self.F + 3):
                b.over(q, y, z1 + 1, b.pick(brick))
            b.over(q, self.F + 3, z1 + 1, stairs('brick' if isinstance(brick, dict) else brick[:-1], 'east' if q < x else 'west'))
        b.set(x, top + 1, z1 + 1, fire())
        # The hearth itself is set into the wall.
        b.set(x, self.F + 1, z1, fire('campfire'))
        b.set(x, self.F + 2, z1, 'iron_bars[east=true,north=false,south=false,waterlogged=false,west=true]')
        b.set(x, self.F, z1, 'bricks')
        self.chim = x
        self.used.add((0, x, z1 - 1))

    # ---- going up
    def flight(self):
        """Stairs along the west wall from the front to the back, on every floor but the last."""
        b, s = self.b, self.s
        for l in range(self.floors - 1):
            f = self.F + l * self.H
            if self.round:
                c = (self.w - 1) // 2
                back = self.d - 2
                for y in range(f + 1, f + self.H + 1):
                    b.set(c, y, back, 'ladder[facing=north,waterlogged=false]')
                    b.set(c, y, back + 1, beam(s))
                self.used |= {(l, c, back), (l, c, back - 1), (l + 1, c, back), (l + 1, c, back - 1)}
                continue
            x, z = (1, 1) if l % 2 == 0 else (self.w - 2, 1)
            for k in range(self.H):
                b.set(x, f + 1 + k, z + k, stairs(s.wood, 'south'))
                for y in range(f + 1, f + 1 + k):
                    b.set(x, y, z + k, full(s.wood))
                for y in range(f + 2 + k, f + self.H + 4):
                    if y != f + self.H or k < self.H - 1:
                        b.set(x, y, z + k, 'air')
                self.used |= {(l, x, z + k), (l + 1, x, z + k)}
            self.used |= {(l, x + (1 if x == 1 else -1), z), (l + 1, x, z + self.H), (l + 1, x + (1 if x == 1 else -1), z + self.H)}
            q = x + (1 if x == 1 else -1)
            for k in range(self.H - 1):
                b.set(q, f + self.H + 1, z + k, fence(s))
                self.used.add((l + 1, q, z + k))
            z0 = self.rects[l + 1][1]
            if z0 + 1 < z:  # beside the stairs, where the room hangs over
                b.set(x, f + self.H + 1, z - 1, 'air')
                b.set(x, f + self.H + 1, z - 1, fence(s))
                self.used |= {(l + 1, x, z - 1), (l + 1, q, z - 1)}

    # ---- furniture
    def cells(self, level):
        """The free cells along the walls: x, z and the way into the room."""
        x0, z0, x1, z1 = self.rects[level]
        out = []
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if self.inside(x, z, level) != 1 or (level, x, z) in self.used:
                    continue
                for face, (dx, dz) in SIDES.items():
                    if self.inside(x + dx, z + dz, level) == 0:
                        out.append((x, z, BACK[face]))
                        break
        self.b.r.shuffle(out)
        # First where no window is.
        out.sort(key=lambda c: any((level, c[0] + dx, c[1] + dz) in self.panes for dx, dz in SIDES.values()))
        return out

    def take(self, level, *cells):
        self.used |= {(level, x, z) for x, z in cells}

    def put(self, level, what, data=None, high=None, on=None):
        """Something against a wall, looking into the room. `what` may hold {f}."""
        for x, z, f in self.cells(level):
            y = self.F + level * self.H + 1
            if not self.b.free(x, y, z):
                continue
            window = any((level, x + dx, z + dz) in self.panes for dx, dz in SIDES.values())
            if high and window:
                continue
            self.b.set(x, y, z, what.format(f=f), dict(data) if data else None)
            if on:
                self.b.set(x, y + 1, z, on.format(f=f))
            if high:
                self.b.set(x, y + 1, z, high.format(f=f))
            self.take(level, (x, z))
            return x, z, f
        return None

    def bed(self, level):
        b = self.b
        y = self.F + level * self.H + 1
        free = {(x, z) for x, z, _ in self.cells(level)}
        for x, z, f in self.cells(level):
            for face, (dx, dz) in SIDES.items():
                q = (x + dx, z + dz)
                if q in free and q != (x, z) and b.free(x, y, z) and b.free(q[0], y, q[1]):
                    b.bed(x, y, z, face, b.r.choice(self.s.beds))
                    self.take(level, (x, z), q)
                    return True
        return False

    def chest(self, level, table):
        c = self.put(level, 'chest[facing={f},type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/{table}'})
        if c:
            for h in range(2, 3):
                self.b.set(c[0], self.F + level * self.H + h, c[1], 'air')
        return c

    def light(self, level):
        """Lamps under the ceiling."""
        b, s = self.b, self.s
        x0, z0, x1, z1 = self.rects[level]
        y = self.F + level * self.H + self.H - 1
        top = level == self.floors - 1
        nx, nz = max(1, round((x1 - x0) / 7)), max(1, round((z1 - z0) / 7))
        for i in range(nx):
            for k in range(nz):
                x, z = x0 + round((x1 - x0) * (i + .5) / nx), z0 + round((z1 - z0) * (k + .5) / nz)
                if not b.free(x, y, z):
                    continue
                h = 1
                while b.free(x, y + h, z) and h < 14:
                    h += 1
                if h >= 14:
                    continue
                y0 = max(y, y + h - 5) if h > 5 else y
                if y + h - y0 < 1:
                    continue
                b.set(x, y + h, z, b.get(x, y + h, z).replace('type=top', 'type=double'))
                b.set(x, y0, z, lamp(s.lamp, True))
                for q in range(y0 + 1, y + h):
                    b.set(x, q, z, CHAIN)

    def rug(self, level):
        b = self.b
        y = self.F + level * self.H + 1
        x0, z0, x1, z1 = self.rects[level]
        c = b.r.choice(self.s.rugs)
        m = b.r.choice(self.s.rugs)
        for x in range(x0 + 3, x1 - 2):
            for z in range(z0 + 3, z1 - 2):
                if (level, x, z) not in self.used and self.inside(x, z, level) == 1:
                    b.over(x, y, z, f'{c if (x + z) % 2 else m}_carpet')

    def table(self, level, chairs=True):
        b, s = self.b, self.s
        y = self.F + level * self.H + 1
        x0, z0, x1, z1 = self.rects[level]
        cx, cz = (x0 + x1) // 2, (z0 + z1) // 2 + 1
        if any((level, cx + i, cz) in self.used or not b.free(cx + i, y, cz) or self.inside(cx + i, cz, level) != 1 for i in (-1, 0, 1)):
            return False
        b.set(cx, y, cz, fence(s))
        b.set(cx, y + 1, cz, f'{b.r.choice(s.rugs)}_carpet')
        if chairs:
            for i, f in ((-1, 'west'), (1, 'east')):
                b.set(cx + i, y, cz, stairs(s.wood, f))
        self.take(level, (cx - 1, cz), (cx, cz), (cx + 1, cz))
        return True

    def cosy(self, level, n=3):
        """Things that make a room look lived in."""
        b, s = self.b, self.s
        what = [('bookshelf', None), ('decorated_pot[cracked=false,facing={f},waterlogged=false]', None), (full(s.wood), pot(b, s)), ('furnace[facing={f},lit=false]', None), ('crafting_table', None), (slab(s.wood, 'top'), candle(b.r.randint(1, 3))), (slab(s.wood, 'top'), pot(b, s)),
                (st(f'{s.wood}_stairs', facing='{b}', half='bottom', shape='straight', waterlogged=False), None)]
        b.r.shuffle(what)
        for w, on in what[:n]:
            for x, z, f in self.cells(level):
                y = self.F + level * self.H + 1
                if b.free(x, y, z) and (not on or b.free(x, y + 1, z)):
                    data = {'id': 'minecraft:furnace'} if w.startswith('furnace') else {'id': 'minecraft:decorated_pot'} if w.startswith('decorated') else None
                    b.set(x, y, z, w.replace('{f}', f).replace('{b}', BACK[f]), data)
                    if on:
                        b.set(x, y + 1, z, on)
                    self.take(level, (x, z))
                    break

    def spot(self, level=0):
        """Where the next one can stand: the first in the middle of the room, everybody else as far from the others as
        it allows."""
        x0, z0, x1, z1 = self.rects[level]
        y = self.F + level * self.H + 1
        self.stood = getattr(self, 'stood', [])
        others = [(x, z) for l, x, z in self.stood if l == level]
        # Only where one gets to from the door.
        room = [(x, z) for x, h, z in walk(self.b.b, (self.door, self.F + 1, 1)) if h == y and self.inside(x, z, level) == 1 and (x, z) not in others]
        if not room:
            return self.door, self.F + 1, 1
        x, z = min(room, key=lambda c: (-min((math.dist(c, q) for q in others), default=0), abs(c[0] - (x0 + x1) / 2) + abs(c[1] - (z0 + z1) / 2), c))
        self.stood.append((level, x, z))
        return x, y, z

    def people(self, *who):
        """(look, trade) of everybody who lives here."""
        for look, job in who:
            self.b.person(*self.spot(0), look, job)

    # ---- the plot
    def plot(self, side=(1, 1), front=2, back=1, garden=True):
        """The ground round the house, a path to the street, and the joint that hangs it there."""
        b, s, x = self.b, self.s, self.door
        lo, hi = b.size()
        X0, X1, Z1 = min(lo[0], -side[0]), max(hi[0], self.w - 1 + side[1]), max(hi[2], self.d - 1 + back)
        Z0 = min(self.front - front, lo[2])
        self.finish_plot(X0, Z0, X1, Z1, x, garden)
        return b

    def finish_plot(self, X0, Z0, X1, Z1, x, garden=True):
        b, s = self.b, self.s
        if not s.wet:
            b.ground(X0, Z0, X1, Z1, s.soil, clear=4)
        for z in range(Z0, 0):
            if s.wet:
                b.over(x, 0, z, b.pick(s.path))
                for q in (x - 1, x + 1):
                    if z < self.front:
                        b.over(q, 0, z, b.pick(s.path))
            elif b.free(x, 1, z) and z < 0:
                b.set(x, 0, z, b.pick(s.path))
        if garden and not s.wet:
            self.garden(X0, Z0, X1, Z1, x)
        b.joint(x, 1, Z0, 'north', 'plot', 'plot', None, b.get(x, 1, Z0) or 'air')

    def garden(self, X0, Z0, X1, Z1, x):
        b, s = self.b, self.s
        soil = s.soil.split('[')[0]
        for q in range(X0, X1 + 1):
            for z in range(Z0, Z1 + 1):
                if b.get(q, 0, z) != s.soil or not b.free(q, 1, z) or abs(q - x) <= 0 and z < 0:
                    continue
                r = b.r.random()
                wall = any(b.get(q + dx, 1, z + dz) not in (None, 'air') for dx, dz in SIDES.values()) and not self.inside(q, z, 0) == 1
                if s.flowers and r < (.3 if wall else .06):
                    f = flower(b, s)
                    b.set(q, 1, z, 'fern' if f == 'fern' and soil == 'grass_block' else f)
                elif soil == 'grass_block' and r < .45:
                    b.set(q, 1, z, 'short_grass')
        # A lamp beside the path, or a hedge.
        for q in (x - 1, x + 1):
            if Z0 <= -3 and b.get(q, 0, Z0 + 1) == s.soil:
                b.set(q, 1, Z0 + 1, fence(s))
                if q > x:
                    b.set(q, 2, Z0 + 1, lamp(s.lamp))
                else:
                    b.set(q, 1, Z0 + 1, leaves(s.bush))


def kind_of(s):
    """Stairs of what the foundation is made of."""
    f = s.found if isinstance(s.found, str) else max(s.found, key=s.found.get)
    f = f.split('[')[0]
    back = {v: k for k, v in __import__('base').FULL.items()}
    f = back.get(f, f)
    return f if f in ('cobblestone', 'stone_brick', 'brick', 'granite', 'red_sandstone', 'polished_deepslate', 'cobbled_deepslate', 'polished_tuff', 'tuff_brick', 'mossy_cobblestone') else s.wood
