"""The small things by the wayside: camps, wells, stones, cabins, towers, wrecks."""
import math

from kit import *

STONE = {'cobblestone': 5, 'mossy_cobblestone': 3, 'stone_bricks': 3, 'cracked_stone_bricks': 1}
OLD = {'stone_bricks': 5, 'cracked_stone_bricks': 3, 'mossy_stone_bricks': 3}
PATH = {'dirt_path': 4, 'coarse_dirt': 3, 'gravel': 1}
TROD = {'coarse_dirt': 4, 'dirt_path': 2, 'grass_block[snowy=false]': 3}
SANDY = {'sandstone': 4, 'cut_sandstone': 2, 'smooth_sandstone': 2}
HAY = 'hay_block[axis=y]'


def tent(c, x, z, colour, along='z', l=4, w=2, bed=True):
    """A tent of wool, open at one end."""
    for k in range(l):
        for q in range(-w, w + 1):
            px, pz = (x + q, z + k) if along == 'z' else (x + k, z + q)
            h = w + 1 - abs(q)
            c.set(px, h, pz, f'{colour}_wool')
            for y in range(1, h):
                c.set(px, y, pz, 'air')
            if abs(q) == w:
                c.set(px, 1, pz, f'{colour}_wool')
        a, b = (x, z + k) if along == 'z' else (x + k, z)
        c.set(a, 0, b, 'spruce_planks')
    a, b = (x, z + l - 1) if along == 'z' else (x + l - 1, z)
    for y in range(1, w + 1):
        for q in range(-(w - y), w - y + 1):
            px, pz = (a + q, b) if along == 'z' else (a, b + q)
            c.set(px, y, pz, f'{colour}_wool')
    if bed:
        if along == 'z':
            c.bed(x, 1, z + l - 3, 'south', colour)
        else:
            c.bed(x + l - 3, 1, z, 'east', colour)


def seats(c, r=3, wood='oak'):
    for a, ax in ((0, 'z'), (TAU / 4, 'x'), (TAU / 2, 'z')):
        x, z = round(math.cos(a) * r), round(math.sin(a) * r)
        for k in (-1, 0):
            c.set(x + (k if ax == 'x' else 0), 1, z + (k if ax == 'z' else 0), log(f'stripped_{wood}_log', ax))


