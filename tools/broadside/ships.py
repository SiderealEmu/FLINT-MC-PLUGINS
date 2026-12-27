#!/usr/bin/env python3
"""Draws the ships of Broadside (plugins/broadside/assets/ships/*.txt).

    python3 tools/broadside/ships.py          makes the files, and says how each floats
    python3 tools/broadside/ships.py <dir>    also puts a picture of each there (from the side, and from above)

A ship looks north (-z). Layer 0 is her bottom, 1 and 2 the hold, 3 the deck, 4 the bulwark. Places in the files count
from the middle of the ship on layer 0, which is what she turns round. Nothing below the deck may be a stair, a slab or
anything else that lets water through, and she must have less than 600 blocks that can be seen: Bedrock moves larger ones
in jerks.
"""
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '../../plugins/broadside/assets/ships')
SIDES = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))
CANVAS = 'tidewright:canvas'


def log(w, axis='y'): return f'minecraft:stripped_{w}_log[axis={axis}]'
def planks(w): return f'minecraft:{w}_planks'


class Ship:
    def __init__(self, name, widths, bottom, side, wale, deck, rail, mast):
        self.name, self.w, self.b, self.spots = name, widths, {}, []
        self.L, self.mast = len(widths), mast
        self.shape = {(x, z) for z, w in enumerate(widths) for x in range(-w, w + 1)}
        self.ring = {(x, z) for x, z in self.shape if any(n not in self.shape for n in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)))}
        self.inner = self.shape - self.ring
        self.rail = rail
        for x, z in self.shape:
            if (x, z) in self.inner or widths[z] >= 3:
                self.b[x, 0, z] = bottom
        for x, z in self.ring:
            self.b[x, 1, z], self.b[x, 2, z] = bottom, side
        for x, z in self.shape:
            self.b[x, 3, z] = wale if (x, z) in self.ring else deck
        for x, z in self.ring:
            self.b[x, 4, z] = rail

    def put(self, block, *places):
        for p in places:
            if block:
                self.b[p] = block
            else:
                self.b.pop(p, None)

    def spot(self, role, x, y, z):
        self.spots.append((role, x, y, z))

    def hatchway(self, x, z, block):
        """A way down: open to the sky, with steps that go up aft."""
        self.put(None, (x, 3, z), (x, 3, z + 1), (x, 3, z + 2))
        self.put(block, (x, 1, z + 1), (x, 1, z + 2), (x, 2, z + 2))

    def ladder(self, z, block):
        """Steps up her sides, from the water to a gap in the bulwark."""
        for e in (1, -1):
            w = self.w[z]
            assert self.w[z + 1] == self.w[z + 2] == self.w[z + 3] == w
            self.put(block, (e * (w + 1), 1, z), (e * (w + 1), 2, z + 1), (e * (w + 1), 3, z + 2))
            self.put(None, (e * w, 4, z + 2), (e * w, 4, z + 3))

    def cannon(self, z, both=True):
        for e in (1, -1) if both else (1,):
            w = self.w[z]
            self.put(f'powderkeg:cannon[bare=false,facing={"west" if e > 0 else "east"}]', (e * (w - 1), 4, z))
            self.put(None, (e * w, 4, z))

    def swivel(self, x, y, z, way):
        self.put(f'powderkeg:swivel_gun[bare=false,facing={dict(east="west", west="east", north="south", south="north")[way]}]', (x, y, z))

    def bowsprit(self, y, n):
        self.put(log(self.mast, 'z'), *((0, y, z) for z in range(-n, 1)))

    def square(self, z, top, sails, colour=CANVAS, y0=4):
        """A mast with square sails: (half its width, lowest row, highest row) each, with a yard over it."""
        self.put(log(self.mast), *((0, y, z) for y in range(y0, top + 1)))
        for w, lo, hi in sails:
            self.put(colour, *((x, y, z - 1) for x in range(-w, w + 1) for y in range(lo, hi + 1)))
            self.put(log(self.mast, 'x'), *((x, hi + 1, z - 1) for x in range(-w - 1, w + 2)))

    def gaff(self, z, top, long, lo, colour=CANVAS, y0=4):
        """A mast with a sail along the keel, higher at its after end."""
        self.put(log(self.mast), *((0, y, z) for y in range(y0, top + 1)))
        self.put(log(self.mast, 'z'), *((0, lo - 1, z + i) for i in range(1, long + 1)))
        for i in range(1, long + 1):
            hi = top - 2 + (i > long // 2)
            self.put(colour, *((0, y, z + i) for y in range(lo, hi + 1)))

    def jib(self, z, y, n, colour=CANVAS):
        """A three-cornered sail from the bowsprit to the mast at z."""
        for i in range(n):
            self.put(colour, *((0, y + k, z - 1 - i) for k in range(n - i)))

    def castle(self, z0, side, deck, rail, glass, chest=True):
        """A cabin under a quarterdeck, from z0 to the stern, with steps up on her left."""
        for x, z in self.shape:
            if z < z0:
                continue
            wall = (x, z) in self.ring or z == z0
            for y in (4, 5):
                if wall:
                    self.put(side, (x, y, z))
                else:
                    self.b.pop((x, y, z), None)
            self.put(deck, (x, 6, z))
            if (x, z) in self.ring:
                self.put(rail, (x, 7, z))  # (None: no railing)
        w = self.w[z0]
        self.put(None, (0, 4, z0), (0, 5, z0))
        self.put(None, (-(w - 1), 7, z0))
        self.put(side, (-(w - 1), 4, z0 - 2), (-(w - 1), 4, z0 - 1), (-(w - 1), 5, z0 - 1))
        last = self.L - 1
        for x in range(-self.w[last] + 1, self.w[last]):
            self.put(glass, (x, 5, last))
        for e in (1, -1):
            self.put(glass, (e * w, 5, z0 + 2))

    # ----

    def middle(self):
        return (0, 0, self.L // 2)

    def write(self):
        mx, my, mz = self.middle()
        pal, lines = [], []
        for (x, y, z), s in sorted(self.b.items(), key=lambda i: (i[0][1], i[0][2], i[0][0])):
            if s not in pal:
                pal.append(s)
            lines.append(f'{x - mx} {y - my} {z - mz} {pal.index(s)}')
        spots = [f'{r} {x - mx} {y - my} {z - mz}' for r, x, y, z in self.spots]
        with open(os.path.join(OUT, self.name + '.txt'), 'w') as f:
            f.write(f'floats {self.floats()[0]:.2f}\n' + ''.join(f'= {s}\n' for s in pal) + ''.join(f'@ {s}\n' for s in spots) + '\n'.join(lines) + '\n')

    # As Tidewright reckons it (blocks.rs and sea.rs there), near enough.
    def floats(self):
        def tight(s): return not any(w in s for w in ('fence', 'lantern', 'helm', 'chest[', 'chain', 'slab', 'door', 'rudder', 'cobweb', 'stairs', 'carpet'))
        def weight(s): return .15 if 'canvas' in s or '_wool' in s else .3 if 'rudder' in s else .8 if 'glass' in s else .6 if tight(s) or 'helm' in s else .25
        weighs = sum(weight(s) for s in self.b.values())
        layers = {}
        for (x, y, z), s in self.b.items():
            layers[y] = layers.get(y, 0) + (1 if tight(s) else .25)
        for x, z in self.inner:
            for y in (1, 2):
                if (x, y, z) not in self.b or not tight(self.b[x, y, z]):
                    layers[y] = layers.get(y, 0) + 1
        up, left = -.5, weighs
        for y in sorted(layers):
            if left <= layers[y]:
                return y - .5 + left / layers[y], weighs, layers
            left -= layers[y]
        return 99, weighs, layers

    def check(self):
        assert sum('tidewright:helm' in s for s in self.b.values()) == 1, self.name
        helm = next(p for p, s in self.b.items() if 'tidewright:helm' in s)
        seen, todo = {helm}, [helm]
        while todo:
            p = todo.pop()
            for d in SIDES:
                n = tuple(a + b for a, b in zip(p, d))
                if n in self.b and n not in seen:
                    seen.add(n); todo.append(n)
        loose = set(self.b) - seen
        assert not loose, (self.name, sorted(loose)[:5])
        shown = [p for p in self.b if any(tuple(a + b for a, b in zip(p, d)) not in self.b for d in SIDES)]
        assert len(shown) < 600, (self.name, len(shown))
        for r, x, y, z in self.spots:
            assert (x, y, z) not in self.b and (x, y + 1, z) not in self.b, (self.name, r, x, y, z, 'stands in something')
            assert (x, y - 1, z) in self.b, (self.name, r, x, y, z, 'stands on nothing')
        up = self.floats()[0]
        roles = [s[0] for s in self.spots]
        print(f'{self.name:10} {len(self.b)} blocks, {len(shown)} seen, {self.L} long; the sea comes to layer {up:.2f}; crew {len(roles)}; guns {sum("powderkeg" in s for s in self.b.values())}; sail {sum("canvas" in s for s in self.b.values())}')
        assert 1.0 < up < 2.6, (self.name, up)


HELM = 'tidewright:helm[facing=south]'
BARREL = 'minecraft:barrel[facing=up,open=false]'
LAMP = 'minecraft:lantern[hanging=false,waterlogged=false]'
SOUL = 'minecraft:soul_lantern[hanging=false,waterlogged=false]'
RUDDER = 'tidewright:rudder[facing=north]'
GLASS = 'minecraft:glass'
def chest(f): return f'minecraft:chest[facing={f},type=single,waterlogged=false]'


def cutter():
    """The navy's patrol: small and quick, with swivel guns."""
    s = Ship('cutter', [0, 1, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2], planks('spruce'), planks('spruce'), planks('birch'), planks('oak'), planks('dark_oak'), 'spruce')
    s.bowsprit(4, 4)
    s.gaff(6, 15, 7, 7); s.jib(5, 5, 6)
    s.put(log('spruce'), (0, 16, 6), (0, 17, 6)); s.put('tidewright:blue_canvas', (0, 17, 7), (0, 17, 8), (0, 16, 8)); s.put(CANVAS, (0, 16, 7))
    s.hatchway(0, 8, planks('spruce'))
    s.put(BARREL, (1, 1, 5), (-1, 1, 5)); s.put(chest('south'), (0, 1, 4))
    s.put(HELM, (0, 4, 13)); s.put(RUDDER, (0, 1, 17), (0, 2, 17))
    s.swivel(3, 5, 8, 'east'); s.swivel(-3, 5, 8, 'west'); s.swivel(1, 5, 1, 'north')
    s.put(LAMP, (2, 5, 16), (-2, 5, 16))
    s.ladder(9, planks('spruce'))
    for r in (('helm', 0, 4, 14), ('captain', 1, 4, 14), ('gunner', 2, 4, 8), ('shot', -2, 4, 7), ('hand', 1, 4, 4)):
        s.spot(*r)
    return s


def trader():
    """Broad and slow, full of goods."""
    s = Ship('trader', [0, 1, 2] + [3] * 15 + [2], planks('spruce'), planks('oak'), planks('acacia'), planks('spruce'), planks('oak'), 'oak')
    s.bowsprit(4, 3)
    s.castle(14, planks('oak'), planks('spruce'), None, GLASS)
    s.square(7, 14, [(3, 8, 11)])
    s.put('tidewright:red_canvas', *((x, y, 6) for x in (-2, 2) for y in range(8, 12)))
    s.jib(6, 5, 5)
    s.put('tidewright:red_canvas', (0, 14, 8), (0, 14, 9), (0, 13, 8)); s.put(CANVAS, (0, 13, 9))
    s.hatchway(0, 9, planks('spruce'))
    s.put(BARREL, (1, 1, 4), (-1, 1, 4), (2, 1, 13), (-2, 1, 13), (2, 2, 13), (2, 4, 12), (-2, 4, 4))
    s.put(chest('south'), (0, 1, 3)); s.put(chest('north'), (1, 4, 17)); s.put(chest('west'), (2, 1, 8))
    s.put(HELM, (0, 7, 15)); s.put(RUDDER, (0, 1, 19), (0, 2, 19))
    s.cannon(6); s.put(LAMP, (2, 7, 18), (-2, 7, 18))
    s.ladder(8, planks('oak'))
    for r in (('helm', 0, 7, 16), ('captain', 2, 7, 15), ('gunner', 1, 4, 5), ('gunner', -1, 4, 7), ('shot', 1, 4, 3), ('hand', 1, 4, 12)):
        s.spot(*r)
    return s


def brig():
    """The navy's: two guns on each side."""
    s = Ship('brig', [0, 1, 2] + [3] * 17 + [2], planks('dark_oak'), planks('spruce'), planks('birch'), planks('oak'), planks('dark_oak'), 'spruce')
    s.bowsprit(4, 3)
    s.castle(16, planks('spruce'), planks('oak'), 'minecraft:dark_oak_fence', GLASS)
    s.square(4, 13, [(2, 7, 10)]); s.square(11, 16, [(3, 8, 11), (2, 13, 14)])
    s.put('tidewright:blue_canvas', (0, 16, 12), (0, 16, 13), (0, 15, 13)); s.put(CANVAS, (0, 15, 12))
    s.hatchway(0, 12, planks('spruce'))
    s.put(BARREL, (1, 1, 4), (-1, 1, 4)); s.put(chest('south'), (0, 1, 3)); s.put(chest('north'), (1, 4, 19))
    s.put(HELM, (0, 7, 17)); s.put(RUDDER, (0, 1, 21), (0, 2, 21))
    s.cannon(6); s.cannon(8)
    s.swivel(1, 5, 1, 'north')
    s.put(LAMP, (2, 8, 20), (-2, 8, 20))
    s.ladder(9, planks('spruce'))
    for r in (('helm', 0, 7, 18), ('captain', 2, 7, 17), ('gunner', 1, 4, 7), ('gunner', -1, 4, 7), ('shot', -2, 7, 19), ('shot', 1, 4, 3), ('shot', -1, 4, 13), ('hand', 1, 4, 10)):
        s.spot(*r)
    return s


def black(name, widths):
    return Ship(name, widths, planks('dark_oak'), planks('dark_oak'), 'minecraft:stripped_dark_oak_log[axis=z]', planks('mangrove'), planks('dark_oak'), 'dark_oak')


BONE = 'minecraft:bone_block[axis=y]'
BLACK = 'tidewright:black_canvas'


def tears(s, *places):
    """Holes in a sail, where they leave the rest of it in one piece."""
    for p in places:
        assert 'canvas' in s.b.get(p, ''), (s.name, p)
        s.put(None, p)


def raider():
    """The dead's: one mast, one gun on each side."""
    s = black('raider', [0, 1, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2])
    s.bowsprit(4, 4); s.put(BONE, (0, 5, 0), (0, 3, -1))
    s.gaff(5, 15, 8, 7, BLACK); s.jib(4, 5, 5, BLACK)
    tears(s, (0, 9, 9), (0, 10, 9), (0, 7, 13), (0, 12, 11), (0, 11, 7))
    s.put(log('dark_oak'), (0, 16, 5)); s.put(BLACK, (0, 16, 6), (0, 16, 7)); s.put(BONE, (0, 17, 5))
    s.hatchway(0, 6, planks('dark_oak'))
    s.put(BARREL, (1, 1, 5), (-1, 1, 9)); s.put(chest('south'), (0, 1, 4))
    s.put(HELM, (0, 4, 14)); s.put(RUDDER, (0, 1, 17), (0, 2, 17))
    s.cannon(9); s.swivel(1, 5, 1, 'north')
    s.put(SOUL, (2, 5, 16), (-2, 5, 16)); s.put(BONE, (3, 5, 5), (-3, 5, 5))
    s.ladder(10, planks('dark_oak'))
    for r in (('helm', 0, 4, 15), ('captain', 1, 4, 13), ('gunner', 1, 4, 10), ('shot', -1, 4, 4), ('hand', -1, 4, 12)):
        s.spot(*r)
    return s


def reaver():
    """The dead's brig."""
    s = black('reaver', [0, 1, 2] + [3] * 17 + [2])
    s.bowsprit(4, 4); s.put(BONE, (0, 3, -1), (0, 5, 0))
    s.castle(16, planks('dark_oak'), planks('mangrove'), 'minecraft:dark_oak_fence', 'minecraft:red_stained_glass')
    s.square(4, 13, [(2, 7, 10)], BLACK); s.square(11, 16, [(3, 8, 11), (2, 13, 14)], BLACK)
    tears(s, (2, 7, 3), (-1, 8, 3), (-3, 8, 10), (2, 10, 10), (1, 9, 10), (-1, 13, 10), (-2, 8, 10))
    s.put(BLACK, (0, 16, 12), (0, 16, 13), (0, 15, 12)); s.put('minecraft:white_wool', (0, 15, 13))
    s.hatchway(0, 12, planks('dark_oak'))
    s.put(BARREL, (1, 1, 4), (-1, 1, 4)); s.put(chest('south'), (0, 1, 3)); s.put(chest('north'), (1, 4, 19))
    s.put(HELM, (0, 7, 17)); s.put(RUDDER, (0, 1, 21), (0, 2, 21))
    s.cannon(6); s.cannon(8)
    s.put(SOUL, (2, 8, 20), (-2, 8, 20)); s.put(BONE, (3, 5, 13), (-3, 5, 13))
    s.ladder(9, planks('dark_oak'))
    for r in (('helm', 0, 7, 18), ('captain', 2, 7, 17), ('gunner', 1, 4, 7), ('gunner', -1, 4, 7), ('shot', -2, 7, 19), ('shot', 1, 4, 3), ('hand', 1, 4, 10), ('hand', -1, 4, 13)):
        s.spot(*r)
    return s


def dread():
    """The Pale Admiral's flagship."""
    s = black('dread', [0, 1, 2] + [3] * 19 + [2])
    s.bowsprit(4, 4); s.put(BONE, (0, 3, -1), (0, 2, -1), (0, 5, 0))
    s.castle(18, planks('dark_oak'), planks('mangrove'), None, 'minecraft:red_stained_glass')
    s.square(4, 12, [(2, 7, 9)], BLACK); s.square(13, 16, [(3, 8, 10), (2, 12, 14)], 'tidewright:red_canvas')
    tears(s, (2, 7, 3), (-1, 8, 3), (-3, 8, 12), (2, 10, 12), (-1, 12, 12), (-2, 8, 12), (3, 9, 12), (3, 8, 12))
    s.put(BLACK, (0, 16, 14), (0, 16, 15), (0, 15, 14)); s.put('minecraft:white_wool', (0, 15, 15))
    s.hatchway(0, 14, planks('dark_oak'))
    s.put(BARREL, (1, 1, 4), (-1, 1, 4)); s.put(chest('south'), (0, 1, 3)); s.put(chest('north'), (1, 4, 21), (-1, 4, 21))
    s.put(HELM, (0, 7, 19)); s.put(RUDDER, (0, 1, 23), (0, 2, 23))
    for z in (6, 8, 10):
        s.cannon(z)
    s.swivel(1, 5, 1, 'north')
    s.put(SOUL, (2, 7, 22), (-2, 7, 22)); s.put(BONE, (3, 5, 15), (-3, 5, 15))
    s.ladder(11, planks('dark_oak'))
    for r in (('helm', 0, 7, 20), ('captain', 2, 7, 19), ('gunner', 1, 4, 7), ('gunner', -1, 4, 7), ('gunner', 1, 4, 9), ('gunner', -1, 4, 9), ('shot', -2, 7, 20), ('shot', 2, 7, 21), ('shot', 1, 4, 3), ('hand', 1, 4, 12), ('hand', -1, 4, 16)):
        s.spot(*r)
    return s


def picture(s, to):
    from PIL import Image, ImageDraw
    colours = {'dark_oak': (66, 43, 20), 'spruce': (114, 84, 48), 'birch': (192, 175, 121), 'oak': (162, 130, 78), 'mangrove': (117, 54, 48), 'acacia': (168, 90, 50), 'black_canvas': (38, 36, 40), 'blue_canvas': (50, 78, 140), 'red_canvas': (150, 40, 36), 'canvas': (225, 215, 190), 'bone': (229, 225, 207), 'lantern': (250, 190, 80), 'glass': (180, 220, 230), 'wool': (235, 235, 235), 'cannon': (40, 44, 50), 'swivel': (60, 64, 70), 'helm': (250, 120, 40), 'barrel': (130, 95, 50), 'chest': (200, 140, 40), 'rudder': (120, 90, 50)}
    def col(b): return next((c for k, c in colours.items() if k in b), (255, 0, 255))
    k = 12
    zs = [p[2] for p in s.b]; z0, z1 = min(zs), max(zs); top = max(p[1] for p in s.b)
    im = Image.new('RGB', ((z1 - z0 + 1) * k + 220, (top + 14) * k), (120, 160, 200)); d = ImageDraw.Draw(im)
    for p in sorted(s.b, key=lambda p: p[0]):
        x, y = (p[2] - z0) * k, (top - p[1]) * k
        d.rectangle((x, y, x + k - 1, y + k - 1), fill=col(s.b[p]))
    for p in sorted(s.b, key=lambda p: p[1]):
        if p[1] <= 7:
            x, y = (p[2] - z0) * k, (top + 7 + p[0]) * k
            d.rectangle((x, y, x + k - 1, y + k - 1), fill=col(s.b[p]))
    for r, x, y, z in s.spots:
        X, Y = (z - z0) * k + k // 2, (top + 7 + x) * k + k // 2
        d.ellipse((X - 4, Y - 4, X + 4, Y + 4), fill=(255, 0, 0))
    for p in sorted(s.b, key=lambda p: -p[2]):
        x, y = (z1 - z0 + 1) * k + 20 + (p[0] + 7) * k, (top - p[1]) * k
        d.rectangle((x, y, x + k - 1, y + k - 1), fill=col(s.b[p]))
    im.save(os.path.join(to, s.name + '.png'))


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for make in (cutter, trader, brig, raider, reaver, dread):
        s = make()
        s.check()
        s.write()
        if len(sys.argv) > 1:
            os.makedirs(sys.argv[1], exist_ok=True)
            picture(s, sys.argv[1])
