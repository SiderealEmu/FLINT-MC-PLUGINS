"""Emberdeep's advancements. The names of places are those of src/places.rs (a test compares them)."""
from common import NS, mc, put

LANDS = {
    'quartz_steppe': ('Quartz Steppe', 'Pale halls full of crystal', 'quartz'),
    'ashfall': ('Ashfall', 'Grey dunes under an endless fall of ash', 'light_gray_concrete_powder'),
    'sulfur_fens': ('Sulfur Fens', 'Yellow mud, bubbling pools and slime', 'slime_ball'),
    'red_dunes': ('Red Dunes', 'A buried desert, with bones as tall as houses', 'red_sand'),
    'charwood': ('Charwood', 'A forest that never stopped burning', 'charcoal'),
    'mushroom_vault': ('Mushroom Vault', 'Quiet caves of giant mushrooms', 'red_mushroom'),
    'hanging_gardens': ('Hanging Gardens', 'Moss and trees that grow down from the roof', 'spore_blossom'),
    'magma_rifts': ('Magma Rifts', 'Deep cracks where the lava sea breathes', 'magma_block'),
    'soulfrost': ('Soulfrost', 'The one cold place down here', 'blue_ice'),
    'gilded_hollows': ('Gilded Hollows', 'Gold in every wall, and piglins to guard it', 'gilded_blackstone'),
    'weeping_spires': ('Weeping Spires', 'Towers of crying obsidian, watched by endermen', 'crying_obsidian'),
}
BUILDINGS = {
    'cinder_citadel': ('Cinder Citadel', 'A fortress of black stone with a throne in it', 'polished_blackstone_bricks'),
    'pale_reliquary': ('Pale Reliquary', 'White halls where something is still being kept', 'calcite'),
    'ember_foundry': ('Ember Foundry', 'Nobody told the furnaces to stop', 'blast_furnace'),
    'glass_observatory': ('Glass Observatory', 'It looks at a sky that is not there', 'tinted_glass'),
    'bone_barrow': ('Bone Barrow', 'A grave worth a brush', 'bone_block'),
    'wayfarers_tower': ("Wayfarer's Tower", 'A high place to look around from', 'spyglass'),
    'hanging_shrine': ('Hanging Shrine', 'Somebody prayed upside down', 'glow_berries'),
    'gold_camp': ('Gold Camp', 'Piglins live here', 'raw_gold'),
    'fen_hut': ('Fen Hut', 'A home on stilts over the mud', 'cauldron'),
    'charred_ruin': ('Charred Ruin', 'What the fire left', 'cracked_nether_bricks'),
    'lanternhold': ('Lanternhold', 'The one safe town in the Nether', 'lantern'),
    'hushed_shrine': ('Hushed Shrine', 'A key, a vault, and a fight between them', 'soul_lantern'),
    'lost_caravan': ('Lost Caravan', 'They did not get to where they were going', 'saddle'),
}
# The building each boss sleeps in, and what beating it is called.
BOSSES = {
    'cinder_king': ('cinder_citadel', 'The King Is Out', 'Wake the Cinder King at his altar, and win', 'netherite_sword'),
    'pale_abbot': ('pale_reliquary', 'Last Prayers', 'Wake the Pale Abbot at his altar, and win', 'wither_skeleton_skull'),
    'slagbeast': ('ember_foundry', 'Cooled Down', 'Wake the Slagbeast at its altar, and win', 'lava_bucket'),
}
ELITES = ('prism_piglin', 'ash_stalker', 'fen_stinger', 'dune_reaver', 'charwood_burner', 'silkweaver', 'rift_spawn', 'rimebound', 'gilded_champion', 'spire_watcher')


def told(*steps):
    """What the plugin itself gives."""
    return {s: {'trigger': 'minecraft:impossible'} for s in steps or ('done',)}


def at(**where):
    return {'trigger': 'minecraft:location', 'conditions': {'player': {'type': 'minecraft:entity_properties', 'entity': 'this', 'predicate': {'minecraft:location': where}}}}


def feat(id, parent, icon, title, about, criteria, frame='task'):
    # The plugin itself says where somebody is, so `found/` shows no toast.
    d = {'icon': {'id': mc(icon)}, 'title': title, 'description': about, 'frame': frame, 'announce_to_chat': frame == 'challenge', 'show_toast': parent is not None and not id.startswith('found/')}
    a = {'display': d, 'criteria': criteria}
    if parent:
        a['parent'] = f'{NS}:{parent}'
    else:
        d['background'] = 'minecraft:gui/advancements/backgrounds/nether'
    put(f'{NS}/advancement/{id}', a)


def build():
    """`found/`, `beat/` and their steps' names are asked for by other plugins: they stay as they are."""
    ours = [f'{NS}:{b}' for b in LANDS]
    feat('root', None, 'magma_cream', 'Emberdeep', 'The Nether is deeper than they told you', {'there': at(dimension='minecraft:the_nether')})
    feat('lands', 'root', 'compass', 'New Ground', 'Set foot on one of the new lands of the Nether', {'there': at(biomes=ours)})
    for id, (name, about, icon) in LANDS.items():
        feat(f'found/{id}', 'lands', icon, name, about, told())
    feat('every_land', 'lands', 'filled_map', 'Cartographer of Fire', 'See all eleven new lands of the Nether', {b: at(biomes=f'{NS}:{b}') for b in LANDS}, 'challenge')
    feat('buildings', 'root', 'nether_bricks', 'Somebody Built This', 'Find a building of the Emberdeep', {'there': at(structures=[f'{NS}:{b}' for b in BUILDINGS])})
    big = [b[0] for b in BOSSES.values()]
    for id, (name, about, icon) in BUILDINGS.items():
        feat(f'found/{id}', 'buildings', icon, name, about, {'there': at(structures=f'{NS}:{id}')}, 'goal' if id in big else 'task')
    for id, (home, name, about, icon) in BOSSES.items():
        feat(f'beat/{id}', f'found/{home}', icon, name, about, told(), 'challenge')
    feat('elite', 'root', 'blaze_powder', 'Bigger Than the Others', 'Beat one of the stronger monsters of the Nether', told())
    feat('every_elite', 'elite', 'golden_axe', 'None Left Standing', 'Beat all ten kinds of stronger monsters', told(*ELITES), 'challenge')