def camps():
    out = []
    for v, (col, wood) in enumerate((('red', 'oak'), ('light_blue', 'spruce'), ('green', 'birch'))):
        c = Build(f'camp{v}')
        c.patch(8.5, TROD)
        c.clear(8, 6)
        c.set(0, 0, 0, 'cobblestone'); c.set(0, 1, 0, fire())
        seats(c, 3, wood)
        tent(c, -5 + v, -1 + v, col)
        if v:
            tent(c, 3, 4, 'white', 'x')
        c.chest(5, 1, -3, 'camp', 'west')
        c.set(5, 1, -4, 'crafting_table')
        c.set(4, 1, -5, 'barrel[facing=up,open=false]'); c.set(5, 1, -5, HAY)
        for y in (1, 2, 3):
            c.set(-3, y, -5, f'{wood}_fence')
        c.set(-4, 3, -5, f'{wood}_fence'); c.set(-4, 2, -5, lamp(hang=True))
        c.mob(6, 1, 1, ['horse', 'donkey', 'mule'][v], Tame=Byte(1))
        out.append(c)
    place('travellers_camp', "Traveller's Camp", 'A fire still warm and a tent. Whoever slept here left in a hurry.', out, land(PLAINS, FOREST, TAIGA, MEADOW, SAVANNA), 'wayside', 12, 'small', adapt='beard_thin', icon='campfire')

    out = []
    for v in range(2):
        c = Build(f'bandits{v}')
        c.patch(11.5, TROD)
        c.clear(11, 7)
        for a in range(0, 64):
            t = a / 64 * TAU
            x, z = round(math.cos(t) * 10), round(math.sin(t) * 10)
            if abs(math.atan2(math.sin(t - 1.57), math.cos(t - 1.57))) > .28 and c.r.random() < .93:
                h = 2 + c.r.randint(0, 1)
                c.box(x, 0, z, x, h, z, log('spruce_log')); c.set(x, h + 1, z, 'spruce_fence')
        c.set(0, 0, 0, 'netherrack'); c.set(0, 1, 0, fire())
        seats(c, 3, 'spruce')
        tent(c, -5, -6, 'gray', l=5); tent(c, 4, -6, 'black', l=5); tent(c, -8, 2, 'gray', 'x') if v else None
        c.box(6, 1, 3, 7, 1, 4, HAY); c.set(6, 2, 3, HAY)
        c.chest(0, 1, -7, 'bandits', 'south'); c.chest(8, 1, 1, 'bandits', 'west', kind='barrel')
        c.flag(1, 1, -7, 'black', 0); c.flag(-3, 1, 9, 'black', 8)
        for q in ((2, 1, 3), (-3, 1, 1), (4, 1, 0)):
            c.guard(*q, 'pillager', 'Bandit', hand='crossbow')
        c.guard(0, 1, -5, 'vindicator', 'Bandit Cutthroat', hand='iron_axe', health=34)
        out.append(c)
    place('bandit_camp', 'Bandit Camp', 'Tents behind a palisade, and people who would like your things.', out, land(PLAINS, FOREST, TAIGA, SAVANNA, HILLS), 'wayside', 9, 'small', adapt='beard_thin', icon='iron_sword')

    c = Build('hunters')
    c.patch(8.5, {'podzol[snowy=false]': 4, 'coarse_dirt': 3})
    c.clear(8, 6)
    c.set(0, 1, 0, fire()); seats(c, 3, 'spruce')
    tent(c, -5, -5, 'brown', l=5)
    for x in (3, 6):  # a rack of hides
        c.box(x, 1, -4, x, 3, -4, 'spruce_fence')
    c.box(3, 4, -4, 6, 4, -4, slab('spruce'))
    for x, k in ((4, 'brown'), (5, 'white')):
        c.set(x, 3, -4, f'{k}_carpet') ; c.box(x, 2, -4, x, 3, -4, f'{k}_wool')
    c.furnace(5, 1, 2, 'west', 'smoker', True)
    c.chest(5, 1, 4, 'hunters', 'west'); c.set(5, 1, 3, 'fletching_table')
    c.set(-4, 1, 3, 'target[power=0]'); c.set(-4, 2, 3, 'target[power=0]')
    c.skull(5, 2, 4, 4)
    c.mob(-2, 1, 3, 'wolf')
    place('hunters_camp', "Hunter's Camp", 'Hides on the rack, meat in the smoker.', [c], land(TAIGA, SNOW), 'wayside', 8, 'small', adapt='beard_thin', icon='bow')

    c = Build('miners')
    c.patch(9, {'gravel': 3, 'coarse_dirt': 3, 'stone': 2, 'cobblestone': 2})
    c.clear(9, 7)
    c.blob(0, 1, -7, 6.5, 6, 3.6, STONE, .25); c.box(-2, 1, -5, 2, 4, -4, STONE); c.crumbs()  # a mouth in a heap of stone
    c.box(-1, 1, -7, 1, 3, -4, 'air')
    for x in (-1, 1):
        c.box(x, 1, -4, x, 3, -4, log('stripped_oak_log'))
    c.box(-1, 4, -4, 1, 4, -4, log('stripped_oak_log', 'x'))
    for k in range(9):
        c.set(0, 0, -7 + k, 'gravel'); c.set(0, 1, -7 + k, 'rail[shape=north_south,waterlogged=false]')
    for y in range(1, 4):
        for x in (-1, 0, 1):
            c.set(x, y, -7, 'cobblestone' if (x + y) % 2 else 'coal_ore')
    c.entities.append(((.5, 1.1, 1.5), {'id': 'minecraft:chest_minecart', 'LootTable': f'{NS}:chests/miners'}))
    tent(c, -6, 0, 'yellow'); c.set(-2, 1, 4, fire())
    c.set(4, 1, 0, 'anvil[facing=north]'); c.furnace(5, 1, 0, 'west', 'blast_furnace'); c.chest(5, 1, 2, 'miners', 'west')
    c.box(3, 1, 4, 4, 1, 5, {'raw_iron_block': 1, 'raw_copper_block': 2, 'coal_block': 2, 'cobblestone': 3})
    place('miners_camp', "Prospector's Dig", 'A short tunnel, a long hope.', [c], land(HILLS, BADLANDS, TAIGA, SAVANNA), 'wayside', 7, 'small', adapt='beard_thin', icon='iron_pickaxe')

    c = Build('caravan')
    c.patch(9, {'sand': 6, 'smooth_sandstone': 2, 'sandstone': 1})
    c.clear(9, 6)
    for x in (-6, -1):
        for z in (-5, -1):
            c.box(x, 1, z, x, 3, z, 'acacia_fence')
    for x in range(-7, 1):
        for z in range(-6, 1):
            c.set(x, 4, z, ('orange' if (x + 8) % 2 else 'white') + '_wool')
    for x in range(-5, -1):
        for z in range(-4, -1):
            c.set(x, 1, z, ('red' if (x + z) % 2 else 'purple') + '_carpet')
    c.chest(-5, 1, -5, 'caravan', 'south'); c.set(-4, 1, -5, 'barrel[facing=up,open=false]'); c.pot(-2, 1, -5, 'pots'); c.pot(-1, 1, 1, 'pots')
    c.set(3, 1, 2, fire())
    c.box(5, 0, -3, 6, 0, -2, 'water'); c.walls(4, 0, -4, 7, 0, -1, 'cut_sandstone')
    c.mob(4, 1, 4, 'camel'); c.mob(6, 1, 1, 'camel'); c.mob(-3, 1, -2, 'wandering_trader', DespawnDelay=0)
    place('caravan_rest', 'Caravan Rest', 'Shade, water and a trader who has seen every dune.', [c], land(DESERT, BADLANDS), 'wayside', 9, 'small', adapt='beard_thin', icon='orange_carpet')


def wells():
    out = []
    for v, (wall, wood, pillar) in enumerate((({'cobblestone': 3, 'mossy_cobblestone': 2}, 'spruce', 'oak_fence'), (SANDY, 'acacia', 'cut_sandstone'), ({'stone_bricks': 3, 'mossy_stone_bricks': 2}, 'dark_oak', 'cobblestone_wall'))):
        c = Build(f'well{v}')
        c.patch(4.6, PATH if v != 1 else {'smooth_sandstone': 2, 'sand': 3})
        c.clear(4, 7)
        c.box(-2, 0, -2, 2, 0, 2, wall)
        c.walls(-1, 1, -1, 1, 1, 1, wall)
        c.set(0, 0, 0, 'water'); c.set(0, 1, 0, 'air')
        for x in (-1, 1):
            for z in (-1, 1):
                c.box(x, 2, z, x, 3, z, pillar)
        c.gable(-1, -1, 1, 1, 4, wood)
        c.set(0, 3, 0, CHAIN); c.set(0, 4, 0, CHAIN); c.set(0, 5, 0, wood + '_planks')
        c.pot(2, 1, 0, 'pots')
        out.append(c)
    place('old_well', 'Old Well', 'Somebody dug it before there was a road.', out, land(PLAINS, FOREST, SAVANNA, DESERT, TAIGA, MEADOW), 'wayside', 8, 'small', adapt='beard_thin', icon='bucket')


