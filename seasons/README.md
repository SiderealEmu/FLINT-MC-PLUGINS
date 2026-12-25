# Seasons

Spring, summer, autumn and winter for a Flint server, on Java and Bedrock with nothing to install. Only
where the climate has them: temperate land of the game's and of [Wildlands](../wildlands) (54 biomes, see
[`src/biomes.rs`](src/biomes.rs)). Deserts, jungles, savannas, badlands, eternal ice, oceans, caves and the
other dimensions stay the same all year.

- **Colours.** Grass, leaves and vines go from fresh green over gold and red to brown, in eight steps a
  year. (Birch and spruce leaves have fixed colours in the Java game.)
- **Winter.** It snows instead of raining. Snow settles in three steps and still water freezes; both
  melt in spring. Snow that was there before, or that a player put down, stays.
- **Crops** under the open sky grow slowly in autumn and rest in winter. Under any roof, of glass too,
  they grow all year. A farming plugin that says so takes this over.
- **`/season`** tells the date. `/season next` and `/season set <season> [percent]` change it
  (permission `seasons.set`, operators by default).

A season lasts 8 days of the game; nights slept through count. This and more is in
`plugins/seasons/config.toml`.

## How it works

Biomes put on *looks* (Flint's `set_biome_looks`, plugin API 0.127): the biome stays what it is, with its
name, its mobs and its land, and only its colours and climate are others. Snow and ice are real blocks.
They are laid and melted chunk by chunk near players, two chunks a tick, and the plugin's database
remembers how far each chunk is.

## For other plugins

`seasons:now` is published when the season or its progress (in steps of 5 %) changes, and whenever
somebody publishes `seasons:ask`:

```json
{"season":"autumn","progress":0.5,"day":5,"days":8,"year":1,"biomes":["minecraft:plains"],"foliage":{"minecraft:plains":"#d8761f"}}
```

`biomes` are those with seasons. `foliage` has the colour of leaves for those that wear another than their
own now. A farming plugin publishes `homegrown:here` when it starts; then crops are its own.

## Tests

`cargo test -p seasons`; `tools/seasons_bot.py` (Java) and `tools/seasons_bedrock.js` (Bedrock) on a
running server, about a minute each.
