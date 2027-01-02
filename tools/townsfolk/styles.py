"""The kinds of villages: what they are built of, how their roofs go, where they stand and who
lives in them. All names and mixtures are our own."""
from base import mc

T = '#minecraft:'
CAMP = T + 'has_structure/abandoned_camp_'
ALL = {}


class Style:
    """`roof`: (shape, kind of stairs, kind for its edge). `F`: how high the ground floor lies.
    `frame`: logs or a block for posts and beams. `wall`, `up`: what fills the walls, below and
    above. `path`: what streets are made of; `over`: what carries them over water."""
    F, foot, jetty, porch, chimney, wet, deep = 0, 'square', False, 'awning', 'brick', False, False
    soil = 'grass_block[snowy=false]'
    path = {'dirt_path': 10, 'coarse_dirt': 1}
    over = None
    shutter = True
    glass = 'glass_pane'
    lamp = 'lantern'
    straw = 'hay_block[axis=y]'
    crops = ('wheat[age=7]', 'carrots[age=7]', 'potatoes[age=7]')
    animals = ('cow', 'pig', 'chicken', 'sheep')
    rugs = ('red', 'white')
    beds = ('red', 'white')
    flowers = ('poppy', 'dandelion', 'cornflower', 'oxeye_daisy')
    pots = ('poppy', 'dandelion', 'cornflower')
    bush = 'oak'
    trees = ('oak',)
    leafpile = None
    bank = None
    sizes = ('hamlet', 'village', 'town', 'city')
    weight = 1.0
    outpost = True
    guard = 'plain'

    def __init__(self, id, name, about, icon, biomes, **k):
        self.id, self.name, self.about, self.icon, self.biomes = id, name, about, icon, biomes
        for a, v in k.items():
            assert hasattr(Style, a) or a in ('found', 'frame', 'wall', 'up', 'floor', 'wood', 'roof', 'flag'), a
            setattr(self, a, v)
        if 'up' not in k:
            self.up = self.wall
        self.over = self.over or self.floor
        ALL[id] = self


Style('oakstead', 'Oakstead', 'Timber-framed houses surrounded by open wheat fields', 'wheat',
      ['plains', 'sunflower_plains', T + 'has_structure/village_plains', CAMP + 'meadow'],
      found={'cobblestone': 6, 'stone_bricks': 3, 'mossy_cobblestone': 1}, frame='stripped_oak_log', wall={'white_terracotta': 6, 'calcite': 2}, up='white_terracotta', floor='oak_planks', wood='oak',
      roof=('gable', 'dark_oak', 'spruce'), jetty=True, flag='yellow', trees=('oak', 'oak_bees_005'))
Style('timberfall', 'Timberfall', 'Log cabins built in a forest clearing', 'iron_axe',
      ['forest', 'birch_forest', 'old_growth_birch_forest', 'flower_forest', CAMP + 'forest', CAMP + 'birch_forest', CAMP + 'old_growth_birch_forest', CAMP + 'flower_forest'],
      found={'cobblestone': 5, 'mossy_cobblestone': 4}, frame='birch_log', wall='stripped_oak_wood[axis=y]', up='birch_planks', floor='birch_planks', wood='birch', roof=('gable', 'oak', 'birch'), flag='lime', beds=('lime', 'white'), rugs=('lime', 'green'),
      flowers=('lily_of_the_valley', 'azure_bluet', 'dandelion', 'allium'), pots=('lily_of_the_valley', 'azure_bluet', 'birch_sapling'), bush='birch', trees=('birch', 'oak'), animals=('pig', 'chicken', 'sheep'))
