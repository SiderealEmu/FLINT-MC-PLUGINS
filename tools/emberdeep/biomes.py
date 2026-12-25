"""The biomes: where they are, what they are made of, what grows and lives there."""
from common import NS, mc, put, state
from plants import VARIANTS
from terrain import T

OWN = f'{NS}:'
FEATURES = {}   # name -> (step, placed feature)
ORDER = []      # placed features in the one order every biome lists them in


# ---------------------------------------------------------------- placing
def uni(a, b): return T('uniform', min_inclusive=a, max_inclusive=b)
def tri(n): return T('trapezoid', min=-n, max=n, plateau=0)
def count(n): return T('count', count=n)
def rarity(n): return T('rarity_filter', chance=n)
def offset(y, x=0, z=0): return T('offset', x=x, y=y, z=z)


def down(n):
    """So many blocks down: in steps, as one may go 16 at most (the server does not start with more)."""
    return [offset(-min(16, n - i)) for i in range(0, n, 16)]


def tag(t, y=0): return T('matching_block_tag', tag=mc(t), offset=[0, y, 0])
def blocks(b, y=0): return T('matching_blocks', blocks=[mc(x) for x in b] if isinstance(b, (list, tuple)) else mc(b), offset=[0, y, 0])
def every(*p): return T('all_of', predicates=list(p))
def need(p): return T('block_predicate_filter', predicate=p)
def solid(y=0): return T('solid', offset=[0, y, 0])


AIR = tag('air')
BIOME, SQUARE = T('biome'), T('in_square')
ANY = T('height_range', height=T('uniform', min_inclusive={'above_bottom': 6}, max_inclusive={'below_top': 6}))
FLOORS = lambda n: T('count_on_every_layer', count=n)
ROOF = [T('environment_scan', direction_of_search='up', max_steps=32, allowed_search_condition=AIR, target_condition=T('solid')), BIOME]


def placed(name, feature, placement, step=9):
    put(f'{NS}/worldgen/placed_feature/{name}', {'feature': feature, 'placement': placement})
    FEATURES[OWN + name] = step
    ORDER.append(OWN + name)


def simple(s): return T('simple_block', to_place=provider(s))


def provider(s):
    if isinstance(s, dict) and 'id' not in s and 'type' not in s:
        return T('weighted', entries=[{'data': state(k), 'weight': w} for k, w in s.items()])
    return state(s)


def scatter(name, what, on, layers=2, tries=48, spread=7, chance=1, survive=None):
    """Patches of something small on the floors."""
    p = [FLOORS(layers)] + ([rarity(chance)] if chance > 1 else []) + [BIOME, count(tries), offset(tri(3), tri(spread), tri(spread)),
         need(every(AIR, blocks(on, -1), *([T('would_survive', state=state(survive))] if survive else [])))]
    placed(name, simple(what), p)


