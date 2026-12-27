# Fathoms

An ocean worth going down into: nine underwater biomes, thirteen kinds of animals and monsters,
twelve kinds of places on the sea floor and afloat, two bosses, and the gear to reach them. All
places and biomes are made of the game's own blocks and a few of the plugin's; creatures, items and
gear are its own and come with the resource pack the server sends. Java and Bedrock players
have nothing to install.

It is an original design: no part of it comes from another mod or data pack.

## Before you start

- Biomes and places are made in land where nobody has been yet. Chunks that exist stay as they are.
- It works by itself and beside the plugins that change the land. [Pangaea](../pangaea) shapes the sea
  floor, Fathoms fills it. [Wildlands](../wildlands) decides which biome lies where, and leaves
  Fathoms its part of the sea. [Landmarks](../landmarks)' places keep their distance from these, and
  the other way round.
- Taking the plugin out again leaves its blocks in place, but its biomes, places, creatures and items are gone.
- On peaceful nothing hunts and no boss answers.

## The biomes

| Where | Biomes |
|---|---|
| Shallow | Pearl Shoals (oysters), Drowned Wood |
| Deep | Titan Kelp Forest, Sargasso Sea, Whalefall Flats, Frost Deep |
| Deepest | Abyssal Plain, Smoker Fields, Lantern Deep, Frost Deep |

## What lives there

Moonjellies, lumajellies, seahorses, lanternfish, reef crabs, sunfish, manta rays, blue whales, tiger
sharks, hammerheads, anglerfish, volt eels and the drowned divers of the Deep Station. They come to
the water around players and go again when nobody is near, so the sea never fills up. What
somebody tames or names stays.

- **Tiger sharks** only circle, until you are badly hurt. **Hammerheads** leave you alone, and stand by one another.
- **Anglerfish** and **volt eels** hunt. An eel lights up a second before its shock: get away from it.
- **Manta rays** can be tamed with pufferfish and ridden with a saddle. The rider needs no air.
- **Blue whales** sing. They thank whoever brings them jelly, every ten minutes at most.

## The places

| Size | Never closer than | Places |
|---|---|---|
| Small | 80 blocks | Amphora Field, Lost Anchor, Sunken Shrine, Bathysphere |
| Small | 448 blocks | Drifter's Raft |
| Medium | 144 blocks | Whale Fall, Lost Submarine, Drowned Village |
| Medium | 896 blocks | Sea Market |
| Large | 272 blocks | Deep Station, **The Sunken City** |
| Large | 576 blocks | **The Kraken's Maw** |

A boss belongs to each one in bold. The submarine and the station are dry inside. Sea Markets float, and
the Pearlmonger there trades for pearls. A place that a player finds for the first time shows its name,
counts as an advancement, and goes on the map if [Maps](../maps) is there. `/fathoms` opens a
logbook.

## Bosses

Ring the bell that hangs in the place. The boss comes four seconds later, and after a win it stays away
for five days. What an attack will hit is shown before it hits, so one can swim out of everything.

- **The Kraken** (The Kraken's Maw) lies on the floor, and its arms grow around it. While they live little hurts
  it. Cut them all and its head is open for 21 seconds. It throws up spouts, draws the water in, hides in
  ink and grabs swimmers: hit the arm that holds you.
- **The Pearl Empress** (The Sunken City) swims after you. She fires pearls, sends a shining tide to swim
  over or under, stands behind you all at once, drinks the light of her jellies, and closes her shell.
- **The Foreman** (Deep Station) is a champion: one player in iron can beat it. No bell is needed.

The Kraken always leaves its eye, and the Empress her crown. With them their weapons can be made, if the boss
did not leave one.

## Gear

| Item | What it does |
|---|---|
| Diving set | The helmet holds three minutes of air, six with the suit. It fills above the water and at air bells. Flippers make you faster. The full set lets you dig and see as on land. You look through the helmet's round window |
| Abyssal set | The same without a tank, tougher, and nothing down there stings. Its helmet is glass nearly all round. Made from the diving set and abyssal metal |
| Sea Scooter | Hold use under water: it pulls you where you look |
| Air Bell | A block with air around it, for up to five blocks |
| Sonar | Shows creatures through walls for a moment, and the way to a place. Sneak and use to choose which |
| Message in a Bottle | Tells where a place is. From chests, fishing and the Pearlmonger |
| Harpoon Gun | Shoots straight under water and pulls in what it hits |
| Depth Charge | Thrown. Breaks no blocks |
| Toothblade, Volt Spear | Bleeding; lightning that jumps, farther in water |
| Maw Lash, Moon Sceptre | The bosses' weapons: one drags foes to you, the other throws them back and heals you |

The Compendium shows every recipe. Abyssal ore lies under the deep sea.
[Armsmaster](../armsmaster)'s famous weapons turn up in the great chests, and [Skills](../skills) counts
the weapons here to its own.

## Commands

| Command | Who | |
|---|---|---|
| `/fathoms` | everyone | the logbook |
| `/fathoms boss <name>`, `champion <name>`, `creature <name>` | `fathoms.admin` | bring one here |
| `/fathoms locate <place>` | `fathoms.admin` | the nearest place of a kind |
| `/fathoms clear` | `fathoms.admin` | send bosses and creatures away |
| `/fathoms reload` | `fathoms.admin` | read the settings again |

Settings are in `config.toml` in the plugin's folder, each with its explanation: how many creatures
and places, which places to leave out, how strong the bosses are, how long the air lasts.

## For other plugins

What a player does goes out on the message topic `saga:did` as `<player uuid> ocean:<what> 1`:

| `what` | |
|---|---|
| `found/<place id>`, `found/pearl`, `found/black_pearl` | the first time a player finds it |
| `deep/twilight`, `deep/midnight`, `deep/abyss` | swam below 45, 20 and 0 |
| `beat/kraken`, `beat/empress`, `beat/foreman` | for everyone who fought |
| `kill/<creature id>`, `tame/<creature id>`, `fed/bluewhale` | |

## Working on it

- World files are generated. Change `tools/fathoms/*.py`, run `gen.py`, then `check.py`; never edit `data`,
  `src/files.rs` or `src/list.rs` by hand. `art.py` draws every picture, `beasts.py` every creature.
- Which biome lies where is in the crate `seas`, which Wildlands reads too. A biome may only be added in the same release of both.
- `cargo test -p fathoms`, and on a server `tools/fathoms_bot.py` (parts in its head).
- The server counts every spot of a structure set even where nothing is made. A distance in `places.rs`
  that is one chunk too long makes the big places vanish: count again after a change.
- Where a place does not fit, the server takes another of the same set. One that fits nearly anywhere (it floats, or
  does not mind a slope) then fills all those spots, however low its weight, so it needs a set of its own (`ALONE` in `places.rs`).