Style('amberfield', 'Amberfield', 'Harvest barns under red and golden poplars', 'pumpkin',
      ['dappled_forest', 'wildlands:maple_forest', 'wildlands:golden_grove', CAMP + 'dappled_forest'],
      found={'bricks': 5, 'granite': 2, 'mud_bricks': 2}, frame='stripped_spruce_log', wall={'poplar_planks': 1}, up={'yellow_terracotta': 5, 'orange_terracotta': 1}, floor='poplar_planks', wood='poplar', roof=('steep', 'brick', 'spruce'), flag='orange',
      beds=('orange', 'brown'), rugs=('orange', 'brown'), flowers=('orange_tulip', 'dandelion', 'poppy'), pots=('orange_tulip', 'red_mushroom', 'poplar_sapling'), bush='orange_poplar', trees=('oak',), crops=('wheat[age=7]', 'potatoes[age=7]', 'beetroots[age=3]'))
Style('petalbrook', 'Petalbrook', 'Curved roofs, paper screens, and cherry blossom streams', 'cherry_sapling',
      ['cherry_grove', 'wildlands:blossom_orchard', 'wildlands:snowy_cherry_grove', CAMP + 'cherry_grove'],
      found={'stone_bricks': 5, 'andesite': 2}, frame='cherry_log', wall='white_concrete', up='white_concrete', floor='cherry_planks', wood='cherry', roof=('pagoda', 'deepslate_tile', 'cherry'), F=1, flag='pink', beds=('pink', 'white'), rugs=('pink', 'white'),
      path={'dirt_path': 5, 'gravel': 3, 'stone': 1}, glass='white_stained_glass_pane', shutter=False, flowers=('pink_tulip', 'allium', 'lily_of_the_valley', 'azure_bluet'), pots=('cherry_sapling', 'pink_tulip', 'azalea_bush'), bush='cherry', trees=('cherry',), porch='porch')
Style('longhall', 'Longhall', 'Steep timber halls built for northern winters', 'spruce_log',
      [T + 'is_taiga', T + 'has_structure/village_taiga'],
      found={'cobblestone': 6, 'stone': 2, 'mossy_cobblestone': 2}, frame='spruce_log', wall='spruce_planks', up='stripped_spruce_wood[axis=y]', floor='spruce_planks', wood='spruce', roof=('steep', 'dark_oak', 'spruce'), flag='red', beds=('brown', 'red'),
      rugs=('brown', 'red'), flowers=('fern', 'oxeye_daisy', 'poppy'), pots=('fern', 'red_mushroom', 'spruce_sapling'), bush='spruce', trees=('spruce', 'pine'), crops=('potatoes[age=7]', 'beetroots[age=3]', 'sweet_berry_bush[age=3]'), animals=('goat', 'sheep', 'pig'), guard='north')
Style('frosthold', 'Frosthold', 'Snow-buried houses with steep blue roofs and warm hearths', 'snowball',
      ['snowy_plains', 'ice_spikes', 'snowy_beach', 'frozen_river', T + 'has_structure/village_snowy', T + 'has_structure/igloo'],
      found={'stone_bricks': 5, 'polished_andesite': 2}, frame='stripped_spruce_log', wall={'snow_bricks': 5, 'calcite': 1}, up='spruce_planks', floor='spruce_planks', wood='spruce', roof=('steep', 'blue_wool', 'packed_ice_brick'), flag='light_blue', beds=('light_blue', 'white'), rugs=('light_blue', 'white'),
      path={'dirt_path': 4, 'gravel': 4, 'packed_ice': 1}, flowers=('cornflower', 'azure_bluet'), pots=('cornflower', 'blue_orchid', 'spruce_sapling'), bush='spruce', trees=('spruce', 'pine'), crops=('potatoes[age=7]', 'beetroots[age=3]', 'carrots[age=7]'), animals=('goat', 'sheep', 'rabbit'), guard='north')
