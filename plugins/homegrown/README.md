# Homegrown for Flint

Farming with more to it, alike on Java and Bedrock, with nothing to install.

- **15 new crops**: lettuce, strawberries, onions, rice, flax, tomatoes, cucumbers, chilies, corn, eggplants, grapes,
  cabbages, leeks, kale and coffee. Seeds are in grass now and then, wandering traders sell some, and every crop grows
  wild in new land. A click picks a ripe plant: half of them bear again, the others are planted again for one seed.
- **18 dishes** made of them, some with a small effect.
- **Seasons**: with a plugin that makes seasons, every crop grows in its own only, the game's too. Frost and hail kill
  tender plants under the open sky.
- **Greenhouses**: any closed room with at least half of its ceiling of glass and daylight above it. Everything
  grows in it all year, and snow on its glass, which would keep the light out, melts. A weather glass inside says whether it is closed, and where it is not.
- **Soil** that tires of the same crop, and compost that makes it new.
- **Sprinklers** that keep 13 by 13 blocks of farmland wet, with water beside or below them.
- **The Farmer's Almanac** (`/crops`, or the book): what grows here now, and on a plant, why it does not.

## What grows when

| Crop | Seasons | Land without seasons | |
|---|---|---|---|
| Lettuce | spring | mild | |
| Strawberries | spring | mild | bears again |
| Onions | spring, summer | mild | hardy |
| Rice | spring, summer | hot, mild | only on wet ground, on mud too |
| Flax | spring, summer | mild | hardy; two string |
| Tomatoes | summer | hot, mild | bears again |
| Cucumbers | summer | hot, mild | bears again |
| Chilies | summer | hot | bears again; wants a fire in a greenhouse in the cold |
| Corn | summer, autumn | hot, mild | |
| Eggplants | summer, autumn | hot, mild | |
| Grapes | autumn | hot, mild | bears again |
| Cabbages | spring, autumn | mild, cold | hardy |
| Leeks | autumn, winter | mild, cold | hardy |
| Kale | winter | cold | hardy |
| Coffee | none | hot | bears again; wants a fire in a greenhouse in the cold |
| Wheat | spring to autumn | any | |
| Carrots | spring, autumn | any | |
| Potatoes | spring, summer | any | |
| Beetroots | autumn, winter | any | |
| Melons | summer | any | |
| Pumpkins, sweet berries | summer, autumn | any | |
| Cocoa | spring to autumn | any | |
| Torchflowers | summer | any | |
| Pitcher plants | spring | any | |

The game's crops only wait out of season, they never die. In cold land without seasons they take twice as long.

## How it works

Nothing is counted for a plant: Flint and the game let crops take their steps as ever, and the plugin allows or stops
each one when it comes (`on_block_change`, only for these blocks and only for random ticks). So fields that nobody is
near cost nothing. What the soil has had is kept in the plugin's database (`soil`), only for ground that was harvested.

## With other plugins

All of them are optional, and it hears of them by messages:

| Topic | From | What |
|---|---|---|
| `seasons:now` | a plugin named `seasons` | `{"season":"winter","biomes":["minecraft:plains",...]}`: the season, and the biomes that have seasons. Every other biome goes by its climate |
| `tempest:storms` | a plugin named `tempest` | `[{"id":1,"kind":"hail","dimension":"minecraft:overworld","x":0,"z":0,"radius":80,"strength":1}]`; `hail`, `blizzard` and `heat` count |
| `homegrown:here` | this plugin, at its start and when asked by `tempest:ask` or a first `seasons:now` | crops are looked after here, so others leave them alone |

Create's harvesters and deployers, Skills (Herbalism) and Whatsit know the new crops.

## Settings

`plugins/homegrown/config.toml` says it all: whether seasons count, also for the game's crops, whether frost kills,
whether soil tires, how fast the new crops grow, seeds in grass and at traders, and how large a greenhouse may be.

## Testing

`cargo test -p homegrown` for the rules, the soil and the greenhouses; `tools/homegrown_bot.py` (Java) and
`tools/homegrown_bedrock.js` (Bedrock) on a running server. The Test Bench has "Homegrown: crops" for a look on a real
device. `tools/gen_homegrown.py` draws the pictures.
