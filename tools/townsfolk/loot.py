"""What lies in the chests: what people of that trade would keep, not treasure."""
from base import NS, mc, put

T = {
    'home': (3, 6, ['bread:5:1-3', 'apple:4:1-3', 'potato:4:1-4', 'emerald:3:1-3', 'string:2:1-3', 'book:2:1-2', 'candle:3:1-3', 'leather_boots:1:1', 'clock:1:1', 'flower_pot:2:1', 'white_wool:2:1-3', 'cookie:3:2-5', 'paper:2:1-4']),
    'smith': (3, 6, ['iron_ingot:7:1-4', 'coal:6:2-6', 'iron_nugget:5:4-12', 'iron_pickaxe:2:1', 'iron_axe:2:1', 'iron_sword:2:1', 'iron_helmet:1:1', 'iron_boots:1:1', 'shield:1:1', 'emerald:2:1-3', 'gold_ingot:2:1-2', 'copper_ingot:4:2-6', 'diamond:1:1', 'obsidian:1:2-4', 'bucket:1:1']),
    'food': (4, 7, ['bread:6:2-4', 'baked_potato:4:2-4', 'cooked_porkchop:3:1-3', 'cooked_beef:3:1-3', 'cooked_chicken:3:1-3', 'pumpkin_pie:2:1-2', 'cookie:3:3-8', 'honey_bottle:2:1-2', 'mushroom_stew:1:1', 'sweet_berries:3:2-6', 'emerald:2:1-2', 'apple:3:1-4']),
    'leather': (3, 5, ['leather:8:2-5', 'rabbit_hide:3:1-4', 'leather_tunic:0:1', 'leather_chestplate:2:1', 'leather_leggings:2:1', 'saddle:1:1', 'lead:2:1-2', 'emerald:2:1-3']),
    'mason': (3, 5, ['clay_ball:5:4-8', 'brick:5:4-10', 'stone_bricks:4:8-16', 'polished_andesite:3:4-10', 'quartz:2:2-5', 'iron_pickaxe:2:1', 'emerald:3:1-3', 'flower_pot:2:1-2']),
    'books': (3, 6, ['book:7:1-4', 'paper:6:3-8', 'ink_sac:4:1-4', 'feather:3:1-3', 'writable_book:2:1', 'enchanted_book:2:1:e', 'emerald:3:1-3', 'glowstone_dust:1:1-4']),
    'maps': (3, 6, ['map:6:1-3', 'paper:6:3-9', 'compass:3:1', 'spyglass:1:1', 'emerald:3:1-3', 'recovery_compass:0:1', 'clock:1:1', 'ink_sac:3:1-3', 'bread:3:1-3']),
    'potions': (3, 5, ['glass_bottle:6:1-4', 'redstone:4:2-6', 'glowstone_dust:4:1-4', 'nether_wart:2:1-3', 'glistering_melon_slice:2:1-2', 'golden_carrot:2:1-2', 'gold_nugget:3:3-8', 'emerald:3:1-3', 'ender_pearl:1:1', 'golden_apple:1:1', 'lapis_lazuli:3:2-5']),
    'fletcher': (3, 5, ['arrow:8:6-14', 'stick:5:3-8', 'flint:5:2-5', 'feather:5:2-6', 'string:4:1-4', 'bow:2:1', 'crossbow:1:1', 'emerald:2:1-3', 'spectral_arrow:1:2-5']),
    'wool': (3, 5, ['white_wool:7:2-6', 'string:4:2-5', 'shears:2:1', 'red_dye:3:1-4', 'blue_dye:3:1-4', 'yellow_dye:3:1-4', 'emerald:3:1-3', 'white_bed:1:1', 'painting:2:1-2']),
    'fish': (3, 6, ['cod:6:2-5', 'salmon:5:1-4', 'cooked_cod:3:1-3', 'string:4:1-4', 'fishing_rod:3:1', 'emerald:3:1-3', 'nautilus_shell:1:1', 'ink_sac:2:1-3', 'kelp:3:3-8', 'pufferfish:1:1']),
    'farm': (4, 7, ['wheat:7:3-10', 'wheat_seeds:5:3-8', 'carrot:4:2-6', 'potato:4:2-6', 'beetroot_seeds:4:2-6', 'pumpkin_seeds:2:1-4', 'melon_seeds:2:1-4', 'bone_meal:4:2-6', 'iron_hoe:2:1', 'emerald:2:1-3', 'bucket:1:1', 'hay_block:2:1-3']),
    'hall': (4, 7, ['emerald:7:2-6', 'gold_ingot:4:1-4', 'book:3:1-3', 'paper:3:2-6', 'map:2:1', 'name_tag:2:1', 'enchanted_book:2:1:e', 'diamond:1:1-2', 'golden_apple:1:1', 'bell:1:1', 'clock:2:1', 'iron_ingot:3:2-5', 'painting:2:1', 'goat_horn:1:1']),
    'guard': (3, 6, ['arrow:6:4-12', 'iron_sword:2:1', 'shield:2:1', 'chainmail_chestplate:1:1', 'chainmail_helmet:1:1', 'iron_ingot:4:1-3', 'bread:5:1-3', 'emerald:2:1-3', 'torch:4:3-8', 'crossbow:1:1', 'cooked_beef:3:1-2']),
    'market': (4, 7, ['emerald:7:2-6', 'cocoa_beans:3:2-6', 'red_wool:3:2-6', 'orange_dye:3:1-4', 'cyan_dye:3:1-4', 'melon_slice:4:3-8', 'saddle:1:1', 'gold_nugget:4:3-9', 'spyglass:1:1', 'honey_bottle:2:1-2', 'lead:2:1-2', 'glass_bottle:3:2-4', 'cake:1:1']),
    'mine': (4, 7, ['raw_iron:6:2-6', 'raw_gold:5:2-6', 'raw_copper:5:3-9', 'coal:6:3-9', 'iron_pickaxe:3:1', 'torch:6:4-12', 'rail:4:4-12', 'gold_nugget:4:4-10', 'tnt:2:1-3', 'emerald:2:1-3', 'lapis_lazuli:2:2-6', 'redstone:2:2-6', 'diamond:1:1-2', 'bread:3:1-3']),
    'outpost': (4, 8, ['crossbow:3:1', 'arrow:6:4-12', 'emerald:5:2-5', 'iron_ingot:4:1-4', 'dark_oak_log:3:3-8', 'string:3:1-5', 'tripwire_hook:2:1-3', 'experience_bottle:3:1-3', 'wheat:3:3-6', 'potato:3:2-5', 'carrot:3:2-5', 'goat_horn:2:1', 'ominous_bottle:1:1', 'enchanted_book:2:1:e', 'saddle:1:1', 'white_banner:0:1', 'golden_apple:1:1']),
}


def draw():
    for name, (lo, hi, items) in T.items():
        e = []
        for i in items:
            n, w, c, *more = i.split(':')
            if w == '0':
                continue
            a, _, z = c.partition('-')
            d = {'type': 'minecraft:item', 'name': mc(n), 'weight': int(w)}
            f = []
            if z:
                f.append({'function': 'minecraft:set_count', 'count': {'type': 'minecraft:uniform', 'min': int(a), 'max': int(z)}})
            if more:
                f.append({'function': 'minecraft:enchant_randomly', 'options': '#minecraft:on_random_loot'})
            if n == 'goat_horn':
                f.append({'function': 'minecraft:set_instrument', 'options': '#minecraft:regular_goat_horns'})
            if f:
                d['functions'] = f
            e.append(d)
        put(f'{NS}/loot_table/chests/{name}', {'type': 'minecraft:chest', 'pools': [{'rolls': {'type': 'minecraft:uniform', 'min': lo, 'max': hi}, 'entries': e}]})
