# Landmarks

Things to find: 72 kinds of places, from a camp by the road to a monolith 128 blocks high. They
stand on land, at sea, in the sky and below the ground. Many are guarded, eight have a
champion living in them, and in nine a boss sleeps under a seal. In seven, things move if
Create or Skywright is there. All of them are made of vanilla blocks; the gear and the monsters are the plugin's own and come with the resource
pack the server sends. Java and Bedrock players have nothing to install.

It is an original design: no part of it comes from another mod or data pack.

## Before you start

- It needs a Flint server with plugin API 0.126.
- Places are made in land where nobody has been yet. Chunks that exist stay as they are.
- It works beside plugins that change the land (Pangaea, Wildlands): places ask for biomes by
  what they are like, new ones included, and stand on whatever ground there is.
- Taking the plugin out again leaves its blocks in place, but the world then no longer knows
  its places, and its items and monsters are gone.
- On peaceful there are no champions (the game takes monsters away) and no boss answers.

## The places

| Where | What there is |
|---|---|
| By the wayside (24) | Traveller's, Bandit, Hunter's and Prospector's camps, Caravan Rest, Old Well, Stone Circle, Forgotten Head, Giant's Sword, Triumphal Arch, Wayside Shrine, Witches' Circle, Log Cabin, Treehouse, Ruined House, Watchtower, Broken Wagon, Graveyard, Fallen Star, Scarecrow Field, Beekeeper's Garden, Ice Fisher's Hut, Fisher's Dock, Balloonist's Camp |
| On land (26) | Old Castle, Windmill, Lighthouse, Arcanist's Tower, Bandit Fort, Crossroads Inn, Ruined Abbey, Jade Pagoda, Airship Wreck, Dragon Bones, Hedge Maze, Stilt Village, Broken Viaduct, Clock Tower, Fairground, Tinker's Workshop, Airship Mast, Wandering Blimp, **Grand Colosseum, Sitting Colossus, Black Monolith, Ziggurat of the Sun, Frost Citadel, Elder Tree, Skyhold, Deep Hold** |
| At sea (6) | Ghost Galleon, Drowned Statue, Diving Bell, Coral Court, Ship in the Ice, **Sunken Cathedral** |
| In the sky (6) | Sky Orchard, Sky Lake, Tower That Forgot to Fall, Cloud Shrine, Sky Corsair, Star Observatory |
| Below (10) | Miners' Refuge, Mushroom Hollow, Buried Library, Crystal Shrine, Brood Nest, Smugglers' Vault, Old Railway Station, Vault of Echoes, Deep Forge, Titan's Tomb |

The ones in bold are where bosses sleep. Things that hang in the sky have vines or a ladder down to
the ground, or can be reached with a Feather Charm.

Each place has a size, and the bigger it is, the farther it is to the next one of its size:

| Size | Never closer than | Places on land and at sea |
|---|---|---|
| Small | 80 blocks | Everything by the wayside |
| Small | 448 blocks | Diving Bell |
| Medium | 225 blocks | Windmill, Tinker's Workshop, Lighthouse, Arcanist's Tower, Bandit Fort, Crossroads Inn, Jade Pagoda, Airship Wreck, Hedge Maze, Stilt Village, Drowned Statue, Coral Court, Ship in the Ice |
| Large | 430 blocks | Old Castle, Ruined Abbey, Grand Colosseum, Dragon Bones, Broken Viaduct, Clock Tower, Fairground, Airship Mast, Wandering Blimp |
| Large | 800 blocks | Ghost Galleon |
| Colossal | 900 blocks | Sitting Colossus, Black Monolith, Ziggurat of the Sun, Frost Citadel, Elder Tree, Skyhold, Deep Hold, Sunken Cathedral |

Things in the sky have the same distances among themselves, those below the ground about
three quarters of them. No place stands in another, whatever their sizes, and they keep off
villages and the game's other structures. A place is made only where the ground is level enough for
its size, so nothing stands at the edge of a cliff.

