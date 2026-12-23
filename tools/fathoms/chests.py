"""What the chests, jars and suspicious blocks of the sea hold. The plugin's own things are added
by the plugin itself (`src/gear.rs`)."""
import loot
from base import NS
from loot import ARMS, COIN, FINE, FINE_ARMS, FOOD, RICH, RICH_ARMS, ROAD, book, item, table

loot.NS = NS
SEA = [item('prismarine_shard', 8, 2, 8), item('prismarine_crystals', 7, 2, 7), item('nautilus_shell', 4, 1, 2), item('ink_sac', 6, 1, 5), item('glow_ink_sac', 4, 1, 4), item('dried_kelp', 6, 3, 9), item('cooked_cod', 6, 1, 5), item('turtle_scute', 2), item('sponge', 1)]
WORKS = [item('copper_ingot', 9, 4, 14), item('iron_ingot', 8, 2, 8), item('redstone', 7, 4, 12), item('coal', 7, 4, 12), item('gunpowder', 5, 2, 7), item('glass_pane', 4, 2, 8), item('spyglass', 2), item('clock', 2), item('compass', 3), item('bucket', 2), item('piston', 2, 1, 3)]


def draw():
    t = lambda name, *pools: table('chests/' + name, *pools)
    t('flotsam', ((2, 4), SEA), ((1, 3), ROAD), ((0, 1), COIN))
    t('amphora', ((1, 1), [item('emerald', 6, 1, 3), item('gold_nugget', 8, 2, 9), item('prismarine_shard', 7, 1, 4), item('honey_bottle', 3), item('wheat', 6, 1, 6), item('lapis_lazuli', 4, 1, 5), item('experience_bottle', 3), item('diamond', 1)]))
    t('shrine', ((2, 4), SEA), ((1, 3), COIN), ((0, 1), FINE))
    t('bathysphere', ((2, 4), WORKS), ((1, 2), SEA), ((1, 1), [item('writable_book', 3), item('map', 3), item('name_tag', 2), book(3, 10, 22)]))
    t('drowned_village', ((1, 3), FOOD), ((1, 3), SEA), ((1, 2), COIN), ((0, 1), ARMS))
    t('whale', ((2, 4), [item('bone_block', 8, 1, 4), item('bone', 7, 3, 9), item('ink_sac', 5, 2, 6), item('leather', 4, 1, 4), item('nautilus_shell', 4, 1, 3), item('cooked_salmon', 5, 1, 4)]), ((0, 2), FINE))
    t('wreck', ((3, 5), WORKS), ((1, 2), COIN), ((0, 1), FINE), ((0, 1), ARMS))
    t('station', ((3, 5), WORKS), ((1, 2), FOOD), ((0, 2), FINE), ((0, 1), FINE_ARMS))
    t('station_treasure', ((2, 3), RICH), ((2, 4), WORKS), ((1, 1), RICH_ARMS), ((1, 2), FINE))
    t('maw', ((2, 4), COIN), ((1, 3), SEA), ((1, 2), FINE), ((0, 1), FINE_ARMS))
    t('city', ((2, 4), SEA), ((1, 3), COIN), ((1, 2), FINE), ((0, 1), FINE_ARMS))
    t('city_treasure', ((2, 3), RICH), ((1, 1), RICH_ARMS), ((2, 4), SEA), ((1, 3), FINE), ((0, 1), [item('heart_of_the_sea', 1)]))
    table('archaeology/sea', ((1, 1), [item('emerald', 4), item('gold_nugget', 4), item('nautilus_shell', 3), item('angler_pottery_sherd', 1), item('shelter_pottery_sherd', 1), item('snort_pottery_sherd', 1), item('diamond', 1)]), kind='archaeology')
