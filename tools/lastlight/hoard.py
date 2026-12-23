"""What the chests hold, and the advancements. The plugin's own things are added to the chests
by the plugin itself (`src/gear.rs`): older Flints of plugin API 0.67 do not know a plugin's
blocks yet when they read these tables, and one unknown name costs a server all its data packs."""
import base
import loot
from base import NS, mc, put
from kit import PLACES
from loot import ARMS, FINE_ARMS, RICH, RICH_ARMS, book, item, table

loot.NS = NS

ROAD = [item('chorus_fruit', 9, 2, 6), item('popped_chorus_fruit', 6, 2, 8), item('ender_pearl', 6, 1, 3), item('end_rod', 6, 1, 4), item('shulker_shell', 1), item('bread', 6, 2, 5), item('golden_carrot', 5, 2, 6), item('arrow', 6, 6, 18), item('soul_lantern', 4, 1, 2), item('string', 5, 2, 6), item('firework_rocket', 5, 2, 6)]
COIN = [item('iron_ingot', 9, 3, 8), item('gold_ingot', 8, 2, 7), item('emerald', 6, 2, 6), item('diamond', 4, 1, 2), item('amethyst_shard', 7, 3, 9), item('obsidian', 5, 2, 6), item('lapis_lazuli', 5, 4, 12)]
FINE = [item('diamond', 9, 2, 5), item('emerald', 6, 4, 10), item('golden_apple', 5, 1, 2), item('ender_eye', 4, 1, 3), item('experience_bottle', 6, 3, 8), item('shulker_shell', 5, 1, 2), item('dragon_breath', 4, 1, 3), book(6, 18, 30), item('spire_armor_trim_smithing_template', 1)]
GREEN = [item('chorus_flower', 7, 1, 3), item('bone_meal', 8, 3, 10), item('glow_berries', 6, 2, 8), item('torchflower_seeds', 2, 1, 2), item('pitcher_pod', 2, 1, 2)]
WORDS = [item('book', 9, 1, 4), item('paper', 9, 3, 10), item('writable_book', 4), item('ink_sac', 6, 1, 4), item('feather', 6, 2, 6), item('experience_bottle', 6, 2, 6), item('lapis_lazuli', 6, 4, 12), book(7, 12, 26)]


def chests():
    t = lambda name, *pools: table('chests/' + name, *pools)
    t('rest', ((3, 5), ROAD), ((1, 2), COIN))
    t('shrine', ((1, 3), COIN), ((1, 2), [item('end_rod', 6, 1, 4), item('amethyst_shard', 7, 2, 8), item('glowstone_dust', 6, 3, 9), item('candle', 5, 1, 4)]))
    t('waylight', ((2, 4), ROAD), ((1, 3), COIN))
    t('waylight_top', ((2, 3), FINE), ((1, 2), COIN))
    t('silent', ((1, 3), WORDS), ((1, 2), COIN), ((0, 1), FINE))
    t('ship', ((2, 4), ROAD), ((1, 3), COIN), ((0, 1), ARMS))
    t('ship_treasure', ((2, 4), FINE), ((1, 1), FINE_ARMS), ((0, 1), RICH))
    t('graveyard', ((2, 4), [item('bone', 10, 3, 9), item('bone_block', 5, 1, 4), item('dragon_breath', 5, 1, 2), item('ender_pearl', 6, 1, 3), item('diamond', 4, 1, 2), item('gold_ingot', 6, 1, 5)]))
    t('graveyard_treasure', ((2, 3), FINE), ((1, 1), RICH), ((1, 1), FINE_ARMS))
    t('observatory', ((2, 4), WORDS), ((1, 2), [item('spyglass', 3), item('copper_ingot', 7, 4, 12), item('glass', 6, 3, 9), item('amethyst_shard', 7, 3, 9), item('redstone', 5, 4, 10)]))
    t('observatory_treasure', ((2, 3), FINE), ((1, 1), RICH))
    t('garden', ((3, 6), GREEN), ((1, 2), COIN))
    t('rime', ((2, 4), COIN), ((1, 2), [item('packed_ice', 7, 3, 9), item('blue_ice', 4, 1, 4), item('snowball', 6, 4, 12), item('cooked_salmon', 6, 2, 5)]))
    t('rime_treasure', ((2, 4), FINE), ((1, 2), FINE_ARMS), ((1, 1), RICH))
    t('lodge', ((2, 4), GREEN), ((1, 3), ROAD), ((0, 1), COIN))
    t('archive', ((2, 4), WORDS), ((1, 2), COIN), ((0, 1), FINE))
    t('archive_treasure', ((2, 3), FINE), ((1, 1), RICH), ((1, 2), [book(1, 28, 39)]))
    t('court_treasure', ((2, 4), FINE), ((1, 1), RICH), ((1, 1), RICH_ARMS))
    t('crown', ((3, 5), COIN), ((1, 2), FINE))
    t('crown_treasure', ((2, 4), FINE), ((1, 2), RICH), ((1, 1), RICH_ARMS))
    t('cloister', ((2, 3), FINE), ((1, 3), GREEN))
    t('vault', ((2, 4), COIN), ((1, 2), FINE), ((0, 1), FINE_ARMS))
    t('vault_treasure', ((2, 3), FINE), ((1, 1), RICH), ((1, 1), RICH_ARMS))


BOSSES = {'vesper': ('Dawn', 'Let the last light out again'), 'nameless': ('Say My Name', 'Win where every name was lost'), 'shardqueen': ('Handle with Care', 'Break the queen of the Shattered Court')}


# The plugin itself says what was found, so `found/` shows no toast.
def advancement(id, title, about, icon, parent=None, criteria=None, frame='task'):
    d = {'icon': {'id': mc(icon)}, 'title': title, 'description': about, 'frame': frame, 'announce_to_chat': False, 'show_toast': parent is not None and not id.startswith('found/')}
    if parent is None:
        d['background'] = 'minecraft:gui/advancements/backgrounds/end'
    a = {'display': d, 'criteria': criteria}
    if parent:
        a['parent'] = f'{NS}:{parent}'
    put(f'{NS}/advancement/{id}', a)


def at(**what):
    return {'trigger': 'minecraft:location', 'conditions': {'player': {'type': 'minecraft:entity_properties', 'entity': 'this', 'predicate': {'minecraft:location': what}}}}


def advancements(biomes):
    advancement('root', 'Lastlight', 'Something still shines beyond the dragon', 'end_rod', criteria={'there': at(dimension='minecraft:the_end')})
    ours = [b['id'] for b in biomes if b['id'].startswith(NS)]
    advancement('shore', 'Another Shore', 'Set foot on one of the new lands of the End', 'chorus_flower', 'root', {'there': at(biomes=ours)})
    for p in PLACES:
        advancement('found/' + p['id'], p['name'], p['about'], p['icon'], 'shore', {'found': at(structures=f"{NS}:{p['id']}")}, 'goal' if p['boss'] else 'task')
        if p['boss']:
            title, about = BOSSES[p['boss']]
            advancement('beaten/' + p['boss'], title, about, 'lodestone', 'found/' + p['id'], {'beaten': {'trigger': 'minecraft:impossible'}}, 'challenge')
