# Emberdeep

A new Nether. Eleven new biomes between the five you know, land with hills, rifts and high
halls, thirteen kinds of buildings, a stronger monster in every new biome, and three bosses that
wait to be called. Everything in the land is made of vanilla blocks; the gear is the
plugin's own and comes with the resource pack the server sends. Java and Bedrock players
have nothing to install.

It is an original design: no part of it comes from another mod or data pack.

## Before you start

- It needs a Flint server with plugin API 0.126.
- The new land is made where nobody has been yet. Chunks that exist stay as they are, with
  a visible edge. For a whole new Nether, stop the server and delete the old one's region
  files first (after a backup).
- It works beside plugins that change the overworld. It writes only the Nether's own files.
- `world.new_nether = false` leaves the land alone and keeps the bosses, monsters and gear.
- `world.tall = true` makes the Nether 192 blocks high instead of 128. Bedrock games show
  nothing above 128, so use it on servers with Java players only.
- Taking the plugin out again leaves its blocks in place, since they are vanilla, but its
  biomes and buildings are then unknown to the world: go back to a backup instead.

## The land

| Biome | What it is like |
|---|---|
| Quartz Steppe | Pale halls full of crystal, rich in quartz |
| Ashfall | Grey dunes, dead trees and vents under falling ash |
| Sulfur Fens | Yellow mud, bubbling pools, slime and bogged |
| Red Dunes | A buried desert with hoodoos and giant ribs |
| Charwood | A burnt forest where the ground still glows |
| Mushroom Vault | Quiet caves of giant mushrooms, with mooshrooms |
| Hanging Gardens | Moss, vines and trees that grow down from the roof |
| Magma Rifts | Deep cracks with cones, fire and falling lava |
| Soulfrost | Ice, snow and soul fire: the one cold place |
| Gilded Hollows | Gold in the walls, and piglins who mind it |
| Weeping Spires | Towers of crying obsidian, watched by endermen |

Fortresses, bastions, fossils and ruined portals stand in the new biomes too. The first
time a player enters a new biome, its name is shown, and `/emberdeep` opens a journal of
the places they found.

## Buildings

The three big ones are put together from pieces, different each time, and always hold an altar.

- **Cinder Citadel**: a throne hall under four towers, with halls, courts, bridges, an
  armoury, a library, cells and a vault around it.
- **Pale Reliquary**: a buried monastery. The way behind the nave leads to the sanctum.
- **Ember Foundry**: a smelter full of lava, workshops, and the core.
- **Glass Observatory**, **Bone Barrow** (with suspicious sand to brush), **Wayfarer's Tower**
  (somebody raised a ghast on top), **Hanging Shrine**, **Gold Camp**, **Fen Hut** and
  **Charred Ruin**.
- **Lanternhold**: the one safe place, and never far (mostly within 600 blocks). A vault full
  of lanterns with a square, a hall, homes, a forge and a market under it. Nothing hostile
  comes inside, its people trade, and the hall has a charged respawn anchor.
- **Hushed Shrine**: a camp the frost took in its sleep. Its keepers rise when you come near;
  the last leaves a key, and the key opens the vault.
- **Lost Caravan**: two wagons on an old road, raiders at the fire, and one wayfarer in a cage
  who trades with whoever frees them.

No two of them stand in each other. They also keep away from fortresses and bastions.

## Bosses

Find a sigil in the chests around an altar, or make one from shards, and use it on the
altar's lodestone. An altar can be built anywhere: a lodestone on crying obsidian, with the
boss's own block beside the obsidian.

| Boss | Sigil | Block | What to know |
|---|---|---|---|
| The Cinder King | Ember Sigil | gilded blackstone | Jump over the rings of fire, keep moving under the rain, stay close |
| The Pale Abbot | Pale Sigil | calcite | Frost runs along the ground; get away when the snow swirls around him |
| The Slagbeast | Forge Sigil | waxed cut copper | Wait while its shell glows; when it cracks, blows count half again |

Where something will burst is drawn on the ground first. Below half health a boss is quicker.
It has more health the more players are there, keeps near its altar, and breaks no blocks.
Everyone who fought it gets a heart, shards, diamonds and maybe its weapon. If everybody
leaves or dies, it goes back to sleep after 20 seconds and leaves the sigil on the altar.

## Monsters

Now and then (8 in 100) a monster in a new biome is its stronger kind: Prism Piglin, Ash
Stalker, Fen Stinger, Dune Reaver, Charwood Burner, Silkweaver, Rift Spawn, Rimebound, Gilded
Champion or Spire Watcher. Each has a trick, and leaves ember or rime shards.

## Gear

| Item | What it does |
|---|---|
| Kingsbrand | Use: a wave of fire rolls ahead |
| Ash Reaper | Use: cuts everything around you |
| Abbot's Crook | Use: a burst of frost around you |
| Foundry Maul | Use: slams the ground and throws monsters up |
| Ember Bow | Its arrows burst into flame |
| Soul Censer | Hold and let go: a beam of souls that heals you |
| Smelter's Pick | Ores come out smelted |
| Gale Horn | Blows monsters away and lifts you |
| Wayfinder | Points to the nearest building of a kind; sneak and use to choose |
| Cinder armour | Whole set: fire cannot hurt you, attackers burn |
| Rime armour | Whole set: you are swift, attackers slow down |
| Ember Fruit, Vault Stew | Food: fire resistance; regeneration |

The recipe book shows how to make sigils, armour and most of the weapons. Powers hurt no
players, villagers, golems or animals people keep.

## Commands

| Command | What it does | Who |
|---|---|---|
| `/emberdeep` | Your journal: places found, bosses beaten | everyone |
| `/emberdeep boss <name>` | Call a boss where you stand | `emberdeep.admin` (operators) |
| `/emberdeep altar <name>` | Build a boss's altar before you | `emberdeep.admin` |
| `/emberdeep elite <name>` | Call a stronger monster | `emberdeep.admin` |
| `/emberdeep clear` | Send every boss near players back to sleep | `emberdeep.admin` |
| `/emberdeep reload` | Read `config.toml` again | `emberdeep.admin` |

`plugins/emberdeep/config.toml` is written on the first start.

## What it needs

A Flint server with plugin API 0.67, like the other plugins here.
Land that already exists in a world stays as it is: only new parts of the Nether change.

## Advancements

The tab *Emberdeep* has one for each land, building and boss, and for the stronger monsters.
`tools/emberdeep/feats.py` lists them.

## For other plugins

Each of these is published on the topic `saga:did`, as `<player uuid> <what> 1`:

| What | When |
|---|---|
| `emberdeep:found/<building or biome>` | A player comes there for the first time |
| `emberdeep:beat/<boss>` | A boss falls, for everyone who shares the win |
| `emberdeep:elite/<monster>` | A player beats a stronger monster |

The names are those of `/locate` and of the commands above. `found/` and `beat/` are also
advancements (`emberdeep:found/lanternhold`), so a plugin that comes later
can ask the server what a player did before.

The open floor in the middle of Lanternhold (13 blocks across, a shroomlight in its centre)
is kept free for what other plugins put there.

## How it is made

`tools/emberdeep/gen.py` writes the world files (`data/`) and the list of them
(`src/files.rs`); `check.py` compares them with the game's own reports; `shares.py` finds how
much of the land each biome gets; `textures.py` draws the pictures. `tools/emberdeep_bot.py`
plays the plugin on a real server.
`tools/emberdeep_bedrock.js` walks a scripted Bedrock player through it.
