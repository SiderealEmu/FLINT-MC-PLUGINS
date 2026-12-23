"""What the chests, pots and suspicious blocks hold. The plugin's own things are added by the
plugin itself (`src/gear.rs`)."""
from common import mc, put

NS = 'landmarks'


def n(a, b):
    return a if a == b else {'type': 'minecraft:uniform', 'min': a, 'max': b}


def item(i, w=1, a=1, b=1, ench=None, worn=False):
    m = []
    if b > 1:
        m.append({'type': 'minecraft:set_count', 'count': n(a, b)})
    if worn:
        m.append({'type': 'minecraft:set_damage', 'damage': {'type': 'minecraft:uniform', 'min': .35, 'max': .95}})
    if ench:
        m.append({'type': 'minecraft:enchant_with_levels', 'levels': n(*ench), 'options': '#minecraft:on_random_loot'})
    e = {'type': 'minecraft:item', 'name': mc(i), 'weight': w}
    if m:
        e['modifier'] = m[0] if len(m) == 1 else m
    return e


def book(w, *levels):
    return {'type': 'minecraft:item', 'name': 'minecraft:book', 'weight': w, 'modifier': {'type': 'minecraft:enchant_with_levels', 'levels': n(*levels), 'options': '#minecraft:on_random_loot'}}


def table(name, *pools, kind='chest'):
    put(f'{NS}/loot_table/{name}', {'type': 'minecraft:' + kind, 'pools': [{'rolls': n(*r), 'entries': e} for r, e in pools]})


def kit(metal, ench=None, worn=True, what=('sword', 'axe', 'pickaxe', 'helmet', 'chestplate', 'leggings', 'boots')):
    return [item(f'{metal}_{k}', 1, ench=ench, worn=worn) for k in what]


FOOD = [item('bread', 10, 2, 6), item('apple', 8, 1, 5), item('baked_potato', 7, 2, 6), item('cooked_beef', 6, 1, 4), item('cooked_mutton', 5, 1, 4), item('carrot', 6, 2, 6), item('sweet_berries', 5, 2, 8), item('honey_bottle', 2), item('pumpkin_pie', 3, 1, 2)]
ROAD = [item('torch', 10, 4, 12), item('stick', 6, 2, 6), item('leather', 5, 1, 4), item('string', 6, 1, 5), item('coal', 8, 2, 8), item('iron_nugget', 7, 3, 12), item('arrow', 7, 4, 14), item('paper', 5, 1, 5), item('map', 2), item('compass', 2), item('lead', 2), item('oak_planks', 5, 4, 16)]
COIN = [item('iron_ingot', 10, 1, 5), item('gold_ingot', 7, 1, 4), item('copper_ingot', 8, 3, 10), item('emerald', 6, 1, 4), item('lapis_lazuli', 5, 3, 9), item('redstone', 5, 3, 9), item('gold_nugget', 6, 4, 16)]
FINE = [item('diamond', 8, 1, 2), item('emerald', 7, 3, 8), item('golden_apple', 5), item('ender_pearl', 5, 1, 3), item('saddle', 4), item('experience_bottle', 5, 2, 6), item('name_tag', 3), book(5, 12, 24), item('iron_horse_armor', 3), item('golden_horse_armor', 2), item('diamond_horse_armor', 1)]
RICH = [item('diamond', 9, 2, 5), item('gold_block', 5, 1, 2), item('emerald_block', 3, 1, 2), item('golden_apple', 5, 1, 2), item('enchanted_golden_apple', 1), item('totem_of_undying', 1), item('netherite_scrap', 3, 1, 2), book(6, 25, 36), item('trident', 1, worn=True), item('ancient_debris', 2)]
ARMS = kit('iron') + kit('chainmail', what=('helmet', 'chestplate', 'leggings', 'boots')) + [item('bow', 2, worn=True), item('crossbow', 2, worn=True), item('shield', 2, worn=True), item('iron_spear', 1, worn=True)]
FINE_ARMS = kit('iron', (14, 26), False) + kit('diamond', None, True) + [item('bow', 2, ench=(14, 28)), item('crossbow', 2, ench=(14, 28))]
RICH_ARMS = kit('diamond', (18, 32), False) + [item('bow', 2, ench=(24, 34)), item('crossbow', 2, ench=(24, 34)), item('mace', 1)]


