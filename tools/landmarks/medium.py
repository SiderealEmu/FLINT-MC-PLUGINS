"""Towers, inns, forts and wrecks: a building or a few, worth a detour."""
import math

from kit import *
from small import HAY, OLD, PATH, SANDY, STONE, TROD, tent

BRICK = {'stone_bricks': 8, 'cracked_stone_bricks': 2, 'mossy_stone_bricks': 2, 'andesite': 1}
DARKB = {'deepslate_bricks': 6, 'cracked_deepslate_bricks': 2, 'deepslate_tiles': 2, 'polished_deepslate': 1}


def battlement(c, x0, z0, x1, z1, y, wall):
    for x in range(x0, x1 + 1):
        for z in range(z0, z1 + 1):
            if x in (x0, x1) or z in (z0, z1):
                c.set(x, y, z, c.pick(wall))
                if (x + z) % 2 == 0:
                    c.set(x, y + 1, z, c.pick(wall))


def round_battlement(c, cx, y, cz, r, wall):
    c.ring(cx, y, cz, r, wall)
    n = int(TAU * r / 2)
    for i in range(n):
        a = i / n * TAU
        if i % 2:
            p = (cx + round(math.cos(a) * (r - .4)), y, cz + round(math.sin(a) * (r - .4)))
            if p in c.b:
                c.set(p[0], y + 1, p[2], c.pick(wall))