def stones():
    out = []
    for v in range(3):
        c = Build(f'stones{v}')
        rock = {'stone': 4, 'andesite': 3, 'mossy_cobblestone': 2, 'cobblestone': 1}
        c.patch(8, {'grass_block[snowy=false]': 5, 'coarse_dirt': 1, 'moss_block': 2})
        n = (7, 9, 5)[v]
        for i in range(n):
            a = i / n * TAU + .3
            x, z = round(math.cos(a) * 6), round(math.sin(a) * 6)
            h = 4 + c.r.randint(0, 2) if v != 2 else 6
            if c.r.random() < .85:
                c.box(x, 0, z, x + 1, h, z, rock)
            else:
                c.box(x, 1, z, x + 1, 1, z + 3, rock)
        c.box(-1, 1, -1, 1, 1, 1, 'chiseled_stone_bricks' if v else 'polished_andesite')
        c.set(0, 2, 0, candle(4, 'white_candle')) if v else c.pot(0, 2, 0, 'shrine')
        c.box(0, 0, 0, 0, 0, 0, 'chest[facing=north,type=single,waterlogged=false]')
        c.chest(0, 0, 0, 'shrine')
        out.append(c)
    place('stone_circle', 'Stone Circle', 'On the longest day the sun stands exactly between two of them. Look under the middle.', out, land(PLAINS, MEADOW, HILLS, TAIGA, SNOW, SAVANNA), 'wayside', 8, 'small', adapt='beard_thin', icon='stone')

    # a head as big as a house, looking at the sky or at you
    out = []
    for v in range(2):
        c = Build(f'head{v}')
        s = {'stone': 5, 'andesite': 3, 'cobblestone': 2, 'mossy_cobblestone': 2} if v else {'smooth_sandstone': 5, 'sandstone': 3, 'cut_sandstone': 1}
        for y in range(0, 13):
            w = 4 if 2 <= y <= 9 else 3
            c.box(-w, y, -4, w, y, 4, s)
        for x in (-2, 2):  # eyes under a brow
            c.box(x - (x > 0), 7, 4, x + (x < 0), 8, 4, 'air'); c.box(x - (x > 0), 7, 3, x + (x < 0), 8, 3, 'black_concrete' if v else 'orange_terracotta')
        c.box(-4, 9, 5, 4, 9, 5, s); c.box(-1, 5, 5, 1, 8, 5, s); c.box(-1, 5, 6, 1, 5, 6, s)
        c.box(-2, 3, 5, 2, 3, 5, s); c.box(-2, 2, 4, 2, 2, 4, 'air')
        c.box(-5, 4, -1, -5, 8, 1, s); c.box(5, 4, -1, 5, 8, 1, s)
        c.box(-3, 13, -3, 3, 13, 3, s)
        c.box(-1, 1, -1, 1, 3, 1, 'air'); c.box(0, 1, -4, 0, 2, -2, 'air'); c.chest(0, 1, 1, 'shrine', 'north')
        c.ruin(.12, 2, 13); c.vines(.06) if v else None
        c.rubble(7, 14, s, 5)
        out.append(c)
    place('stone_head', 'Forgotten Head', 'A face as big as a house. Nobody knows whose.', out, land(PLAINS, JUNGLE, SAVANNA, DESERT, MEADOW, SWAMP), 'wayside', 6, 'small', adapt='beard_thin', icon='carved_pumpkin')

    c = Build('sword')
    c.patch(7, {'coarse_dirt': 3, 'cobblestone': 2, 'gravel': 2})
    for y in range(-6, 18):
        w = 2
        for x in range(-w, w + 1):
            c.set(x, y, 0, 'iron_block' if abs(x) < 1 else 'polished_diorite' if abs(x) == 1 else 'smooth_stone')
    c.box(-6, 18, -1, 6, 19, 1, 'waxed_cut_copper'); c.box(-7, 19, -1, -6, 20, 1, 'waxed_copper_block'); c.box(6, 19, -1, 7, 20, 1, 'waxed_copper_block')
    for y in range(20, 27):
        c.box(-1, y, -1, 1, y, 1, 'brown_terracotta' if y % 2 else 'dark_oak_planks')
    c.blob(0, 28, 0, 2, 2, 2, 'waxed_copper_block'); c.set(0, 28, 2, 'redstone_block')
    c.moss(.15, {'smooth_stone': 'andesite', 'waxed_cut_copper': 'waxed_exposed_cut_copper', 'waxed_copper_block': 'waxed_weathered_copper'})
    c.vines(.03, 2)
    c.rubble(6, 14, {'cobblestone': 2, 'stone': 1, 'gravel': 1}, 2)
    c.dig(3, 0, 3, 'field', 'gravel'); c.dig(-4, 0, 2, 'field', 'gravel'); c.dig(2, 0, -4, 'field', 'gravel')
    place('giants_sword', "Giant's Sword", 'Stuck in the ground up to the hilt of a hill. Its owner has not come back.', c, land(PLAINS, SAVANNA, HILLS, SNOW, MEADOW, BADLANDS), 'wayside', 5, 'small', icon='iron_sword')

    out = []
    for v in range(2):
        c = Build(f'arch{v}')
        s = OLD if v else {'sandstone': 3, 'cut_sandstone': 3, 'chiseled_sandstone': 1}
        for x in (-7, 7):
            c.box(x - 1, 0, -2, x + 1, 13, 2, s)  # up into the arch
            c.box(x - 2, 0, -3, x + 2, 1, 3, s)
        for x in range(-8, 9):
            y = 9 + round(math.sqrt(max(0, 1 - (x / 7.5) ** 2)) * 5)
            c.box(x, y, -2, x, 16, 2, s)
        c.box(-10, 16, -3, 10, 16, 3, s)
        c.ruin(.22, 6, 18)
        c.patch(5, PATH if v else {'smooth_sandstone': 1, 'sand': 2})
        c.rubble(8, 12, s)
        c.vines(.05) if v else None
        c.pot(-4, 1, 3, 'pots'); c.pot(5, 1, -3, 'pots')
        out.append(c)
    place('old_arch', 'Triumphal Arch', 'It remembers a victory. Nothing else does.', out, land(PLAINS, SAVANNA, DESERT, FOREST, BADLANDS), 'wayside', 5, 'small', icon='stone_bricks')