Style('sunmarket', 'Sunmarket', 'White domes, shaded alleys, and bustling desert stalls', 'cactus',
      ['desert', T + 'has_structure/village_desert', T + 'has_structure/desert_pyramid'],
      found={'cut_sandstone': 5, 'sandstone': 2}, frame='chiseled_sandstone', wall={'smooth_sandstone': 7, 'sandstone': 2, 'white_terracotta': 2}, up={'white_terracotta': 5, 'smooth_sandstone': 3}, floor='smooth_sandstone', wood='acacia', roof=('flat', 'sandstone', 'cut_copper'), soil='sand', bank='sandstone',
      path={'packed_mud': 6, 'smooth_sandstone': 2, 'mud_bricks': 1}, over='jungle_planks', flag='orange', beds=('orange', 'cyan'), rugs=('orange', 'cyan', 'red'), chimney=None, shutter=False, glass='orange_stained_glass_pane', flowers=('dead_bush',), pots=('cactus', 'dead_bush'), bush='acacia', trees=('acacia',),
      crops=('wheat[age=7]', 'beetroots[age=3]', 'melon'), animals=('camel', 'rabbit', 'chicken'), guard='desert')
Style('redgrass', 'Redgrass', 'Round earthen huts thatched with dry grass', 'acacia_sapling',
      [T + 'is_savanna', 'savanna', 'savanna_plateau', 'windswept_savanna', T + 'has_structure/village_savanna'],
      found={'packed_mud': 4, 'terracotta': 2}, frame='acacia_log', wall={'terracotta': 5, 'orange_terracotta': 2, 'packed_mud': 2}, floor='acacia_planks', wood='acacia', roof=('cone', 'hay', 'acacia'), foot='round', flag='orange', beds=('orange', 'red'), rugs=('orange', 'yellow', 'red'), chimney=None, shutter=False,
      flowers=('orange_tulip', 'dandelion'), pots=('acacia_sapling', 'orange_tulip', 'dead_bush'), bush='acacia', trees=('acacia',), animals=('cow', 'goat', 'horse'), guard='desert')
Style('claimstake', 'Claimstake', 'A dusty prospecting town built around the mines', 'gold_nugget',
      [T + 'is_badlands', CAMP + 'wooded_badlands'],
      found={'red_sandstone': 4, 'granite': 2}, frame='stripped_dark_oak_log', wall='spruce_planks', up='oak_planks', floor='spruce_planks', wood='spruce', roof=('low', 'dark_oak', 'spruce'), soil='red_sand', bank='red_sandstone', path={'coarse_dirt': 5, 'packed_mud': 3, 'red_sandstone': 2},
      F=1, porch='porch', flag='brown', beds=('brown', 'gray'), rugs=('brown', 'red'), chimney=None, flowers=('dead_bush',), pots=('cactus', 'dead_bush'), bush='oak', trees=('oak',), crops=('potatoes[age=7]', 'wheat[age=7]', 'beetroots[age=3]'), animals=('horse', 'donkey', 'chicken'), guard='desert')
Style('canopy', 'Canopy', 'Stilted bamboo walkways suspended high in the jungle', 'bamboo',
      [T + 'is_jungle', CAMP + 'bamboo_jungle', CAMP + 'sparse_jungle'],
      found='jungle_log[axis=y]', frame='jungle_log', wall='bamboo_planks', up='bamboo_mosaic', floor='bamboo_planks', wood='bamboo', roof=('steep', 'jungle', 'bamboo'), F=3, porch='deck', flag='green', beds=('green', 'yellow'), rugs=('green', 'yellow', 'lime'), chimney=None, shutter=False,
      path={'dirt_path': 5, 'moss_block': 3, 'mossy_cobblestone': 1}, flowers=('blue_orchid', 'fern', 'allium'), pots=('blue_orchid', 'bamboo', 'fern'), bush='jungle', trees=('jungle_tree_no_vine', 'jungle_bush'), crops=('melon', 'carrots[age=7]', 'potatoes[age=7]'), animals=('parrot', 'pig', 'chicken'), guard='wild')