def chests():
    t = lambda name, *pools: table('chests/' + name, *pools)
    # by the wayside
    t('camp', ((2, 4), FOOD), ((2, 4), ROAD), ((0, 1), COIN))
    t('bandits', ((2, 4), COIN), ((1, 2), ROAD), ((1, 1), ARMS), ((0, 1), FINE))
    t('hunters', ((2, 4), [item('leather', 8, 2, 6), item('rabbit_hide', 6, 1, 4), item('feather', 7, 2, 8), item('arrow', 10, 6, 20), item('cooked_porkchop', 6, 1, 4), item('bone', 6, 2, 6), item('fox_spawn_egg' if False else 'spyglass', 1)]), ((0, 1), [item('bow', 2, worn=True), item('crossbow', 2, worn=True), item('leather_boots', 2), item('leather_helmet', 2)]))
    t('miners', ((3, 6), [item('coal', 10, 4, 14), item('raw_iron', 9, 2, 8), item('raw_copper', 9, 4, 14), item('raw_gold', 5, 1, 5), item('torch', 9, 6, 16), item('rail', 5, 4, 12), item('tnt', 2, 1, 2), item('bread', 6, 1, 4), item('lapis_lazuli', 4, 2, 8), item('diamond', 1)]), ((0, 1), [item('iron_pickaxe', 3, worn=True), item('iron_shovel', 2, worn=True), item('stone_pickaxe', 3, worn=True)]))
    t('caravan', ((2, 4), [item('glass_bottle', 5, 1, 3), item('dried_kelp', 4, 2, 8), item('orange_carpet', 4, 2, 6), item('white_wool', 4, 2, 6), item('sugar', 5, 2, 8), item('cocoa_beans', 4, 2, 6), item('bread', 7, 2, 5), item('lead', 3), item('gold_nugget', 7, 4, 14)]), ((0, 2), COIN))
    t('pots', ((1, 1), [item('emerald', 6, 1, 2), item('gold_nugget', 8, 2, 8), item('iron_nugget', 8, 2, 8), item('arrow', 6, 2, 8), item('string', 6, 1, 4), item('lapis_lazuli', 4, 1, 4), item('experience_bottle', 2), item('diamond', 1), item('bread', 4, 1, 2)]))
    t('shrine', ((2, 4), [item('candle', 8, 1, 4), item('honeycomb', 5, 1, 4), item('gold_nugget', 7, 4, 12), item('emerald', 5, 1, 3), item('golden_carrot', 4, 1, 3), item('glow_berries', 6, 2, 6), item('experience_bottle', 4, 1, 3)]))
    t('witch', ((3, 5), [item('glass_bottle', 8, 1, 4), item('nether_wart', 6, 2, 6), item('redstone', 7, 2, 8), item('glowstone_dust', 7, 2, 6), item('spider_eye', 6, 1, 4), item('fermented_spider_eye', 3, 1, 2), item('gunpowder', 6, 2, 6), item('sugar', 6, 2, 6), item('blaze_powder', 2, 1, 2), item('phantom_membrane', 2)]), ((0, 1), FINE))
    # where something moves
    t('clockwork', ((3, 5), [item('copper_ingot', 10, 3, 10), item('iron_nugget', 9, 4, 14), item('redstone', 9, 3, 10), item('gold_nugget', 7, 4, 14), item('clock', 5), item('compass', 2), item('quartz', 5, 2, 6), item('iron_ingot', 7, 1, 5), item('andesite', 6, 4, 12), item('lightning_rod', 2)]), ((0, 2), COIN), ((0, 1), FINE))
    t('fair', ((2, 4), [item('firework_rocket', 8, 2, 8), item('sugar', 6, 2, 6), item('cookie', 8, 2, 8), item('apple', 6, 1, 4), item('red_dye', 4, 1, 4), item('yellow_dye', 4, 1, 4), item('honey_bottle', 4), item('cake', 2), item('music_disc_cat', 1), item('emerald', 5, 1, 3), item('lead', 3)]), ((0, 1), FINE))
    t('cabin', ((2, 4), FOOD), ((1, 3), ROAD), ((0, 1), COIN), ((0, 1), ARMS))
    t('ruin', ((1, 3), ROAD), ((1, 2), COIN), ((0, 1), FOOD))
    t('tower', ((1, 3), ROAD), ((1, 3), COIN), ((0, 1), ARMS), ((0, 1), FINE))
    t('graves', ((2, 4), [item('bone', 10, 2, 8), item('rotten_flesh', 8, 2, 6), item('gold_nugget', 7, 3, 10), item('emerald', 3, 1, 2), item('poppy', 3, 1, 3), item('iron_sword', 1, worn=True), item('golden_apple', 1)]))
    t('farm', ((2, 5), [item('wheat', 10, 4, 14), item('wheat_seeds', 8, 4, 12), item('pumpkin_seeds', 5, 2, 6), item('melon_seeds', 5, 2, 6), item('beetroot_seeds', 5, 2, 6), item('bone_meal', 7, 3, 10), item('carrot', 7, 3, 9), item('potato', 7, 3, 9), item('iron_hoe', 2, worn=True), item('torchflower_seeds', 1)]))
    t('fisher', ((2, 4), [item('cod', 9, 2, 6), item('salmon', 7, 1, 5), item('string', 6, 2, 6), item('lily_pad', 4, 1, 3), item('ink_sac', 5, 1, 4), item('nautilus_shell', 2), item('tropical_fish', 3)]), ((0, 1), [item('fishing_rod', 3, worn=True), item('fishing_rod', 2, ench=(8, 20)), item('oak_boat', 2)]))
    # houses, towers, forts
    t('castle', ((2, 4), COIN), ((1, 3), FOOD), ((1, 1), ARMS), ((0, 1), FINE))
    t('castle_treasure', ((2, 4), FINE), ((1, 2), FINE_ARMS), ((1, 1), RICH))
    t('arms', ((2, 4), ARMS), ((1, 2), [item('arrow', 8, 8, 24), item('iron_ingot', 6, 2, 6), item('leather', 4, 2, 5)]), ((0, 1), FINE_ARMS))
    t('crypt', ((2, 4), [item('bone', 9, 2, 8), item('candle', 5, 1, 4), item('gold_ingot', 7, 1, 5), item('emerald', 5, 1, 4), item('iron_ingot', 6, 1, 5), item('skeleton_skull', 1)]), ((0, 2), FINE))
    t('crypt_treasure', ((2, 3), FINE), ((1, 1), RICH), ((1, 1), FINE_ARMS))
    t('ship', ((2, 4), ROAD), ((1, 3), COIN), ((0, 1), FINE))
    t('lighthouse', ((2, 4), [item('glow_ink_sac', 5, 1, 4), item('lantern', 5, 1, 3), item('spyglass', 2), item('prismarine_crystals', 5, 2, 6), item('cooked_cod', 7, 1, 5), item('nautilus_shell', 3, 1, 2), item('compass', 3), item('coal', 7, 3, 10)]), ((0, 1), FINE))
    t('mage', ((2, 4), [item('book', 8, 1, 4), item('paper', 7, 2, 8), item('lapis_lazuli', 7, 4, 12), item('amethyst_shard', 7, 2, 8), item('ender_pearl', 4, 1, 2), item('glowstone_dust', 6, 2, 8), item('experience_bottle', 5, 1, 4), book(5, 10, 24)]))
    t('mage_treasure', ((2, 3), [book(8, 22, 36), item('experience_bottle', 6, 4, 10), item('ender_eye', 4, 1, 3), item('diamond', 6, 1, 4), item('golden_apple', 4), item('chorus_fruit', 3, 2, 6)]), ((1, 1), RICH))
    t('bandit_hoard', ((3, 5), COIN), ((1, 3), FINE), ((1, 1), FINE_ARMS))
    t('inn', ((3, 6), FOOD), ((0, 2), [item('emerald', 5, 1, 4), item('honey_bottle', 4, 1, 3), item('cake', 2), item('mushroom_stew', 3)]))
    t('abbey', ((2, 4), [item('candle', 7, 1, 5), item('book', 6, 1, 3), item('paper', 6, 2, 6), item('gold_ingot', 6, 1, 4), item('emerald', 5, 1, 4), item('golden_carrot', 4, 1, 4)]), ((0, 1), FINE))
    t('pagoda', ((2, 4), [item('bamboo', 7, 3, 12), item('cherry_sapling', 4, 1, 3), item('pink_petals', 5, 2, 8), item('emerald', 6, 1, 5), item('gold_ingot', 6, 1, 5), item('paper', 6, 2, 8), item('sugar', 5, 2, 6), item('string', 5, 2, 6)]), ((0, 1), FINE))
    t('pagoda_treasure', ((2, 4), FINE), ((1, 1), RICH), ((1, 1), FINE_ARMS))
    t('airship', ((2, 4), [item('copper_ingot', 8, 4, 12), item('redstone', 7, 3, 10), item('coal', 8, 4, 12), item('white_wool', 6, 2, 8), item('iron_ingot', 7, 2, 6), item('firework_rocket', 5, 2, 8), item('spyglass', 2), item('phantom_membrane', 3, 1, 3), item('piston', 3, 1, 3)]), ((0, 1), FINE))
    t('arena', ((2, 3), ARMS), ((1, 3), COIN), ((1, 2), FINE))
    t('dragon', ((2, 4), [item('bone_block', 7, 2, 6), item('gold_ingot', 7, 2, 7), item('emerald', 5, 2, 6), item('dragon_breath', 3, 1, 2), item('raw_gold', 6, 2, 8)]), ((1, 2), FINE), ((0, 1), RICH))
    t('maze', ((2, 3), FINE), ((1, 2), COIN), ((0, 1), RICH))
    # the great ones: an ordinary chest and the best one of each
    for name, own in (
        ('colossus', [item('iron_block', 3, 1, 2), item('redstone', 7, 4, 14), item('tuff_bricks', 4, 6, 16), item('raw_iron', 6, 3, 10)]),
        ('monolith', [item('obsidian', 7, 3, 9), item('crying_obsidian', 5, 1, 5), item('ender_pearl', 6, 1, 4), item('amethyst_shard', 6, 2, 9), item('echo_shard', 1)]),
        ('temple', [item('gold_ingot', 9, 2, 8), item('gold_block', 2), item('golden_carrot', 5, 2, 6), item('blaze_powder', 4, 1, 4), item('glowstone_dust', 6, 3, 9)]),
        ('frost', [item('blue_ice', 6, 2, 8), item('snowball', 6, 6, 16), item('powder_snow_bucket', 2), item('diamond', 4, 1, 2), item('quartz', 7, 4, 12)]),
        ('elder', [item('glow_berries', 7, 3, 9), item('moss_block', 6, 3, 9), item('oak_sapling', 5, 1, 4), item('honeycomb', 5, 2, 6), item('golden_apple', 3), item('pitcher_pod', 1), item('torchflower_seeds', 2, 1, 2)]),
        ('sky', [item('feather', 7, 4, 12), item('phantom_membrane', 6, 1, 4), item('firework_rocket', 6, 3, 10), item('quartz', 6, 4, 12), item('wind_charge', 5, 2, 8), item('copper_ingot', 5, 4, 12)]),
        ('deep', [item('raw_gold', 7, 3, 10), item('gold_ingot', 7, 2, 7), item('iron_ingot', 7, 3, 9), item('diamond', 4, 1, 3), item('gilded_blackstone', 4, 1, 4), item('anvil', 1)]),
        ('sea', [item('prismarine_shard', 7, 3, 10), item('prismarine_crystals', 7, 3, 10), item('nautilus_shell', 4, 1, 3), item('gold_ingot', 6, 2, 6), item('sponge', 3, 1, 2), item('heart_of_the_sea', 1)]),
    ):
        t(name, ((2, 4), own), ((1, 3), COIN), ((0, 2), FINE), ((0, 1), FINE_ARMS))
        t(name + '_treasure', ((2, 3), RICH), ((1, 1), RICH_ARMS), ((2, 4), own), ((1, 2), FINE))
    # sky, sea and what is below
    t('islet', ((2, 4), [item('feather', 7, 2, 8), item('apple', 6, 1, 5), item('cherry_sapling', 3, 1, 2), item('wind_charge', 4, 1, 4), item('firework_rocket', 4, 1, 5), item('string', 5, 2, 6)]), ((1, 2), COIN), ((0, 1), FINE))
    t('cloud', ((2, 3), FINE), ((1, 3), [item('feather', 6, 3, 9), item('wind_charge', 6, 3, 9), item('quartz', 6, 4, 12), item('breeze_rod', 2, 1, 3)]), ((0, 1), RICH))
    t('corsair_treasure', ((3, 5), COIN), ((2, 3), FINE), ((1, 1), RICH), ((1, 1), FINE_ARMS))
    t('observatory', ((2, 4), [item('amethyst_shard', 7, 3, 10), item('spyglass', 4), item('ender_eye', 3, 1, 2), item('ender_pearl', 5, 1, 3), item('glow_ink_sac', 5, 1, 4), book(6, 18, 32)]), ((1, 1), RICH))
    t('galleon', ((3, 5), COIN), ((1, 3), [item('gunpowder', 7, 3, 10), item('tnt', 3, 1, 3), item('dried_kelp', 5, 3, 9), item('string', 5, 2, 6), item('nautilus_shell', 3, 1, 2)]), ((0, 1), ARMS))
    t('galleon_treasure', ((2, 4), FINE), ((1, 2), RICH), ((2, 4), COIN), ((1, 1), FINE_ARMS))
    t('diver', ((2, 4), [item('copper_ingot', 8, 3, 9), item('turtle_scute', 3, 1, 2), item('nautilus_shell', 4, 1, 2), item('ink_sac', 6, 1, 5), item('prismarine_crystals', 6, 2, 6), item('writable_book', 3), item('sea_pickle', 5, 1, 5)]), ((0, 1), FINE))
    t('mushroom', ((2, 5), [item('red_mushroom', 8, 2, 8), item('brown_mushroom', 8, 2, 8), item('mushroom_stew', 4), item('mycelium', 4, 1, 4), item('bone_meal', 6, 2, 8), item('glow_berries', 6, 2, 8)]), ((0, 2), COIN))
    t('library', ((3, 5), [item('book', 9, 1, 5), item('paper', 8, 3, 9), book(8, 12, 30), item('lapis_lazuli', 6, 4, 12), item('experience_bottle', 5, 2, 6), item('ink_sac', 4, 1, 4), item('writable_book', 3)]), ((0, 1), FINE))
    t('crystal', ((2, 4), [item('amethyst_shard', 10, 4, 14), item('diamond', 5, 1, 3), item('emerald', 6, 2, 7), item('quartz', 6, 4, 12), item('lapis_lazuli', 6, 4, 12), item('echo_shard', 1)]), ((0, 1), RICH))
    t('nest', ((2, 4), [item('string', 10, 4, 14), item('spider_eye', 7, 2, 6), item('cobweb', 5, 1, 4), item('bone', 6, 2, 6)]), ((1, 2), COIN), ((1, 2), FINE), ((0, 1), ARMS))
    t('smugglers', ((3, 5), COIN), ((1, 3), FINE), ((1, 2), [item('gunpowder', 6, 3, 9), item('tnt', 3, 1, 3), item('ender_pearl', 4, 1, 3), item('suspicious_stew', 2), item('blaze_powder', 3, 1, 4)]))
    t('station', ((2, 4), [item('rail', 8, 6, 20), item('powered_rail', 6, 2, 8), item('minecart', 3), item('redstone', 6, 3, 9), item('coal', 7, 3, 10), item('clock', 3), item('paper', 5, 1, 6), item('bread', 5, 1, 4)]), ((0, 2), COIN), ((0, 1), FINE))
    t('echo', ((2, 3), [item('echo_shard', 5, 1, 3), item('sculk', 6, 3, 9), item('sculk_catalyst', 2, 1, 2), item('experience_bottle', 6, 3, 9), item('disc_fragment_5', 2, 1, 2), item('diamond', 4, 1, 4)]), ((1, 1), RICH), ((0, 1), FINE_ARMS))
    t('forge_treasure', ((2, 4), [item('iron_block', 6, 1, 3), item('gold_ingot', 6, 3, 9), item('raw_iron_block', 4, 1, 2), item('netherite_scrap', 3, 1, 2), item('diamond', 5, 1, 4), item('anvil', 2)]), ((1, 1), RICH_ARMS), ((1, 2), FINE))
    t('titan', ((2, 3), RICH), ((2, 4), [item('bone_block', 7, 2, 8), item('gold_ingot', 7, 3, 9), item('soul_lantern', 4, 1, 3), item('emerald', 5, 2, 7)]), ((1, 1), FINE_ARMS))
    # under the brush
    a = lambda name, *e: table('archaeology/' + name, ((1, 1), list(e)), kind='archaeology')
    a('field', item('emerald', 4), item('wheat', 4), item('stick', 3), item('iron_axe', 1), item('gold_nugget', 4), item('arms_up_pottery_sherd', 1), item('brewer_pottery_sherd', 1))
    a('graves', item('bone', 6), item('gold_nugget', 4), item('emerald', 3), item('iron_sword', 1), item('mourner_pottery_sherd', 1), item('skull_pottery_sherd', 1), item('diamond', 1))
    a('star', item('raw_iron', 5), item('amethyst_shard', 4), item('diamond', 2), item('netherite_scrap', 1), item('raw_gold', 3), item('echo_shard', 1))
    a('bones', item('bone', 5), item('gold_ingot', 4), item('emerald', 4), item('diamond', 2), item('snort_pottery_sherd', 1), item('sniffer_egg', 1), item('dragon_breath', 1))