def shrines():
    out = []
    for v, (wood, leaf, lampk) in enumerate((('cherry', 'cherry', 'lantern'), ('crimson', 'oak', 'soul_lantern'))):
        c = Build(f'shrine{v}')
        c.patch(6, {'moss_block': 2, 'grass_block[snowy=false]': 4, 'stone': 1})
        c.clear(5, 8)
        for z in range(1, 6):
            c.set(0, 0, z, 'stone_bricks'); c.set(0, 1, z, 'air')
        for x in (-3, 3):  # the gate
            c.box(x, 1, 5, x, 5, 5, log(f'stripped_{wood}_' + ('stem' if wood == 'crimson' else 'log')))
        c.box(-4, 5, 5, 4, 5, 5, wood + '_planks'); c.box(-5, 6, 5, 5, 6, 5, slab(wood))
        c.box(-2, 1, -3, 2, 1, -1, 'polished_andesite'); c.box(-1, 2, -3, 1, 3, -2, wood + '_planks'); c.set(0, 2, -2, 'air'); c.set(0, 3, -2, 'air')
        c.set(0, 2, -3, 'gold_block' if not v else 'emerald_block')
        c.gable(-1, -3, 1, -2, 4, wood)
        c.box(0, 4, -3, 0, 5, -2, wood + '_planks')  # closed up to the ridge
        for x in (-2, 2):
            c.set(x, 2, -1, lamp(lampk))
        c.chest(0, 1, -4, 'shrine', 'north')
        c.set(1, 2, -1, candle(3, 'pink_candle' if not v else 'candle'))
        c.tree(-4, 1, -4, 5, 'cherry' if not v else 'oak') if True else None
        c.box(-4, 0, -4, -4, 0, -4, 'dirt')
        out.append(c)
    place('wayside_shrine', 'Wayside Shrine', 'Leave a candle, take some luck.', out, land(MEADOW, FOREST, PLAINS, SWAMP), 'wayside', 8, 'small', adapt='beard_thin', icon='candle')

    c = Build('witchring')
    c.patch(7, {'mycelium[snowy=false]': 5, 'podzol[snowy=false]': 2, 'moss_block': 1})
    c.clear(6, 5)
    for i in range(12):
        a = i / 12 * TAU
        x, z = round(math.cos(a) * 6), round(math.sin(a) * 6)
        c.set(x, 1, z, 'red_mushroom' if i % 2 else 'brown_mushroom')
    for x, z, h, k in ((-4, -3, 6, 'red'), (4, 2, 5, 'brown')):
        c.box(x, 1, z, x, h, z, 'mushroom_stem'); r = 2.4
        for y in (0, 1):
            c.disc(x, h + y, z, r - y, f'{k}_mushroom_block')
        c.box(x, h, z, x, h, z, 'shroomlight')
    c.set(0, 0, 0, 'netherrack'); c.set(0, 1, 0, fire('soul_campfire')); c.set(0, 2, 0, 'water_cauldron[level=3]')
    c.set(2, 1, 0, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    c.chest(-2, 1, 0, 'witch', 'east')
    for q in ((2, 1, 3), (-2, 1, 3), (0, 1, -3)):
        c.guard(*q, 'witch', 'Coven Witch')
    place('witch_circle', 'Witches\' Circle', 'Three of them, one cauldron. They were not expecting guests.', [c], land(SWAMP, DARK), 'wayside', 9, 'small', adapt='beard_thin', icon='red_mushroom')


def cabin(seed, wood, base, snow=False, porch=True):
    c = Build(seed)
    c.box(-5, 0, -4, 5, 0, 4, base)
    c.shell(-4, 1, -3, 4, 5, 3, wood + '_planks')
    c.box(-3, 5, -2, 3, 5, 2, 'air')
    for x in (-4, 4):
        for z in (-3, 3):
            c.box(x, 1, z, x, 4, z, log(wood + '_log'))
    for z in (-3, 3):
        for y in (1, 4):
            c.box(-3, y, z, 3, y, z, log(f'stripped_{wood}_log', 'x'))
    for x in (-4, 4):
        for y in (1, 4):
            c.box(x, y, -2, x, y, 2, log(f'stripped_{wood}_log', 'z'))
    c.gable(-4, -3, 4, 3, 5, wood, wood + '_planks', 'x')
    c.box(-4, 0, -3, 4, 0, 3, wood + '_planks')
    c.box(0, 1, 3, 0, 2, 3, 'air'); c.gate(0, 1, 3, 'north', wood)
    for x in (-2, 2):
        c.set(x, 2, 3, 'glass_pane'); c.set(x, 2, -3, 'glass_pane')
    c.set(4, 2, 0, 'glass_pane')
    c.box(-5, 1, -1, -4, 8, 1, STONE); c.set(-4, 1, 0, fire()); c.set(-4, 2, 0, 'air'); c.box(-5, 9, 0, -5, 9, 0, fire())  # chimney
    c.bed(3, 1, -1, 'north'); c.chest(1, 1, -2, 'cabin', 'south'); c.set(-1, 1, -2, 'crafting_table'); c.furnace(-2, 1, -2, 'south')
    c.set(2, 1, 1, wood + '_fence'); c.set(2, 2, 1, wood + '_pressure_plate[powered=false]'); c.set(3, 1, 1, stairs(wood, 'west'))
    for x in range(-2, 2):
        for z in (0, 1):
            c.set(x, 1, z, 'red_carpet' if (x + z) % 2 else 'white_carpet')
    c.set(0, 4, 0, lamp(hang=True))
    if porch:
        c.box(-4, 0, 4, 4, 0, 6, wood + '_planks')
        for x in (-4, 4):
            c.box(x, 1, 6, x, 3, 6, wood + '_fence')
        c.box(-4, 4, 4, 4, 4, 6, slab(wood)); c.box(-4, 4, 4, 4, 4, 4, wood + '_planks'); c.box(-3, 1, 6, -1, 1, 6, wood + '_fence'); c.box(1, 1, 6, 3, 1, 6, wood + '_fence')
        c.set(3, 1, 4, 'barrel[facing=up,open=false]'); c.set(-3, 1, 4, log(wood + '_log', 'x'))
        for x in range(-4, 5):
            for z in (4, 5, 6):
                for y in (1, 2, 3):
                    if (x, y, z) not in c.b:
                        c.set(x, y, z, 'air')
    return c


def cabins():
    out = [cabin('cabin0', 'oak', STONE), cabin('cabin1', 'spruce', STONE), cabin('cabin2', 'dark_oak', STONE, porch=True)]
    out[0].mob(-1, 1, 1, 'cat'); out[1].mob(1, 1, -1, 'wolf'); out[2].guard(0, 1, 0, 'witch', 'Hermit')
    place('log_cabin', 'Log Cabin', 'A bed, a stove and a chest. Knock first.', out, land(FOREST, TAIGA, SNOW), 'wayside', 9, 'small', adapt='beard_thin', icon='oak_door')

    out = []
    for v, wood in enumerate(('jungle', 'oak')):
        c = Build(f'treehouse{v}')
        h = 13
        c.box(-1, -2, -1, 1, h + 9, 1, log(wood + '_wood'))
        for a in range(5):
            t = a / 5 * TAU
            c.line((0, 1, 0), (math.cos(t) * 4, -1, math.sin(t) * 4), log(wood + '_wood'))
            c.line((0, h + 5, 0), (math.cos(t) * 5, h + 9, math.sin(t) * 5), log(wood + '_wood'))
            c.blob(math.cos(t) * 6, h + 10, math.sin(t) * 6, 4.5, 2.6, 4.5, leaves(wood), .3, keep=True)
        c.blob(0, h + 12, 0, 6, 3.4, 6, leaves(wood), .3, keep=True)
        c.disc(0, h, 0, 6.3, wood + '_planks'); c.box(-1, h, -1, 1, h, 1, log(wood + '_wood'))
        for y in range(h + 1, h + 5):
            c.disc(0, y, 0, 6.3, 'air')
            c.box(-1, y, -1, 1, y, 1, log(wood + '_wood'))
        c.ring(0, h + 1, 0, 6.3, wood + '_fence')
        c.box(-5, h + 1, -5, 5, h + 1, -5, 'air')
        for x in range(-4, 5):  # half of it has walls and a roof
            for y in range(h + 1, h + 4):
                c.set(x, y, -4, f'stripped_{wood}_log[axis=x]' if y != h + 2 or abs(x) != 2 else 'glass_pane')
        for z in range(-4, 1):
            for x in (-4, 4):
                c.box(x, h + 1, z, x, h + 3, z, f'stripped_{wood}_log[axis=z]')
        c.box(-5, h + 4, -5, 5, h + 4, 1, slab(wood))
        for y in range(1, h + 1):
            c.set(0, y, 2, 'ladder[facing=south,waterlogged=false]')
        c.set(0, h + 1, 2, 'air')
        c.box(-1, h + 4, -1, 1, h + 4, 1, log(wood + '_wood'))  # the trunk goes on through the roof
        c.bed(-3, h + 1, -2, 'north', 'green'); c.chest(3, h + 1, -3, 'cabin', 'south'); c.set(2, h + 1, -3, 'crafting_table')
        c.set(-3, h + 3, 0, lamp(hang=True)); c.set(3, h + 3, 0, lamp(hang=True))
        c.mob(3, h + 1, 3, 'parrot')
        c.vines(.02, 3)
        out.append(c)
    place('treehouse', 'Treehouse', 'Whoever built it was not fond of what walks about at night.', out, land(JUNGLE, FOREST), 'wayside', 7, 'small', icon='oak_leaves')

    out = []
    for v, (wall, wood) in enumerate(((STONE, 'oak'), ({'bricks': 4, 'cracked_stone_bricks': 2, 'mossy_cobblestone': 1}, 'spruce'), (SANDY, 'acacia'))):
        c = Build(f'ruin{v}')
        c.patch(8, TROD if v != 2 else {'sand': 4, 'smooth_sandstone': 1})
        c.box(-5, 0, -4, 5, 0, 4, {wood + '_planks': 3, 'cobblestone': 2, 'coarse_dirt': 1})
        c.walls(-5, 1, -4, 5, 5, 4, wall)
        c.walls(-5, 1, 0, 1, 4, 0, wall)
        for q in ((-3, 4), (3, 4), (-3, -4), (3, -4)):
            c.box(q[0], 2, q[1], q[0], 3, q[1], 'air')
        c.box(0, 1, 4, 0, 3, 4, 'air'); c.box(-2, 1, 0, -2, 2, 0, 'air')
        c.crumble(1, 1, 6.5, scale=2.2)
        for k in range(4):
            c.set(c.r.randint(-4, 4), 1, c.r.randint(-3, 3), log(f'stripped_{wood}_log', 'x'))
        c.rubble(8, 16, wall)
        c.chest(4, 1, -3, 'ruin', 'west')
        c.set(3, 1, -3, 'cobweb'); c.set(-4, 1, -3, 'cobweb'); c.set(-4, 2, 3, 'cobweb')
        c.spawner(-3, 1, -2, 'zombie', 'spider', 'husk' if v == 2 else 'skeleton') if v != 1 else c.guard(-3, 1, -2, 'zombie', 'Squatter', head='leather_helmet', hand='iron_shovel')
        out.append(c)
    place('ruined_house', 'Ruined House', 'The roof went first, then the people.', out, land(PLAINS, FOREST, SAVANNA, DESERT, TAIGA, SWAMP), 'wayside', 9, 'small', adapt='beard_thin', icon='bricks')

    out = []
    for v, wood in enumerate(('spruce', 'dark_oak')):
        c = Build(f'watch{v}')
        c.box(-3, 0, -3, 3, 0, 3, STONE)
        for x in (-3, 3):
            for z in (-3, 3):
                c.box(x, -3, z, x, 15, z, log(wood + '_log'))
        for y in range(1, 11):
            for q in (-3, 3):  # crossed braces
                k = (y - 1) % 5
                for j in (k, min(4, k + 1)):  # each two wide, so that they join
                    c.set(-2 + j, y, q, wood + '_fence'); c.set(q, y, 2 - j, wood + '_fence')
        for y in range(1, 11):
            c.box(-1, y, -1, 1, y, 1, 'air'); c.set(0, y, 0, log(f'stripped_{wood}_log')); c.set(0, y, 1, 'ladder[facing=south,waterlogged=false]')
        c.box(-4, 11, -4, 4, 11, 4, wood + '_planks'); c.set(0, 11, 1, 'ladder[facing=south,waterlogged=false]'); c.set(0, 11, 0, log(f'stripped_{wood}_log'))
        c.box(-3, 12, -3, 3, 14, 3, 'air')
        c.walls(-4, 12, -4, 4, 12, 4, wood + '_fence')
        for x in (-3, 3):
            for z in (-3, 3):
                c.box(x, 12, z, x, 15, z, log(wood + '_log'))
        for k in range(5):
            c.walls(-4 + k, 16 + k, -4 + k, 4 - k, 16 + k, 4 - k, wood + '_planks') if k < 4 else c.set(0, 20, 0, wood + '_fence')
        c.hang(0, 15, 0)
        c.chest(2, 12, -3, 'bandits' if v else 'tower', 'south'); c.set(-2, 12, -3, 'bell[attachment=floor,facing=north,powered=false]', {'id': 'minecraft:bell'})
        for q in ((-2, 12, 2), (2, 12, 2)):
            c.guard(*q, 'pillager' if v else 'skeleton', 'Lookout', hand='crossbow' if v else 'bow', head=None if v else 'iron_helmet')
        c.guard(2, 1, 5, 'pillager' if v else 'zombie', 'Lookout', hand='crossbow' if v else 'iron_sword', head=None if v else 'iron_helmet')
        out.append(c)
    place('watchtower', 'Watchtower', 'It watched the road until the road was gone. Something still watches.', out, land(PLAINS, FOREST, TAIGA, SAVANNA, HILLS, SNOW), 'wayside', 9, 'small', icon='bell')


def odds():
    out = []
    for v in range(2):
        c = Build(f'wagon{v}')
        w = 'spruce' if v else 'oak'
        c.patch(6, TROD); c.clear(5, 4)
        c.box(-1, 2, -3, 1, 2, 2, w + '_planks')
        for z in range(-3, 3):
            for x in (-2, 2):
                c.set(x, 2, z, trapdoor(w, 'west' if x > 0 else 'east'))
        for x, z in ((-2, -2), (2, -2), (-2, 1)):
            c.set(x, 1, z, log(f'stripped_{w}_log', 'x'))
        c.set(3, 1, 3, log(f'stripped_{w}_log'))  # the wheel that came off
        for k in range(3):
            c.set(0, 1, 3 + k, w + '_fence')
        for z in (-3, 0) if v else (-3,):
            c.box(-1, 5, z, 1, 5, z + 1, 'white_wool'); c.box(-2, 3, z, -2, 4, z + 1, 'white_wool'); c.box(2, 3, z, 2, 4, z + 1, 'white_wool')
            for x in (-1, 1):  # one cloth, not three
                c.box(x, 4, z, x, 4, z + 1, 'white_wool')
        c.chest(0, 3, -2, 'caravan', 'south'); c.set(1, 3, 0, 'barrel[facing=up,open=false]'); c.set(-1, 3, 1, HAY)
        c.set(-4, 1, 1, 'barrel[facing=north,open=false]'); c.set(4, 1, -1, HAY)
        c.skull(3, 1, -3, 5)
        for q in ((-3, 1, 3), (3, 1, 1)):
            c.guard(*q, 'zombie' if v else 'skeleton', 'Lost Trader' if v else 'Ambusher', head='leather_helmet', hand='bow' if not v else None)
        out.append(c)
    place('broken_wagon', 'Broken Wagon', 'One wheel short of the next town.', out, land(PLAINS, FOREST, TAIGA, SAVANNA, HILLS), 'wayside', 9, 'small', adapt='beard_thin', icon='minecart')

    out = []
    for v in range(2):
        c = Build(f'graves{v}')
        c.patch(9, {'grass_block[snowy=false]': 3, 'podzol[snowy=false]': 3, 'coarse_dirt': 2}); c.clear(8, 5)
        for x in range(-7, 8):
            for z in (-7, 7):
                c.set(x, 1, z, 'iron_bars') if x % 3 else c.box(x, 1, z, x, 2, z, 'cobblestone_wall')
            for z in (x,):
                for q in (-7, 7):
                    c.set(q, 1, z, 'iron_bars') if z % 3 else c.box(q, 1, z, q, 2, z, 'cobblestone_wall')
        c.box(-1, 1, 7, 1, 2, 7, 'air')
        for x in (-5, -2, 2, 5):
            for z in (-4, 1):
                if c.r.random() < .9:
                    c.set(x, 1, z - 1, c.r.choice([stairs('stone_brick', 'south'), 'mossy_stone_brick_wall', 'chiseled_stone_bricks', stairs('cobblestone', 'south')]))
                    c.set(x, 0, z, 'coarse_dirt'); c.set(x, 0, z + 1, 'coarse_dirt')
                    if c.r.random() < .5:
                        c.dig(x, 0, z, 'graves', 'gravel')
                    c.set(x, 1, z, c.r.choice(['wither_rose', 'poppy', 'air', 'dead_bush', 'air']))
        c.box(0, 1, -4, 0, 3, -4, log('dark_oak_log')); c.line((0, 3, -4), (3, 6, -5), log('dark_oak_wood')); c.line((0, 3, -4), (-2, 5, -3), log('dark_oak_wood'))
        c.set(0, 1, 0, lamp('soul_lantern'))
        c.chest(6, 1, -6, 'graves', 'south')
        for q in ((-4, 1, 3), (4, 1, 3), (0, 1, 4)):
            c.guard(*q, 'zombie' if v else 'skeleton', 'Restless ' + ('Dead' if v else 'Bones'), head='chainmail_helmet', hand='stone_sword' if v else 'bow')
        out.append(c)
    place('graveyard', 'Graveyard', 'Bring a brush and something sharp.', out, land(PLAINS, FOREST, SWAMP, TAIGA, DARK), 'wayside', 8, 'small', adapt='beard_thin', icon='skeleton_skull')

    c = Build('star')
    for x in range(-11, 12):
        for z in range(-11, 12):
            d = math.hypot(x, z)
            if d < 10.5:
                y = round(-5 * (1 - (d / 10) ** 2)) if d < 10 else 0
                c.set(x, y, z, c.pick({'magma_block': 2, 'blackstone': 4, 'obsidian': 1, 'coarse_dirt': 2} if d < 5 else {'coarse_dirt': 4, 'gravel': 2, 'blackstone': 1}))
                c.set(x, y - 1, z, 'blackstone' if d < 6 else 'dirt')
                for k in range(y + 1, 5):
                    c.set(x, k, z, 'air')
    c.blob(0, -3, 0, 3, 2.6, 3, {'crying_obsidian': 2, 'amethyst_block': 3, 'budding_amethyst': 1, 'smooth_basalt': 5, 'raw_iron_block': 2}, .3)
    for q in ((3, -3, 1), (-3, -3, -1), (1, -1, 1)):
        c.set(*q, 'amethyst_cluster[facing=up,waterlogged=false]')
    for i in range(12):
        a = i / 12 * TAU
        c.set(round(math.cos(a) * 11), 1, round(math.sin(a) * 11), c.pick({'coarse_dirt': 3, 'gravel': 1, 'blackstone': 1}))
    c.dig(4, -4, 0, 'star', 'gravel'); c.dig(-3, -4, 3, 'star', 'gravel'); c.dig(0, -4, -4, 'star', 'gravel')
    place('fallen_star', 'Fallen Star', 'The crater still glows. What fell is worth digging for.', c, land(PLAINS, DESERT, SAVANNA, SNOW, TAIGA, BADLANDS), 'wayside', 6, 'small', icon='amethyst_shard')

    c = Build('field')
    c.patch(9, {'coarse_dirt': 2, 'grass_block[snowy=false]': 3}); c.clear(9, 5)
    for x in range(-6, 7):
        for z in range(-6, 7):
            if x == 0:
                c.set(x, 0, z, 'water') if abs(z) < 6 else None
            elif abs(x) < 6 and abs(z) < 6:
                c.set(x, 0, z, 'farmland[moisture=7]')
                k = 'wheat' if x < 0 else 'carrots' if z < 0 else 'potatoes'
                c.set(x, 1, z, f'{k}[age={c.r.randint(3, 7)}]') if c.r.random() < .85 else None
            elif not (z == 6 and abs(x) == 2):
                c.set(x, 1, z, 'oak_fence') if c.r.random() < .85 else None
    c.box(-3, 1, 0, -3, 2, 0, 'oak_fence'); c.set(-3, 0, 0, 'dirt'); c.set(-4, 2, 0, 'oak_fence'); c.set(-2, 2, 0, 'oak_fence'); c.set(-3, 3, 0, 'carved_pumpkin[facing=south]')
    c.set(0, 0, 0, 'water'); c.chest(4, 1, 7, 'farm', 'north', 'barrel'); c.set(5, 1, 7, HAY); c.set(5, 2, 7, HAY); c.set(6, 1, 7, HAY)
    c.set(3, 1, 7, 'composter[level=4]')
    c.mob(-7, 1, 7, 'chicken'); c.mob(-6, 1, 8, 'chicken')
    place('scarecrow_field', 'Scarecrow Field', 'The harvest is still in. The scarecrow has seen why.', [c], land(PLAINS, FOREST, MEADOW), 'wayside', 7, 'small', adapt='beard_thin', icon='wheat')

    c = Build('apiary')
    c.patch(8, {'grass_block[snowy=false]': 4, 'moss_block': 1}); c.clear(7, 5)
    flowers = ['poppy', 'dandelion', 'cornflower', 'allium', 'azure_bluet', 'oxeye_daisy']
    for i in range(40):
        a, d = c.r.random() * TAU, c.r.random() * 7
        x, z = round(math.cos(a) * d), round(math.sin(a) * d)
        c.set(x, 0, z, 'grass_block[snowy=false]'); c.set(x, 1, z, c.r.choice(flowers))
    for x, z in ((-4, -3), (0, -4), (4, -3), (-4, 2)):
        c.box(x, 1, z, x, 1, z, 'stripped_oak_log[axis=y]'); c.set(x, 0, z, 'dirt')
        c.set(x, 2, z, 'beehive[facing=south,honey_level=5]', {'id': 'minecraft:beehive', 'bees': [{'entity_data': {'id': 'minecraft:bee'}, 'min_ticks_in_hive': 600, 'ticks_in_hive': 0}] * 2})
        c.set(x, 3, z, slab('oak'))
    c.shell(3, 0, 2, 7, 3, 6, 'birch_planks', floor='oak_planks')
    for x in (3, 7):
        for z in (2, 6):
            c.box(x, 0, z, x, 3, z, log('stripped_oak_log'))
    c.gable(3, 2, 7, 6, 4, 'oak', 'birch_planks'); c.box(4, 4, 3, 6, 4, 5, 'air'); c.hang(5, 4, 4)
    c.gate(5, 1, 2, 'south'); c.chest(5, 1, 5, 'farm', 'north'); c.set(4, 1, 5, 'crafting_table'); c.set(3, 2, 4, 'glass_pane'); c.set(7, 2, 4, 'glass_pane'); c.set(5, 5, 2, 'honeycomb_block')
    place('apiary', "Beekeeper's Garden", 'Honey in every hive. Mind the bees, or make some smoke.', [c], land(MEADOW, PLAINS, FOREST), 'wayside', 6, 'small', adapt='beard_thin', icon='honeycomb')

    c = Build('icehut')
    c.patch(8, {'snow_block': 5, 'packed_ice': 2}); c.clear(7, 5)
    c.box(-3, 0, -3, 3, 0, 3, 'snow_block'); c.set(0, 0, 0, 'water')
    c.walls(-3, 1, -3, 3, 3, 3, 'spruce_planks'); c.box(-2, 1, -2, 2, 3, 2, 'air')
    for x in (-3, 3):
        for z in (-3, 3):
            c.box(x, 1, z, x, 3, z, log('spruce_log'))
    c.gable(-3, -3, 3, 3, 4, 'spruce', 'spruce_planks'); c.box(-2, 4, -2, 2, 4, 2, 'air'); c.gable(-3, -3, 3, 3, 4, 'spruce', 'spruce_planks')
    c.gate(0, 1, 3, 'north', 'spruce'); c.set(3, 2, 0, 'glass_pane'); c.set(-3, 2, 0, 'glass_pane')
    c.bed(-2, 1, -1, 'north', 'cyan'); c.chest(2, 1, -2, 'fisher', 'south'); c.furnace(1, 1, -2, 'south', 'smoker', True); c.set(2, 1, 1, 'barrel[facing=up,open=false]')
    c.set(5, 1, 0, fire()); c.set(6, 1, 3, 'blue_ice'); c.guard(5, 1, -4, 'stray', 'Frozen Angler', hand='fishing_rod', head='leather_helmet')
    c.mob(-5, 1, 4, 'polar_bear')
    place('ice_hut', "Ice Fisher's Hut", 'A hole in the ice, a stove and patience.', [c], land(SNOW), 'wayside', 9, 'small', adapt='beard_thin', icon='cod')

    c = Build('dock')
    c.box(-4, 1, -4, 4, 1, 3, 'spruce_planks')
    for x in (-4, 4):
        for z in (-4, 3):
            c.box(x, -6, z, x, 5, z, log('spruce_log'))
    c.shell(-3, 1, -3, 3, 5, 2, {'birch_planks': 3, 'stripped_birch_wood[axis=y]': 1}, floor='spruce_planks'); c.gable(-3, -3, 3, 2, 5, 'spruce', 'birch_planks'); c.box(-2, 5, -2, 2, 5, 1, 'air')
    c.gate(0, 2, 2, 'north', 'spruce'); c.set(-2, 3, 2, 'glass_pane'); c.set(2, 3, 2, 'glass_pane'); c.set(3, 3, 0, 'glass_pane')
    for z in range(4, 15):
        c.box(-1, 1, z, 1, 1, z, slab('spruce', 'top'))
        if z % 4 == 0:
            for x in (-1, 1):
                c.box(x, -7, z, x, 2, z, log('stripped_spruce_log')); c.set(x, 3, z, lamp()) if z % 8 == 0 else None
    c.chest(-2, 2, -2, 'fisher', 'south', 'barrel'); c.chest(2, 2, -2, 'fisher', 'south'); c.bed(-2, 2, 0, 'north', 'blue'); c.set(0, 2, -2, 'loom[facing=south]')
    c.mob(0, 2, 0, 'cat'); c.entities.append(((3.5, 1, 10.5), {'id': 'minecraft:oak_boat'}))
    place('fishers_dock', "Fisher's Dock", 'A hut on posts and a plank walk out over the water.', c, land(BEACH), 'wayside', 9, 'small', icon='fishing_rod')


def build():
    camps(); wells(); stones(); shrines(); cabins(); odds()