Style('mirefoot', 'Mirefoot', 'Raised boardwalks and timber homes over the marsh', 'lily_pad',
      ['swamp', 'mangrove_swamp', T + 'has_structure/swamp_hut', CAMP + 'swamp'],
      found='mangrove_log[axis=y]', frame='mangrove_log', wall={'mud_bricks': 6, 'packed_mud': 2}, up='mangrove_planks', floor='mangrove_planks', wood='mangrove', roof=('gable', 'spruce', 'mangrove'), F=3, porch='deck', wet=True, flag='green', beds=('green', 'brown'), rugs=('green', 'brown'), chimney=None,
      path={'spruce_planks': 4, 'mangrove_planks': 4}, over='mangrove_planks', flowers=('blue_orchid', 'fern'), pots=('blue_orchid', 'mangrove_propagule', 'brown_mushroom'), bush='mangrove', trees=(), crops=('sugar_cane',), animals=('frog', 'chicken'), guard='wild')
Style('duskmere', 'Duskmere', 'Steep gables and candlelit lanes beneath the dark canopy', 'dark_oak_sapling',
      ['dark_forest', T + 'has_structure/woodland_mansion'],
      found={'polished_deepslate': 3, 'cobbled_deepslate': 4, 'deepslate_bricks': 2}, frame='dark_oak_log', wall={'mud_bricks': 6, 'packed_mud': 1}, up={'light_gray_terracotta': 1}, floor='dark_oak_planks', wood='dark_oak', roof=('steep', 'deepslate_tile', 'dark_oak'), jetty=True, flag='purple', beds=('purple', 'gray'),
      rugs=('purple', 'black'), path={'dirt_path': 5, 'cobbled_deepslate': 2, 'gravel': 2}, glass='purple_stained_glass_pane', flowers=('allium', 'azure_bluet', 'fern'), pots=('red_mushroom', 'brown_mushroom', 'dark_oak_sapling'), bush='dark_oak', trees=('dark_oak',), animals=('pig', 'chicken', 'cow'))
Style('palewatch', 'Palewatch', 'Quiet watchtowers and lantern-lit lanes in the pale forest', 'pale_oak_sapling',
      ['pale_garden', 'wildlands:gloomwood', CAMP + 'pale_garden'],
      found={'polished_tuff': 4, 'tuff_bricks': 3}, frame='pale_oak_log', wall={'resin_bricks': 6, 'chiseled_resin_bricks': 1}, up='pale_oak_planks', floor='pale_oak_planks', wood='pale_oak', roof=('steep', 'tuff_brick', 'pale_oak'), flag='orange', beds=('orange', 'light_gray'), rugs=('orange', 'gray'),
      path={'dirt_path': 4, 'pale_moss_block': 4, 'gravel': 1}, glass='orange_stained_glass_pane', flowers=('closed_eyeblossom', 'open_eyeblossom'), pots=('closed_eyeblossom', 'open_eyeblossom', 'pale_oak_sapling'), bush='pale_oak', trees=(), animals=('sheep', 'chicken'), sizes=('hamlet', 'village', 'town'))
Style('capholm', 'Capholm', 'Homes carved directly into giant red and brown mushrooms', 'red_mushroom',
      ['mushroom_fields'],
      found='mushroom_stem', frame='mushroom_stem', wall='mushroom_stem', floor='birch_planks', wood='birch', roof=('cap', 'red_mushroom_block', 'birch'), foot='round', soil='mycelium[snowy=false]', path={'dirt_path': 5, 'podzol': 2, 'coarse_dirt': 2}, flag='red', beds=('red', 'pink'), rugs=('red', 'white', 'pink'), chimney=None,
      shutter=False, lamp='lantern', flowers=('red_mushroom', 'brown_mushroom'), pots=('red_mushroom', 'brown_mushroom'), bush='flowering_azalea', trees=(), crops=('beetroots[age=3]', 'carrots[age=7]', 'potatoes[age=7]'), animals=('mooshroom',), outpost=False)