def stand(name, shapes, sink=2, layers=1, chance=1, room=6):
    """Templates standing on the floors, sunk in a little."""
    ids = [{'data': {'id': i}, 'weight': 1} for i, _ in VARIANTS[shapes]]
    p = [FLOORS(layers)] + ([rarity(chance)] if chance > 1 else []) + [need(every(solid(-1), AIR, tag('air', room // 2), tag('air', room))), offset(-sink), BIOME]
    placed(name, T('template', templates=ids), p)


def hang(name, shapes, n=6):
    """Templates hanging from the roof; each is moved down by its own height."""
    alts = [{'data': {'feature': T('template', templates=[{'data': {'id': i}, 'weight': 1}]), 'placement': down(s[1] - 2)}, 'weight': 1} for i, s in VARIANTS[shapes]]
    placed(name, T('weighted_random_selector', features=alts), [count(n), SQUARE, ANY, need(AIR), *ROOF, need(every(tag('air', -4), tag('air', -9), tag('air', -13)))])


ROCK = ['netherrack', 'diorite', 'calcite', 'tuff', 'basalt', 'smooth_basalt', 'blackstone', 'sulfur', 'red_sandstone', 'packed_mud', 'packed_ice', 'moss_block', 'terracotta', 'orange_terracotta', 'red_terracotta']


def ore(name, s, size, veins, rock=ROCK, hidden=0.0):
    t = [{'state': state(s)['id'], 'target': {'predicate_type': 'minecraft:block_match', 'block': mc(b)}} for b in rock]
    placed(name, T('ore', size=size, discard_chance_on_air_exposure=hidden, targets=t), [count(veins), SQUARE, ANY, BIOME], 7)


def spring(name, n, rock):
    placed(name, T('spring_feature', requires_block_below=False, state={'id': 'minecraft:lava', 'properties': {'level': '8', 'source': 'true'}}, valid_blocks=[mc(b) for b in rock]), [count(n), SQUARE, ANY, BIOME], 8)


def features():
    REPL = T('not', predicate=tag('features_cannot_replace'))
    stone = T('not', predicate=tag('lava_pool_stone_cannot_replace'))

    def pool(name, fluid, rim, n, extra=()):
        lake = T('lake', fluid=state(fluid + '[level=0]'), barrier=state(rim), can_place_feature=T('true'), can_replace_with_air_or_fluid=REPL, can_replace_with_barrier=stone)
        placed(name, T('sequence', features=[{'feature': lake, 'placement': []}, *extra]), [FLOORS(n), need(every(solid(-1), AIR)), offset(-1), BIOME], 1)

    # Pools and columns first, they shape the ground.
    geyser = {'feature': simple('potent_sulfur[potent_sulfur_state=wet]'), 'placement': [T('environment_scan', direction_of_search='down', max_steps=4,
              target_condition=every(T('solid'), T('matching_fluids', fluids='minecraft:water', offset=[0, 1, 0], state={'source': 'true'})))]}
    pool('sulfur_pools', 'water', 'sulfur', 2, [geyser])
    pool('lava_pools', 'lava', 'magma_block', 1)

    # Ores, in every kind of rock there is here.
    ore('ore_quartz', 'nether_quartz_ore', 14, 14)
    ore('ore_gold', 'nether_gold_ore', 10, 9)
    ore('ore_quartz_rich', 'nether_quartz_ore', 20, 26)
    ore('ore_gold_rich', 'nether_gold_ore', 14, 26)
    ore('ore_gold_blocks', 'raw_gold_block', 5, 5, ['blackstone', 'netherrack'])
    ore('ore_gilded', 'gilded_blackstone', 16, 12, ['blackstone'])
    ore('ore_magma_rock', 'magma_block', 24, 10)
    ore('ore_debris', 'ancient_debris', 3, 2, hidden=1.0)
    ore('ore_ember', 'shroomlight', 6, 6, ['blackstone', 'packed_mud', 'moss_block', 'netherrack'])
    ore('ore_crying', 'crying_obsidian', 14, 14, ['blackstone', 'obsidian'])
    ore('ore_blue_ice', 'blue_ice', 20, 8, ['packed_ice'])
    ore('ore_cinnabar', 'cinnabar', 24, 8, ['sulfur', 'tuff'])
    ore('ore_soul', 'soul_soil', 24, 8, ['packed_ice', 'blackstone', 'tuff'])
    spring('spring_lava_rock', 6, [b for b in ROCK if b not in ('packed_ice', 'moss_block')])
    spring('spring_lava_many', 40, ['smooth_basalt', 'blackstone', 'basalt', 'magma_block'])

    # Light from the roof where vanilla's glowstone would not hold on.
    glow = lambda on, n, name, s='glowstone': placed(name, T('random_neighbor_spread', accepted_neighbors=[mc(s)], attempts=320, block=state(s), can_replace=AIR, xz_offset=tri(5), y_offset=uni(-8, 0)),
                                                     [count(n), SQUARE, ANY, need(AIR), *ROOF, offset(-1), need(blocks(on, 1))], 7)
    placed('glow_seed', simple('glowstone'), [count(6), SQUARE, ANY, need(AIR), *ROOF, offset(-1), need(blocks([b for b in ROCK if b != 'packed_ice'], 1))], 7)
    glow(['glowstone', *ROCK], 7, 'glow_roof')
    placed('frost_lights', simple('sea_lantern'), [count(5), SQUARE, ANY, need(AIR), *ROOF], 7)

    # Quartz Steppe
    stand('crystals', 'crystal', 1, 1, 2)
    scatter('crystal_buds', {'amethyst_cluster[facing=up,waterlogged=false]': 2, 'large_amethyst_bud[facing=up,waterlogged=false]': 2, 'small_amethyst_bud[facing=up,waterlogged=false]': 3}, ['calcite', 'quartz_block', 'diorite'], 2, 14)
    placed('steppe_lights', simple('pearlescent_froglight[axis=y]'), [count(12), SQUARE, ANY, need(AIR), *ROOF], 7)
    # Ashfall
    stand('ashen_trees', 'ashen_tree', 1, 1)
    stand('vents', 'vent', 0, 1, 3, 4)
    scatter('ash_grass', {'short_dry_grass': 3, 'dead_bush': 1}, ['light_gray_concrete_powder', 'gravel', 'tuff', 'coarse_dirt'], 2, 20)
    # Sulfur Fens
    placed('sulfur_spikes', 'minecraft:sulfur_spike_cluster', [count(uni(14, 30)), SQUARE, ANY, BIOME], 7)
    placed('sulfur_spike', 'minecraft:sulfur_spike', [count(40), SQUARE, ANY, BIOME], 7)
    scatter('fen_growth', {'brown_mushroom': 2, 'dead_bush': 1}, ['mud', 'packed_mud', 'sulfur'], 1, 12)
    # Red Dunes
    stand('hoodoos', 'hoodoo', 2, 1, 3)
    stand('ribs', 'ribs', 3, 1, 12)
    scatter('dune_brush', {'dead_bush': 3, 'short_dry_grass': 5, 'tall_dry_grass': 3}, ['red_sand'], 2, 16, survive='dead_bush')
    placed('dune_cactus', T('block_column', direction='up', allowed_placement=AIR, prioritize_tip=False, layers=[{'height': uni(1, 3), 'provider': state('cactus[age=0]')}]),
           [FLOORS(1), BIOME, count(6), offset(tri(3), tri(7), tri(7)), need(every(AIR, blocks('red_sand', -1), T('would_survive', state=state('cactus[age=0]'))))])
    # Charwood
    stand('charred_trees', 'charred_tree', 1, 4)
    scatter('wither_roses', 'wither_rose', ['soul_soil', 'coarse_dirt'], 1, 8, 4, 4, 'wither_rose')
    scatter('char_brush', {'dead_bush': 2, 'crimson_roots': 1}, ['soul_soil', 'coarse_dirt'], 2, 14)
    scatter('soul_flames', 'soul_fire', ['soul_soil'], 1, 12, 5, 3)
    # Hanging Gardens
    hang('hanging_trees', 'hanging_tree', 26)
    placed('garden_vines', 'minecraft:cave_vine', [count(60), SQUARE, ANY, need(AIR), *ROOF, offset(-1)])
    placed('garden_blossoms', 'minecraft:spore_blossom', [count(9), SQUARE, ANY, need(AIR), *ROOF, offset(-1)])
    scatter('garden_floor', {'moss_carpet': 4, 'warped_roots': 3, 'nether_sprouts': 3, 'azalea': 1}, ['moss_block'], 2, 40)
    # Magma Rifts
    stand('cones', 'cone', 2, 1, 5)
    scatter('rift_fire', 'fire', ['magma_block', 'netherrack'], 2, 20)
    # Soulfrost
    stand('ice_needles', 'ice_needle', 2, 1, 2)
    placed('icicles', 'minecraft:icicle_cluster', [count(24), SQUARE, ANY, need(AIR), BIOME], 7)
    scatter('frost_snow', {'snow[layers=1]': 3, 'snow[layers=2]': 2, 'snow[layers=3]': 1}, ['snow_block', 'powder_snow', 'soul_soil'], 3, 60)
    scatter('frost_flames', 'soul_fire', ['soul_soil'], 1, 16, 5, 2)
    # Gilded Hollows
    stand('gold_teeth', 'gold_tooth', 1, 1, 2)
    placed('gold_drips', T('block_column', direction='down', allowed_placement=AIR, prioritize_tip=True, layers=[{'height': uni(1, 7), 'provider': state('blackstone_wall[up=true]')}, {'height': 1, 'provider': state('shroomlight')}]),
           [count(10), SQUARE, ANY, need(AIR), *ROOF, offset(-1)])
    # Mushroom Vault
    placed('vault_mushrooms', T('random_boolean_selector', feature_true={'feature': 'minecraft:huge_red_mushroom', 'placement': []}, feature_false={'feature': 'minecraft:huge_brown_mushroom', 'placement': []}),
           [FLOORS(3), need(every(AIR, blocks(['mycelium', 'podzol'], -1))), BIOME])
    scatter('vault_small', {'red_mushroom': 3, 'brown_mushroom': 3}, ['mycelium', 'podzol'], 3, 12)
    placed('vault_lights', simple('ochre_froglight[axis=y]'), [count(14), SQUARE, ANY, need(AIR), *ROOF], 7)
    # Weeping Spires
    stand('spires', 'spire', 2, 1)
    scatter('spire_buds', {'amethyst_cluster[facing=up,waterlogged=false]': 1, 'medium_amethyst_bud[facing=up,waterlogged=false]': 2}, ['obsidian', 'crying_obsidian', 'blackstone'], 1, 10)


ORES = [OWN + o for o in ('ore_quartz', 'ore_gold', 'ore_debris', 'ore_magma_rock', 'spring_lava_rock')]
LIGHT = [OWN + 'glow_seed', OWN + 'glow_roof']


def own(*names): return [OWN + n for n in names]


#   t heat, g growth, h hollows, r rifts, y height: where the biome lies among the climates.
BIOMES = [
    {'id': 'minecraft:nether_wastes', 'at': [{'t': .1, 'g': -.05, 'h': -.25}]},
    {'id': 'minecraft:soul_sand_valley', 'at': [{'t': -.2, 'g': -.45, 'h': -.05}]},
    {'id': 'minecraft:crimson_forest', 'at': [{'t': .35, 'g': .3, 'h': .1}]},
    {'id': 'minecraft:warped_forest', 'at': [{'t': -.35, 'g': .35, 'h': .05}]},
    {'id': 'minecraft:basalt_deltas', 'at': [{'t': -.05, 'g': -.4, 'h': .4}]},
    {'id': f'{NS}:quartz_steppe', 'at': [{'t': .05, 'g': 0.0, 'h': [.42, 2]}], 'fog': '#8d7f86', 'sound': 'nether_wastes', 'particle': ('white_ash', .01),
     'blocks': {'ceiling': [('calcite', 'patches', .1), 'diorite'], 'floor': [('quartz_block', 'patches', .45), ('smooth_quartz', 'mottle', .5), ('diorite', 'patches', -.35, ), 'calcite'], 'body': [('calcite', 'patches', .15), 'diorite']},
     'features': own('ore_quartz_rich', 'crystals', 'crystal_buds', 'steppe_lights') + ORES,
     'mobs': [('zombified_piglin', 60, 2, 4), ('piglin', 20, 2, 3), ('ghast', 30, 1, 1), ('enderman', 4, 1, 2)]},
    {'id': f'{NS}:ashfall', 'at': [{'t': .3, 'g': -.4, 'h': -.05}], 'fog': '#5b5654', 'sound': 'basalt_deltas', 'particle': ('white_ash', .11),
     'blocks': {'ceiling': [('basalt', 'patches', .2), 'tuff'], 'floor': [('gravel', 'patches', .4), ('tuff', 'mottle', .6), 'light_gray_concrete_powder'], 'body': [('basalt', 'patches', .25), 'tuff']},
     'features': own('ashen_trees', 'vents', 'ash_grass', 'ore_soul') + ORES + LIGHT,
     'mobs': [('blaze', 12, 1, 2), ('wither_skeleton', 25, 1, 3), ('magma_cube', 30, 1, 3), ('ghast', 20, 1, 1)]},
    {'id': f'{NS}:sulfur_fens', 'at': [{'t': 0.0, 'g': .5, 'h': -.1}], 'fog': '#6f7d22', 'sound': 'warped_forest', 'particle': ('warped_spore', .01), 'water': '#9ccf2a',
     'blocks': {'ceiling': [('sulfur', 'patches', 0.0), 'tuff'], 'floor': [('mud', 'patches', .3), ('packed_mud', 'mottle', .5), 'sulfur'], 'body': [('sulfur', 'patches', -.05), 'tuff']},
     'features': own('sulfur_pools', 'ore_cinnabar', 'sulfur_spikes', 'sulfur_spike', 'fen_growth') + ORES + LIGHT,
     'mobs': [('sulfur_cube', 50, 1, 3), ('slime', 60, 1, 3), ('witch', 6, 1, 1), ('bogged', 25, 1, 3), ('enderman', 2, 1, 2)]},
    {'id': f'{NS}:red_dunes', 'at': [{'t': .5, 'g': -.15, 'h': .22}], 'fog': '#7a3416', 'sound': 'nether_wastes', 'particle': ('ash', .02),
     'blocks': {'ceiling': 'red_sandstone', 'floor': 'red_sand', 'bands': True, 'body': 'red_sandstone'},
     'features': own('hoodoos', 'ribs', 'dune_brush', 'dune_cactus') + ORES + LIGHT,
     'mobs': [('husk', 70, 1, 4), ('parched', 25, 1, 3), ('magma_cube', 15, 1, 2), ('ghast', 20, 1, 1)]},
    {'id': f'{NS}:charwood', 'at': [{'t': .5, 'g': .08, 'h': -.18}], 'fog': '#1c1210', 'sound': 'soul_sand_valley', 'particle': ('ash', .05),
     'blocks': {'ceiling': 'blackstone', 'floor': [('soul_soil', 'patches', .3), ('gravel', 'mottle', .7), 'coarse_dirt'], 'body': [('netherrack', 'patches', .5), 'blackstone']},
     'features': own('charred_trees', 'wither_roses', 'char_brush', 'soul_flames', 'ore_ember') + ORES + LIGHT,
     'mobs': [('wither_skeleton', 60, 1, 4), ('skeleton', 20, 1, 3), ('blaze', 5, 1, 1), ('enderman', 4, 1, 2)]},
    {'id': f'{NS}:mushroom_vault', 'at': [{'t': -.05, 'g': .4, 'h': [.3, 2]}], 'fog': '#4a2f36', 'sound': 'crimson_forest', 'particle': ('crimson_spore', .01),
     'blocks': {'ceiling': [('packed_mud', 'patches', 0.0), 'netherrack'], 'top': [('podzol', 'patches', .45), 'mycelium'], 'floor': 'dirt', 'body': [('packed_mud', 'patches', .1), 'netherrack']},
     'features': own('vault_mushrooms', 'vault_small', 'vault_lights', 'ore_ember') + ORES,
     'mobs': [('zombified_piglin', 10, 1, 2)], 'creatures': [('mooshroom', 12, 2, 4)]},
    {'id': f'{NS}:hanging_gardens', 'at': [{'t': [-.3, .2], 'g': .4, 'h': [.12, 2], 'y': [.6, 1.0]}, {'t': .1, 'g': .75, 'h': [-.1, 2], 'y': [.35, 1.0]}], 'fog': '#1d3a30', 'sound': 'warped_forest', 'particle': ('spore_blossom_air', .004),
     'blocks': {'ceiling': 'moss_block', 'floor': 'moss_block', 'body': 'netherrack'},
     'features': own('hanging_trees', 'garden_vines', 'garden_blossoms', 'garden_floor') + ORES,
     'mobs': [('cave_spider', 20, 1, 3), ('enderman', 6, 1, 2), ('piglin', 10, 2, 3)]},
    {'id': f'{NS}:magma_rifts', 'at': [{'r': [.72, 2], 'y': [0.0, .62]}], 'fog': '#5a1c05', 'sound': 'basalt_deltas', 'particle': ('lava', .0012),
     'blocks': {'ceiling': 'smooth_basalt', 'floor': [('magma_block', 'mottle', .35), ('blackstone', 'patches', .2), 'smooth_basalt'], 'body': [('blackstone', 'patches', .1), ('magma_block', 'mottle', .75), 'smooth_basalt']},
     'features': own('lava_pools', 'cones', 'rift_fire', 'spring_lava_many') + ORES + LIGHT,
     'mobs': [('magma_cube', 80, 1, 4), ('blaze', 15, 1, 2), ('ghast', 20, 1, 1)]},
    {'id': f'{NS}:soulfrost', 'at': [{'t': [-2, -.55], 'g': -.1, 'h': 0.0}], 'fog': '#5f8ea3', 'sound': 'soul_sand_valley', 'particle': ('snowflake', .02),
     'blocks': {'ceiling': 'packed_ice', 'floor': [('soul_soil', 'patches', .5), ('powder_snow', 'mottle', .85), 'snow_block'], 'body': [('snow_block', 'patches', .6), 'packed_ice']},
     'features': own('ore_blue_ice', 'ore_soul', 'ice_needles', 'icicles', 'frost_lights', 'frost_snow', 'frost_flames') + ORES[:3],
     'mobs': [('stray', 60, 1, 4), ('skeleton', 15, 1, 2), ('ghast', 15, 1, 1), ('enderman', 3, 1, 2)]},
    {'id': f'{NS}:gilded_hollows', 'at': [{'t': .4, 'g': 0.0, 'h': [-2, -.42]}, {'t': [.3, .7], 'g': -.05, 'h': .1, 'y': [0.0, .3]}], 'fog': '#4a3410', 'sound': 'crimson_forest', 'particle': ('ash', .01),
     'blocks': {'ceiling': 'blackstone', 'floor': [('gilded_blackstone', 'mottle', .8), ('netherrack', 'patches', .5), 'blackstone'], 'body': 'blackstone'},
     'features': own('ore_gold_rich', 'ore_gold_blocks', 'ore_gilded', 'gold_teeth', 'gold_drips') + ORES + LIGHT,
     'mobs': [('piglin', 70, 2, 4), ('piglin_brute', 3, 1, 1), ('zombified_piglin', 20, 1, 3), ('hoglin', 12, 1, 2)]},
    {'id': f'{NS}:weeping_spires', 'at': [{'t': -.35, 'g': 0.0, 'h': [.3, 2]}, {'t': -.3, 'g': 0.0, 'h': [-2, -.5]}], 'fog': '#25103a', 'sound': 'warped_forest', 'particle': ('portal', .006),
     'blocks': {'ceiling': 'blackstone', 'floor': [('crying_obsidian', 'mottle', .75), ('obsidian', 'patches', .3), 'blackstone'], 'body': 'blackstone'},
     'features': own('ore_crying', 'spires', 'spire_buds') + ORES + LIGHT,
     'mobs': [('enderman', 40, 1, 3), ('ghast', 20, 1, 1), ('endermite', 6, 1, 2)]},
]


# Handicaps that give every biome its share of the land (tools/emberdeep/shares.py finds them).
HANDICAP = {'nether_wastes': 0.371, 'soul_sand_valley': 0.376, 'crimson_forest': 0.2, 'warped_forest': 0.268, 'basalt_deltas': 0.301, 'quartz_steppe': 0.256, 'ashfall': 0.247, 'sulfur_fens': 0.192, 'red_dunes': 0.0, 'charwood': 0.06, 'mushroom_vault': 0.119, 'hanging_gardens': 0.25, 'magma_rifts': 0.412, 'soulfrost': 0.295, 'gilded_hollows': 0.228, 'weeping_spires': 0.38}
for _b in BIOMES:
    for _p in _b['at']:
        _p['o'] = HANDICAP.get(_b['id'].split(':')[1], 0.0)


def build():
    features()
    for b in BIOMES:
        if b['id'].startswith('minecraft:'):
            continue
        steps = [[] for _ in range(11)]
        for f in sorted(set(b['features']), key=ORDER.index):
            steps[FEATURES[f]].append(f)
        steps[7] = ['minecraft:ore_ancient_debris_large'] + steps[7]
        spawn = lambda m: {'type': mc(m[0]), 'weight': m[1], 'count': m[2] if m[2] == m[3] else uni(m[2], m[3])}
        s = 'minecraft:ambient.' + b['sound']
        kind, p = b['particle']
        put(f"{NS}/worldgen/biome/{b['id'].split(':')[1]}", {
            'attributes': {
                'minecraft:audio/ambient_sounds': {'loop': s + '.loop', 'additions': {'sound': s + '.additions', 'tick_chance': .0111},
                                                   'mood': {'block_search_extent': 8, 'offset': 2.0, 'sound': s + '.mood', 'tick_delay': 6000}},
                'minecraft:audio/background_music': {'default': {'min_delay': 12000, 'max_delay': 24000, 'sound': 'minecraft:music.nether.' + b['sound']}},
                'minecraft:gameplay/natural_mob_spawns': {'modifier': 'overlay', 'argument': {'spawn_costs': {}, 'spawns_by_category': {
                    'monster': [spawn(m) for m in b['mobs']],
                    'creature': [spawn(m) for m in [('strider', 60, 1, 2), *b.get('creatures', [])]]}}},
                'minecraft:visual/ambient_particles': {'modifier': 'append', 'argument': [{'particle': {'type': mc(kind)}, 'probability': p}]},
                'minecraft:visual/fog_color': b['fog']},
            'carvers': 'minecraft:nether_cave', 'downfall': 0.0, 'temperature': 2.0, 'has_precipitation': False,
            'effects': {'water_color': b.get('water', '#3f76e4')}, 'features': steps})


def tags():
    """The new biomes belong to the Nether; it is what fortresses and portals ask for. Tags add up, so these files name only what is new."""
    own = [b['id'] for b in BIOMES if b['id'].startswith(NS)]
    for name, values in (('is_nether', own),
                         ('has_structure/bastion_remnant', [f'{NS}:{b}' for b in ('ashfall', 'charwood', 'quartz_steppe', 'gilded_hollows', 'mushroom_vault')]),
                         ('has_structure/nether_fossil', [f'{NS}:{b}' for b in ('red_dunes', 'soulfrost')])):
        put(f'minecraft/tags/worldgen/biome/{name}', {'values': values})