This needs a Flint server with [FLINT-MC PR 41](https://github.com/SiderealEmu/FLINT-MC/pull/41)
(2026-12-23 or later). An older one can keep a kind of place off only one other. There the
plugin uses a simpler arrangement by itself: everything medium or bigger is at least 400 blocks
from the next, the biggest are the rarest, and small places keep off them. But small camps can touch
a village, places below the ground can run into trial chambers, and nobody looks for cliffs.

Every kind of place has a goal in the advancements. The first time a player finds one, its
name is shown, and it is put on the maps if [Maps](../maps) is there. `/landmarks` opens a
journal of what was found and beaten.

## Places that move

With [Create](../create) on the server, some places have real machines in them, and with
[Skywright](../skywright) airships that fly:

| Place | What moves | Needs |
|---|---|---|
| Clock Tower | The hands on all four faces, driven by water wheels at the bottom | Create |
| Fairground | A Ferris wheel and a roundabout | Create |
| Tinker's Workshop | A water wheel with a press, a mixer, a millstone and a flywheel | Create |
| Windmill | The sails, and the millstones under them | Create |
| Airship Mast | The Morning Post leaves her pier, flies a round and comes back | Skywright |
| Wandering Blimp | The Idle Duchess, 35 blocks long, goes round and comes down to her steps once in a while | Skywright |
| Balloonist's Camp | Wind and Weather goes up, looks around and comes down | Skywright |

The machines are Create's own: they can be taken apart, fed and built on. Climb aboard an
airship for a ride, or take her helm: from then on she is yours, with fuel for a while.

The buildings stand whole without those plugins, made of the game's blocks: the clock says
twelve and the airships lie still. When Create or Skywright comes to the server
later, places that exist by then start to move the next time somebody is near.

## Bosses

Touch the lodestone in the middle of the boss's hall to wake it.

| Boss | Where | What to know |
|---|---|---|
| The Stone Warden | Sitting Colossus | Jump over the rings. Wait while its guard is up; after that it lies open |
| The Hollow Watcher | Black Monolith | Look away when its eye opens. Run when it pulls |
| The Sun Devourer | Ziggurat of the Sun | It runs straight: step aside |
| The Winter Queen | Frost Citadel | Frost runs along the ground: go sideways |
| The Rootmother | Elder Tree | Leave the circles before the roots close. Kill what she calls |
| The Storm Regent | Skyhold | Lightning follows you. Stay away from the edge |
| The King Below | Deep Hold | His guards give him strength |
| The Drowned Choirmaster | Sunken Cathedral | When he sings, stand close to him |
| The Undefeated | Grand Colosseum | Nothing passes the raised shield; afterwards the arm is tired |

Where something will hurt is drawn on the ground first. Below half health a boss is quicker.
It has more health the more players are there, keeps near its seal, and breaks no blocks.
Everyone who fought it gets its trophy, Relic Fragments and diamonds, and its weapon for certain the
first time, by chance after that. The seal then sleeps for five days in the game. If
everybody leaves or dies, the boss goes back to sleep after 20 seconds and can be woken at once.

Champions need no waking: the Hollow Baron, the Mad Arcanist, the Bandit Chief, the
Gravekeeper, the Ghost Captain, the Corsair Captain, the Forge Master and the Brood Mother.
They do not come back; the next place of their kind has its own.

## Gear

Every weapon can also be made: its boss's trophy, a diamond tool and five Relic Fragments.

| Item | What it does when used |
|---|---|
| Stonefist | Strikes the ground and throws everything up |
| Hollow Edge | A step through nothing, to where you look |
| Sunlance | A beam through everything on its way |
| Frostfang | Ice runs ahead and slows |
| Thornwhip | Roots hold everything around you |
| Stormcaller | Lightning where you look |
| Tidecaller | A wave throws foes back. In hand: breathe under water |
| Gladius | A dash that cuts |
| King's Pick | Digs three by three (sneak for one) |
| Relic armour | The full set: resistance, and no harm from any fall |
| Pathfinder | Points to the nearest place of a kind; sneak and use to choose which |
| Feather Charm | A leap up, and a slow fall |
| Delver's Lamp | Night vision, and foes near you glow |

## For operators

`landmarks.admin` (operators have it):

| Command | What it does |
|---|---|
| `/landmarks boss <name>`, `champion <name>` | One steps out beside you |
| `/landmarks seal <boss>` | Builds a seal. Your first touch makes it work |
| `/landmarks locate <place>` | Where the nearest is |
| `/landmarks clear` | Sends all bosses back to sleep |
| `/landmarks reload` | Reads `config.toml` again |

`/place structure landmarks:<place>` puts a whole place where you stand. Its seal works after
an operator has touched it once.

`plugins/landmarks/config.toml` says how many places there are (all together, for each size and for
each of the five kinds), which to leave out, how strong the bosses are, how long a seal sleeps, and whether names are
shown and places go onto the maps. `[moving]` turns the machines and the airships off.

## How it is made

The world files in `data` and the lists in `src/files.rs`, `src/list.rs` and `src/engines.rs` are written by
`tools/landmarks/gen.py`; change that, not them.

- `small.py`, `medium.py`, `big.py`, `far.py` and `machines.py` draw the places with the tools in `kit.py`,
  which cuts them into pieces and gives each its structure, pool, biomes and place in a set
- `loot.py` fills the chests
- `check.py <vanilla's reports and data> write` holds every block, item, biome and table against the
  game's own (`java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --all`)
- `look.py` draws pictures of the places without the game
- `models.py` and `icons.py` make the monsters' shapes, their movements and the items' pictures

`src/foes.rs` says who the bosses are, `src/fight.rs` what they do, `src/gear.rs` what the
items are, `src/works.rs` how machines and airships start, and `src/plugin.rs` the rest. `cargo test -p landmarks` checks what needs no
server. `tools/landmarks_bot.py` plays all of it on a real one; its part `places` goes to
one of each kind in the world as it was made.