Style('saltquay', 'Saltquay', 'Whitewashed harbor cottages and drying fishing nets', 'cod',
      ['beach', 'stony_shore', T + 'is_beach'],
      found={'stone_bricks': 4, 'cobblestone': 3, 'andesite': 1}, frame='stripped_oak_log', wall={'white_concrete': 1}, up='light_blue_terracotta', floor='oak_planks', wood='oak', roof=('hip', 'dark_prismarine', 'oak'), soil='sand', bank='sandstone', path={'oak_planks': 5, 'gravel': 3, 'sandstone': 2}, F=1, flag='blue',
      beds=('blue', 'white'), rugs=('blue', 'white'), flowers=('dead_bush',), pots=('blue_orchid', 'cornflower', 'fern'), bush='oak', trees=(), crops=('potatoes[age=7]', 'beetroots[age=3]', 'sugar_cane'), animals=('turtle', 'cat', 'chicken'), sizes=('hamlet', 'village', 'town'))
Style('driftmoor', 'Driftmoor', 'A floating settlement of lashed rafts and boat docks', 'oak_boat',
      [T + 'is_ocean'],
      found='spruce_planks', frame='stripped_spruce_log', wall={'oak_planks': 3, 'spruce_planks': 2}, up='white_wool', floor='spruce_planks', wood='spruce', roof=('low', 'cyan_wool', 'spruce'), F=1, wet=True, porch='deck', flag='cyan', beds=('cyan', 'white'), rugs=('cyan', 'blue'), chimney=None, path={'spruce_planks': 5, 'oak_planks': 3},
      soil='spruce_planks', flowers=(), pots=('blue_orchid', 'fern', 'cornflower'), bush='oak', trees=(), crops=('sugar_cane',), animals=('cat', 'chicken'), sizes=('hamlet', 'village', 'town'), outpost=False)
Style('highcairn', 'Highcairn', 'Wind-carved stone dwellings perched on mountain ridges', 'goat_horn',
      [T + 'is_hill', 'stony_peaks', 'meadow', 'grove', 'snowy_slopes', T + 'is_mountain', CAMP + 'windswept_forest'],
      found={'cobblestone': 5, 'stone': 3, 'andesite': 2}, frame='stripped_spruce_log', wall={'cobblestone': 4, 'stone': 3, 'andesite': 2}, up='spruce_planks', floor='spruce_planks', wood='spruce', roof=('low', 'cobbled_deepslate', 'spruce'), flag='white', beds=('white', 'gray'), rugs=('gray', 'white'), path={'gravel': 5, 'cobblestone': 3, 'dirt_path': 2},
      flowers=('cornflower', 'azure_bluet', 'oxeye_daisy'), pots=('fern', 'cornflower', 'spruce_sapling'), bush='spruce', trees=('spruce',), crops=('potatoes[age=7]', 'carrots[age=7]', 'beetroots[age=3]'), animals=('goat', 'llama', 'sheep'), sizes=('hamlet', 'village', 'town'), guard='north')
Style('deepdelve', 'Deepdelve', 'Stone-cut streets lit by lanterns deep underground', 'deepslate_bricks',
      ['dripstone_caves', 'lush_caves', 'sulfur_caves', 'ice_caves', T + 'is_overworld'],
      found={'polished_deepslate': 3, 'deepslate_bricks': 3}, frame='polished_basalt', wall={'deepslate_bricks': 7, 'cracked_deepslate_bricks': 1, 'tuff_bricks': 2}, up={'tuff_bricks': 4, 'polished_tuff': 2}, floor='polished_tuff', wood='dark_oak', roof=('gable', 'cut_copper', 'polished_deepslate'), deep=True, soil='moss_block',
      path={'polished_deepslate': 5, 'deepslate_tiles': 4, 'tuff_bricks': 2}, flag='red', beds=('red', 'gray'), rugs=('red', 'gray', 'black'), chimney=None, shutter=False, glass='yellow_stained_glass_pane', flowers=('azalea', 'fern'), pots=('azalea_bush', 'brown_mushroom', 'fern'), bush='azalea', trees=(), crops=('potatoes[age=7]', 'beetroots[age=3]', 'carrots[age=7]'),
      animals=('goat', 'chicken'), sizes=('village', 'town'), outpost=False, guard='deep')

# Pillagers build with what their land gives, in darker colours. Which style each of them borrows from.
OUTPOSTS = [s for s in ALL.values() if s.outpost]
