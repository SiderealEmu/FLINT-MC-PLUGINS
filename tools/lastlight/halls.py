"""The places: what somebody built out here, and left."""
import math

import kit
import growth
import mend
from base import NS
from kit import SIDES, TAU, candle, lamp, slab, stairs

HUSH = {f'{NS}:hushstone_bricks': 9, f'{NS}:hushstone': 3}
RIND = {'end_stone_bricks': 9, 'smooth_sandstone': 2}  # no bare end stone: chorus would grow on it
PURPUR = {'purpur_block': 8, 'end_stone_bricks': 1}
PLANK = f'{NS}:gloam_planks'
LOG = f'{NS}:gloam_log[axis=y]'
CAP = f'{NS}:lumen_cap'
ORE = f'{NS}:star_ore'
STAR = f'{NS}:starmetal_block'
MOSS = f'{NS}:moonmoss'
SOUL = lamp('soul_lantern')
HUNG = lamp('soul_lantern', True)
CHAIN = kit.CHAIN
ROD = 'end_rod[facing=up]'
own = lambda *b: [f'{NS}:{x}' for x in b]
OPEN = own('moonmoss_meadow', 'starfall_fields', 'dust_sea', 'glass_wastes', 'rimeglass_shelf', 'chorus_tangle') + ['end_highlands', 'end_midlands']
LANDS = OPEN + own('gloamwood', 'umbral_reach')
# Where nothing big is likely to stand in the way of something small.
CALM = own('moonmoss_meadow', 'dust_sea', 'gloamwood', 'umbral_reach') + ['end_highlands', 'end_midlands']


class Build(kit.Build):
    foot = None  # how deep the walls below go, where a place needs less than its size asks

    def line(self, a, b, s, rad=0.0):
        """As the kit's, but it also fills what was cleared before."""
        if rad < 1:
            return super().line(a, b, s, rad)
        n = int(max(abs(b[i] - a[i]) for i in range(3)) * 2) + 1
        for i in range(n + 1):
            self.blob(*(round(a[k] + (b[k] - a[k]) * i / n) for k in range(3)), rad, rad, rad, s)

    def stand(self, deep):
        """Walls below the foot of a building, so that it stands on a slope too."""
        deep, low = self.foot or deep, {}
        for (x, y, z), s in self.b.items():
            if s != 'air' and y < low.get((x, z), 1):
                low[x, z] = y
        for (x, z), y0 in low.items():
            if y0 > 0 or all((x + dx, z + dz) in low for dx, dz in SIDES.values()):
                continue
            s = self.b[x, y0, z]
            full = '[' not in s and s.endswith(('stone', 'bricks', 'block', 'planks', 'calcite', 'packed_ice'))
            for y in range(-deep + self.r.randrange(4), y0):
                if (x, y, z) not in self.b:
                    self.set(x, y, z, s if full else 'end_stone')

    def shift(self, by):
        """Everything moved along z: the ground is looked at around the origin."""
        at = lambda p: (p[0], p[1], p[2] + by)
        self.b = {at(p): s for p, s in self.b.items()}
        self.nbt = {at(p): n for p, n in self.nbt.items()}
        self.entities = [(at(p), n) for p, n in self.entities]

    def tree(self, x, y, z, h, wood='oak', leaf=None, r=2.6):
        """As the kit's, also where the air has been cleared: leaves only grow where nothing is."""
        for p in [p for p, s in self.b.items() if s == 'air' and math.dist(p, (x, y + h, z)) <= r + 1]:
            del self.b[p]
        super().tree(x, y, z, h, wood, leaf, r)

    rod, settle = mend.rod, mend.settle

    def floor(self, x, z, y, low=-3):
        """How high something put down at `y` comes to lie."""
        while self.b.get((x, y - 1, z), 'air') == 'air' and y > low:
            y -= 1
        return y

    def sign(self, x, y, z, facing):
        """A sign with nothing on it."""
        self.set(x, y, z, f'pale_oak_wall_sign[facing={facing},waterlogged=false]', {'id': 'minecraft:sign'})

    def shelf(self, x, y, z, facing):
        self.set(x, y, z, f'chiseled_bookshelf[facing={facing},' + ','.join(f'slot_{k}_occupied=false' for k in range(6)) + ']', {'id': 'minecraft:chiseled_bookshelf'})

    def round(self, r, s, y=0, clear=8):
        self.disc(0, y, 0, r, s)
        self.clear(r, clear, y + 1)

    def lit(self, x, y, z, post, h=3):
        self.box(x, y, z, x, y + h - 1, z, post)
        self.set(x, y + h, z, SOUL)


NOBODY = {'monster': {'bounding_box': 'full', 'spawns': []}}


# How far around and how uneven the ground may be under the great ones: their walls go deep.
kit.UNEVEN.update(unwritten_archive=(34, 24), dragon_graveyard=(26, 14), shattered_court=(20, 18))