def castle():
    c = Build('castle')
    R = 27
    c.box(-R, 0, -R, R, 0, R, {'grass_block[snowy=false]': 6, 'coarse_dirt': 2, 'dirt_path': 1})
    c.box(-R + 1, 1, -R + 1, R - 1, 14, R - 1, 'air')
    for k in range(1, 19):  # the walls go down with the ground
        c.walls(-R - (k + 3) // 5, -k, -R - (k + 3) // 5, R + (k + 3) // 5, -k, R + (k + 3) // 5, BRICK)
    for w in range(3):
        c.walls(-R + w, 0, -R + w, R - w, 8, R - w, BRICK)
    battlement(c, -R, -R, R, R, 9, BRICK)
    for x, z in ((-R, -R), (R, -R), (-R, R), (R, R)):  # corner towers
        c.tube(x, -18, 15, z, 6.4, BRICK, None, 1.6)
        for y in range(1, 16):
            c.disc(x, y, z, 4.9, 'air')
        for y in (0, 8, 15):
            c.disc(x, y, z, 5.2, 'spruce_planks' if y else 'cobblestone')
        round_battlement(c, x, 16, z, 6.4, BRICK)
        sx, sz = (1 if x < 0 else -1), (1 if z < 0 else -1)
        c.box(x + sx * 4, 9, z + sz * 1, x + sx * 6, 11, z + sz * 2, 'air'); c.box(x + sx * 1, 9, z + sz * 4, x + sx * 2, 11, z + sz * 6, 'air')
        c.box(x + sx * 3, 1, z + sz * 3, x + sx * 5, 3, z + sz * 5, 'air')
        for y in range(1, 16):
            c.set(x - sx * 4, y, z, f'ladder[facing={"east" if sx > 0 else "west"},waterlogged=false]')
        c.set(x, 7, z, lamp(hang=True)); c.set(x, 14, z, lamp(hang=True))
        if x == z:
            c.cone(x, 17, z, 6.8, 9, {'dark_oak_planks': 3, 'spruce_planks': 1})
            c.box(x - 1, 17, z - 1, x + 1, 18, z + 1, 'air')
        c.chest(x, 9, z - sz * 3, 'castle', 'south' if sz > 0 else 'north')
        c.guard(x + 1, 9, z, 'skeleton', 'Castle Archer', head='chainmail_helmet', hand='bow')
    # gatehouse
    c.box(-6, 0, R - 5, 6, 13, R + 2, BRICK); c.box(-2, 1, R - 5, 2, 5, R + 2, 'air'); c.box(-1, 6, R - 5, 1, 6, R + 2, 'air')
    c.box(-4, 8, R - 3, 4, 11, R, 'air'); battlement(c, -6, R - 5, 6, R + 2, 14, BRICK); c.box(-3, 8, R - 5, -2, 9, R - 5, 'air')
    for x in range(-2, 3):
        c.set(x, 5, R, 'iron_bars'); c.set(x, 6, R, 'iron_bars') if abs(x) < 2 else None
    c.box(-2, 0, R - 5, 2, 0, R + 6, {'cobblestone': 2, 'dirt_path': 2, 'stone_bricks': 1}); c.box(-2, 1, R + 3, 2, 4, R + 7, 'air')
    for x in (-4, 4):
        c.drape(x, 6, R + 3, 'red', 'south'); c.set(x, 3, R + 3, 'wall_torch[facing=south]')
    c.guard(0, 1, R - 7, 'zombie', 'Gate Warden', head='iron_helmet', chest='chainmail_chestplate', hand='iron_sword', off='shield', health=40)
    # the keep, two floors and a throne
    c.shell(-11, 0, -20, 11, 19, -3, BRICK, floor={'polished_andesite': 3, 'stone_bricks': 2}, roof='spruce_planks')
    battlement(c, -12, -21, 12, -2, 20, BRICK); c.walls(-12, 19, -21, 12, 19, -2, BRICK)
    c.box(-10, 10, -19, 10, 10, -4, 'spruce_planks'); c.box(-3, 10, -12, 3, 10, -5, 'air')
    c.walls(-4, 11, -13, 4, 11, -4, 'spruce_fence'); c.box(-3, 11, -12, 3, 11, -5, 'air')
    c.box(-1, 1, -3, 1, 4, -3, 'air')
    for x in (-11, 11):
        for z in (-17, -12, -7):
            c.box(x, 4, z, x, 6, z, 'iron_bars'); c.box(x, 13, z, x, 15, z, 'iron_bars')
    for x in (-6, 6):
        for z in (-16, -11, -6):
            c.box(x, 1, z, x, 9, z, 'stripped_spruce_log[axis=y]'); c.set(x, 4, z + 1, 'wall_torch[facing=south]')
    c.box(-1, 0, -18, 1, 0, -3, 'red_wool'); c.box(-3, 1, -19, 3, 1, -17, 'polished_andesite'); c.set(0, 2, -18, stairs('dark_oak', 'north')); c.box(0, 3, -19, 0, 4, -19, 'gold_block'); c.drape(-2, 4, -19, 'red', 'south'); c.drape(2, 4, -19, 'red', 'south')
    c.steps(9, 1, -18, 'south', 10, 'spruce', 0); c.box(9, 11, -9, 9, 12, -8, 'air'); c.box(9, 10, -14, 9, 10, -9, 'air')
    c.steps(9, 1, -18, 'south', 10, 'spruce', 0)
    c.box(-9, 11, -18, -9, 13, -12, 'bookshelf'); c.bed(-6, 11, -18, 'north', 'red'); c.chest(-4, 11, -19, 'castle_treasure', 'south'); c.chest(3, 11, -19, 'castle', 'south'); c.set(-7, 11, -10, 'enchanting_table', {'id': 'minecraft:enchanting_table'})
    c.box(3, 1, -12, 5, 1, -8, slab('spruce', 'top')); c.box(-5, 1, -12, -3, 1, -8, slab('spruce', 'top'))
    for q in ((-3, 2, -10), (4, 2, -9)):
        c.set(*q, candle(3))
    c.guard(-8, 1, -8, 'zombie', 'Hollow Knight', head='iron_helmet', chest='iron_chestplate', hand='iron_sword', health=40)
    c.guard(8, 1, -6, 'skeleton', 'Castle Archer', head='chainmail_helmet', hand='bow')
    c.champion(0, 2, -16, 'baron')
    # the yard
    c.box(-20, 0, 2, -12, 0, 12, 'coarse_dirt')
    c.shell(-22, 1, 0, -14, 5, 8, {'oak_planks': 3, 'spruce_planks': 1}); c.gable(-22, 0, -14, 8, 5, 'spruce', 'oak_planks'); c.box(-21, 5, 1, -15, 5, 7, 'air'); c.box(-18, 1, 8, -17, 3, 8, 'air')
    for z in (2, 5):
        c.box(-21, 1, z, -18, 1, z, 'oak_fence')
    c.set(-15, 1, 2, HAY); c.set(-15, 2, 2, HAY); c.set(-15, 1, 3, HAY); c.chest(-15, 1, 6, 'farm', 'west', 'barrel')
    c.shell(13, 1, -4, 22, 5, 5, BRICK, roof='spruce_planks'); c.box(13, 1, 0, 13, 3, 1, 'air')
    c.set(20, 1, -2, 'anvil[facing=west]'); c.furnace(21, 1, 0, 'west', 'blast_furnace', True); c.set(21, 1, 1, 'smithing_table'); c.chest(21, 1, 3, 'arms', 'west'); c.set(16, 1, -3, 'grindstone[face=floor,facing=north]'); c.set(17, 4, 0, lamp(hang=True))
    c.set(0, 0, 8, 'water'); c.walls(-1, 1, 7, 1, 1, 9, 'cobblestone'); c.set(0, 1, 8, 'air')
    # below: the cells
    c.shell(-11, -8, -20, 11, -1, -6, DARKB, floor={'deepslate_tiles': 3, 'cobbled_deepslate': 2}, roof=DARKB)
    c.box(-1, -1, -5, 1, -1, -3, 'stone_bricks')
    for k in range(8):  # stairs down beside the throne
        c.set(-9, -k, -18 + k, stairs('cobblestone', 'north')); c.box(-9, 1 - k, -18 + k, -9, 3 - k, -18 + k, 'air')
    for x in range(-5, 11, 5):
        c.box(x, -7, -20, x, -2, -14, DARKB); c.box(x + 1, -7, -14, x + 4, -3, -14, 'iron_bars') if x < 10 else None
        if x < 10:
            c.box(x + 2, -7, -14, x + 2, -6, -14, 'air'); c.skull(x + 1, -7, -19, 4); c.set(x + 3, -7, -18, HAY)
    c.spawner(3, -7, -9, 'zombie', 'skeleton'); c.chest(8, -7, -19, 'crypt', 'south'); c.chest(10, -7, -8, 'castle', 'west'); c.set(0, -2, -10, lamp('soul_lantern', True)); c.set(7, -2, -10, lamp('soul_lantern', True))
    # time has been at it
    for (x, y, z), s in list(c.b.items()):
        d = math.hypot(x - 27, z - 5)
        if y > 0 and s != 'air' and d < 11 and y > d * .75 + c.r.random():
            c.set(x, y, z, 'air')
    for _ in range(70):
        x, z = 24 + c.r.randint(-6, 6), 5 + c.r.randint(-9, 9)
        if c.b.get((x, 1, z)) == 'air' and c.b.get((x, 0, z)) not in (None, 'air'):
            c.set(x, 1, z, c.pick(BRICK))
    c.crumbs(); c.vines(.015)
    place('old_castle', 'Old Castle', 'Four towers, a keep and the baron who will not leave it. The cells are under the throne.', c, land(PLAINS, FOREST, TAIGA, MEADOW, SAVANNA, HILLS), 'land', 9, 'large', icon='stone_bricks')


def windmill():
    c = Build('windmill')
    c.roots(7, 9, STONE)
    c.disc(0, 0, 0, 7.4, STONE)
    for y in range(1, 20):
        r = 6.6 - y * .12
        c.disc(0, y, 0, r - 1, 'air'); c.ring(0, y, 0, r, STONE if y < 6 else {'white_terracotta': 5, 'birch_planks': 2, 'smooth_sandstone': 1})
    for y in (6, 12, 18):
        c.disc(0, y, 0, 6.4 - y * .12, 'spruce_planks')
    c.cone(0, 20, 0, 6, 8, {'dark_oak_planks': 4, 'spruce_planks': 1})
    for y in range(1, 19):
        c.set(0, y, -3, 'ladder[facing=south,waterlogged=false]'); c.set(0, y, -4, 'spruce_planks')
    c.box(-1, 1, 5, 1, 3, 7, 'air'); c.box(-1, 0, 7, 1, 0, 9, PATH); c.gate(0, 1, 6, 'north', 'spruce'); c.box(-1, 1, 6, -1, 3, 6, 'spruce_planks'); c.box(1, 1, 6, 1, 3, 6, 'spruce_planks'); c.set(0, 3, 6, 'spruce_planks')
    # four sails on an axle, which the Create plugin turns; about a third of the cloth is wool
    # and catches its wind, or they would race
    w = c.work('create', 0, 1, 0)
    log_z, log_y = 'stripped_spruce_log[axis=z]', 'stripped_spruce_log[axis=y]'
    w.line(0, 17, 1, 0, 17, 6, 'create:shaft[axis=z]', log_z); w.put(0, 17, 7, 'create:windmill_bearing[facing=south]', log_z); w.start(0, 17, 7)
    for a in range(4):
        t = a * TAU / 4 + .35
        dx, dy = math.cos(t), math.sin(t)
        last = (0, 17)
        for k in range(1, 15):
            x, y = round(dx * k), 17 + round(dy * k)
            for q in ((x, last[1]), (x, y)):  # its blocks touch with their sides, as glue wants it
                c.set(*q, 8, 'spruce_fence' if k > 2 else 'spruce_planks')
            last = (x, y)
            if k > 3:
                for h in (1, 2, 3):
                    q = (round(dx * k - dy * h), 17 + round(dy * k + dx * h), 8)
                    if q not in c.b and c.r.random() < .92:
                        c.set(*q, 'white_wool' if c.r.random() < .35 else 'white_concrete')
    c.set(0, 17, 8, 'stripped_spruce_log[axis=z]')
    w.glue(-15, 3, 8, 15, 32, 8)
    c.set(3, 1, 2, HAY); c.set(3, 1, 1, HAY); c.set(3, 2, 1, HAY); c.chest(-3, 1, 2, 'farm', 'east'); c.chest(-3, 1, 1, 'farm', 'east', 'barrel')
    w.put(0, 7, 0, 'create:cogwheel[axis=y]', 'smooth_stone'); w.put(1, 7, 0, 'create:millstone', 'grindstone[face=floor,facing=north]'); w.put(-1, 7, 0, 'create:millstone', 'smooth_stone_slab[type=bottom,waterlogged=false]')
    w.line(0, 8, 0, 0, 16, 0, 'create:shaft[axis=y]', log_y); w.put(0, 17, 0, 'create:gearbox[axis=x]', log_y)
    c.chest(3, 13, 0, 'cabin', 'west'); c.bed(-2, 13, 1, 'south', 'white'); c.set(2, 5, 0, lamp(hang=True)); c.set(2, 11, 0, lamp(hang=True)); c.set(2, 17, 0, lamp(hang=True))
    c.box(9, 0, -8, 17, 0, 6, 'farmland[moisture=7]')
    for x in range(9, 18):
        for z in range(-8, 7):
            c.set(x, 0, z, 'water') if x == 13 else c.set(x, 1, z, f'wheat[age={c.r.randint(4, 7)}]')
    c.mob(-9, 1, 3, 'cow'); c.mob(-9, 1, -3, 'sheep'); c.mob(2, 1, -1, 'villager')
    place('windmill', 'Windmill', 'It still turns when nobody looks. Bread is on the first floor.', c, land(PLAINS, SAVANNA, MEADOW), 'land', 10, 'medium', icon='wheat')


def lighthouse():
    c = Build('lighthouse')
    rock = {'stone': 4, 'andesite': 2, 'cobblestone': 2, 'mossy_cobblestone': 1}
    c.blob(0, -3, 0, 12, 5, 12, rock, .2); c.roots(9, 14, rock); c.disc(0, 1, 0, 8, {'stone_bricks': 3, 'cobblestone': 2})
    for y in range(2, 40):
        r = 6.6 - y * .05  # never so narrow that the stair cuts the wall
        c.disc(0, y, 0, r - 1.2, 'air'); c.ring(0, y, 0, r, ('red_terracotta' if (y // 6) % 2 else 'white_concrete') if y > 4 else 'stone_bricks', 1.3)
    for y in (10, 18, 26, 34):
        c.disc(0, y, 0, 6.6 - y * .05 - 1.2, 'spruce_planks')
    c.disc(0, 40, 0, 6.2, 'smooth_stone'); c.ring(0, 41, 0, 6.2, 'iron_bars')
    c.tube(0, 41, 45, 0, 3.6, 'glass', 'air'); c.box(0, 41, 0, 0, 42, 0, 'waxed_copper_block'); c.box(-1, 43, -1, 1, 45, 1, 'ochre_froglight[axis=y]'); c.disc(0, 46, 0, 4.4, 'waxed_cut_copper'); c.cone(0, 47, 0, 3.6, 4, 'waxed_oxidized_cut_copper'); c.set(0, 52, 0, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    c.spiral(0, 2, 40, 0, 3, 'spruce', 'stripped_spruce_log[axis=y]')
    c.box(-3, 41, 0, -3, 42, 0, 'air')
    c.box(-1, 2, 4, 1, 4, 7, 'air')
    c.steps(0, -2, 11, 'north', 4, 'cobblestone', 1, 'cobblestone')
    for y in (7, 15, 23, 31):
        for dx, dz in ((1, 0), (-1, 0), (0, -1)):
            wall = [d for d in range(3, 8) if c.get(dx * d, y, dz * d) not in (None, 'air') and 'slab' not in c.get(dx * d, y, dz * d)]
            for d in wall:
                c.set(dx * d, y, dz * d, 'glass_pane' if d == wall[-1] else 'air')
    c.chest(-3, 11, 1, 'ship', 'east'); c.bed(-2, 19, 2, 'east', 'blue'); c.chest(-3, 27, 0, 'tower', 'east'); c.chest(-1, 41, -2, 'lighthouse', 'south'); c.set(-2, 11, -3, 'cartography_table'); c.set(-3, 19, -1, 'crafting_table')
    c.guard(-2, 2, -2, 'drowned', 'Drowned Keeper', hand='trident', health=36); c.guard(-2, 11, 2, 'drowned', 'Wrecker'); c.guard(-2, 27, 2, 'drowned', 'Wrecker')
    place('lighthouse', 'Lighthouse', 'The lamp is lit. The keeper came up from below.', c, land(BEACH, ['stony_shore']), 'land', 22, 'medium', icon='lantern')


def mage_tower():
    c = Build('mage')
    wall = {'purpur_block': 1, 'deepslate_bricks': 5, 'deepslate_tiles': 3, 'polished_deepslate': 1}
    c.roots(8, 10, wall); c.disc(0, 0, 0, 8.4, wall)
    lean = lambda y: round(math.sin(y / 11) * 2.4)
    for y in range(1, 45):
        r = 6.5 + (1.5 if y > 34 else 0) + (.8 if y < 4 else 0)
        c.disc(lean(y), y, 0, r - 1.2, 'air'); c.ring(lean(y), y, 0, r, wall, 1.4)
        if y % 11 == 0:
            c.disc(lean(y), y, 0, r - .2, 'dark_oak_planks')
    c.cone(lean(45), 45, 0, 9, 18, {'warped_planks': 3, 'dark_prismarine': 2}); c.box(lean(45), 63, 0, lean(45), 66, 0, 'end_rod[facing=up]')
    def way_up():  # where the tower leans on, two ladders side by side for a bit
        for y in range(1, 45):
            for x in {lean(y - 1), lean(y), lean(y + 1)}:
                c.set(x, y, -4, 'ladder[facing=south,waterlogged=false]'); c.set(x, y, -5, 'deepslate_bricks')
    way_up()
    for y in range(1, 45):
        x = lean(y)
        if y % 11 == 6:
            for q in ((6, 0), (-6, 0), (0, 6)):
                c.box(x + q[0] - (abs(q[1]) > 0), y, q[1] - (abs(q[0]) > 0), x + q[0] + (abs(q[1]) > 0), y + 2, q[1] + (abs(q[0]) > 0), 'purple_stained_glass')
        if y % 11 == 9:
            c.set(x + 2, y + 1, 2, lamp('soul_lantern', True))
    c.box(-1, 1, 5, 1, 3, 8, 'air'); c.box(-1, 0, 6, 1, 0, 10, 'polished_deepslate')
    # a floor each: garden, library, laboratory, study
    x = lean(12)
    for a in range(10):
        t = a / 10 * TAU + .3
        q = (x + round(math.cos(t) * 5), round(math.sin(t) * 5))
        if q[1] > -4 or abs(q[0] - x) > 1:
            c.box(q[0], 12, q[1], q[0], 15, q[1], 'bookshelf')
    c.set(x, 12, 1, 'enchanting_table', {'id': 'minecraft:enchanting_table'}); c.chest(x + 3, 12, 0, 'mage', 'west')
    x = lean(23)
    for k in (-2, 0, 2):
        c.set(x + 4, 23, k, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    c.set(x - 4, 23, 0, 'water_cauldron[level=3]'); c.chest(x - 4, 23, 2, 'witch', 'east'); c.set(x, 23, 3, 'crying_obsidian'); c.set(x, 24, 3, 'dragon_egg') if False else c.set(x, 24, 3, 'amethyst_cluster[facing=up,waterlogged=false]')
    x = lean(34)
    c.disc(x, 33, 0, 7, {'polished_deepslate': 2, 'purpur_block': 1}); way_up()
    c.chest(x + 5, 34, 2, 'mage_treasure', 'west'); c.chest(x - 5, 34, 2, 'mage', 'east'); c.lectern(x, 34, 4)
    for q in ((4, -3), (-4, -3), (4, 4), (-4, 4)):
        c.box(x + q[0], 34, q[1], x + q[0], 36, q[1], 'purpur_pillar[axis=y]'); c.set(x + q[0], 37, q[1], 'sea_lantern')
    c.set(2, 1, -2, 'crafting_table'); c.set(-3, 1, 1, 'potted_warped_fungus'); c.pot(3, 1, 2, 'pots')
    c.guard(lean(12) - 2, 12, 2, 'vindicator', 'Enchanted Servant', head='golden_helmet', hand='golden_axe')
    c.guard(lean(23), 23, 0, 'witch', 'Apprentice'); c.guard(2, 1, 0, 'vindicator', 'Enchanted Servant', head='golden_helmet', hand='golden_axe')
    c.champion(lean(34), 34, 1, 'arcanist')
    place('mage_tower', "Arcanist's Tower", 'It leans, and should have fallen long ago. The one at the top holds it up by being angry.', c, land(FOREST, DARK, TAIGA, SWAMP, MEADOW, HILLS), 'land', 9, 'medium', icon='enchanting_table')


def fort():
    c = Build('fort')
    c.patch(24, TROD, rough=.1)
    c.clear(22, 9)
    for a in range(0, 150):
        t = a / 150 * TAU
        x, z = round(math.cos(t) * 22), round(math.sin(t) * 22)
        if abs(math.atan2(math.sin(t - TAU / 4), math.cos(t - TAU / 4))) > .14:
            h = 5 + (a % 3 == 0)
            c.box(x, -8, z, x, h, z, log('spruce_log')); c.set(x, h + 1, z, 'spruce_fence') if a % 3 == 0 else None
            x, z = round(math.cos(t) * 20.6), round(math.sin(t) * 20.6)
            c.set(x, 3, z, slab('spruce', 'top'))
    for a in (.4, 1.2, 2.0, 2.8):  # towers at the wall
        t = a / 3.2 * TAU + .5
        x, z = round(math.cos(t) * 19), round(math.sin(t) * 19)
        for p in ((-2, -2), (2, -2), (-2, 2), (2, 2)):
            c.box(x + p[0], -4, z + p[1], x + p[0], 12, z + p[1], log('dark_oak_log'))
        c.box(x - 2, 8, z - 2, x + 2, 8, z + 2, 'dark_oak_planks'); c.walls(x - 3, 9, z - 3, x + 3, 9, z + 3, 'dark_oak_fence'); c.box(x - 3, 8, z - 3, x + 3, 8, z + 3, 'dark_oak_planks')
        c.box(x - 3, 13, z - 3, x + 3, 13, z + 3, slab('dark_oak'))
        for y in range(1, 9):
            c.set(x, y, z, log('stripped_dark_oak_log')); c.set(x, y, z + 1, 'ladder[facing=south,waterlogged=false]')
        c.guard(x + 1, 9, z, 'pillager', 'Bandit', hand='crossbow')
    for x in (-3, 3):
        c.box(x, 0, 22, x, 8, 22, log('dark_oak_log')); c.drape(x, 6, 23, 'black', 'south')
    c.box(-3, 8, 22, 3, 8, 22, log('dark_oak_log', 'x'))
    # the chief's hall
    c.box(-8, 0, -14, 8, 0, -4, 'spruce_planks'); c.shell(-8, 1, -14, 8, 6, -4, {'spruce_planks': 4, 'dark_oak_planks': 1}); c.box(-7, 6, -13, 7, 6, -5, 'air'); c.gable(-8, -14, 8, -4, 6, 'dark_oak', 'spruce_planks', 'x')
    c.box(-1, 1, -4, 1, 3, -4, 'air'); c.box(-4, 1, -10, 4, 1, -8, slab('spruce', 'top')); c.set(0, 0, -9, 'netherrack')
    for x in (-7, 7):
        for z in (-13, -5):
            c.box(x, 1, z, x, 6, z, log('stripped_dark_oak_log'))
    c.set(0, 1, -13, stairs('dark_oak', 'north')); c.skull(-1, 1, -13, 8); c.skull(1, 1, -13, 8); c.chest(-6, 1, -13, 'bandit_hoard', 'south'); c.chest(6, 1, -13, 'arms', 'south'); c.set(-4, 5, -9, lamp(hang=True)); c.set(4, 5, -9, lamp(hang=True))
    c.set(-3, 2, -9, candle(3)); c.set(2, 2, -9, 'cake[bites=2]')
    tent(c, -14, 2, 'gray', l=6); tent(c, 12, 0, 'brown', l=6); tent(c, 10, 9, 'gray', 'x', l=6)
    c.set(0, 0, 4, 'netherrack'); c.set(0, 1, 4, fire()); c.box(-3, 1, 4, -3, 1, 6, log('stripped_spruce_log', 'z')); c.box(3, 1, 3, 3, 1, 5, log('stripped_spruce_log', 'z'))
    # a cage, with somebody who will be glad to see you
    c.box(-12, 0, 10, -8, 0, 14, 'cobblestone'); c.walls(-12, 1, 10, -8, 3, 14, 'iron_bars'); c.box(-12, 4, 10, -8, 4, 14, slab('spruce')); c.box(-11, 1, 11, -9, 3, 13, 'air'); c.gate(-10, 1, 10, 'south', 'oak')
    c.mob(-10, 1, 12, 'villager'); c.mob(-11, 1, 12, 'villager')
    c.chest(-14, 1, -4, 'bandits', 'east', 'barrel'); c.box(-15, 1, -3, -14, 1, -2, HAY); c.set(14, 1, -5, 'target[power=0]'); c.set(14, 2, -5, 'target[power=0]')
    for q in ((4, 1, 8), (-4, 1, 9)):
        c.guard(*q, 'pillager', 'Bandit', hand='crossbow')
    c.guard(-5, 1, -6, 'vindicator', 'Bandit Cutthroat', hand='iron_axe', health=34); c.guard(5, 1, -6, 'vindicator', 'Bandit Cutthroat', hand='iron_axe', health=34); c.mob(6, 1, 2, 'ravager') if False else None
    c.champion(0, 1, -11, 'chief')
    place('bandit_fort', 'Bandit Fort', 'Palisade, towers and a chief with a price on their head. There are people in the cage.', c, land(PLAINS, TAIGA, SAVANNA, FOREST, SNOW), 'land', 10, 'medium', icon='crossbow')


def inn():
    c = Build('inn')
    wood, beam = 'white_terracotta', log('dark_oak_log')
    c.patch(15, PATH, rough=.4); c.box(-9, -6, -6, 9, 0, 6, STONE); c.box(-9, 0, -6, 9, 0, 6, 'spruce_planks')
    for f in (0, 1):
        y = 1 + f * 5
        o = f  # the upper floor juts out
        c.shell(-9 - o, y, -6 - o, 9 + o, y + 4, 6 + o, wood); c.box(-9 - o, y + 4, -6 - o, 9 + o, y + 4, 6 + o, 'spruce_planks')
        for x in range(-9 - o, 10 + o, 6 if not f else 5):
            for z in (-6 - o, 6 + o):
                c.box(x, y, z, x, y + 4, z, beam)
        for z in range(-6 - o, 7 + o, 6 if not f else 7):
            for x in (-9 - o, 9 + o):
                c.box(x, y, z, x, y + 4, z, beam)
        for x in (-6, 0 if f else -5, 6):
            for z in (-6 - o, 6 + o):
                c.box(x, y + 1, z, x + 1, y + 2, z, 'glass_pane')
        for z in (-3, 3):
            for x in (-9 - o, 9 + o):
                c.box(x, y + 1, z, x, y + 2, z, 'glass_pane')
    c.gable(-10, -7, 10, 7, 11, 'dark_oak', {'white_terracotta': 3, 'spruce_planks': 1}, 'x')
    c.box(-9, 11, -6, 9, 11, 6, 'air')
    c.gate(0, 1, 6, 'north', 'dark_oak'); c.gate(1, 1, 6, 'north', 'dark_oak', 'right'); c.box(0, 3, 6, 1, 3, 6, beam)
    c.box(4, 1, -5, 4, 1, 0, 'barrel[facing=up,open=false]'); c.box(5, 1, 0, 7, 1, 0, slab('spruce', 'top'))
    for z in (-4, -2):
        c.box(8, 1, z, 8, 2, z, 'barrel[facing=west,open=false]')
    c.chest(8, 1, -5, 'inn', 'west', 'barrel'); c.set(4, 2, -2, 'potted_dandelion')
    for x, z in ((-6, 3), (-6, -1), (-1, 2)):
        c.set(x, 1, z, 'spruce_fence'); c.set(x, 2, z, 'spruce_pressure_plate[powered=false]'); c.set(x - 1, 1, z, stairs('spruce', 'west')); c.set(x + 1, 1, z, stairs('spruce', 'east'))
    c.box(-9, 0, -2, -8, 21, 0, 'bricks'); c.box(-9, 22, -2, -8, 22, 0, slab('brick')); c.set(-8, 22, -1, fire()); c.set(-8, 1, -1, fire()); c.set(-8, 2, -1, 'air')
    c.steps(-2, 1, -5, 'east', 5, 'spruce', 0); c.box(-3, 5, -5, 3, 5, -5, 'air'); c.steps(-2, 1, -5, 'east', 5, 'spruce', 0)
    for x in (-4, 3):
        c.box(x, 6, 0, x, 9, 6, 'spruce_planks')
    c.box(-9, 6, 0, 9, 9, 0, 'spruce_planks')
    for x in (-6, 0, 6):
        c.gate(x, 6, 0, 'south', 'spruce'); c.bed(x + 1, 6, 4, 'south', c.r.choice(['red', 'blue', 'green'])); c.chest(x - 1, 6, 5, 'cabin', 'north'); c.set(x, 9, 3, lamp(hang=True))
    for x in (-6, 0, 6):
        c.set(x, 4, 1, lamp(hang=True)); c.set(x, 9, -3, lamp(hang=True))
    c.box(3, 3, 8, 3, 4, 8, 'dark_oak_fence'); c.box(3, 1, 8, 3, 2, 8, 'dark_oak_fence'); c.set(2, 4, 8, 'dark_oak_fence'); c.set(2, 3, 8, lamp(hang=True))
    c.shell(11, 0, -5, 17, 4, 3, 'spruce_planks', floor='coarse_dirt'); c.box(11, 1, -5, 17, 3, 3, 'air')
    for x in (11, 17):
        for z in (-5, -1, 3):
            c.box(x, 0, z, x, 4, z, beam)
    c.box(11, 1, -5, 17, 1, -5, 'spruce_fence'); c.box(17, 1, -5, 17, 1, 3, 'spruce_fence'); c.set(15, 1, -4, HAY); c.set(16, 1, -4, HAY); c.box(11, 5, -6, 18, 5, 4, slab('dark_oak')); c.box(10, 5, -6, 10, 5, 4, 'dark_oak_planks')
    c.mob(14, 1, -1, 'horse', Tame=Byte(1)); c.mob(6, 1, -3, 'villager', VillagerData={'profession': 'minecraft:butcher', 'level': 2, 'type': 'minecraft:plains'}); c.mob(-5, 1, 1, 'villager', VillagerData={'profession': 'minecraft:cartographer', 'level': 3, 'type': 'minecraft:plains'})
    c.mob(-2, 1, 4, 'wandering_trader', DespawnDelay=0); c.mob(-3, 1, 0, 'cat')
    place('crossroads_inn', 'Crossroads Inn', 'Warm beds, a full bar, and guests who trade. The only place out here where nobody wants to eat you.', c, land(PLAINS, FOREST, TAIGA, SAVANNA, MEADOW), 'land', 10, 'medium', icon='red_bed')


def abbey():
    c = Build('abbey')
    s = {'stone_bricks': 6, 'mossy_stone_bricks': 4, 'cracked_stone_bricks': 2, 'mossy_cobblestone': 1}
    W, L, H = 9, 22, 17
    c.box(-W, -8, -L, W, 0, L, s); c.box(-W, 0, -L, W, 0, L, {'stone_bricks': 2, 'moss_block': 2, 'polished_andesite': 2})
    c.box(-W + 1, 1, -L + 1, W - 1, H + 3, L - 1, 'air')
    c.walls(-W, 1, -L, W, H, L, s)
    for z in range(-L + 4, L - 2, 6):
        for x in (-W, W):  # tall windows between buttresses
            for y in range(4, 13):
                for w in (0, 1, 2):
                    if y < 12 or w == 1:
                        c.set(x, y, z + w, c.pick({'glass_pane': 2, 'blue_stained_glass_pane': 2, 'air': 3, 'light_blue_stained_glass_pane': 1}))
            e = 1 if x > 0 else -1
            c.box(x + e, -6, z - 2, x + e * 2, 12, z - 2, s); c.set(x + e, 13, z - 2, stairs('stone_brick', 'west' if e > 0 else 'east'))
    for z in (-L, L):  # a rose window
        for x in range(-4, 5):
            for y in range(6, 15):
                d = math.hypot(x, y - 10)
                if d < 4.3:
                    c.set(x, y, z, 'stone_bricks' if 2.4 < d < 3.0 else c.pick({'red_stained_glass': 2, 'blue_stained_glass': 2, 'yellow_stained_glass': 1, 'air': 1}))
    c.box(-2, 1, L, 2, 5, L, 'air')
    for z in range(-L + 6, L - 3, 6):
        for x in (-5, 5):
            c.box(x, 1, z, x, H - 2, z, 'stone_bricks'); c.box(x - 1, 1, z - 1, x + 1, 1, z + 1, 'chiseled_stone_bricks')
        for k in range(10):
            a = k / 9 * TAU / 2
            c.set(round(math.cos(a) * 5), H - 2 + round(math.sin(a) * 4), z, 'stone_bricks')
    c.gable(-W, -L, W, L, H + 1, 'dark_oak', s)
    for (x, y, z), b in list(c.b.items()):  # the roof has come down in the middle
        if y > 2 and b != 'air':
            top = 4 + abs(z - 3) * .9 + math.sin(x * .9) * 1.5 + c.r.random()
            if y > top:
                c.set(x, y, z, 'air')
    for z in range(-10, 15, 3):
        for x in ((-4, -2), (2, 4)):
            c.box(x[0], 1, z, x[1], 1, z, stairs('spruce', 'south')) if c.r.random() < .7 else None
    c.box(-3, 1, -19, 3, 1, -16, 'polished_andesite'); c.box(-1, 2, -18, 1, 2, -18, 'smooth_quartz'); c.set(0, 3, -18, candle(4)); c.chest(3, 2, -19, 'abbey', 'south')
    # a tree has moved in
    c.box(-2, 0, 4, 2, 0, 8, 'grass_block[snowy=false]'); c.tree(0, 1, 6, 9, 'oak', r=5)
    c.crumbs(); c.rubble(8, 30, s); c.vines(.04)
    # the crypt
    c.shell(-W, -9, -L, W, -1, 4, DARKB, floor={'deepslate_tiles': 2, 'soul_soil': 1}, roof=DARKB)
    c.box(-3, -1, -15, -1, 0, -10, 'air')
    c.steps(-2, -8, -7, 'north', 9, 'cobbled_deepslate', 1, 'cobbled_deepslate'); c.box(-3, 0, -15, -1, 3, -15, 'air')
    for z in (-19, -3, 1):
        for x in (-6, 6, 2):
            c.box(x - 1, -8, z - 1, x + 1, -8, z + 1, 'polished_deepslate') if z != -19 or x != 2 else None
            c.set(x, -7, z, candle(2)) if z != -19 or x != 2 else None
    for x in (-W + 1, W - 1):
        for z in range(-20, 3, 4):
            c.skull(x, -8, z, 4); c.set(x, -3, z, lamp('soul_lantern', True))
    c.chest(5, -8, -21, 'crypt', 'south'); c.chest(-5, -8, -21, 'crypt_treasure', 'south'); c.spawner(6, -8, 3, 'skeleton', 'zombie')
    c.guard(4, 1, 0, 'skeleton', 'Restless Bones', head='chainmail_helmet', hand='bow'); c.guard(-4, 1, -8, 'zombie', 'Risen Monk', head={'id': 'minecraft:leather_helmet', 'count': 1}, hand='stone_shovel'); c.guard(4, -8, -8, 'zombie', 'Risen Monk', hand='iron_shovel', health=30); c.guard(-5, -8, 0, 'skeleton', 'Restless Bones', hand='bow')
    c.champion(4, -8, -16, 'gravekeeper')
    place('ruined_abbey', 'Ruined Abbey', 'A tree says the prayers now. Somebody is still digging in the crypt.', c, land(FOREST, DARK, PLAINS, SWAMP, MEADOW), 'land', 10, 'large', icon='bell')


def pagoda():
    c = Build('pagoda')
    c.roots(12, 9, {'stone_bricks': 2, 'cobblestone': 1}, shape='square')
    c.box(-12, 0, -12, 12, 0, 12, {'stone_bricks': 4, 'polished_andesite': 2}); c.box(-11, 1, -11, 11, 1, 11, 'polished_andesite'); c.steps(0, 1, 13, 'north', 1, 'stone_brick', 2)
    for f in range(5):
        r, y = 9 - f * 1.5, 2 + f * 7
        r = int(r)
        c.box(-r, y - 1, -r, r, y - 1, r, 'cherry_planks') if not f else None; c.box(-r, y, -r, r, y + 5, r, 'air')
        c.walls(-r + 1, y, -r + 1, r - 1, y + 4, r - 1, {'cherry_planks': 1}); c.walls(-r + 1, y + 1, -r + 1, r - 1, y + 3, r - 1, 'white_terracotta')
        for x in range(-r + 1, r, max(2, r - 1)):
            for z in range(-r + 1, r, max(2, r - 1)):
                if r - 1 in (abs(x), abs(z)):
                    c.box(x, y, z, x, y + 5, z, 'stripped_cherry_log[axis=y]')
        for s, (dx, dz) in SIDES.items():
            c.box(dx * (r - 1) - abs(dz), y, dz * (r - 1) - abs(dx), dx * (r - 1) + abs(dz), y + 2, dz * (r - 1) + abs(dx), 'air')
            c.set(dx * r, y + 3, dz * r, lamp(hang=True)) if f else None
        w = r + 3  # a wide roof that turns up at its corners
        for k in range(4):
            q = w - k
            c.walls(-q, y + 5 + k // 2, -q, q, y + 5 + k // 2, q, slab('dark_prismarine', 'top' if k % 2 else 'bottom'))  # half a block at a time, without a slit
            if k == 0:
                for x in (-q, q):
                    for z in (-q, q):
                        c.set(x, y + 6, z, 'dark_prismarine'); c.set(x, y + 7, z, slab('dark_prismarine')); c.set(x, y + 4, z, lamp(hang=True)); c.set(x, y + 5, z, 'dark_prismarine')
        c.box(-r + 1, y + 6, -r + 1, r - 1, y + 6, r - 1, 'cherry_planks')
        if f < 4:
            for h in range(y, y + 7):
                c.set(0, h, -1 if f < 4 else 0, 'stripped_cherry_log[axis=y]'); c.set(0, h, 0, 'ladder[facing=south,waterlogged=false]')
    for h in range(2, 31):
        c.set(0, h, -1, 'stripped_cherry_log[axis=y]'); c.set(0, h, 0, 'ladder[facing=south,waterlogged=false]')
    y = 37
    for k in range(4):
        c.box(-3 + k, y - 1 + k, -3 + k, 3 - k, y - 1 + k, 3 - k, 'dark_prismarine')
    c.box(0, y + 3, 0, 0, y + 8, 0, 'waxed_copper_block'); c.set(0, y + 9, 0, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    c.chest(4, 2, -5, 'shrine', 'south'); c.set(-4, 2, -5, 'cherry_shelf[facing=south,powered=false,side_chain=unconnected,waterlogged=false]') if False else c.pot(-4, 2, -5, 'pots'); c.chest(3, 16, 0, 'pagoda', 'west'); c.chest(1, 30, 1, 'pagoda_treasure', 'north')
    for x, z in ((-10, 10), (10, 10), (-10, -10), (10, -10)):
        c.set(x, 2, z, 'stone_brick_wall'); c.set(x, 3, z, lamp())
    for f, n in ((0, 2), (1, 2), (2, 1), (3, 1)):
        for k in range(n):
            c.guard(-2 + 4 * k, 2 + f * 7, 3, 'stray' if f % 2 else 'zombie', 'Jade Sentinel', head='golden_helmet', chest='copper_chestplate', hand='bow' if f % 2 else 'golden_spear', health=30)
    place('jade_pagoda', 'Jade Pagoda', 'Five floors, each guarded. The best is always kept at the top.', c, land(MEADOW, JUNGLE, FOREST), 'land', 8, 'medium', icon='cherry_sapling')


def wreck(hull='spruce', envelope='white', torn=True, name='skywreck'):
    c = Build(name)
    # hull
    for z in range(-15, 16):
        t = z / 15
        w = 4.6 * math.sqrt(max(0.02, 1 - abs(t) ** 2.6))
        for x in range(-6, 7):
            for y in range(0, 6):
                q = w * math.sqrt(max(0, (y + 1.2) / 6.2))
                if abs(x) <= q:
                    edge = abs(x) > q - 1 or y == 0 or abs(z) > 13
                    c.set(x, y, z, (f'{hull}_planks' if (y + z) % 7 else f'stripped_{hull}_log[axis=z]') if edge else 'air' if y < 4 else f'{hull}_planks' if y == 4 else 'air')
    for z in range(-13, 14):
        for x in range(-5, 6):
            if (x, 5, z) in c.b and c.b[(x, 5, z)] != 'air':
                c.set(x, 6, z, f'{hull}_fence')
    return c


def skywreck():
    c = wreck()
    for (x, y, z) in list(c.b):  # broken in the middle
        if abs(z - 2) < 2 + c.r.random() * 2 and y > 0 or c.r.random() < .06:
            c.set(x, y, z, 'air')
    c.crumbs()
    c.patch(13, {'coarse_dirt': 4, 'gravel': 1, 'dirt': 2}, 0, .4) if False else None
    for x in range(-14, 15):  # the gas bag lies across the ground beside it
        for z in range(-17, 18):
            d = ((x - 9) / 8) ** 2 + (z / 17) ** 2
            if d < 1 and x > 4:
                h = round(5.5 * math.sqrt(1 - d) * (.6 + .4 * math.sin(z * .6)))
                if h > 0:
                    c.set(x, h, z, 'orange_wool' if (z + 20) // 4 % 2 else 'white_wool')
                    for y in range(1, h):
                        if (x, y, z) not in c.b:
                            c.set(x, y, z, 'air')
    c.line((0, 5, -4), (-9, 1, -7), log('stripped_spruce_log')); c.line((0, 5, 7), (4, 9, 7), log('stripped_spruce_log'))
    c.set(0, 1, -12, 'blast_furnace[facing=south,lit=false]', {'id': 'minecraft:blast_furnace'}); c.chest(1, 1, -10, 'airship', 'west'); c.chest(-1, 1, 9, 'caravan', 'east'); c.set(2, 5, 12, 'barrel[facing=up,open=false]')
    for q in ((-7, 0), (-8, 4), (-6, 9), (6, -14)):
        c.set(q[0], 1, q[1], c.r.choice(['spruce_planks', HAY, 'barrel[facing=north,open=false]', 'waxed_copper_block']))
    c.guard(-3, 5, 9, 'zombie', 'Fallen Aeronaut', head='leather_helmet', chest='leather_chestplate', hand='iron_pickaxe'); c.guard(-6, 1, -3, 'zombie', 'Fallen Aeronaut', head='leather_helmet', hand='iron_axe'); c.guard(-7, 1, 6, 'skeleton', 'Fallen Lookout', head='leather_helmet', hand='bow')
    place('airship_wreck', 'Airship Wreck', 'It came down hard. The engine may still be worth something.', [c], land(DESERT, SAVANNA, PLAINS, BADLANDS, TAIGA, SNOW), 'land', 9, 'medium', adapt='beard_thin', icon='elytra')


def colosseum():
    c = Build('colosseum')
    s = {'sandstone': 4, 'cut_sandstone': 5, 'smooth_sandstone': 4}
    A, B = 34, 27  # half axes of the outer wall
    for x in range(-A - 6, A + 7):
        for z in range(-B - 6, B + 7):
            d = math.hypot(x / A, z / B)
            i = math.hypot(x / 19, z / 13)
            a = math.atan2(z / B, x / A)
            arch = math.cos(a * 28)
            if d <= 1.02 and i > 1:
                f = (d * 34 - 19) / 15  # 0 inside .. 1 outside
                h = 4 + round(max(0, min(1, f / .8)) * 9)
                wall = d > .955
                gate = abs(z) < 3 and abs(x) > 15 or abs(x) < 3 and z > 10
                top = 19 if wall else h
                if wall and a > -2.6 and a < -1.3:
                    top = 13 + round(math.sin(a * 9) * 2)
                for y in range(-14 if d > .93 else 0, top + 1):
                    if gate and 1 <= y <= 5:
                        c.set(x, y, z, 'air')
                    elif wall and y > 0 and y % 7 in (2, 3, 4, 5) and arch > .25 and y < 19 and d < .99 + .1:
                        c.set(x, y, z, 'air')
                    elif wall or y in (top, 0) or i < 1.12 or y < 0 or (gate and y < 8):
                        c.set(x, y, z, 'chiseled_sandstone' if wall and y % 7 == 6 else c.pick(s) if wall or y != top else 'smooth_sandstone')
                    elif 1 <= y <= top - 1:
                        c.set(x, y, z, 'air' if 1 <= y <= 4 and .72 < d < .9 else c.pick(s) if y > top - 3 else 'air' if y < 5 else c.pick(s))
                if not wall and not gate:
                    for y in range(top + 1, 21):
                        c.set(x, y, z, 'air')
            elif i <= 1:
                c.set(x, 0, z, c.pick({'sand': 8, 'coarse_dirt': 1, 'smooth_sandstone': 1}) if i < .93 else 'red_sand')
                c.set(x, -1, z, 'sandstone')
                for y in range(1, 21):
                    c.set(x, y, z, 'air')
    c.box(-2, 0, -2, 2, 0, 2, 'smooth_red_sandstone'); c.seal(0, 1, 0, 'chiseled_red_sandstone')
    c.steps(0, 1, -10, 'north', 4, 'smooth_sandstone', 1, 'cut_sandstone')  # from the sand up to the seats
    for x, z in ((-12, -6), (12, -6), (-12, 6), (12, 6)):
        c.box(x, 1, z, x, 3 + c.r.randint(0, 4), z, 'sandstone_wall'); c.box(x, 0, z, x, 1, z, 'chiseled_sandstone')
    for k in range(8):
        a = k / 8 * TAU + .39
        x, z = round(math.cos(a) * 32.7), round(math.sin(a) * 25.9)
        if c.get(x, 19, z) not in (None, 'air'):
            c.flag(x, 20, z, 'red' if k % 2 else 'yellow', 0)
    # the box of honour stands on the seats
    c.box(-3, 5, -20, 3, 9, -17, s); c.box(-3, 10, -20, 3, 10, -17, 'red_wool'); c.box(-3, 11, -20, 3, 16, -17, 'air'); c.steps(0, 7, -14, 'north', 3, 'smooth_sandstone', 1, 'cut_sandstone')
    c.set(0, 11, -20, stairs('birch', 'north')); c.chest(2, 11, -20, 'arena', 'south')
    for x, z in ((-26, 7), (26, -7), (-12, -20), (12, 20)):
        c.chest(x, 1, z, 'arms' if x < 0 else 'arena', 'north') if (x, 1, z) in c.b and (x, 0, z) in c.b else None
    c.guard(-10, 1, 0, 'zombie', 'Pit Fighter', head='golden_helmet', hand='iron_sword', off='shield', health=30); c.guard(10, 1, 3, 'husk', 'Pit Fighter', head='golden_helmet', hand='iron_spear', health=30); c.guard(4, 1, -8, 'skeleton', 'Pit Archer', head='golden_helmet', hand='bow')
    place('grand_colosseum', 'Grand Colosseum', 'The crowd is long gone. The champion still waits for a fight.', c, land(SAVANNA, DESERT, PLAINS, BADLANDS), 'land', 6, 'large', boss='undefeated', icon='golden_sword')


def bones():
    c = Build('bones')
    b = 'bone_block[axis=%s]'
    for z in range(-30, 26):  # spine
        y = 6 + round(math.sin((z + 30) / 56 * TAU / 2) * 5) if z > -22 else 6 - round((-22 - z) * .7)
        c.box(-1, y, z, 1, y + 1, z, b % 'z'); c.set(0, y + 2, z, b % 'y') if z % 3 == 0 else None
        if -14 < z < 14 and z % 4 == 0:  # ribs
            r = 8 - abs(z) * .22
            for e in (-1, 1):
                c.path([(e * round(math.sin(k / 25 * 2.2) * r), y - round((1 - math.cos(k / 25 * 2.2)) * r * .85), z) for k in range(26)], b % 'y')
    for z in range(24, 38):  # skull, jaws open
        w = 4 - max(0, (z - 30)) * .33
        for x in range(-round(w), round(w) + 1):
            for y in range(5, 11 - max(0, z - 31) // 2):
                if abs(x) >= w - 1 or y in (5, 10) or z in (24, 37) or y >= 9:
                    c.set(x, y, z, b % 'z')
            c.set(x, 2 - (z - 24) // 8, z, b % 'z') if z > 26 else None
        if z > 28 and z % 2:
            for e in (-1, 1):
                c.set(e * round(w), 4, z, 'pointed_dripstone[thickness=tip,vertical_direction=down,waterlogged=false]')
    for z in range(24, 28):  # where the jaw hangs
        for e in (-1, 1):
            c.box(e * 4, 2, z, e * 4, 5, z, b % 'y'); c.box(e * 3, 2, z, e * 3, 2, z, b % 'z')
    for e in (-1, 1):
        c.box(e * 3, 8, 28, e * 4, 9, 29, 'air'); c.line((e * 3, 10, 25), (e * 6, 14, 18), b % 'z')
        c.line((e * 2, 9, 12), (e * 20, 15, 6), b % 'x'); c.line((e * 20, 15, 6), (e * 30, 0, -12), b % 'x'); c.line((e * 20, 15, 6), (e * 24, 0, -4), b % 'x'); c.line((e * 20, 15, 6), (e * 32, -1, 6), b % 'x')
        c.line((e * 2, 6, -14), (e * 8, 4, -12), b % 'x', 1); c.line((e * 8, 4, -12), (e * 9, -2, -8), b % 'y', 1)
    for p in ((0, 0, 0), (3, 0, 5), (-4, 0, -3), (2, 0, -8), (-3, 0, 9), (5, 0, -1)):
        c.dig(*p, 'bones')
    c.chest(0, 3, 30, 'dragon', 'south'); c.skull(1, 1, 3, 3)
    for q in ((4, 1, -4), (-5, 1, 6), (0, 1, 16)):
        c.guard(*q, 'husk', 'Bone Picker', head='leather_helmet', hand='iron_shovel')
    place('dragon_bones', 'Dragon Bones', 'Longer than a ship. Brush the sand between its ribs.', c, land(DESERT, BADLANDS, SAVANNA, SNOW), 'land', 10, 'large', icon='bone')


def maze():
    c = Build('maze')
    n = 9  # cells to a side
    r = c.r
    size = n * 4 // 2
    c.box(-size - 1, 0, -size - 1, size + 1, 0, size + 1, {'grass_block[snowy=false]': 4, 'moss_block': 1, 'dirt_path': 2})
    c.box(-size, 1, -size, size, 6, size, 'air')
    open_, seen, stack = set(), {(4, 8)}, [(4, 8)]
    while stack:
        x, z = stack[-1]
        go = [(x + dx, z + dz) for dx, dz in SIDES.values() if 0 <= x + dx < n and 0 <= z + dz < n and (x + dx, z + dz) not in seen]
        if not go:
            stack.pop(); continue
        q = r.choice(go); open_.add(frozenset(((x, z), q))); seen.add(q); stack.append(q)
    hedge = {leaves('oak'): 5, leaves('azalea'): 2, leaves('flowering_azalea'): 1}
    at = lambda i: -size + i * 4
    for i in range(n + 1):
        for k in range(n):
            for a, b, x0, z0, x1, z1 in (((i - 1, k), (i, k), at(i), at(k), at(i), at(k + 1)), ((k, i - 1), (k, i), at(k), at(i), at(k + 1), at(i))):
                if frozenset((a, b)) not in open_:
                    c.box(x0, 1, z0, x1, 4, z1, hedge)
    c.box(at(4) + 1, 1, size, at(5) - 1, 4, size, 'air')
    c.box(-5, 1, -5, 5, 4, 5, 'air'); c.disc(0, 0, 0, 5.5, {'polished_andesite': 2, 'stone_bricks': 2})  # the middle
    for a in range(8):
        t = a / 8 * TAU
        c.box(round(math.cos(t) * 5), 1, round(math.sin(t) * 5), round(math.cos(t) * 5), 5, round(math.sin(t) * 5), 'quartz_pillar[axis=y]')
    c.ring(0, 6, 0, 6, 'smooth_quartz', 1.6); c.dome(0, 6, 0, 5, 'waxed_oxidized_cut_copper', .8)
    c.chest(0, 1, 0, 'maze', 'south'); c.box(0, 0, 0, 0, 0, 0, 'gold_block'); c.set(0, 9, 0, 'pearlescent_froglight[axis=y]')
    for i in range(12):
        x, z = at(r.randint(0, n - 1)) + 2, at(r.randint(0, n - 1)) + 2
        if math.hypot(x, z) > 8:
            if i < 6:
                c.guard(x, 1, z, 'creaking' if False else 'zombie' if i % 2 else 'skeleton', 'Lost Gardener', head='leather_helmet', hand='iron_hoe' if i % 2 else 'bow')
            elif i < 9:
                c.pot(x, 1, z, 'pots')
            else:
                c.set(x, 1, z, lamp())
    c.walls(-19, -1, -19, 19, -1, 19, STONE)
    place('hedge_maze', 'Hedge Maze', 'The prize is in the middle. So are the gardeners who could not find the way out.', c, land(PLAINS, FOREST, MEADOW), 'land', 8, 'medium', icon='oak_leaves')


def stilts():
    c = Build('stilts')
    def hut(x, z, y, w, d, seed):
        c.box(x - w - 1, y, z - d - 1, x + w + 1, y, z + d + 1, 'mangrove_planks')
        for px in (-w - 1, w + 1):
            for pz in (-d - 1, d + 1):
                c.box(x + px, -10, z + pz, x + px, y + 1, z + pz, log('mangrove_log'))
        c.shell(x - w, y + 1, z - d, x + w, y + 4, z + d, {'mud_bricks': 4, 'packed_mud': 2}); c.box(x - w + 1, y + 4, z - d + 1, x + w - 1, y + 4, z + d - 1, 'air')
        c.gable(x - w, z - d, x + w, z + d, y + 4, 'mangrove', 'mangrove_planks'); c.box(x, y + 1, z + d, x, y + 2, z + d, 'air')
        c.set(x + w, y + 2, z, 'air'); c.set(x - w, y + 2, z, 'air'); c.hang(x, y + 4, z)
    def walk(a, b, y):
        n = max(abs(a[0] - b[0]), abs(a[1] - b[1]))
        for i in range(n + 1):
            x, z = round(a[0] + (b[0] - a[0]) * i / n), round(a[1] + (b[1] - a[1]) * i / n)
            for w in (0, 1):
                p = (x + (w if abs(a[1] - b[1]) > abs(a[0] - b[0]) else 0), y, z + (0 if abs(a[1] - b[1]) > abs(a[0] - b[0]) else w))
                if p not in c.b:
                    c.set(*p, slab('mangrove', 'top'))
            if i % 6 == 3 and i < n - 2:  # never before a door
                c.box(x, -10, z, x, y, z, log('stripped_mangrove_log')) ; c.set(x, y + 1, z, 'mangrove_fence') ; c.set(x, y + 2, z, lamp())
    c.disc(0, 4, 0, 6, 'mangrove_planks')
    spots = [(-14, -6, 5, 3, 3), (13, -8, 4, 4, 3), (0, -17, 6, 3, 4), (-11, 11, 4, 3, 3), (12, 10, 5, 3, 3)]
    for i, (x, z, y, w, d) in enumerate(spots):
        hut(x, z, y, w, d, i)
    for x, z, y, w, d in spots:
        if z < 0:
            walk((0, 0), (x, z + d + 2), 4)
        else:  # its door looks away: round its side, not under it
            q = x - (w + 3 if x > 0 else -w - 2)
            walk((0, 0), (q, z - d - 2), 4); walk((q, z - d - 2), (q, z + d + 2), 4); walk((q, z + d + 2), (x, z + d + 2), 4)
        for k in range(y - 5):  # a hut that stands higher has steps before it
            c.box(x, 5, z + d + 2 + k, x + 1, y - 1 - k, z + d + 2 + k, 'mangrove_planks')
    for x, z in ((-5, 3), (5, 3), (0, -5), (0, 5)):
        c.box(x, -10, z, x, 3, z, log('mangrove_log'))
    for y in range(-6, 5):  # up from the mud
        c.set(0, y, 6, 'ladder[facing=south,waterlogged=false]')
    c.set(0, 5, 0, 'netherrack'); c.set(0, 6, 0, fire()); c.set(2, 5, -2, 'cauldron')
    c.chest(-14, 6, -8, 'witch', 'south'); c.chest(13, 5, -10, 'fisher', 'south'); c.set(11, 5, -10, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'}); c.chest(0, 7, -20, 'witch', 'south'); c.chest(-11, 5, 9, 'cabin', 'south'); c.chest(12, 6, 8, 'fisher', 'south', 'barrel'); c.bed(-9, 5, 10, 'north', 'lime')
    for q in ((-14, 6, -6), (0, 7, -17), (13, 5, -8)):
        c.guard(*q, 'witch', 'Bog Witch')
    c.guard(-11, 5, 11, 'bogged', 'Bog Hunter', hand='bow'); c.guard(3, 5, 1, 'bogged', 'Bog Hunter', hand='bow'); c.mob(-2, 5, 2, 'frog'); c.mob(12, 6, 10, 'cat')
    place('stilt_village', 'Stilt Village', 'Five huts over the mud. The people here brew, and do not share.', c, land(SWAMP), 'land', 20, 'medium', icon='lily_pad')


def viaduct():
    c = Build('viaduct')
    s = OLD
    for i in range(-3, 4):
        x = i * 14
        c.box(x - 2, -16, -2, x + 2, 16, 2, s); c.box(x - 3, -16, -3, x + 3, 2, 3, s)
    for x in range(-48, 49):
        k = (x + 7) % 14 - 7 + (0 if True else 0)
        m = ((x + 42) % 14)
        d = min(m, 14 - m)  # from the nearest pier
        y = 11 + round(math.sqrt(max(0, 25 - (5 - max(0, d - 2)) ** 2)))
        c.box(x, min(y + 1, 17), -2, x, 17, 2, s); c.box(x, 18, -3, x, 18, 3, s)
        for z in (-3, 3):
            c.set(x, 19, z, c.pick(s)); c.set(x, 20, z, slab('stone_brick')) if x % 3 == 0 else None
        c.box(x, 19, -1, x, 19, 1, 'air'); c.set(x, 18, 0, 'gravel'); c.set(x, 19, 0, 'rail[shape=east_west,waterlogged=false]')
    for (x, y, z), b in list(c.b.items()):  # two arches have fallen
        if y > 3 and (12 < x < 24 or x < -42 + c.r.random() * 4) and y > 3 + abs(x - 18) * 1.6 + c.r.random() * 2:
            c.set(x, y, z, 'air')
    for _ in range(50):
        x, z = c.r.randint(9, 27), c.r.randint(-6, 6)
        if (x, 1, z) not in c.b:
            c.set(x, 1, z, c.pick(s))
    c.crumbs(); c.vines(.05, -2)
    c.entities.append(((.5, 19.1, .5), {'id': 'minecraft:chest_minecart', 'LootTable': f'{NS}:chests/miners'})); c.chest(-37, 19, 1, 'tower', 'north'); c.chest(43, 19, -1, 'ruin', 'south')
    for y in range(1, 19):
        for x in (28, -28):
            c.set(x, y, 3 if y > 2 else 4, 'ladder[facing=south,waterlogged=false]')
    for x in (28, -28):
        c.set(x, 18, 3, 'ladder[facing=south,waterlogged=false]'); c.set(x, 19, 3, 'air'); c.set(x, 20, 3, 'air')
    c.guard(-20, 19, 0, 'skeleton', 'Bridge Watch', head='iron_helmet', hand='bow'); c.guard(33, 19, 0, 'skeleton', 'Bridge Watch', head='iron_helmet', hand='bow')
    place('broken_viaduct', 'Broken Viaduct', 'The rails still run to the edge, and then they stop.', c, land(PLAINS, FOREST, TAIGA, MEADOW, HILLS, SAVANNA), 'land', 9, 'large', icon='rail')


def build():
    castle(); windmill(); lighthouse(); mage_tower(); fort(); inn(); abbey(); pagoda(); skywreck(); colosseum(); bones(); maze(); stilts(); viaduct()
