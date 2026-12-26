# Lastlight

A new End. Past the dragon's island there are eleven lands, some of them inside the islands
and some high above, with eight creatures, fifteen kinds of places, three bosses and gear of
starmetal. The plugin's own blocks, creatures and items come with the resource pack the
server sends: Java and Bedrock players have nothing to install.

It is an original design: no part of it comes from another mod or data pack.

## Before you start

- It needs a Flint server with plugin API 0.126.
- The dragon, her island, the exit portal, the gateways and the End cities stay the game's
  own. The land within about 1,000 blocks of the middle is block for block what it was.
- The new land is made where nobody has been yet. Chunks that exist stay as they are, with a
  visible edge. For a whole new outer End, stop the server and delete the End's region files
  first (after a backup).
- `world.new_end = false` leaves the land alone and keeps only the gear and the blocks.
- The land has blocks of the plugin's own. Before you take the plugin out, make a backup: a
  world does not know them without it.
- It works beside the other plugins here. It writes only the End's own files, so another
  plugin that changes the End would clash with it.

## The lands

| Land | What it is like |
|---|---|
| Void Reef | Where the land comes apart; drifters between the pieces |
| Gloamwood | A forest of dusk |
| Moonmoss Meadow | Soft ground, herds of stargrazers |
| Chorus Tangle | Chorus as thick as a jungle |
| Starfall Fields | Craters, shards, and most of the star ore |
| Glass Wastes | Blades of amethyst and glass |
| Dust Sea | Pale dunes over the bones of dragons |
| Rimeglass Shelf | Ice and snow |
| Umbral Reach | Dark, silent, rich in star ore |
| Lumen Hollows | Halls inside the big islands, lit by mushrooms as tall as trees |
| The Aerie | Small green isles high above everything |

The first time a player comes into a land its name is shown (by Biome Titles, if that plugin
is there), and `/lastlight` opens a journal of what they found.

## The places

| Place | Id | What is there |
|---|---|---|
| Wayfarer's Rest | `wayfarers_rest` | Safe: beds, a fire, and a lodestone in the middle |
| Gloam Lodge | `gloam_lodge` | Safe: a house in the Gloamwood |
| The Cloud Cloister | `cloud_cloister` | Safe: a garden in the Aerie |
| Star Shrine, The Silent Stones | `star_shrine`, `silent_stones` | Small ones on the way |
| The Waylight | `waylight` | A lighthouse |
| The Voidfarer | `voidfarer` | A ship that ran aground |
| The Glass Garden | `glass_garden` | A greenhouse nobody looks after |
| The Rime Vault | `rime_vault` | A treasury under the ice |
| The Lost Vault | `lost_vault` | Hidden in the Lumen Hollows |
| The First Dragon | `dragon_graveyard` | Bones, and the champion who guards them |
| The Blind Observatory | `observatory` | A tower, and its champion |
| The Unwritten Archive | `unwritten_archive` | Every name there ever was; a boss |
| The Shattered Court | `shattered_court` | A hall of glass; a boss |
| The Starfall Crown | `starfall_crown` | Where the stars came down; a boss |

Places keep off each other, off End cities, off cliffs and off the void. `density` and the
sizes in `config.toml` say how many there are, and `without` leaves single ones out.

## Bosses and champions

A boss sleeps under its seal, the lodestone in the middle of its place. Touch it, and a
moment later the boss is there. Where something will hurt is shown on the ground first.

| Boss | Id | Where | What to know |
|---|---|---|---|
| Vesper, the Last Light | `vesper` | Starfall Crown | When the light goes out, stand in a pool of stars; when it pulls, run |
| The Nameless Keeper | `nameless` | Unwritten Archive | When it listens, stand still; strike down the hushers it feeds on |
| The Shard Queen | `shardqueen` | Shattered Court | Jump over the rings; wait while her shell is closed, then strike hard |

Everyone who fought a boss gets its trophy, raw stars and diamonds, and the first win always
brings its weapon. It is back after five days. A boss that nobody fights goes back to sleep
after 20 seconds. The champions (the Bone Shepherd and the Blind Astronomer) are simply there.

## Creatures

Gentle: the **Stargrazer** (`stargrazer`; shears give void silk, its meat is food), the
**Lanternmoth** (`lanternmoth`; a glass bottle gives moth honey) and the **Drifter** (`drifter`; leaves
void silk). Not gentle: **Gloamling**, **Shardback**, **Riftstalker** (suddenly behind you), **Husher**
(its blows bring darkness) and **Voidwisp**.

Now and then (8 in 100) a monster is its land's stronger kind, with a red name and a trick:
Gloam Elder, Tangle Thief, Prismback, Rimeback, Dune Hound, Starved Hound, the Unspoken,
Hollow Flame, Meadow Watcher and Reef Warden. They leave raw stars.

## Gear

| Item | What it does |
|---|---|
| Dawnbreaker | Use: a star falls where you look |
| Prismblade | Use: splinters fan out ahead |
| Unwriter | Use: everything around you is held in place |
| Starfall Bow | Its arrows burst |
| Herder's Crook | Use: drags monsters to you |
| Starmetal Pick | Digs a whole vein of ore; sneak to dig one block |
| Starhook | Use: pulls you to where you look; the landing is soft |
| Void Feather | Carried along, it brings you back from the void, once |
| Star Compass | Points to a place in the End; sneak and use to choose which |
| Starmetal armour | Whole set: you see in the dark, and every five minutes the void throws you back |
| Star Venison, Moth Honey, Lumen Stew | Food; the last two with effects |

Star ore gives raw stars, a furnace makes ingots of them, and the recipe book shows the rest.
Powers hurt no players, villagers, golems, gentle creatures or animals people keep.

## Commands

| Command | What it does | Who |
|---|---|---|
| `/lastlight` | Your journal | everyone |
| `/lastlight boss <name>`, `champion <name>`, `elite <name>` | Call one where you stand | `lastlight.admin` (operators) |
| `/lastlight seal <boss>` | Build a boss's seal before you | `lastlight.admin` |
| `/lastlight locate <place>` | Say where the nearest is | `lastlight.admin` |
| `/lastlight clear` | Send every boss back to sleep | `lastlight.admin` |
| `/lastlight reload` | Read `config.toml` again | `lastlight.admin` |

`plugins/lastlight/config.toml` is written on the first start.

## For other plugins

On the topic `saga:did` the plugin says what a player did, as `<player's uuid> <what> <amount>`:

- `lastlight:found/<land or place>` each time a player comes into a land, finds a place, or
  comes back to one they know,
- `lastlight:beat/<boss or champion>` to everybody who fought it,
- `lastlight:elite/<id>` to everybody near a stronger monster that a player beat.

It listens to `maps:ready` and `biometitles:ready`, and tells those plugins its places and lands.
Structures are called `lastlight:<id>`, so `find_place` finds them. In Wayfarer's Rest the
lodestone stands in the middle, the floor is one block below it, and no monster spawns there.

## What it needs

A Flint server with plugin API 0.67, like the other plugins here.

## How it is made

`tools/lastlight/gen.py` writes the world files (`data/`), the list of them (`src/files.rs`) and
the places (`src/list.rs`); `beasts.py` makes the creatures' shapes, pictures and movements,
`blocks.py` and `icons.py` the pictures of blocks and items; `shares.py` finds how much of the End
each land gets. `view.py` draws the places and `look.py` a piece of a saved End, both without the
game. `tools/lastlight_bot.py` plays the plugin on a real server, and
`tools/lastlight_bedrock.js` walks a scripted Bedrock player through it.