def wayfarers_rest():
    out = []
    for i in range(2):
        c = Build(f'rest{i}')
        c.round(9.4, {**RIND, 'polished_andesite': 1}, clear=7)
        c.ring(0, 0, 0, 9.4, 'end_stone_bricks')
        c.tube(0, 1, 6, 0, 9.4, RIND, None)
        c.crumble(1, 1, 6, scale=3.0)
        for f, (dx, dz) in SIDES.items():
            c.box(dx * 9 - abs(dz), 1, dz * 9 - abs(dx), dx * 9 + abs(dz), 6, dz * 9 + abs(dx), 'air')
        c.settle()
        # Half a roof on four posts, over the beds and the hearth.
        for x, z in ((-6, -5), (6, -5), (-6, -1), (6, -1)):
            c.box(x, 1, z, x, 4, z, LOG)
        for x in range(-7, 8):
            for z in range(-7, 1):
                if math.hypot(x, z) < 9 and not (x > 2 + i and z > -3):
                    c.set(x, 5, z, PLANK if z % 2 else slab('pale_oak', 'bottom'))
        c.set(0, 4, -5, HUNG)
        c.set(-5, 4, -3, HUNG)
        for x in (-4, -2, 2) if i else (-4, 3):
            c.bed(x, 1, -5, 'north', 'cyan')
        c.set(5, 1, -4, kit.fire('soul_campfire'))
        c.chest(6, 1, -3, 'rest', 'west', 'barrel')
        c.chest(-6, 1, -3, 'rest', 'east')
        c.set(-6, 1, -4, 'crafting_table')
        c.set(5, 1, -2, 'cartography_table')
        # The mark in the middle, with free floor all round.
        c.box(-1, 0, -1, 1, 0, 1, 'polished_diorite')
        c.set(0, 1, 0, 'lodestone')
        for x, z in ((-3, 6), (3, 6)):
            c.lit(x, 1, z, 'end_stone_brick_wall[east=none,north=none,south=none,up=true,waterlogged=false,west=none]')
        c.flag(-5, 1, 5, 'cyan', 10)
        c.flag(5, 1, 5, 'cyan', 6)
        c.stand(5)
        out.append(c)
    kit.place('wayfarers_rest', "Wayfarer's Rest", 'A fire that still burns, a bed, and a stone that remembers the way home.', out, CALM, 'wayside', 22, 'medium', kit.on_ground(), spawns=NOBODY, icon='lodestone')


def star_shrine():
    out = []
    for i in range(3):
        c = Build(f'shrine{i}')
        c.round(5.4, PURPUR)
        c.ring(0, 0, 0, 5.4, 'end_stone_bricks')
        n = 5 + i
        for k in range(n):
            x, z = round(math.cos(k / n * TAU) * 4.4), round(math.sin(k / n * TAU) * 4.4)
            h = 5 if k % 3 or i == 0 else 2
            c.box(x, 1, z, x, h, z, 'purpur_pillar[axis=y]')
            c.set(x, h + 1, z, ROD if h > 3 else slab('purpur'))
        c.set(0, 1, 0, 'chiseled_quartz_block')
        c.set(0, 2, 0, ORE)
        c.chest(0, 1, 2, 'shrine', 'south')
        c.stand(5)
        out.append(c)
    kit.place('star_shrine', 'Star Shrine', 'They left a piece of the sky on a stone, and gifts beside it.', out, CALM, 'wayside', 12, 'small', kit.on_ground(), icon='end_rod')


def waylight():
    c = Build('waylight')
    c.disc(0, 0, 0, 5.1, HUSH)
    c.tube(0, 1, 24, 0, 3.4, HUSH, 'air')
    c.ring(0, 1, 0, 4.2, slab('end_stone_brick'), 1)
    for y in (8, 16, 24):
        c.disc(0, y, 0, 2.6, PLANK)
        c.ring(0, y, 0, 4.2, 'end_stone_bricks')
        c.set(0, y - 1, 1, HUNG)
    for y in range(1, 26):
        c.set(-2, y, 0, 'ladder[facing=east,waterlogged=false]')
        c.set(-3, y, 0, f'{NS}:hushstone_bricks')
    c.gate(3, 1, 0, 'west', 'pale_oak')
    c.box(4, 1, -1, 4, 1, 1, 'air')  # on a slab one would not fit through the door
    for y in (4, 12, 20):
        c.box(0, y, 3, 0, y + 1, 3, 'purple_stained_glass')
        c.box(0, y, -3, 0, y + 1, -3, 'purple_stained_glass')
    c.ring(0, 25, 0, 4.2, 'end_stone_bricks')  # nobody steps off by mistake
    # The light itself.
    for x, z in ((-2, -2), (2, -2), (-2, 2), (2, 2)):
        c.box(x, 25, z, x, 29, z, 'purpur_pillar[axis=y]')
    c.blob(0, 28, 0, 1.6, 1.6, 1.6, CAP)
    c.box(0, 25, 0, 0, 26, 0, 'purpur_pillar[axis=y]')
    c.cone(0, 30, 0, 4, 5, 'purpur_block')
    c.set(0, 36, 0, ROD)
    c.chest(2, 17, 1, 'waylight', 'west')
    c.chest(1, 25, 1, 'waylight_top', 'west')
    c.mob(0, 9, 1, f'{NS}:voidwisp')
    kit.place('waylight', 'The Waylight', 'Lit so that somebody would find the way back. Nobody put it out.', c, LANDS, 'land', 9, 'medium', icon='soul_lantern')


