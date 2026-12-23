"""The biomes: where they are, what they are made of, what grows and lives there."""
from base import NS, mc, placing, put, state
from biomes import AIR, BIOME, FEATURES, FLOORS, ORDER, SQUARE, T, VARIANTS, blocks, count, every, need, offset, placed, rarity, scatter, simple, solid, tag, tri, uni

OWN = f'{NS}:'
GROUND = ['end_stone', OWN + 'gloam_turf', OWN + 'moonmoss', OWN + 'dust', OWN + 'hushstone']
HERE = T('height_range', height=T('uniform', min_inclusive={'absolute': 8}, max_inclusive={'absolute': 200}))


# What the places are built of: nothing big grows on it.
BUILT = ['end_stone_bricks', 'smooth_sandstone', 'polished_andesite', 'polished_diorite', 'polished_deepslate', 'chiseled_deepslate', 'crying_obsidian', 'obsidian', 'bone_block',
         *(OWN + b for b in ('hushstone_bricks', 'gloam_planks', 'starmetal_block'))]


def stand(name, shapes, sink=2, layers=1, chance=1, room=6):
    """Templates standing on the ground, sunk in a little. They come before the places, or they
    would grow through the roofs."""
    free = every(solid(-1), T('not', predicate=blocks(BUILT, -1)), AIR, tag('air', room // 2), tag('air', room))
    placed(name, T('template', templates=[{'data': {'id': i}, 'weight': 1} for i, _ in VARIANTS[shapes]]),
           [FLOORS(layers), *([rarity(chance)] if chance > 1 else []), need(free), offset(-sink), BIOME], 2)


def ore(name, s, size, veins, rock=GROUND, lo=8, hi=200, hidden=0.0):
    t = [{'state': state(s)['id'], 'target': {'predicate_type': 'minecraft:block_match', 'block': mc(b)}} for b in rock]
    placed(name, T('ore', size=size, discard_chance_on_air_exposure=hidden, targets=t), [count(veins), SQUARE, T('height_range', height=T('uniform', min_inclusive={'absolute': lo}, max_inclusive={'absolute': hi})), BIOME], 6)


def afloat(name, shapes, chance, lo, hi):
    """Templates that hang in the void."""
    ids = [{'data': {'id': i}, 'weight': 1} for i, _ in VARIANTS[shapes]]
    placed(name, T('template', templates=ids), [rarity(chance), SQUARE, T('height_range', height=T('uniform', min_inclusive={'absolute': lo}, max_inclusive={'absolute': hi})), need(AIR), BIOME], 0)


def features():
    # What shapes the ground comes first.
    afloat('reef_islets', 'reef_islet', 6, 40, 96)
    stand('craters', 'crater', 0, 1, 5, 6)
    stand('dunes', 'dune', 0, 1, 2, 4)
    stand('isle_ponds', 'isle_pond', 2, 1, 6, 4)

    ore('ore_star', OWN + 'star_ore', 4, 3)
    ore('ore_star_rich', OWN + 'star_ore', 7, 9)
    ore('ore_star_deep', OWN + 'star_ore', 6, 6, lo=8, hi=60)
    ore('vein_sculk', 'sculk', 28, 6, [OWN + 'hushstone'])
    ore('vein_crying', 'crying_obsidian', 12, 3, [OWN + 'hushstone'])
    ore('vein_amethyst', 'amethyst_block', 24, 5)
    ore('vein_purpur', 'purpur_block', 26, 6)
    ore('vein_ice', 'blue_ice', 22, 6, ['packed_ice'])
    ore('vein_quartz', 'calcite', 26, 4)

    stand('gloam_trees', 'gloam_tree', 0, 2, 1, 8)
    stand('gloam_bushes', 'gloam_bush', 0, 2, 1, 3)
    scatter('gloam_floor', {OWN + 'dusk_bloom': 3, OWN + 'gloam_fern': 7}, [OWN + 'gloam_turf'], 2, 30)
    scatter('gloam_glow', OWN + 'lumen_shroom', [OWN + 'gloam_turf', 'end_stone'], 1, 6, 5, 2)

    stand('boulders', 'boulder', 0, 1, 3, 3)
    scatter('meadow_floor', {OWN + 'moon_sprout': 9, OWN + 'dusk_bloom': 1}, [OWN + 'moonmoss'], 2, 46)

    stand('coils', 'coil', 0, 1, 2, 8)
    placed('chorus_many', 'minecraft:chorus_plant', [T('count_on_every_layer', count=5), BIOME], 9)

    stand('star_shards', 'star_shard', 0, 1, 2, 5)
    scatter('star_buds', {'amethyst_cluster[facing=up,waterlogged=false]': 2, 'medium_amethyst_bud[facing=up,waterlogged=false]': 2}, ['blackstone', 'tuff', 'calcite', 'amethyst_block'], 1, 12)

    stand('glass_blades', 'glass_blade', 0, 1, 1, 6)
    scatter('glass_buds', {'amethyst_cluster[facing=up,waterlogged=false]': 3, 'large_amethyst_bud[facing=up,waterlogged=false]': 2, 'small_amethyst_bud[facing=up,waterlogged=false]': 3}, ['calcite', 'amethyst_block', 'end_stone', 'purple_stained_glass'], 2, 18)

    stand('dragon_bones', 'dragon_bones', 2, 1, 10, 6)
    scatter('dust_brush', {OWN + 'hush_reed': 1}, [OWN + 'dust'], 1, 10)

    stand('rime_spires', 'rime_spire', 0, 1, 1, 8)
    scatter('rime_snow', {'snow[layers=1]': 3, 'snow[layers=2]': 2, 'snow[layers=4]': 1}, ['snow_block', 'packed_ice'], 2, 50)

    stand('hush_fangs', 'hush_fang', 0, 2, 1, 8)
    scatter('hush_floor', {OWN + 'hush_reed': 8, 'sculk_sensor[power=0,sculk_sensor_phase=inactive,waterlogged=false]': 1}, [OWN + 'hushstone', 'sculk'], 2, 14)

    stand('lumen_trees', 'lumen_shroom_tree', 0, 3, 1, 7)
    scatter('lumen_floor', {OWN + 'lumen_shroom': 5, OWN + 'moon_sprout': 6}, [OWN + 'moonmoss', 'end_stone'], 3, 30)
    placed('lumen_roof', T('random_neighbor_spread', accepted_neighbors=[OWN + 'lumen_cap'], attempts=70, block=state(OWN + 'lumen_cap'), can_replace=AIR, xz_offset=tri(4), y_offset=uni(-5, 0)),
           [count(7), SQUARE, HERE, need(AIR), *placing.ROOF, need(solid(1))], 7)

    stand('cloud_trees', 'cloud_tree', 0, 1, 1, 7)
    scatter('isle_floor', {OWN + 'moon_sprout': 5, OWN + 'dusk_bloom': 1}, [OWN + 'moonmoss'], 1, 60)
    placed('isle_springs', T('spring_feature', requires_block_below=False, hole_count=1, rock_count=4, state={'id': 'minecraft:water', 'properties': {'level': '8', 'source': 'true'}},
                           valid_blocks=['minecraft:end_stone', OWN + 'moonmoss']), [count(8), SQUARE, T('height_range', height=T('uniform', min_inclusive={'absolute': 140}, max_inclusive={'absolute': 200})), BIOME], 8)


def own(*names): return [OWN + n for n in names]


GATE = 'minecraft:end_gateway_return'
CHORUS = 'minecraft:chorus_plant'
LAND = [-.45, 2]

#   t heat, g growth, s strangeness, e how far inside an island, y storey: -2 halls, 0 land, 2 isles; c: -2 the middle of the
#   End, 0 the void under everything: a place whose ground is missing finds itself there, in a land it does not belong to, and is not made.
BIOMES = [
    {'id': 'minecraft:the_end', 'at': [{'c': -2.0}]},
    {'id': 'minecraft:end_highlands', 'at': [{'t': 0.0, 'g': .12, 's': 0.0, 'e': [.1, 2], 'y': 0.0}]},
    {'id': 'minecraft:end_midlands', 'at': [{'t': .1, 'g': -.12, 's': 0.0, 'e': [-.2, .25], 'y': 0.0}]},
    {'id': 'minecraft:end_barrens', 'at': [{'c': 0.0}, {'t': -.1, 'g': -.3, 's': -.05, 'e': [-.5, -.1], 'y': 0.0}]},
    {'id': 'minecraft:small_end_islands', 'at': [{'s': [-2, .02], 'e': [-2, -.45], 'y': 0.0}]},
    {'id': f'{NS}:void_reef', 'at': [{'s': [.02, 2], 'e': [-2, -.45], 'y': 0.0}], 'fog': '#2a1836', 'particle': ('end_rod', .0006),
     'blocks': {'floor': [('purpur_block', 'patches', .3), 'end_stone']},
     'features': own('reef_islets', 'ore_star'), 'mobs': [('enderman', 4, 1, 2)]},
    {'id': f'{NS}:gloamwood', 'at': [{'t': .05, 'g': .5, 's': 0.0, 'e': LAND, 'y': 0.0}], 'fog': '#1f1233', 'sound': 'warped_forest', 'particle': ('portal', .003),
     'blocks': {'top': OWN + 'gloam_turf', 'floor': 'end_stone'},
     'features': own('gloam_trees', 'gloam_bushes', 'gloam_floor', 'gloam_glow', 'ore_star') + [GATE], 'mobs': [('enderman', 8, 1, 3), ('endermite', 2, 1, 2)]},
    {'id': f'{NS}:moonmoss_meadow', 'at': [{'t': -.3, 'g': .3, 's': 0.0, 'e': LAND, 'y': 0.0}], 'fog': '#16303a', 'particle': ('white_ash', .004),
     'blocks': {'top': [('end_stone', 'patches', .5), OWN + 'moonmoss'], 'floor': 'end_stone'},
     'features': own('boulders', 'meadow_floor', 'ore_star') + [GATE], 'mobs': [('enderman', 6, 1, 3)]},
    {'id': f'{NS}:chorus_tangle', 'at': [{'t': .4, 'g': .25, 's': 0.0, 'e': LAND, 'y': 0.0}], 'fog': '#2b1230', 'sound': 'crimson_forest', 'particle': ('crimson_spore', .006),
     'blocks': {'floor': [('purpur_block', 'mottle', .75), 'end_stone']},
     'features': own('coils', 'chorus_many', 'vein_purpur', 'ore_star') + [GATE], 'mobs': [('enderman', 12, 2, 4), ('endermite', 6, 1, 3)]},
    {'id': f'{NS}:starfall_fields', 'at': [{'t': 0.0, 'g': 0.0, 's': [-2, -.42], 'e': LAND, 'y': 0.0}], 'fog': '#10142c', 'particle': ('end_rod', .0014),
     'blocks': {'floor': [('blackstone', 'mottle', .5), ('tuff', 'patches', .2), 'end_stone']},
     'features': own('craters', 'star_shards', 'star_buds', 'ore_star_rich', 'vein_quartz') + [GATE], 'mobs': [('enderman', 10, 1, 4)]},
    {'id': f'{NS}:glass_wastes', 'at': [{'t': .45, 'g': -.12, 's': -.1, 'e': LAND, 'y': 0.0}], 'fog': '#331a3f', 'particle': ('witch', .0012),
     'blocks': {'floor': [('purple_terracotta', 'patches', .35), ('calcite', 'mottle', .45), 'end_stone'], 'body': [('amethyst_block', 'mottle', .7), 'end_stone']},
     'features': own('glass_blades', 'glass_buds', 'vein_amethyst', 'ore_star') + [GATE], 'mobs': [('enderman', 8, 1, 3)]},
    {'id': f'{NS}:dust_sea', 'at': [{'t': .25, 'g': -.5, 's': 0.0, 'e': LAND, 'y': 0.0}], 'fog': '#3b3428', 'sound': 'basalt_deltas', 'particle': ('white_ash', .05),
     'blocks': {'floor': OWN + 'dust'},
     'features': own('dunes', 'dragon_bones', 'dust_brush', 'ore_star') + [GATE], 'mobs': [('enderman', 8, 1, 3)]},
    {'id': f'{NS}:rimeglass_shelf', 'at': [{'t': -.52, 'g': -.12, 's': 0.0, 'e': LAND, 'y': 0.0}], 'fog': '#27405a', 'particle': ('snowflake', .02),
     'blocks': {'floor': [('packed_ice', 'patches', .2), 'snow_block'], 'body': [('packed_ice', 'patches', -.1), 'end_stone']},
     'features': own('rime_spires', 'rime_snow', 'vein_ice', 'ore_star') + [GATE], 'mobs': [('enderman', 6, 1, 2), ('stray', 5, 1, 3)]},
    {'id': f'{NS}:umbral_reach', 'at': [{'t': 0.0, 'g': -.05, 's': [.4, 2], 'e': LAND, 'y': 0.0}], 'fog': '#050308', 'particle': ('sculk_soul', .0005),
     'blocks': {'floor': [('sculk', 'patches', .42), OWN + 'hushstone'], 'body': OWN + 'hushstone'},
     'features': own('hush_fangs', 'hush_floor', 'vein_sculk', 'vein_crying', 'ore_star_rich'), 'mobs': [('enderman', 14, 1, 4)]},
    {'id': f'{NS}:lumen_hollows', 'at': [{'e': [.2, 2], 'y': -2.0}], 'fog': '#0c2c33', 'sound': 'warped_forest', 'particle': ('glow', .002),
     'blocks': {'top': [('end_stone', 'patches', .4), OWN + 'moonmoss'], 'floor': 'end_stone', 'ceiling': [('calcite', 'patches', .3), 'end_stone']},
     'features': own('lumen_trees', 'lumen_floor', 'lumen_roof', 'ore_star_deep'), 'mobs': [('enderman', 5, 1, 2), ('endermite', 5, 1, 3)]},
    {'id': f'{NS}:aerie', 'at': [{'y': 2.0}], 'fog': '#3a4668', 'particle': ('cherry_leaves', .001),
     'blocks': {'top': OWN + 'moonmoss', 'floor': 'end_stone'},
     'features': own('isle_ponds', 'cloud_trees', 'isle_floor', 'isle_springs', 'ore_star'), 'mobs': [('enderman', 2, 1, 1)]},
]

# How far each is held back so that all get their share (tools/lastlight/shares.py finds them).
HANDICAP = {'end_highlands': 0.253, 'end_midlands': 0.319, 'end_barrens': 0.379, 'gloamwood': 0.0, 'chorus_tangle': 0.171, 'moonmoss_meadow': 0.226, 'starfall_fields': 0.346, 'umbral_reach': 0.376, 'dust_sea': 0.247, 'glass_wastes': 0.193, 'rimeglass_shelf': 0.315}
for _b in BIOMES:
    for _p in _b['at']:
        _p['o'] = HANDICAP.get(_b['id'].split(':')[1], 0.0)
CITIES = ('gloamwood', 'moonmoss_meadow', 'chorus_tangle', 'starfall_fields', 'glass_wastes', 'dust_sea', 'rimeglass_shelf')


def build():
    features()
    ORDER.extend([GATE, CHORUS])
    FEATURES.update({GATE: 4, CHORUS: 9})
    for b in BIOMES:
        if b['id'].startswith('minecraft:'):
            continue
        steps = [[] for _ in range(11)]
        for f in sorted(set(b['features']), key=ORDER.index):
            steps[FEATURES[f]].append(f)
        spawn = lambda m: {'type': mc(m[0]), 'weight': m[1], 'count': m[2] if m[2] == m[3] else uni(m[2], m[3])}
        kind, p = b['particle']
        looks = {
            'minecraft:gameplay/natural_mob_spawns': {'modifier': 'overlay', 'argument': {'spawn_costs': {}, 'spawns_by_category': {'monster': [spawn(m) for m in b['mobs']]}}},
            'minecraft:visual/ambient_particles': {'modifier': 'append', 'argument': [{'particle': {'type': mc(kind)}, 'probability': p}]},
            'minecraft:visual/fog_color': b['fog'], 'minecraft:visual/sky_color': '#000000'}
        if 'sound' in b:
            s = 'minecraft:ambient.' + b['sound']
            looks['minecraft:audio/ambient_sounds'] = {'loop': s + '.loop', 'additions': {'sound': s + '.additions', 'tick_chance': .004}}
        put(f"{NS}/worldgen/biome/{b['id'].split(':')[1]}", {
            'attributes': looks, 'carvers': [], 'downfall': .5, 'temperature': .5, 'has_precipitation': False, 'effects': {'water_color': '#4a5fd0'}, 'features': steps})


def tags():
    """Tags add up, so these files name only what is new."""
    put('minecraft/tags/worldgen/biome/is_end', {'values': [b['id'] for b in BIOMES if b['id'].startswith(NS)]})
    put('minecraft/tags/worldgen/biome/has_structure/end_city', {'values': [f'{NS}:{b}' for b in CITIES]})