def silent_stones():
    out = []
    for i in range(2):
        c = Build(f'silent{i}')
        c.patch(9, {f'{NS}:hushstone': 6, 'sculk': 2, 'end_stone': 1})
        n = 7 + i * 2
        for k in range(n):
            a = k / n * TAU
            x, z = round(math.cos(a) * 7), round(math.sin(a) * 7)
            h = c.r.randint(4, 7)
            side = 'west' if abs(x) >= abs(z) and x > 0 else 'east' if abs(x) >= abs(z) else 'north' if z > 0 else 'south'
            wide = (0, 1) if side in ('west', 'east') else (1, 0)
            c.box(x, 0, z, x + wide[0], h, z + wide[1], f'{NS}:hushstone')
            dx, dz = SIDES[side]
            c.sign(x + dx, 2, z + dz, side)
            c.sign(x + dx + wide[0], 3, z + dz + wide[1], side)
        c.set(0, 0, 0, 'sculk_catalyst[bloom=false]')
        c.chest(0, 1, 0, 'silent')
        c.mob(2, 1, 2, f'{NS}:husher')
        c.stand(5)
        out.append(c)
    kit.place('silent_stones', 'The Silent Stones', 'Every stone has a plate for a name. Every plate is empty.', out, own('umbral_reach', 'moonmoss_meadow', 'dust_sea') + ['end_midlands'], 'wayside', 10, 'small', kit.on_ground(), icon='pale_oak_sign')


def voidfarer():
    """A ship that sailed the void, broken in two."""
    c = Build('voidfarer')
    c.foot = 4
    dish = lambda up, z, w: round(up - 1 + 3.4 * min(abs(z) / w, 1) ** 2.2)
    for part, x0, tilt in ((0, -11, .22), (1, 6, -.3)):
        n = 15 if part == 0 else 12
        for k in range(n):
            x = x0 + k
            t = k / (n - 1)
            w = 4.2 * math.sin(math.pi * (.18 + t * .55 if part == 0 else .45 + t * .5)) + .4
            up = round((k - n / 2) * tilt) + 1
            for z in range(-5, 6):
                d = abs(z) / w
                if d > 1:
                    continue
                y0 = dish(up, z, w)
                side = dish(up, abs(z) + 1, w) if (abs(z) + 1) / w <= 1 else y0  # no gaps where the hull curves up
                for y in range(y0, up + 6):
                    skin = y == y0 or y < side or d > 1 - 1.15 / w
                    if skin and c.r.random() > .06:
                        c.set(x, y, z, PLANK if y != up + 5 else 'purpur_block')
                    elif not skin:
                        c.set(x, y, z, 'air')
                if d <= 1 - 1.15 / w and c.r.random() < .8:
                    c.set(x, up + 3, z, slab('pale_oak', 'top'))
    c.rod((-4, 0, 0), (-7, 19, 3), LOG)
    for y in (10, 14):
        c.rod((-7, y, -4), (-4, y, 6), LOG)
    for z in range(-3, 6):
        for y in range(10, 14):
            if c.r.random() < .55:
                c.set(round(-5.5 - (y - 10) * .2), y, z, 'purple_wool')
    for (x, y, z), b in list(c.b.items()):
        if b == LOG and 'slab' in c.b.get((x, y + 1, z), ''):
            c.set(x, y + 1, z, PLANK)
    c.settle()
    c.rubble(13, 24, {PLANK: 3, 'purpur_block': 1, 'cobweb': 1}, 6)
    # The chests stand on the floor of the hold, a hatch open over each, and the best on deck.
    for x, z, f in ((-8, 0, 'east'), (9, 1, 'west')):
        c.box(x - 1, 3, z - 1, x + 1, 5, z + 1, 'air')
        c.chest(x, c.floor(x, z, 3), z, 'ship', f)
    c.set(-10, 3, 0, PLANK)
    c.chest(-10, 4, 0, 'ship_treasure', 'east', 'chest')
    c.mob(-6, 2, 1, f'{NS}:gloamling')
    c.mob(8, 2, 0, f'{NS}:gloamling')
    c.mob(2, 2, 2, f'{NS}:gloamling')
    kit.place('voidfarer', 'The Voidfarer', 'She sailed where there is no sea. One day there was a shore.', c, OPEN, 'land', 9, 'medium', icon='purple_banner')


def dragon_graveyard():
    c = Build('graveyard')
    c.foot = 7
    c.patch(22, {f'{NS}:dust': 6, 'end_stone': 1, 'calcite': 1}, rough=.3)
    n = 9
    # The spine and the ribs of the greatest of them.
    for k in range(n):
        z, r = -11 + k * 4, 9 * (1 - .8 * abs(k - 3) / n)
        for s in (-1, 1):
            last = None
            for q in range(13):
                a = math.pi * q / 12 * .84
                p = (s * math.sin(a) * r * .9, r * 1.35 - (1 - math.cos(a)) * r, z + math.sin(a) * 1.5)
                if last and not (k in (3, 7) and q > 7):
                    c.rod(last, p, 'bone_block[axis=y]')
                    c.rod((last[0], last[1], last[2] + 1), (p[0], p[1], p[2] + 1), 'bone_block[axis=y]')
                last = p
        c.blob(0, round(r * 1.35), z, 1.5, 1.3, 2.4, 'bone_block[axis=z]')
    growth.skull(c, (0, 0, -21), 2.1)
    c.box(-1, 1, -17, 1, 3, -10, 'air')  # the way in, where her neck was
    for k in range(9):  # the tail
        c.blob(round(math.sin(k * .5) * 3), max(1, 3 - k // 3), 24 + k * 2, 1.4 - k * .1, 1.2, 1.5, 'bone_block[axis=z]')
    c.chest(0, 1, -17, 'graveyard_treasure', 'south')
    c.chest(3, 1, 4, 'graveyard', 'west')
    c.chest(-4, 1, 9, 'graveyard', 'east')
    c.champion(0, 1, 2, 'shepherd')
    for x, z in ((4, -6), (-5, -2), (5, 12)):
        c.mob(x, 1, z, f'{NS}:riftstalker')
    kit.place('dragon_graveyard', 'The First Dragon', 'Before the one everybody knows there was another. Something still herds what is left of her.', c, own('dust_sea', 'starfall_fields', 'moonmoss_meadow') + ['end_highlands', 'end_midlands'], 'land', 13, 'large', icon='bone_block')


def observatory():
    c = Build('observatory')
    c.disc(0, 0, 0, 11.2, RIND)
    c.tube(0, 1, 13, 0, 9.4, RIND, 'air')
    for k in range(12):
        x, z = round(math.cos(k / 12 * TAU) * 9.6), round(math.sin(k / 12 * TAU) * 9.6)
        c.box(x, 0 if k != 3 else 5, z, x, 14, z, 'purpur_pillar[axis=y]')
    # The one over the door stands on a porch.
    for x in (-2, 2):
        c.box(x, 0, 10, x, 3, 10, 'purpur_pillar[axis=y]')
    c.box(-2, 4, 10, 2, 4, 10, 'purpur_block')
    for k in range(12):
        a = (k + .5) / 12 * TAU
        x, z = round(math.cos(a) * 8.9), round(math.sin(a) * 8.9)
        c.box(x, 9, z, x, 11, z, 'magenta_stained_glass')
    c.disc(0, 7, 0, 8.3, PLANK)
    c.disc(0, 7, 0, 3.2, 'air')
    c.ring(0, 7, 0, 4.2, 'end_stone_bricks')
    for x in range(-5, 6):  # a railing without gaps at the slanting corners
        for z in range(-5, 6):
            if 3.2 < math.hypot(x, z) <= 4.5 and min(math.hypot(x + i, z + j) for i in (-1, 0, 1) for j in (-1, 0, 1)) <= 3.2:
                c.set(x, 7, z, 'end_stone_bricks')
                c.set(x, 8, z, 'purple_stained_glass_pane')
    c.ring(0, 14, 0, 9.8, 'end_stone_bricks', 1.6)
    c.dome(0, 14, 0, 9.4, {'tinted_glass': 6, 'purple_stained_glass': 2}, .9)
    for y in range(15, 25):  # the slit
        c.box(-1, y, -10, 1, y, 0, 'air')
    # The great glass, aimed at a star that is not there any more.
    c.line((0, 8, 4), (0, 19, -7), 'waxed_cut_copper', 1.5)
    c.line((0, 18, -6), (0, 20, -8), 'waxed_copper_block', 2.0)
    c.set(0, 7, 5, 'amethyst_block')
    c.box(-1, 7, 3, 1, 7, 5, 'end_stone_bricks')
    c.box(0, 1, 0, 0, 1, 0, 'waxed_chiseled_copper')
    c.set(0, 2, 0, CAP)
    c.gate(0, 1, 9, 'north', 'pale_oak')
    c.box(0, 1, 8, 0, 2, 8, 'air')
    for y in range(1, 8):
        c.set(-8, y, 0, 'ladder[facing=east,waterlogged=false]')
    for a in range(20):
        x, z = round(math.cos(a / 20 * TAU) * 7.6), round(math.sin(a / 20 * TAU) * 7.6)
        if abs(x) > 2 and abs(z) > 1 and (x, z) != (-8, 0):
            c.box(x, 1, z, x, 1 + a % 3, z, 'bookshelf')
    for x, z in ((4, 0), (-4, 0), (0, -4), (3, 3)):
        c.set(x, 6, z, HUNG)
    c.lectern(3, 8, 5, 'north')
    c.chest(5, 1, -4, 'observatory', 'south')
    c.chest(-5, 8, 4, 'observatory_treasure', 'east')
    c.champion(0, 8, -5, 'astronomer')
    kit.place('observatory', 'The Blind Observatory', 'Its glass still follows a star that went out. So does the one who watches.', c, OPEN, 'land', 9, 'medium', icon='spyglass')


def glass_garden():
    c = Build('garden')
    c.shell(-7, 0, -10, 7, 6, 10, 'purple_stained_glass', 'air', RIND)
    for x in (-7, 7):
        for z in range(-10, 11, 5):
            c.box(x, 0, z, x, 6, z, 'purpur_pillar[axis=y]')
    for x in (-3, 3):
        for z in (-10, 10):
            c.box(x, 0, z, x, 9, z, 'purpur_pillar[axis=y]')
    for k in range(8):  # a glass roof
        for z in range(-10, 11):
            for s in (-1, 1):
                c.set(s * (7 - k), 7 + k // 2, z, 'purpur_block' if z % 5 == 0 else 'magenta_stained_glass')
                if z in (-10, 10):
                    for y in range(7, 7 + k // 2):
                        c.set(s * (7 - k), y, z, 'purple_stained_glass')
    for x in (-5, 2):
        for z in (-8, -2, 4):
            c.box(x, 1, z, x + 3, 1, z + 4, 'end_stone')
            c.box(x + 1, 1, z + 1, x + 2, 1, z + 3, f'{NS}:gloam_turf' if x < 0 else MOSS)
            for _ in range(4):
                c.set(x + c.r.randint(1, 2), 2, z + c.r.randint(1, 3), c.pick({f'{NS}:dusk_bloom': 3, f'{NS}:gloam_fern': 2, f'{NS}:lumen_shroom': 2, f'{NS}:moon_sprout': 2}))
    for z in (-10, 10):
        c.gate(0, 1, z, 'south' if z < 0 else 'north', 'pale_oak')
    for z in (-6, 0, 6):
        c.box(0, 8, z, 0, 9, z, CHAIN)
        c.set(0, 7, z, HUNG)
    c.crumble(3, 6, 14, scale=2.2)
    for z in (-6, 0, 6):  # a lamp hangs only where there is still a roof to hang it on
        if any(c.b.get((0, y, z), 'air') == 'air' for y in range(7, 11)):
            c.box(0, 7, z, 0, 9, z, 'air')
    c.settle()
    c.chest(0, 1, 0, 'garden', 'south')
    c.set(0, 1, -4, 'composter[level=4]')
    c.mob(1, 1, 6, f'{NS}:shardback')
    c.mob(-1, 1, -6, f'{NS}:shardback')
    kit.place('glass_garden', 'The Glass Garden', 'The gardener is gone. The garden did not notice.', c, CALM + own('glass_wastes'), 'land', 8, 'medium', icon='magenta_stained_glass')


def rime_vault():
    c = Build('rime')
    c.disc(0, 0, 0, 12.2, {'packed_ice': 5, 'snow_block': 3})
    c.dome(0, 0, 0, 12, {'packed_ice': 8, 'blue_ice': 3, 'light_blue_stained_glass': 1}, .8, 1.6)
    for x in range(-10, 11):
        for z in range(-10, 11):
            for y in range(1, 9):
                if x * x + z * z + (y / .8) ** 2 < 104 and (x, y, z) not in c.b:
                    c.set(x, y, z, 'air')
    c.box(-1, 1, 8, 1, 4, 13, 'air')
    for z in range(8, 13):  # a passage through the ice
        for x in range(-2, 3):
            for y in range(1, 6):
                if (abs(x) == 2 or y == 5) and (z > 10 or c.b.get((x, y, z), 'air') != 'air'):
                    c.set(x, y, z, 'blue_ice')
    for k in range(6):
        x, z = round(math.cos(k / 6 * TAU) * 7), round(math.sin(k / 6 * TAU) * 7)
        c.box(x, 1, z, x, 5, z, 'blue_ice')
        c.set(x, 3, z, 'sea_lantern')
    for x in (-2, 0, 2):
        c.box(x, 1, -8, x, 1, -8, 'chiseled_quartz_block')
    c.chest(0, 2, -8, 'rime_treasure', 'south')
    c.chest(-5, 1, -5, 'rime', 'south')
    c.spawner(0, 1, 0, 'stray', f'{NS}:shardback')
    c.guard(3, 1, -5, 'stray', hand='bow', head='diamond_helmet', health=40)
    c.guard(-3, 1, -5, 'stray', hand='bow', head='diamond_helmet', health=40)
    kit.place('rime_vault', 'The Rime Vault', 'What they could not carry they froze.', c, own('rimeglass_shelf'), 'land', 26, 'medium', icon='blue_ice')


def gloam_lodge():
    c = Build('lodge')
    c.shell(-5, 0, -4, 5, 5, 4, PLANK, 'air', PLANK)
    for x in (-5, 5):
        for z in (-4, 4):
            c.box(x, 0, z, x, 5, z, LOG)
    c.gable(-5, -4, 5, 4, 5, 'purpur', PLANK, along='x', ridge='purpur_block')
    for x in range(-4, 5):
        for z in range(-3, 4):
            for y in range(5, 9 - abs(z)):
                c.set(x, y, z, 'air')
    c.gate(0, 1, 4, 'north', 'pale_oak')
    for x in (-3, 3):
        c.box(x, 2, 4, x, 3, 4, 'magenta_stained_glass_pane')
        c.box(x, 2, -4, x, 3, -4, 'magenta_stained_glass_pane')
    c.bed(-4, 1, -2, 'north', 'purple')
    c.furnace(4, 1, -3, 'south', 'smoker', True)
    c.set(4, 1, -2, 'crafting_table')
    c.chest(-2, 1, -3, 'lodge', 'south')
    c.chest(4, 1, 1, 'lodge', 'west', 'barrel')
    c.set(0, 4, 0, HUNG); c.set(0, 5, 0, CHAIN); c.set(0, 6, 0, CHAIN); c.box(0, 7, 0, 0, 9, 0, CHAIN)
    c.box(-1, 1, 0, 1, 1, 1, 'purple_carpet')
    c.pot(2, 1, -3)
    kit.place('gloam_lodge', 'Gloam Lodge', 'Somebody lived among the dark trees, and liked it.', c, own('gloamwood'), 'wayside', 22, 'medium', spawns=NOBODY, icon='pale_oak_door')


def unwritten_archive():
    c = Build('archive')
    W, L = 15, 34
    # The nave.
    c.shell(-W, 0, -L, W, 15, 22, HUSH, 'air', {f'{NS}:hushstone_bricks': 6, 'polished_deepslate': 2}, HUSH)
    for z in range(-L, 23, 7):
        for s in (-1, 1):
            c.box(s * W, 0, z, s * W, 16, z, f'{NS}:hushstone')
            c.box(s * 6, 1, z, s * 6, 14, z, 'purpur_pillar[axis=y]')
            for k in range(1, 4):
                c.set(s * (6 - k), 14, z, f'{NS}:hushstone_bricks')
            if z < 20:
                c.box(s * W, 5, z + 2, s * W, 11, z + 4, 'purple_stained_glass')
                c.box(s * W, 4, z + 2, s * W, 4, z + 4, 'purpur_block')
                c.set(s * W, 12, z + 3, 'purple_stained_glass')
                c.set(s * W, 11, z + 2, 'purpur_block')
                c.set(s * W, 11, z + 4, 'purpur_block')
            c.set(s * 6, 5, z, f'{NS}:hushstone_bricks')
    # Galleries on both sides, a storey up.
    for s in (-1, 1):
        a, b = sorted((s * 7, s * (W - 1)))
        c.box(a, 7, -L + 1, b, 7, 21, PLANK)
        c.box(s * 7, 8, -L + 1, s * 7, 8, 21, 'pale_oak_fence')
        for x in range(9, W, 3):
            for z in range(-L + 4, 18, 7):
                for y0 in (1, 8):
                    if x % 2 == 0 and y0 == 8:
                        continue
                    for dz in range(4):
                        for y in range(y0, y0 + 4):
                            (c.shelf(s * x, y, z + dz, 'west' if s > 0 else 'east') if c.r.random() < .62 else c.set(s * x, y, z + dz, PLANK if c.r.random() < .9 else 'cobweb'))
                        if c.r.random() < .3 and c.b[s * x, y0 + 2, z + dz] != 'cobweb':
                            c.sign(s * x - s, y0 + 2, z + dz, 'west' if s > 0 else 'east')
        # Stairs up.
        for k in range(7):
            c.set(s * 8, 1 + k, 13 + k, stairs('purpur', 'south'))
            for h in range(1, 4):
                c.set(s * 8, 1 + k + h, 13 + k, 'air')
            c.box(s * 8, 1, 13 + k, s * 8, k, 13 + k, f'{NS}:hushstone_bricks') if k else None
        c.set(s * 8, 8, 15, 'pale_oak_fence')
        c.box(s * 9, 8, 16, s * 9, 8, 18, 'pale_oak_fence')
    # The rotunda, where the names were kept.
    R = 17
    z0 = -L - R + 3
    nave = {p: s for p, s in c.b.items() if p[2] >= -L and p[1] < 16}
    c.disc(0, 0, z0, R, HUSH)
    for y in range(1, 17):
        c.disc(0, y, z0, R - 1.2, 'air')
        c.ring(0, y, z0, R, HUSH, 1.3)
    for k in range(int(R * .7) + 1):
        q = math.sqrt(max(0, R * R - (k / .7) ** 2))
        c.disc(0, 17 + k, z0, q - 1.3, 'air')
        c.ring(0, 17 + k, z0, q, {**HUSH, 'tinted_glass': 1}, max(1.6, q - math.sqrt(max(0, R * R - ((k + 1) / .7) ** 2)) + 1.2))  # each course rests on the one below
    c.disc(0, 17 + int(R * .7) + 1, z0, 4, HUSH)
    c.b.update(nave)  # the round wall ends at the nave and does not run through it
    c.box(-3, 1, -L - 1, 3, 9, -L + 1, 'air')
    for s in (-1, 1):
        c.box(s * 4, 1, -L, s * 4, 11, -L, 'purpur_pillar[axis=y]')
    c.box(-4, 10, -L, 4, 11, -L, 'purpur_block')
    for k in range(16):
        a = (k + .5) / 16 * TAU
        x, z = round(math.cos(a) * (R - 2)), round(math.sin(a) * (R - 2))
        if z > 11 and abs(x) < 7:
            continue
        c.box(x, 1, z0 + z, x, 12, z0 + z, f'{NS}:hushstone')
        f = ('west' if x > 0 else 'east') if abs(x) >= abs(z) else ('north' if z > 0 else 'south')
        dx, dz = SIDES[f]
        for y in (2, 4, 6):
            c.sign(x + dx, y, z0 + z + dz, f)
        c.set(x + dx, 9, z0 + z + dz, f'soul_wall_torch[facing={f}]')
    c.ring(0, 0, z0, 9, 'sculk', 1.2)
    c.ring(0, 0, z0, 4, 'purpur_block')
    for k in range(5):
        c.set(0, 28 - k, z0, CHAIN)
    c.set(0, 23, z0, CAP)
    c.seal(0, 1, z0, 'chiseled_deepslate')
    c.chest(0, 1, z0 - R + 2, 'archive_treasure', 'south')
    c.chest(2, 1, z0 - R + 2, 'archive_treasure', 'south')
    # The door, the desks and those who are left.
    c.box(-2, 1, 22, 2, 6, 22, 'air')
    c.box(-3, 1, 23, -3, 8, 23, 'purpur_pillar[axis=y]')
    c.box(3, 1, 23, 3, 8, 23, 'purpur_pillar[axis=y]')
    c.box(-4, 0, 23, 4, 0, 27, HUSH)
    c.box(-3, 8, 23, 3, 8, 23, 'purpur_block')
    c.gable(-W, -L, W, 22, 16, 'deepslate_tile', HUSH, along='z', ridge='deepslate_tiles')
    for z in (-26, -16, -6, 4):
        c.box(-2, 1, z, 2, 1, z, slab('pale_oak', 'top'))
        c.lectern(0, 1, z + 2, 'north')
        for x in (-2, 2):
            c.set(x, 2, z, candle(2, 'purple_candle'))
        c.box(0, 13, z, 0, 14, z, CHAIN)
        c.set(0, 12, z, HUNG)
    for x, z, t in ((-13, -31, 'archive'), (13, -10, 'archive'), (-13, 9, 'archive')):
        c.chest(x, 1, z, t, 'east' if x < 0 else 'west')
        c.chest(-x, 8, z, t, 'west' if x < 0 else 'east')
    for x, y, z in ((0, 1, -22), (11, 1, 0), (-11, 8, -14), (11, 8, 6), (-3, 1, 8)):
        c.mob(x, y, z, f'{NS}:husher')
    c.spawner(11, 1, -20, f'{NS}:husher')
    c.spawner(-11, 1, 2, f'{NS}:gloamling')
    c.shift(19)
    kit.place('unwritten_archive', 'The Unwritten Archive', 'Every name there ever was had a place here. The shelves are still standing.', c, LANDS, 'land', 12, 'large', boss='nameless', icon='chiseled_bookshelf')


def shattered_court():
    c = Build('court')
    R = 19.15
    floor = {'purpur_block': 5, 'purple_terracotta': 2, 'amethyst_block': 1}
    c.round(R, floor, clear=16)
    c.ring(0, 0, 0, R, 'end_stone_bricks', 1.5)
    c.ring(0, 0, 0, 10, 'amethyst_block')
    glass = {'purple_stained_glass': 5, 'magenta_stained_glass': 3, 'tinted_glass': 3, 'amethyst_block': 1}
    for k in range(14):  # blades that lean over the court
        a = k / 14 * TAU
        if k in (3, 4):
            continue
        h = 11 + (k * 5) % 8
        x, z = math.cos(a), math.sin(a)
        c.line((x * R, 0, z * R), (x * (R - 6), h, z * (R - 6)), glass, 1.6)
        c.line((x * R, 0, z * R), (x * (R - 2), h * .35, z * (R - 2)), 'amethyst_block', 1.9)
    for k in range(7):  # threads of glass from blade to blade
        m = (k + 3) % 7
        if 2 in (k, m):  # no blade stands there
            continue
        ends = []
        for q in (k, m):
            a, h = q / 7 * TAU, 11 + (q * 10) % 8
            ends.append(tuple(round(v) for v in (math.cos(a) * (R - 5), h * .84, math.sin(a) * (R - 5))))
        c.rod(*ends, 'magenta_stained_glass')
    # The throne.
    c.box(-3, 1, -15, 3, 1, -11, 'purpur_block')
    c.box(-2, 2, -15, 2, 2, -13, 'amethyst_block')
    for x, h in ((-3, 6), (-2, 9), (0, 12), (2, 9), (3, 6)):
        c.line((x, 1, -16), (x * 1.4, h, -17), glass, 1.1)
    for k in range(4):
        x, z = round(math.cos(k * TAU / 4 + .8) * 12), round(math.sin(k * TAU / 4 + .8) * 12)
        c.lit(x, 1, z, 'purpur_pillar[axis=y]', 3)
    c.seal(0, 1, 0, 'budding_amethyst')
    c.chest(-1, 3, -14, 'court_treasure', 'south')
    c.chest(1, 3, -14, 'court_treasure', 'south')
    c.mob(6, 1, -5, f'{NS}:shardback')
    c.mob(-6, 1, -5, f'{NS}:shardback')
    kit.place('shattered_court', 'The Shattered Court', 'A queen of glass sits very still here. It would be polite to do the same.', c, own('glass_wastes', 'chorus_tangle', 'starfall_fields') + ['end_highlands', 'end_midlands'], 'land', 12, 'large', boss='shardqueen', icon='amethyst_cluster')


def starfall_crown():
    c = Build('crown')
    R = 26
    floor = {f'{NS}:hushstone_bricks': 7, 'end_stone_bricks': 2, 'obsidian': 1}
    for y in range(0, 4):
        c.disc(0, y, 0, R + (3 - y), HUSH if y < 3 else floor)
    c.clear(R, 22, 4)
    for q, s in ((R, 'end_stone_bricks'), (17, 'purpur_block'), (8, STAR)):
        c.ring(0, 3, 0, q, s, 1.1)
    for k in range(8):  # rays in the floor
        a = k / 8 * TAU
        for d in range(9, 25):
            c.set(round(math.cos(a) * d), 3, round(math.sin(a) * d), 'purpur_block' if d % 4 else ORE)
    # Steps on four sides.
    for f, (dx, dz) in SIDES.items():
        for k in range(4):
            for w in range(-4, 5):
                c.set(dx * (R + 3 - k) + abs(dz) * w, k if k else 0, dz * (R + 3 - k) + abs(dx) * w, stairs('purpur', kit.BACK[f]) if k else 'purpur_block')
    # Eight horns, bent inwards, each with a dead star at its tip.
    for k in range(8):
        a = (k + .5) / 8 * TAU
        x, z = math.cos(a), math.sin(a)
        h = 30 if k % 2 else 38
        last = (x * R, 0, z * R)
        for q in range(1, 13):
            t = q / 12
            p = (x * (R + 5 * math.sin(t * math.pi * .8) - 9 * t * t), h * t, z * (R + 5 * math.sin(t * math.pi * .8) - 9 * t * t))
            c.line(last, p, HUSH, 3.0 * (1 - t) + 1.0)
            last = p
        c.blob(round(last[0]), round(last[1]) + 1, round(last[2]), 1.6, 2.2, 1.6, {ORE: 3, 'obsidian': 2, 'crying_obsidian': 2})
    # A broken ring overhead, all that is left of the light.
    for k in range(150):
        a = k / 150 * TAU
        if k % 50 < 38:
            c.blob(round(math.cos(a) * 15), 31 + round(math.sin(a * 2) * 2), round(math.sin(a) * 15), 1.1, 1.1, 1.1, {'purpur_block': 5, STAR: 1, 'end_stone_bricks': 3}, keep=True)
    # A crypt under the floor, one way down.
    c.box(-9, -8, -9, 9, 2, 9, HUSH)
    c.box(-8, -7, -8, 8, -2, 8, 'air')
    for x in (-5, 5):
        for z in (-5, 5):
            c.box(x, -7, z, x, -2, z, 'purpur_pillar[axis=y]')
            c.set(x, -4, z, CAP)
    c.box(-1, -1, 10, 1, 3, 17, 'air')
    c.box(-2, -8, 9, 2, 2, 18, HUSH)
    for k in range(-1, 10):
        for w in (-1, 0, 1):
            c.set(w, 2 - k, 18 - k, stairs('purpur', 'south'))
            for h in range(1, 5):
                if 2 - k + h <= 3:
                    c.set(w, 2 - k + h, 18 - k, 'air')
    c.box(-1, -7, 8, 1, -4, 9, 'air')
    c.chest(-2, -7, -7, 'crown_treasure', 'south')
    c.chest(2, -7, -7, 'crown_treasure', 'south')
    c.chest(0, -7, -7, 'crown', 'south')
    c.spawner(0, -7, 0, f'{NS}:voidwisp', f'{NS}:riftstalker')
    c.seal(0, 4, 0, STAR)
    kit.place('starfall_crown', 'The Starfall Crown', 'Here the stars were brought down, one after another. Something ate them.', c, LANDS, 'land', 10, 'colossal', boss='vesper', icon='nether_star')


def cloud_cloister():
    c = Build('cloister')
    c.round(11.2, {'smooth_quartz': 6, 'end_stone_bricks': 2}, clear=9)
    c.disc(0, 0, 0, 6, MOSS)
    for k in range(12):
        x, z = round(math.cos(k / 12 * TAU) * 9), round(math.sin(k / 12 * TAU) * 9)
        c.box(x, 1, z, x, 5, z, 'quartz_pillar[axis=y]')
        c.set(x, 6, z, 'chiseled_quartz_block')
    c.ring(0, 6, 0, 10.2, 'quartz_bricks', 2.6)
    c.ring(0, 7, 0, 10.2, slab('quartz'), 2.6)
    c.disc(0, 0, 0, 2.2, 'water[level=0]')
    c.disc(0, -1, 0, 3, 'end_stone')
    c.box(0, 0, 0, 0, 2, 0, 'quartz_pillar[axis=y]')
    c.set(0, 3, 0, CAP)
    for x, z in ((4, 2), (-3, 4), (-4, -3), (3, -4)):
        c.set(x, 1, z, f'{NS}:dusk_bloom')
    c.tree(-4, 1, 0, 5, 'pale_oak', 'cherry', 2.4)
    c.chest(0, 1, -8, 'cloister', 'south')
    c.set(3, 1, -8, 'end_stone_brick_slab[type=bottom,waterlogged=false]')
    c.flag(-3, 1, -8, 'white', 0)
    kit.place('cloud_cloister', 'The Cloud Cloister', 'Quiet, and not the bad kind.', c, own('aerie'), 'sky', 10, 'medium', spawns=NOBODY, icon='quartz_pillar')


def lost_vault():
    c = Build('vault')
    c.shell(-9, 0, -9, 9, 8, 9, HUSH, 'air', HUSH, HUSH)
    for x in (-6, 0, 6):
        for z in (-6, 0, 6):
            if x or z:
                c.box(x, 1, z, x, 7, z, 'purpur_pillar[axis=y]')
                c.set(x, 4, z, CAP)
    for f, (dx, dz) in SIDES.items():
        c.box(dx * 9 - abs(dz), 1, dz * 9 - abs(dx), dx * 9 + abs(dz), 4, dz * 9 + abs(dx), 'air')
    c.box(-1, 0, -1, 1, 0, 1, 'crying_obsidian')
    c.spawner(0, 1, 0, f'{NS}:riftstalker', f'{NS}:gloamling')
    c.chest(-8, 1, -8, 'vault', 'south')
    c.chest(8, 1, 8, 'vault_treasure', 'north')
    c.chest(8, 1, -8, 'vault', 'south')
    kit.place('lost_vault', 'The Lost Vault', 'It was hidden so well that even they forgot it.', c, own('lumen_hollows'), 'under', 10, 'medium', kit.between(16, 26), adapt='beard_box', step='underground_structures', icon='crying_obsidian')


def draw(only=None):
    for f in (wayfarers_rest, star_shrine, waylight, silent_stones, voidfarer, dragon_graveyard, observatory, glass_garden, rime_vault, gloam_lodge, unwritten_archive, shattered_court, starfall_crown, cloud_cloister, lost_vault):
        if not only or f.__name__ in only:
            f()
